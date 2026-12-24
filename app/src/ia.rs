//! Calcula lo que se ha comido a partir de lo que se escribe («2 huevos y calabacín rebozado»).
//!
//! El modelo de texto del PC (Qwen4 por Llama-Swap, con turno de GPU Swap) solo separa los alimentos y estima los
//! gramos. Las calorías salen de la tabla del recetario cuando el alimento está en ella; si no, de lo que diga el modelo.
//! Si GPU Swap no está en marcha, se sigue sin turno; si Llama-Swap no contesta, se arranca.
//! Servidor (Llama-Swap u Ollama), modelo y turno de GPU Swap se eligen en Ajustes → IA (`Config`).
//! También escribe una receta a partir de lo que se cuenta de ella (`DRAFTS`), con los mismos alimentos y valores.

use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

use anyhow::{Result, anyhow, bail};
use kfitness_core::{menu, rewards, settings};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

const GPU_SWAP: &str = "http://127.0.0.1:8095";
const LLAMA: &str = "http://127.0.0.1:8082";
const MODEL: &str = "strata-qwen4-35b-a3b-shared:nothink";
const LAUNCHER: &str = r"E:\K-Lab\Motores\Llama-Swap\Llama-Swap.vbs";
const KEY: &str = "ia";

/// Con qué modelo se habla. Llama-Swap y Ollama entienden los dos la API de OpenAI (`/v1/...`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// "llama-swap" u "ollama".
    pub kind: String,
    pub url: String,
    pub model: String,
    /// Lo que lo arranca si no contesta; vacío, no se arranca.
    pub start: String,
    /// Pedir turno de la gráfica a GPU Swap antes de usar el modelo.
    pub gpu_swap: bool,
    pub gpu_url: String,
    /// Lo que se le pide a GPU Swap, y con qué prioridad: "inmediata", "rapida" o "fondo".
    pub resource: String,
    pub priority: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            kind: "llama-swap".into(), url: LLAMA.into(), model: MODEL.into(), start: LAUNCHER.into(),
            gpu_swap: true, gpu_url: GPU_SWAP.into(), resource: "qwen4".into(), priority: "rapida".into(),
        }
    }
}

static CONFIG: std::sync::LazyLock<RwLock<Config>> = std::sync::LazyLock::new(Default::default);

pub fn config() -> Config {
    CONFIG.read().clone()
}

/// Al arrancar, lo guardado.
pub fn load(db: &rusqlite::Connection) {
    if let Some(c) = kfitness_core::settings::text(db, KEY).and_then(|t| serde_json::from_str(&t).ok()) {
        *CONFIG.write() = c;
    }
}

pub fn save(db: &rusqlite::Connection, mut c: Config) -> Result<()> {
    let web = |u: &str| u.starts_with("http://") || u.starts_with("https://");
    c.url = c.url.trim().trim_end_matches('/').trim_end_matches("/v1").to_string();
    c.gpu_url = c.gpu_url.trim().trim_end_matches('/').to_string();
    (c.model, c.start, c.resource) = (c.model.trim().into(), c.start.trim().into(), c.resource.trim().into());
    if !["llama-swap", "ollama"].contains(&c.kind.as_str()) || !web(&c.url) || (c.gpu_swap && !web(&c.gpu_url)) {
        bail!("la dirección tiene que empezar por http:// o https://");
    }
    if c.model.is_empty() {
        bail!("elige un modelo");
    }
    if !["inmediata", "rapida", "fondo"].contains(&c.priority.as_str()) {
        bail!("esa prioridad no existe");
    }
    kfitness_core::settings::set_text(db, KEY, &serde_json::to_string(&c)?)?;
    *CONFIG.write() = c;
    Ok(())
}

/// Una línea de la prueba de conexión.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub ok: bool,
    pub text: String,
}

