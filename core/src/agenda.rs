//! La agenda del día: a qué hora toca cada cosa, cuándo avisar, qué se ha comido y la racha.
//!
//! El plan dice qué toca; aquí se reparte en ratos con hora. A medianoche, lo que falte queda como no hecho.

use std::collections::BTreeMap;

use anyhow::{Result, anyhow};
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{activity::{self, Activity}, db, guide, injury::{self, Hurt}, menu::{MEALS, monday}, plan, settings, stretch, train::{self, Item}, treadmill, trip, walk};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS day_log (
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        day TEXT NOT NULL,
        result TEXT NOT NULL,
        PRIMARY KEY (user_id, day)
    );
    CREATE TABLE IF NOT EXISTS eaten (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        ts INTEGER NOT NULL,
        meal TEXT NOT NULL,
        name TEXT NOT NULL,
        kcal INTEGER,
        planned INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS eaten_user_ts ON eaten(user_id, ts);";

/// Minutos antes de la hora en que se avisa.
const AHEAD: i64 = 10;
/// Pasado este rato sin hacerlo, se propone otra hora.
const LATE: i64 = 60;
/// Más tarde que esto no se propone nada.
const LAST: i64 = 23 * 60;
/// Una sesión de fuerza más larga se parte en dos.
const LONG: i64 = 25;

/// Cada rato, con su hora de partida.
const SLOTS: [(&str, i64); 3] = [("fuerza", 12 * 60 + 30), ("fuerza2", 17 * 60 + 30), ("cinta", 19 * 60)];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Mark {
    /// Hora elegida, en minutos, en vez de la propuesta.
    at: Option<i64>,
    skip: bool,
    /// 0, sin avisar; 1, avisado antes; 2, avisado a la hora o ya contestado; 3, ya no se avisa hoy.
    told: u8,
    /// El cardio de hoy, si se ha cambiado: `walk`, `run` o `bike`.
    how: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Marks {
    day: String,
    ill: bool,
    slots: BTreeMap<String, Mark>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Slot {
    pub id: &'static str,
    pub name: &'static str,
    /// En el cardio, cómo se piensa hacer: `walk`, `run` o `bike`. Cuentan los minutos de todo, también mezclado.
    pub how: &'static str,
    /// Hora, en minutos desde medianoche.
    pub at: i64,
    pub minutes: i64,
    /// Minutos ya andados hoy, si es la cinta.
    pub walked: i64,
    /// Si hoy el cardio va por distancia: los kilómetros que tocan, y los hechos.
    pub km: Option<f64>,
    #[serde(rename = "kmDone")]
    pub km_done: f64,
    /// Las formas de hacer el cardio que hoy le van (todas, si no hay lesión).
    pub ways: Vec<&'static str>,
    /// Ejercicios; vacío si es caminar.
    pub items: Vec<Item>,
    pub names: Vec<String>,
    /// Los que quedan por hacer.
    pub left: Vec<Item>,
    pub done: bool,
    pub skip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Done,
    Missed,
    Ill,
    Rest,
    /// Por hacer, o de antes de llevar la cuenta.
    Open,
    /// Sin hacer, pero lo ha pagado el comodín.
    Joker,
    /// De viaje y sin hacer: ni suma ni rompe.
    Away,
}

/// Días «no me encuentro bien» que no cuentan en contra, en cada `ILL_SPAN` días. Desde el siguiente, cuenta como sin hacer.
const ILL_DAYS: i64 = 2;
const ILL_SPAN: u64 = 14;

/// Días «no me encuentro bien» ya cerrados en los `ILL_SPAN` días que acaban el anterior a `day`.
fn ill_before(db: &Connection, user: i64, day: NaiveDate) -> Result<i64> {
    let from = day - Days::new(ILL_SPAN - 1);
    Ok(db.query_row(
        "SELECT COUNT(*) FROM day_log WHERE user_id=?1 AND result='ill' AND day>=?2 AND day<?3",
        params![user, from.to_string(), day.to_string()],
        |r| r.get(0),
    )?)
}

#[derive(Debug, Clone, Serialize)]
pub struct Agenda {
    pub today: String,
    pub ill: bool,
    /// Está de viaje: lo de hoy es opcional.
    pub away: bool,
    pub slots: Vec<Slot>,
    pub week: Vec<(String, State)>,
    pub streak: i64,
    pub best: i64,
    /// Queda el comodín de esta semana.
    pub joker: bool,
    /// Comodines comprados en la tienda y aún sin gastar: pagan los fallos cuando ya no queda el de la semana.
    pub reserve: i64,
    /// Días «no me encuentro bien» que quedan en estas dos semanas, contando hoy.
    pub ill_left: i64,
    /// Se ha andado mucho más de lo que tocaba y de lo acostumbrado.
    pub load: Option<Load>,
    /// Si ayer quedó algo sin hacer, y aún no se le ha dado a «Entendido»: qué y qué ha pasado con la racha.
    pub yesterday: Option<Missed>,
}

/// Un salto de golpe en lo andado: es lo que más carga rodillas y pies.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Load {
    /// Minutos andando y corriendo en dos días seguidos, y los que tocaban.
    pub minutes: i64,
    pub planned: i64,
    /// Los dos días acaban hoy; si no, acabaron ayer.
    pub today: bool,
}

/// Dos días cuentan como salto con el doble de lo que tocaba, al menos una hora de más, y muy por encima de lo que se venía
/// haciendo en las cuatro semanas de antes.
fn load_of(done: &BTreeMap<NaiveDate, i64>, planned: i64, last: NaiveDate) -> Option<i64> {
    let sum = |from: NaiveDate, days: u64| (0..days).filter_map(|k| done.get(&(from + Days::new(k)))).sum::<i64>();
    let first = last - Days::new(1);
    let two = sum(first, 2);
    let usual = sum(first - Days::new(28), 28) as f64 / 14.0;
    (two >= planned * 2 && two >= planned + 60 && two as f64 >= usual * 1.5).then_some(two)
}

fn load_now(db: &Connection, user: i64, today: NaiveDate) -> Result<Option<Load>> {
    let mut done: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for a in walk::all(db, user)?.iter().filter(|a| walk::is_walk(a)) {
        *done.entry(walk::day(a.ts)).or_default() += a.seconds;
    }
    done.values_mut().for_each(|s| *s /= 60);
    let planned = |d: NaiveDate| plan::on(db, user, d).map(|p| p.map_or(0, |p| p.tasks.iter().filter(|t| t.item.is_none()).map(|t| t.minutes as i64).sum::<i64>()));
    for (last, now) in [(today, true), (today - Days::new(1), false)] {
        // Sin haber andado ese día, no hay nada que decir de él.
        if done.get(&last).is_none_or(|m| *m == 0) {
            continue;
        }
        let p = planned(last)? + planned(last - Days::new(1))?;
        if let Some(minutes) = load_of(&done, p, last) {
            return Ok(Some(Load { minutes, planned: p, today: now }));
        }
    }
    Ok(None)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Missed {
    pub day: String,
    /// «fuerza», «cinta».
    pub what: Vec<&'static str>,
    /// `joker`: lo ha pagado el comodín de la semana; `reserve`: uno comprado; `broken`: se ha roto la racha; `none`: no había racha que perder.
    pub effect: &'static str,
    /// La racha que había antes.
    pub streak: i64,
}

fn key(user: i64) -> String {
    format!("agenda:{user}")
}

fn load(db: &Connection, user: i64) -> Marks {
    settings::text(db, &key(user)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn store(db: &Connection, user: i64, m: &Marks) -> Result<()> {
    settings::set_text(db, &key(user), &serde_json::to_string(m)?)
}

/// Hora de partida de cada rato, en minutos.
pub fn hours(db: &Connection) -> BTreeMap<&'static str, i64> {
    SLOTS.iter().map(|(id, at)| (*id, settings::number(db, &format!("slot:{id}")).unwrap_or(*at))).collect()
}

pub fn set_hour(db: &Connection, id: &str, at: i64) -> Result<()> {
    if !SLOTS.iter().any(|s| s.0 == id) || !(0..24 * 60).contains(&at) {
        return Err(anyhow!("esa hora no es válida"));
    }
    settings::set(db, &format!("slot:{id}"), at)
}

/// Minutos aproximados, descansos incluidos.
pub(crate) fn minutes(items: &[Item]) -> i64 {
    let seconds: f64 = items
        .iter()
        .map(|i| {
            let each = if train::exercise(&i.exercise).is_some_and(|e| e.unit == "reps") { 3.2 } else { 1.0 };
            i.sets as f64 * (i.amount as f64 * each + 35.0)
        })
        .sum();
    (seconds / 60.0).ceil() as i64
}

/// Cierra los días que ya han pasado y, si ha cambiado el día, empieza la agenda de cero.
fn sync(db: &Connection, user: i64, today: NaiveDate) -> Result<Marks> {
    let marks = load(db, user);
    if marks.day == today.to_string() {
        return Ok(marks);
    }
    let start_key = format!("agenda-start:{user}");
    let start: NaiveDate = match settings::text(db, &start_key).and_then(|s| s.parse().ok()) {
        Some(d) => d,
        None => {
            // El día que se estrena va empezado: no cuenta.
            let d = today + Days::new(1);
            settings::set_text(db, &start_key, &d.to_string())?;
            d
        }
    };
    let last: Option<String> = db.query_row("SELECT MAX(day) FROM day_log WHERE user_id=?1", [user], |r| r.get(0)).optional()?.flatten();
    let mut d = last.and_then(|s| s.parse::<NaiveDate>().ok()).map_or(start, |d| d + Days::new(1)).max(start);
    while d < today {
        let ill = marks.day == d.to_string() && marks.ill;
        let tasks = plan::on(db, user, d)?.map_or(vec![], |d| d.tasks);
        let result = if tasks.is_empty() {
            "rest"
        } else if tasks.iter().all(|t| t.done) {
            "done"
        } else if ill && ill_before(db, user, d)? < ILL_DAYS {
            "ill"
        } else {
            "missed"
        };
        db.execute("INSERT OR IGNORE INTO day_log (user_id, day, result) VALUES (?1, ?2, ?3)", params![user, d.to_string(), result])?;
        d = d + Days::new(1);
    }
    let fresh = Marks { day: today.to_string(), ..Marks::default() };
    store(db, user, &fresh)?;
    Ok(fresh)
}

/// Los días cerrados con cómo quedaron, y los que pagó el comodín.
pub type Closed = (Vec<(NaiveDate, State)>, Vec<NaiveDate>);

/// Los días ya cerrados y los que ha pagado el comodín, para los premios.
pub fn closed(db: &Connection, user: i64, today: NaiveDate) -> Result<Closed> {
    sync(db, user, today)?;
    let days = log(db, user)?;
    let paid = streak(&days, today, &bought_jokers(db, user)?).paid;
    Ok((days, paid))
}

fn log(db: &Connection, user: i64) -> Result<Vec<(NaiveDate, State)>> {
    let mut st = db.prepare("SELECT day, result FROM day_log WHERE user_id=?1 ORDER BY day")?;
    let rows = st.query_map([user], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let trips = trip::all(db)?;
    let mut out = vec![];
    for r in rows {
        let (d, s) = r?;
        let d: NaiveDate = d.parse()?;
        out.push((d, match s.as_str() { "done" => State::Done, "missed" if trips.iter().any(|t| t.covers(d)) => State::Away, "missed" => State::Missed, "ill" => State::Ill, _ => State::Rest }));
    }
    Ok(out)
}

/// (racha, la mejor, si queda el comodín de la semana de `today`, días que ha pagado el comodín). El descanso y la
/// enfermedad ni suman ni rompen; el primer fallo de cada semana lo perdona el comodín, haya racha o no (también paga los
/// puntos de ese día).
/// La racha. Un fallo lo paga el comodín de su semana; si ya se gastó, uno comprado antes de ese día (`bought`, los días
/// de compra), si queda; si no, se rompe. Lo comprado no se guarda gastado: se va gastando aquí, siempre igual.
struct Streak {
    n: i64,
    best: i64,
    /// Queda el de esta semana.
    joker: bool,
    /// Los días pagados por un comodín (de la semana o comprado).
    paid: Vec<NaiveDate>,
    /// Los pagados por uno comprado.
    extra: Vec<NaiveDate>,
    /// Comprados sin gastar.
    reserve: i64,
}

fn streak(days: &[(NaiveDate, State)], today: NaiveDate, bought: &[NaiveDate]) -> Streak {
    let (mut n, mut best, mut used, mut paid, mut extra) = (0, 0, None, vec![], vec![]);
    for (d, s) in days {
        match s {
            State::Done => n += 1,
            State::Missed if used != Some(monday(*d)) => {
                used = Some(monday(*d));
                paid.push(*d);
            }
            State::Missed if bought.iter().filter(|b| *b <= d).count() > extra.len() => {
                extra.push(*d);
                paid.push(*d);
            }
            State::Missed => n = 0,
            _ => {}
        }
        best = best.max(n);
    }
    let reserve = bought.len() as i64 - extra.len() as i64;
    Streak { n, best, joker: used != Some(monday(today)), paid, extra, reserve }
}

/// Los días en que compró un comodín en la tienda.
fn bought_jokers(db: &Connection, user: i64) -> Result<Vec<NaiveDate>> {
    let mut st = db.prepare("SELECT ts FROM rewards WHERE user_id=?1 AND item=?2 ORDER BY ts")?;
    let r = st.query_map(params![user, crate::rewards::JOKER], |r| r.get::<_, i64>(0))?;
    Ok(r.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().map(walk::day).collect())
}

/// Los comodines comprados: los días de compra y los días que pagó uno, para los logros.
pub fn jokers(db: &Connection, user: i64, today: NaiveDate) -> Result<(Vec<NaiveDate>, Vec<NaiveDate>)> {
    sync(db, user, today)?;
    let bought = bought_jokers(db, user)?;
    let spent = streak(&log(db, user)?, today, &bought).extra;
    Ok((bought, spent))
}

/// Comodines comprados que quedan sin gastar.
pub fn reserve(db: &Connection, user: i64, today: NaiveDate) -> Result<i64> {
    sync(db, user, today)?;
    Ok(streak(&log(db, user)?, today, &bought_jokers(db, user)?).reserve)
}

pub fn get(db: &Connection, user: i64, now: NaiveDateTime) -> Result<Option<Agenda>> {
    let today = walk::day_of(now);
    let marks = sync(db, user, today)?;
    let Some(day) = plan::on(db, user, today)? else { return Ok(None) };
    let hours = hours(db);
    let mark = |id: &str| marks.slots.get(id).cloned().unwrap_or_default();

    let (strength, walks): (Vec<_>, Vec<_>) = day.tasks.into_iter().partition(|t| t.item.is_some());
    let items: Vec<Item> = strength.iter().filter_map(|t| t.item.clone()).collect();
    let halves: Vec<Vec<_>> = if minutes(&items) > LONG {
        // Alternando, para que cada mitad toque de todo.
        (0..2).map(|k| strength.iter().skip(k).step_by(2).cloned().collect()).collect()
    } else if strength.is_empty() {
        vec![]
    } else {
        vec![strength]
    };
    let two = halves.len() == 2;
    let sore = stretch::sore(db, user, today)?;
    let hurt = injury::hurt(db, user, today)?;
    let mut slots: Vec<Slot> = vec![];
    for (id, name, tasks) in ["fuerza", "fuerza2"].into_iter().zip(if two { ["Tabla, primera parte", "Tabla, segunda parte"] } else { ["Tabla"; 2] }).zip(halves).map(|((a, b), c)| (a, b, c)) {
        let items: Vec<Item> = tasks.iter().filter_map(|t| t.item.clone()).collect();
        let left: Vec<Item> = tasks.iter().filter(|t| !t.done).filter_map(|t| t.item.clone()).collect();
        slots.push(Slot { id, name, how: "", at: hours[id], minutes: minutes(&items), walked: 0, km: None, km_done: 0.0, ways: vec![], names: tasks.iter().map(|t| t.name.clone()).collect(), done: left.is_empty(), items, left, skip: mark(id).skip });
    }
    for t in &walks {
        let how = HOW.iter().find(|h| Some(h.0) == mark("cinta").how.as_deref() && hurt.cardio().0.contains(&h.0)).unwrap_or_else(|| gentle_how(today, &sore, &hurt));
        let mut t = t.clone();
        if how.0 == "bike" {
            in_minutes(&mut t);
        }
        slots.push(Slot { id: "cinta", name: how.1, how: how.0, at: hours["cinta"], minutes: t.minutes as i64, walked: t.walked as i64, km: t.km, km_done: t.km_done, ways: hurt.cardio().0, items: vec![], names: vec![], left: vec![], done: t.done, skip: mark("cinta").skip });
    }
    let ate = eaten(db, user, today)?;
    let mut before: Option<(i64, i64)> = None;
    for s in &mut slots {
        match mark(s.id).at {
            Some(at) => s.at = at,
            None => {
                // Con la comida reciente, se espera: más para la fuerza y tras las comidas grandes.
                for e in &ate {
                    let big = e.meal == "comida" || e.meal == "cena";
                    let wait = match (s.id == "cinta", big) { (false, true) => 120, (true, true) => 60, (false, false) => 45, (true, false) => 20 };
                    let at = minute_of(e.ts);
                    if at <= s.at && at + wait > s.at {
                        s.at = quarter(at + wait);
                    }
                }
                // Y entre un rato y el siguiente, un descanso.
                if let Some((at, long)) = before
                    && s.at < at + long + 45
                {
                    s.at = quarter(at + long + 45);
                }
                s.at = s.at.min(LAST);
            }
        }
        if !s.done && !s.skip {
            before = Some((s.at, s.minutes));
        }
    }
    slots.sort_by_key(|s| s.at);

    let away = trip::away(db, today)?;
    let mut days = log(db, user)?;
    let state = if slots.is_empty() {
        State::Rest
    } else if slots.iter().all(|s| s.done) {
        State::Done
    } else if away {
        State::Away
    } else if marks.ill && ill_before(db, user, today)? < ILL_DAYS {
        State::Ill
    } else if marks.ill || slots.iter().any(|s| s.skip && !s.done) {
        State::Missed
    } else {
        State::Open
    };
    let counts = settings::text(db, &format!("agenda-start:{user}")).is_some_and(|s| s <= today.to_string());
    if counts || state == State::Done {
        days.push((today, state));
    }
    let bought = bought_jokers(db, user)?;
    let Streak { n, best, joker, paid, reserve, .. } = streak(&days, today, &bought);
    let ill_left = (ILL_DAYS - ill_before(db, user, today)?).max(0);
    let seen = settings::text(db, &format!("agenda-seen:{user}"));
    let yesterday = missed(db, user, &days, today - Days::new(1), &bought)?.filter(|y| seen.as_ref() != Some(&y.day));
    let first = monday(today);
    let week = (0..7)
        .map(|k| {
            let d = first + Days::new(k);
            let s = if paid.contains(&d) { State::Joker } else if d == today { state } else if let Some(x) = days.iter().find(|x| x.0 == d) { x.1 } else if d > today && plan::on(db, user, d)?.is_some_and(|p| p.tasks.is_empty()) { State::Rest } else { State::Open };
            Ok((d.to_string(), s))
        })
        .collect::<Result<_>>()?;
    let load = load_now(db, user, today)?;
    Ok(Some(Agenda { today: today.to_string(), ill: marks.ill, away, slots, week, streak: n, best, joker, reserve, ill_left, load, yesterday }))
}

/// Calorías quemadas hoy haciendo ejercicio y las que se queman haciendo lo que toca.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Burned {
    pub kcal: i64,
    /// `None`: hoy no toca nada (descanso, de viaje, malestar) o no se sabe el peso.
    pub goal: Option<i64>,
}

/// `live`: lo que se lleva en la cinta ahora mismo, aún sin guardar. La meta se calcula una vez y vale para todo el día,
/// aunque al acabar una sesión cambie el nivel; si cambia lo que toca, se calcula otra vez.
pub fn burned(db: &Connection, user: i64, now: NaiveDateTime, live: f64) -> Result<Burned> {
    let today = walk::day_of(now);
    let mut kcal = live;
    for a in walk::all(db, user)?.iter().filter(|a| walk::day(a.ts) == today) {
        kcal += activity::kcal(db, user, a)?.unwrap_or(0.0);
    }
    let goal = match (get(db, user, now)?, db::last_weight(db, user)?) {
        (Some(a), Some(w)) if !a.slots.is_empty() && !a.ill && !a.away => {
            let what = a.slots.iter().map(|s| format!("{}{}{}{:?}", s.id, s.how, s.minutes, s.km)).collect::<String>();
            let what = format!("{today}{what}");
            let key = format!("burn-goal:{user}");
            let saved: Option<(String, i64)> = settings::text(db, &key).and_then(|t| serde_json::from_str(&t).ok());
            Some(match saved {
                Some((s, g)) if s == what => g,
                _ => {
                    let mut g = 0.0;
                    for s in &a.slots {
                        g += planned(db, user, s, w)?;
                    }
                    let g = (g / 5.0).round() as i64 * 5;
                    settings::set_text(db, &key, &serde_json::to_string(&(what, g))?)?;
                    g
                }
            })
        }
        _ => None,
    };
    Ok(Burned { kcal: kcal.round() as i64, goal: goal.filter(|g| *g > 0) })
}

/// Lo que se quema haciendo un rato del día entero.
fn planned(db: &Connection, user: i64, s: &Slot, weight: f64) -> Result<f64> {
    if s.id == "cinta" && s.how != "bike" {
        // Como la sesión que haría la app; siempre del mismo tipo, sin las cuestas de la ruta.
        let (km, amount) = match s.km { Some(km) => (true, km.clamp(0.5, 15.0)), None => (false, (s.minutes as f64).clamp(5.0, 120.0)) };
        let level = guide::Level { done: 2, ..guide::level(db, user) };
        let g = guide::build(&level, guide::Caps::default(), guide::Goal { km, amount, run: s.how == "run" }, 0)?;
        return Ok(g.parts.iter().map(|p| treadmill::burn(weight, p.speed, p.incline, p.seconds)).sum());
    }
    let one = |kind: &str, seconds: i64| {
        activity::kcal(db, user, &Activity { kind: kind.into(), ts: i64::MAX / 2, seconds, meters: None, incline: None, resistance: None, sets: vec![], planned: true, source: "manual".into(), route: None, played: 0.0 }).map(|k| k.unwrap_or(0.0))
    };
    if s.id == "cinta" {
        return one("bike", s.minutes * 60);
    }
    // Los minutos de la tabla, a partes iguales entre sus ejercicios.
    s.items.iter().map(|i| one(&i.exercise, s.minutes * 60 / s.items.len() as i64)).sum()
}

/// Lo que quedó sin hacer `day`, si contaba, y cómo ha dejado la racha.
fn missed(db: &Connection, user: i64, days: &[(NaiveDate, State)], day: NaiveDate, bought: &[NaiveDate]) -> Result<Option<Missed>> {
    let Some(at) = days.iter().position(|(d, s)| *d == day && *s == State::Missed) else { return Ok(None) };
    let tasks = plan::on(db, user, day)?.map_or(vec![], |d| d.tasks);
    let mut what = vec![];
    if tasks.iter().any(|t| t.item.is_some() && !t.done) {
        what.push("fuerza");
    }
    if tasks.iter().any(|t| t.item.is_none() && !t.done) {
        what.push("cinta");
    }
    let before = streak(&days[..at], day, bought).n;
    // Con un comodín, la racha sigue igual después del fallo.
    let after = streak(&days[..=at], day, bought);
    let effect = if before == 0 { "none" } else if after.extra.contains(&day) { "reserve" } else if after.n == before { "joker" } else { "broken" };
    Ok(Some(Missed { day: day.to_string(), what, effect, streak: before }))
}

fn quarter(m: i64) -> i64 {
    (m + 14) / 15 * 15
}

fn minute_of(ts: i64) -> i64 {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(ts, 0).earliest().map_or(0, |t| walk::minute_of(t.naive_local()))
}

fn change(db: &Connection, user: i64, now: NaiveDateTime, id: &str, f: impl FnOnce(&mut Mark)) -> Result<()> {
    let mut m = sync(db, user, walk::day_of(now))?;
    if !SLOTS.iter().any(|s| s.0 == id) {
        return Err(anyhow!("eso no está en el plan de hoy"));
    }
    f(m.slots.entry(id.into()).or_default());
    store(db, user, &m)
}

/// «Más tarde», o a una hora elegida.
pub fn move_to(db: &Connection, user: i64, now: NaiveDateTime, id: &str, at: i64) -> Result<()> {
    let m = walk::minute_of(now);
    if at <= m || at >= 24 * 60 {
        return Err(anyhow!("tiene que ser más tarde, y hoy"));
    }
    // Si ya casi es la hora, no hace falta el aviso de antes.
    change(db, user, now, id, |x| (x.at, x.skip, x.told) = (Some(at), false, (at - m <= AHEAD) as u8))
}

/// Las formas de hacer el cardio del día; la primera, la de siempre.
const HOW: [(&str, &str); 3] = [("walk", "Caminar"), ("run", "Correr"), ("bike", "Bici")];

/// La bici se dice en minutos: los kilómetros del día son andando y no le pegan. Lo hecho, en la misma proporción.
fn in_minutes(t: &mut plan::Task) {
    if let Some(km) = t.km.take().filter(|km| *km > 0.0) {
        t.walked = (t.km_done / km * t.minutes as f64 + 1e-6).floor() as i32;
    }
}

/// Lo que propone el día si no se elige otra cosa: va rotando caminar, bici y correr (su petición, 2026-12-16).
/// Empieza el 2026-12-17: hasta entonces siempre se propuso caminar, y un día ya empezado no cambia.
fn default_how(day: NaiveDate) -> &'static (&'static str, &'static str) {
    if day < NaiveDate::from_ymd_opt(2026, 12, 17).expect("fecha válida") {
        return &HOW[0];
    }
    [&HOW[0], &HOW[2], &HOW[1]][day.num_days_from_ce().rem_euclid(3) as usize]
}

/// Con agujetas en las piernas no se propone correr: andar suave las lleva mejor. Con una lesión, lo que no la cargue. A quien no
/// hace bici, sus días le tocan andando, y corre los mismos que antes.
fn gentle_how(day: NaiveDate, sore: &stretch::Sore, hurt: &Hurt) -> &'static (&'static str, &'static str) {
    let how = default_how(day);
    let how = if how.0 == "run" && sore.contains_key("piernas") { &HOW[0] } else { how };
    let ways = hurt.cardio().0;
    if ways.contains(&how.0) { how } else { ways.first().and_then(|w| HOW.iter().find(|h| h.0 == *w)).unwrap_or(how) }
}

/// La semana del plan, diciendo cómo se hace el cardio de cada día: lo elegido hoy, lo que propone la rotación o, si ya ha
/// pasado, lo que más se hizo. Es la que se enseña: `plan::week` solo sabe de minutos y kilómetros, y diría siempre caminar.
pub fn week(db: &Connection, user: i64, today: NaiveDate) -> Result<Option<plan::Week>> {
    let Some(mut w) = plan::week(db, user, today)? else { return Ok(None) };
    let sore = stretch::sore(db, user, today)?;
    let injuries = injury::all(db, user)?;
    let bike = injury::bike(db);
    let hurt = Hurt::on(&injuries, today, bike);
    let chosen = sync(db, user, today)?.slots.get("cinta").and_then(|m| m.how.clone()).filter(|h| hurt.cardio().0.contains(&h.as_str()));
    let all = walk::all(db, user)?;
    for d in &mut w.days {
        let day: NaiveDate = d.date.parse()?;
        let of = |id: &str| HOW.iter().find(|h| h.0 == id);
        let how = if day == today {
            chosen.as_deref().and_then(of)
        } else if day < today {
            let time = |id: &str| all.iter().filter(|a| a.kind == id && walk::day(a.ts) == day).map(|a| a.seconds).sum::<i64>();
            HOW.iter().filter(|h| time(h.0) > 0).max_by_key(|h| time(h.0))
        } else {
            None
        }
        .unwrap_or_else(|| if day == today { gentle_how(day, &sore, &hurt) } else { gentle_how(day, &stretch::Sore::new(), &Hurt::on(&injuries, day, bike)) });
        for t in d.tasks.iter_mut().filter(|t| t.item.is_none()) {
            (t.kind, t.name) = (how.0.into(), how.1.into());
            if how.0 == "bike" {
                in_minutes(t);
            }
        }
        d.title = match (d.title, how.0) {
            ("Paseo largo", "run") => "Carrera larga",
            ("Paseo largo", "bike") => "Bici larga",
            ("Tabla y paseo corto", "run") => "Tabla y carrera corta",
            ("Tabla y paseo corto", "bike") => "Tabla y bici corta",
            ("Caminar", _) => how.1,
            (t, _) => t,
        };
    }
    Ok(Some(w))
}

/// «Cambiar por»: hoy el cardio se hace corriendo o en bici. Los minutos cuentan igual.
pub fn set_how(db: &Connection, user: i64, now: NaiveDateTime, how: &str) -> Result<()> {
    if !HOW.iter().any(|h| h.0 == how) {
        return Err(anyhow!("no se conoce esa forma de hacer el cardio"));
    }
    if how == "bike" && !injury::bike(db) {
        return Err(anyhow!("la bici está quitada en Ajustes → Cinta y bici"));
    }
    if !injury::hurt(db, user, walk::day_of(now))?.cardio().0.contains(&how) {
        return Err(anyhow!("con lo que te has hecho, eso hoy no conviene"));
    }
    // Se guarda siempre, también «caminar»: el día puede proponer otra cosa.
    change(db, user, now, "cinta", |x| x.how = Some(how.to_string()))
}

/// «Hoy no», o echarse atrás.
pub fn skip(db: &Connection, user: i64, now: NaiveDateTime, id: &str, on: bool) -> Result<()> {
    change(db, user, now, id, |x| x.skip = on)
}

/// «Vamos»: ya no hace falta avisar.
pub fn going(db: &Connection, user: i64, now: NaiveDateTime, id: &str) -> Result<()> {
    change(db, user, now, id, |x| (x.told, x.skip) = (2, false))
}

/// «Entendido»: lo que quedó sin hacer `day` ya no se enseña más, en ningún aparato.
pub fn seen(db: &Connection, user: i64, day: &str) -> Result<()> {
    settings::set_text(db, &format!("agenda-seen:{user}"), &day.parse::<NaiveDate>()?.to_string())
}

pub fn ill(db: &Connection, user: i64, now: NaiveDateTime, on: bool) -> Result<()> {
    let mut m = sync(db, user, walk::day_of(now))?;
    m.ill = on;
    store(db, user, &m)
}

/// El aviso que toca dar ahora. Se da una vez antes y otra a la hora; si no se hace caso, se propone otra hora.
pub fn notice(db: &Connection, user: i64, now: NaiveDateTime) -> Result<Option<&'static str>> {
    let Some(a) = get(db, user, now)? else { return Ok(None) };
    if a.ill || a.away {
        return Ok(None);
    }
    let m = walk::minute_of(now);
    let marks = load(db, user);
    for s in a.slots.iter().filter(|s| !s.done && !s.skip) {
        let told = marks.slots.get(s.id).map_or(0, |x| x.told);
        if m > s.at + LATE && told < 3 {
            // Otra hora, si aún da tiempo; si no, ya no se insiste hoy.
            let at = quarter(m + 30);
            change(db, user, now, s.id, |x| (x.at, x.told) = if at <= LAST { (Some(at), 0) } else { (x.at, 3) })?;
        } else if m >= s.at && told < 2 {
            change(db, user, now, s.id, |x| x.told = 2)?;
            return Ok(Some(s.id));
        } else if m >= s.at - AHEAD && told == 0 {
            change(db, user, now, s.id, |x| x.told = 1)?;
            return Ok(Some(s.id));
        }
    }
    Ok(None)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Eaten {
    pub id: i64,
    pub ts: i64,
    pub meal: String,
    pub name: String,
    pub kcal: Option<i64>,
    /// Es el plato del menú.
    pub planned: bool,
    /// Gramos de proteína, si se saben (lo apuntado antes del 2026-12-16 no la tiene).
    pub protein: Option<f64>,
    /// Gramos de hidratos, grasa y fibra, si se saben (desde el 2026-12-16).
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub fiber: Option<f64>,
    /// Lo que se escribió, si el nombre es otro.
    pub detail: Option<String>,
    /// Los alimentos que lleva, si no es una receta, y si no salieron de casa.
    pub items: Vec<(String, f64)>,
    pub extra: Vec<crate::menu::Extra>,
    pub away: bool,
    /// Era una ración de sobras de esa comida («día|comida»).
    pub leftover: Option<String>,
}

/// Lo que lleva algo comido. Lo que no se sabe, `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
pub struct Amounts {
    pub kcal: Option<i64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub fiber: Option<f64>,
}

impl Amounts {
    pub fn kcal(kcal: Option<i64>, protein: Option<f64>) -> Amounts {
        Amounts { kcal, protein, ..Default::default() }
    }
}

pub fn eat(db: &Connection, user: i64, ts: i64, meal: &str, name: &str, n: Amounts, planned: bool) -> Result<i64> {
    let name = name.trim();
    // El picoteo y lo de fuera del menú van aparte: no cuentan como haber comido o cenado.
    if !(MEALS.contains(&meal) || meal == "picoteo" || meal == "extra") || !vale(name, n) {
        return Err(anyhow!("revisa lo que has comido"));
    }
    db.execute(
        "INSERT INTO eaten (user_id, ts, meal, name, kcal, planned, protein, carbs, fat, fiber) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![user, ts, meal, name, n.kcal, planned, r1(n.protein), r1(n.carbs), r1(n.fat), r1(n.fiber)],
    )?;
    let id = db.last_insert_rowid();
    crate::rewards::eaten_slot(db, user, walk::day(ts), meal, id)?;
    Ok(id)
}

fn vale(name: &str, n: Amounts) -> bool {
    let grams = [n.protein, n.carbs, n.fat, n.fiber];
    !name.is_empty() && name.chars().count() <= 200 && !n.kcal.is_some_and(|k| !(0..=5000).contains(&k)) && !grams.iter().flatten().any(|g| !(0.0..=1000.0).contains(g))
}

fn r1(g: Option<f64>) -> Option<f64> {
    g.map(|g| (g * 10.0).round() / 10.0)
}

/// Corrige el nombre o lo que lleva algo ya apuntado; la hora y la comida no cambian.
pub fn fix_eaten(db: &Connection, user: i64, id: i64, name: &str, n: Amounts) -> Result<()> {
    let name = name.trim();
    if !vale(name, n) {
        return Err(anyhow!("revisa lo que has comido"));
    }
    let hecho = db.execute(
        "UPDATE eaten SET name=?3, kcal=?4, protein=?5, carbs=?6, fat=?7, fiber=?8 WHERE id=?1 AND user_id=?2",
        params![id, user, name, n.kcal, r1(n.protein), r1(n.carbs), r1(n.fat), r1(n.fiber)],
    )?;
    if hecho == 0 {
        return Err(anyhow!("no está apuntado"));
    }
    Ok(())
}

/// Guarda lo que se escribió de algo comido (lo que lee la IA), si no es igual que el nombre.
pub fn set_detail(db: &Connection, user: i64, id: i64, detail: Option<&str>) -> Result<()> {
    let detail = detail.map(|d| d.trim().chars().take(300).collect::<String>()).filter(|d| !d.is_empty());
    db.execute("UPDATE eaten SET detail=CASE WHEN ?3=name THEN NULL ELSE ?3 END WHERE id=?1 AND user_id=?2", params![id, user, detail])?;
    Ok(())
}

pub fn eaten(db: &Connection, user: i64, day: NaiveDate) -> Result<Vec<Eaten>> {
    let mut st = db.prepare("SELECT id, ts, meal, name, kcal, planned, protein, carbs, fat, fiber, detail, home FROM eaten WHERE user_id=?1 AND ts>=?2 AND ts<?3 ORDER BY ts, id")?;
    // Margen de un día por cada lado; el día de verdad lo dice la hora local.
    let t = day.and_hms_opt(0, 0, 0).expect("hora válida").and_utc().timestamp();
    let rows = st.query_map(params![user, t - 86_400, t + 2 * 86_400], |r| {
        let home = r.get::<_, Option<String>>(11)?.and_then(|h| serde_json::from_str::<crate::menu::Home>(&h).ok()).unwrap_or_default();
        Ok(Eaten { id: r.get(0)?, ts: r.get(1)?, meal: r.get(2)?, name: r.get(3)?, kcal: r.get(4)?, planned: r.get(5)?, protein: r.get(6)?, carbs: r.get(7)?, fat: r.get(8)?, fiber: r.get(9)?, detail: r.get(10)?, items: home.items, extra: home.extra, away: home.away, leftover: home.leftover })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().filter(|e| walk::day(e.ts) == day).collect())
}

/// Quita algo apuntado; lo que gastó de casa, vuelve, y su ración si eran sobras.
pub fn uneat(db: &Connection, user: i64, id: i64) -> Result<()> {
    crate::menu::forget(db, user, id)?;
    db.execute("DELETE FROM eaten WHERE id=?1 AND user_id=?2", params![id, user])?;
    crate::rewards::uneaten(db, user, id)
}

/// Quita lo apuntado de una comida de un día que no era el plato del menú (al volver a la receta).
pub fn uneat_other(db: &Connection, user: i64, day: NaiveDate, meal: &str) -> Result<()> {
    for e in eaten(db, user, day)?.iter().filter(|e| !e.planned && e.meal == meal) {
        uneat(db, user, e.id)?;
    }
    Ok(())
}

/// Desmarca el plato del menú de un día.
pub fn uneat_planned(db: &Connection, user: i64, day: NaiveDate, meal: &str) -> Result<()> {
    for e in eaten(db, user, day)?.iter().filter(|e| e.planned && e.meal == meal) {
        uneat(db, user, e.id)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::{Local, TimeZone};

    use super::*;

    #[test]
    fn saying_it_hurts_only_changes_what_is_left() {
        let db = test_db();
        let a = Answers { caution: false, cleared: false, avoid: vec![], walking: 20, days: 3, minutes: 20, chair: Some(20), pushups: Some(10), pushup_kind: Some("flexion_mesa".into()), plank: Some(30) };
        assess(&db, 1, &a, day(0)).unwrap();
        let table = || get(&db, 1, at(0, 13, 0)).unwrap().unwrap().slots.into_iter().find(|s| s.id == "fuerza").unwrap();
        let before = table();
        let is_legs = |i: &Item| train::exercise(&i.exercise).unwrap().area == "Piernas";
        let legs = before.items.iter().find(|i| is_legs(i)).unwrap().clone();
        let ts = Local.from_local_datetime(&at(0, 12, 0)).unwrap().timestamp();
        activity::add(&db, 1, &Activity { kind: legs.exercise.clone(), ts, seconds: 300, meters: None, incline: None, resistance: None, sets: vec![legs.amount; legs.sets as usize], planned: true, source: "manual".into(), route: None, played: 0.0 }).unwrap();
        assert_eq!(table().left.len(), before.items.len() - 1);
        // Las piernas, ya hechas, se quedan; no entra otro en su lugar. Los brazos, por hacer, van más suaves.
        stretch::set_sore(&db, 1, day(0), &[("piernas".to_string(), 2), ("brazos".to_string(), 1)].into()).unwrap();
        let after = table();
        assert!(after.items.contains(&legs) && after.left.len() == before.items.len() - 1, "{after:?}");
        let arms = |s: &Slot| s.left.iter().find(|i| train::exercise(&i.exercise).unwrap().area == "Brazos y pecho").unwrap().amount;
        assert!(arms(&after) < arms(&before));
        // Y si ya no tiene, vuelve a como estaba.
        stretch::set_sore(&db, 1, day(0), &stretch::Sore::new()).unwrap();
        assert_eq!(table().items, before.items);
    }

    #[test]
    fn hurt_days_do_not_break_the_streak() {
        let db = test_db();
        let a = Answers { caution: false, cleared: false, avoid: vec![], walking: 20, days: 3, minutes: 20, chair: Some(20), pushups: Some(10), pushup_kind: Some("flexion_mesa".into()), plank: Some(30) };
        assess(&db, 1, &a, day(0)).unwrap();
        get(&db, 1, at(0, 9, 0)).unwrap();
        // Martes: solo cardio. Con el tobillo muy mal, nada; y al cerrarlo, descanso.
        injury::set(&db, 1, day(1), "pie", 2).unwrap();
        let g = get(&db, 1, at(1, 9, 0)).unwrap().unwrap();
        assert!(g.slots.is_empty() && g.week[1].1 == State::Rest);
        // Miércoles: queda la tabla, sin nada que cargue el pie, y sigue contando.
        let g = get(&db, 1, at(2, 9, 0)).unwrap().unwrap();
        assert_eq!(g.week[1].1, State::Rest);
        assert!(g.slots.iter().all(|s| s.id != "cinta") && !g.slots.is_empty());
        let h = injury::hurt(&db, 1, day(2)).unwrap();
        assert!(g.slots.iter().flat_map(|s| &s.items).all(|i| h.level(&i.exercise) == 0));
        assert!(get(&db, 1, at(3, 9, 0)).unwrap().unwrap().week[2].1 != State::Rest, "lo que sí podía hacer cuenta");
        // Mejora: bici y más corto. Y lo que no conviene no se puede elegir.
        injury::set(&db, 1, day(3), "pie", 1).unwrap();
        let g = get(&db, 1, at(3, 9, 0)).unwrap().unwrap();
        assert!(g.slots.iter().any(|s| s.how == "bike"));
        assert!(set_how(&db, 1, at(3, 9, 0), "run").is_err() && set_how(&db, 1, at(3, 9, 0), "bike").is_ok());
        let w = week(&db, 1, day(3)).unwrap().unwrap();
        assert!(w.days[4..].iter().flat_map(|d| &d.tasks).filter(|t| t.item.is_none()).all(|t| t.kind == "bike"));
        // Hacerse daño después de haberlo hecho todo no quita el día.
        let ts = |h| Local.from_local_datetime(&at(3, h, 0)).unwrap().timestamp();
        injury::stop(&db, 1, day(3), "pie").unwrap();
        activity::add(&db, 1, &Activity { kind: "walk".into(), ts: ts(8), seconds: 5400, meters: Some(7000.0), incline: None, resistance: None, sets: vec![], planned: true, source: "manual".into(), route: None, played: 0.0 }).unwrap();
        assert_eq!(get(&db, 1, at(3, 12, 0)).unwrap().unwrap().week[3].1, State::Done);
        injury::set(&db, 1, day(3), "rodilla", 2).unwrap();
        assert_eq!(get(&db, 1, at(3, 12, 0)).unwrap().unwrap().week[3].1, State::Done);
    }
    use crate::{activity::{self, Activity}, db::test_db, plan::{Answers, assess}};

    /// Lunes.
    fn day(n: u64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap() + Days::new(n)
    }

    fn at(n: u64, h: u32, m: u32) -> NaiveDateTime {
        day(n).and_hms_opt(h, m, 0).unwrap()
    }

    fn ready(minutes: i32) -> Connection {
        let db = test_db();
        let a = Answers { caution: false, cleared: false, avoid: vec![], walking: 20, days: 3, minutes, chair: Some(12), pushups: Some(10), pushup_kind: Some("flexion_mesa".into()), plank: Some(15) };
        assess(&db, 1, &a, day(0)).unwrap();
        // Se estrena el domingo, así que cuenta desde el lunes.
        settings::set_text(&db, "agenda-start:1", &day(0).to_string()).unwrap();
        db
    }

    fn ts(t: NaiveDateTime) -> i64 {
        Local.from_local_datetime(&t).earliest().unwrap().timestamp()
    }

    /// Hace lo que toque ese día.
    fn do_all(db: &Connection, n: u64) {
        for t in plan::on(db, 1, day(n)).unwrap().unwrap().tasks {
            let a = Activity { kind: t.kind.clone(), ts: ts(at(n, 12, 0)), seconds: 60 * t.minutes.max(5) as i64, meters: t.km.map(|k| k * 1000.0), incline: None, resistance: None, sets: t.item.map_or(vec![], |i| vec![i.amount; i.sets as usize]), planned: true, source: "manual".into(), route: None, played: 0.0 };
            activity::add(db, 1, &a).unwrap();
        }
    }

    fn slots(db: &Connection, t: NaiveDateTime) -> Vec<(&'static str, i64)> {
        get(db, 1, t).unwrap().unwrap().slots.iter().map(|s| (s.id, s.at)).collect()
    }

    #[test]
    fn hours_and_meals() {
        let db = ready(20);
        assert_eq!(slots(&db, at(0, 11, 0)), [("fuerza", 750), ("cinta", 1140)]);
        assert_eq!(slots(&db, at(1, 11, 0)), [("cinta", 1140)], "los martes, solo andar");
        assert!(slots(&db, at(6, 11, 0)).is_empty(), "el domingo se descansa");
        // Come a las 12:10: la fuerza espera dos horas. Un café, menos.
        eat(&db, 1, ts(at(0, 12, 10)), "comida", "Lentejas", Amounts::kcal(Some(500), Some(25.0)), false).unwrap();
        assert_eq!(slots(&db, at(0, 12, 15))[0], ("fuerza", 14 * 60 + 15));
        let e = eaten(&db, 1, day(0)).unwrap();
        assert_eq!((e.len(), eaten(&db, 1, day(1)).unwrap().len()), (1, 0));
        uneat(&db, 1, e[0].id).unwrap();
        eat(&db, 1, ts(at(0, 12, 10)), "desayuno", "Café", Amounts::default(), false).unwrap();
        assert_eq!(slots(&db, at(0, 12, 15))[0], ("fuerza", 13 * 60));
        // Elegida a mano, manda la persona.
        move_to(&db, 1, at(0, 12, 15), "fuerza", 12 * 60 + 40).unwrap();
        assert_eq!(slots(&db, at(0, 12, 15))[0], ("fuerza", 760));
        assert!(move_to(&db, 1, at(0, 12, 15), "fuerza", 600).is_err());
        set_hour(&db, "cinta", 18 * 60).unwrap();
        assert_eq!(slots(&db, at(1, 9, 0)), [("cinta", 1080)], "y al día siguiente, la de siempre");
    }

    #[test]
    fn warns_before_and_on_time() {
        let db = ready(20);
        let said = |h, m| notice(&db, 1, at(0, h, m)).unwrap();
        assert_eq!((said(12, 19), said(12, 20), said(12, 25)), (None, Some("fuerza"), None));
        assert_eq!((said(12, 30), said(12, 40)), (Some("fuerza"), None));
        // No la hace: pasada una hora se propone otra.
        assert_eq!(said(13, 31), None);
        assert_eq!(slots(&db, at(0, 13, 31))[0], ("fuerza", 14 * 60 + 15));
        assert_eq!(said(14, 5), Some("fuerza"));
        going(&db, 1, at(0, 14, 6), "fuerza").unwrap();
        assert_eq!(said(14, 15), None, "ya está en ello");
        skip(&db, 1, at(0, 14, 20), "fuerza", true).unwrap();
        skip(&db, 1, at(0, 14, 20), "cinta", true).unwrap();
        assert_eq!(said(18, 55), None);
        skip(&db, 1, at(0, 18, 56), "cinta", false).unwrap();
        assert_eq!(said(18, 57), Some("cinta"));
        ill(&db, 1, at(0, 18, 58), true).unwrap();
        assert_eq!(said(19, 1), None);
        ill(&db, 1, at(0, 22, 0), false).unwrap();
        assert_eq!((said(22, 40), said(22, 55)), (None, None), "de noche ya no se propone otra hora");
    }

    #[test]
    fn long_sessions_are_split() {
        let db = ready(45);
        let a = get(&db, 1, at(0, 10, 0)).unwrap().unwrap();
        for s in &a.slots {
            assert!(s.minutes <= 40, "{s:?}");
        }
        let items = vec![Item { exercise: "sentadilla".into(), sets: 3, amount: 15, rest: 60 }; 8];
        assert!(minutes(&items) > LONG);
    }

    #[test]
    fn being_ill_has_a_limit() {
        let db = ready(20);
        do_all(&db, 0);
        do_all(&db, 1);
        let a = |n: u64| get(&db, 1, at(n, 10, 0)).unwrap().unwrap();
        assert_eq!(a(2).ill_left, 2);
        for n in 2..5 {
            ill(&db, 1, at(n, 11, 0), true).unwrap();
        }
        let w = a(5);
        assert_eq!((w.week[2].1, w.week[3].1), (State::Ill, State::Ill));
        assert_eq!(w.week[4].1, State::Joker, "el tercero ya cuenta como sin hacer; lo paga el comodín");
        assert_eq!((w.streak, w.ill_left), (2, 0));
        assert_eq!(w.yesterday.map(|y| y.effect), Some("joker"));
        assert_eq!((a(16).ill_left, a(17).ill_left), (1, 2), "pasados 14 días, vuelven");
    }

    #[test]
    fn a_sudden_jump_in_walking_is_told() {
        let day = |n: i64| NaiveDate::from_ymd_opt(2027, 3, 1).unwrap() + chrono::Duration::days(n);
        let of = |l: &[(i64, i64)]| l.iter().map(|(d, m)| (day(*d), *m)).collect::<BTreeMap<_, _>>();
        assert_eq!(load_of(&of(&[(0, 110), (1, 130)]), 70, day(1)), Some(240), "de la nada a 4 horas en dos días");
        assert_eq!(load_of(&of(&[(0, 30), (1, 45)]), 70, day(1)), None, "lo que tocaba");
        assert_eq!(load_of(&of(&[(0, 60), (1, 70)]), 70, day(1)), None, "algo más tampoco es un salto");
        let used: Vec<_> = (-28..2).map(|d| (d, 110)).collect();
        assert_eq!(load_of(&of(&used), 70, day(1)), None, "si es lo de siempre, no");
    }

    #[test]
    fn without_a_bike_nothing_asks_for_it() {
        let db = test_db();
        let a = Answers { caution: false, cleared: false, avoid: vec![], walking: 20, days: 3, minutes: 20, chair: Some(20), pushups: Some(10), pushup_kind: Some("flexion_mesa".into()), plank: Some(30) };
        assess(&db, 1, &a, day(0)).unwrap();
        // Tres semanas: lo que propone cada día de cardio.
        let kinds = || (0..21).filter_map(|n| get(&db, 1, at(n, 9, 0)).unwrap().unwrap().slots.iter().find(|s| s.id == "cinta").map(|s| s.how)).collect::<Vec<_>>();
        let with = kinds();
        assert!(["walk", "run", "bike"].iter().all(|k| with.contains(k)), "{with:?}");
        set_how(&db, 1, at(20, 9, 0), "bike").unwrap();
        injury::set_bike(&db, false).unwrap();
        let without = kinds();
        // Sus días, andando; los demás, como estaban. Tampoco vale la que se había elegido.
        assert_eq!(without, with.iter().map(|k| if *k == "bike" { "walk" } else { k }).collect::<Vec<_>>());
        assert!(set_how(&db, 1, at(20, 9, 0), "bike").is_err());
        assert!(get(&db, 1, at(20, 9, 0)).unwrap().unwrap().slots.iter().all(|s| !s.ways.contains(&"bike")));
        for n in [0, 7, 14] {
            let w = week(&db, 1, day(n)).unwrap().unwrap();
            assert!(w.days.iter().all(|d| !d.title.to_lowercase().contains("bici") && d.tasks.iter().all(|t| t.kind != "bike")));
        }
        // Si solo le iba la bici, ese día no hay cardio, y no cuenta como fallado.
        injury::set(&db, 1, day(20), "pie", 1).unwrap();
        assert!(get(&db, 1, at(20, 9, 0)).unwrap().unwrap().slots.iter().all(|s| s.id != "cinta"));
        // Y los logros de la bici no se proponen.
        let goals = |db: &Connection| crate::progress::goals(db, 1, &[], day(20)).unwrap().iter().filter(|g| g.id.starts_with("bici-")).count();
        assert_eq!(goals(&db), 0);
        injury::set_bike(&db, true).unwrap();
        assert!(goals(&db) > 0);
    }

    #[test]
    fn the_bike_goes_by_minutes() {
        let mut t = plan::Task { kind: "bike".into(), name: "Bici".into(), minutes: 20, item: None, reps: false, cardio: true, done: false, walked: 3, km: Some(1.5), km_done: 0.75 };
        in_minutes(&mut t);
        assert_eq!((t.km, t.walked), (None, 10));
        (t.km, t.km_done) = (Some(1.5), 1.5);
        in_minutes(&mut t);
        assert_eq!(t.walked, 20, "hecho es llegar a los minutos");
    }

    #[test]
    fn the_week_says_the_same_as_today() {
        let db = ready(20);
        for n in 0..6 {
            let a = get(&db, 1, at(n, 9, 0)).unwrap().unwrap();
            let s = a.slots.iter().find(|s| s.id == "cinta").unwrap();
            let w = week(&db, 1, day(n)).unwrap().unwrap();
            let t = w.days[n as usize].tasks.iter().find(|t| t.item.is_none()).unwrap();
            assert_eq!((t.kind.as_str(), t.name.as_str(), t.km), (s.how, s.name, s.km), "{n}");
        }
        set_how(&db, 1, at(5, 10, 0), "run").unwrap();
        assert_eq!(week(&db, 1, day(5)).unwrap().unwrap().days[5].title, "Carrera larga");
        set_how(&db, 1, at(5, 10, 0), "walk").unwrap();
        assert_eq!(week(&db, 1, day(5)).unwrap().unwrap().days[5].title, "Paseo largo");
    }

    #[test]
    fn a_trip_freezes_the_streak() {
        let db = ready(20);
        do_all(&db, 0);
        do_all(&db, 1);
        trip::set(&db, day(2), day(2), None).unwrap();
        let a = |n: u64| get(&db, 1, at(n, 10, 0)).unwrap().unwrap();
        assert_eq!((a(2).away, a(2).week[2].1, a(2).streak), (true, State::Away, 2));
        assert_eq!(notice(&db, 1, at(2, 19, 0)).unwrap(), None, "de viaje no se avisa");
        // Lo que se hace fuera, suma.
        do_all(&db, 4);
        let w = a(12);
        assert_eq!((w.streak, w.joker, w.yesterday.is_none()), (3, true, true));
        trip::seen_home(&db, day(12)).unwrap();
        assert_eq!((a(12).away, a(13).away, a(13).streak), (true, false, 3));
        assert!(closed(&db, 1, day(13)).unwrap().0.iter().all(|(_, s)| *s != State::Missed), "ni quita puntos");
    }

    #[test]
    fn a_false_trip_counts_as_missed() {
        let db = ready(20);
        do_all(&db, 0);
        trip::set(&db, day(1), day(1), None).unwrap();
        assert_eq!(get(&db, 1, at(1, 23, 0)).unwrap().unwrap().week[1].1, State::Away);
        trip::seen_home(&db, day(2)).unwrap();
        let a = get(&db, 1, at(2, 10, 0)).unwrap().unwrap();
        assert_eq!((a.away, a.week[1].1, a.joker), (false, State::Joker, false), "lo paga el comodín, como siempre");
    }

    #[test]
    fn a_bought_joker_pays_a_second_miss() {
        let db = ready(20);
        do_all(&db, 0);
        // Comprado el lunes: el martes lo paga el de la semana y el miércoles, el comprado.
        db.execute("INSERT INTO rewards (user_id, item, price, ts, week, state, shop) VALUES (1, ?1, 500, ?2, 'x', 'joker', 0)", params![crate::rewards::JOKER, ts(at(0, 20, 0))]).unwrap();
        assert_eq!(reserve(&db, 1, day(0)).unwrap(), 1);
        do_all(&db, 3);
        let a = get(&db, 1, at(4, 10, 0)).unwrap().unwrap();
        assert_eq!((a.streak, a.joker, a.reserve), (2, false, 0));
        assert_eq!(a.week[2].1, State::Joker, "el miércoles, pagado");
        let y = missed(&db, 1, &log(&db, 1).unwrap(), day(2), &bought_jokers(&db, 1).unwrap()).unwrap().unwrap();
        assert_eq!(y.effect, "reserve");
        // Sin el comprado, se habría roto.
        db.execute("DELETE FROM rewards", []).unwrap();
        assert_eq!(get(&db, 1, at(4, 10, 0)).unwrap().unwrap().streak, 1);
    }

    #[test]
    fn the_streak_and_its_joker() {
        let db = ready(20);
        let see = |n: u64| {
            let a = get(&db, 1, at(n, 10, 0)).unwrap().unwrap();
            (a.streak, a.joker)
        };
        assert_eq!(see(0), (0, true));
        do_all(&db, 0);
        assert_eq!(see(0), (1, true), "el día de hoy suma al acabarlo");
        do_all(&db, 1);
        assert_eq!(see(2), (2, true));
        // El miércoles falla: lo paga el comodín.
        assert_eq!(see(3), (2, false));
        let y = get(&db, 1, at(3, 10, 0)).unwrap().unwrap().yesterday.unwrap();
        assert_eq!((y.effect, y.streak), ("joker", 2));
        assert!(!y.what.is_empty());
        seen(&db, 1, &y.day).unwrap();
        assert_eq!(get(&db, 1, at(3, 10, 5)).unwrap().unwrap().yesterday, None, "con «Entendido» no vuelve a salir");
        do_all(&db, 3);
        assert_eq!(see(4), (3, false));
        // «Hoy no» el viernes, ya sin comodín: adiós racha, y deshacerlo la recupera.
        skip(&db, 1, at(4, 10, 0), "cinta", true).unwrap();
        assert_eq!(see(4), (0, false));
        skip(&db, 1, at(4, 10, 5), "cinta", false).unwrap();
        assert_eq!(see(4), (3, false));
        assert_eq!(get(&db, 1, at(4, 10, 0)).unwrap().unwrap().yesterday, None, "ayer se hizo todo");
        ill(&db, 1, at(4, 11, 0), true).unwrap();
        assert_eq!(see(5), (3, false), "enfermo, ni suma ni rompe");
        do_all(&db, 5);
        // El domingo no hay nada; el lunes vuelve el comodín.
        assert_eq!(see(7), (4, true));
        let a = get(&db, 1, at(7, 10, 0)).unwrap().unwrap();
        assert_eq!((a.best, a.week[6].1, a.week[0].1), (4, State::Rest, State::Open));
        // Una semana entera sin el programa.
        assert_eq!(see(15).0, 0);
        assert_eq!(get(&db, 1, at(15, 10, 0)).unwrap().unwrap().best, 4);
    }

    #[test]
    fn the_first_day_is_free() {
        let db = test_db();
        assert!(get(&db, 1, at(0, 10, 0)).unwrap().is_none(), "sin plan no hay agenda");
        let a = Answers { caution: false, cleared: false, avoid: vec![], walking: 20, days: 3, minutes: 20, chair: None, pushups: None, pushup_kind: None, plank: None };
        assess(&db, 1, &a, day(0)).unwrap();
        settings::set_text(&db, "agenda-start:1", &day(1).to_string()).unwrap();
        get(&db, 1, at(0, 10, 0)).unwrap();
        get(&db, 1, at(1, 10, 0)).unwrap();
        assert!(log(&db, 1).unwrap().is_empty());
        get(&db, 1, at(2, 10, 0)).unwrap();
        assert_eq!(log(&db, 1).unwrap(), [(day(1), State::Missed)]);
    }

    #[test]
    fn what_is_burned_and_what_it_should_be() {
        let db = test_db();
        let now = chrono::NaiveDate::from_ymd_opt(2027, 3, 1).unwrap().and_hms_opt(18, 0, 0).unwrap();
        assert_eq!(burned(&db, 1, now, 12.4).unwrap(), Burned { kcal: 12, goal: None }, "sin plan, solo lo quemado");
        db.execute("INSERT INTO measurements (user_id, ts, weight, r50, r500, source) VALUES (1, 1000, 80, 500, 500, 'manual')", []).unwrap();
        let slot = |how: &'static str, km| Slot { id: "cinta", name: "", how, at: 0, minutes: 40, walked: 0, km, km_done: 0.0, ways: vec![], items: vec![], names: vec![], left: vec![], done: false, skip: false };
        let of = |how, km| planned(&db, 1, &slot(how, km), 80.0).unwrap();
        assert!((150.0..260.0).contains(&of("walk", None)), "{}", of("walk", None));
        assert!(of("run", None) > of("walk", None) && of("walk", Some(5.0)) > of("walk", Some(2.0)));
        assert_eq!(of("bike", None).round(), 256.0, "40 min de bici con 80 kg");
        let items = vec![Item { exercise: "sentadilla".into(), sets: 3, amount: 10, rest: 60 }; 2];
        let table = Slot { id: "fuerza", minutes: 20, items, ..slot("", None) };
        assert!((60.0..140.0).contains(&planned(&db, 1, &table, 80.0).unwrap()));
    }
}
