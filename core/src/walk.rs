//! Rutas: los kilómetros andados avanzan por un recorrido real.
//!
//! Las rutas vienen de Weight Tracker, con permiso de su autor: mismos identificadores, paradas y kilómetros, para que
//! los dos programas vean lo mismo. Trazado © OpenStreetMap.

use std::{collections::BTreeMap, sync::LazyLock};

use anyhow::{Result, anyhow};
use chrono::{Local, NaiveDate, TimeZone};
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

pub fn routes() -> &'static [Route] {
    &ROUTES
}

pub fn route(id: &str) -> Option<&'static Route> {
    ROUTES.iter().find(|r| r.id == id)
}

pub fn current(db: &Connection, user: i64) -> &'static Route {
    settings::text(db, &format!("route:{user}")).and_then(|id| route(&id)).unwrap_or(&ROUTES[0])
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
        if let (Some(r), Some(m)) = (a.route.as_deref().and_then(route), a.meters) {
            let k = km.entry(&r.id).or_default();
            *k = (*k + m / 1000.0).min(r.len());
        }
    }
    km
}

pub fn all(db: &Connection, user: i64) -> Result<Vec<Activity>> {
    activity::between(db, user, 0, i64::MAX)
}

pub fn day(ts: i64) -> NaiveDate {
    Local.timestamp_opt(ts, 0).earliest().expect("fecha no válida").date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(ts: i64, km: f64, route: &str) -> Activity {
        Activity { kind: "walk".into(), ts, seconds: 600, meters: Some(km * 1000.0), incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: Some(route.into()) }
    }

    #[test]
    fn routes_are_drawn() {
        assert_eq!(routes().len(), 9);
        for r in routes() {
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
}
