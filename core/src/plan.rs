//! Plan de la semana: qué toca cada día.
//!
//! Reglas fijas, pensadas para empezar desde poco: 3 días de fuerza sin material, caminar casi todos los días y uno de
//! descanso. Se sube de nivel solo si la semana anterior se cumplió, y cada cuarta semana es más suave. Los ejercicios
//! de suelo van juntos y al final, para no subir y bajar muchas veces.

use anyhow::Result;
use chrono::{Days, NaiveDate};
use rusqlite::Connection;
use serde::Serialize;

use crate::{activity::Activity, menu::monday, settings, train::{self, Item}, walk};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Task {
    /// `walk` o el identificador de un ejercicio.
    pub kind: String,
    pub name: String,
    /// Minutos, si es caminar.
    pub minutes: i32,
    pub item: Option<Item>,
    pub done: bool,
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
}

/// Ejercicio, y el que lo sustituye cuando ya se va sobrado.
const A: [(&str, &str); 4] = [("sentarse", "sentadilla"), ("flexion_mesa", "flexion_rodillas"), ("puente", "puente"), ("abdominal", "plancha")];
const B: [(&str, &str); 4] = [("talones", "zancada"), ("marcha", "marcha"), ("cuadrupedia", "cuadrupedia"), ("plancha", "superman")];

const DAYS: [(&str, u8, f64); 7] = [
    ("Fuerza y paseo corto", b'A', 0.7),
    ("Caminar", 0, 1.0),
    ("Fuerza y paseo corto", b'B', 0.7),
    ("Caminar", 0, 1.0),
    ("Fuerza y paseo corto", b'A', 0.7),
    ("Paseo largo", 0, 1.3),
    ("Descanso", 0, 0.0),
];

/// Lo que toca un día de la semana (0, lunes) en un nivel, que empieza en 0.
fn tasks(day: usize, level: i64, easy: bool) -> Vec<Task> {
    let (_, set, walk) = DAYS[day];
    let mut out = Vec::new();
    if walk > 0.0 {
        // De 20 minutos a una hora, de 5 en 5.
        let base = (20 + level * 5).min(60) as f64 * walk * if easy { 0.8 } else { 1.0 };
        let minutes = ((base / 5.0).round() * 5.0).clamp(10.0, 75.0) as i32;
        out.push(Task { kind: "walk".into(), name: "Caminar".into(), minutes, item: None, done: false });
    }
    let list = match set {
        b'A' => &A[..],
        b'B' => &B[..],
        _ => &[],
    };
    let mut items: Vec<_> = list.iter().filter_map(|(first, later)| train::exercise(if level >= 4 { later } else { first })).collect();
    items.sort_by_key(|e| e.floor);
    for e in items {
        let sets = if easy || level < 2 { 2 } else { 3 };
        let more = if e.unit == "reps" { 1 } else { 5 };
        // Dentro de cada ejercicio se añade poco a poco, y al cambiar por el siguiente se vuelve a empezar.
        let amount = (e.amount * 4 / 5).max(1) + (level % 4) as i32 * more;
        out.push(Task { kind: e.id.clone(), name: e.name.clone(), minutes: 0, item: Some(Item { exercise: e.id.clone(), sets, amount, rest: 60 }), done: false });
    }
    out
}

/// Marca lo hecho ese día. Caminar cuenta sumando los ratos: vale con llegar al 80 %.
fn mark(tasks: &mut [Task], date: NaiveDate, all: &[Activity]) {
    let today: Vec<_> = all.iter().filter(|a| walk::day(a.ts) == date).collect();
    let walked: i64 = today.iter().filter(|a| walk::is_walk(a)).map(|a| a.seconds).sum();
    for t in tasks {
        t.done = match &t.item {
            None => walked >= t.minutes as i64 * 48,
            Some(i) => today.iter().filter(|a| a.kind == i.exercise).map(|a| a.sets.len() as i32).sum::<i32>() >= i.sets,
        };
    }
}

fn week_of(start: NaiveDate, level: i64, easy: bool, all: &[Activity]) -> Vec<Day> {
    (0..7)
        .map(|d| {
            let date = start + Days::new(d as u64);
            let mut tasks = tasks(d, level, easy);
            mark(&mut tasks, date, all);
            Day { date: date.to_string(), title: DAYS[d].0, tasks }
        })
        .collect()
}

