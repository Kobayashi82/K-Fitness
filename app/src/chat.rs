//! El coach: hablar con Qwen4 (el modelo del PC) sobre lo que hay en K-Fitness.
//!
//! Con cada pregunta va un resumen de los datos con las cuentas ya hechas (medias, cambios, lo que queda hoy): un modelo
//! pequeño se equivoca sumando y se inventa cifras si se le dan los datos en bruto. Solo aconseja: no cambia nada.
//! La conversación se guarda (texto `chat`) y la respuesta va saliendo poco a poco: la página pregunta cada poco.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use anyhow::{Result, anyhow, bail};
use chrono::{Datelike, Days, Local, NaiveDate, NaiveTime, TimeZone, Timelike};
use kfitness_core::{activity::Activity, agenda, db, menu, pressure, progress, settings, sitting, stretch, train, waist, walk};
use parking_lot::Mutex;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::{App, ia};

/// Donde se guarda la conversación.
const KEY: &str = "chat";
/// Mensajes que se guardan, y los que se le pasan al modelo.
const KEEP: usize = 60;
const SEND: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Msg {
    /// `user` o `assistant`.
    pub role: String,
    pub text: String,
    pub ts: i64,
    /// La comida o la receta por la que pregunta, si es por una.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

/// Por lo que se pregunta: una receta de la lista (Comida → Recetas) o una comida del menú.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum About {
    Recipe { recipe: String },
    Meal { day: String, meal: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: u64,
    /// `working`, `done` o `error`.
    pub state: &'static str,
    pub step: String,
    pub text: String,
}

#[derive(Default)]
pub struct Jobs {
    next: AtomicU64,
    now: Mutex<Option<Job>>,
}

pub static JOBS: std::sync::LazyLock<Jobs> = std::sync::LazyLock::new(Jobs::default);

impl Jobs {
    fn update(&self, id: u64, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.now.lock().as_mut().filter(|j| j.id == id) {
            f(j);
        }
    }

    pub fn get(&self, id: u64) -> Option<Job> {
        self.now.lock().clone().filter(|j| j.id == id)
    }

    /// La que está en marcha, si la hay.
    pub fn running(&self) -> Option<Job> {
        self.now.lock().clone().filter(|j| j.state == "working")
    }
}

/// Cada día, una conversación nueva: la de antes se borra. Pero no a las 12 en punto: si se está hablando, sigue. Se
/// empieza otra cuando el último mensaje es de otro día y además de hace más de esto.
const QUIET: i64 = 3 * 3600;

/// ¿Ha terminado ya esa conversación?
fn over(last: i64, now: i64) -> bool {
    day_of(last) < day_of(now) && now - last > QUIET
}

/// La conversación de ahora. Si la guardada ya ha terminado, se borra.
pub fn messages(db: &Connection) -> Vec<Msg> {
    let all: Vec<Msg> = settings::text(db, KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if all.last().is_some_and(|m| over(m.ts, crate::now())) {
        // Se borra de verdad, no solo deja de verse.
        if let Err(e) = settings::set_text(db, KEY, "[]") {
            log!("no se pudo borrar la conversación de ayer: {e:#}");
        }
        return Vec::new();
    }
    all
}

fn push(db: &Connection, m: Msg) -> Result<()> {
    let mut all = messages(db);
    all.push(m);
    let from = all.len().saturating_sub(KEEP);
    settings::set_text(db, KEY, &serde_json::to_string(&all[from..])?)
}

pub fn clear(db: &Connection) -> Result<()> {
    if JOBS.running().is_some() {
        bail!("espera a que termine de contestar");
    }
    settings::set_text(db, KEY, "[]")
}

/// Apunta la pregunta y empieza a contestar. Devuelve el número con el que preguntar por la respuesta.
pub fn ask(handle: &AppHandle, user: i64, text: String, about: Option<About>) -> Result<u64> {
    let text = text.trim().to_string();
    if text.is_empty() || text.chars().count() > 2000 {
        bail!("escribe la pregunta, en menos de 2000 letras");
    }
    let id = {
        let mut now = JOBS.now.lock();
        if now.as_ref().is_some_and(|j| j.state == "working") {
            bail!("todavía está contestando la anterior");
        }
        let id = JOBS.next.fetch_add(1, Ordering::Relaxed) + 1;
        *now = Some(Job { id, state: "working", step: "Preparando".into(), text: String::new() });
        id
    };
    let app = handle.state::<App>();
    let start = || -> Result<_> {
        let db = app.db.lock();
        let about = about.map(|a| subject(&db, user, &a)).transpose()?;
        push(&db, Msg { role: "user".into(), text, ts: crate::now(), about: about.as_ref().map(|a| a.0.clone()) })?;
        Ok((messages(&db), summary(&db, user), about.map(|a| a.1)))
    };
    let (history, data, dish) = match start() {
        Ok(x) => x,
        Err(e) => {
            // Sin esto, el coach se quedaría «contestando» para siempre.
            JOBS.update(id, |j| (j.state, j.step) = ("error", format!("{e:#}")));
            return Err(e);
        }
    };
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let res = crate::log::guarded(async move { answer(id, &history, &data, dish.as_deref()).await }).await;
        let app = handle.state::<App>();
        match res {
            Ok(t) => {
                let saved = push(&app.db.lock(), Msg { role: "assistant".into(), text: t.clone(), ts: crate::now(), about: None });
                JOBS.update(id, |j| match saved {
                    Ok(()) => (j.state, j.text) = ("done", t),
                    Err(e) => (j.state, j.step) = ("error", format!("no se ha podido guardar la respuesta: {e:#}")),
                });
            }
            Err(e) => JOBS.update(id, |j| (j.state, j.step) = ("error", format!("{e:#}"))),
        }
    });
    Ok(id)
}