/// Prueba la conexión con lo que hay en el formulario, guardado o no: servidor, modelo, GPU Swap y una respuesta corta.
pub async fn test(mut c: Config) -> Vec<Check> {
    c.url = c.url.trim().trim_end_matches('/').trim_end_matches("/v1").to_string();
    c.gpu_url = c.gpu_url.trim().trim_end_matches('/').to_string();
    let mut out = Vec::new();
    let mut say = |ok: bool, text: String| out.push(Check { ok, text });
    let Ok(http) = reqwest::Client::builder().timeout(Duration::from_secs(240)).build() else { return out };
    let name = if c.kind == "ollama" { "Ollama" } else { "Llama-Swap" };
    let started = std::time::Instant::now();
    if let Err(e) = ensure_with(&http, &c).await {
        say(false, format!("{e:#}"));
        return out;
    }
    say(true, format!("{name} contesta en {}", c.url));
    match models(&c.url).await {
        Ok(l) if l.contains(&c.model) => say(true, format!("Tiene el modelo {}", c.model)),
        Ok(l) => say(false, format!("No tiene el modelo «{}» ({} modelos disponibles)", c.model, l.len())),
        Err(e) => say(false, format!("No da la lista de modelos: {e:#}")),
    }
    let turn = if c.gpu_swap {
        let up = http.get(format!("{}/estado", c.gpu_url)).timeout(Duration::from_secs(3)).send().await.is_ok_and(|r| r.status().is_success());
        if !up {
            say(false, format!("GPU Swap no contesta en {}: se sigue sin turno", c.gpu_url));
        }
        match Turn::ask_with(&http, &c).await {
            Ok(t) => {
                if up {
                    say(true, format!("GPU Swap da turno para «{}»", c.resource));
                }
                Some(t)
            }
            Err(e) => {
                say(false, format!("GPU Swap: {e:#}"));
                return out;
            }
        }
    } else {
        None
    };
    let asked = std::time::Instant::now();
    let body = json!({ "model": c.model, "messages": [{ "role": "user", "content": "Contesta solo con la palabra: hola" }], "max_tokens": 20, "temperature": 0.0 });
    let r = http.post(format!("{}/v1/chat/completions", c.url)).json(&body).send().await;
    match r {
        Ok(r) if r.status().is_success() => {
            let v: Value = r.json().await.unwrap_or_default();
            let text = v["choices"][0]["message"]["content"].as_str().unwrap_or_default().trim().chars().take(40).collect::<String>();
            say(true, format!("Responde «{text}» en {:.1} s ({:.1} s en total, con la carga)", asked.elapsed().as_secs_f64(), started.elapsed().as_secs_f64()));
        }
        Ok(r) => say(false, format!("El modelo ha contestado con un error ({})", r.status())),
        Err(e) => say(false, format!("No hay respuesta del modelo: {e}")),
    }
    if let Some(t) = turn {
        t.release(&http).await;
    }
    out
}

/// Los modelos que ofrece el servidor de `url`.
pub async fn models(url: &str) -> Result<Vec<String>> {
    let url = url.trim().trim_end_matches('/').trim_end_matches("/v1");
    let http = reqwest::Client::builder().timeout(Duration::from_secs(5)).build()?;
    let v: Value = http.get(format!("{url}/v1/models")).send().await.map_err(|_| anyhow!("no contesta nadie en {url}"))?.error_for_status()?.json().await?;
    let mut out: Vec<String> = v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(str::to_string)).collect();
    out.sort();
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bite {
    pub name: String,
    /// Del recetario, si lo es.
    pub food: Option<String>,
    pub grams: f64,
    pub kcal100: f64,
    pub protein100: f64,
    pub carbs100: f64,
    pub fat100: f64,
    pub fiber100: f64,
    /// Si se come por piezas: cómo se llama una, y varias, y lo que pesa cada una.
    pub unit: Option<Unit>,
    /// El premio de la tienda que es, si lo es (una pizza, un donut…).
    pub reward: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub one: String,
    pub many: String,
    pub grams: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Guess {
    Working { step: String },
    /// `title`: un nombre corto para lo comido, para cuando no se ha puesto.
    Done { items: Vec<Bite>, title: String },
    Error { error: String },
}

pub static GUESSES: std::sync::LazyLock<Guesses> = std::sync::LazyLock::new(Guesses::default);

#[derive(Default)]
pub struct Guesses {
    next: AtomicU64,
    jobs: Mutex<HashMap<u64, Guess>>,
}

impl Guesses {
    fn set(&self, id: u64, g: Guess) {
        self.jobs.lock().insert(id, g);
    }

    pub fn get(&self, id: u64) -> Option<Guess> {
        self.jobs.lock().get(&id).cloned()
    }

    /// Empieza a calcular y devuelve el número con el que preguntar después.
    /// El mismo texto da siempre lo mismo: lo ya calculado se guarda, y no se vuelve a preguntar al modelo.
    pub fn start(&'static self, handle: AppHandle, text: String) -> Result<u64, String> {
        let text = text.trim().to_string();
        if text.is_empty() || text.chars().count() > 300 {
            return Err("escribe qué has comido, en pocas palabras".into());
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut jobs = self.jobs.lock();
            // Solo los últimos: no hace falta guardarlos.
            jobs.retain(|k, _| *k + 20 > id);
            jobs.insert(id, Guess::Working { step: "Preparando".into() });
        }
        let known = saved(&handle.state::<crate::App>().db.lock()).find(&text);
        if let Some((items, title)) = known {
            self.set(id, Guess::Done { items, title });
            return Ok(id);
        }
        tauri::async_runtime::spawn(async move {
            let said = text.clone();
            let mut res = crate::log::guarded(async move { guess(&said, &|s: &str| self.set(id, Guess::Working { step: s.into() })).await }).await;
            if let Ok((items, title)) = &mut res
                && !items.is_empty()
            {
                let app = handle.state::<crate::App>();
                let db = app.db.lock();
                let mut s = saved(&db);
                s.same_foods(&text, items);
                s.add(&text, items, title);
                // Si no se puede guardar, se calculará otra vez: no es un fallo.
                let _ = serde_json::to_string(&s).map(|t| settings::set_text(&db, SAVED, &t));
            }
            self.set(id, match res {
                Ok((items, title)) => Guess::Done { items, title },
                Err(e) => Guess::Error { error: format!("{e:#}") },
            });
        });
        Ok(id)
    }
}

/// Lo ya calculado, en los ajustes de la base.
const SAVED: &str = "food-guesses";
const KEEP: usize = 500;

/// `with`: con qué modelo e instrucciones. Si cambian, lo guardado ya no vale. Lo último, al final.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    with: String,
    list: Vec<(String, Vec<Bite>, String)>,
    /// Lo que no está en la tabla, con lo que se dijo la primera vez: por 100 g y lo que pesa una pieza.
    #[serde(default)]
    foods: Vec<(String, Bite)>,
}

