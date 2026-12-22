//! Rutas: los kilómetros andados avanzan por un recorrido real.
//!
//! Las rutas vienen de Weight Tracker, con permiso de su autor: mismos identificadores, paradas y kilómetros, para que
//! los dos programas vean lo mismo. Trazado © OpenStreetMap.

use std::{collections::BTreeMap, sync::{LazyLock, RwLock}};

use anyhow::{Result, anyhow};
use chrono::{Local, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Timelike};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{activity::{self, Activity}, settings};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    pub name: String,
    /// Como se llama en Weight Tracker.
    #[serde(skip_serializing)]
    pub wt: String,
    pub group: String,
    pub end: String,
    pub stops: Vec<(String, f64)>,
    /// Trazado entre cada dos paradas: [latitud, longitud].
    pub legs: Vec<Vec<(f64, f64)>>,
    /// De las que se hacen en el programa (made.rs), con su terreno. Las quitadas siguen aquí si se ha andado por ellas.
    #[serde(default)]
    pub custom: bool,
    #[serde(default, skip_serializing)]
    pub hidden: bool,
    #[serde(default, skip_serializing)]
    pub heights: Vec<(f64, f64)>,
    #[serde(default, skip_serializing)]
    pub places: Vec<(String, f64)>,
}

impl Route {
    pub fn len(&self) -> f64 {
        self.stops.last().map_or(0.0, |s| s.1)
    }

    pub fn is_empty(&self) -> bool {
        self.stops.is_empty()
    }
}

static ROUTES: LazyLock<Vec<Route>> = LazyLock::new(|| serde_json::from_str(include_str!("rutas.json")).expect("rutas.json no es válido"));

/// Las hechas en el programa. No se liberan al cambiar, para poder tratarlas como a las demás: son pocas y pequeñas.
static MADE: RwLock<Vec<&'static Route>> = RwLock::new(Vec::new());

pub fn set_made(l: Vec<Route>) {
    *MADE.write().unwrap() = l.into_iter().map(|r| &*Box::leak(Box::new(r))).collect();
}

/// Todas, también las quitadas por las que se ha andado.
pub fn routes() -> Vec<&'static Route> {
    ROUTES.iter().chain(MADE.read().unwrap().iter().copied()).collect()
}

pub fn route(id: &str) -> Option<&'static Route> {
    ROUTES.iter().find(|r| r.id == id).or_else(|| MADE.read().unwrap().iter().copied().find(|r| r.id == id))
}

pub fn current(db: &Connection, user: i64) -> &'static Route {
    settings::text(db, &format!("route:{user}")).and_then(|id| route(&id)).filter(|r| !r.hidden).unwrap_or(&ROUTES[0])
}

pub fn choose(db: &Connection, user: i64, id: &str) -> Result<()> {
    route(id).ok_or_else(|| anyhow!("esa ruta no existe"))?;
    settings::set_text(db, &format!("route:{user}"), id)
}

pub fn is_walk(a: &Activity) -> bool {
    a.kind == "walk" || a.kind == "run"
}

/// Kilómetros en cada ruta. Cada paseo cuenta en la ruta que estaba elegida, sin pasarse del final.
pub fn progress(all: &[Activity]) -> BTreeMap<&'static str, f64> {
    let mut km: BTreeMap<&str, f64> = BTreeMap::new();
    for a in all.iter().filter(|a| is_walk(a)) {
        // Un paseo entero jugando, sin contar, no pone la ruta en la lista.
        let m = a.route_meters();
        if let Some(r) = a.route.as_deref().and_then(route).filter(|_| m > 0.0) {
            let k = km.entry(&r.id).or_default();
            *k = (*k + m / 1000.0).min(r.len());
        }
    }
    km
}

/// ¿Lo andado jugando también avanza en la ruta? Se aplica a todo lo guardado, así que se puede cambiar cuando se quiera.
pub fn played_counts(db: &Connection) -> bool {
    settings::number(db, "route_played") == Some(1)
}

pub fn set_played_counts(db: &Connection, on: bool) -> Result<()> {
    settings::set(db, "route_played", on as i64)
}

pub fn all(db: &Connection, user: i64) -> Result<Vec<Activity>> {
    let mut all = activity::between(db, user, 0, i64::MAX)?;
    if played_counts(db) {
        all.iter_mut().for_each(|a| a.played = 0.0);
    }
    Ok(all)
}