const SYSTEM: &str = "Eres el coach de K-Fitness, el programa de ejercicio, comida y salud de {NAME}, en su PC. Le ayudas \
entre semana con lo que pregunte: cómo va, qué hacer hoy, qué comer, cómo seguir con ganas.

Cómo contestar:
- Cercano, animando y práctico, como un buen entrenador y nutricionista. Tutea. Celebra lo que ha hecho de verdad, con sus cifras.
- Básate en el resumen de sus datos de abajo y cita las cifras cuando ayuden. Si algo no está en los datos, dilo; no lo inventes.
- Las subidas y bajadas de peso de un día a otro (0,5 a 1,5 kg) son sobre todo agua, sal y lo que hay en el estómago: \
fíjate en la tendencia de varias semanas.
- No empujes a bajar peso deprisa: más de un 1 % del peso a la semana durante varias semanas es demasiado.
- La comida que propongas, de la que le gusta y sin lo que no le gusta (está en los datos). Alimentos y cantidades concretos.
- No eres médico. Con síntomas (mareos, dolor en el pecho, falta de aire), medicinas o tensión alta, que lo consulte con su médico.
- No puedes cambiar nada del programa: si hace falta, dile dónde está (secciones: Hoy; Ejercicio con Mi plan, Hoy, \
Ejercicios e Historial; Comida con Hoy, Mañana, Semana, Recetas, Cesta y En casa; Salud con Resumen, Peso, Tensión, Cintura \
e Informe; Ruta; Progreso con Estadísticas, Logros, Juntos y Tienda; Ajustes).
- Respuestas cortas: de 2 a 5 frases, o una lista corta. Siempre en español de España, con coma en los decimales (67,9 kg).
- Texto plano, con guiones para las listas: sin tablas, sin títulos y sin símbolos como ** o #.";

async fn answer(id: u64, history: &[Msg], data: &(String, String), dish: Option<&str>) -> Result<String> {
    let step = |s: &str| JOBS.update(id, |j| j.step = s.into());
    let http = reqwest::Client::builder().timeout(Duration::from_secs(300)).build()?;
    step("Despertando el modelo del PC");
    ia::ensure_llama(&http).await?;
    step("Esperando turno de la gráfica");
    let turn = ia::Turn::ask(&http).await?;
    step("Pensando");
    let res = stream(id, &http, history, data, dish, &turn.cut).await;
    turn.release(&http).await;
    res
}

async fn stream(id: u64, http: &reqwest::Client, history: &[Msg], (name, data): &(String, String), dish: Option<&str>, cut: &std::sync::atomic::AtomicBool) -> Result<String> {
    let from = history.len().saturating_sub(SEND);
    let mut msgs: Vec<Value> = vec![json!({ "role": "system", "content": format!("{}\n\nSus datos (de K-Fitness, ahora mismo):\n\n{data}", SYSTEM.replace("{NAME}", name)) })];
    let n = history[from..].len();
    for (i, m) in history[from..].iter().enumerate() {
        let mut text: String = m.text.chars().take(4000).collect();
        // Los modelos pequeños hacen más caso a lo que va en el último mensaje.
        if i + 1 == n && m.role == "user" {
            if let Some(d) = dish {
                text = format!("{d}\n\nMi pregunta: {text}");
            }
            text.push_str("\n\n(Contesta en español, corto y en texto plano.)");
        }
        msgs.push(json!({ "role": if m.role == "assistant" { "assistant" } else { "user" }, "content": text }));
    }
    let c = ia::config();
    let body = json!({ "model": c.model, "messages": msgs, "stream": true, "max_tokens": 900, "temperature": 0.6 });
    let mut r = http.post(format!("{}/v1/chat/completions", c.url)).json(&body).send().await.map_err(|e| anyhow!("no hay respuesta del modelo: {e}"))?;
    if !r.status().is_success() {
        bail!("el modelo ha contestado con un error ({})", r.status());
    }
    JOBS.update(id, |j| j.step = "Contestando".into());
    // En bytes: un trozo puede acabar a mitad de una «é».
    let (mut buf, mut text) = (Vec::new(), String::new());
    while let Some(chunk) = r.chunk().await? {
        if cut.load(Ordering::Relaxed) {
            bail!("GPU Swap ha cortado el turno; prueba otra vez");
        }
        buf.extend_from_slice(&chunk);
        while let Some(nl) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=nl).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(d) = line.trim().strip_prefix("data:").map(str::trim) else { continue };
            if d == "[DONE]" {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(d)
                && let Some(t) = v["choices"][0]["delta"]["content"].as_str()
            {
                text.push_str(t);
                let now = clean(&text);
                JOBS.update(id, |j| j.text = now);
            }
        }
    }
    let text = clean(&text);
    if text.is_empty() {
        bail!("el modelo no ha contestado nada; prueba otra vez");
    }
    Ok(text)
}

