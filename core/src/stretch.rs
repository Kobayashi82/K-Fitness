//! Estiramientos: cuáles hay, cuáles tocan después de lo que se ha hecho, y las agujetas.
//!
//! Van en su propia tabla: son opcionales, así que no cuentan para la racha, los minutos de la semana ni el plan.

use std::{collections::{BTreeMap, BTreeSet}, sync::LazyLock};

use anyhow::{Result, anyhow};
use chrono::{Days, NaiveDate};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::{activity::Activity, plan, settings, train, walk};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS stretches (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        ts INTEGER NOT NULL,
        seconds INTEGER NOT NULL,
        items TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS soreness (
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        day TEXT NOT NULL,
        areas TEXT NOT NULL,
        PRIMARY KEY (user_id, day)
    );";

/// Las zonas, como en el plan. «espalda» lleva también los glúteos.
pub const AREAS: [&str; 4] = ["piernas", "brazos", "abdomen", "espalda"];
/// Lo que se aguanta cada lado, y con agujetas en esa zona.
const HOLD: i64 = 30;
const SOFT: i64 = 20;
/// Como mucho, tantos cada vez.
const MOST: usize = 6;
/// Pasado este rato ya no se proponen: el músculo está frío.
const WARM: i64 = 90 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stretch {
    pub id: String,
    pub name: String,
    pub area: String,
    pub muscle: String,
    pub floor: bool,
    /// Una vez con cada lado.
    pub sides: bool,
    #[serde(default)]
    pub gear: Option<String>,
    /// Con estas molestias (las del asistente), no.
    #[serde(default, skip_serializing)]
    pub avoid: Vec<String>,
    pub tips: Vec<String>,
}

static BOOK: LazyLock<Vec<Stretch>> = LazyLock::new(|| serde_json::from_str(include_str!("estiramientos.json")).expect("estiramientos.json no es válido"));

pub fn all() -> &'static [Stretch] {
    &BOOK
}

pub fn get(id: &str) -> Option<&'static Stretch> {
    BOOK.iter().find(|s| s.id == id)
}

/// Uno de los propuestos.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub id: String,
    /// De cada lado.
    pub seconds: i64,
    /// Hay agujetas en esa zona: sin forzar.
    pub soft: bool,
}

/// Cuánto duelen las zonas un día: 1, agujetas; 2, mucho o en una articulación.
pub type Sore = BTreeMap<String, u8>;

/// Lo que se estira después de algo, lo más importante primero.
fn after(kind: &str, incline: f64) -> Vec<&'static str> {
    match kind {
        "walk" if incline < 3.0 => vec!["est_gemelo", "est_isquios", "est_cuadriceps", "est_cadera"],
        "walk" | "run" => vec!["est_gemelo", "est_soleo", "est_isquios", "est_cuadriceps", "est_cadera"],
        "bike" => vec!["est_cuadriceps", "est_cadera", "est_rodilla_pecho", "est_isquios", "est_nino", "est_gemelo"],
        "talones" => vec!["est_gemelo", "est_soleo"],
        "boxeo" => vec!["est_hombro", "est_pecho", "est_costado"],
        _ => match train::exercise(kind).map(|e| e.area.as_str()) {
            Some("Piernas") => vec!["est_cuadriceps", "est_isquios", "est_gemelo", "est_cadera"],
            Some("Brazos y pecho") => vec!["est_pecho", "est_triceps", "est_hombro"],
            Some("Abdomen") => vec!["est_cobra", "est_costado"],
            Some("Glúteos y espalda") => vec!["est_rodilla_pecho", "est_nino", "est_gato"],
            _ => vec![],
        },
    }
}

