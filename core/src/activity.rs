//! Historial de actividad: cinta, bici y ejercicios, dentro o fuera del plan.

use anyhow::{Result, anyhow};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::{db, train, treadmill, walk};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS activities (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        kind TEXT NOT NULL,
        ts INTEGER NOT NULL,
        seconds INTEGER NOT NULL,
        meters REAL,
        incline REAL,
        resistance INTEGER,
        sets TEXT,
        planned INTEGER NOT NULL,
        source TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS activities_user_ts ON activities(user_id, ts);";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    /// `walk`, `run`, `bike` o el identificador de un ejercicio.
    pub kind: String,
    /// Inicio (segundos Unix).
    pub ts: i64,
    pub seconds: i64,
    pub meters: Option<f64>,
    /// Inclinación media de la cinta, en %.
    pub incline: Option<f64>,
    /// Resistencia de la bici, tal como la marca la máquina.
    pub resistance: Option<i32>,
    /// Repeticiones de cada serie.
    pub sets: Vec<i32>,
    pub planned: bool,
    /// `manual`, `treadmill` o `camera`.
    pub source: String,
    /// Ruta en la que cuentan los kilómetros.
    pub route: Option<String>,
    /// De esos metros, los andados jugando: con la cinta llevada por otro programa, que lo dice por el enlace.
    #[serde(default)]
    pub played: f64,
}

impl Activity {
    /// Metros que cuentan en la ruta: los jugados no, salvo que se quiera (`walk::all` los deja entonces a cero).
    pub fn route_meters(&self) -> f64 {
        (self.meters.unwrap_or(0.0) - self.played).max(0.0)
    }
}

pub fn add(db: &Connection, user_id: i64, a: &Activity) -> Result<i64> {
    if a.kind.trim().is_empty() {
        return Err(anyhow!("falta el tipo de actividad"));
    }
    if a.seconds < 0 || a.meters.is_some_and(|m| !m.is_finite() || m < 0.0) || a.sets.iter().any(|r| *r < 0) {
        return Err(anyhow!("el tiempo, los metros y las repeticiones no pueden ser negativos"));
    }
    let sets = a.sets.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    db.execute(
        "INSERT INTO activities (user_id, kind, ts, seconds, meters, incline, resistance, sets, planned, source, route, played)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![user_id, a.kind, a.ts, a.seconds, a.meters, a.incline, a.resistance, sets, a.planned, a.source, a.route, a.played],
    )?;
    Ok(db.last_insert_rowid())
}