impl Saved {
    fn find(&self, text: &str) -> Option<(Vec<Bite>, String)> {
        let k = plain(text);
        self.list.iter().find(|x| x.0 == k).map(|x| (x.1.clone(), x.2.clone()))
    }

    /// Un alimento que no está en la tabla lleva siempre lo mismo, se escriba como se escriba («2 churros», «dos churros»).
    fn same_foods(&mut self, text: &str, items: &mut [Bite]) {
        let text = plain(text);
        for b in items.iter_mut().filter(|b| b.food.is_none()) {
            let k = plain(&b.name).split(' ').map(|w| w.trim_end_matches('s')).collect::<Vec<_>>().join(" ");
            let Some((_, first)) = self.foods.iter().find(|x| x.0 == k) else {
                self.foods.push((k, b.clone()));
                let extra = self.foods.len().saturating_sub(KEEP);
                self.foods.drain(..extra);
                continue;
            };
            // Las mismas piezas, con el peso de entonces; si ha dicho los gramos, los suyos.
            let said = text.split(|c: char| !c.is_ascii_digit()).any(|n| n == b.grams.to_string());
            if let (Some(now), Some(then), false) = (&b.unit, &first.unit, said) {
                b.grams = ((b.grams / now.grams * 2.0).round().max(1.0) / 2.0 * then.grams).round();
            }
            if first.unit.is_some() {
                b.unit = first.unit.clone();
            }
            (b.kcal100, b.protein100, b.carbs100, b.fat100, b.fiber100) = (first.kcal100, first.protein100, first.carbs100, first.fat100, first.fiber100);
        }
    }

    fn add(&mut self, text: &str, items: &[Bite], title: &str) {
        let k = plain(text);
        self.list.retain(|x| x.0 != k);
        self.list.push((k, items.to_vec(), title.into()));
        let extra = self.list.len().saturating_sub(KEEP);
        self.list.drain(..extra);
    }
}

fn saved(db: &rusqlite::Connection) -> Saved {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (config().model, prompt()).hash(&mut h);
    let with = format!("{:x}", h.finish());
    settings::text(db, SAVED).and_then(|t| serde_json::from_str::<Saved>(&t).ok()).filter(|s| s.with == with).unwrap_or(Saved { with, list: vec![], foods: vec![] })
}

/// Sin mayúsculas, tildes, puntuación ni espacios de más: «Café  cortado.» es «cafe cortado». La coma decimal se queda.
fn plain(text: &str) -> String {
    let t: Vec<char> = text.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).collect();
    let digit = |i: Option<usize>| i.and_then(|i| t.get(i)).is_some_and(char::is_ascii_digit);
    let s: String = t.iter().enumerate().map(|(i, &c)| match c {
        ',' | '.' if digit(i.checked_sub(1)) && digit(Some(i + 1)) => ',',
        ',' | '.' | ';' | ':' | '!' | '?' | '¡' | '¿' => ' ',
        c => c,
    }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn guess(text: &str, step: &(dyn Fn(&str) + Sync)) -> Result<(Vec<Bite>, String)> {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(240)).build()?;
    step("Despertando el modelo del PC");
    ensure_llama(&http).await?;
    step("Esperando turno de la gráfica");
    let turn = Turn::ask(&http).await?;
    step("Calculando");
    let res = ask_model(&http, text, &turn.cut).await;
    turn.release(&http).await;
    res
}

/// Llama-Swap responde, o se arranca y se le espera un minuto.
pub(crate) async fn ensure_llama(http: &reqwest::Client) -> Result<()> {
    ensure_with(http, &config()).await
}

