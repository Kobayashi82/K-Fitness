//! «Estoy de viaje»: el despertador calla y la racha se congela.
//!
//! El día de salida se puede usar el PC. Desde el siguiente, usarlo con las manos (o la cinta, o la báscula) es haber
//! vuelto, y el viaje acaba ese día. Solo vale con un día entero fuera, entre el de salida y el de vuelta: si no, sus días
//! cuentan como cualquier otro. Nada de esto se apunta en la agenda: se mira al leerla, así que anularlo lo deshace todo.

use anyhow::{Result, anyhow};
use chrono::{Days, NaiveDate};
use rusqlite::{Connection, params};
use serde::Serialize;

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS trips (
        id INTEGER PRIMARY KEY,
        start TEXT NOT NULL,
        until TEXT,
        ended TEXT
    );";

/// Del día de salida al de vuelta, como poco: así hay un día entero fuera.
const SHORTEST: i64 = 2;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trip {
    #[serde(skip)]
    id: i64,
    /// Día de salida.
    pub from: NaiveDate,
    /// Día de vuelta previsto; sin él, hasta que vuelva.
    pub until: Option<NaiveDate>,
    /// Día en que se supo que había vuelto.
    pub ended: Option<NaiveDate>,
}

impl Trip {
    /// El último día, si ya se sabe.
    fn end(&self) -> Option<NaiveDate> {
        self.ended.or(self.until)
    }

    /// ¿Ha sido un viaje de verdad? Mientras dura, sí.
    pub fn counts(&self) -> bool {
        self.end().is_none_or(|e| (e - self.from).num_days() >= SHORTEST)
    }

    fn has(&self, day: NaiveDate) -> bool {
        day >= self.from && self.end().is_none_or(|e| day <= e)
    }

    /// Días en que no ha fallado a nada: ni suman ni rompen la racha.
    pub fn covers(&self, day: NaiveDate) -> bool {
        self.counts() && self.has(day)
    }

    /// Días en que no tiene que sonar el despertador: el de salida aún duerme en casa.
    pub fn silent(&self, day: NaiveDate) -> bool {
        self.has(day) && day > self.from
    }

    fn open(&self, today: NaiveDate) -> bool {
        self.ended.is_none() && self.until.is_none_or(|u| u >= today)
    }
}

pub fn all(db: &Connection) -> Result<Vec<Trip>> {
    let mut st = db.prepare("SELECT id, start, until, ended FROM trips ORDER BY start, id")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?)))?;
    let day = |s: Option<String>| s.map(|s| s.parse::<NaiveDate>()).transpose();
    rows.map(|r| {
        let (id, from, until, ended) = r?;
        Ok(Trip { id, from: from.parse()?, until: day(until)?, ended: day(ended)? })
    })
    .collect()
}

/// El viaje en curso, o el que viene.
pub fn now(db: &Connection, today: NaiveDate) -> Result<Option<Trip>> {
    Ok(all(db)?.into_iter().find(|t| t.open(today)))
}

/// ¿Está de viaje `day`?
pub fn away(db: &Connection, day: NaiveDate) -> Result<bool> {
    Ok(all(db)?.iter().any(|t| t.covers(day)))
}

/// El último que se quedó en nada por haber vuelto enseguida, si fue hace poco: para decirlo.
pub fn void(db: &Connection, today: NaiveDate) -> Result<Option<Trip>> {
    Ok(all(db)?.into_iter().next_back().filter(|t| !t.counts() && t.ended.is_some_and(|e| (today - e).num_days() < 7)))
}

/// Pone el viaje, o cambia las fechas del que hay. Lo ya pasado no se puede declarar viaje.
pub fn set(db: &Connection, today: NaiveDate, from: NaiveDate, until: Option<NaiveDate>) -> Result<()> {
    let old = now(db, today)?;
    let started = old.as_ref().filter(|t| t.from < today);
    if started.map_or(from < today, |t| t.from != from) {
        return Err(anyhow!(if started.is_some() { "el viaje ya ha empezado: solo se puede cambiar la vuelta" } else { "el día de salida no puede haber pasado" }));
    }
    if until.is_some_and(|u| (u - from).num_days() < SHORTEST) {
        return Err(anyhow!("tiene que haber al menos un día entero fuera, entre el de salida y el de vuelta"));
    }
    if until.is_some_and(|u| u < today) {
        return Err(anyhow!("el día de vuelta no puede haber pasado"));
    }
    let until = until.map(|u| u.to_string());
    match old {
        Some(t) => db.execute("UPDATE trips SET start=?2, until=?3 WHERE id=?1", params![t.id, from.to_string(), until])?,
        None => db.execute("INSERT INTO trips (start, until) VALUES (?1, ?2)", params![from.to_string(), until])?,
    };
    Ok(())
}