/// Actividades de una persona que empiezan en `[from, to)`.
pub fn between(db: &Connection, user_id: i64, from: i64, to: i64) -> Result<Vec<Activity>> {
    let mut st = db.prepare(
        "SELECT kind, ts, seconds, meters, incline, resistance, sets, planned, source, route, played
         FROM activities WHERE user_id=?1 AND ts>=?2 AND ts<?3 ORDER BY ts, id",
    )?;
    let rows = st.query_map(params![user_id, from, to], |r| {
        let sets: String = r.get(6)?;
        Ok(Activity {
            kind: r.get(0)?,
            ts: r.get(1)?,
            seconds: r.get(2)?,
            meters: r.get(3)?,
            incline: r.get(4)?,
            resistance: r.get(5)?,
            sets: sets.split(',').filter_map(|s| s.parse().ok()).collect(),
            planned: r.get(7)?,
            source: r.get(8)?,
            route: r.get(9)?,
            played: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Una actividad guardada, con su identificador.
#[derive(Debug, Clone, Serialize)]
pub struct Saved {
    pub id: i64,
    /// Con lo que se pesaba ese día. Las de los ejercicios son una estimación, más aproximada que las del cardio.
    pub kcal: Option<f64>,
    /// De lo corrido, el paseo del mismo rato en la cinta.
    #[serde(rename = "partOf")]
    pub part_of: Option<i64>,
    /// En la cinta, cuánto fue en llano y cuánto en cuesta: de su gráfica.
    pub hills: Option<Hills>,
    #[serde(flatten)]
    pub activity: Activity,
}

/// Desde esta cuesta, en %, ya no es llano.
const FLAT: f64 = 1.0;

/// Segundos andados en llano y en cuesta, y la cuesta más suave y la más fuerte de lo que no fue llano.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Hills {
    pub flat: i64,
    pub hill: i64,
    pub low: f64,
    pub high: f64,
}

/// De los puntos de la gráfica: cada tramo cuenta con la cuesta y la velocidad de su principio; lo parado no cuenta.
pub fn hills(trace: &[[f64; 3]]) -> Option<Hills> {
    let mut h = Hills { flat: 0, hill: 0, low: f64::MAX, high: 0.0 };
    for p in trace.windows(2) {
        let (dt, [_, speed, incline]) = ((p[1][0] - p[0][0]) as i64, p[0]);
        if speed <= 0.0 || dt <= 0 {
            continue;
        }
        if incline < FLAT {
            h.flat += dt;
        } else {
            (h.hill, h.low, h.high) = (h.hill + dt, h.low.min(incline), h.high.max(incline));
        }
    }
    (h.flat + h.hill > 0).then_some(Hills { low: if h.hill > 0 { h.low } else { 0.0 }, ..h })
}

/// La gráfica de un rato en la cinta: segundos desde que empezó, km/h y cuesta. Vacía si no la tiene.
pub fn trace(db: &Connection, user_id: i64, id: i64) -> Result<Vec<[f64; 3]>> {
    let t: Option<String> = db.query_row("SELECT trace FROM activities WHERE id=?1 AND user_id=?2", params![id, user_id], |r| r.get(0)).unwrap_or(None);
    Ok(t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
}

pub fn set_trace(db: &Connection, id: i64, trace: &[[f64; 3]]) -> Result<()> {
    if !trace.is_empty() {
        db.execute("UPDATE activities SET trace=?1 WHERE id=?2", params![serde_json::to_string(trace)?, id])?;
    }
    Ok(())
}

/// Bici estática: MET del Compendio de actividades físicas (2011) según el esfuerzo. La resistencia de la bici va del 1
/// al 8: de muy suave (30-50 W) a fuerte (101-160 W). Sin apuntarla, la de en medio.
fn bike_met(resistance: Option<i32>) -> f64 {
    match resistance.unwrap_or(4) {
        ..=2 => 3.5,
        3..=4 => 4.8,
        5..=6 => 6.8,
        _ => 8.8,
    }
}

/// Un ejercicio del catálogo: MET del mismo Compendio para la gimnasia sin aparatos, suave (2,8), moderada (3,8) o fuerte
/// (hasta 8), según su dificultad. La fuerte de fuerza se queda en 5: con series cortas no se llega a más.
fn exercise_met(e: &train::Exercise) -> f64 {
    match (e.cardio, e.level) {
        (false, ..=1) => 2.8,
        (false, 2) => 3.8,
        (false, _) => 5.0,
        (true, ..=1) => 4.5,
        (true, 2) => 5.5,
        (true, _) => 8.0,
    }
}

/// Lo que gasta una actividad con el peso de entonces. `None` si no se sabe: sin peso, o sin metros.
pub fn kcal(db: &Connection, user_id: i64, a: &Activity) -> Result<Option<f64>> {
    if a.kind == "bike" && a.seconds > 0 {
        return Ok(db::weight_at(db, user_id, a.ts)?.map(|w| bike_met(a.resistance) * w * a.seconds as f64 / 3600.0));
    }
    if let Some(e) = train::exercise(&a.kind).filter(|_| a.seconds > 0) {
        return Ok(db::weight_at(db, user_id, a.ts)?.map(|w| exercise_met(e) * w * a.seconds as f64 / 3600.0));
    }
    let Some(m) = a.meters.filter(|_| walk::is_walk(a) && a.seconds > 0) else { return Ok(None) };
    let speed = m / a.seconds as f64 * 3.6;
    Ok(db::weight_at(db, user_id, a.ts)?.map(|w| treadmill::burn(w, speed, a.incline.unwrap_or(0.0), a.seconds as f64)))
}

/// Todo lo hecho, lo más reciente primero.
pub fn history(db: &Connection, user_id: i64) -> Result<Vec<Saved>> {
    let mut st = db.prepare("SELECT id, part_of, trace FROM activities WHERE user_id=?1 ORDER BY ts, id")?;
    let ids: Vec<(i64, Option<i64>, Option<String>)> = st.query_map([user_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut all: Vec<_> = ids.into_iter().zip(between(db, user_id, 0, i64::MAX)?).map(|((id, part_of, trace), activity)| {
        let hills = trace.and_then(|t| serde_json::from_str::<Vec<[f64; 3]>>(&t).ok()).and_then(|t| hills(&t));
        Ok(Saved { id, part_of, hills, kcal: kcal(db, user_id, &activity)?, activity })
    }).collect::<Result<_>>()?;
    all.reverse();
    Ok(all)
}

/// Lo corrido (`run`) es del mismo rato en la cinta que lo andado (`walk`).
pub fn join(db: &Connection, walk: i64, run: i64) -> Result<()> {
    db.execute("UPDATE activities SET part_of=?1 WHERE id=?2", params![walk, run])?;
    Ok(())
}

pub fn delete(db: &Connection, user_id: i64, id: i64) -> Result<()> {
    db.execute("DELETE FROM activities WHERE id=?1 AND user_id=?2", params![id, user_id])?;
    Ok(())
}

/// Corrige lo andado: segundos y metros. Lo jugado, en la misma proporción. El día, la ruta y lo demás se quedan.
/// En la cinta se sabe qué se corrió por la velocidad de cada momento: sigue siendo lo que era. Lo apuntado a mano, por la media.
pub fn fix_walk(db: &Connection, user_id: i64, id: i64, seconds: i64, meters: f64) -> Result<()> {
    let kmh = meters / seconds as f64 * 3.6;
    if !(1..=12 * 3600).contains(&seconds) || !(meters > 0.0 && kmh <= 25.0) {
        return Err(anyhow!("esos kilómetros no cuadran con el tiempo"));
    }
    let n = db.execute(
        "UPDATE activities SET seconds=?1, played=CASE WHEN meters>0 THEN played*?2/meters ELSE 0 END, meters=?2, kind=CASE WHEN source='treadmill' THEN kind ELSE ?3 END WHERE id=?4 AND user_id=?5 AND kind IN ('walk', 'run')",
        params![seconds, meters, if kmh >= 7.0 { "run" } else { "walk" }, id, user_id],
    )?;
    if n == 0 { Err(anyhow!("ese paseo ya no está")) } else { Ok(()) }
}

/// Corrige algo del historial: los minutos y los km (caminar, correr y bici) o las repeticiones de cada serie (un
/// ejercicio). El día y lo demás se quedan.
pub fn fix(db: &Connection, user_id: i64, id: i64, seconds: Option<i64>, meters: Option<f64>, sets: Option<Vec<i32>>) -> Result<()> {
    let (kind, old_seconds): (String, i64) = db
        .query_row("SELECT kind, seconds FROM activities WHERE id=?1 AND user_id=?2", params![id, user_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| anyhow!("eso ya no está"))?;
    if let Some(sets) = sets {
        if sets.is_empty() || sets.len() > 20 || sets.iter().any(|n| !(1..=1000).contains(n)) {
            return Err(anyhow!("revisa las series"));
        }
        db.execute("UPDATE activities SET sets=?1 WHERE id=?2 AND user_id=?3", params![sets.iter().map(i32::to_string).collect::<Vec<_>>().join(","), id, user_id])?;
        return Ok(());
    }
    let seconds = seconds.unwrap_or(old_seconds);
    if kind == "walk" || kind == "run" {
        return fix_walk(db, user_id, id, seconds, meters.ok_or_else(|| anyhow!("faltan los kilómetros"))?);
    }
    if !(1..=12 * 3600).contains(&seconds) || meters.is_some_and(|m| !(m >= 0.0 && m / seconds as f64 * 3.6 <= 60.0)) {
        return Err(anyhow!("esos kilómetros no cuadran con el tiempo"));
    }
    db.execute("UPDATE activities SET seconds=?1, meters=COALESCE(?2, meters) WHERE id=?3 AND user_id=?4", params![seconds, meters, id, user_id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Sex;

    fn bike(ts: i64) -> Activity {
        Activity { kind: "bike".into(), ts, seconds: 600, meters: Some(4200.0), incline: None, resistance: Some(6), sets: vec![], planned: false, source: "manual".into(), route: None, played: 0.0 }
    }

    #[test]
    fn what_was_run_on_the_belt_stays_run() {
        let c = crate::db::test_db();
        let run = |source: &str| add(&c, 1, &Activity { kind: "run".into(), ts: 1000, seconds: 103, meters: Some(160.0), incline: None, resistance: None, sets: vec![], planned: false, source: source.into(), route: None, played: 0.0 }).unwrap();
        let (belt, hand) = (run("treadmill"), run("manual"));
        for id in [belt, hand] {
            fix_walk(&c, 1, id, 120, 190.0).unwrap();
        }
        let kind = |id: i64| history(&c, 1).unwrap().into_iter().find(|s| s.id == id).unwrap().activity.kind;
        assert_eq!((kind(belt).as_str(), kind(hand).as_str()), ("run", "walk"));
    }

    #[test]
    fn fixes_any_activity() {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let u = db::save_user(&c, &db::UserInput { id: None, name: "A".into(), sex: Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap();
        let b = add(&c, u.id, &bike(1000)).unwrap();
        let s = add(&c, u.id, &Activity { kind: "squat".into(), meters: None, resistance: None, sets: vec![12, 12], ..bike(2000) }).unwrap();
        fix(&c, u.id, b, Some(900), Some(5000.0), None).unwrap();
        fix(&c, u.id, s, None, None, Some(vec![10, 8, 6])).unwrap();
        let l = between(&c, u.id, 0, 3000).unwrap();
        assert_eq!((l[0].kind.as_str(), l[0].seconds, l[0].meters), ("bike", 900, Some(5000.0)));
        assert_eq!(l[1].sets, [10, 8, 6]);
        assert!(fix(&c, u.id, s, None, None, Some(vec![])).is_err());
        assert!(fix(&c, u.id, b, Some(60), Some(5000.0), None).is_err());
    }

    #[test]
    fn saves_and_filters() {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let u = db::save_user(&c, &db::UserInput { id: None, name: "A".into(), sex: Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap();
        let squats = Activity { kind: "squat".into(), seconds: 180, meters: None, resistance: None, sets: vec![12, 12, 9], planned: true, ..bike(2000) };
        add(&c, u.id, &bike(1000)).unwrap();
        add(&c, u.id, &squats).unwrap();
        assert_eq!(between(&c, u.id, 0, 2000).unwrap(), vec![bike(1000)]);
        assert_eq!(between(&c, u.id, 2000, 3000).unwrap(), vec![squats]);
        let all = history(&c, u.id).unwrap();
        assert_eq!(all.iter().map(|s| s.activity.ts).collect::<Vec<_>>(), [2000, 1000]);
        delete(&c, u.id + 1, all[0].id).unwrap();
        assert_eq!(history(&c, u.id).unwrap().len(), 2, "lo de otra persona no se toca");
        let extra = add(&c, u.id, &bike(1500)).unwrap();
        delete(&c, u.id, extra).unwrap();
        assert!(history(&c, u.id).unwrap().iter().all(|s| s.activity.ts != 1500));
        let w = add(&c, u.id, &Activity { kind: "walk".into(), route: Some("alpujarra".into()), ..bike(1600) }).unwrap();
        fix_walk(&c, u.id, w, 1800, 2000.0).unwrap();
        let fixed = between(&c, u.id, 1600, 1601).unwrap().remove(0);
        assert_eq!((fixed.seconds, fixed.meters, fixed.route.as_deref(), fixed.ts), (1800, Some(2000.0), Some("alpujarra"), 1600));
        let seen = |c: &Connection| history(c, u.id).unwrap().into_iter().find(|s| s.id == w).unwrap().kcal;
        assert_eq!(seen(&c), None, "sin ningún peso no se puede saber");
        let m = db::add_measurement(&c, chrono::Local::now().timestamp(), 70.0, 0, 0, "manual").unwrap().unwrap();
        db::assign(&c, m.id, Some(u.id)).unwrap();
        assert_eq!(seen(&c).unwrap().round(), 107.0);
        let h = history(&c, u.id).unwrap();
        assert!(h.iter().all(|s| s.id == w || s.activity.kind == "bike" || s.kcal.is_none()));
        let b = h.iter().find(|s| s.activity.kind == "bike").unwrap();
        assert_eq!(b.kcal.unwrap().round(), 79.0, "10 min de bici a resistencia 6, con 70 kg");
        let p = add(&c, u.id, &Activity { kind: "sentadilla".into(), seconds: 480, meters: None, resistance: None, sets: vec![12, 12], ..bike(1700) }).unwrap();
        assert_eq!(history(&c, u.id).unwrap().iter().find(|s| s.id == p).unwrap().kcal.unwrap().round(), 35.0, "8 min de sentadillas, con 70 kg");
        delete(&c, u.id, p).unwrap();
        assert!(fix_walk(&c, u.id, w, 60, 5000.0).is_err());
        assert!(fix_walk(&c, u.id + 1, w, 1800, 2000.0).is_err(), "lo de otra persona");
        delete(&c, u.id, w).unwrap();
        assert!(add(&c, u.id, &Activity { seconds: -1, ..bike(0) }).is_err());
        assert!(add(&c, 99, &bike(0)).is_err(), "perfil inexistente");
        db::delete_user(&c, u.id).unwrap();
        assert!(between(&c, u.id, 0, 9000).unwrap().is_empty());
    }
}
