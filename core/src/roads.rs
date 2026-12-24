//! Caminos de dos: de mi casa a la de cada persona, a pie. Andamos uno hacia el otro y nos juntamos cuando la suma llega
//! a la distancia; después, cada uno vuelve a su casa (decisiones del usuario, 2026-12-18).
//!
//! Lo mío cuenta con todo lo que ando desde que empieza el camino; lo suyo, con su `famKm` de la tarjeta, que solo
//! crece. Si una casa cambia, el camino se vuelve a trazar y lo andado se queda.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::made::Point;

/// Dónde vive alguien: el pueblo o la ciudad, nunca la calle.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    /// La región y el país, para elegir entre varios con el mismo nombre. No va en la tarjeta.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

impl Home {
    pub fn at(&self) -> Point {
        (self.lat, self.lon)
    }

    pub fn is_set(&self) -> bool {
        !self.name.trim().is_empty()
    }

    /// Un sitio que tiene sentido: con nombre, dentro del mundo y no en el 0,0 (mitad del mar).
    pub fn valid(&self) -> bool {
        let n = self.name.trim().chars().count();
        (1..=60).contains(&n)
            && self.lat.is_finite()
            && self.lon.is_finite()
            && (-90.0..=90.0).contains(&self.lat)
            && (-180.0..=180.0).contains(&self.lon)
            && !(self.lat.abs() < 0.5 && self.lon.abs() < 0.5)
    }

    /// Como va en la tarjeta: a dos decimales, un kilómetro más o menos.
    pub fn for_card(&self) -> Value {
        json!({ "name": self.name.trim(), "lat": (self.lat * 100.0).round() / 100.0, "lon": (self.lon * 100.0).round() / 100.0 })
    }

    /// ¿Es el mismo sitio que otro? Al mudarse a menos de esto, el camino no cambia.
    pub fn same(&self, o: &Home) -> bool {
        km(self.at(), o.at()) < 2.0
    }
}

/// Kilómetros en línea recta sobre la Tierra.
pub fn km(a: Point, b: Point) -> f64 {
    let (la1, la2) = (a.0.to_radians(), b.0.to_radians());
    let (dla, dlo) = (la2 - la1, (b.1 - a.1).to_radians());
    let h = (dla / 2.0).sin().powi(2) + la1.cos() * la2.cos() * (dlo / 2.0).sin().powi(2);
    6371.0 * 2.0 * h.sqrt().asin()
}

/// La línea recta entre dos sitios, con un punto cada 50 km, para dibujarla.
pub fn straight(a: Point, b: Point) -> Vec<Point> {
    let n = (km(a, b) / 50.0).ceil().max(1.0) as usize;
    (0..=n).map(|i| {
        let t = i as f64 / n as f64;
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }).collect()
}

/// Lo que dice una tarjeta de dónde vive.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    Nothing,
    /// Con sus coordenadas, que tienen sentido.
    At(Home),
    /// Solo el nombre: hay que buscarlo.
    Name(String),
    /// Algo que no tiene sentido (coordenadas fuera del mundo, el 0,0…), con el nombre que ponga.
    Bad(String),
}

pub fn said(v: &Value) -> Said {
    if !v.is_object() {
        return Said::Nothing;
    }
    let name: String = v["name"].as_str().unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(60).collect();
    match (v["lat"].as_f64(), v["lon"].as_f64()) {
        (Some(lat), Some(lon)) => {
            let h = Home { name: name.clone(), lat, lon, ..Home::default() };
            if h.valid() { Said::At(h) } else { Said::Bad(name) }
        }
        _ if !name.is_empty() => Said::Name(name),
        _ => Said::Bad(name),
    }
}

/// De varios sitios con el mismo nombre, el bueno si no hay duda: todos cerca del primero.
pub fn clear(found: &[Home]) -> Option<&Home> {
    let first = found.first()?;
    found.iter().all(|h| km(h.at(), first.at()) < 50.0).then_some(first)
}