/// Los que tocan después de `done` (qué y con cuánta cuesta). Sin nada hecho, uno de cada sitio. Se reparten: el primero de
/// cada cosa hecha, luego el segundo… Primero los de pie y luego los de suelo.
pub fn propose(done: &[(String, f64)], avoid: &[String], sore: &Sore) -> Vec<Step> {
    let mut lists: Vec<Vec<&str>> = done.iter().map(|(k, i)| after(k, *i)).filter(|l| !l.is_empty()).collect();
    if lists.is_empty() {
        lists = ["est_gemelo", "est_isquios", "est_pecho", "est_costado", "est_rodilla_pecho", "est_nino"].map(|s| vec![s]).into();
    }
    // Varios ejercicios de la misma zona cuentan como uno.
    let mut seen = BTreeSet::new();
    lists.retain(|l| seen.insert(l.clone()));
    let mut out: Vec<&Stretch> = vec![];
    for k in 0..lists.iter().map(Vec::len).max().unwrap_or(0) {
        for s in lists.iter().filter_map(|l| get(l.get(k)?)) {
            let banned = s.avoid.iter().any(|a| avoid.contains(a)) || (s.floor && avoid.iter().any(|a| a == "suelo")) || sore.get(&s.area).is_some_and(|n| *n >= 2);
            if !banned && out.len() < MOST && !out.iter().any(|x| x.id == s.id) {
                out.push(s);
            }
        }
    }
    out.sort_by_key(|s| (s.floor, BOOK.iter().position(|b| b.id == s.id)));
    out.into_iter()
        .map(|s| {
            let soft = sore.contains_key(&s.area);
            Step { id: s.id.clone(), seconds: if soft { SOFT } else { HOLD }, soft }
        })
        .collect()
}

/// Segundos de una tanda, con lo que se tarda en colocarse.
pub fn lasts(steps: &[Step]) -> i64 {
    steps.iter().filter_map(|s| Some(if get(&s.id)?.sides { 2 * s.seconds + 14 } else { s.seconds + 8 })).sum()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Done {
    pub id: i64,
    pub ts: i64,
    pub seconds: i64,
    /// Cada uno y los segundos aguantados, contando los dos lados.
    pub items: Vec<(String, i64)>,
}

/// Guarda una tanda que acaba de terminar.
pub fn add(db: &Connection, user: i64, ts: i64, seconds: i64, items: &[(String, i64)]) -> Result<i64> {
    if items.is_empty() || items.len() > 40 || !(1..=2 * 3600).contains(&seconds) || items.iter().any(|(id, s)| get(id).is_none() || !(1..=1200).contains(s)) {
        return Err(anyhow!("revisa los estiramientos"));
    }
    db.execute("INSERT INTO stretches (user_id, ts, seconds, items) VALUES (?1, ?2, ?3, ?4)", params![user, ts, seconds, serde_json::to_string(items)?])?;
    Ok(db.last_insert_rowid())
}

pub fn delete(db: &Connection, user: i64, id: i64) -> Result<()> {
    db.execute("DELETE FROM stretches WHERE id=?1 AND user_id=?2", params![id, user])?;
    Ok(())
}

/// Todas, por orden de fecha.
pub fn history(db: &Connection, user: i64) -> Result<Vec<Done>> {
    let mut st = db.prepare("SELECT id, ts, seconds, items FROM stretches WHERE user_id=?1 ORDER BY ts, id")?;
    let rows = st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)))?;
    rows.map(|r| {
        let (id, ts, seconds, items) = r?;
        Ok(Done { id, ts, seconds, items: serde_json::from_str(&items)? })
    })
    .collect()
}

// ---------- Después del ejercicio ----------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Offer {
    pub steps: Vec<Step>,
    pub minutes: i64,
    /// Cuándo acabó lo último: si no se quiere, ese ya no se vuelve a ofrecer.
    pub since: i64,
}

fn no_key(user: i64) -> String {
    format!("stretch-no:{user}")
}