/// «Ya he vuelto». Si aún no había salido, o es el mismo día, se quita sin dejar rastro.
pub fn stop(db: &Connection, today: NaiveDate) -> Result<()> {
    let Some(t) = now(db, today)? else { return Ok(()) };
    if t.from >= today {
        db.execute("DELETE FROM trips WHERE id=?1", [t.id])?;
    } else {
        db.execute("UPDATE trips SET ended=?2 WHERE id=?1", params![t.id, today.to_string()])?;
    }
    Ok(())
}

/// Hay alguien en casa usando las cosas: si ya había pasado el día de salida, es que ha vuelto. Dice si lo ha terminado.
pub fn seen_home(db: &Connection, today: NaiveDate) -> Result<bool> {
    match now(db, today)? {
        Some(t) if t.from < today => stop(db, today).map(|()| true),
        _ => Ok(false),
    }
}

/// Los lunes de las semanas con algún día de viaje, hasta hoy: no rompen las rachas por semanas.
pub fn weeks(db: &Connection, today: NaiveDate) -> Result<std::collections::BTreeSet<NaiveDate>> {
    let mut out = std::collections::BTreeSet::new();
    for t in all(db)?.iter().filter(|t| t.counts()) {
        let last = t.end().unwrap_or(today).min(today);
        let mut d = t.from;
        while d <= last {
            out.insert(crate::menu::monday(d));
            d = d + Days::new(1);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;

    fn day(n: u64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap() + Days::new(n)
    }

    #[test]
    fn a_trip_ends_when_he_is_home() {
        let db = test_db();
        set(&db, day(0), day(0), None).unwrap();
        assert!(!seen_home(&db, day(0)).unwrap(), "el día de salida puede seguir con el PC");
        assert!(away(&db, day(0)).unwrap() && away(&db, day(9)).unwrap());
        let t = now(&db, day(3)).unwrap().unwrap();
        assert!(!t.silent(day(0)) && t.silent(day(1)) && t.silent(day(9)));
        assert!(seen_home(&db, day(9)).unwrap());
        assert!(away(&db, day(9)).unwrap(), "el de vuelta tampoco cuenta en contra");
        assert!(!away(&db, day(10)).unwrap() && now(&db, day(9)).unwrap().is_none());
        assert_eq!(void(&db, day(9)).unwrap(), None);
        assert_eq!(weeks(&db, day(20)).unwrap().into_iter().collect::<Vec<_>>(), [day(0), day(7)]);
    }

    #[test]
    fn it_is_no_excuse_to_skip_a_day() {
        let db = test_db();
        set(&db, day(0), day(0), None).unwrap();
        assert!(seen_home(&db, day(1)).unwrap());
        assert!(!away(&db, day(0)).unwrap() && !away(&db, day(1)).unwrap(), "sin un día entero fuera, no hubo viaje");
        assert!(void(&db, day(1)).unwrap().is_some() && void(&db, day(8)).unwrap().is_none());
        assert!(weeks(&db, day(9)).unwrap().is_empty());
        assert!(set(&db, day(5), day(4), None).is_err(), "ni se declara después");
        assert!(set(&db, day(5), day(5), Some(day(6))).is_err());
    }

    #[test]
    fn dates_can_change() {
        let db = test_db();
        set(&db, day(0), day(3), Some(day(6))).unwrap();
        assert!(!away(&db, day(2)).unwrap() && !seen_home(&db, day(2)).unwrap());
        set(&db, day(2), day(4), Some(day(8))).unwrap();
        assert_eq!(all(&db).unwrap().len(), 1);
        assert!(set(&db, day(5), day(5), None).is_err(), "ya ha salido");
        set(&db, day(5), day(4), None).unwrap();
        assert!(away(&db, day(30)).unwrap());
        set(&db, day(5), day(4), Some(day(7))).unwrap();
        assert!(now(&db, day(7)).unwrap().is_some() && now(&db, day(8)).unwrap().is_none(), "llega el día y se acaba solo");
        assert!(!now(&db, day(7)).unwrap().unwrap().silent(day(8)));
        // El mismo día de salida aún se puede dejar para otro.
        set(&db, day(8), day(8), None).unwrap();
        set(&db, day(8), day(10), None).unwrap();
        stop(&db, day(8)).unwrap();
        // Otro, quitado antes de salir.
        set(&db, day(8), day(9), None).unwrap();
        stop(&db, day(8)).unwrap();
        assert_eq!(all(&db).unwrap().len(), 1);
    }
}
