//! Progreso: estadísticas y logros. Todo se calcula del historial: si se corrige un dato, se corrigen solos.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use chrono::{Datelike, Days, Local, NaiveDate, TimeZone, Timelike};
use rusqlite::Connection;
use serde::Serialize;

use crate::{activity::Activity, menu::monday, pressure, settings, train, walk};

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
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Achievement {
    pub id: String,
    pub title: String,
    pub icon: &'static str,
    pub date: String,
}

/// Un valor que solo sube, con el día de cada subida.
type Curve = Vec<(NaiveDate, f64)>;

const WALK: &str = "Camino";
const HABIT: &str = "Constancia";
const STRENGTH: &str = "Ejercicios";
const CHAIR: &str = "Silla";
const HEALTH: &str = "Mediciones";

fn add(out: &mut Vec<Goal>, group: &'static str, key: &str, unit: &'static str, curve: &Curve, tiers: &[(f64, &'static str)], title: impl Fn(f64) -> String) {
    for (target, icon) in tiers {
        let date = curve.iter().find(|(_, v)| v >= target).map(|(d, _)| d.to_string());
        let now = curve.last().map_or(0.0, |(_, v)| v.min(*target));
        out.push(Goal { id: format!("{key}-{target}"), group, title: title(*target), icon, now, target: *target, unit, date });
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

/// Semanas buenas seguidas hasta cada una.
fn streaks(good: &BTreeMap<NaiveDate, NaiveDate>) -> Vec<(NaiveDate, NaiveDate, i64)> {
    let mut out: Vec<(NaiveDate, NaiveDate, i64)> = Vec::new();
    for (w, d) in good {
        let n = out.last().filter(|(last, ..)| *last + Days::new(7) == *w).map_or(1, |x| x.2 + 1);
        out.push((*w, *d, n));
    }
    out
}

/// La racha de ahora: la semana en curso suma si ya está cumplida, pero no rompe nada si aún no.
fn streak_now(all: &[(NaiveDate, NaiveDate, i64)], today: NaiveDate) -> i64 {
    all.last().filter(|(w, ..)| *w + Days::new(7) >= monday(today)).map_or(0, |x| x.2)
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

    add(o, WALK, "km", "km", &sum(walks().map(|a| (at(a), km(a)))), &[(1.0, "👟"), (10.0, "🥉"), (50.0, "🥈"), (100.0, "🥇"), (250.0, "🏆"), (500.0, "🏅")], |n| count(n, "Primer kilómetro", "{} km caminados"));
    add(o, WALK, "paseo", "km", &best(walks().map(|a| (at(a), km(a)))), &[(3.0, "🚶"), (5.0, "🥾"), (10.0, "⛰️")], |n| format!("Un paseo de {n} km"));
    for r in walk::routes() {
        let curve = sum(walks().filter(|a| a.route.as_deref() == Some(r.id.as_str())).map(|a| (at(a), a.route_meters() / 1000.0)));
        add(o, WALK, "ruta", "km", &curve, &[(r.len(), "🗺️")], |_| format!("Ruta terminada: {}", r.name));
        o.last_mut().expect("recién añadido").id = format!("ruta-{}", r.id);
    }

    let active = days(all.iter().map(|a| a.ts));
    add(o, HABIT, "dias", "días", &sum(active.iter().map(|d| (*d, 1.0))), &[(5.0, "🌱"), (20.0, "📅"), (50.0, "🔥"), (100.0, "💎"), (250.0, "🌳")], |n| format!("{n} días activos"));
    let good = good_weeks(&active);
    add(o, HABIT, "racha", "semanas", &best(streaks(&good).iter().map(|(_, d, n)| (*d, *n as f64))), &[(2.0, "🔗"), (4.0, "⛓️"), (8.0, "🧗"), (12.0, "🚀"), (26.0, "🌟"), (52.0, "👑")], |n| format!("{n} semanas seguidas con {WEEK_DAYS} días activos"));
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
    add(o, STRENGTH, "plancha", "segundos", &best(sets().filter(|a| a.kind == "plancha").map(|a| (at(a), a.sets.iter().copied().max().unwrap_or(0) as f64))), &[(30.0, "🪵"), (60.0, "🧱"), (120.0, "🪨")], |n| format!("Plancha de {n} segundos"));

    let sits = sits(db)?;
    // El día de hoy aún puede estropearse.
    let calm = chair_days(&sits).into_iter().filter(|(d, (t, l, _))| *d < today && *t >= SIT_DAY && *l <= LONG_SIT).map(|(d, _)| (d, 1.0));
    add(o, CHAIR, "silla", "días", &sum(calm), &[(1.0, "🪑"), (5.0, "🍃"), (20.0, "🌿"), (60.0, "🌲")], |n| count(n, "Un día sin estar más de una hora seguida sentado", "{} días sin estar más de una hora seguida sentado"));
    add(o, CHAIR, "levantarse", "veces", &sum(sits.iter().map(|(_, b)| (walk::day(*b), 1.0))), &[(50.0, "🧎"), (250.0, "🐇"), (1000.0, "🦘")], |n| format!("Levantarte {n} veces"));

    let mut st = db.prepare("SELECT ts FROM measurements WHERE user_id=?1 ORDER BY ts")?;
    let weighed: Vec<i64> = st.query_map([user], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let tiers = [(4.0, "📋"), (12.0, "📒"), (26.0, "📚")];
    add(o, HEALTH, "peso", "semanas", &weekly(&days(weighed.into_iter())), &tiers, |n| format!("{n} semanas pesándote"));
    add(o, HEALTH, "tension", "semanas", &weekly(&days(pressure::all(db, user)?.iter().map(|r| r.ts))), &tiers, |n| format!("{n} semanas tomándote la tensión"));
    Ok(out)
}

/// Los conseguidos, por orden de fecha.
pub fn earned(goals: &[Goal]) -> Vec<Achievement> {
    let mut l: Vec<_> = goals.iter().filter_map(|g| Some(Achievement { id: g.id.clone(), title: g.title.clone(), icon: g.icon, date: g.date.clone()? })).collect();
    l.sort_by(|a, b| a.date.cmp(&b.date));
    l
}

/// Los que se pueden enseñar a otros: ni la silla ni las mediciones, que son cosa de cada uno.
pub fn public(goals: &[Goal]) -> Vec<Achievement> {
    earned(&goals.iter().filter(|g| g.group != CHAIR && g.group != HEALTH).cloned().collect::<Vec<_>>())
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
    pub kinds: Vec<Kind>,
    pub zones: Vec<Zone>,
    /// Segundos de cardio.
    pub cardio: i64,
    /// De siempre, no solo de este periodo.
    pub records: Vec<Record>,
    /// Desde un lunes hasta hoy: día y minutos.
    pub calendar: Vec<(String, i64)>,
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

fn records(all: &[Activity]) -> Vec<Record> {
    let mut top: BTreeMap<&str, (f64, NaiveDate)> = BTreeMap::new();
    let mut weeks: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for a in all {
        let d = walk::day(a.ts);
        let mut put = |k, v: f64| {
            if v > 0.0 && top.get(k).is_none_or(|t| v > t.0) {
                top.insert(k, (v, d));
            }
        };
        if let Some(m) = a.sets.iter().max() {
            put(a.kind.as_str(), *m as f64);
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
    top.into_iter().map(|(k, (value, d))| Record { kind: k.into(), value, date: d.to_string() }).collect()
}

fn chair(by: &BTreeMap<NaiveDate, (i64, i64, i64)>, from: NaiveDate, to: NaiveDate) -> Option<Chair> {
    let l: Vec<_> = by.range(from..to).map(|(_, v)| v).collect();
    let n = i64::try_from(l.len()).ok().filter(|n| *n > 0)?;
    Some(Chair { seconds: l.iter().map(|v| v.0).sum::<i64>() / n, longest: l.iter().map(|v| v.1).max()?, stands: l.iter().map(|v| v.2).sum::<i64>() as f64 / n as f64 })
}

/// Estadísticas de los últimos `span` días, hoy incluido; con 0, de siempre. `all`, por orden de fecha.
pub fn stats(db: &Connection, all: &[Activity], today: NaiveDate, span: u64) -> Result<Stats> {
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
    let runs = streaks(&good_weeks(&per_day.keys().copied().collect()));

    let (mut weekdays, mut moments) = ([0; 7], [0; 3]);
    for a in &now {
        weekdays[walk::day(a.ts).weekday().num_days_from_monday() as usize] += 1;
        let h = Local.timestamp_opt(a.ts, 0).earliest().map_or(0, |t| t.hour());
        moments[match h { 5..13 => 0, 13..20 => 1, _ => 2 }] += 1;
    }

    let by = chair_days(&sits(db)?);
    Ok(Stats {
        totals: totals(&now),
        before: previous(all.first().map(|a| walk::day(a.ts))).map(|s| totals(&within(s, from))),
        kinds,
        zones,
        cardio: now.iter().filter(|a| is_strength_zone(&a.kind).is_none()).map(|a| a.seconds).sum(),
        records: records(all),
        calendar,
        streak: streak_now(&runs, today),
        best_streak: runs.iter().map(|x| x.2).max().unwrap_or(0),
        weekdays,
        moments,
        chair: chair(&by, from, end),
        chair_before: previous(by.keys().next().copied()).and_then(|s| chair(&by, s, from)),
    })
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
    fn achievements_once_with_their_date() {
        let g = of(&[walk(0, 0.4, "alpujarra"), walk(1, 0.7, "alpujarra"), walk(2, 50.0, "alpujarra")], 3);
        assert_eq!(get(&g, "km-1").date, Some(day(1).to_string()));
        let ids: BTreeSet<_> = earned(&g).into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["km-1", "km-10", "km-50", "paseo-3", "paseo-5", "paseo-10", "ruta-alpujarra"].map(String::from).into());
        assert_eq!((get(&g, "km-100").now, &get(&g, "km-100").date), (51.1, &None));
        assert!(g.iter().all(|x| x.now <= x.target && (x.now >= x.target) == x.date.is_some()));
        let all: BTreeSet<_> = g.iter().map(|x| &x.id).collect();
        assert_eq!(all.len(), g.len(), "identificadores repetidos");
        assert!(earned(&of(&[], 0)).is_empty());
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
        assert_eq!(r.iter().find(|r| r.kind == "sentadilla").unwrap(), &Record { kind: "sentadilla".into(), value: 12.0, date: day(2).to_string() });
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
}