async fn ensure_with(http: &reqwest::Client, c: &Config) -> Result<()> {
    let name = if c.kind == "ollama" { "Ollama" } else { "Llama-Swap" };
    let up = || async { http.get(format!("{}/v1/models", c.url)).timeout(Duration::from_secs(3)).send().await.is_ok_and(|r| r.status().is_success()) };
    if up().await {
        return Ok(());
    }
    let start = std::path::Path::new(&c.start);
    if c.start.is_empty() || !start.exists() {
        bail!("el modelo del PC ({name}) no está en marcha");
    }
    let script = start.extension().is_some_and(|e| e.eq_ignore_ascii_case("vbs"));
    if script { std::process::Command::new("wscript.exe").arg(start).spawn()? } else { std::process::Command::new(start).spawn()? };
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if up().await {
            return Ok(());
        }
    }
    bail!("el modelo del PC ({name}) no ha arrancado")
}

/// Turno de GPU Swap. Sin GPU Swap en marcha, se sigue sin él.
pub(crate) struct Turn {
    id: Option<String>,
    url: String,
    pub(crate) cut: std::sync::Arc<AtomicBool>,
    done: std::sync::Arc<AtomicBool>,
}

impl Turn {
    pub(crate) async fn ask(http: &reqwest::Client) -> Result<Turn> {
        Self::ask_with(http, &config()).await
    }

    async fn ask_with(http: &reqwest::Client, c: &Config) -> Result<Turn> {
        let none = Turn { id: None, url: String::new(), cut: Default::default(), done: Default::default() };
        if !c.gpu_swap {
            return Ok(none);
        }
        let gpu_swap = c.gpu_url.as_str();
        let body = json!({ "cliente": "k-fitness", "necesita": [c.resource], "prioridad": c.priority, "segundos_estimados": 20, "aviso": false, "espera": 20, "pid": std::process::id() });
        let Ok(r) = http.post(format!("{gpu_swap}/turno")).json(&body).timeout(Duration::from_secs(30)).send().await else { return Ok(none) };
        let mut d = read_turn(r).await?;
        let started = std::time::Instant::now();
        while matches!(d["estado"].as_str(), Some("esperando" | "avisando")) {
            let id = d["id"].as_str().unwrap_or_default().to_string();
            if started.elapsed() > Duration::from_secs(180) {
                let _ = http.delete(format!("{gpu_swap}/turno/{id}")).send().await;
                bail!("la gráfica lleva mucho rato ocupada; prueba más tarde");
            }
            let Ok(r) = http.post(format!("{gpu_swap}/turno/{id}/esperar")).json(&json!({ "espera": 20 })).timeout(Duration::from_secs(30)).send().await else { return Ok(none) };
            d = read_turn(r).await?;
        }
        let id = d["id"].as_str().map(str::to_string);
        let turn = Turn { id: id.clone(), url: gpu_swap.to_string(), cut: Default::default(), done: Default::default() };
        if let Some(id) = id {
            // Renovar escuchando: si GPU Swap corta, se sabe al momento.
            let (http, cut, done, gpu_swap) = (http.clone(), turn.cut.clone(), turn.done.clone(), gpu_swap.to_string());
            let every = d["renovar_cada"].as_f64().unwrap_or(10.0);
            tauri::async_runtime::spawn(async move {
                while !done.load(Ordering::Relaxed) {
                    let r = http.post(format!("{gpu_swap}/turno/{id}/renovar")).json(&json!({ "espera": every })).timeout(Duration::from_secs_f64(every + 10.0)).send().await;
                    match r {
                        Ok(r) => match r.json::<Value>().await {
                            Ok(v) if v["cancelar"].as_bool() == Some(true) => {
                                cut.store(true, Ordering::Relaxed);
                                break;
                            }
                            _ => {}
                        },
                        Err(_) => tokio::time::sleep(Duration::from_secs(2)).await,
                    }
                }
            });
        }
        Ok(turn)
    }

    pub(crate) async fn release(self, http: &reqwest::Client) {
        self.done.store(true, Ordering::Relaxed);
        if let Some(id) = self.id {
            let _ = http.delete(format!("{}/turno/{id}", self.url)).timeout(Duration::from_secs(5)).send().await;
        }
    }
}

async fn read_turn(r: reqwest::Response) -> Result<Value> {
    let status = r.status();
    let d: Value = r.json().await.unwrap_or(Value::Null);
    if status.as_u16() == 409 {
        bail!(match d["denegado"].as_str() {
            Some("juego") => "la gráfica está con un juego: prueba luego",
            Some("pausa") => "la gráfica está en pausa (GPU Swap)",
            _ => "GPU Swap no da turno ahora",
        });
    }
    if !status.is_success() {
        bail!("GPU Swap ha contestado con un error ({status})");
    }
    Ok(d)
}