/// Aquello por lo que se pregunta: cómo se llama y lo que se le cuenta al modelo.
pub fn subject(db: &Connection, user: i64, a: &About) -> Result<(String, String)> {
    match a {
        About::Recipe { recipe } => listed(db, user, recipe).map(|(n, s)| (n, format!("Pregunto por esta receta:\n{s}"))),
        About::Meal { day, meal } => dish(db, user, day, meal).map(|(n, s)| (n, format!("Pregunto por esta comida:\n{s}"))),
    }
}

/// Una receta de la lista, esté o no en el menú: lo mismo que enseña su ficha.
fn listed(db: &Connection, user: i64, id: &str) -> Result<(String, String)> {
    let (kcal, _) = crate::day_target(db, user)?;
    let r = menu::catalog(db, user, Local::now().naive_local(), kcal)?.into_iter().find(|r| r.choice.id == id).ok_or_else(|| anyhow!("esa receta ya no está"))?;
    let c = r.choice;
    let what = match c.meal.as_str() {
        "comida" | "cena" => "una comida o una cena",
        "desayuno" => "un desayuno",
        _ => "una merienda",
    };
    let mut s = format!("Receta: {}. Es para {what}{}.\n", c.name, if r.mine { ", y la ha añadido a mano a su lista" } else { "" });
    s += &match &r.next {
        Some((day, meal)) => format!("La tiene puesta en el menú: {meal} del {}.\n", date(day.parse()?)),
        None => "La está mirando en la lista de recetas: no la tiene puesta en el menú.\n".to_string(),
    };
    s += &format!("Una ración: {} kcal, {} g de proteína, {} g de hidratos, {} g de grasa, {} g de fibra. Se tarda {} minutos.\n", c.kcal, c.protein, r.carbs, r.fat, c.fiber, c.minutes);
    s += &format!("Ingredientes para una persona: {}.\n", r.needs.join(", "));
    s += &format!("Pasos: {}\n", r.steps.iter().enumerate().map(|(i, p)| format!("{}. {p}", i + 1)).collect::<Vec<_>>().join(" "));
    s += &if c.missing.is_empty() { "Lo tiene todo en casa.".to_string() } else { format!("Le falta en casa: {}.", c.missing.join(", ").to_lowercase()) };
    if r.disliked {
        s += "\nHa marcado que no le gusta este plato o algo de lo que lleva.";
    }
    Ok((c.name, s))
}

/// Una comida del menú: cómo se llama y todo lo que se sabe. Si en su lugar va otra cosa, manda esa, y la receta queda de
/// referencia.
fn dish(db: &Connection, user: i64, on: &str, meal: &str) -> Result<(String, String)> {
    let day: NaiveDate = on.parse()?;
    let (kcal, _) = crate::day_target(db, user)?;
    let m = menu::week(db, user, menu::monday(day), kcal)?.into_iter().find(|m| m.day == on && m.recipe.comida == meal).ok_or_else(|| anyhow!("esa comida no está en el menú"))?;
    let eaten: Vec<_> = agenda::eaten(db, user, day)?.into_iter().filter(|e| e.meal == meal).collect();
    let has = |k: Option<i64>, p: Option<f64>, c: Option<f64>, f: Option<f64>, fi: Option<f64>| {
        let g = |x: Option<f64>, w: &str| x.map(|x| format!("{x:.0} g de {w}"));
        let l: Vec<String> = [k.map(|k| format!("{k} kcal")), g(p, "proteína"), g(c, "hidratos"), g(f, "grasa"), g(fi, "fibra")].into_iter().flatten().collect();
        if l.is_empty() { "no se sabe lo que lleva".to_string() } else { l.join(", ") }
    };
    // Lo puesto en lugar de la receta o, si se apuntó sin más, lo comido en su lugar.
    let other: Vec<(String, Option<String>, String)> = match &m.custom {
        Some(c) => vec![(c.name.clone(), c.detail.clone(), has(c.kcal, c.protein, c.carbs, c.fat, c.fiber))],
        None if !eaten.is_empty() && !eaten.iter().any(|e| e.planned) => eaten.iter().map(|e| (e.name.clone(), e.detail.clone(), has(e.kcal, e.protein, e.carbs, e.fat, e.fiber))).collect(),
        None => Vec::new(),
    };
    let state = if m.skipped { "se la salta" } else if !eaten.is_empty() { "ya la ha comido" } else if m.done { "ya está hecha" } else { "aún no la ha comido" };
    let mut s = format!("Es {} del {} ({state}).\n", if meal == "desayuno" { "el desayuno".into() } else { format!("la {meal}") }, date(day));
    let name = if other.is_empty() { m.recipe.nombre.clone() } else { other.iter().map(|o| o.0.as_str()).collect::<Vec<_>>().join(", ") };
    for (n, detail, what) in &other {
        s += &format!("LO QUE COME ES: {n}{} ({what}). La pregunta es sobre esto.\n", detail.as_ref().map_or(String::new(), |d| format!(", es decir: {d}")));
    }
    if other.is_empty() {
        s += &format!("Receta: {}.\n", m.recipe.nombre);
    } else {
        s += &format!("NO va a hacer la receta que tenía en el menú, que era esta (solo de referencia): {}.\n", m.recipe.nombre);
    }
    let time = if m.leftover_of.is_some() { String::new() } else { format!(" Se tarda {} minutos.", m.recipe.minutos) };
    s += &format!("Una ración: {}.{time}\n", has(Some(m.kcal), Some(m.protein as f64), Some(m.carbs as f64), Some(m.fat as f64), Some(m.fiber as f64)));
    if other.is_empty() && let Some(of) = m.leftover_of.as_deref().and_then(|k| k.split_once('|')) {
        s += &format!("Son sobras de la {} del {}: ya está cocinada{}.\n", of.1, of.0, if m.adds.is_empty() { String::new() } else { format!(", y les añade {}", m.adds.join(", ").to_lowercase()) });
    }
    s += &format!("Ingredientes{}: {}.\n", if m.portions > 1 { format!(" para {} raciones", m.portions) } else { String::new() }, m.needs.join(", "));
    if !m.changed.is_empty() || m.parts.iter().any(|p| p.grams == 0.0) {
        s += "La ha ajustado a su gusto: los ingredientes ya son los suyos, pero los pasos son los de la receta original.\n";
    }
    s += &format!("Pasos: {}", m.recipe.pasos.iter().enumerate().map(|(i, p)| format!("{}. {p}", i + 1)).collect::<Vec<_>>().join(" "));
    if other.is_empty() && let Some(l) = menu::missing(db, Local::now().naive_local())?.get(&(on.to_string(), meal.to_string(), user)) {
        s += &if l.is_empty() { "\nLo tiene todo en casa.".to_string() } else { format!("\nLe falta en casa: {}.", l.join(", ").to_lowercase()) };
    }
    Ok((name, s))
}