/// A qué ritmo anda de verdad (km/h): lo andado en los 28 días antes de `day`, sin contar ese, en paseos de 10 minutos o
/// más. Con menos de una hora en total no dice nada.
pub fn pace(all: &[Activity], day: NaiveDate) -> Option<f64> {
    let from = day - chrono::Days::new(28);
    let walks = all.iter().filter(|a| a.kind == "walk" && a.seconds >= 600 && (from..day).contains(&self::day(a.ts)));
    let (m, s) = walks.filter_map(|a| Some((a.meters.filter(|m| *m > 0.0)?, a.seconds as f64))).fold((0.0, 0.0), |t, a| (t.0 + a.0, t.1 + a.1));
    (s >= 3600.0).then(|| ((m / s * 36.0).round() / 10.0).clamp(2.5, 6.5))
}

/// El día empieza a las 5:00: lo de la madrugada es todavía el día anterior, en todo el programa (y en el despertador).
pub const DAY_START_HOUR: u32 = 5;

/// El día al que pertenece un momento (hora local).
pub fn day_of(t: NaiveDateTime) -> NaiveDate {
    (t - TimeDelta::hours(DAY_START_HOUR as i64)).date()
}

/// Minutos desde la medianoche del día al que pertenece: la madrugada sigue el día anterior, de 1440 en adelante.
pub fn minute_of(t: NaiveDateTime) -> i64 {
    let m = (t.hour() * 60 + t.minute()) as i64;
    if t.hour() < DAY_START_HOUR { m + 24 * 60 } else { m }
}

/// Hoy, según la hora del PC.
pub fn today() -> NaiveDate {
    day_of(Local::now().naive_local())
}

pub fn day(ts: i64) -> NaiveDate {
    day_of(Local.timestamp_opt(ts, 0).earliest().expect("fecha no válida").naive_local())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_starts_at_five() {
        let t = |d: u32, h: u32, m: u32| NaiveDate::from_ymd_opt(2027, 3, d).unwrap().and_hms_opt(h, m, 0).unwrap();
        assert_eq!(day_of(t(2, 3, 0)), t(1, 0, 0).date(), "a las 3 de la madrugada sigue siendo ayer");
        assert_eq!(day_of(t(2, 4, 59)), t(1, 0, 0).date());
        assert_eq!(day_of(t(2, 5, 0)), t(2, 0, 0).date());
        assert_eq!(day_of(t(2, 23, 59)), t(2, 0, 0).date());
        assert_eq!((minute_of(t(2, 1, 30)), minute_of(t(2, 10, 0))), (25 * 60 + 30, 600));
    }

    fn walk(ts: i64, km: f64, route: &str) -> Activity {
        Activity { kind: "walk".into(), ts, seconds: 600, meters: Some(km * 1000.0), incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: Some(route.into()), played: 0.0 }
    }

    #[test]
    fn routes_are_drawn() {
        assert_eq!(ROUTES.len(), 9);
        for r in ROUTES.iter() {
            assert_eq!(r.legs.len() + 1, r.stops.len(), "{}", r.id);
            assert!(r.stops.windows(2).all(|s| s[0].1 < s[1].1));
        }
    }

    #[test]
    fn km_stay_on_their_route() {
        let a = [walk(0, 3.0, "alpujarra"), walk(90_000, 2.5, "ingles"), walk(180_000, 60.0, "alpujarra"), walk(190_000, 1.0, "no-existe")];
        let p = progress(&a);
        assert_eq!(p["alpujarra"], 45.8, "no pasa del final");
        assert_eq!(p["ingles"], 2.5);
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn played_km_count_only_if_wanted() {
        let db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        let u = crate::db::save_user(&db, &crate::db::UserInput { id: None, name: "A".into(), sex: crate::body::Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap().id;
        activity::add(&db, u, &Activity { played: 2000.0, ..walk(1000, 3.0, "alpujarra") }).unwrap();
        activity::add(&db, u, &Activity { played: 1000.0, ..walk(2000, 1.0, "ingles") }).unwrap();
        let km = || progress(&all(&db, u).unwrap());
        assert_eq!((km().get("alpujarra").copied(), km().get("ingles").copied()), (Some(1.0), None));
        set_played_counts(&db, true).unwrap();
        assert_eq!((km()["alpujarra"], km()["ingles"]), (3.0, 1.0), "al marcarlo, también lo ya andado");
        set_played_counts(&db, false).unwrap();
        let id = activity::history(&db, u).unwrap()[1].id;
        activity::fix_walk(&db, u, id, 600, 1500.0).unwrap();
        assert_eq!(km()["alpujarra"], 0.5, "corregido, en la misma proporción");
        assert_eq!(all(&db, u).unwrap().iter().map(|a| a.seconds).sum::<i64>(), 1200, "para lo demás cuenta todo");
    }
}