/// Un camino de dos.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Road {
    /// Desde mi casa hasta la suya.
    pub from: Home,
    pub to: Home,
    pub km: f64,
    /// Para dibujarlo: unos cientos de puntos como mucho.
    pub line: Vec<Point>,
    /// No hay camino a pie conocido: en línea recta.
    pub straight: bool,
    /// Ciudades del camino, con su kilómetro desde mi casa: los puntos de la barra.
    pub stops: Vec<(String, f64)>,
    /// Lo que llevaba andado cada uno al empezar.
    pub base_mine: f64,
    pub base_theirs: f64,
    /// Su `famKm` la última vez: si vuelve a empezar de cero, lo andado no se pierde.
    pub last_theirs: f64,
    /// Todo lo que había andado la última vez: dice si `famKm` baja porque ha empezado de nuevo o porque ha corregido un paseo.
    pub last_total: Option<f64>,
    /// El día que nos juntamos, y lo que llevaba cada uno entonces.
    pub met: Option<String>,
    pub met_mine: f64,
    pub met_theirs: f64,
    /// El día que los dos volvimos a casa.
    pub back: Option<String>,
}

/// Cómo va un camino, para enseñarlo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Progress {
    /// "ida", "vuelta" o "hecho".
    pub phase: &'static str,
    /// Lo andado por cada uno en esta parte.
    pub mine: f64,
    pub theirs: f64,
    /// Lo que me toca andar en esta parte y lo que le toca a él; en la ida, lo que nos falta entre los dos va en `left`.
    pub mine_of: f64,
    pub theirs_of: f64,
    pub left: f64,
}

impl Road {
    pub fn new(from: Home, to: Home, km: f64, line: Vec<Point>, straight: bool, my_total: f64, their_fam: f64) -> Self {
        Self { from, to, km, line, straight, base_mine: my_total, base_theirs: their_fam, last_theirs: their_fam, ..Self::default() }
    }

    /// Lo andado por cada uno desde que empezó el camino.
    pub fn walked(&self, my_total: f64) -> (f64, f64) {
        ((my_total - self.base_mine).max(0.0), (self.last_theirs - self.base_theirs).max(0.0))
    }

    /// Dónde nos juntamos, desde mi casa, y lo que nos toca de vuelta a cada uno.
    pub fn legs(&self) -> (f64, f64) {
        let s = self.met_mine + self.met_theirs;
        let mine = if s > 0.0 { self.km * self.met_mine / s } else { self.km / 2.0 };
        (mine, self.km - mine)
    }

    /// Lo suyo de la tarjeta (`famKm` y `totalKm`) y lo mío: mira si nos hemos juntado o si ya estamos de vuelta.
    pub fn step(&mut self, my_total: f64, their_fam: f64, their_total: f64, today: &str) {
        let less = self.last_theirs - their_fam;
        // Ha borrado o corregido un paseo: su total baja lo mismo, y esos km dejan de contar también aquí.
        let fixed = self.last_total.is_some_and(|t| (t - their_total - less).abs() < 0.5) && their_total > 0.5;
        // Su contador ha vuelto a empezar (ha cambiado de grupo, o lo ha borrado todo): lo andado se queda.
        if less > 0.5 && !fixed {
            self.base_theirs = their_fam - (self.last_theirs - self.base_theirs);
        }
        (self.last_theirs, self.last_total) = (their_fam, Some(their_total));
        let (m, t) = self.walked(my_total);
        if self.met.is_none() && self.km > 0.0 && m + t >= self.km {
            self.met = Some(today.into());
            (self.met_mine, self.met_theirs) = (m, t);
        }
        if self.met.is_some() && self.back.is_none() {
            let (lm, lt) = self.legs();
            if m - self.met_mine >= lm && t - self.met_theirs >= lt {
                self.back = Some(today.into());
            }
        }
    }

    /// Una casa ha cambiado: otro trazado, lo andado se queda. Si ya nos llega, nos juntamos ahora.
    pub fn reshape(&mut self, from: Home, to: Home, km: f64, line: Vec<Point>, straight: bool) {
        (self.from, self.to, self.km, self.line, self.straight) = (from, to, km, line, straight);
        self.stops.clear();
    }