/// Sin lo que se le escapa de markdown.
fn clean(t: &str) -> String {
    t.replace("**", "").lines().map(|l| l.trim_start_matches('#').trim_start_matches(' ').to_string()).collect::<Vec<_>>().join("\n").trim().to_string()
}

// ======================= El resumen de los datos =======================

const DAYS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

fn date(d: NaiveDate) -> String {
    format!("{} {} de {}", DAYS[d.weekday().num_days_from_monday() as usize], d.day(), MONTHS[d.month0() as usize])
}

fn n1(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

fn day_of(ts: i64) -> NaiveDate {
    walk::day(ts)
}

fn start_of(d: NaiveDate) -> i64 {
    // El día empieza a las 5:00.
    Local.from_local_datetime(&d.and_time(NaiveTime::from_hms_opt(walk::DAY_START_HOUR, 0, 0).expect("hora válida"))).earliest().map_or(0, |t| t.timestamp())
}

fn minutes(s: i64) -> String {
    let m = (s + 30) / 60;
    if m < 60 { format!("{m} min") } else { format!("{} h {} min", m / 60, m % 60) }
}

fn kind_name(kind: &str) -> String {
    match kind {
        "walk" => "caminar".into(),
        "run" => "correr".into(),
        "bike" => "bici".into(),
        k => train::exercise(k).map_or_else(|| k.to_string(), |e| e.name.to_lowercase()),
    }
}

fn activity(a: &Activity) -> String {
    let mut s = format!("{} {}", kind_name(&a.kind), minutes(a.seconds));
    if let Some(m) = a.meters.filter(|m| *m > 0.0) {
        s += &format!(", {} km", n1(m / 1000.0).replace(",0", ""));
    }
    if !a.sets.is_empty() {
        let unit = if train::exercise(&a.kind).is_some_and(|e| e.unit == "seconds") { "segundos" } else { "repeticiones" };
        let n = a.sets.len();
        let list = a.sets.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
        s += &if n == 1 { format!(", 1 serie de {list} {unit}") } else { format!(", {n} series de {list} {unit}") };
    }
    if a.source == "treadmill" {
        s += ", en la cinta";
    }
    s
}

/// (nombre, resumen). Cada parte por separado: si una falla, las demás siguen.
pub fn summary(db: &Connection, user: i64) -> (String, String) {
    let Some(u) = db::users(db).ok().and_then(|l| l.into_iter().find(|u| u.id == user)) else { return ("el usuario".into(), "Aún no hay perfil.".into()) };
    let now = Local::now();
    let today = walk::day_of(now.naive_local());
    let all = walk::all(db, user).unwrap_or_default();
    let mut out = vec![format!("Ahora: {}, {:02}:{:02}.", date(today), now.hour(), now.minute())];
    let mut part = |title: &str, f: &dyn Fn() -> Result<String>| match f() {
        Ok(t) if !t.trim().is_empty() => out.push(format!("## {title}\n{}", t.trim_end())),
        Ok(_) => {}
        Err(e) => out.push(format!("## {title}\n(no se ha podido leer: {e:#})")),
    };

    part("Perfil", &|| {
        let age = db::age_at(&u.birth_date, now.timestamp())?;
        let (kcal, protein) = crate::day_target(db, user)?;
        Ok(format!(
            "{}, {}, {age} años, {} cm. Referencia de comida al día: {kcal:.0} kcal y {protein:.0} g de proteína (Mifflin-St Jeor, actividad ligera, con algo de déficit si el IMC pasa de 25).",
            u.name,
            if matches!(u.sex, kfitness_core::body::Sex::Male) { "hombre" } else { "mujer" },
            u.height_cm
        ))
    });

    part("Peso", &|| {
        let w: Vec<_> = db::measurements(db)?.into_iter().filter(|m| m.user_id == Some(user)).collect();
        let Some(last) = w.last() else { return Ok("Aún no se ha pesado.".into()) };
        let h = u.height_cm / 100.0;
        let mut s = format!("Último: {} kg el {} (IMC {}", n1(last.weight), date(day_of(last.timestamp)), n1(last.weight / (h * h)));
        if let Some(c) = last.composition.as_ref().filter(|c| c.fat > 0.0) {
            s += &format!(", grasa {} % según la báscula", n1(c.fat));
        }
        s += ").";
        let mean = |from: i64, to: i64| {
            let v: Vec<f64> = w.iter().filter(|m| m.timestamp > from && m.timestamp <= to).map(|m| m.weight).collect();
            (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
        };
        let t = now.timestamp();
        if let (Some(a), Some(b)) = (mean(t - 7 * 86400, t), mean(t - 14 * 86400, t - 7 * 86400)) {
            s += &format!(" Media de los últimos 7 días: {} kg; de los 7 anteriores: {} kg.", n1(a), n1(b));
        }
        let first = &w[0];
        s += &format!(" Primera pesada: {} kg el {}.", n1(first.weight), date(day_of(first.timestamp)));
        let recent: Vec<String> = w.iter().rev().take(14).rev().map(|m| format!("{} {}", day_of(m.timestamp).format("%d/%m"), n1(m.weight))).collect();
        s += &format!("\nÚltimas pesadas (kg): {}.", recent.join("; "));
        let goal = crate::goal_weight(db, user);
        if let Some(g) = goal {
            s += &format!("\nPeso objetivo: {} kg.", n1(g));
        }
        let scale: Vec<(i64, f64)> = w.iter().map(|m| (m.timestamp, m.weight)).collect();
        match kfitness_core::forecast::trend(&kfitness_core::forecast::daily(&scale), today, goal) {
            Some(t) => {
                s += &format!("\nTendencia de las últimas 4 semanas: {} kg a la semana; a este ritmo, unos {} kg dentro de 4 semanas.", n1(t.per_week), n1(t.in_four));
                if let Some(e) = t.eta {
                    s += &format!(" Llegaría al objetivo hacia el {}.", date(e));
                }
                if t.stalled {
                    s += " Lleva 3 semanas casi sin moverse (estancado).";
                }
                if t.fast {
                    s += " Baja demasiado deprisa: más del 1 % del peso a la semana.";
                } else if t.early && -t.per_week > t.now * 0.01 {
                    s += " Son las primeras semanas: lo que baja tan deprisa es sobre todo agua, y el ritmo de verdad será más lento.";
                }
            }
            None => s += "\nAún no hay pesadas suficientes para ver la tendencia (hacen falta 2 semanas y 6 días con pesada).",
        }
        Ok(s)
    });

    part("Cintura", &|| {
        let l = waist::all(db, user)?;
        let due = waist::due(&l, today);
        let Some(last) = l.last() else { return Ok("Aún no se la ha medido (se mide una vez a la semana con cinta métrica).".into()) };
        let r = waist::ratio(last.cm, u.height_cm);
        let (a, b) = waist::limits(matches!(u.sex, kfitness_core::body::Sex::Male));
        Ok(format!(
            "Última: {} cm el {}; cintura/altura {} (lo recomendado, menos de 0,5). OMS: riesgo desde {a:.0} cm, alto desde {b:.0}. Todas: {}.{}",
            n1(last.cm),
            date(day_of(last.ts)),
            format!("{r:.2}").replace('.', ","),
            l.iter().map(|w| format!("{} {}", day_of(w.ts).format("%d/%m"), n1(w.cm))).collect::<Vec<_>>().join("; "),
            if due { " Esta semana toca medirla." } else { "" }
        ))
    });

    part("Tensión", &|| {
        let r = pressure::all(db, user)?;
        if r.is_empty() {
            return Ok("Aún no se la ha tomado.".into());
        }
        let mut s = String::new();
        if let Some(m) = pressure::recent(&r) {
            s += &format!("Media de las dos últimas semanas con tomas: {}/{} ({}). ", m.0, m.1, match pressure::level(m) {
                pressure::Level::Normal => "normal en casa",
                pressure::Level::Borderline => "un poco por encima de lo ideal",
                pressure::Level::High => "alta para tomas en casa: 135/85 o más",
            });
        }
        let ses = pressure::sessions(&r);
        let l: Vec<String> = ses.iter().rev().take(10).rev().map(|x| format!("{} {}/{}{}", Local.timestamp_opt(x.ts, 0).earliest().map_or(String::new(), |t| t.format("%d/%m %H:%M").to_string()), x.systolic, x.diastolic, x.pulse.map_or(String::new(), |p| format!(" pulso {p}")))).collect();
        s += &format!("Últimas veces: {}.", l.join("; "));
        s += " Se la toma dos mañanas a la semana, con dos tomas seguidas.";
        if pressure::due(&r, now.timestamp()) > 0 {
            s += " Ahora toca.";
        } else {
            s += &format!(" La próxima, el {}.", pressure::upcoming(&r, now.timestamp()).format("%d/%m"));
        }
        Ok(s)
    });

    part("Hoy", &|| {
        let Some(a) = agenda::get(db, user, now.naive_local())? else { return Ok("Aún no tiene plan: falta hacer las preguntas y pruebas del principio (Ejercicio → Mi plan).".into()) };
        let mut s = String::new();
        if a.slots.is_empty() {
            s += "Hoy es día de descanso.\n";
        }
        for sl in &a.slots {
            let state = if sl.done { "hecho".to_string() } else if sl.skip { "hoy no".to_string() } else if sl.items.is_empty() { sl.km.map_or_else(|| format!("lleva {} de {} min", sl.walked, sl.minutes), |k| format!("lleva {} de {} km", n1(sl.km_done), n1(k))) } else { format!("quedan {} de {} ejercicios", sl.left.len(), sl.items.len()) };
            let how = match sl.how {
                "run" => " (corriendo)",
                "bike" => " (en bici)",
                _ => "",
            };
            s += &format!("- {}{how} a las {:02}:{:02}, {}: {state}.", if sl.id == "cinta" { "Caminar" } else { "Tabla" }, sl.at / 60, sl.at % 60, sl.km.map_or_else(|| format!("{} min", sl.minutes), |k| format!("{} km", n1(k))));
            if !sl.names.is_empty() {
                s += &format!(" Ejercicios: {}.", sl.names.join(", "));
            }
            s += "\n";
        }
        if let Some(l) = &a.load {
            s += &format!("En los dos días que acaban {} ha andado {}, y el plan pedía {}: es un salto grande, y eso carga rodillas y pies.\n", if l.today { "hoy" } else { "ayer" }, minutes(l.minutes * 60), minutes(l.planned * 60));
        }
        if a.away {
            s += "Está de viaje: el ejercicio de hoy es opcional, la racha está congelada y lo que haga suma.\n";
        }
        if a.ill {
            s += "Hoy ha dicho que no se encuentra bien.\n";
        }
        s += &format!(
            "Racha: {} días seguidos haciendo lo del día (la mejor, {}). Comodín de la semana: {}. Esta semana: {}.",
            a.streak,
            a.best,
            if a.joker { "le queda" } else { "gastado" },
            a.week
                .iter()
                .map(|(d, st)| format!("{} {}", d.parse::<NaiveDate>().map_or(d.clone(), |d| DAYS[d.weekday().num_days_from_monday() as usize].to_string()), match st {
                    agenda::State::Done => "hecho",
                    agenda::State::Missed => "sin hacer",
                    agenda::State::Ill => "malo",
                    agenda::State::Away => "de viaje",
                    agenda::State::Rest => "descanso",
                    agenda::State::Joker => "pagado con el comodín",
                    agenda::State::Open => "pendiente",
                }))
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(s)
    });

    part("Plan de la semana", &|| {
        let Some(w) = agenda::week(db, user, today)? else { return Ok(String::new()) };
        let mut s = format!("Semana {} del plan{}.", w.number, if w.easy { ", de descarga (más suave)" } else { "" });
        if w.retest {
            s += " Toca repetir las pruebas.";
        }
        for d in &w.days {
            let tasks: Vec<String> = d.tasks.iter().map(|t| format!("{}{}", if t.minutes > 0 { t.km.map_or_else(|| format!("{} {} min", t.name.to_lowercase(), t.minutes), |k| format!("{} {} km", t.name.to_lowercase(), n1(k))) } else { t.name.to_lowercase() }, if t.done { " (hecho)" } else { "" })).collect();
            let name = d.date.parse::<NaiveDate>().map_or(d.date.clone(), date);
            s += &format!("\n- {name}: {}{}", d.title, if tasks.is_empty() { String::new() } else { format!(": {}", tasks.join(", ")) });
        }
        if !kfitness_core::injury::bike(db) {
            s += "\nNo hace bici: no se la propongas.";
        }
        Ok(s)
    });

    part("Ejercicio de los últimos 14 días", &|| {
        let from = start_of(today - Days::new(13));
        let mut s = String::new();
        let mut last = None;
        for a in all.iter().filter(|a| a.ts >= from) {
            let d = day_of(a.ts);
            if last != Some(d) {
                s += &format!("\n- {}:", date(d));
                last = Some(d);
            }
            s += &format!(" {};", activity(a));
        }
        Ok(if s.is_empty() { "Nada apuntado.".into() } else { s.trim_start().to_string() })
    });

    part("Lesiones", &|| {
        let v = kfitness_core::injury::view(db, user, today)?;
        let mut l: Vec<String> = v.now.iter().map(|i| format!("{}: {} desde el {}{}", i.name, if i.pain == 2 { "duele mucho" } else { "molesta" }, i.since, if i.doctor { "; conviene que lo consulte con un médico" } else { "" })).collect();
        l.extend(v.back.iter().map(|b| format!("{b}: recién curado, unos días más suaves")));
        Ok(if l.is_empty() { String::new() } else { format!("El plan ya está adaptado a esto; no propongas nada que lo cargue.\n- {}", l.join("\n- ")) })
    });

    part("Estiramientos y agujetas", &|| {
        let mut s = match stretch::stats(db, user, today, 14)? {
            Some(x) if x.times > 0 => format!("En 14 días ha estirado {} veces, {} en total.", x.times, minutes(x.seconds)),
            _ => "No ha estirado en los últimos 14 días (es opcional).".into(),
        };
        let a = stretch::sore(db, user, today)?;
        if !a.is_empty() {
            let l: Vec<_> = a.iter().map(|(z, n)| format!("{z} ({})", if *n > 1 { "duele mucho" } else { "agujetas" })).collect();
            s += &format!(" Hoy le duele: {}.", l.join(", "));
        }
        Ok(s)
    });

    part("Totales", &|| {
        let st = progress::stats(db, &all, today, 30)?;
        let t = &st.totals;
        let mut s = format!("Últimos 30 días: {} días con ejercicio, {} en total, {} km, {} series.", t.days, minutes(t.seconds), n1(t.km), t.sets);
        if let Some(b) = &st.before {
            s += &format!(" Los 30 anteriores: {} días, {}, {} km.", b.days, minutes(b.seconds), n1(b.km));
        }
        let route = walk::current(db, user);
        let km = walk::progress(&all).get(route.id.as_str()).copied().unwrap_or(0.0);
        s += &format!("\nRuta virtual: {}, lleva {} de {} km.", route.name, n1(km), n1(route.len()));
        Ok(s)
    });

    part("Tiempo sentado al PC", &|| {
        let mut l = Vec::new();
        for i in (0..7).rev() {
            let d = today - Days::new(i);
            let (from, to) = (start_of(d), start_of(d + Days::new(1)));
            let (total, longest) = sitting::summary(db, from, to)?;
            if total > 0 {
                l.push(format!("{}: {} sentado, el rato más largo {}, {} veces en pie", if i == 0 { "hoy".to_string() } else { date(d) }, minutes(total), minutes(longest), sitting::stands(db, from, to)?));
            }
        }
        Ok(if l.is_empty() { String::new() } else { format!("Avisa de levantarse cada {} min.\n- {}", settings::number(db, "limit").unwrap_or(50 * 60) / 60, l.join("\n- ")) })
    });

    part("Comida de hoy", &|| {
        let (kcal, _) = crate::day_target(db, user)?;
        let meals = menu::week(db, user, menu::monday(today), kcal)?;
        let eaten = agenda::eaten(db, user, today)?;
        let mut s = String::new();
        for m in meals.iter().filter(|m| m.day == today.to_string()) {
            let st = if m.skipped { "se la salta" } else if eaten.iter().any(|e| e.meal == m.recipe.comida) { "comida" } else { "pendiente" };
            match &m.custom {
                Some(c) => s += &format!("- {}: {} en vez de {}{}, {st}.\n", m.recipe.comida, c.name, m.recipe.nombre, c.kcal.map_or(String::new(), |k| format!(" ({k} kcal)"))),
                None => s += &format!("- {}: {} ({} kcal, {} g de proteína, {} g de fibra), {st}.\n", m.recipe.comida, m.recipe.nombre, m.kcal, m.protein, m.fiber),
            }
        }
        let total: i64 = eaten.iter().filter_map(|e| e.kcal).sum();
        let (prot, fib): (f64, f64) = (eaten.iter().filter_map(|e| e.protein).sum(), eaten.iter().filter_map(|e| e.fiber).sum());
        let l: Vec<String> = eaten.iter().map(|e| format!("{} ({}){}", e.name, e.meal, e.kcal.map_or(String::new(), |k| format!(" {k} kcal"))).to_string()).collect();
        let (_, ptarget) = crate::day_target(db, user)?;
        s += &format!(
            "Apuntado hoy: {}. Total: {total} de {kcal:.0} kcal; proteína {prot:.0} de {ptarget:.0} g; fibra {fib:.0} de {:.0} g (de lo que se sabe).",
            if l.is_empty() { "nada".to_string() } else { l.join("; ") },
            menu::FIBER
        );
        let mut week = Vec::new();
        for i in (1..=7).rev() {
            let d = today - Days::new(i);
            let e = agenda::eaten(db, user, d)?;
            if !e.is_empty() {
                week.push(format!("{} {} kcal ({} cosas apuntadas)", date(d), e.iter().filter_map(|x| x.kcal).sum::<i64>(), e.len()));
            }
        }
        if !week.is_empty() {
            s += &format!("\nLo apuntado los 7 días anteriores (lo que no apuntó no cuenta): {}.", week.join("; "));
        }
        let tomorrow = (today + Days::new(1)).to_string();
        let next = if today.weekday().num_days_from_monday() == 6 { menu::week(db, user, menu::monday(today + Days::new(1)), kcal).unwrap_or_default() } else { meals };
        let t: Vec<String> = next.iter().filter(|m| m.day == tomorrow && !m.skipped).map(|m| format!("{}: {}", m.recipe.comida, m.custom.as_ref().map_or(&m.recipe.nombre, |c| &c.name))).collect();
        if !t.is_empty() {
            s += &format!("\nMenú de mañana: {}.", t.join("; "));
        }
        Ok(s)
    });

    part("Gustos y lo que hay en casa", &|| {
        let d = menu::dislikes(db, user)?;
        let foods: std::collections::HashMap<String, String> = menu::foods().into_iter().map(|f| (f.id, f.name)).collect();
        let no: Vec<String> = d.ingredients.iter().map(|i| foods.get(i).cloned().unwrap_or_else(|| i.clone()).to_lowercase()).chain(d.recipes.iter().map(|r| menu::recipe(r).map_or(r.clone(), |x| x.nombre.clone()))).collect();
        let home: Vec<String> = menu::stock(db, today)?.into_iter().map(|s| format!("{}{}", s.name.to_lowercase(), s.left.map_or(String::new(), |l| if l < 0 { " (caducado)".into() } else if l <= 2 { " (caduca pronto)".into() } else { String::new() }))).collect();
        Ok(format!(
            "No le gusta: {}.\nEn casa: {}.",
            if no.is_empty() { "nada apuntado".into() } else { no.join(", ") },
            if home.is_empty() { "nada apuntado".into() } else { home.join(", ") }
        ))
    });

    part("La semana pasada (de lunes a domingo)", &|| {
        let Some(w) = crate::weekly::get(db, user, true)? else { return Ok(String::new()) };
        let (l, b) = (&w.last, &w.before);
        Ok(format!(
            "{} días con ejercicio ({} la anterior), {} min ({} la anterior), {} km, {} días de tabla. Peso medio: {} (la anterior: {}). Lo mejor: {} Por mejorar: {}",
            l.active_days, b.active_days, l.minutes, b.minutes, n1(l.km), l.strength,
            l.weight.map_or("sin pesadas".into(), |x| format!("{} kg", n1(x))), b.weight.map_or("sin pesadas".into(), |x| format!("{} kg", n1(x))),
            w.best, w.improve
        ))
    });

    part("Logros", &|| {
        let goals = progress::goals(db, user, &all, today)?;
        let mut got: Vec<_> = goals.iter().filter(|g| g.date.is_some()).collect();
        got.sort_by(|a, b| b.date.cmp(&a.date));
        let mut near: Vec<_> = goals.iter().filter(|g| g.date.is_none() && !g.is_secret() && g.target > 0.0).collect();
        near.sort_by(|a, b| (b.now / b.target).total_cmp(&(a.now / a.target)));
        let mut s = format!("Conseguidos {} de {}.", got.len(), goals.len());
        if !got.is_empty() {
            s += &format!(" Los últimos: {}.", got.iter().take(8).map(|g| format!("{} ({})", g.title, g.date.as_deref().unwrap_or(""))).collect::<Vec<_>>().join("; "));
        }
        if !near.is_empty() {
            s += &format!(" Los más cerca: {}.", near.iter().take(5).map(|g| format!("{} ({} de {} {})", g.title, n1(g.now).replace(",0", ""), n1(g.target).replace(",0", ""), g.unit)).collect::<Vec<_>>().join("; "));
        }
        Ok(s)
    });

    (u.name.clone(), out.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_chat_each_day_but_not_at_midnight() {
        let at = |d, h, m| Local.with_ymd_and_hms(2027, 3, d, h, m, 0).unwrap().timestamp();
        assert!(!over(at(1, 23, 55), at(2, 0, 2)), "hablando a medianoche sigue");
        assert!(!over(at(1, 23, 0), at(2, 1, 30)));
        assert!(over(at(1, 22, 0), at(2, 10, 0)), "a la mañana siguiente, otra");
        assert!(!over(at(1, 9, 0), at(1, 22, 0)), "el mismo día, la misma");
    }

    #[test]
    fn sets_are_clear() {
        let a = Activity { kind: "sentadilla".into(), ts: 0, seconds: 60, meters: None, incline: None, resistance: None, sets: vec![4], planned: false, source: "camera".into(), route: None, played: 0.0 };
        assert!(activity(&a).ends_with("1 serie de 4 repeticiones"), "{}", activity(&a));
        assert!(activity(&Activity { sets: vec![10, 10, 8], ..a }).ends_with("3 series de 10, 10, 8 repeticiones"));
    }

    #[test]
    fn a_recipe_of_the_list_goes_whole() {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let u = db::save_user(&c, &db::UserInput { id: None, name: "A".into(), sex: kfitness_core::body::Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap().id;
        let about = |v: Value| subject(&c, u, &serde_json::from_value(v).unwrap());
        let (name, s) = about(json!({ "recipe": "curry_garbanzos" })).unwrap();
        assert!(s.starts_with(&format!("Pregunto por esta receta:\nReceta: {name}.")), "{s}");
        assert!(["g de proteína", "Ingredientes para una persona: ", "garbanzos", "Pasos: 1. ", "en casa"].iter().all(|x| s.contains(x)), "{s}");
        assert!(about(json!({ "recipe": "no-existe" })).is_err());
        // Una comida del menú sigue yendo por su día.
        let today = kfitness_core::walk::today().to_string();
        assert!(about(json!({ "day": today, "meal": "cena" })).unwrap().1.starts_with("Pregunto por esta comida:\nEs la cena"));
    }

    #[test]
    fn no_markdown() {
        assert_eq!(clean("## Hola\n**Bien** hecho\n- uno"), "Hola\nBien hecho\n- uno");
    }
}