#[derive(Deserialize)]
struct Answer {
    items: Vec<RawBite>,
    #[serde(default)]
    title: String,
}

#[derive(Deserialize)]
struct RawBite {
    name: String,
    #[serde(default)]
    food: String,
    grams: f64,
    kcal100: f64,
    protein100: f64,
    #[serde(default)]
    carbs100: f64,
    #[serde(default)]
    fat100: f64,
    #[serde(default)]
    fiber100: f64,
    #[serde(default)]
    unit: String,
    #[serde(default)]
    units: String,
    #[serde(default, rename = "unitGrams")]
    unit_grams: f64,
    #[serde(default)]
    reward: String,
}

fn prompt() -> String {
    let list: Vec<String> = menu::foods().into_iter().map(|f| format!("{}: {} ({} kcal)", f.id, f.name, f.kcal)).collect();
    format!(
        "Eres un asistente de nutrición. Te escriben, en español de España, lo que alguien ha comido. Sepáralo en alimentos.\n\
         Para cada uno:\n\
         - name: el alimento en minúscula y en pocas palabras (\"huevos fritos\", \"aceite del rebozado\").\n\
         - food: el identificador de la lista de abajo si es ese mismo alimento tal como se come; si no está o no es igual, \"\".\n\
         - grams: los gramos que se ha comido. Si da la cantidad (2 huevos, un plato, media lata), conviértela; si no, una ración normal en España.\n\
         - kcal100, protein100, carbs100, fat100 y fiber100: kilocalorías y gramos de proteína, hidratos de carbono \
         (con la fibra), grasa y fibra por 100 g del alimento tal como se come.\n\
         - unit, units y unitGrams: si se come por piezas (huevos, yogures, tostadas, rebanadas, latas, frutas, galletas), \
         una pieza en singular y en plural (\"huevo\", \"huevos\") y los gramos de una, sin cáscara ni hueso. Si no se cuenta \
         por piezas (arroz, aceite, patatas fritas, un plato de lentejas), \"\", \"\" y 0.\n\
         Si algo va frito, rebozado o con salsa, añade aparte el aceite que absorbe (food \"aceite\") y el rebozado (harina, huevo). \
         Lo que ya se vende frito (churros, donuts, croquetas, patatas de bolsa) ya lleva su aceite: no lo añadas.\n\
         - reward: si es un capricho de la lista de premios de abajo (cualquier pizza es «pizza-media», salvo que sea \
         entera; cualquier hamburguesa, «hamburguesa»), su identificador; si no, \"\".\n\
         Cafés, si no dice cuánto: cortado, 40 ml de café y 40 ml de leche; café con leche, 40 ml de café y 150 ml de \
         leche; manchado, 20 ml de café y 180 ml de leche. Una taza normal, 200 ml: tres cuartas partes de leche son 150 ml. La leche, siempre entera (food \
         \"leche_entera\"), salvo que diga otra. Una galleta maría pesa 6 g.\n\
         No añadas nada que no haya dicho.\n\
         Y title: un nombre corto para todo lo comido, como lo diría alguien en España, con mayúscula al principio y en \
         menos de 40 letras (\"Huevos cocidos con crema de calabaza\", \"Bocadillo de jamón\").\n\n\
         Lista (por 100 g):\n{}\n\n\
         Premios:\n{}",
        list.join("\n"),
        rewards::catalog().iter().map(|i| format!("{}: {} ({})", i.id, i.name, i.portion)).collect::<Vec<_>>().join("\n")
    )
}

/// Los campos de un alimento en la respuesta del modelo.
fn bite_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string" }, "food": { "type": "string" }, "grams": { "type": "number" },
            "kcal100": { "type": "number" }, "protein100": { "type": "number" },
            "carbs100": { "type": "number" }, "fat100": { "type": "number" }, "fiber100": { "type": "number" },
            "unit": { "type": "string" }, "units": { "type": "string" }, "unitGrams": { "type": "number" },
            "reward": { "type": "string" }
        },
        "required": ["name", "food", "grams", "kcal100", "protein100", "carbs100", "fat100", "fiber100", "unit", "units", "unitGrams", "reward"]
    })
}

async fn ask_model(http: &reqwest::Client, text: &str, cut: &AtomicBool) -> Result<(Vec<Bite>, String)> {
    let schema = json!({
        "type": "object",
        "properties": { "items": { "type": "array", "items": bite_schema() }, "title": { "type": "string" } },
        "required": ["items", "title"]
    });
    let a: Answer = ask_json(http, &prompt(), text, "comida", schema, 2000, cut).await?;
    let title: String = a.title.trim().chars().take(60).collect();
    Ok((fix(a, text), title))
}