    pub fn progress(&self, my_total: f64) -> Progress {
        let (m, t) = self.walked(my_total);
        match (&self.met, &self.back) {
            (None, _) => Progress { phase: "ida", mine: m, theirs: t, mine_of: self.km, theirs_of: self.km, left: (self.km - m - t).max(0.0) },
            (Some(_), None) => {
                let (lm, lt) = self.legs();
                let (bm, bt) = ((m - self.met_mine).clamp(0.0, lm), (t - self.met_theirs).clamp(0.0, lt));
                Progress { phase: "vuelta", mine: bm, theirs: bt, mine_of: lm, theirs_of: lt, left: lm - bm + lt - bt }
            }
            (Some(_), Some(_)) => {
                let (lm, lt) = self.legs();
                Progress { phase: "hecho", mine: lm, theirs: lt, mine_of: lm, theirs_of: lt, left: 0.0 }
            }
        }
    }
}

/// El camino de Londres a Lanjarón de antes: sus ciudades, para dibujarlo mientras la otra punta no diga dónde vive.
/// Con su kilómetro desde Londres, el mismo que en Weight Tracker.
pub const LONDON_ROAD: [(&str, f64, f64, f64); 13] = [
    ("Londres", 51.51, -0.13, 0.0), ("Dover", 51.13, 1.31, 125.0), ("Calais", 50.95, 1.86, 165.0), ("París", 48.86, 2.35, 455.0),
    ("Orléans", 47.90, 1.91, 585.0), ("Burdeos", 44.84, -0.58, 1045.0), ("Bayona", 43.49, -1.47, 1230.0), ("San Sebastián", 43.32, -1.98, 1285.0),
    ("Burgos", 42.34, -3.70, 1525.0), ("Madrid", 40.42, -3.70, 1765.0), ("Córdoba", 37.89, -4.78, 2165.0), ("Granada", 37.18, -3.60, 2365.0),
    ("Lanjarón", 36.92, -3.48, 2415.0),
];

/// De Londres a Lanjarón, en km: lo acordado con Weight Tracker.
pub const LONDON_KM: f64 = 2415.0;

pub fn london() -> Home {
    Home { name: "Londres".into(), lat: 51.51, lon: -0.13, ..Home::default() }
}

pub fn lanjaron() -> Home {
    Home { name: "Lanjarón".into(), lat: 36.92, lon: -3.48, ..Home::default() }
}

/// La línea del camino de Londres a Lanjarón, desde Lanjarón.
pub fn london_line() -> Vec<Point> {
    LONDON_ROAD.iter().rev().map(|(_, la, lo, _)| (*la, *lo)).collect()
}

/// Sus ciudades, desde Lanjarón, sin las dos puntas.
pub fn london_stops() -> Vec<(String, f64)> {
    LONDON_ROAD[1..12].iter().rev().map(|(n, _, _, k)| (n.to_string(), LONDON_KM - k)).collect()
}

/// Puntos repartidos por una línea, a esas fracciones del camino (de 0 a 1).
pub fn along(line: &[Point], at: &[f64]) -> Vec<Point> {
    let parts: Vec<f64> = line.windows(2).map(|w| km(w[0], w[1])).collect();
    let total: f64 = parts.iter().sum();
    at.iter().map(|t| {
        let mut left = t.clamp(0.0, 1.0) * total;
        for (i, d) in parts.iter().enumerate() {
            if left <= *d {
                let k = if *d > 0.0 { left / d } else { 0.0 };
                return (line[i].0 + (line[i + 1].0 - line[i].0) * k, line[i].1 + (line[i + 1].1 - line[i].1) * k);
            }
            left -= d;
        }
        *line.last().unwrap_or(&(0.0, 0.0))
    }).collect()
}

/// Lo cerca que pasa la línea de un punto, en km, y por qué kilómetro del camino (la línea medida y llevada al largo del
/// camino, `len`).
fn near(p: Point, line: &[Point], len: f64) -> (f64, f64) {
    let parts: Vec<f64> = line.windows(2).map(|w| km(w[0], w[1])).collect();
    let total: f64 = parts.iter().sum::<f64>().max(1e-9);
    let (mut best, mut at, mut gone) = (f64::MAX, 0.0, 0.0);
    for (i, w) in line.windows(2).enumerate() {
        // En un plano local alrededor del tramo: basta para decir si pasa cerca.
        let c = w[0].0.to_radians().cos();
        let (ax, ay, bx, by, px, py) = (w[0].1 * c, w[0].0, w[1].1 * c, w[1].0, p.1 * c, p.0);
        let (dx, dy) = (bx - ax, by - ay);
        let t = if dx == 0.0 && dy == 0.0 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0) };
        let d = (px - ax - t * dx).hypot(py - ay - t * dy) * 111.2;
        if d < best {
            (best, at) = (d, gone + t * parts[i]);
        }
        gone += parts[i];
    }
    (best, at / total * len)
}