/// Si se ha hecho ejercicio hace poco y aún no se ha estirado, con qué. `now`, en segundos Unix.
pub fn offer(db: &Connection, user: i64, now: i64) -> Result<Option<Offer>> {
    let today = walk::day(now);
    let end = |a: &Activity| a.ts + a.seconds;
    let recent: Vec<_> = walk::all(db, user)?.into_iter().filter(|a| walk::day(a.ts) == today && end(a) > now - WARM).collect();
    let Some(since) = recent.iter().map(end).max() else { return Ok(None) };
    let no = settings::text(db, &no_key(user)).and_then(|t| t.parse::<i64>().ok());
    // Con menos de cinco minutos no hay nada que estirar.
    if recent.iter().map(|a| a.seconds).sum::<i64>() < 300 || history(db, user)?.last().is_some_and(|s| s.ts + s.seconds >= since) || no.is_some_and(|t| t >= since) {
        return Ok(None);
    }
    let done: Vec<_> = recent.iter().map(|a| (a.kind.clone(), a.incline.unwrap_or(0.0))).collect();
    let steps = for_user(db, user, &done, today)?;
    Ok((!steps.is_empty()).then(|| Offer { minutes: (lasts(&steps) + 30) / 60, steps, since }))
}

pub fn refuse(db: &Connection, user: i64, since: i64) -> Result<()> {
    settings::set_text(db, &no_key(user), &since.to_string())
}

/// Los propuestos, con sus molestias y sus agujetas de hoy.
pub fn for_user(db: &Connection, user: i64, done: &[(String, f64)], today: NaiveDate) -> Result<Vec<Step>> {
    let mut avoid = plan::fitness(db, user).map(|f| f.avoid).unwrap_or_default();
    let mut sore = sore(db, user, today)?;
    // Lo que tenga lesionado manda sobre las agujetas.
    let (more, hurt) = crate::injury::hurt(db, user, today)?.stretching();
    avoid.extend(more);
    for (a, n) in hurt {
        let s = sore.entry(a).or_default();
        *s = (*s).max(n);
    }
    Ok(propose(done, &avoid, &sore))
}

// ---------- Agujetas ----------

