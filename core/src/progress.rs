//! Progreso: estadísticas y logros. Todo se calcula del historial: si se corrige un dato, se corrigen solos.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use chrono::{Datelike, Days, Local, NaiveDate, TimeZone, Timelike};
use rusqlite::Connection;
use serde::Serialize;

use crate::{activity::Activity, made, menu::monday, pressure, relief, settings, share, stretch, train, walk};

/// Días activos que hacen buena una semana. Así un día de descanso o de enfermo no rompe la racha.
const WEEK_DAYS: usize = 3;
/// Minutos por semana que recomienda la OMS, como mínimo.
const WEEK_MINUTES: i64 = 150;
/// Un día de silla es bueno si ningún rato pasa de aquí, en segundos.
const LONG_SIT: i64 = 3600;
/// Con menos tiempo sentado que esto, el día no dice nada.
const SIT_DAY: i64 = 2 * 3600;
/// Semanas del calendario.
const CALENDAR: u64 = 26;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Goal {
    pub id: String,
    pub group: &'static str,
    pub title: String,
    pub icon: &'static str,
    /// Por dónde va, sin pasar de la meta.
    pub now: f64,
    pub target: f64,
    pub unit: &'static str,
    /// Cuándo se consiguió.
    pub date: Option<String>,
    /// Qué hay que hacer, en una frase (`explica.rs`).
    pub desc: String,
    /// La hora en que se vio conseguido, si se sabe (se guarda desde el 2026-12-21; los de antes, solo el día).
    pub at: Option<i64>,
}

impl Goal {
    pub fn is_secret(&self) -> bool {
        self.group == SECRET
    }

