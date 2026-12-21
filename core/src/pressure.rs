//! Tensión arterial: tomas, media y cuándo toca medirse.
//!
//! Pauta: una semana inicial, mañana y noche, con dos tomas seguidas cada vez (la ESH recomienda de 3 a 7
//! días). Después, una mañana a la semana. Orienta, no diagnostica.

use anyhow::{Result, anyhow};
use chrono::{Local, NaiveDate, TimeZone};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS pressure (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        ts INTEGER NOT NULL,
        systolic INTEGER NOT NULL,
        diastolic INTEGER NOT NULL,
        pulse INTEGER
    );
    CREATE INDEX IF NOT EXISTS pressure_user_ts ON pressure(user_id, ts);";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub ts: i64,
    pub systolic: i32,
    pub diastolic: i32,
    pub pulse: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Moment {
    Morning,
    Evening,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Normal,
    /// Entre 130/80 y 135/85.
    Borderline,
    /// 135/85 o más de media en casa: conviene consultarlo.
    High,
}

pub const INITIAL_DAYS: i64 = 7;
pub const READINGS_EACH_TIME: usize = 2;

fn check(r: &Reading) -> Result<()> {
    if !(60..=280).contains(&r.systolic) || !(30..=180).contains(&r.diastolic) || r.diastolic >= r.systolic {
        return Err(anyhow!("esa tensión no parece correcta: revisa la alta y la baja"));
    }
    if r.pulse.is_some_and(|p| !(25..=240).contains(&p)) {
        return Err(anyhow!("ese pulso no parece correcto"));
    }
    Ok(())
}

/// Corregir una toma mal apuntada: la de esa hora (`r.ts`), con otros valores.
pub fn fix(db: &Connection, user_id: i64, r: &Reading) -> Result<()> {
    check(r)?;
    db.execute("UPDATE pressure SET systolic=?3, diastolic=?4, pulse=?5 WHERE user_id=?1 AND ts=?2", params![user_id, r.ts, r.systolic, r.diastolic, r.pulse])?;
    Ok(())
}

pub fn add(db: &Connection, user_id: i64, r: &Reading) -> Result<()> {
    check(r)?;
    db.execute(
        "INSERT INTO pressure (user_id, ts, systolic, diastolic, pulse) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![user_id, r.ts, r.systolic, r.diastolic, r.pulse],
    )?;
    Ok(())
}

pub fn all(db: &Connection, user_id: i64) -> Result<Vec<Reading>> {
    let mut st = db.prepare("SELECT ts, systolic, diastolic, pulse FROM pressure WHERE user_id=?1 ORDER BY ts, id")?;
    let rows = st.query_map([user_id], |r| Ok(Reading { ts: r.get(0)?, systolic: r.get(1)?, diastolic: r.get(2)?, pulse: r.get(3)? }))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn delete(db: &Connection, user_id: i64, ts: i64) -> Result<()> {
    db.execute("DELETE FROM pressure WHERE user_id=?1 AND ts=?2", params![user_id, ts])?;
    Ok(())
}

/// Tomas seguidas, a menos de esto una de otra, son una misma vez: se enseñan como una, con su media.
pub const SAME_TIME: i64 = 15 * 60;

/// Una vez que se toma la tensión: la media de sus tomas seguidas (la guía pide dos, con un minuto entre ellas).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Session {
    /// La hora de la primera.
    pub ts: i64,
    pub systolic: i32,
    pub diastolic: i32,
    pub pulse: Option<i32>,
    pub readings: Vec<Reading>,
}

/// Junta las tomas seguidas. `readings`, por orden de fecha.
pub fn sessions(readings: &[Reading]) -> Vec<Session> {
    let mut groups: Vec<Vec<Reading>> = Vec::new();
    for r in readings {
        match groups.last_mut() {
            Some(g) if r.ts - g.last().expect("nunca vacío").ts < SAME_TIME => g.push(*r),
            _ => groups.push(vec![*r]),
        }
    }
    let avg = |v: &[i32]| (!v.is_empty()).then(|| (v.iter().map(|&x| x as f64).sum::<f64>() / v.len() as f64).round() as i32);
    groups
        .into_iter()
        .map(|g| Session {
            ts: g[0].ts,
            systolic: avg(&g.iter().map(|r| r.systolic).collect::<Vec<_>>()).expect("nunca vacío"),
            diastolic: avg(&g.iter().map(|r| r.diastolic).collect::<Vec<_>>()).expect("nunca vacío"),
            pulse: avg(&g.iter().filter_map(|r| r.pulse).collect::<Vec<_>>()),
            readings: g,
        })
        .collect()
}

/// Día y momento (hora local) de una toma. Hasta las 14:00 es la de la mañana.
pub fn slot(ts: i64) -> (NaiveDate, Moment) {
    let t = Local.timestamp_opt(ts, 0).earliest().expect("fecha no válida").naive_local();
    // La de madrugada es la de la noche del día anterior.
    (crate::walk::day_of(t), if crate::walk::minute_of(t) < 14 * 60 { Moment::Morning } else { Moment::Evening })
}