/// Pregunta al modelo y lee su respuesta, que tiene que seguir `schema`. Hasta tres intentos.
async fn ask_json<T: serde::de::DeserializeOwned>(http: &reqwest::Client, system: &str, text: &str, name: &str, schema: Value, max_tokens: u32, cut: &AtomicBool) -> Result<T> {
    let body = json!({
        "model": config().model,
        "messages": [{ "role": "system", "content": system }, { "role": "user", "content": text }],
        "response_format": { "type": "json_schema", "json_schema": { "name": name, "schema": schema } },
        "max_tokens": max_tokens,
        // Sin azar: el mismo texto, el mismo resultado.
        "temperature": 0.0,
        "seed": 1,
    });
    let mut last = anyhow!("el modelo no ha contestado");
    for _ in 0..3 {
        if cut.load(Ordering::Relaxed) {
            bail!("GPU Swap ha cortado el turno; prueba otra vez");
        }
        let r = match http.post(format!("{}/v1/chat/completions", config().url)).json(&body).send().await {
            Ok(r) => r,
            Err(e) => {
                last = anyhow!("no hay respuesta del modelo: {e}");
                continue;
            }
        };
        if !r.status().is_success() {
            last = anyhow!("el modelo ha contestado con un error ({})", r.status());
            continue;
        }
        let v: Value = r.json().await?;
        let content = v["choices"][0]["message"]["content"].as_str().unwrap_or_default();
        match serde_json::from_str::<T>(content) {
            Ok(a) => return Ok(a),
            Err(e) => last = anyhow!("la respuesta del modelo no se entiende: {e}"),
        }
    }
    Err(last)
}

/// Una receta escrita por el modelo, para que él la repase antes de guardarla.
#[derive(Debug, Clone, Serialize)]
pub struct Draft {
    pub name: String,
    pub meal: String,
    pub minutes: u32,
    pub items: Vec<Bite>,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Drafting {
    Working { step: String },
    Done { recipe: Draft },
    Error { error: String },
}

pub static DRAFTS: std::sync::LazyLock<Drafts> = std::sync::LazyLock::new(Drafts::default);

#[derive(Default)]
pub struct Drafts {
    next: AtomicU64,
    jobs: Mutex<HashMap<u64, Drafting>>,
}

impl Drafts {
    fn set(&self, id: u64, d: Drafting) {
        self.jobs.lock().insert(id, d);
    }

    pub fn get(&self, id: u64) -> Option<Drafting> {
        self.jobs.lock().get(&id).cloned()
    }

