//! Plan de la semana, a la medida de cada uno.
//!
//! Primero el asistente: preguntas de salud, molestias, tiempo y unas pruebas cortas. De ahí sale un escalón para cada
//! zona (piernas, brazos, abdomen, espalda) y los minutos de caminar. Sin asistente no se propone nada.
//! Después, reglas fijas: se sube con cada semana cumplida, la cuarta es más suave, y al acabar una sesión se puede
//! decir si fue fácil o dura. Los ejercicios de suelo van juntos y al final.

use std::collections::BTreeMap;

use anyhow::{Result, anyhow};
use chrono::{Datelike, Days, NaiveDate};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{activity::Activity, injury::{self, Hurt, Injury}, menu::monday, settings, stretch::{self, Sore}, train::{self, Item}, walk};

/// De más fácil a más difícil. Cada peldaño dura 4 escalones; los ejercicios de un mismo peldaño se van alternando.
type Ladder = [&'static [&'static str]; 3];
const LADDERS: [(&str, Ladder); 4] = [
    ("piernas", [&["sentarse", "escalon"], &["sentadilla", "pared"], &["zancada", "paso_atras"]]),
    ("brazos", [&["flexion_mesa"], &["flexion_rodillas"], &["flexion", "fondos"]]),
    ("abdomen", [&["abdominal", "bicho"], &["plancha", "bici_suelo"], &["piernas", "plancha_alta"]]),
    ("espalda", [&["puente", "patada"], &["cuadrupedia", "puente_una"], &["superman", "puente_una"]]),
];
const STEPS: i64 = 4;

/// Lo que se quita por cada molestia.
const AVOID: [(&str, &[&str]); 4] = [
    ("rodillas", &["sentadilla", "zancada", "pared", "escalon", "paso_atras", "escalador", "cuadrupedia", "patada", "flexion_rodillas", "plancha_rodillas"]),
    ("hombros", &["flexion_rodillas", "flexion", "fondos", "cuadrupedia", "patada", "superman", "plancha", "plancha_rodillas", "plancha_alta", "boxeo", "escalador"]),
    ("espalda", &["piernas", "superman", "abdominal", "bici_suelo", "plancha_alta", "escalador"]),
    // Además de estos, todos los de suelo: lo mira `banned`.
    ("suelo", &["fondos"]),
];
/// Si una zona se queda sin nada, esto, que es de pie y suave.
const INSTEAD: [(&str, &str); 4] = [("piernas", "talones"), ("brazos", "flexion_mesa"), ("abdomen", "marcha"), ("espalda", "pierna_atras")];