/// ¿Cuántas tomas faltan ahora? `readings`, por orden de fecha.
pub fn due(readings: &[Reading], now: i64) -> usize {
    let (today, moment) = slot(now);
    let done = readings.iter().filter(|r| slot(r.ts) == (today, moment)).count();
    let missing = READINGS_EACH_TIME.saturating_sub(done);
    let Some(first) = readings.first().map(|r| slot(r.ts).0) else { return missing };
    if (today - first).num_days() < INITIAL_DAYS {
        return missing;
    }
    if moment == Moment::Evening {
        return 0;
    }
    match readings.iter().rev().map(|r| slot(r.ts).0).find(|d| *d < today) {
        Some(d) if (today - d).num_days() < 7 => 0,
        _ => missing,
    }
}

/// Media, sin el primer día si hay al menos tres (los primeros valores suelen salir más altos).
pub fn mean(readings: &[Reading]) -> Option<(i32, i32)> {
    let first = slot(readings.first()?.ts).0;
    let mut days: Vec<_> = readings.iter().map(|r| slot(r.ts).0).collect();
    days.dedup();
    let used: Vec<_> = readings.iter().filter(|r| days.len() < 3 || slot(r.ts).0 != first).collect();
    let avg = |f: fn(&Reading) -> i32| (used.iter().map(|r| f(r) as f64).sum::<f64>() / used.len() as f64).round() as i32;
    Some((avg(|r| r.systolic), avg(|r| r.diastolic)))
}

pub fn level((systolic, diastolic): (i32, i32)) -> Level {
    if systolic >= 135 || diastolic >= 85 {
        Level::High
    } else if systolic >= 130 || diastolic >= 80 {
        Level::Borderline
    } else {
        Level::Normal
    }
}

/// Con 180/110 o más en reposo, ese día no se propone ejercicio.
pub fn rest_today((systolic, diastolic): (i32, i32)) -> bool {
    systolic >= 180 || diastolic >= 110
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{body::Sex, db};

    /// Día `d` contado desde el 1 de marzo de 2027, a la hora `h`.
    fn at(d: u32, h: u32) -> i64 {
        Local.with_ymd_and_hms(2027, 3, 1 + d, h, 0, 0).unwrap().timestamp()
    }

    fn r(ts: i64, systolic: i32, diastolic: i32) -> Reading {
        Reading { ts, systolic, diastolic, pulse: None }
    }

    #[test]
    fn first_week_then_weekly() {
        assert_eq!(due(&[], at(0, 8)), 2);
        let mut v = vec![r(at(0, 8), 120, 75)];
        assert_eq!(due(&v, at(0, 8) + 60), 1, "falta la segunda toma");
        v.push(r(at(0, 8) + 60, 120, 75));
        assert_eq!(due(&v, at(0, 9)), 0);
        assert_eq!(due(&v, at(0, 21)), 2);
        assert_eq!(due(&v, at(6, 21)), 2);
        v.extend([r(at(6, 21), 120, 75), r(at(6, 21) + 60, 120, 75)]);
        assert_eq!(due(&v, at(8, 8)), 0);
        assert_eq!(due(&v, at(13, 8)), 2);
        assert_eq!(due(&v, at(13, 21)), 0, "después de la primera semana, solo por la mañana");
        v.push(r(at(13, 8), 120, 75));
        assert_eq!(due(&v, at(13, 8) + 60), 1);
    }

    #[test]
    fn mean_drops_first_day() {
        assert_eq!(mean(&[]), None);
        assert_eq!(mean(&[r(at(0, 8), 150, 95), r(at(1, 8), 130, 85)]), Some((140, 90)));
        assert_eq!(mean(&[r(at(0, 8), 160, 99), r(at(1, 8), 120, 80), r(at(2, 8), 124, 78)]), Some((122, 79)));
    }

    #[test]
    fn readings_close_together_are_one_time() {
        let p = |ts, s, d, pulse| Reading { ts, systolic: s, diastolic: d, pulse };
        let v = [p(at(0, 8), 155, 40, Some(80)), p(at(0, 8) + 70, 150, 35, None), p(at(0, 8) + 400, 152, 39, Some(83)), p(at(0, 21), 120, 75, None)];
        let s = sessions(&v);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].ts, s[0].systolic, s[0].diastolic, s[0].pulse, s[0].readings.len()), (at(0, 8), 152, 38, Some(82), 3));
        assert_eq!((s[1].systolic, s[1].diastolic, s[1].pulse, s[1].readings.len()), (120, 75, None, 1));
        assert!(sessions(&[]).is_empty());
    }

    #[test]
    fn levels() {
        assert_eq!(level((129, 79)), Level::Normal);
        assert_eq!(level((128, 80)), Level::Borderline);
        assert_eq!(level((135, 70)), Level::High);
        assert!(!rest_today((179, 109)));
        assert!(rest_today((150, 110)));
    }

    #[test]
    fn saves_and_rejects_typos() {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let u = db::save_user(&c, &db::UserInput { id: None, name: "A".into(), sex: Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap();
        let ok = Reading { pulse: Some(62), ..r(at(0, 8), 121, 77) };
        add(&c, u.id, &ok).unwrap();
        assert!(add(&c, u.id, &r(at(0, 8), 77, 121)).is_err(), "alta y baja cambiadas");
        assert!(add(&c, u.id, &r(at(0, 8), 12, 8)).is_err(), "en centímetros");
        assert_eq!(all(&c, u.id).unwrap(), vec![ok]);
        delete(&c, u.id, ok.ts).unwrap();
        assert!(all(&c, u.id).unwrap().is_empty());
    }
}