    /// Empieza a escribirla y devuelve el número con el que preguntar después.
    pub fn start(&'static self, text: String) -> Result<u64, String> {
        let text = text.trim().to_string();
        if text.is_empty() || text.chars().count() > 600 {
            return Err("cuenta el plato en pocas líneas".into());
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut jobs = self.jobs.lock();
            jobs.retain(|k, _| *k + 20 > id);
            jobs.insert(id, Drafting::Working { step: "Preparando".into() });
        }
        tauri::async_runtime::spawn(async move {
            let res = crate::log::guarded(async move { draft(&text, &|s: &str| self.set(id, Drafting::Working { step: s.into() })).await }).await;
            self.set(id, match res {
                Ok(recipe) => Drafting::Done { recipe },
                Err(e) => Drafting::Error { error: format!("{e:#}") },
            });
        });
        Ok(id)
    }
}

#[derive(Deserialize)]
struct RawDraft {
    name: String,
    meal: String,
    minutes: f64,
    items: Vec<RawBite>,
    steps: Vec<String>,
}

fn recipe_prompt() -> String {
    let list: Vec<String> = menu::foods().into_iter().map(|f| format!("{}: {} ({} kcal)", f.id, f.name, f.kcal)).collect();
    format!(
        "Eres cocinero y nutricionista. Te cuentan, en español de España, un plato casero. Escribe su receta para UNA ración.\n\
         - name: el nombre del plato, como lo diría alguien en España, con mayúscula al principio y en menos de 50 letras.\n\
         - meal: \"desayuno\", \"comida\", \"merienda\" o \"cena\". Si dice para cuándo es, eso; si no, lo normal para \
         ese plato (un plato principal, \"comida\").\n\
         - minutes: los minutos que se tarda en hacerlo, contando el fuego o el horno.\n\
         - items: lo que lleva una ración, también el aceite y lo que se añade al cocinar, con los gramos en limpio (sin \
         cáscara, hueso ni piel). Para cada uno:\n\
         \x20\x20- name: el alimento en minúscula y en pocas palabras.\n\
         \x20\x20- food: el identificador de la lista de abajo si es ese mismo alimento; si no está o no es igual, \"\".\n\
         \x20\x20- grams: los gramos. Si da la cantidad (2 huevos, media lata), conviértela; si no, la de una ración normal \
         para un adulto en España.\n\
         \x20\x20- kcal100, protein100, carbs100, fat100 y fiber100: kilocalorías y gramos de proteína, hidratos (con la \
         fibra), grasa y fibra por 100 g.\n\
         \x20\x20- unit, units y unitGrams: si se cuenta por piezas (huevos, yogures, latas, frutas), una pieza en singular \
         y en plural y los gramos de una; si no, \"\", \"\" y 0.\n\
         \x20\x20- reward: \"\".\n\
         - steps: de 2 a 7 pasos cortos, en tuteo y en imperativo, con tiempos y fuego cuando hagan falta (\"Cuece el huevo \
         10 minutos.\", \"Mézclalo todo y sírvelo.\").\n\
         La leche, siempre entera (food \"leche_entera\"), salvo que diga otra. Si dice cantidades o ingredientes, respétalos. \
         No añadas nada que cambie el plato; la sal y las especias, solo si hacen falta.\n\n\
         Lista (por 100 g):\n{}",
        list.join("\n")
    )
}

async fn draft(text: &str, step: &(dyn Fn(&str) + Sync)) -> Result<Draft> {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(300)).build()?;
    step("Despertando el modelo del PC");
    ensure_llama(&http).await?;
    step("Esperando turno de la gráfica");
    let turn = Turn::ask(&http).await?;
    step("Escribiendo la receta");
    let schema = json!({
        "type": "object",
        "properties": {
            "name": { "type": "string" }, "meal": { "type": "string", "enum": menu::MEALS }, "minutes": { "type": "number" },
            "items": { "type": "array", "items": bite_schema() }, "steps": { "type": "array", "items": { "type": "string" } }
        },
        "required": ["name", "meal", "minutes", "items", "steps"]
    });
    let res: Result<RawDraft> = ask_json(&http, &recipe_prompt(), text, "receta", schema, 3000, &turn.cut).await;
    turn.release(&http).await;
    let r = res?;
    let items = fix(Answer { items: r.items, title: String::new() }, text).into_iter().map(|b| Bite { reward: None, ..b }).collect::<Vec<_>>();
    if items.is_empty() {
        bail!("no se ha entendido el plato");
    }
    Ok(Draft {
        name: r.name.trim().chars().take(80).collect(),
        meal: if menu::MEALS.contains(&r.meal.as_str()) { r.meal } else { "comida".into() },
        minutes: if r.minutes.is_finite() { r.minutes.round().clamp(1.0, 600.0) as u32 } else { 20 },
        items,
        steps: r.steps.into_iter().map(|p| p.trim().chars().take(600).collect::<String>()).filter(|p| !p.is_empty()).take(12).collect(),
    })
}

