//! Cintura, con cinta métrica: una vez a la semana, a la altura del ombligo.
//!
//! Dice más que el peso de la grasa de la tripa, que es la que más cuenta para la salud, y suele seguir bajando
//! cuando la báscula se para. Referencias: cintura entre altura por debajo de 0,5 (NICE, 2022); y en centímetros, la
//! OMS para adultos europeos (94 y 102 en hombres, 80 y 88 en mujeres). Orienta, no diagnostica.

use anyhow::{Result, anyhow};
use chrono::NaiveDate;
use rusqlite::{Connection, params};
use serde::Serialize;

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS waist (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        ts INTEGER NOT NULL,
        cm REAL NOT NULL
    );
    CREATE INDEX IF NOT EXISTS waist_user_ts ON waist(user_id, ts);";

/// Cada cuántos días toca medirla.
pub const EVERY_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Waist {
    pub id: i64,
    pub ts: i64,
    pub cm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// Cintura menos de la mitad de la altura.
    Normal,
    /// De 0,5 a 0,6.
    Borderline,
    /// 0,6 o más.
    High,
}

pub fn add(db: &Connection, user_id: i64, ts: i64, cm: f64) -> Result<()> {
    if !(40.0..=200.0).contains(&cm) {
        return Err(anyhow!("esa cintura no parece correcta: van en centímetros"));
    }
    db.execute("INSERT INTO waist (user_id, ts, cm) VALUES (?1, ?2, ?3)", params![user_id, ts, (cm * 10.0).round() / 10.0])?;
    Ok(())
}

/// Por orden de fecha.
pub fn all(db: &Connection, user_id: i64) -> Result<Vec<Waist>> {
    let mut st = db.prepare("SELECT id, ts, cm FROM waist WHERE user_id=?1 ORDER BY ts, id")?;
    let rows = st.query_map([user_id], |r| Ok(Waist { id: r.get(0)?, ts: r.get(1)?, cm: r.get(2)? }))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Corregir una medida mal apuntada: el mismo día y hora, otros centímetros.
pub fn fix(db: &Connection, user_id: i64, id: i64, cm: f64) -> Result<()> {
    if !(40.0..=200.0).contains(&cm) {
        return Err(anyhow!("esa cintura no parece correcta: van en centímetros"));
    }
    db.execute("UPDATE waist SET cm=?3 WHERE user_id=?1 AND id=?2", params![user_id, id, (cm * 10.0).round() / 10.0])?;
    Ok(())
}

pub fn delete(db: &Connection, user_id: i64, id: i64) -> Result<()> {
    db.execute("DELETE FROM waist WHERE user_id=?1 AND id=?2", params![user_id, id])?;
    Ok(())
}

fn day(ts: i64) -> NaiveDate {
    crate::walk::day(ts)
}

/// ¿Toca medirla hoy? Si no hay ninguna, o la última es de hace una semana o más.
pub fn due(list: &[Waist], today: NaiveDate) -> bool {
    list.last().is_none_or(|w| (today - day(w.ts)).num_days() >= EVERY_DAYS)
}

/// Cintura entre altura.
pub fn ratio(cm: f64, height_cm: f64) -> f64 {
    cm / height_cm
}

pub fn level(ratio: f64) -> Level {
    if ratio >= 0.6 {
        Level::High
    } else if ratio >= 0.5 {
        Level::Borderline
    } else {
        Level::Normal
    }
}

/// Los dos límites de la OMS, en centímetros: desde el primero el riesgo sube; desde el segundo, sube mucho.
pub fn limits(male: bool) -> (f64, f64) {
    if male { (94.0, 102.0) } else { (80.0, 88.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};
    use crate::db;

    fn at(d: u32) -> i64 {
        Local.with_ymd_and_hms(2027, 3, 1 + d, 9, 0, 0).unwrap().timestamp()
    }

    #[test]
    fn once_a_week() {
        let w = |d| Waist { id: 1, ts: at(d), cm: 90.0 };
        assert!(due(&[], day(at(0))));
        assert!(!due(&[w(0)], day(at(0))));
        assert!(!due(&[w(0)], day(at(6))));
        assert!(due(&[w(0)], day(at(7))));
    }

    #[test]
    fn levels() {
        assert_eq!(level(ratio(82.9, 166.0)), Level::Normal);
        assert_eq!(level(ratio(83.0, 166.0)), Level::Borderline);
        assert_eq!(level(ratio(100.0, 166.0)), Level::High);
        assert_eq!(limits(true), (94.0, 102.0));
    }

    #[test]
    fn saves_and_rejects_typos() {
        let c = db::test_db();
        add(&c, 1, at(0), 91.04).unwrap();
        assert!(add(&c, 1, at(1), 9.1).is_err(), "en decímetros");
        assert!(add(&c, 1, at(1), 910.0).is_err(), "en milímetros");
        let l = all(&c, 1).unwrap();
        assert_eq!(l.iter().map(|w| w.cm).collect::<Vec<_>>(), [91.0]);
        delete(&c, 1, l[0].id).unwrap();
        assert!(all(&c, 1).unwrap().is_empty());
    }
}