    /// Un secreto sin conseguir no dice de qué va.
    pub fn veiled(self) -> Self {
        if self.is_secret() && self.date.is_none() { Goal { title: "Secreto".into(), icon: "❓", now: 0.0, desc: "Un logro secreto: no se ve qué es hasta que lo consigues.".into(), ..self } } else { self }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Achievement {
    pub id: String,
    pub title: String,
    pub icon: &'static str,
    pub date: String,
    pub desc: String,
    /// Solo para ordenar: lo que se manda a los demás no cambia.
    #[serde(skip)]
    pub at: Option<i64>,
}

/// Un valor que solo sube, con el día de cada subida.
type Curve = Vec<(NaiveDate, f64)>;

pub(crate) const WALK: &str = "Camino";
const HABIT: &str = "Constancia";
pub(crate) const STRENGTH: &str = "Ejercicios";
pub(crate) const STRETCH: &str = "Estiramientos";
const CHAIR: &str = "Silla";
const HEALTH: &str = "Mediciones";
const WEIGHT: &str = "Peso";
const FOOD: &str = "Comida";
const SHOP: &str = "Tienda";
pub const TOGETHER: &str = "Juntos";
const SECRET: &str = "Secretos";
const ALL: &str = "Todos";

/// Se consigue o no, sin medias tintas.
fn once(out: &mut Vec<Goal>, group: &'static str, id: &str, icon: &'static str, title: &str, day: Option<NaiveDate>) {
    out.push(Goal { desc: String::new(), id: id.into(), group, title: title.into(), icon, now: if day.is_some() { 1.0 } else { 0.0 }, target: 1.0, unit: "", date: day.map(|d| d.to_string()), at: None });
}

/// Días seguidos, el máximo hasta cada uno.
fn in_a_row(days: &BTreeSet<NaiveDate>) -> Curve {
    let mut last: Option<(NaiveDate, f64)> = None;
    best(days.iter().map(|d| {
        let n = last.filter(|(p, _)| *p + Days::new(1) == *d).map_or(1.0, |(_, n)| n + 1.0);
        last = Some((*d, n));
        (*d, n)
    }))
}

/// «10.000»
fn big(n: f64) -> String {
    let s = format!("{n:.0}");
    let cut = s.len() % 3;
    let mut out = s[..cut].to_string();
    for (i, c) in s[cut..].chars().enumerate() {
        if i % 3 == 0 && !out.is_empty() {
            out.push('.');
        }
        out.push(c);
    }
    if s.len() == 4 { s } else { out }
}

fn add(out: &mut Vec<Goal>, group: &'static str, key: &str, unit: &'static str, curve: &Curve, tiers: &[(f64, &'static str)], title: impl Fn(f64) -> String) {
    for (target, icon) in tiers {
        let date = curve.iter().find(|(_, v)| v >= target).map(|(d, _)| d.to_string());
        let now = curve.last().map_or(0.0, |(_, v)| v.min(*target));
        out.push(Goal { desc: String::new(), id: format!("{key}-{target}"), group, title: title(*target), icon, now, target: *target, unit, date, at: None });
    }
}

/// Va sumando.
fn sum(it: impl Iterator<Item = (NaiveDate, f64)>) -> Curve {
    it.scan(0.0, |t, (d, v)| {
        *t += v;
        Some((d, *t))
    })
    .collect()
}

/// Se queda con el mayor hasta ese día.
fn best(it: impl Iterator<Item = (NaiveDate, f64)>) -> Curve {
    it.scan(0.0, |t: &mut f64, (d, v)| {
        *t = t.max(v);
        Some((d, *t))
    })
    .collect()
}

/// Los días, sin repetir y en orden, de unas marcas de tiempo.
fn days(ts: impl Iterator<Item = i64>) -> BTreeSet<NaiveDate> {
    ts.map(walk::day).collect()
}

/// Una vez por semana: el primer día de cada una.
fn weekly(days: &BTreeSet<NaiveDate>) -> Curve {
    let mut seen = BTreeSet::new();
    sum(days.iter().filter(|d| seen.insert(monday(**d))).map(|d| (*d, 1.0)))
}

/// El día en que cada semana llegó a los días activos que hacen falta, por su lunes.
fn good_weeks(active: &BTreeSet<NaiveDate>) -> BTreeMap<NaiveDate, NaiveDate> {
    let mut by: BTreeMap<NaiveDate, Vec<NaiveDate>> = BTreeMap::new();
    for d in active {
        by.entry(monday(*d)).or_default().push(*d);
    }
    by.into_iter().filter_map(|(w, d)| Some((w, *d.get(WEEK_DAYS - 1)?))).collect()
}

/// ¿Va la semana `b` justo después de la `a`? Las de viaje de en medio no cuentan.
fn follows(a: NaiveDate, b: NaiveDate, trips: &BTreeSet<NaiveDate>) -> bool {
    let mut w = a + Days::new(7);
    while w < b && trips.contains(&w) {
        w = w + Days::new(7);
    }
    w >= b
}

/// Semanas buenas seguidas hasta cada una. Las de viaje (`trips`, sus lunes) ni suman ni rompen, si no son buenas.
fn streaks(good: &BTreeMap<NaiveDate, NaiveDate>, trips: &BTreeSet<NaiveDate>) -> Vec<(NaiveDate, NaiveDate, i64)> {
    let mut out: Vec<(NaiveDate, NaiveDate, i64)> = Vec::new();
    for (w, d) in good {
        let n = out.last().filter(|(last, ..)| follows(*last, *w, trips)).map_or(1, |x| x.2 + 1);
        out.push((*w, *d, n));
    }
    out
}

/// La racha de ahora: la semana en curso suma si ya está cumplida, pero no rompe nada si aún no.
fn streak_now(all: &[(NaiveDate, NaiveDate, i64)], today: NaiveDate, trips: &BTreeSet<NaiveDate>) -> i64 {
    all.last().filter(|(w, ..)| follows(*w, monday(today), trips)).map_or(0, |x| x.2)
}

/// Ratos en la silla, de quien esté delante del PC: (inicio, fin).
fn sits(db: &Connection) -> Result<Vec<(i64, i64)>> {
    let mut st = db.prepare("SELECT start, end FROM sitting ORDER BY start")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Segundos sentado, rato más largo y veces que se ha levantado cada día. Cada rato cuenta entero en el día en que empieza.
fn chair_days(sits: &[(i64, i64)]) -> BTreeMap<NaiveDate, (i64, i64, i64)> {
    let mut by: BTreeMap<_, (i64, i64, i64)> = BTreeMap::new();
    for (a, b) in sits {
        let d = by.entry(walk::day(*a)).or_default();
        *d = (d.0 + b - a, d.1.max(b - a), d.2 + 1);
    }
    by
}

fn is_strength_zone(kind: &str) -> Option<&'static str> {
    train::exercise(kind).filter(|e| !e.cardio).map(|e| e.area.as_str())
}

fn zones() -> Vec<&'static str> {
    let mut z: Vec<&str> = Vec::new();
    for e in train::exercises().iter().filter(|e| !e.cardio) {
        if !z.contains(&e.area.as_str()) {
            z.push(&e.area);
        }
    }
    z
}

fn count(n: f64, one: &str, many: &str) -> String {
    if n == 1.0 { one.into() } else { many.replace("{}", &n.to_string()) }
}

/// Todos los logros, conseguidos o no. `all`, por orden de fecha.
pub fn goals(db: &Connection, user: i64, all: &[Activity], today: NaiveDate) -> Result<Vec<Goal>> {
    let mut out = Vec::new();
    let o = &mut out;
    let at = |a: &Activity| walk::day(a.ts);
    let km = |a: &Activity| a.meters.unwrap_or(0.0) / 1000.0;
    let walks = || all.iter().filter(|a| walk::is_walk(a));

    add(o, WALK, "km", "km", &sum(walks().map(|a| (at(a), km(a)))), &[(1.0, "👟"), (10.0, "🥉"), (50.0, "🥈"), (100.0, "🥇"), (250.0, "🏆"), (500.0, "🏅"), (1000.0, "🌍")], |n| count(n, "Primer kilómetro", "{} km caminados"));
    add(o, WALK, "paseo", "km", &best(walks().map(|a| (at(a), km(a)))), &[(3.0, "🚶"), (5.0, "🥾"), (10.0, "⛰️"), (15.0, "🏕️"), (21.1, "🎌")], |n| if n == 21.1 { "Un paseo de media maratón, 21,1 km".into() } else { format!("Un paseo de {n} km") });
    // Las hechas en el programa, aparte: no cuentan para tenerlos todos. Si se ha quitado, solo queda si se terminó.
    for r in walk::routes() {
        let curve = sum(walks().filter(|a| a.route.as_deref() == Some(r.id.as_str())).map(|a| (at(a), a.route_meters() / 1000.0)));
        if r.hidden && curve.last().is_none_or(|x| x.1 < r.len()) {
            continue;
        }
        add(o, if r.custom { made::GROUP } else { WALK }, "ruta", "km", &curve, &[(r.len(), "🗺️")], |_| format!("Ruta terminada: {}", r.name));
        o.last_mut().expect("recién añadido").id = format!("ruta-{}", r.id);
    }

    // Los pasos salen de lo andado y la altura, como en «Caminar juntos».
    let height: f64 = db.query_row("SELECT height_cm FROM users WHERE id=?1", [user], |r| r.get(0)).unwrap_or(170.0);
    let mut per_day: BTreeMap<NaiveDate, Vec<&Activity>> = BTreeMap::new();
    for a in walks() {
        per_day.entry(at(a)).or_default().push(a);
    }
    let steps: Vec<(NaiveDate, i64)> = per_day.iter().map(|(d, l)| (*d, share::steps(l.iter().copied(), height))).collect();
    let by_day = || steps.iter().map(|(d, n)| (*d, *n as f64));
    add(o, WALK, "pasos-dia", "pasos", &best(by_day()), &[(5000.0, "👣"), (10000.0, "🎽"), (15000.0, "🚀"), (20000.0, "🦸")], |n| format!("{} pasos en un día", big(n)));
    add(o, WALK, "pasos", "pasos", &sum(by_day()), &[(1e5, "🧭"), (5e5, "🛤️"), (1e6, "🌠")], |n| if n == 1e6 { "Un millón de pasos".into() } else { format!("{} pasos en total", big(n)) });
    add(o, WALK, "paseos", "paseos", &sum(walks().map(|a| (at(a), 1.0))), &[(10.0, "🔟"), (50.0, "🎒"), (100.0, "💯")], |n| format!("{n} paseos"));
    add(o, WALK, "rato", "minutos", &best(walks().map(|a| (at(a), a.seconds as f64 / 60.0))), &[(30.0, "⏲️"), (60.0, "⌛"), (90.0, "🕰️")], |n| if n == 90.0 { "Hora y media andando de un tirón".into() } else if n == 60.0 { "Una hora andando de un tirón".into() } else { format!("{n} minutos andando de un tirón") });
    let speed = walks().filter(|a| a.seconds >= 600).map(|a| (at(a), (km(a) * 36000.0 / a.seconds as f64).round() / 10.0));
    add(o, WALK, "ritmo", "km/h", &best(speed), &[(5.0, "🏎️"), (6.0, "💨")], |n| format!("10 minutos o más a {n} km/h de media"));
    once(o, WALK, "cuesta", "🧗‍♂️", "20 minutos con una cuesta del 5 % o más", walks().find(|a| a.seconds >= 1200 && a.incline.unwrap_or(0.0) >= 5.0).map(at));
    add(o, WALK, "andar-seguidos", "días", &in_a_row(&days(walks().map(|a| a.ts))), &[(3.0, "🔥"), (7.0, "☄️"), (14.0, "🌋"), (30.0, "🌞")], |n| format!("Andar {n} días seguidos"));
    let runs = || all.iter().filter(|a| a.kind == "run");
    add(o, WALK, "correr", "km", &sum(runs().map(|a| (at(a), km(a)))), &[(1.0, "🏃"), (10.0, "🦌"), (50.0, "🐆"), (100.0, "🏁")], |n| count(n, "Primer kilómetro corriendo", "{} km corriendo"));
    add(o, WALK, "correr-rato", "minutos", &best(runs().map(|a| (at(a), a.seconds as f64 / 60.0))), &[(5.0, "⏱️"), (15.0, "🎽"), (30.0, "🦅")], |n| format!("{n} minutos corriendo de un tirón"));
    let mut along: BTreeMap<&str, f64> = BTreeMap::new();
    let (mut climbs, mut stops) = (Vec::new(), Vec::new());
    for a in walks() {
        let Some(r) = a.route.as_deref().and_then(walk::route) else { continue };
        let k = along.entry(&r.id).or_default();
        let to = (*k + a.route_meters() / 1000.0).min(r.len());
        climbs.push((at(a), relief::climb(&r.id, *k, to)));
        stops.push((at(a), r.stops.iter().filter(|s| s.1 > *k && s.1 <= to).count() as f64));
        *k = to;
    }
    add(o, WALK, "subida", "metros", &sum(climbs.into_iter()), &[(100.0, "⛰️"), (1000.0, "🐐"), (3479.0, "🏔️"), (8849.0, "🗻")], |n| match n as i32 { 3479 => "Subir lo que mide el Mulhacén, 3479 m".into(), 8849 => "Subir lo que mide el Everest, 8849 m".into(), m => format!("{m} metros de subida en las rutas") });
    add(o, WALK, "paradas", "paradas", &sum(stops.into_iter()), &[(1.0, "📮"), (10.0, "🗂️"), (25.0, "🌐")], |n| count(n, "Llegar a la primera parada de una ruta", "{} paradas de las rutas"));

    let active = days(all.iter().map(|a| a.ts));
    add(o, HABIT, "dias", "días", &sum(active.iter().map(|d| (*d, 1.0))), &[(5.0, "🌱"), (20.0, "📅"), (50.0, "🔥"), (100.0, "💎"), (250.0, "🌳")], |n| format!("{n} días activos"));
    add(o, HABIT, "seguidos", "días", &in_a_row(&active), &[(7.0, "🗓️"), (14.0, "📌"), (30.0, "🏯")], |n| format!("Ejercicio {n} días seguidos"));
    let good = good_weeks(&active);
    let trips = crate::trip::weeks(db, today)?;
    add(o, HABIT, "racha", "semanas", &best(streaks(&good, &trips).iter().map(|(_, d, n)| (*d, *n as f64))), &[(2.0, "🔗"), (4.0, "⛓️"), (8.0, "🧗"), (12.0, "🚀"), (26.0, "🌟"), (52.0, "👑")], |n| format!("{n} semanas seguidas con {WEEK_DAYS} días activos"));
    let mut minutes: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    let mut full = Vec::new();
    for a in all {
        let m = minutes.entry(monday(at(a))).or_default();
        let before = *m;
        *m += a.seconds;
        if before < WEEK_MINUTES * 60 && *m >= WEEK_MINUTES * 60 {
            full.push((at(a), 1.0));
        }
    }
    add(o, HABIT, "oms", "semanas", &sum(full.into_iter()), &[(1.0, "⏱️"), (4.0, "⏳"), (12.0, "🕰️"), (26.0, "🎖️")], |n| count(n, "Una semana de 150 minutos", "{} semanas de 150 minutos"));

    let sets = || all.iter().filter(|a| !a.sets.is_empty());
    add(o, STRENGTH, "ejercicios", "ejercicios", &sum(sets().map(|a| (at(a), 1.0))), &[(1.0, "💪"), (25.0, "🏋️"), (100.0, "⭐"), (300.0, "🦾")], |n| count(n, "Primer ejercicio", "{} ejercicios hechos"));
    let reps = sets().filter(|a| train::exercise(&a.kind).is_some_and(|e| e.unit == "reps")).map(|a| (at(a), a.sets.iter().sum::<i32>() as f64));
    add(o, STRENGTH, "reps", "repeticiones", &sum(reps), &[(500.0, "🔢"), (2000.0, "📈"), (10000.0, "🗿")], |n| format!("{} repeticiones en total", if n == 10000.0 { "10.000".into() } else { n.to_string() }));
    let mut seen = BTreeSet::new();
    let book = train::exercises().len() as f64;
    add(o, STRENGTH, "variedad", "ejercicios", &sum(sets().filter(|a| seen.insert(a.kind.as_str())).map(|a| (at(a), 1.0))), &[(5.0, "🎲"), (12.0, "🎨"), (book, "🧩")], |n| if n == book { "Todos los ejercicios del catálogo".into() } else { format!("{n} ejercicios distintos") });
    let mut week: BTreeMap<NaiveDate, BTreeSet<&str>> = BTreeMap::new();
    let total = zones().len();
    let mut whole = Vec::new();
    for a in sets() {
        if let Some(z) = is_strength_zone(&a.kind) {
            let w = week.entry(monday(at(a))).or_default();
            if w.insert(z) && w.len() == total {
                whole.push((at(a), 1.0));
            }
        }
    }
    add(o, STRENGTH, "entero", "semanas", &sum(whole.into_iter()), &[(1.0, "🧍"), (4.0, "🤸"), (12.0, "🏛️")], |n| count(n, "Todo el cuerpo en una semana", "{} semanas trabajando todo el cuerpo"));
    let mut top: BTreeMap<&str, i32> = BTreeMap::new();
    let mut beaten = Vec::new();
    for a in sets() {
        let v = a.sets.iter().copied().max().unwrap_or(0);
        match top.get(a.kind.as_str()) {
            Some(t) if v <= *t => continue,
            Some(_) => beaten.push((at(a), 1.0)),
            None => {}
        }
        top.insert(&a.kind, v);
    }
    add(o, STRENGTH, "record", "récords", &sum(beaten.into_iter()), &[(1.0, "🎯"), (10.0, "⚡"), (30.0, "💥")], |n| count(n, "Primer récord superado", "{} récords superados"));
    add(o, STRENGTH, "plancha", "segundos", &best(sets().filter(|a| a.kind == "plancha").map(|a| (at(a), a.sets.iter().copied().max().unwrap_or(0) as f64))), &[(30.0, "🪵"), (60.0, "🧱"), (120.0, "🪨"), (180.0, "🧘")], |n| format!("Plancha de {n} segundos"));
    // Cuentan todas las variantes: con las rodillas, en la pared…
    let of = |kind: &'static str| sum(sets().filter(move |a| share::common(&a.kind) == kind && train::exercise(&a.kind).is_some_and(|e| e.unit == "reps")).map(|a| (at(a), a.sets.iter().sum::<i32>() as f64)));
    add(o, STRENGTH, "sentadillas", "sentadillas", &of("squat"), &[(100.0, "🦵"), (1000.0, "🦿")], |n| format!("{n} sentadillas"));
    add(o, STRENGTH, "flexiones", "flexiones", &of("pushup"), &[(100.0, "🤜"), (1000.0, "🦍")], |n| format!("{n} flexiones"));
    add(o, STRENGTH, "abdominales", "abdominales", &of("crunch"), &[(500.0, "🔩")], |n| format!("{n} abdominales"));
    add(o, STRENGTH, "bici", "km", &sum(all.iter().filter(|a| a.kind == "bike").map(|a| (at(a), km(a)))), &[(10.0, "🚲"), (50.0, "🛞"), (100.0, "🚴"), (500.0, "🚵")], |n| format!("{n} km en bici"));

    let soft = stretch::history(db, user)?;
    let on = |d: &stretch::Done| walk::day(d.ts);
    add(o, STRETCH, "estirar", "veces", &sum(soft.iter().map(|d| (on(d), 1.0))), &[(1.0, "🙆"), (10.0, "🎋"), (50.0, "🩰"), (100.0, "🐈")], |n| count(n, "Primera vez estirando", "Estirar {} veces"));
    add(o, STRETCH, "estirar-minutos", "minutos", &sum(soft.iter().map(|d| (on(d), d.seconds as f64 / 60.0))), &[(60.0, "🪢"), (300.0, "🎐"), (1000.0, "🧘‍♂️")], |n| if n == 60.0 { "Una hora estirando, en total".into() } else { format!("{n} minutos estirando, en total") });
    let mut tried = BTreeSet::new();
    let book = stretch::all().len() as f64;
    add(o, STRETCH, "estirar-distintos", "estiramientos", &sum(soft.iter().map(|d| (on(d), d.items.iter().filter(|i| tried.insert(i.0.clone())).count() as f64))), &[(7.0, "🪁"), (book, "🐙")], |n| if n == book { "Todos los estiramientos".into() } else { format!("{n} estiramientos distintos") });
    // Los días que se ha estirado después de hacer algo, como toca.
    let after: BTreeSet<NaiveDate> = soft.iter().filter(|d| all.iter().any(|a| at(a) == on(d) && a.ts <= d.ts)).map(on).collect();
    add(o, STRETCH, "estirar-despues", "días", &sum(after.iter().map(|d| (*d, 1.0))), &[(5.0, "🧊"), (20.0, "🌾"), (60.0, "🎏")], |n| format!("{n} días estirando después del ejercicio"));
    add(o, STRETCH, "estirar-seguidos", "días", &in_a_row(&soft.iter().map(on).collect()), &[(3.0, "🎗️"), (7.0, "🌊")], |n| format!("Estirar {n} días seguidos"));

    let sits = sits(db)?;
    // El día de hoy aún puede estropearse.
    let calm = chair_days(&sits).into_iter().filter(|(d, (t, l, _))| *d < today && *t >= SIT_DAY && *l <= LONG_SIT).map(|(d, _)| (d, 1.0));
    add(o, CHAIR, "silla", "días", &sum(calm), &[(1.0, "🪑"), (5.0, "🍃"), (20.0, "🌿"), (60.0, "🌲")], |n| count(n, "Un día sin estar más de una hora seguida sentado", "{} días sin estar más de una hora seguida sentado"));
    add(o, CHAIR, "levantarse", "veces", &sum(sits.iter().map(|(_, b)| (walk::day(*b), 1.0))), &[(50.0, "🧎"), (250.0, "🐇"), (1000.0, "🦘")], |n| format!("Levantarte {n} veces"));

    let mut st = db.prepare("SELECT ts, weight FROM measurements WHERE user_id=?1 ORDER BY ts")?;
    let scale: Vec<(i64, f64)> = st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let weighed: Vec<i64> = scale.iter().map(|s| s.0).collect();
    let weigh_days = days(weighed.iter().copied());
    add(o, HEALTH, "pesadas", "días", &sum(weigh_days.iter().map(|d| (*d, 1.0))), &[(1.0, "⚖️"), (10.0, "🔖"), (50.0, "🏵️"), (100.0, "🎗️"), (250.0, "🔱"), (365.0, "🪐")], |n| count(n, "Primera pesada", "{} días pesándote"));
    add(o, HEALTH, "pesadas-seguidas", "días", &in_a_row(&weigh_days), &[(7.0, "📆"), (30.0, "🌅")], |n| format!("Pesarte {n} días seguidos"));
    let tiers = [(4.0, "📋"), (12.0, "📒"), (26.0, "📚")];
    add(o, HEALTH, "peso", "semanas", &weekly(&days(weighed.into_iter())), &tiers, |n| format!("{n} semanas pesándote"));
    add(o, HEALTH, "tension", "semanas", &weekly(&days(pressure::all(db, user)?.iter().map(|r| r.ts))), &tiers, |n| format!("{n} semanas tomándote la tensión"));
    let waists = crate::waist::all(db, user)?;
    add(o, HEALTH, "cintura-semanas", "semanas", &weekly(&days(waists.iter().map(|w| w.ts))), &tiers[..2], |n| format!("{n} semanas midiéndote la cintura"));

    weight_goals(o, db, user, &scale)?;

    let mut st = db.prepare("SELECT ts FROM eaten WHERE user_id=?1 ORDER BY ts")?;
    let eaten = days(st.query_map([user], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?.into_iter());
    add(o, FOOD, "comida", "días", &sum(eaten.iter().map(|d| (*d, 1.0))), &[(1.0, "🥗"), (7.0, "🍎"), (30.0, "🍲"), (100.0, "🧑‍🍳"), (365.0, "🏺")], |n| count(n, "Primer día apuntando lo que comes", "{} días apuntando lo que comes"));
    add(o, FOOD, "comida-seguida", "días", &in_a_row(&eaten), &[(7.0, "🍽️")], |n| format!("{n} días seguidos apuntando lo que comes"));

    // Más (2026-12-17): la tienda, los comodines, el plan, la cinta, las recetas y la tensión.
    let mut st = db.prepare("SELECT item, price, ts, state FROM rewards WHERE user_id=?1 ORDER BY ts, id")?;
    let shop: Vec<(String, i64, i64, String)> = st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    let treats = || shop.iter().filter(|b| b.0 != crate::rewards::JOKER && b.3 != "gift");
    let item = |b: &(String, i64, i64, String)| crate::rewards::item(&b.0);
    let eaten_treats = || treats().filter(|b| b.3 == "eaten");
    add(o, SHOP, "vales", "premios", &sum(eaten_treats().map(|b| (walk::day(b.2), 1.0))), &[(1.0, "🍬"), (10.0, "🍰"), (50.0, "🎂")], |n| count(n, "Primer capricho: un premio de la tienda", "{} premios de la tienda"));
    let mut tasted = BTreeSet::new();
    add(o, SHOP, "premios-distintos", "premios", &sum(eaten_treats().filter(|b| tasted.insert(b.0.clone())).map(|b| (walk::day(b.2), 1.0))), &[(5.0, "🍱"), (15.0, "🧺"), (30.0, "🏪")], |n| format!("{n} premios distintos"));
    once(o, SHOP, "oferta", "🏷️", "Cazador de ofertas: un premio rebajado", treats().find(|b| item(b).is_some_and(|i| b.1 < crate::rewards::price(i))).map(|b| walk::day(b.2)));
    once(o, SHOP, "temporada", "🍂", "De temporada: un premio de su época", treats().find(|b| item(b).is_some_and(|i| i.season.is_some())).map(|b| walk::day(b.2)));
    once(o, SHOP, "raro", "🦄", "Capricho raro: uno de los que salen poco", treats().find(|b| item(b).is_some_and(|i| i.rare)).map(|b| walk::day(b.2)));
    let (jokers, spent) = crate::agenda::jokers(db, user, today)?;
    once(o, SHOP, "comodin-comprado", "🃏", "Precavido: comprar un comodín", jokers.first().copied());
    once(o, SHOP, "comodin-salva", "🛟", "Salvado por la campana: un comodín comprado salva la racha", spent.first().copied());

    // Los días del plan, cerrados: cumplidos, y semanas sin fallar ninguno (sin necesitar comodín).
    let (plan_days, _) = crate::agenda::closed(db, user, today)?;
    add(o, HABIT, "plan-dias", "días", &sum(plan_days.iter().filter(|(_, s)| *s == crate::agenda::State::Done).map(|(d, _)| (*d, 1.0))), &[(1.0, "✅"), (10.0, "📗"), (50.0, "📘"), (100.0, "📙")], |n| count(n, "Primer día del plan cumplido", "{} días del plan cumplidos"));
    let mut by_week: BTreeMap<NaiveDate, (bool, bool)> = BTreeMap::new();
    for (d, s) in &plan_days {
        let w = by_week.entry(monday(*d)).or_default();
        w.0 |= *s == crate::agenda::State::Done;
        w.1 |= *s == crate::agenda::State::Missed;
    }
    // Solo las semanas ya acabadas.
    let clean: Vec<(NaiveDate, bool)> = by_week.into_iter().filter(|(w, (_, missed))| *w < monday(today) && (*missed || !trips.contains(w))).map(|(w, (done, missed))| (w + Days::new(6), done && !missed)).collect();
    add(o, HABIT, "semanas-perfectas", "semanas", &sum(clean.iter().filter(|(_, ok)| *ok).map(|(d, _)| (*d, 1.0))), &[(1.0, "🌈"), (4.0, "🏅"), (12.0, "🏆")], |n| count(n, "Semana perfecta: todo lo del plan, sin comodín", "{} semanas perfectas"));
    let mut run = (None::<NaiveDate>, 0.0);
    let no_net = best(clean.iter().map(|(d, ok)| {
        run.1 = if !*ok { 0.0 } else if run.0.is_some_and(|p| follows(monday(p), monday(*d), &trips)) { run.1 + 1.0 } else { 1.0 };
        run.0 = Some(*d);
        (*d, run.1)
    }));
    add(o, HABIT, "sin-red", "semanas", &no_net, &[(4.0, "🎪"), (12.0, "🤹"), (26.0, "🧭")], |n| format!("Sin red: {n} semanas seguidas sin necesitar comodín"));

    add(o, WALK, "cinta-horas", "horas", &sum(walks().filter(|a| a.source == "treadmill").map(|a| (at(a), a.seconds as f64 / 3600.0))), &[(10.0, "📺"), (50.0, "🎬"), (100.0, "🎞️")], |n| format!("{n} horas en la cinta"));
    add(o, WALK, "km-dia", "km", &best(per_day.iter().map(|(d, l)| (*d, l.iter().map(|a| km(a)).sum()))), &[(8.0, "🌄"), (12.0, "🛣️"), (20.0, "🏜️")], |n| format!("{n} km en un día"));
    add(o, STRENGTH, "series", "series", &sum(sets().map(|a| (at(a), a.sets.len() as f64))), &[(100.0, "🧮"), (500.0, "🏗️"), (1000.0, "🏰")], |n| format!("{n} series"));
    let mut st = db.prepare("SELECT day FROM menu WHERE user_id=?1 AND done=1 ORDER BY day")?;
    let cooked: Vec<NaiveDate> = st.query_map([user], |r| r.get::<_, String>(0))?.filter_map(|d| d.ok()?.parse().ok()).collect();
    add(o, FOOD, "recetas", "recetas", &sum(cooked.iter().map(|d| (*d, 1.0))), &[(1.0, "🍳"), (10.0, "🥘"), (50.0, "👨‍🍳"), (150.0, "🔪")], |n| count(n, "Primera receta del menú cocinada", "{} recetas del menú cocinadas"));
    let readings = pressure::all(db, user)?;
    add(o, HEALTH, "tomas", "tomas", &sum(readings.iter().map(|r| (walk::day(r.ts), 1.0))), &[(10.0, "🩺"), (50.0, "💓"), (100.0, "🫀")], |n| format!("{n} tomas de tensión"));

    // Secretos de la tienda y los comodines.
    once(o, SECRET, "secreto-romper", "💔", "Arrepentido: romper un vale", shop.iter().find(|b| b.3 == "broken").map(|b| walk::day(b.2)));
    once(o, SECRET, "secreto-pizza", "🍕", "Noche de pizza: la pizza entera de la tienda", treats().find(|b| b.0 == "pizza").map(|b| walk::day(b.2)));
    let mut held = (0i32, None::<NaiveDate>);
    let mut moves: Vec<(NaiveDate, i32)> = jokers.iter().map(|d| (*d, 1)).chain(spent.iter().map(|d| (*d, -1))).collect();
    moves.sort();
    for (d, k) in moves {
        held.0 += k;
        if held.0 >= 3 && held.1.is_none() {
            held.1 = Some(d);
        }
    }
    once(o, SECRET, "secreto-ardilla", "🐿️", "Ardilla: tres comodines guardados a la vez", held.1);

    out.extend(share::together(db, user));

    let o = &mut out;
    let hour = |a: &Activity| Local.timestamp_opt(a.ts, 0).earliest().map_or(12, |t| t.hour());
    let mut walked = BTreeSet::new();
    once(o, SECRET, "secreto-doble", "✌️", "Doble turno: dos paseos en un día", walks().map(at).find(|d| !walked.insert(*d)));
    once(o, SECRET, "secreto-noche", "🦉", "Búho: un paseo después de medianoche", walks().find(|a| hour(a) < 5).map(at));
    once(o, SECRET, "secreto-alba", "🐓", "Gallo: un paseo antes de las 7 de la mañana", walks().find(|a| (5..7).contains(&hour(a))).map(at));
    // El día de hoy aún puede cambiar.
    let done = || steps.iter().filter(|(d, _)| *d < today);
    once(o, SECRET, "secreto-sietes", "🎰", "Pleno de sietes: 7777 pasos justos en un día", done().find(|(_, n)| *n == 7777).map(|x| x.0));
    let mirror = |n: i64| n >= 10000 && n.to_string().chars().rev().collect::<String>() == n.to_string();
    once(o, SECRET, "secreto-capicua", "🔁", "Capicúa: un día con 10.000 pasos o más que se leen igual del revés", done().find(|(_, n)| mirror(*n)).map(|x| x.0));
    once(o, SECRET, "secreto-navidad", "🎄", "Un paseo el día de Navidad", walks().map(at).find(|d| (d.month(), d.day()) == (12, 25)));
    once(o, SECRET, "secreto-redondo", "🎱", "En el clavo: una pesada de kilos justos", scale.iter().find(|s| s.1 > 0.0 && s.1.fract() == 0.0).map(|s| walk::day(s.0)));
    once(o, SECRET, "secreto-ano", "🥂", "Año nuevo: pesarte el 1 de enero", weigh_days.iter().copied().find(|d| (d.month(), d.day()) == (1, 1)));
    once(o, SECRET, "secreto-vuelta", "🔙", "La vuelta: pesarte tras dos semanas o más sin hacerlo", weigh_days.iter().zip(weigh_days.iter().skip(1)).find(|(a, b)| (**b - **a).num_days() >= 14).map(|(_, b)| *b));
    // Más secretos (2026-12-17).
    let wd = |d: &NaiveDate| d.weekday();
    once(o, SECRET, "secreto-pi", "🥧", "Número pi: un paseo de 3,14 km justos", walks().find(|a| (3140.0..3150.0).contains(&(km(a) * 1000.0))).map(at));
    once(o, SECRET, "secreto-martes13", "🐈‍⬛", "Sin supersticiones: un paseo un martes 13", walks().map(at).find(|d| d.day() == 13 && wd(d) == chrono::Weekday::Tue));
    once(o, SECRET, "secreto-verano", "🌻", "El día más largo: un paseo el 21 de junio", walks().map(at).find(|d| (d.month(), d.day()) == (6, 21)));
    let birth = crate::db::users(db)?.into_iter().find(|u| u.id == user).and_then(|u| u.birth_date.parse::<NaiveDate>().ok());
    once(o, SECRET, "secreto-cumple", "🎂", "Feliz cumpleaños: ejercicio el día de tu cumpleaños", birth.and_then(|b| active.iter().copied().find(|d| (d.month(), d.day()) == (b.month(), b.day()))));
    once(o, SECRET, "secreto-finde", "🛋️", "Sin sofá: ejercicio el sábado y el domingo del mismo fin de semana", active.iter().copied().find(|d| wd(d) == chrono::Weekday::Sun && active.contains(&(*d - Days::new(1)))));
    once(o, SECRET, "secreto-gato", "🐱", "Como un gato: estirar un día sin ejercicio", soft.iter().map(on).find(|d| *d < today && !active.contains(d)));
    let lifted = days(sets().map(|a| a.ts));
    once(o, SECRET, "secreto-completo", "🎛️", "Día completo: andar, hacer la tabla y pesarte el mismo día", per_day.keys().copied().find(|d| lifted.contains(d) && weigh_days.contains(d)));
    let mut week_km: BTreeMap<NaiveDate, f64> = BTreeMap::new();
    let mut marathon = None;
    for a in walks() {
        let k = week_km.entry(monday(at(a))).or_default();
        *k += km(a);
        if *k >= 42.195 && marathon.is_none() {
            marathon = Some(at(a));
        }
    }
    once(o, SECRET, "secreto-maraton", "🏛️", "Maratón por entregas: 42,2 km en una semana", marathon);
    // Cinco lunes seguidos con ejercicio: la semana se empieza bien.
    let mut mondays = (None::<NaiveDate>, 0, None::<NaiveDate>);
    for d in active.iter().filter(|d| wd(d) == chrono::Weekday::Mon) {
        mondays.1 = if mondays.0.is_some_and(|p| p + Days::new(7) == *d) { mondays.1 + 1 } else { 1 };
        mondays.0 = Some(*d);
        if mondays.1 >= 5 && mondays.2.is_none() {
            mondays.2 = Some(*d);
        }
    }
    once(o, SECRET, "secreto-lunes", "☕", "Sin excusas: ejercicio cinco lunes seguidos", mondays.2);
    once(o, SECRET, "secreto-reyes", "🐪", "Roscón: un paseo el día de Reyes", walks().map(at).find(|d| (d.month(), d.day()) == (1, 6)));
    once(o, SECRET, "secreto-valentin", "💘", "Con amor: un paseo el 14 de febrero", walks().map(at).find(|d| (d.month(), d.day()) == (2, 14)));
    once(o, SECRET, "secreto-metro", "📏", "Al metro: un paseo de 5,00 km exactos", walks().find(|a| (5000.0..5010.0).contains(&a.meters.unwrap_or(0.0))).map(at));
    once(o, SECRET, "secreto-mezcla", "🎨", "Triatlón casero: andar, correr y bici en el mismo día", per_day.keys().copied().find(|d| [&["run"][..], &["bike"]].iter().all(|k| all.iter().any(|a| at(a) == *d && k.contains(&a.kind.as_str())))));
    if !crate::injury::bike(db) {
        // Sin bici, los que la piden no se proponen; los ya conseguidos se quedan.
        out.retain(|g| g.date.is_some() || !(g.id.starts_with("bici-") || g.id == "secreto-mezcla"));
    }
    out.push(crown(&out));
    let stamps = stamps(db, user);
    for g in &mut out {
        g.desc = crate::explica::explain(&g.id, g.target);
        g.at = stamped(&stamps, g);
    }
    Ok(out)
}

/// Conseguido antes de que se guardara la hora: no se sabe.
const UNKNOWN: i64 = -1;

fn stamps_key(user: i64) -> String {
    format!("goals-at:{user}")
}

/// Cuándo se vio conseguido cada uno: logro → segundos.
fn stamps(db: &Connection, user: i64) -> BTreeMap<String, i64> {
    settings::text(db, &stamps_key(user)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// La hora guardada vale si es del día en que se consiguió (si se borró lo que lo dio y se volvió a ganar otro día, no).
fn stamped(stamps: &BTreeMap<String, i64>, g: &Goal) -> Option<i64> {
    stamps.get(&g.id).copied().filter(|t| g.date.as_deref() == Some(walk::day(*t).to_string().as_str()))
}

/// Apunta la hora de los conseguidos hoy que aún no la tienen. Hay que llamarlo a menudo: la hora es cuando se ve. Los de días
/// pasados se quedan sin hora (con el programa cerrado, no se sabe), y la primera vez, los que ya había (`UNKNOWN`).
pub fn stamp(db: &Connection, user: i64, goals: &mut [Goal], now: i64) -> Result<()> {
    let today = walk::day(now).to_string();
    let first = settings::text(db, &stamps_key(user)).is_none();
    let mut all = stamps(db, user);
    let mut changed = first;
    for g in goals.iter_mut().filter(|g| g.at.is_none() && g.date.as_deref() == Some(today.as_str())) {
        if let Some(t) = stamped(&all, g) {
            g.at = Some(t);
            continue;
        }
        if first {
            all.insert(g.id.clone(), UNKNOWN);
            continue;
        }
        if all.get(&g.id) == Some(&UNKNOWN) {
            continue;
        }
        all.insert(g.id.clone(), now);
        g.at = Some(now);
        changed = true;
    }
    if changed {
        settings::set_text(db, &stamps_key(user), &serde_json::to_string(&all)?)?;
    }
    Ok(())
}

/// Media de los días con pesada de la semana que acaba en cada uno, si hay al menos 3: un día suelto sube y baja por el agua y la comida.
fn smooth(scale: &[(i64, f64)]) -> Vec<(NaiveDate, f64)> {
    let mut by_day: BTreeMap<NaiveDate, Vec<f64>> = BTreeMap::new();
    for (ts, w) in scale.iter().filter(|s| s.1 > 0.0) {
        by_day.entry(walk::day(*ts)).or_default().push(*w);
    }
    let daily: Vec<(NaiveDate, f64)> = by_day.into_iter().map(|(d, v)| (d, v.iter().sum::<f64>() / v.len() as f64)).collect();
    daily
        .iter()
        .filter_map(|(d, _)| {
            let week: Vec<f64> = daily.iter().filter(|(x, _)| *x <= *d && (*d - *x).num_days() < 7).map(|x| x.1).collect();
            // Con menos de 3 días no es una media: sería otra vez el dato suelto.
            (week.len() >= 3).then(|| (*d, week.iter().sum::<f64>() / week.len() as f64))
        })
        .collect()
}

/// Bajar de peso, siempre por la media de una semana (desde la de la primera semana), el IMC y la cintura.
fn weight_goals(o: &mut Vec<Goal>, db: &Connection, user: i64, scale: &[(i64, f64)]) -> Result<()> {
    let s = smooth(scale);
    // El punto de partida: la media de la primera semana con pesadas.
    let start = s.iter().take_while(|(d, _)| s.first().is_some_and(|f| (*d - f.0).num_days() < 7)).last().map(|x| x.1);
    let lost = best(s.iter().map(|(d, w)| (*d, start.map_or(0.0, |st| ((st - w) * 10.0).round() / 10.0))));
    add(o, WEIGHT, "kilos", "kg", &lost, &[(1.0, "🪶"), (2.0, "🎈"), (3.0, "🍃"), (5.0, "🦋"), (7.5, "🕊️"), (10.0, "🏔️"), (15.0, "🚀")], |n| format!("{} kg menos (media de una semana)", format!("{n}").replace('.', ",")));
    if let Some(h) = crate::db::users(db)?.into_iter().find(|u| u.id == user).map(|u| u.height_cm / 100.0) {
        let first_bmi = s.first().map(|x| x.1 / (h * h));
        // Solo si se empezó por encima: si ya se estaba, no es un logro.
        let under = |limit: f64| first_bmi.filter(|b| *b >= limit).and_then(|_| s.iter().find(|x| x.1 / (h * h) < limit).map(|x| x.0));
        // Solo los que vienen al caso: si ya se empezó por debajo, no salen. Sin pesadas aún, el de 25.
        let applies = |limit: f64| first_bmi.map_or(limit == 25.0, |b| b >= limit);
        if applies(30.0) {
            once(o, WEIGHT, "imc-30", "🌤️", "IMC por debajo de 30 (media de una semana)", under(30.0));
        }
        if applies(25.0) {
            once(o, WEIGHT, "imc-25", "☀️", "IMC por debajo de 25 (media de una semana)", under(25.0));
        }
        let w = crate::waist::all(db, user)?;
        let first = w.first().map(|x| x.cm);
        let less = best(w.iter().map(|x| (walk::day(x.ts), first.map_or(0.0, |f| f - x.cm))));
        add(o, WEIGHT, "cintura", "cm", &less, &[(2.0, "📏"), (5.0, "🎀"), (10.0, "🏅")], |n| format!("{n} cm menos de cintura"));
        if w.first().is_none_or(|x| x.cm >= h * 50.0) {
            let half = w.iter().find(|x| x.cm < h * 50.0).map(|x| walk::day(x.ts));
            once(o, WEIGHT, "cintura-mitad", "🎯", "Cintura por debajo de la mitad de tu altura", half);
        }
    }
    Ok(())
}

/// El último: tener todos los demás, desde el día en que cayó el que faltaba.
fn crown(goals: &[Goal]) -> Goal {
    let goals: Vec<_> = goals.iter().filter(|g| g.group != made::GROUP).collect();
    let got: Vec<_> = goals.iter().filter_map(|g| g.date.clone()).collect();
    let date = if got.len() == goals.len() { got.iter().max().cloned() } else { None };
    Goal { desc: String::new(), id: "todos".into(), group: ALL, title: "Todos los logros".into(), icon: "👑", now: got.len() as f64, target: goals.len() as f64, unit: "logros", date, at: None }
}

/// Los conseguidos, por orden de fecha.
pub fn earned(goals: &[Goal]) -> Vec<Achievement> {
    let mut l: Vec<_> = goals.iter().filter_map(|g| Some(Achievement { id: g.id.clone(), title: g.title.clone(), icon: g.icon, date: g.date.clone()?, desc: g.desc.clone(), at: g.at })).collect();
    l.sort_by(|a, b| (&a.date, a.at).cmp(&(&b.date, b.at)));
    l
}

/// Los que se pueden enseñar a otros: ni la silla, ni las mediciones ni el peso (tampoco las secretas), ni la comida, que son cosa de
/// cada uno.
pub fn public(goals: &[Goal]) -> Vec<Achievement> {
    let own = |g: &Goal| [CHAIR, HEALTH, WEIGHT, FOOD].contains(&g.group) || ["secreto-redondo", "secreto-ano", "secreto-vuelta", "secreto-cumple", "secreto-completo"].contains(&g.id.as_str());
    earned(&goals.iter().filter(|g| !own(g)).cloned().collect::<Vec<_>>())
}

fn seen_key(user: i64) -> String {
    format!("goals-seen:{user}")
}

/// Conseguidos que aún no se han visto. La primera vez, lo que ya había no es novedad.
pub fn unseen(db: &Connection, user: i64, goals: &[Goal]) -> Result<Vec<Achievement>> {
    let got = earned(goals);
    let Some(seen) = settings::text(db, &seen_key(user)) else {
        settings::set_text(db, &seen_key(user), &got.iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(","))?;
        return Ok(vec![]);
    };
    Ok(got.into_iter().filter(|a| !seen.split(',').any(|s| s == a.id)).collect())
}

pub fn mark_seen(db: &Connection, user: i64, ids: &[String]) -> Result<()> {
    let old = settings::text(db, &seen_key(user)).unwrap_or_default();
    let all: BTreeSet<_> = old.split(',').chain(ids.iter().map(String::as_str)).filter(|s| !s.is_empty()).collect();
    settings::set_text(db, &seen_key(user), &all.into_iter().collect::<Vec<_>>().join(","))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Totals {
    pub times: usize,
    pub seconds: i64,
    pub days: usize,
    pub km: f64,
    pub sets: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Kind {
    pub kind: String,
    pub times: usize,
    pub sets: usize,
    /// Repeticiones o segundos, según el ejercicio.
    pub amount: i64,
    pub seconds: i64,
    pub km: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Zone {
    pub name: &'static str,
    pub sets: usize,
    /// Días desde la última vez, en todo el historial.
    pub ago: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Record {
    /// El ejercicio, o `paseo`, `rato` y `semana`.
    pub kind: String,
    pub value: f64,
    pub date: String,
    /// De los ejercicios: la mejor serie del primer día, ese día y la mejor de cada uno de los últimos días que se hizo.
    pub first: f64,
    pub since: String,
    pub steps: Vec<f64>,
}

/// Una barra de la gráfica: minutos de cardio y de fuerza desde `from`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    pub from: String,
    pub cardio: i64,
    pub strength: i64,
}

/// Medias de cada día con datos, salvo el rato más largo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chair {
    pub seconds: i64,
    pub longest: i64,
    pub stands: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stats {
    pub totals: Totals,
    /// El periodo anterior, si hay historial para compararlo.
    pub before: Option<Totals>,
    /// El primer día con algo apuntado: antes no hay nada que contar en las medias.
    pub since: Option<String>,
    pub kinds: Vec<Kind>,
    pub zones: Vec<Zone>,
    /// Segundos de cardio.
    pub cardio: i64,
    /// De siempre, no solo de este periodo.
    pub records: Vec<Record>,
    /// Desde un lunes hasta hoy: día y minutos.
    pub calendar: Vec<(String, i64)>,
    /// Del periodo, por días, semanas o meses (`by`: `day`, `week` o `month`).
    pub bars: Vec<Bar>,
    pub by: &'static str,
    pub streak: i64,
    pub best_streak: i64,
    /// Actividades por día de la semana, desde el lunes.
    pub weekdays: [usize; 7],
    /// Por la mañana (5 a 13), por la tarde (13 a 20) y por la noche.
    pub moments: [usize; 3],
    pub chair: Option<Chair>,
    pub chair_before: Option<Chair>,
}

fn totals(l: &[&Activity]) -> Totals {
    Totals {
        times: l.len(),
        seconds: l.iter().map(|a| a.seconds).sum(),
        days: days(l.iter().map(|a| a.ts)).len(),
        km: l.iter().filter(|a| walk::is_walk(a)).map(|a| a.meters.unwrap_or(0.0) / 1000.0).sum(),
        sets: l.iter().map(|a| a.sets.len()).sum(),
    }
}

/// Días que se ven en la evolución de cada ejercicio.
const STEPS: usize = 24;

fn records(all: &[Activity]) -> Vec<Record> {
    let mut top: BTreeMap<&str, (f64, NaiveDate)> = BTreeMap::new();
    let mut weeks: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    // La mejor serie de cada día, por ejercicio.
    let mut days: BTreeMap<&str, BTreeMap<NaiveDate, f64>> = BTreeMap::new();
    for a in all {
        let d = walk::day(a.ts);
        let mut put = |k, v: f64| {
            if v > 0.0 && top.get(k).is_none_or(|t| v > t.0) {
                top.insert(k, (v, d));
            }
        };
        if let Some(m) = a.sets.iter().max() {
            put(a.kind.as_str(), *m as f64);
            let v = days.entry(a.kind.as_str()).or_default().entry(d).or_default();
            *v = v.max(*m as f64);
        }
        if walk::is_walk(a) {
            put("paseo", a.meters.unwrap_or(0.0) / 1000.0);
            put("rato", a.seconds as f64);
        }
        *weeks.entry(monday(d)).or_default() += a.seconds;
    }
    if let Some((w, s)) = weeks.into_iter().rev().max_by_key(|(_, s)| *s).filter(|(_, s)| *s > 0) {
        top.insert("semana", (s as f64, w));
    }
    top.into_iter()
        .map(|(k, (value, d))| {
            let l = days.get(k).map(|m| m.iter().collect::<Vec<_>>()).unwrap_or_default();
            let (first, since) = l.first().map_or((0.0, String::new()), |(d, v)| (**v, d.to_string()));
            let steps = l.iter().skip(l.len().saturating_sub(STEPS)).map(|(_, v)| **v).collect();
            Record { kind: k.into(), value, date: d.to_string(), first, since, steps }
        })
        .collect()
}

fn chair(by: &BTreeMap<NaiveDate, (i64, i64, i64)>, from: NaiveDate, to: NaiveDate) -> Option<Chair> {
    let l: Vec<_> = by.range(from..to).map(|(_, v)| v).collect();
    let n = i64::try_from(l.len()).ok().filter(|n| *n > 0)?;
    Some(Chair { seconds: l.iter().map(|v| v.0).sum::<i64>() / n, longest: l.iter().map(|v| v.1).max()?, stands: l.iter().map(|v| v.2).sum::<i64>() as f64 / n as f64 })
}

/// Minutos del periodo, por días si es corto, por semanas hasta un año y si no por meses. `from`: el primer día.
fn bars(all: &[Activity], from: NaiveDate, today: NaiveDate) -> (Vec<Bar>, &'static str) {
    let long = (today - from).num_days();
    let by = if long <= 31 { "day" } else if long <= 371 { "week" } else { "month" };
    let key = |d: NaiveDate| match by {
        "day" => d,
        "week" => monday(d),
        _ => d.with_day(1).unwrap_or(d),
    };
    let mut l: BTreeMap<NaiveDate, (i64, i64)> = BTreeMap::new();
    let mut k = key(from);
    while k <= today {
        l.insert(k, (0, 0));
        k = match by {
            "day" => k + Days::new(1),
            "week" => k + Days::new(7),
            _ => k + chrono::Months::new(1),
        };
    }
    for a in all.iter().filter(|a| (from..=today).contains(&walk::day(a.ts))) {
        let b = l.entry(key(walk::day(a.ts))).or_default();
        if is_strength_zone(&a.kind).is_some() { b.1 += a.seconds } else { b.0 += a.seconds }
    }
    (l.into_iter().map(|(d, (c, s))| Bar { from: d.to_string(), cardio: (c + 30) / 60, strength: (s + 30) / 60 }).collect(), by)
}

/// Estadísticas de los últimos `span` días, hoy incluido; con 0, de siempre. `all`, por orden de fecha.
pub fn stats(db: &Connection, all: &[Activity], today: NaiveDate, span: u64) -> Result<Stats> {
    Ok(stats_of(&sits(db)?, all, today, span, &crate::trip::weeks(db, today)?))
}

/// Lo mismo, con los ratos en la silla ya leídos.
fn stats_of(sits: &[(i64, i64)], all: &[Activity], today: NaiveDate, span: u64, trips: &BTreeSet<NaiveDate>) -> Stats {
    let end = today + Days::new(1);
    let from = if span == 0 { NaiveDate::MIN } else { end - Days::new(span) };
    let within = |a: NaiveDate, b: NaiveDate| all.iter().filter(|x| (a..b).contains(&walk::day(x.ts))).collect::<Vec<_>>();
    // Comparar con un periodo a medias engaña: el historial tiene que cubrirlo casi entero.
    let previous = |first: Option<NaiveDate>| {
        let start = (span > 0).then(|| from - Days::new(span))?;
        (first? <= start + Days::new(span / 10)).then_some(start)
    };
    let now = within(from, end);

    let mut kinds: BTreeMap<&str, Kind> = BTreeMap::new();
    for a in &now {
        let k = kinds.entry(&a.kind).or_insert_with(|| Kind { kind: a.kind.clone(), times: 0, sets: 0, amount: 0, seconds: 0, km: 0.0 });
        k.times += 1;
        k.sets += a.sets.len();
        k.amount += a.sets.iter().map(|n| *n as i64).sum::<i64>();
        k.seconds += a.seconds;
        k.km += a.meters.unwrap_or(0.0) / 1000.0;
    }
    let mut kinds: Vec<_> = kinds.into_values().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse((k.times, k.seconds)));

    let zones = zones()
        .into_iter()
        .map(|name| Zone {
            name,
            sets: now.iter().filter(|a| is_strength_zone(&a.kind) == Some(name)).map(|a| a.sets.len()).sum(),
            ago: all.iter().rev().find(|a| is_strength_zone(&a.kind) == Some(name)).map(|a| (today - walk::day(a.ts)).num_days()),
        })
        .collect();

    let mut per_day: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for a in all {
        *per_day.entry(walk::day(a.ts)).or_default() += a.seconds;
    }
    let first = monday(today) - Days::new(7 * (CALENDAR - 1));
    let calendar = first.iter_days().take_while(|d| *d <= today).map(|d| (d.to_string(), per_day.get(&d).map_or(0, |s| (s + 59) / 60))).collect();
    let runs = streaks(&good_weeks(&per_day.keys().copied().collect()), trips);

    let (mut weekdays, mut moments) = ([0; 7], [0; 3]);
    for a in &now {
        weekdays[walk::day(a.ts).weekday().num_days_from_monday() as usize] += 1;
        let h = Local.timestamp_opt(a.ts, 0).earliest().map_or(0, |t| t.hour());
        moments[match h { 5..13 => 0, 13..20 => 1, _ => 2 }] += 1;
    }

    let (bars, by_unit) = bars(all, if span == 0 { all.first().map_or(today, |a| walk::day(a.ts)) } else { from }, today);
    let by = chair_days(sits);
    Stats {
        totals: totals(&now),
        since: all.iter().map(|a| a.ts).min().map(|t| walk::day(t).to_string()),
        before: previous(all.first().map(|a| walk::day(a.ts))).map(|s| totals(&within(s, from))),
        kinds,
        zones,
        cardio: now.iter().filter(|a| is_strength_zone(&a.kind).is_none()).map(|a| a.seconds).sum(),
        records: records(all),
        calendar,
        bars,
        by: by_unit,
        streak: streak_now(&runs, today, trips),
        best_streak: runs.iter().map(|x| x.2).max().unwrap_or(0),
        weekdays,
        moments,
        chair: chair(&by, from, end),
        chair_before: previous(by.keys().next().copied()).and_then(|s| chair(&by, s, from)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, sitting};

    fn day(n: u64) -> NaiveDate {
        // Un lunes.
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap() + Days::new(n)
    }

    fn ts(n: u64, hour: u32) -> i64 {
        Local.from_local_datetime(&day(n).and_hms_opt(hour, 0, 0).unwrap()).unwrap().timestamp()
    }

    #[test]
    fn trips_do_not_break_weeks() {
        let good = BTreeMap::from([(day(0), day(2)), (day(21), day(23))]);
        let trips = BTreeSet::from([day(7), day(14)]);
        assert_eq!(streaks(&good, &trips).iter().map(|x| x.2).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(streaks(&good, &BTreeSet::from([day(7)])).last().unwrap().2, 1, "una de en medio sin viaje sí rompe");
        let one = streaks(&BTreeMap::from([(day(0), day(2))]), &trips);
        assert_eq!((streak_now(&one, day(22), &trips), streak_now(&one, day(22), &BTreeSet::new())), (1, 0));
    }

    fn walk(n: u64, km: f64, route: &str) -> Activity {
        Activity { kind: "walk".into(), ts: ts(n, 10), seconds: 600, meters: Some(km * 1000.0), incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: Some(route.into()), played: 0.0 }
    }

    fn sets(n: u64, kind: &str, sets: &[i32]) -> Activity {
        Activity { kind: kind.into(), ts: ts(n, 18), meters: None, sets: sets.to_vec(), route: None, ..walk(n, 0.0, "") }
    }

    fn of(all: &[Activity], today: u64) -> Vec<Goal> {
        goals(&db::test_db(), 1, all, day(today)).unwrap()
    }

    fn get<'a>(g: &'a [Goal], id: &str) -> &'a Goal {
        g.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("no está {id}"))
    }

    #[test]
    fn shop_and_joker_goals() {
        let db = crate::db::test_db();
        let ts = |d: u32| Local.with_ymd_and_hms(2026, 3, d, 12, 0, 0).unwrap().timestamp();
        for (item, price, d, state) in [("piruleta", 20, 2, "eaten"), ("piruleta", 20, 3, "eaten"), ("pizza", 670, 4, "eaten"), ("polo", 35, 5, "broken")] {
            db.execute("INSERT INTO rewards (user_id, item, price, ts, week, state, shop) VALUES (1, ?1, ?2, ?3, 'x', ?4, 1)", rusqlite::params![item, price, ts(d), state]).unwrap();
        }
        db.execute("INSERT INTO rewards (user_id, item, price, ts, week, state, shop) VALUES (1, 'comodin', 500, ?1, 'x', 'joker', 0)", [ts(6)]).unwrap();
        let g = goals(&db, 1, &[], NaiveDate::from_ymd_opt(2026, 3, 10).unwrap()).unwrap();
        // Todos dicen qué hay que hacer.
        let sin: Vec<_> = g.iter().filter(|x| x.desc.is_empty()).map(|x| x.id.as_str()).collect();
        assert!(sin.is_empty(), "sin explicación: {sin:?}");
        let got = |id: &str| get(&g, id).date.clone();
        assert_eq!(got("vales-1"), Some("2026-03-02".into()));
        assert_eq!(get(&g, "vales-10").now, 3.0, "los rotos no cuentan");
        assert_eq!(get(&g, "premios-distintos-5").now, 2.0);
        assert_eq!(got("comodin-comprado"), Some("2026-03-06".into()));
        assert!(got("comodin-salva").is_none() && got("secreto-ardilla").is_none());
        assert_eq!((got("secreto-pizza"), got("secreto-romper")), (Some("2026-03-04".into()), Some("2026-03-05".into())));
        let w = crate::rewards::wallet(&db, 1, &[], &g, NaiveDate::from_ymd_opt(2026, 3, 10).unwrap()).unwrap();
        assert!(!w.moves.iter().any(|m| m.what.contains("Precavido")) || w.moves.iter().filter(|m| m.what.contains("Precavido")).all(|m| m.points == 0), "comprar un comodín no da puntos");
    }

    #[test]
    fn achievement_time_is_kept_from_the_day_it_is_seen() {
        let db = db::test_db();
        let ts = |d: u32, h: u32| Local.with_ymd_and_hms(2026, 3, d, h, 0, 0).unwrap().timestamp();
        let mut g = vec![Goal { desc: String::new(), id: "hoy".into(), group: WALK, title: String::new(), icon: "", now: 1.0, target: 1.0, unit: "", date: Some(walk::day(ts(5, 18)).to_string()), at: None }, Goal { id: "antes".into(), date: Some(walk::day(ts(4, 12)).to_string()), ..g0() }];
        // La primera vez, lo que ya había se queda sin hora.
        let mut old = vec![Goal { id: "viejo".into(), date: g[0].date.clone(), ..g0() }];
        stamp(&db, 1, &mut old, ts(5, 17)).unwrap();
        assert_eq!(old[0].at, None);
        stamp(&db, 1, &mut g, ts(5, 18)).unwrap();
        assert_eq!((g[0].at, g[1].at), (Some(ts(5, 18)), None), "solo los de hoy: de los de antes no se sabe la hora");
        stamp(&db, 1, &mut old, ts(5, 18)).unwrap();
        assert_eq!(old[0].at, None, "y tampoco luego");
        // Más tarde ya no cambia, y se lee la guardada.
        let mut again = vec![Goal { at: None, ..g[0].clone() }];
        stamp(&db, 1, &mut again, ts(5, 20)).unwrap();
        assert_eq!(again[0].at, Some(ts(5, 18)));
        assert_eq!(stamped(&stamps(&db, 1), &g[0]), Some(ts(5, 18)));
        // Si se volvió a conseguir otro día (se borró lo que lo dio), la hora vieja no vale.
        assert_eq!(stamped(&stamps(&db, 1), &Goal { date: Some(walk::day(ts(9, 12)).to_string()), ..g[0].clone() }), None);
    }

    fn g0() -> Goal {
        Goal { desc: String::new(), id: String::new(), group: WALK, title: String::new(), icon: "", now: 1.0, target: 1.0, unit: "", date: None, at: None }
    }

    #[test]
    fn achievements_once_with_their_date() {
        let g = of(&[walk(0, 0.4, "alpujarra"), walk(1, 0.7, "alpujarra"), walk(2, 50.0, "alpujarra")], 3);
        assert_eq!(get(&g, "km-1").date, Some(day(1).to_string()));
        let ids: BTreeSet<_> = earned(&g).into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["km-1", "km-10", "km-50", "paseo-3", "paseo-5", "paseo-10", "paseo-15", "paseo-21.1", "secreto-maraton", "ruta-alpujarra", "ritmo-5", "ritmo-6", "pasos-dia-5000", "pasos-dia-10000", "pasos-dia-15000", "pasos-dia-20000", "andar-seguidos-3", "subida-100", "subida-1000", "paradas-1", "km-dia-8", "km-dia-12", "km-dia-20"].map(String::from).into());
        assert_eq!((get(&g, "km-100").now, &get(&g, "km-100").date), (51.1, &None));
        assert!(g.iter().all(|x| x.now <= x.target && (x.now >= x.target) == x.date.is_some()));
        let all: BTreeSet<_> = g.iter().map(|x| &x.id).collect();
        assert_eq!(all.len(), g.len(), "identificadores repetidos");
        assert!(earned(&of(&[], 0)).is_empty());
    }

    #[test]
    fn the_crown_needs_all_the_others() {
        let g = |date: Option<&str>| Goal { desc: String::new(), id: "x".into(), group: WALK, title: String::new(), icon: "", now: 0.0, target: 1.0, unit: "", date: date.map(String::from), at: None };
        let c = crown(&[g(Some("2027-02-01")), g(None)]);
        assert_eq!((c.now, c.target, c.date), (1.0, 2.0, None));
        assert_eq!(crown(&[g(Some("2027-02-01")), g(Some("2026-12-01"))]).date.as_deref(), Some("2027-02-01"));
    }

    #[test]
    fn secrets_stay_hidden_until_earned() {
        let g = of(&[walk(0, 1.0, "ingles")], 5);
        let s = get(&g, "secreto-doble").clone();
        assert!(s.date.is_none() && s.title.contains("Doble"));
        assert_eq!((s.clone().veiled().title.as_str(), s.veiled().icon), ("Secreto", "❓"));
        let g = of(&[walk(0, 1.0, "ingles"), walk(0, 1.0, "ingles"), Activity { ts: ts(3, 2), ..walk(3, 1.0, "ingles") }], 5);
        assert_eq!(get(&g, "secreto-doble").date, Some(day(0).to_string()));
        assert_eq!(get(&g, "secreto-noche").clone().veiled().title, "Búho: un paseo después de medianoche");
        assert!(get(&g, "secreto-alba").date.is_none());
        // Las pesadas: kilos justos y la vuelta, que no se comparten.
        let c = db::test_db();
        // Sin fechas futuras: la base de datos no las admite.
        let now = Local::now().timestamp();
        for (ago, kg) in [(21, 80.5), (1, 80.0)] {
            let a = db::add_measurement(&c, now - ago * 86400, kg, 0, 0, "manual").unwrap().unwrap();
            db::assign(&c, a.id, Some(1)).unwrap();
        }
        let g = goals(&c, 1, &[], Local::now().date_naive()).unwrap();
        let when = Some(walk::day(now - 86400).to_string());
        assert_eq!((&get(&g, "secreto-redondo").date, &get(&g, "secreto-vuelta").date), (&when, &when));
        assert!(public(&g).is_empty());
        println!("{} logros", g.len());
    }

    #[test]
    fn numbers_with_dots() {
        assert_eq!([5000.0, 10000.0, 500000.0, 100.0].map(big), ["5000", "10.000", "500.000", "100"]);
    }

    #[test]
    fn a_week_is_three_days() {
        // Dos semanas buenas, una floja y otra buena.
        let l: Vec<_> = [0, 2, 4, 7, 8, 13, 14, 21, 22, 23].map(|n| walk(n, 1.0, "ingles")).into();
        let g = of(&l, 23);
        assert_eq!(get(&g, "racha-2").date, Some(day(13).to_string()));
        assert_eq!(get(&g, "racha-4").now, 2.0);
        let s = |today| stats(&db::test_db(), &l, day(today), 0).unwrap();
        assert_eq!((s(23).streak, s(23).best_streak), (1, 2));
        assert_eq!(s(29).streak, 1, "la semana en curso no la rompe");
        assert_eq!(s(35).streak, 0);
    }

    #[test]
    fn records_need_a_first_time() {
        let l = [sets(0, "sentadilla", &[8, 10]), sets(1, "sentadilla", &[10, 10]), sets(2, "sentadilla", &[12]), sets(2, "plancha", &[35])];
        let g = of(&l, 3);
        assert_eq!(get(&g, "record-1").date, Some(day(2).to_string()));
        assert_eq!(get(&g, "record-10").now, 1.0);
        assert!(get(&g, "plancha-30").date.is_some());
        assert_eq!(get(&g, "reps-500").now, 50.0, "los segundos no son repeticiones");
        let r = records(&l);
        assert_eq!(r.iter().find(|r| r.kind == "sentadilla").unwrap(), &Record { kind: "sentadilla".into(), value: 12.0, date: day(2).to_string(), first: 10.0, since: day(0).to_string(), steps: vec![10.0, 10.0, 12.0] });
    }

    #[test]
    fn chair_counts_finished_days() {
        let c = db::test_db();
        let sit = |n, h, min: i64| sitting::save(&c, ts(n, h), ts(n, h) + min * 60).unwrap();
        for h in [10, 12, 14] {
            sit(0, h, 50);
            sit(2, h, 50);
        }
        sit(1, 10, 130);
        sit(3, 10, 5);
        let g = goals(&c, 1, &[], day(2)).unwrap();
        assert_eq!(get(&g, "silla-5").now, 1.0, "hoy no cuenta todavía");
        let g = goals(&c, 1, &[], day(9)).unwrap();
        assert_eq!(get(&g, "silla-5").now, 2.0, "ni el de 5 minutos ni el de más de 2 horas seguidas");
        assert_eq!(get(&g, "levantarse-50").now, 8.0);
        let s = stats(&c, &[], day(1), 1).unwrap();
        assert_eq!(s.chair, Some(Chair { seconds: 7800, longest: 7800, stands: 1.0 }));
        assert_eq!(s.chair_before, Some(Chair { seconds: 9000, longest: 3000, stands: 3.0 }));
    }

    #[test]
    fn stats_by_period() {
        let l = [walk(0, 2.0, "ingles"), sets(20, "sentadilla", &[10, 10]), sets(31, "sentadilla", &[12, 12]), sets(32, "flexion_mesa", &[8]), walk(33, 3.0, "ingles"), sets(33, "sentadilla", &[9])];
        let c = db::test_db();
        let s = stats(&c, &l, day(33), 10).unwrap();
        assert_eq!((s.totals.times, s.totals.days, s.totals.km, s.totals.sets), (4, 3, 3.0, 4));
        assert_eq!(s.before.unwrap().times, 1);
        assert_eq!((s.kinds[0].kind.as_str(), s.kinds[0].times, s.kinds[0].amount), ("sentadilla", 2, 33));
        assert_eq!((s.zones[0].name, s.zones[0].sets, s.zones[0].ago), ("Piernas", 3, Some(0)));
        assert!(s.zones.iter().any(|z| z.sets == 0 && z.ago.is_none()));
        assert_eq!((s.cardio, s.moments), (600, [1, 3, 0]));
        assert_eq!(s.calendar.last().unwrap(), &(day(33).to_string(), 20));
        assert!(stats(&c, &l, day(33), 30).unwrap().before.is_none(), "no hay con qué comparar");
        assert_eq!(stats(&c, &l, day(33), 0).unwrap().totals.times, 6);
        // Diez días: barras por días; todo (34 días): por semanas, desde el lunes del primero.
        assert_eq!((s.by, s.bars.len(), s.bars.last().unwrap()), ("day", 10, &Bar { from: day(33).to_string(), cardio: 10, strength: 10 }));
        let t = stats(&c, &l, day(33), 0).unwrap();
        assert_eq!((t.by, t.bars.len(), t.bars[0].cardio), ("week", 5, 10));
    }

    #[test]
    fn news_only_once_and_health_stays_private() {
        let c = db::test_db();
        let mut l = vec![walk(0, 1.0, "ingles")];
        let g = |l: &[Activity]| goals(&c, 1, l, day(9)).unwrap();
        assert!(unseen(&c, 1, &g(&l)).unwrap().is_empty(), "lo de antes no es novedad");
        l.push(sets(1, "plancha", &[10]));
        let new = unseen(&c, 1, &g(&l)).unwrap();
        assert_eq!(new.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["ejercicios-1"]);
        mark_seen(&c, 1, &["ejercicios-1".into()]).unwrap();
        assert!(unseen(&c, 1, &g(&l)).unwrap().is_empty());
        for n in 0..8 {
            sitting::save(&c, ts(0, 8 + n), ts(0, 8 + n) + 1800).unwrap();
        }
        assert!(earned(&g(&l)).iter().any(|a| a.id == "silla-1"));
        assert!(public(&g(&l)).iter().all(|a| !a.id.starts_with("silla")));
    }

    #[test]
    fn weight_counts_the_weekly_mean() {
        let c = crate::db::test_db();
        let ts = |d: u32| Local.with_ymd_and_hms(2027, 3, 1, 9, 0, 0).unwrap().timestamp() + d as i64 * 86400;
        // 175 cm, de 80 kg (IMC 26,1) a 76. Un par de días de 77 no bastan: hacen falta 3 en la semana.
        for (d, w) in [(0, 80.0), (1, 80.0), (2, 80.0), (10, 77.0), (11, 77.0), (20, 79.0), (21, 79.0), (22, 79.0), (30, 76.0), (31, 76.0), (32, 76.0)] {
            c.execute("INSERT INTO measurements (ts, weight, r50, r500, source, user_id) VALUES (?1, ?2, 0, 0, 'manual', 1)", rusqlite::params![ts(d), w]).unwrap();
        }
        let scale: Vec<(i64, f64)> = c.prepare("SELECT ts, weight FROM measurements ORDER BY ts").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
        let mut o = Vec::new();
        weight_goals(&mut o, &c, 1, &scale).unwrap();
        let got = |id: &str| o.iter().find(|g| g.id == id).unwrap().date.clone();
        assert_eq!(got("kilos-3").as_deref(), Some("2027-04-02"));
        assert_eq!(got("kilos-1").as_deref(), Some("2027-03-23"));
        assert_eq!(got("kilos-5"), None);
        assert!(got("imc-25").is_some());
        assert!(!o.iter().any(|g| g.id == "imc-30"), "empezó por debajo de 30: no sale");
    }
}