/// Lo de la tabla manda sobre lo que diga el modelo, y nada de cantidades absurdas.
fn fix(a: Answer, text: &str) -> Vec<Bite> {
    // La leche es entera si no se dice otra.
    let other_milk = plain(text).contains("desnatada") || plain(text).contains("semi");
    let foods: HashMap<String, menu::Food> = menu::foods().into_iter().map(|f| (f.id.clone(), f)).collect();
    // El aceite de freír, aparte solo si hace falta: lo que ya trae su grasa (unos churros) no lo lleva dos veces.
    let oil = |b: &RawBite| b.food == "aceite" && b.name.to_lowercase().contains("absorb");
    let already = a.items.iter().filter(|b| !oil(b)).all(|b| !foods.contains_key(&b.food) && b.fat100 >= 10.0);
    a.items
        .into_iter()
        .filter(|b| !(already && oil(b)))
        .filter(|b| !b.name.trim().is_empty() && b.grams > 0.0)
        .take(12)
        .map(|b| {
            let known = foods.get(if b.food == "leche" && !other_milk { "leche_entera" } else { &b.food });
            // Lo que diga el modelo, si existe; si no, por las palabras.
            let reward = rewards::item(b.reward.trim()).or_else(|| rewards::find(&b.name)).map(|i| i.id.clone());
            Bite {
                reward,
                name: b.name.trim().chars().take(60).collect(),
                food: known.map(|f| f.id.clone()),
                grams: b.grams.clamp(1.0, 2000.0).round(),
                kcal100: known.map_or(b.kcal100.clamp(0.0, 900.0), |f| f.kcal),
                protein100: known.map_or(b.protein100.clamp(0.0, 100.0), |f| f.protein),
                carbs100: known.map_or(b.carbs100.clamp(0.0, 100.0), |f| f.carbs),
                fat100: known.map_or(b.fat100.clamp(0.0, 100.0), |f| f.fat),
                fiber100: known.map_or(b.fiber100.clamp(0.0, 100.0).min(b.carbs100.max(0.0)), |f| f.fiber),
                unit: {
                    let one: String = b.unit.trim().to_lowercase().chars().take(30).collect();
                    let many: String = b.units.trim().to_lowercase().chars().take(30).collect();
                    (!one.is_empty() && (1.0..=1000.0).contains(&b.unit_grams)).then(|| Unit { many: if many.is_empty() { one.clone() } else { many }, one, grams: b.unit_grams.round() })
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_text_gives_the_same() {
        let bite = |grams| Bite { name: "leche".into(), food: None, grams, kcal100: 50.0, protein100: 3.3, carbs100: 4.8, fat100: 1.6, fiber100: 0.0, unit: None, reward: None };
        let mut s = Saved::default();
        s.add("Café cortado de cápsula, con leche.", &[bite(40.0)], "Café cortado");
        let s: Saved = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s.find("  cafe cortado de capsula con leche").map(|x| (x.0[0].grams, x.1)), Some((40.0, "Café cortado".into())));
        assert!(s.find("café con leche").is_none());
        assert_ne!(plain("1,5 yogures"), plain("15 yogures"));
        assert_eq!(plain("1.5 yogures"), plain("1,5 yogures"));
    }

    #[test]
    fn a_food_keeps_its_first_numbers() {
        let churros = |grams, kcal100, one| Bite { name: "churros".into(), food: None, grams, kcal100, protein100: 5.0, carbs100: 40.0, fat100: 20.0, fiber100: 1.0, unit: Some(Unit { one: "churro".into(), many: "churros".into(), grams: one }), reward: None };
        let mut s = Saved::default();
        s.same_foods("2 churros", &mut [churros(100.0, 410.0, 50.0)]);
        let mut b = [churros(180.0, 390.0, 60.0)];
        s.same_foods("tres churros", &mut b);
        assert_eq!((b[0].grams, b[0].kcal100), (150.0, 410.0));
        let mut b = [churros(120.0, 390.0, 60.0)];
        s.same_foods("120 g de churros", &mut b);
        assert_eq!((b[0].grams, b[0].kcal100), (120.0, 410.0));
    }

    #[test]
    fn milk_is_whole_unless_said() {
        let milk = |text| {
            let b = RawBite { name: "leche".into(), food: "leche".into(), grams: 150.0, kcal100: 50.0, protein100: 3.3, carbs100: 4.8, fat100: 1.6, fiber100: 0.0, unit: String::new(), units: String::new(), unit_grams: 0.0, reward: String::new() };
            fix(Answer { items: vec![b], title: String::new() }, text)[0].food.clone().unwrap()
        };
        assert_eq!((milk("café con leche"), milk("café con leche semidesnatada")), ("leche_entera".into(), "leche".into()));
    }

    #[test]
    fn the_book_wins() {
        let a = Answer {
            items: vec![
                RawBite { name: "huevos".into(), food: "huevo".into(), grams: 110.0, kcal100: 999.0, protein100: 1.0, carbs100: 0.0, fat100: 0.0, fiber100: 0.0, unit: " Huevo".into(), units: "huevos".into(), unit_grams: 55.0, reward: String::new() },
                RawBite { name: "calabacín rebozado".into(), food: "".into(), grams: 150.0, kcal100: 120.0, protein100: 3.0, carbs100: 12.0, fat100: 7.0, fiber100: 20.0, unit: "".into(), units: "".into(), unit_grams: 0.0, reward: String::new() },
                RawBite { name: "nada".into(), food: "".into(), grams: 0.0, kcal100: 1.0, protein100: 1.0, carbs100: 0.0, fat100: 0.0, fiber100: 0.0, unit: "".into(), units: "".into(), unit_grams: 0.0, reward: String::new() },
                RawBite { name: "raro".into(), food: "no_existe".into(), grams: 9999.0, kcal100: 5000.0, protein100: 1.0, carbs100: 0.0, fat100: 0.0, fiber100: 0.0, unit: "pieza".into(), units: "".into(), unit_grams: 0.0, reward: String::new() },
            ],
            title: String::new(),
        };
        let b = fix(a, "");
        assert_eq!(b.len(), 3);
        assert_eq!((b[0].food.as_deref(), b[0].kcal100), (Some("huevo"), 143.0));
        assert_eq!((b[1].food.as_deref(), b[1].kcal100), (None, 120.0));
        assert_eq!((b[1].fat100, b[1].fiber100), (7.0, 12.0), "nunca más fibra que hidratos");
        assert_eq!(b[0].fat100, 9.5, "la grasa del huevo, de la tabla");
        assert_eq!((b[2].grams, b[2].kcal100), (2000.0, 900.0));
        assert_eq!(b[0].unit, Some(Unit { one: "huevo".into(), many: "huevos".into(), grams: 55.0 }));
        assert_eq!((b[1].unit.as_ref(), b[2].unit.as_ref()), (None, None), "sin piezas, o una pieza sin peso");
    }
}