/// Las ciudades importantes del camino: las más grandes a menos de 20 km, repartidas, sin las dos puntas. `cities`, el
/// archivo `cities15000.txt` de geonames.org.
pub fn big_cities(cities: &str, r: &Road) -> Vec<(String, f64)> {
    if r.line.len() < 2 {
        return vec![];
    }
    let n = ((r.km / 150.0).round() as usize).clamp(2, 8);
    let gap = r.km / (n + 1) as f64 * 0.6;
    let lat = r.line.iter().fold((f64::MAX, f64::MIN), |b, p| (b.0.min(p.0), b.1.max(p.0)));
    let lon = r.line.iter().fold((f64::MAX, f64::MIN), |b, p| (b.0.min(p.1), b.1.max(p.1)));
    let mut found: Vec<(i64, String, f64)> = cities.lines().filter_map(|l| {
        let c: Vec<&str> = l.split('\t').collect();
        let p: Point = (c.get(4)?.parse().ok()?, c.get(5)?.parse().ok()?);
        if p.0 < lat.0 - 0.3 || p.0 > lat.1 + 0.3 || p.1 < lon.0 - 0.4 || p.1 > lon.1 + 0.4 {
            return None;
        }
        let (d, at) = near(p, &r.line, r.km);
        (d <= 20.0).then(|| (c.get(14).and_then(|n| n.parse().ok()).unwrap_or(0), c[1].to_string(), at))
    }).collect();
    found.sort_by_key(|f| -f.0);
    let mut out: Vec<(String, f64)> = Vec::new();
    for (_, name, at) in found {
        if out.len() >= n {
            break;
        }
        let ends = at < gap / 2.0 || at > r.km - gap / 2.0 || name == r.from.name || name == r.to.name;
        if !ends && out.iter().all(|(o, k)| (k - at).abs() >= gap && *o != name) {
            out.push((name, (at * 10.0).round() / 10.0));
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str, lat: f64, lon: f64) -> Home {
        Home { name: name.into(), lat, lon, ..Home::default() }
    }

    #[test]
    fn homes() {
        assert!((km(london().at(), lanjaron().at()) - 1630.0).abs() < 30.0);
        assert!(lanjaron().valid() && !home("", 1.0, 1.0).valid() && !home("Mar", 0.0, 0.0).valid() && !home("X", 95.0, 0.0).valid());
        assert_eq!(said(&json!({ "name": " Madrid ", "lat": 40.4168, "lon": -3.7038 })), Said::At(home("Madrid", 40.4168, -3.7038)));
        assert_eq!(said(&json!({ "name": "Berlín" })), Said::Name("Berlín".into()));
        assert_eq!(said(&json!({ "name": "Nada", "lat": 0, "lon": 0 })), Said::Bad("Nada".into()));
        assert_eq!(said(&json!({ "lat": 300, "lon": 2 })), Said::Bad(String::new()));
        assert_eq!(said(&Value::Null), Said::Nothing);
        assert_eq!(lanjaron().for_card(), json!({ "name": "Lanjarón", "lat": 36.92, "lon": -3.48 }));
        // Dos «San Juan» lejos: hay duda; dos puntos del mismo pueblo, no.
        let dos = [home("San Juan", 18.47, -66.1), home("San Juan", 38.37, -0.43)];
        assert!(clear(&dos).is_none() && clear(&dos[..1]).is_some() && clear(&[]).is_none());
        assert_eq!(straight(lanjaron().at(), london().at()).len(), 34);
        let mid = along(&[(0.0, 0.0), (0.0, 2.0)], &[0.5, 1.0]);
        assert!((mid[0].1 - 1.0).abs() < 1e-9 && (mid[1].1 - 2.0).abs() < 1e-9);
        assert_eq!(london_stops().first(), Some(&("Granada".to_string(), 50.0)));
    }

    #[test]
    fn there_and_back() {
        // Yo llevaba 100 km andados y él 20 cuando empezó un camino de 300.
        let mut r = Road::new(lanjaron(), home("Madrid", 40.42, -3.7), 300.0, vec![], false, 100.0, 20.0);
        r.step(200.0, 120.0, 320.0, "2027-01-01");
        assert_eq!((r.progress(200.0).phase, r.progress(200.0).left), ("ida", 100.0));
        // Él cambia de grupo y su contador empieza de cero: lo suyo no se pierde.
        r.step(200.0, 5.0, 325.0, "2027-01-02");
        assert_eq!(r.walked(200.0), (100.0, 100.0));
        r.step(260.0, 45.0, 365.0, "2027-01-03");
        assert_eq!((r.met.as_deref(), r.met_mine, r.met_theirs), (Some("2027-01-03"), 160.0, 140.0));
        // De vuelta: a mí me tocan 160 km y a él 140.
        let p = r.progress(300.0);
        assert_eq!((p.phase, p.mine, p.mine_of, p.theirs_of), ("vuelta", 40.0, 160.0, 140.0));
        r.step(420.0, 100.0, 420.0, "2027-02-01");
        assert!(r.back.is_none(), "él aún no ha vuelto");
        r.step(420.0, 185.0, 505.0, "2027-02-02");
        assert_eq!((r.back.as_deref(), r.progress(500.0).phase), (Some("2027-02-02"), "hecho"));
    }

    #[test]
    fn a_walk_they_delete_stops_counting() {
        let mut r = Road::new(lanjaron(), home("Madrid", 40.42, -3.7), 300.0, vec![], false, 0.0, 0.0);
        r.step(0.0, 26.9, 31.1, "2027-01-01");
        // Borra un paseo de 1,82 km: su contador y su total bajan lo mismo.
        r.step(0.0, 25.08, 29.28, "2027-01-02");
        assert_eq!(r.progress(0.0).theirs, 25.08);
        // Lo borra todo y empieza otra vez: lo que ya había andado aquí se queda.
        r.step(0.0, 0.0, 0.0, "2027-01-03");
        r.step(0.0, 2.0, 2.0, "2027-01-04");
        assert!((r.progress(0.0).theirs - 27.08).abs() < 1e-9);
    }

    #[test]
    fn cities_on_the_way() {
        // Lanjarón → Madrid por Granada y Jaén; Sevilla queda lejos.
        let r = Road::new(lanjaron(), home("Madrid", 40.42, -3.7), 490.0, vec![(36.92, -3.48), (37.18, -3.60), (37.77, -3.79), (40.42, -3.7)], false, 0.0, 0.0);
        let row = |id: u32, name: &str, la: f64, lo: f64, people: i64| format!("{id}\t{name}\t{name}\t\t{la}\t{lo}\tP\tPPLA\tES\t\t\t\t\t\t{people}");
        let text = [row(1, "Granada", 37.18, -3.6, 230_000), row(2, "Jaén", 37.77, -3.79, 110_000), row(3, "Sevilla", 37.39, -5.98, 690_000), row(4, "Madrid", 40.42, -3.7, 3_200_000), row(5, "Armilla", 37.15, -3.62, 24_000)].join("\n");
        let got: Vec<String> = big_cities(&text, &r).into_iter().map(|c| c.0).collect();
        assert_eq!(got, ["Granada", "Jaén"], "Armilla, demasiado cerca de Granada; Madrid es la punta");
    }

    #[test]
    fn moving_keeps_what_was_walked() {
        let mut r = Road::new(lanjaron(), home("Berlín", 52.52, 13.4), 2300.0, vec![], false, 0.0, 0.0);
        r.step(150.0, 100.0, 100.0, "2027-01-01");
        assert!(r.met.is_none());
        // Se muda a Granada: 50 km. Ya os llega, y os juntáis ese día.
        r.reshape(lanjaron(), home("Granada", 37.18, -3.6), 50.0, vec![], false);
        r.step(150.0, 100.0, 100.0, "2027-01-02");
        assert_eq!((r.met.as_deref(), r.legs()), (Some("2027-01-02"), (30.0, 20.0)));
    }
}
