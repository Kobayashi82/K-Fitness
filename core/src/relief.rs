//! El terreno de las rutas: la altura en cada kilómetro y los pueblos por los que se pasa, además de las paradas.
//! Lo prepara scripts/alturas.py. Alturas: Instituto Geográfico Nacional, CC BY 4.0 scne.es. Pueblos: GeoNames y © OpenStreetMap.

use std::{collections::BTreeMap, sync::LazyLock};

use serde::Deserialize;

use crate::walk;

#[derive(Deserialize)]
struct Relief {
    /// (kilómetro, metros de altura)
    heights: Vec<(f64, f64)>,
    places: Vec<(String, f64)>,
}

static RELIEF: LazyLock<BTreeMap<String, Relief>> = LazyLock::new(|| serde_json::from_str(include_str!("relieve.json")).expect("relieve.json no es válido"));

/// Se mide la cuesta en este trecho, en kilómetros: con menos, el error del mapa se nota más que el terreno.
const SPAN: f64 = 0.4;

/// La altura a lo largo de la ruta: (kilómetro, metros).
pub fn heights(route: &str) -> &'static [(f64, f64)] {
    RELIEF.get(route).map(|r| &r.heights[..]).or_else(|| walk::route(route).map(|r| &r.heights[..])).unwrap_or_default()
}

/// Pueblos entre las paradas: nombre y kilómetro.
pub fn places(route: &str) -> &'static [(String, f64)] {
    RELIEF.get(route).map(|r| &r.places[..]).or_else(|| walk::route(route).map(|r| &r.places[..])).unwrap_or_default()
}

fn height(h: &[(f64, f64)], km: f64) -> f64 {
    let i = h.partition_point(|p| p.0 < km);
    if i == 0 {
        return h[0].1;
    }
    let Some(b) = h.get(i) else { return h[h.len() - 1].1 };
    let a = h[i - 1];
    if b.0 > a.0 { a.1 + (b.1 - a.1) * (km - a.0) / (b.0 - a.0) } else { b.1 }
}

/// Metros que se suben entre dos kilómetros.
pub fn climb(route: &str, from: f64, to: f64) -> f64 {
    let h = heights(route);
    if h.len() < 2 || to <= from {
        return 0.0;
    }
    let mut at = height(h, from);
    let mut up = 0.0;
    for y in h.iter().filter(|p| p.0 > from && p.0 < to).map(|p| p.1).chain([height(h, to)]) {
        up += (y - at).max(0.0);
        at = y;
    }
    up
}

/// Pendiente en un punto, en %. Negativa, cuesta abajo.
pub fn grade(route: &str, km: f64) -> f64 {
    let h = heights(route);
    if h.len() < 2 {
        return 0.0;
    }
    let end = h[h.len() - 1].0;
    let (a, b) = ((km - SPAN / 2.0).max(0.0), (km + SPAN / 2.0).min(end));
    if b - a < 0.05 { 0.0 } else { (height(h, b) - height(h, a)) / (b - a) / 10.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_has_its_ground() {
        for r in walk::routes().into_iter().filter(|r| !r.custom) {
            let t = &RELIEF[&r.id];
            assert!(t.heights.windows(2).all(|w| w[0].0 <= w[1].0), "{}", r.id);
            assert!((t.heights.last().unwrap().0 - r.len()).abs() < 0.01 && t.heights[0].0 == 0.0);
            assert!(t.places.iter().all(|(n, km)| *km > 0.0 && *km < r.len() && r.stops.iter().all(|s| s.0 != *n)));
            let steep = (0..(r.len() * 10.0) as i32).map(|k| grade(&r.id, k as f64 / 10.0).abs()).fold(0.0, f64::max);
            assert!(steep < 45.0, "{}: {steep} % no puede ser", r.id);
        }
    }

    #[test]
    fn climbs() {
        // Trevélez está mucho más alto que Lanjarón, y el Mulhacén es casi todo subida.
        let up = |id: &str, to: f64| (0..(to * 10.0) as i32).map(|k| grade(id, k as f64 / 10.0)).sum::<f64>();
        assert!(up("alpujarra", 45.8) > 500.0 && up("mulhacen", 20.8) > 1500.0);
        assert_eq!(grade("no-existe", 1.0), 0.0);
    }
}