/// Cada día que se ha contestado, con lo que dolía (nada, si está vacío).
pub fn soreness(db: &Connection, user: i64) -> Result<BTreeMap<String, Sore>> {
    let mut st = db.prepare("SELECT day, areas FROM soreness WHERE user_id=?1")?;
    let rows = st.query_map([user], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    rows.map(|r| {
        let (d, a) = r?;
        Ok((d, serde_json::from_str(&a)?))
    })
    .collect()
}

pub fn sore(db: &Connection, user: i64, day: NaiveDate) -> Result<Sore> {
    Ok(soreness(db, user)?.remove(&day.to_string()).unwrap_or_default())
}

pub fn set_sore(db: &Connection, user: i64, day: NaiveDate, areas: &Sore) -> Result<()> {
    if areas.iter().any(|(a, n)| !AREAS.contains(&a.as_str()) || !(1..=2).contains(n)) {
        return Err(anyhow!("esa zona no se conoce"));
    }
    db.execute(
        "INSERT INTO soreness (user_id, day, areas) VALUES (?1, ?2, ?3) ON CONFLICT(user_id, day) DO UPDATE SET areas=?3",
        params![user, day.to_string(), serde_json::to_string(areas)?],
    )?;
    Ok(())
}

/// ¿Cansa como para dejar agujetas? La tabla, correr, la bici y los paseos largos o con cuesta.
fn hard(a: &Activity) -> bool {
    match a.kind.as_str() {
        "walk" => a.seconds >= 45 * 60 || (a.seconds >= 20 * 60 && a.incline.unwrap_or(0.0) >= 4.0),
        "run" => a.seconds >= 5 * 60,
        "bike" => a.seconds >= 20 * 60,
        _ => !a.sets.is_empty(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asks {
    /// Hay que preguntarlo: ayer o anteayer hubo un esfuerzo y hoy no se ha contestado.
    pub ask: bool,
    /// Lo contestado hoy; `None`, nada aún.
    pub today: Option<Sore>,
}

pub fn asks(db: &Connection, user: i64, today: NaiveDate) -> Result<Asks> {
    let said = soreness(db, user)?.remove(&today.to_string());
    let from = today - Days::new(2);
    let ask = said.is_none() && walk::all(db, user)?.iter().any(|a| (from..today).contains(&walk::day(a.ts)) && hard(a));
    Ok(Asks { ask, today: said })
}

// ---------- Estadísticas ----------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    pub times: usize,
    pub days: usize,
    pub seconds: i64,
    /// Lo mismo, del periodo anterior; `None` si no se estiró.
    pub before: Option<(usize, usize, i64)>,
    /// Segundos aguantados en cada zona.
    pub areas: Vec<(&'static str, i64)>,
    /// El que más se hace, y cuántas veces.
    pub top: Option<(String, usize)>,
}

/// De los últimos `days` días, o de siempre con 0. `None` si nunca se ha estirado.
pub fn stats(db: &Connection, user: i64, today: NaiveDate, days: u64) -> Result<Option<Stats>> {
    let l = history(db, user)?;
    if l.is_empty() {
        return Ok(None);
    }
    let sum = |l: &[&Done]| (l.len(), l.iter().map(|d| walk::day(d.ts)).collect::<BTreeSet<_>>().len(), l.iter().map(|d| d.seconds).sum::<i64>());
    let from = if days == 0 { NaiveDate::MIN } else { today - Days::new(days - 1) };
    let now: Vec<_> = l.iter().filter(|d| walk::day(d.ts) >= from).collect();
    let before: Vec<_> = if days == 0 { vec![] } else { l.iter().filter(|d| (from - Days::new(days)..from).contains(&walk::day(d.ts))).collect() };
    let mut areas: BTreeMap<&str, i64> = BTreeMap::new();
    let mut times: BTreeMap<&str, usize> = BTreeMap::new();
    for (id, s) in now.iter().flat_map(|d| &d.items) {
        *times.entry(id).or_default() += 1;
        if let Some(x) = get(id) {
            *areas.entry(&x.area).or_default() += s;
        }
    }
    let (n, d, s) = sum(&now);
    Ok(Some(Stats {
        times: n,
        days: d,
        seconds: s,
        before: (!before.is_empty()).then(|| sum(&before)),
        areas: AREAS.map(|a| (a, areas.get(a).copied().unwrap_or(0))).into(),
        top: times.into_iter().max_by_key(|x| x.1).and_then(|(id, n)| Some((get(id)?.name.clone(), n))),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{activity, db::test_db};

    fn ids(done: &[(&str, f64)], avoid: &[&str], sore: &[(&str, u8)]) -> Vec<String> {
        let done: Vec<_> = done.iter().map(|(k, i)| (k.to_string(), *i)).collect();
        let avoid: Vec<_> = avoid.iter().map(|a| a.to_string()).collect();
        propose(&done, &avoid, &sore.iter().map(|(a, n)| (a.to_string(), *n)).collect()).into_iter().map(|s| s.id).collect()
    }

    fn act(kind: &str, ts: i64, seconds: i64, sets: Vec<i32>) -> Activity {
        Activity { kind: kind.into(), ts, seconds, meters: Some(1000.0).filter(|_| sets.is_empty()), incline: None, resistance: None, sets, planned: false, source: "manual".into(), route: None, played: 0.0 }
    }

    #[test]
    fn the_book_is_complete() {
        assert_eq!(all().len(), 14);
        for s in all() {
            assert!(AREAS.contains(&s.area.as_str()) && s.tips.len() == 3, "{}", s.id);
            assert!(s.avoid.iter().all(|a| ["rodillas", "hombros", "espalda"].contains(&a.as_str())), "{}", s.id);
        }
        // Después de cualquier ejercicio hay algo que estirar, y existe.
        for k in train::exercises().iter().map(|e| e.id.as_str()).chain(["walk", "run", "bike"]) {
            for i in [0.0, 8.0] {
                assert!(!after(k, i).is_empty() && after(k, i).iter().all(|id| get(id).is_some()), "{k}");
            }
        }
    }

    #[test]
    fn they_fit_what_was_done() {
        assert_eq!(ids(&[("walk", 0.0)], &[], &[]), ["est_gemelo", "est_cuadriceps", "est_isquios", "est_cadera"]);
        assert!(ids(&[("walk", 8.0)], &[], &[]).contains(&"est_soleo".to_string()), "con cuesta, más gemelo");
        let table = ids(&[("sentadilla", 0.0), ("flexion", 0.0), ("plancha", 0.0), ("puente", 0.0)], &[], &[]);
        assert_eq!(table.len(), MOST);
        for a in AREAS {
            assert!(table.iter().any(|s| get(s).unwrap().area == a), "{a}");
        }
        assert!(table.iter().map(|s| get(s).unwrap().floor).is_sorted(), "primero los de pie");
        assert!(ids(&[("sentadilla", 0.0), ("puente", 0.0)], &["suelo", "rodillas"], &[]).iter().all(|s| !get(s).unwrap().floor && s != "est_cuadriceps"));
        assert!((4..=6).contains(&ids(&[], &[], &[]).len()));
    }

    #[test]
    fn sore_areas_are_softer_or_left_alone() {
        let s = propose(&[("run".into(), 0.0), ("flexion".into(), 0.0)], &[], &[("piernas".to_string(), 1)].into());
        assert!(s.iter().all(|x| (get(&x.id).unwrap().area == "piernas") == x.soft && x.seconds == if x.soft { SOFT } else { HOLD }));
        assert!(ids(&[("run", 0.0), ("flexion", 0.0)], &[], &[("piernas", 2)]).iter().all(|x| get(x).unwrap().area == "brazos"));
    }

    #[test]
    fn offered_after_exercise_and_only_once() {
        let db = test_db();
        let t = 1_797_200_000;
        assert_eq!(offer(&db, 1, t).unwrap(), None);
        activity::add(&db, 1, &act("walk", t - 2000, 1800, vec![])).unwrap();
        let o = offer(&db, 1, t).unwrap().unwrap();
        assert!(o.steps.len() >= 4 && (3..=8).contains(&o.minutes), "{o:?}");
        assert_eq!(offer(&db, 1, t + 3 * 3600).unwrap(), None, "ya frío, no");
        refuse(&db, 1, o.since).unwrap();
        assert_eq!(offer(&db, 1, t).unwrap(), None);
        activity::add(&db, 1, &act("sentadilla", t, 400, vec![10, 10])).unwrap();
        assert!(offer(&db, 1, t + 500).unwrap().is_some(), "otro ejercicio, otra vez");
        add(&db, 1, t + 450, 240, &[("est_gemelo".into(), 60), ("est_gato".into(), 30)]).unwrap();
        assert_eq!(offer(&db, 1, t + 800).unwrap(), None, "ya estirado");
        let s = stats(&db, 1, walk::day(t), 30).unwrap().unwrap();
        assert_eq!((s.times, s.days, s.seconds, s.areas[0], s.areas[3]), (1, 1, 240, ("piernas", 60), ("espalda", 30)));
        assert!(add(&db, 1, t, 10, &[("no-existe".into(), 5)]).is_err() && add(&db, 1, t, 10, &[]).is_err());
        let id = history(&db, 1).unwrap()[0].id;
        delete(&db, 1, id).unwrap();
        assert_eq!(stats(&db, 1, walk::day(t), 30).unwrap(), None);
    }

    #[test]
    fn it_asks_the_day_after() {
        let db = test_db();
        let t = 1_797_200_000;
        let today = walk::day(t);
        activity::add(&db, 1, &act("walk", t - 86_400, 900, vec![])).unwrap();
        assert!(!asks(&db, 1, today).unwrap().ask, "un paseo corto no deja agujetas");
        activity::add(&db, 1, &act("sentadilla", t - 86_400, 400, vec![10, 10])).unwrap();
        assert!(asks(&db, 1, today).unwrap().ask);
        set_sore(&db, 1, today, &Sore::new()).unwrap();
        assert_eq!(asks(&db, 1, today).unwrap(), Asks { ask: false, today: Some(Sore::new()) });
        assert!(set_sore(&db, 1, today, &[("orejas".to_string(), 1)].into()).is_err());
    }
}