/// Nivel de la semana número `n` (la primera es 0): sube con cada semana cumplida al 60 %.
fn level(first: NaiveDate, n: i64, all: &[Activity]) -> i64 {
    let mut level = 0;
    for k in 0..n {
        let easy = k % 4 == 3;
        let done = week_of(first + Days::new(k as u64 * 7), level, easy, all);
        let (yes, total) = done.iter().flat_map(|d| &d.tasks).fold((0, 0), |(y, t), x| (y + x.done as i64, t + 1));
        if !easy && yes * 10 >= total * 6 {
            level += 1;
        }
    }
    level
}

/// Semana de hoy. El plan empieza el lunes de la primera vez que se mira.
pub fn week(db: &Connection, user: i64, today: NaiveDate) -> Result<Week> {
    let key = format!("plan-start:{user}");
    let now = monday(today);
    let first = match settings::text(db, &key).and_then(|s| s.parse().ok()).filter(|d| *d <= now) {
        Some(d) => d,
        None => {
            settings::set_text(db, &key, &now.to_string())?;
            now
        }
    };
    let all = walk::all(db, user)?;
    let n = (now - first).num_days() / 7;
    let easy = n % 4 == 3;
    Ok(Week { number: n + 1, easy, today: today.to_string(), days: week_of(now, level(first, n, &all), easy, &all) })
}

#[cfg(test)]
mod tests {
    use chrono::{Local, TimeZone};

    use super::*;

    fn mon() -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap()
    }

    fn did(date: NaiveDate, t: &Task) -> Activity {
        let ts = Local.from_local_datetime(&date.and_hms_opt(12, 0, 0).unwrap()).unwrap().timestamp();
        Activity { kind: t.kind.clone(), ts, seconds: 60 * t.minutes.max(5) as i64, meters: None, incline: None, resistance: None, sets: t.item.as_ref().map_or(vec![], |i| vec![i.amount; i.sets as usize]), planned: true, source: "manual".into(), route: None }
    }

    #[test]
    fn a_gentle_start() {
        let w = week_of(mon(), 0, false, &[]);
        assert!(w[6].tasks.is_empty(), "el domingo se descansa");
        assert_eq!(w[0].tasks.iter().map(|t| t.kind.as_str()).collect::<Vec<_>>(), ["walk", "sentarse", "flexion_mesa", "puente", "abdominal"]);
        assert_eq!((w[0].tasks[0].minutes, w[1].tasks[0].minutes, w[5].tasks[0].minutes), (15, 20, 25));
        let easy = |t: &Task| t.item.as_ref().is_none_or(|i| i.sets == 2 && train::exercise(&i.exercise).unwrap().level <= 2);
        assert!(w.iter().flat_map(|d| &d.tasks).all(easy));
    }

    #[test]
    fn floor_goes_last_and_it_never_runs_away() {
        for lv in 0..60 {
            for d in 0..7 {
                let t = tasks(d, lv, false);
                let floor: Vec<_> = t.iter().filter_map(|t| t.item.as_ref()).map(|i| train::exercise(&i.exercise).unwrap().floor).collect();
                assert!(floor.windows(2).all(|w| w[0] <= w[1]));
                assert!(t.iter().all(|t| t.minutes <= 75 && t.item.as_ref().is_none_or(|i| i.sets <= 3 && i.amount <= 40)), "nivel {lv}: {t:?}");
            }
        }
    }

    #[test]
    fn only_a_done_week_moves_on() {
        let w = week_of(mon(), 0, false, &[]);
        let all: Vec<_> = w.iter().enumerate().flat_map(|(d, x)| x.tasks.iter().map(move |t| did(mon() + Days::new(d as u64), t))).collect();
        assert!(week_of(mon(), 0, false, &all).iter().flat_map(|d| &d.tasks).all(|t| t.done));
        assert_eq!(level(mon(), 1, &all), 1);
        assert_eq!(level(mon(), 1, &all[..5]), 0);
        assert_eq!(level(mon(), 3, &all), 1, "sin hacer nada, no sube más");
    }

    #[test]
    fn walks_add_up() {
        let t = Task { kind: "walk".into(), name: String::new(), minutes: 20, item: None, done: false };
        let half = did(mon(), &Task { minutes: 8, ..t.clone() });
        let mut v = [t];
        mark(&mut v, mon(), std::slice::from_ref(&half));
        assert!(!v[0].done);
        mark(&mut v, mon(), &[half.clone(), half]);
        assert!(v[0].done);
    }
}