/// Respuestas del asistente. Los resultados de las pruebas son opcionales: se pueden saltar.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answers {
    /// Alguna respuesta de salud aconseja consultar antes.
    pub caution: bool,
    /// Ya lo ha consultado con un médico.
    pub cleared: bool,
    pub avoid: Vec<String>,
    /// Minutos que camina ahora un día normal.
    pub walking: i32,
    /// Días de fuerza a la semana, 2 o 3.
    pub days: usize,
    /// Minutos para cada sesión.
    pub minutes: i32,
    /// Veces que se levanta de la silla en 30 segundos.
    pub chair: Option<i32>,
    /// Flexiones seguidas, y en cuál de los tres tipos.
    pub pushups: Option<i32>,
    pub pushup_kind: Option<String>,
    /// Segundos de plancha.
    pub plank: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fitness {
    pub date: String,
    pub gentle: bool,
    pub avoid: Vec<String>,
    pub walking: i32,
    pub days: usize,
    pub minutes: i32,
    pub steps: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Task {
    /// `walk` (en `agenda::week`, también `run` o `bike`) o el identificador de un ejercicio.
    pub kind: String,
    pub name: String,
    /// Minutos, si es caminar.
    pub minutes: i32,
    pub item: Option<Item>,
    pub reps: bool,
    pub cardio: bool,
    pub done: bool,
    /// Minutos ya andados ese día, si es caminar.
    pub walked: i32,
    /// Los días de cardio por distancia: los kilómetros que tocan (los minutos, pasados a su ritmo de andar). Si no, `None`.
    pub km: Option<f64>,
    /// Kilómetros ya hechos ese día: andando y corriendo, y la bici pasada a km a su ritmo de andar.
    #[serde(rename = "kmDone")]
    pub km_done: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Day {
    pub date: String,
    pub title: &'static str,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Week {
    pub number: i64,
    pub easy: bool,
    pub today: String,
    pub days: Vec<Day>,
    pub fitness: Fitness,
    /// Toca repetir las pruebas.
    pub retest: bool,
}

/// Escalón de partida de cada zona, según las pruebas.
fn steps(a: &Answers) -> BTreeMap<String, i64> {
    let table = |v: i32, t: &[(i32, i64)]| t.iter().rev().find(|(min, _)| v >= *min).map_or(0, |(_, s)| *s);
    let legs = a.chair.map_or(1, |n| table(n, &[(0, 0), (10, 2), (14, 4), (18, 5), (22, 7), (27, 9)]));
    let arms = match (a.pushups, a.pushup_kind.as_deref()) {
        (Some(n), Some("flexion")) => table(n, &[(0, 6), (4, 8), (8, 9), (12, 10), (18, 12)]),
        (Some(n), Some("flexion_rodillas")) => table(n, &[(0, 3), (5, 4), (8, 5), (12, 7)]),
        (Some(n), _) => table(n, &[(0, 0), (8, 1), (12, 3), (18, 4)]),
        _ => 1,
    };
    let core = a.plank.map_or(1, |s| table(s, &[(0, 0), (10, 2), (20, 4), (35, 6), (50, 8)]));
    // La espalda no tiene prueba propia: va con lo peor de piernas y abdomen.
    let back = legs.min(core);
    [("piernas", legs), ("brazos", arms), ("abdomen", core), ("espalda", back)].map(|(k, v)| (k.to_string(), v)).into()
}

pub fn assess(db: &Connection, user: i64, a: &Answers, today: NaiveDate) -> Result<Fitness> {
    let fine = |v: Option<i32>, max| v.is_none_or(|n| (0..=max).contains(&n));
    if !(0..=180).contains(&a.walking) || !(2..=3).contains(&a.days) || !(10..=60).contains(&a.minutes) || !fine(a.chair, 60) || !fine(a.pushups, 100) || !fine(a.plank, 600)
        || !a.avoid.iter().all(|x| AVOID.iter().any(|(k, _)| k == x))
    {
        return Err(anyhow!("revisa las respuestas"));
    }
    // Con algo que consultar, se empieza por lo más suave diga lo que diga la prueba.
    let gentle = a.caution && !a.cleared;
    let mut s = steps(a);
    if gentle {
        s.values_mut().for_each(|v| *v = 0);
    }
    let walking = if gentle { a.walking.clamp(10, 20) } else { a.walking.clamp(10, 60) };
    let f = Fitness { date: today.to_string(), gentle, avoid: a.avoid.clone(), walking, days: a.days, minutes: a.minutes, steps: s };
    save(db, user, &f)?;
    // En fin de semana ya no queda semana que hacer: se empieza el lunes.
    let start = monday(today) + Days::new(if today.weekday().num_days_from_monday() >= 5 { 7 } else { 0 });
    settings::set_text(db, &format!("plan-start:{user}"), &start.to_string())?;
    Ok(f)
}

fn save(db: &Connection, user: i64, f: &Fitness) -> Result<()> {
    settings::set_text(db, &format!("fitness:{user}"), &serde_json::to_string(f)?)
}

pub fn fitness(db: &Connection, user: i64) -> Option<Fitness> {
    serde_json::from_str(&settings::text(db, &format!("fitness:{user}"))?).ok()
}

fn area_of(exercise: &str) -> Option<&'static str> {
    LADDERS.iter().find(|(_, l)| l.iter().any(|r| r.contains(&exercise))).map(|(a, _)| *a)
}

fn banned(avoid: &[String], id: &str) -> bool {
    AVOID.iter().any(|(k, l)| avoid.iter().any(|a| a == k) && (l.contains(&id) || (*k == "suelo" && train::exercise(id).is_some_and(|e| e.floor))))
}

/// Cómo ha ido una sesión: `feel` es 1 si fue fácil y -1 si fue dura. Mueve un escalón las zonas trabajadas.
pub fn feedback(db: &Connection, user: i64, exercises: &[String], feel: i64) -> Result<()> {
    let Some(mut f) = fitness(db, user) else { return Ok(()) };
    let mut areas: Vec<_> = exercises.iter().filter_map(|e| area_of(e)).collect();
    areas.sort_unstable();
    areas.dedup();
    for a in areas {
        let s = f.steps.entry(a.into()).or_default();
        *s = (*s + feel.signum()).clamp(-STEPS, 20);
    }
    save(db, user, &f)
}

/// El ejercicio de una zona en un escalón, con sus repeticiones.
/// `turn`: para ir alternando los parecidos.
fn item(area: &str, step: i64, turn: usize, avoid: &[String], easy: bool) -> Option<Item> {
    let rungs = LADDERS.iter().find(|(a, _)| *a == area)?.1;
    let ladder: Vec<Vec<_>> = rungs.iter().map(|r| r.iter().copied().filter(|e| !banned(avoid, e)).collect::<Vec<_>>()).filter(|r| !r.is_empty()).collect();
    let instead = INSTEAD.iter().find(|(a, _)| *a == area)?.1;
    let ladder = if ladder.is_empty() { vec![vec![instead]] } else { ladder };
    let step = step.max(0);
    let rung = ((step / STEPS) as usize).min(ladder.len() - 1);
    // En el último ejercicio se sigue sumando, pero no sin fin.
    let within = (step - rung as i64 * STEPS).min(STEPS + 4) as i32;
    let e = train::exercise(ladder[rung][turn % ladder[rung].len()])?;
    let more = if e.unit == "reps" { 2 } else { 5 };
    let amount = e.amount * 3 / 4 + within * more;
    Some(Item { exercise: e.id.clone(), sets: if easy || within < 1 { 2 } else { 3 }, amount, rest: 60 })
}

fn exercise_task(i: Item) -> Option<Task> {
    let e = train::exercise(&i.exercise)?;
    Some(Task { kind: e.id.clone(), name: e.name.clone(), minutes: 0, reps: e.unit == "reps", cardio: e.cardio, item: Some(i), done: false, walked: 0, km: None, km_done: 0.0 })
}

/// Lo que toca un día de la semana (0, lunes) tras `level` semanas cumplidas.
fn tasks(f: &Fitness, day: usize, level: i64, week: i64, easy: bool) -> (&'static str, Vec<Task>) {
    let strength: &[usize] = if f.days >= 3 { &[0, 2, 4] } else { &[1, 4] };
    let nth = strength.iter().position(|d| *d == day);
    if day == 6 {
        return ("Descanso", vec![]);
    }
    // Días de fuerza, paseo corto; el sábado, el largo.
    let share = if nth.is_some() { 0.6 } else if day == 5 { 1.3 } else { 1.0 };
    let base = (f.walking as i64 + level * 5).min(60) as f64 * share * if easy { 0.8 } else { 1.0 };
    let minutes = ((base / 5.0).round() * 5.0).clamp(10.0, 75.0) as i32;
    let mut out = vec![Task { kind: "walk".into(), name: "Caminar".into(), minutes, item: None, reps: false, cardio: true, done: false, walked: 0, km: None, km_done: 0.0 }];
    let Some(nth) = nth else { return (if day == 5 { "Paseo largo" } else { "Caminar" }, out) };

    let mut items: Vec<Item> = Vec::new();
    for (area, _) in LADDERS {
        let step = f.steps.get(area).copied().unwrap_or(0) + level;
        if let Some(i) = item(area, step, week as usize + nth, &f.avoid, easy).filter(|i| !items.iter().any(|x| x.exercise == i.exercise)) {
            items.push(i);
        }
    }
    // Con poco tiempo, tres zonas cada día, dejando fuera una distinta cada vez.
    if f.minutes < 20 && items.len() > 3 {
        items.remove((nth + 2) % items.len());
    }
    // Con tiempo de sobra, uno más, alterno.
    let extra = ["talones", "marcha", "pierna_atras", "boxeo"][(week as usize + nth) % 4];
    if f.minutes >= 30 && !banned(&f.avoid, extra) && !items.iter().any(|i| i.exercise == extra)
        && let Some(e) = train::exercise(extra)
    {
        items.push(Item { exercise: e.id.clone(), sets: if easy { 2 } else { e.sets }, amount: e.amount, rest: 60 });
    }
    out.extend(train::order(items).into_iter().filter_map(exercise_task));
    ("Tabla y paseo corto", out)
}

/// ¿Ese día el cardio va por kilómetros en vez de por minutos? Más o menos la mitad de los días, al azar pero fijo
/// para cada fecha: así no se sabe qué tocará, pero no cambia al volver a mirarlo.
pub fn by_km(date: NaiveDate) -> bool {
    (date.num_days_from_ce() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 63 == 1
}

/// Los kilómetros de un día por distancia: sus minutos a `pace` (km/h), de medio en medio.
fn km_for(minutes: i32, pace: f64) -> f64 {
    (((minutes as f64 * pace / 60.0) * 2.0).round() / 2.0).max(1.0)
}

/// Marca lo hecho ese día. El cardio suma los ratos de caminar, correr y bici, también mezclados, y vale al llegar (no
/// antes): los minutos o, los días por distancia, los kilómetros (la bici, a `pace`). Un ejercicio vale si se hizo otro de su zona.
fn mark(tasks: &mut [Task], date: NaiveDate, all: &[Activity], pace: f64) {
    let today: Vec<_> = all.iter().filter(|a| walk::day(a.ts) == date).collect();
    let walked: i64 = today.iter().filter(|a| walk::is_walk(a) || a.kind == "bike").map(|a| a.seconds).sum();
    let meters: f64 = today.iter().map(|a| if walk::is_walk(a) { a.meters.unwrap_or(0.0) } else if a.kind == "bike" { a.seconds as f64 * pace / 3.6 } else { 0.0 }).sum();
    for t in tasks {
        let same = |k: &str| k == t.kind || (area_of(k).is_some() && area_of(k) == area_of(&t.kind));
        if t.item.is_none() {
            t.walked = (walked / 60) as i32;
            t.km_done = (meters / 10.0).round() / 100.0;
        }
        t.done = match &t.item {
            None => match t.km {
                Some(km) => t.km_done + 1e-9 >= km,
                None => walked >= t.minutes as i64 * 60,
            },
            Some(i) => today.iter().filter(|a| same(&a.kind)).map(|a| a.sets.len() as i32).sum::<i32>() >= i.sets.min(2),
        };
    }
}

/// Las agujetas de cada día.
type Soreness = BTreeMap<String, Sore>;

/// Con agujetas en una zona, menos series y repeticiones. Si duele mucho, ese día no se trabaja: va otro ejercicio de una zona
/// que esté bien o, si no hay, nada. `turn`: para que el que entra no sea el que ya estaba.
fn soften(f: &Fitness, tasks: Vec<Task>, sore: &Sore, level: i64, turn: usize, easy: bool) -> Vec<Task> {
    let area = |k: &str| area_of(k).or_else(|| INSTEAD.iter().find(|(_, e)| *e == k).map(|x| x.0)).or((k == "boxeo").then_some("brazos"));
    let kinds: Vec<_> = tasks.iter().map(|t| t.kind.clone()).collect();
    let (mut walks, mut items): (Vec<Task>, Vec<Item>) = (vec![], vec![]);
    for t in tasks {
        let Some(mut i) = t.item.clone() else {
            walks.push(t);
            continue;
        };
        match area(&t.kind).and_then(|a| sore.get(a)).filter(|_| !t.done) {
            None => items.push(i),
            Some(1) => {
                i.sets = i.sets.min(2);
                i.amount = (i.amount * 2 / 3).max(1);
                items.push(i);
            }
            Some(_) => {
                let other = LADDERS.iter().filter(|(a, _)| !sore.contains_key(*a)).find_map(|(a, _)| {
                    let step = f.steps.get(*a).copied().unwrap_or(0) + level;
                    (1..=2).find_map(|n| item(a, step, turn + n, &f.avoid, easy).filter(|i| !kinds.contains(&i.exercise) && !items.iter().any(|x| x.exercise == i.exercise)))
                });
                items.extend(other);
            }
        }
    }
    walks.extend(train::order(items).into_iter().filter_map(exercise_task));
    walks
}

/// Lo que duele y puede cambiar el plan: las agujetas de cada día y las lesiones.
#[derive(Default)]
struct Body {
    sore: Soreness,
    injuries: Vec<Injury>,
}

impl Body {
    fn load(db: &Connection, user: i64) -> Result<Body> {
        Ok(Body { sore: stretch::soreness(db, user)?, injuries: injury::all(db, user)? })
    }
}

/// Con una lesión: lo que la carga se cambia por algo que no, mejor de la misma zona, y lo que la toca va más suave. Si no hay
/// nada que poner, se quita. Lo que ya se había hecho antes de hacerse daño se queda.
fn adapt(f: &Fitness, tasks: Vec<Task>, hurt: &Hurt, sore: &Sore) -> Vec<Task> {
    let (ways, share) = hurt.cardio();
    let (mut walks, mut items): (Vec<Task>, Vec<Item>) = (vec![], vec![]);
    let mut kinds: Vec<String> = tasks.iter().map(|t| t.kind.clone()).collect();
    for mut t in tasks {
        let Some(mut i) = t.item.clone() else {
            if !t.done && share < 1.0 {
                t.minutes = ((t.minutes as f64 * share / 5.0).round() as i32 * 5).max(10);
            }
            if t.done || !ways.is_empty() {
                walks.push(t);
            }
            continue;
        };
        let soft = |i: &mut Item| (i.sets, i.amount) = (i.sets.min(2), (i.amount * 2 / 3).max(1));
        match hurt.level(&t.kind) {
            _ if t.done => items.push(i),
            0 => items.push(i),
            1 => {
                soft(&mut i);
                items.push(i);
            }
            _ => {
                let mine = area_of(&t.kind);
                let top = |a: &str| (f.steps.get(a).copied().unwrap_or(0).max(0) / STEPS) as usize;
                // Los de su nivel o más fáciles, y los suaves de cada zona.
                let all = LADDERS.iter().flat_map(|(a, l)| l.iter().take(top(a) + 1).rev().flat_map(|r| r.iter()).map(|e| (*a, *e)).chain(INSTEAD.iter().filter(|x| x.0 == *a).map(|x| (x.0, x.1))));
                let pick = all
                    .filter(|(a, e)| !banned(&f.avoid, e) && hurt.level(e) < 2 && !sore.contains_key(*a) && !kinds.iter().any(|k| k == e))
                    .min_by_key(|(a, e)| (hurt.level(e), Some(*a) != mine));
                if let Some(e) = pick.and_then(|(_, e)| train::exercise(e)) {
                    let mut i = Item { exercise: e.id.clone(), sets: 2, amount: e.amount * 3 / 4, rest: 60 };
                    if hurt.level(&e.id) == 1 {
                        soft(&mut i);
                    }
                    kinds.push(e.id.clone());
                    items.push(i);
                }
            }
        }
    }
    walks.extend(train::order(items).into_iter().filter_map(exercise_task));
    walks
}

/// `pace`: su ritmo de andar (km/h), para los días por distancia.
#[allow(clippy::too_many_arguments)]
fn week_of(f: &Fitness, start: NaiveDate, level: i64, week: i64, easy: bool, all: &[Activity], pace: f64, body: &Body) -> Vec<Day> {
    (0..7)
        .map(|d| {
            let date = start + Days::new(d as u64);
            let (mut title, mut tasks) = tasks(f, d, level, week, easy);
            let sore = body.sore.get(&date.to_string()).cloned().unwrap_or_default();
            let km = |tasks: &mut [Task]| {
                for t in tasks.iter_mut().filter(|t| t.item.is_none() && t.minutes > 0 && by_km(date)) {
                    t.km = Some(km_for(t.minutes, pace));
                }
            };
            km(&mut tasks);
            // Se puede decir a mitad del día: lo ya hecho vale como estaba, y solo cambia lo que queda.
            mark(&mut tasks, date, all, pace);
            if !sore.is_empty() {
                tasks = soften(f, tasks, &sore, level, week as usize + d, easy);
                mark(&mut tasks, date, all, pace);
            }
            let hurt = Hurt::on(&body.injuries, date);
            if !hurt.none() && !tasks.is_empty() {
                tasks = adapt(f, tasks, &hurt, &sore);
                km(&mut tasks);
                title = match (tasks.iter().any(|t| t.item.is_none()), tasks.iter().any(|t| t.item.is_some())) {
                    (false, false) => "Descanso",
                    (false, true) => "Tabla",
                    (true, false) if title == "Tabla y paseo corto" => "Caminar",
                    _ => title,
                };
            }
            mark(&mut tasks, date, all, pace);
            Day { date: date.to_string(), title, tasks }
        })
        .collect()
}

/// Semanas cumplidas (al menos el 60 %) antes de la número `n`. Las suaves no suben. La primera puede estar a medias: solo
/// cuentan los días desde el asistente.
fn level(f: &Fitness, first: NaiveDate, n: i64, all: &[Activity], pace: f64, body: &Body) -> i64 {
    let mut level = 0;
    for k in 0..n {
        if k % 4 == 3 {
            continue;
        }
        let days = week_of(f, first + Days::new(k as u64 * 7), level, k, false, all, pace, body);
        let counted = days.iter().filter(|d| d.date >= f.date).flat_map(|d| &d.tasks);
        let (yes, total) = counted.fold((0, 0), |(y, t), x| (y + x.done as i64, t + 1));
        if total >= 5 && yes * 10 >= total * 6 {
            level += 1;
        }
    }
    level
}

/// Lo que toca un día concreto, con lo hecho marcado. `None` si falta el asistente o el plan aún no había empezado.
pub fn on(db: &Connection, user: i64, date: NaiveDate) -> Result<Option<Day>> {
    let Some(f) = fitness(db, user) else { return Ok(None) };
    let first: NaiveDate = settings::text(db, &format!("plan-start:{user}")).and_then(|s| s.parse().ok()).unwrap_or(monday(date));
    let start = monday(date);
    if start < first {
        return Ok(None);
    }
    let all = walk::all(db, user)?;
    let n = (start - first).num_days() / 7;
    let pace = crate::guide::level(db, user).speed;
    let body = Body::load(db, user)?;
    Ok(week_of(&f, start, level(&f, first, n, &all, pace, &body), n, n % 4 == 3, &all, pace, &body).into_iter().find(|d| d.date == date.to_string()))
}

/// La semana de hoy, o `None` si falta el asistente.
pub fn week(db: &Connection, user: i64, today: NaiveDate) -> Result<Option<Week>> {
    let Some(f) = fitness(db, user) else { return Ok(None) };
    let first: NaiveDate = settings::text(db, &format!("plan-start:{user}")).and_then(|s| s.parse().ok()).unwrap_or(monday(today));
    // Si aún no ha empezado, se enseña la primera semana.
    let now = monday(today).max(first);
    let all = walk::all(db, user)?;
    let n = (now - first).num_days() / 7;
    let easy = n % 4 == 3;
    let pace = crate::guide::level(db, user).speed;
    let body = Body::load(db, user)?;
    let mut days = week_of(&f, now, level(&f, first, n, &all, pace, &body), n, easy, &all, pace, &body);
    // Lo anterior al asistente no estaba pendiente.
    for d in days.iter_mut().filter(|d| d.date < f.date) {
        d.tasks.retain(|t| t.done);
    }
    let retest = f.date.parse::<NaiveDate>().is_ok_and(|d| (today - d).num_days() >= 28);
    Ok(Some(Week { number: n + 1, easy, today: today.to_string(), days, fitness: f, retest }))
}

#[cfg(test)]
mod tests {
    use chrono::{Local, TimeZone};

    use super::*;
    use crate::db;

    fn mon() -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap()
    }

    fn answers() -> Answers {
        Answers { caution: false, cleared: false, avoid: vec![], walking: 20, days: 3, minutes: 20, chair: Some(12), pushups: Some(10), pushup_kind: Some("flexion_mesa".into()), plank: Some(15) }
    }

    fn fit(a: &Answers) -> Fitness {
        assess(&db::test_db(), 1, a, mon()).unwrap()
    }

    fn kinds(t: &[Task]) -> Vec<&str> {
        t.iter().map(|t| t.kind.as_str()).collect()
    }

    fn did(date: NaiveDate, t: &Task) -> Activity {
        let ts = Local.from_local_datetime(&date.and_hms_opt(12, 0, 0).unwrap()).unwrap().timestamp();
        Activity { kind: t.kind.clone(), ts, seconds: 60 * t.minutes.max(5) as i64, meters: t.item.is_none().then(|| t.minutes.max(5) as f64 * 100.0), incline: None, resistance: None, sets: t.item.as_ref().map_or(vec![], |i| vec![i.amount; i.sets as usize]), planned: true, source: "manual".into(), route: None, played: 0.0 }
    }

    #[test]
    fn cardio_mixes_walking_running_and_bike() {
        let mut t = vec![Task { kind: "walk".into(), name: "Caminar".into(), minutes: 45, item: None, reps: false, cardio: true, done: false, walked: 0, km: None, km_done: 0.0 }];
        let ts = |h: u32| mon().and_hms_opt(h, 0, 0).unwrap().and_local_timezone(chrono::Local).unwrap().timestamp();
        let a = |kind: &str, h, min: i64| Activity { kind: kind.into(), ts: ts(h), seconds: min * 60, meters: None, incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: None, played: 0.0 };
        mark(&mut t, mon(), &[a("walk", 10, 15), a("bike", 12, 10)], 4.0);
        assert_eq!((t[0].walked, t[0].done), (25, false));
        mark(&mut t, mon(), &[a("walk", 10, 15), a("bike", 12, 10), a("run", 18, 12)], 4.0);
        assert_eq!((t[0].walked, t[0].done), (37, false), "hecho es llegar, no el 80 %");
        mark(&mut t, mon(), &[a("walk", 10, 15), a("bike", 12, 10), a("run", 18, 20)], 4.0);
        assert_eq!((t[0].walked, t[0].done), (45, true));
    }

    #[test]
    fn some_days_go_by_km() {
        // Más o menos la mitad, y siempre lo mismo para la misma fecha.
        let n = (0..120).filter(|d| by_km(mon() + Days::new(*d))).count();
        assert!((40..=80).contains(&n), "{n}");
        assert_eq!(by_km(mon()), by_km(mon()));
        assert_eq!((km_for(45, 3.6), km_for(10, 3.6), km_for(35, 4.0)), (2.5, 1.0, 2.5));
        // Un día por distancia: andando y corriendo con sus metros, la bici a su ritmo; hecho al llegar.
        let mut t = vec![Task { kind: "walk".into(), name: "Caminar".into(), minutes: 45, item: None, reps: false, cardio: true, done: false, walked: 0, km: Some(2.5), km_done: 0.0 }];
        let ts = |h: u32| mon().and_hms_opt(h, 0, 0).unwrap().and_local_timezone(chrono::Local).unwrap().timestamp();
        let a = |kind: &str, h, min: i64, m: Option<f64>| Activity { kind: kind.into(), ts: ts(h), seconds: min * 60, meters: m, incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: None, played: 0.0 };
        mark(&mut t, mon(), &[a("walk", 10, 20, Some(1200.0)), a("bike", 12, 15, Some(5000.0))], 4.0);
        assert_eq!((t[0].km_done, t[0].done), (2.2, false));
        mark(&mut t, mon(), &[a("walk", 10, 20, Some(1200.0)), a("bike", 12, 15, Some(5000.0)), a("run", 18, 3, Some(300.0))], 4.0);
        assert_eq!((t[0].km_done, t[0].done), (2.5, true));
    }

    #[test]
    fn nothing_without_the_assistant() {
        assert!(week(&db::test_db(), 1, mon()).unwrap().is_none());
    }

    #[test]
    fn stronger_people_get_harder_exercises() {
        let weak = fit(&Answers { chair: Some(7), pushups: Some(4), plank: Some(5), ..answers() });
        let strong = fit(&Answers { chair: Some(28), pushups: Some(15), pushup_kind: Some("flexion".into()), plank: Some(70), walking: 45, ..answers() });
        assert_eq!(kinds(&tasks(&weak, 0, 0, 0, false).1), ["walk", "sentarse", "flexion_mesa", "abdominal", "puente"]);
        assert_eq!(kinds(&tasks(&strong, 0, 0, 0, false).1), ["walk", "zancada", "flexion", "piernas", "superman"]);
        assert!(tasks(&strong, 1, 0, 0, false).1[0].minutes > tasks(&weak, 1, 0, 0, false).1[0].minutes);
    }

    #[test]
    fn caution_starts_gently() {
        let a = Answers { caution: true, chair: Some(28), plank: Some(90), walking: 60, ..answers() };
        let f = fit(&a);
        assert!(f.gentle && f.steps.values().all(|s| *s == 0) && f.walking == 20);
        assert!(!fit(&Answers { cleared: true, ..a }).gentle);
    }

    #[test]
    fn what_hurts_is_out() {
        for (k, out) in AVOID {
            let f = fit(&Answers { avoid: vec![k.into()], minutes: 45, chair: Some(30), plank: Some(90), ..answers() });
            for lv in 0..20 {
                for d in 0..7 {
                    let t = tasks(&f, d, lv, lv, false).1;
                    assert!(t.iter().all(|t| !out.contains(&t.kind.as_str()) && !(k == "suelo" && train::exercise(&t.kind).is_some_and(|e| e.floor))), "{k}: {:?}", kinds(&t));
                }
            }
        }
        let all = AVOID.iter().map(|(k, _)| k.to_string()).collect();
        assert!(tasks(&fit(&Answers { avoid: all, ..answers() }), 0, 0, 0, false).1.len() >= 3);
        assert!(assess(&db::test_db(), 1, &Answers { avoid: vec!["pelo".into()], ..answers() }, mon()).is_err());
    }

    #[test]
    fn it_stays_reasonable() {
        for minutes in [15, 20, 45] {
            for days in [2, 3] {
                let f = fit(&Answers { minutes, days, ..answers() });
                for lv in 0..80 {
                    let w = week_of(&f, mon(), lv, lv, false, &[], 4.0, &Body::default());
                    assert_eq!(w.iter().filter(|d| d.tasks.len() > 1).count(), days);
                    assert!(w[6].tasks.is_empty());
                    for t in w.iter().flat_map(|d| &d.tasks) {
                        assert!(t.minutes <= 75 && t.item.as_ref().is_none_or(|i| (2..=3).contains(&i.sets) && (5..=60).contains(&i.amount)), "{lv}: {t:?}");
                    }
                    for d in &w {
                        let floor: Vec<_> = d.tasks.iter().filter(|t| t.item.is_some()).map(|t| train::exercise(&t.kind).unwrap().floor).collect();
                        assert!(floor.windows(2).all(|x| x[0] <= x[1]));
                    }
                }
            }
        }
    }

    #[test]
    fn there_is_variety() {
        let f = fit(&Answers { minutes: 45, chair: Some(16), plank: Some(25), ..answers() });
        let seen: std::collections::BTreeSet<_> = (0..3).flat_map(|w| week_of(&f, mon(), w, w, false, &[], 4.0, &Body::default())).flat_map(|d| d.tasks).map(|t| t.kind).collect();
        assert!(seen.len() >= 11, "{seen:?}");
        for (_, l) in LADDERS {
            assert!(l.iter().flat_map(|r| r.iter()).all(|e| train::exercise(e).is_some()));
        }
        assert!(INSTEAD.iter().all(|(_, e)| train::exercise(e).is_some()));
    }

    #[test]
    fn only_a_done_week_moves_on() {
        let f = fit(&answers());
        let w = week_of(&f, mon(), 0, 0, false, &[], 4.0, &Body::default());
        let all: Vec<_> = w.iter().enumerate().flat_map(|(d, x)| x.tasks.iter().map(move |t| did(mon() + Days::new(d as u64), t))).collect();
        assert!(week_of(&f, mon(), 0, 0, false, &all, 4.0, &Body::default()).iter().flat_map(|d| &d.tasks).all(|t| t.done));
        assert_eq!(level(&f, mon(), 1, &all, 4.0, &Body::default()), 1);
        assert_eq!(level(&f, mon(), 1, &all[..5], 4.0, &Body::default()), 0);
        assert_eq!(level(&f, mon(), 3, &all, 4.0, &Body::default()), 1);
    }

    #[test]
    fn saying_how_it_went_moves_it() {
        let c = db::test_db();
        let f = assess(&c, 1, &answers(), mon()).unwrap();
        feedback(&c, 1, &["sentarse".into(), "sentarse".into(), "marcha".into()], 1).unwrap();
        let g = fitness(&c, 1).unwrap();
        assert_eq!(g.steps["piernas"], f.steps["piernas"] + 1);
        assert_eq!(g.steps["brazos"], f.steps["brazos"]);
        for _ in 0..30 {
            feedback(&c, 1, &["sentadilla".into()], -1).unwrap();
        }
        assert_eq!(fitness(&c, 1).unwrap().steps["piernas"], -STEPS);
        assert!(week(&c, 1, mon()).unwrap().unwrap().days[0].tasks.len() > 2);
    }

    #[test]
    fn on_a_sunday_it_starts_the_next_day() {
        let c = db::test_db();
        let sun = mon() + Days::new(6);
        assess(&c, 1, &answers(), sun).unwrap();
        let w = week(&c, 1, sun).unwrap().unwrap();
        assert_eq!((w.number, w.days[0].date.as_str(), w.days[0].tasks.len()), (1, "2027-03-08", 5));
        assert_eq!(week(&c, 1, sun + Days::new(8)).unwrap().unwrap().number, 2);
    }

    #[test]
    fn midweek_start_and_retest() {
        let c = db::test_db();
        let wed = mon() + Days::new(2);
        assess(&c, 1, &answers(), wed).unwrap();
        let w = week(&c, 1, wed).unwrap().unwrap();
        assert!(w.days[0].tasks.is_empty() && w.days[1].tasks.is_empty() && !w.days[2].tasks.is_empty() && !w.retest);
        assert!(week(&c, 1, wed + Days::new(28)).unwrap().unwrap().retest);
    }

    #[test]
    fn sore_days_are_gentler() {
        let f = Fitness { date: "2020-01-01".into(), gentle: false, avoid: vec![], walking: 30, days: 3, minutes: 25, steps: stretch::AREAS.map(|a| (a.to_string(), 5)).into() };
        let of = |sore: Sore| week_of(&f, mon(), 0, 0, false, &[], 4.0, &Body { sore: [(mon().to_string(), sore)].into(), ..Body::default() }).remove(0).tasks;
        let areas = |t: &[Task]| t.iter().filter(|t| t.item.is_some()).filter_map(|t| area_of(&t.kind)).collect::<Vec<_>>();
        let plain = of(Sore::new());
        let some = of([("piernas".to_string(), 1)].into());
        let legs = |t: &[Task]| t.iter().find(|t| area_of(&t.kind) == Some("piernas")).and_then(|t| t.item.clone()).unwrap();
        assert!(legs(&some).sets <= 2 && legs(&some).amount < legs(&plain).amount, "{:?} {:?}", legs(&some), legs(&plain));
        assert_eq!(areas(&some).len(), areas(&plain).len());
        let much = of([("piernas".to_string(), 2)].into());
        assert!(!areas(&much).contains(&"piernas") && areas(&much).len() == areas(&plain).len(), "{:?}", areas(&much));
        assert_eq!(much.iter().filter(|t| t.item.is_none()).count(), 1, "el paseo se queda");
        assert!(areas(&of(stretch::AREAS.map(|a| (a.to_string(), 2)).into())).is_empty());
    }
}
