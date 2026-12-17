//! Mapas de calles y topográfico para fuera de España, dibujados aquí con los datos de OpenStreetMap (esquema de
//! OpenMapTiles) y los colores del tema. De cada cuadro sale un SVG: se ve nítido a cualquier tamaño.

use std::{collections::BTreeMap, f64::consts::PI, fmt::Write, sync::Arc};

use crate::{made::Point, terrain::Patch};

/// Nivel, columna y fila.
pub type At = (u32, u32, u32);

/// Hasta este nivel hay datos; más cerca, se amplían.
pub const DEEPEST: u32 = 14;
const SIDE: f64 = 256.0;

// ---- Leer los datos (Mapbox Vector Tile) ----

struct Pb<'a>(&'a [u8]);

enum Field<'a> {
    Num(u64),
    Bytes(&'a [u8]),
}

impl<'a> Pb<'a> {
    fn varint(&mut self) -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let (b, rest) = self.0.split_first()?;
            self.0 = rest;
            n |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Some(n);
            }
        }
        None
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn field(&mut self) -> Option<(u64, Field<'a>)> {
        let key = self.varint()?;
        Some((key >> 3, match key & 7 {
            0 => Field::Num(self.varint()?),
            1 => Field::Bytes(self.take(8)?),
            2 => {
                let n = self.varint()? as usize;
                Field::Bytes(self.take(n)?)
            }
            5 => Field::Bytes(self.take(4)?),
            _ => return None,
        }))
    }
}

type Ring = Vec<(i32, i32)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Shape {
    #[default]
    Dot,
    Line,
    Area,
}

#[derive(Debug, Default)]
struct Feature {
    shape: Shape,
    parts: Vec<Ring>,
    props: BTreeMap<Arc<str>, Arc<str>>,
}

impl Feature {
    fn get(&self, key: &str) -> &str {
        self.props.get(key).map_or("", |v| v)
    }

    fn name(&self) -> &str {
        ["name:es", "name:latin", "name"].iter().map(|k| self.get(k)).find(|n| !n.is_empty()).unwrap_or("")
    }
}

/// Los datos de un cuadro, por capas, con las coordenadas de 0 a 4096.
#[derive(Debug, Default)]
pub struct Tile(BTreeMap<String, Vec<Feature>>);

const LAYERS: [&str; 14] = ["water", "waterway", "landcover", "landuse", "park", "boundary", "aeroway", "transportation", "transportation_name", "building", "water_name", "place", "mountain_peak", "poi"];
const PROPS: [&str; 12] = ["class", "subclass", "name", "name:es", "name:latin", "ref", "ele", "admin_level", "brunnel", "rank", "intermittent", "maritime"];

fn geometry(data: &[u8], extent: f64) -> Vec<Ring> {
    let (mut p, mut parts, mut at) = (Pb(data), Vec::<Ring>::new(), (0i64, 0i64));
    let k = 4096.0 / extent;
    let zig = |n: u64| (n >> 1) as i64 ^ -((n & 1) as i64);
    while let Some(cmd) = p.varint() {
        match cmd & 7 {
            7 => {
                if let Some(r) = parts.last_mut()
                    && let Some(first) = r.first().copied()
                {
                    r.push(first);
                }
            }
            c @ (1 | 2) => {
                for _ in 0..(cmd >> 3).min(100_000) {
                    let (Some(x), Some(y)) = (p.varint(), p.varint()) else { return parts };
                    at = (at.0.saturating_add(zig(x)), at.1.saturating_add(zig(y)));
                    let q = ((at.0 as f64 * k) as i32, (at.1 as f64 * k) as i32);
                    match parts.last_mut() {
                        Some(r) if c == 2 => r.push(q),
                        _ => parts.push(vec![q]),
                    }
                }
            }
            _ => break,
        }
    }
    parts
}

fn layer(data: &[u8], out: &mut BTreeMap<String, Vec<Feature>>) -> Option<()> {
    let (mut p, mut name, mut keys, mut values, mut raw, mut extent) = (Pb(data), "", Vec::<Arc<str>>::new(), Vec::<Arc<str>>::new(), Vec::new(), 4096.0);
    while !p.0.is_empty() {
        match p.field()? {
            (1, Field::Bytes(b)) => name = std::str::from_utf8(b).ok()?,
            (2, Field::Bytes(b)) => raw.push(b),
            (3, Field::Bytes(b)) => keys.push(String::from_utf8_lossy(b).into()),
            (4, Field::Bytes(b)) => {
                let mut v = Pb(b);
                values.push(match v.field()? {
                    (1, Field::Bytes(s)) => String::from_utf8_lossy(s).into(),
                    (2, Field::Bytes(f)) => f32::from_le_bytes(f.try_into().ok()?).to_string().into(),
                    (3, Field::Bytes(f)) => f64::from_le_bytes(f.try_into().ok()?).to_string().into(),
                    (6, Field::Num(n)) => ((n >> 1) as i64 ^ -((n & 1) as i64)).to_string().into(),
                    (_, Field::Num(n)) => (n as i64).to_string().into(),
                    _ => "".into(),
                });
            }
            (5, Field::Num(n)) => extent = (n as f64).max(1.0),
            _ => {}
        }
    }
    if !LAYERS.contains(&name) {
        return Some(());
    }
    let wanted: Vec<bool> = keys.iter().map(|k| PROPS.contains(&&**k)).collect();
    for b in raw {
        let (mut p, mut f) = (Pb(b), Feature::default());
        while !p.0.is_empty() {
            match p.field()? {
                (2, Field::Bytes(tags)) => {
                    let mut t = Pb(tags);
                    while let (Some(k), Some(v)) = (t.varint(), t.varint()) {
                        if wanted.get(k as usize) == Some(&true)
                            && let Some(v) = values.get(v as usize)
                        {
                            f.props.insert(keys[k as usize].clone(), v.clone());
                        }
                    }
                }
                (3, Field::Num(n)) => f.shape = match n { 2 => Shape::Line, 3 => Shape::Area, _ => Shape::Dot },
                (4, Field::Bytes(g)) => f.parts = geometry(g, extent),
                _ => {}
            }
        }
        out.entry(name.to_string()).or_default().push(f);
    }
    Some(())
}

/// Lee un cuadro ya descomprimido.
pub fn parse(data: &[u8]) -> Option<Tile> {
    let (mut p, mut out) = (Pb(data), BTreeMap::new());
    while !p.0.is_empty() {
        if let (3, Field::Bytes(b)) = p.field()? {
            layer(b, &mut out)?;
        }
    }
    Some(Tile(out))
}

// ---- Colores ----

struct Colors {
    land: &'static str,
    wood: &'static str,
    grass: &'static str,
    farm: &'static str,
    bare: &'static str,
    town: &'static str,
    building: &'static str,
    water: &'static str,
    water_text: &'static str,
    /// Borde de las carreteras, y cada clase de más a menos.
    edge: &'static str,
    roads: [&'static str; 4],
    path: &'static str,
    rail: &'static str,
    border: &'static str,
    text: &'static str,
    halo: &'static str,
    contour: &'static str,
}

const LIGHT: Colors = Colors {
    land: "#f6f3ea", wood: "#cfe3c0", grass: "#e1edd0", farm: "#f1eedb", bare: "#e4dfd5", town: "#ece6dc", building: "#d9cfc3", water: "#9fcfe8", water_text: "#1f5f86",
    edge: "#b9ab98", roads: ["#f2a65a", "#f7cf6b", "#fbe9a6", "#ffffff"], path: "#a5532a", rail: "#8d8a86", border: "#9a6fb0", text: "#2d3a3c", halo: "#fbf9f3", contour: "#b98a5a",
};
const COURT: Colors = Colors {
    land: "#1c5357", wood: "#1f6350", grass: "#22625a", farm: "#205a5a", bare: "#2b5f61", town: "#28666a", building: "#34787b", water: "#2a7393", water_text: "#bfeaf7",
    edge: "#103639", roads: ["#f7b24a", "#f7cb4d", "#d9cf9c", "#8fb5b1"], path: "#ffb08a", rail: "#7a9a98", border: "#c9a3dd", text: "#f5f1e4", halo: "#123d40", contour: "#5d9a90",
};
const POOL: Colors = Colors {
    land: "#142a52", wood: "#173a55", grass: "#1a3a5c", farm: "#182f58", bare: "#21375f", town: "#1e3868", building: "#2b4a82", water: "#2d5c9c", water_text: "#c4e0ff",
    edge: "#0b1a36", roads: ["#ffa06b", "#f4c26a", "#b9c9e6", "#6f8cbd"], path: "#ff9d8d", rail: "#6a7fa6", border: "#b79be0", text: "#eaf4ff", halo: "#0c1c3b", contour: "#4a73ad",
};

fn colors(theme: &str) -> &'static Colors {
    match theme {
        "claro" => &LIGHT,
        "piscina" => &POOL,
        _ => &COURT,
    }
}

// ---- Dibujar ----

/// Un cuadro sobre el que se dibuja: de dónde salen sus datos y cómo se pasa de unos a otro.
struct View {
    z: f64,
    from: At,
    /// Cuánto se amplía y dónde empieza, en unidades del SVG.
    k: f64,
    off: (f64, f64),
}

/// De qué cuadro salen los datos de otro.
pub fn source(at: At) -> At {
    let up = at.0.saturating_sub(DEEPEST);
    (at.0 - up, at.1 >> up, at.2 >> up)
}

/// Los datos del cuadro o, si no están, los del más cercano de los que lo contienen: lejos de la ruta hay menos detalle.
fn nearest(at: At, get: &dyn Fn(At) -> Option<Arc<Tile>>) -> Option<(At, Arc<Tile>)> {
    let mut from = source(at);
    loop {
        if let Some(t) = get(from) {
            return Some((from, t));
        }
        if from.0 <= 5 {
            return None;
        }
        from = (from.0 - 1, from.1 / 2, from.2 / 2);
    }
}

impl View {
    /// Los datos de `from`, vistos desde el cuadro `at`.
    fn new(at: At, from: At) -> Self {
        let up = at.0 - from.0;
        let n = f64::from(1u32 << up);
        Self { z: f64::from(at.0), from, k: n * SIDE / 4096.0, off: ((f64::from(at.1) - f64::from(from.1) * n) * SIDE, (f64::from(at.2) - f64::from(from.2) * n) * SIDE) }
    }

    fn to(&self, p: (i32, i32)) -> (f64, f64) {
        (f64::from(p.0) * self.k - self.off.0, f64::from(p.1) * self.k - self.off.1)
    }

    /// El trazo de un elemento, solo de las partes que tocan el cuadro.
    fn path(&self, f: &Feature, margin: f64) -> String {
        let mut d = String::new();
        for r in &f.parts {
            let l: Vec<_> = r.iter().map(|p| self.to(*p)).collect();
            let (mut a, mut b) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
            for p in &l {
                (a, b) = ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1)));
            }
            if l.len() < 2 || b.0 < -margin || b.1 < -margin || a.0 > SIDE + margin || a.1 > SIDE + margin {
                continue;
            }
            let mut last = (f64::MAX, f64::MAX);
            for (i, p) in l.iter().enumerate() {
                // Los puntos que no se distinguen del anterior sobran.
                if i > 0 && i + 1 < l.len() && (p.0 - last.0).abs() + (p.1 - last.1).abs() < 0.4 {
                    continue;
                }
                last = *p;
                let _ = write!(d, "{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, p.0, p.1);
            }
            if f.shape == Shape::Area {
                d.push('Z');
            }
        }
        d
    }
}

/// Crece con el nivel entre dos puntos, y después se queda.
fn grow(z: f64, (z0, a): (f64, f64), (z1, b): (f64, f64)) -> f64 {
    let t = ((z - z0) / (z1 - z0)).clamp(0.0, 1.0);
    a * (b / a).powf(t)
}

/// Clase de carretera: cuál de los colores, desde qué nivel sale y lo ancha que es en el 7 y en el 18.
fn road(class: &str) -> Option<(usize, f64, f64, f64)> {
    Some(match class {
        "motorway" => (0, 5.0, 1.0, 16.0),
        "trunk" => (0, 6.0, 0.8, 14.0),
        "primary" => (1, 7.0, 0.6, 13.0),
        "secondary" => (2, 9.0, 0.35, 11.0),
        "tertiary" => (2, 11.0, 0.25, 9.0),
        "minor" | "busway" => (3, 12.5, 0.12, 8.0),
        "service" => (3, 14.0, 0.06, 5.0),
        _ => return None,
    })
}

struct Label {
    text: String,
    at: (f64, f64),
    size: f64,
    /// Grados, para los nombres de las calles.
    turn: f64,
    color: &'static str,
    style: &'static str,
    /// Cuanto menor, antes se coloca.
    rank: f64,
    /// Un dibujo debajo: el triángulo de una cumbre.
    peak: bool,
    /// De qué cuadro de datos sale; `None`, de ninguno (las curvas de nivel).
    from: Option<At>,
}

impl Label {
    fn half(&self) -> (f64, f64) {
        let (w, h) = (self.text.chars().count() as f64 * self.size * 0.29 + 2.0, self.size * 0.62);
        let (s, c) = (self.turn.to_radians().sin().abs(), self.turn.to_radians().cos().abs());
        (w * c + h * s, w * s + h * c)
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Los rótulos de los datos de un cuadro.
fn labels(t: &Tile, v: &View, topo: bool, c: &Colors, out: &mut Vec<Label>) {
    let layer = |n: &str| t.0.get(n).map(Vec::as_slice).unwrap_or_default();
    let dot = |f: &Feature| f.parts.first().and_then(|r| r.first()).map(|p| v.to(*p));
    for f in layer("place") {
        let (from, size, style) = match f.get("class") {
            "country" => (3.0, 15.0, "font-weight:600;letter-spacing:.08em"),
            "state" => (6.0, 12.0, "letter-spacing:.06em;opacity:.8"),
            "city" => (4.0, 17.0, "font-weight:700"),
            "town" => (8.0, 14.5, "font-weight:600"),
            "village" => (10.5, 13.0, "font-weight:600"),
            "suburb" | "quarter" | "neighbourhood" => (13.0, 12.0, "opacity:.85"),
            "hamlet" | "isolated_dwelling" | "farm" => (12.5, 12.0, ""),
            "island" => (9.0, 12.0, "font-style:italic"),
            _ => continue,
        };
        let small = matches!(f.get("class"), "country" | "state") && v.z > 8.0;
        if let Some(at) = dot(f).filter(|_| v.z >= from && !small && !f.name().is_empty()) {
            let rank = from * 10.0 + f.get("rank").parse().unwrap_or(20.0);
            out.push(Label { text: f.name().into(), at, size: size * grow(v.z, (8.0, 0.85), (15.0, 1.12)), turn: 0.0, color: c.text, style, rank, peak: false, from: Some(v.from) });
        }
    }
    for f in layer("mountain_peak") {
        if f.name().is_empty() || v.z < if topo { 11.0 } else { 13.0 } || !matches!(f.get("class"), "peak" | "volcano" | "saddle" | "ridge") {
            continue;
        }
        let ele: f64 = f.get("ele").parse().unwrap_or(0.0);
        let text = if ele > 0.0 { format!("{} {ele:.0}", f.name()) } else { f.name().into() };
        if let Some(at) = dot(f) {
            out.push(Label { text, at: (at.0, at.1 + 11.0), size: 11.5, turn: 0.0, color: c.text, style: "font-weight:600", rank: 110.0 + f.get("rank").parse().unwrap_or(9.0) - ele / 1e4, peak: true, from: Some(v.from) });
        }
    }
    for f in layer("water_name") {
        if v.z >= 10.0 && !f.name().is_empty() {
            let r = f.parts.first().map(Vec::as_slice).unwrap_or_default();
            if let Some(p) = r.get(r.len() / 2) {
                out.push(Label { text: f.name().into(), at: v.to(*p), size: if f.get("class") == "ocean" || f.get("class") == "sea" { 15.0 } else { 13.5 }, turn: 0.0, color: c.water_text, style: "font-style:italic;font-weight:600", rank: 130.0, peak: false, from: Some(v.from) });
            }
        }
    }
    // Los nombres que van sobre una línea: en medio de su trozo más largo, girados con él.
    let mut along = |f: &Feature, text: &str, size: f64, color: &'static str, style: &'static str, rank: f64, flat: bool| {
        let best = f.parts.iter().flat_map(|r| r.windows(2)).map(|w| (v.to(w[0]), v.to(w[1]))).filter(|(a, b)| {
            let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            m.0 > -SIDE && m.0 < 2.0 * SIDE && m.1 > -SIDE && m.1 < 2.0 * SIDE
        }).max_by(|a, b| (a.0.0 - a.1.0).hypot(a.0.1 - a.1.1).total_cmp(&(b.0.0 - b.1.0).hypot(b.0.1 - b.1.1)));
        let Some((a, b)) = best else { return };
        let mut turn = (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
        if turn.abs() > 90.0 {
            turn -= 180.0 * turn.signum();
        }
        out.push(Label { text: text.into(), at: ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), size, turn: if flat { 0.0 } else { turn }, color, style, rank, peak: false, from: Some(v.from) });
    };
    for f in layer("transportation_name") {
        let (class, name, number) = (f.get("class"), f.name(), f.get("ref"));
        let big = matches!(class, "motorway" | "trunk" | "primary" | "secondary");
        if big && !number.is_empty() && number.len() <= 10 && (9.5..15.5).contains(&v.z) {
            along(f, number, 10.5, c.text, "font-weight:700", 150.0, true);
        } else if !name.is_empty() && v.z >= if big { 14.0 } else if matches!(class, "path" | "track") { if topo { 14.0 } else { 16.0 } } else { 15.5 } {
            along(f, name, 11.5, c.text, if class == "path" { "font-style:italic" } else { "" }, 170.0, false);
        }
    }
    if v.z >= 13.0 {
        for f in layer("waterway").iter().filter(|f| !f.name().is_empty() && (f.get("class") == "river" || v.z >= 14.0)) {
            along(f, f.name(), 11.5, c.water_text, "font-style:italic", 160.0, false);
        }
    }
}

/// Altura de un punto del cuadro en su modelo, en el sitio que le toca de verdad.
fn place(at: At, x: f64, y: f64) -> Point {
    let n = f64::from(1u32 << at.0);
    let (tx, ty) = (f64::from(at.1) + x / SIDE, f64::from(at.2) + y / SIDE);
    ((PI * (1.0 - 2.0 * ty / n)).sinh().atan().to_degrees(), tx / n * 360.0 - 180.0)
}

/// Las curvas de nivel: las normales, y las maestras con su altura.
fn contours(at: At, dem: &Patch, c: &Colors, svg: &mut String, names: &mut Vec<Label>) {
    const N: usize = 48;
    let each = match at.0 { ..=9 => return, 10 | 11 => 100.0, 12 | 13 => 50.0, 14 => 20.0, _ => 10.0 };
    let step = SIDE / N as f64;
    let h: Vec<f64> = (0..(N + 1) * (N + 1)).map(|i| {
        let p = place(at, (i % (N + 1)) as f64 * step, (i / (N + 1)) as f64 * step);
        if dem.has(p) { dem.height(p) } else { f64::NAN }
    }).collect();
    let (mut thin, mut thick) = (String::new(), String::new());
    let mut named = 0;
    for i in 0..N * N {
        let (cx, cy) = (i % N, i / N);
        let q = [(cx, cy), (cx + 1, cy), (cx + 1, cy + 1), (cx, cy + 1)];
        let e = q.map(|(x, y)| h[y * (N + 1) + x]);
        if e.iter().any(|v| v.is_nan()) {
            continue;
        }
        let (lo, hi) = e.iter().fold((f64::MAX, f64::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
        let mut n = (lo / each).floor() + 1.0;
        while n * each <= hi {
            let level = n * each + 1e-6;
            n += 1.0;
            if level < 1.0 {
                continue; // el mar
            }
            let cuts: Vec<(f64, f64)> = (0..4).filter_map(|s| {
                let (a, b) = (e[s], e[(s + 1) % 4]);
                if (a < level) == (b < level) {
                    return None;
                }
                let t = (level - a) / (b - a);
                let (p, r) = (q[s], q[(s + 1) % 4]);
                Some(((p.0 as f64 + (r.0 as f64 - p.0 as f64) * t) * step, (p.1 as f64 + (r.1 as f64 - p.1 as f64) * t) * step))
            }).collect();
            let master = ((level / each).round() as i64).rem_euclid(5) == 0;
            for pair in cuts.as_chunks::<2>().0 {
                let d = if master { &mut thick } else { &mut thin };
                let _ = write!(d, "M{:.1} {:.1}L{:.1} {:.1}", pair[0].0, pair[0].1, pair[1].0, pair[1].1);
            }
            // Algún número por cuadro, lejos del borde para que no se corte.
            if master && named < 3 && cuts.len() == 2 && (9..N - 9).contains(&cx) && (6..N - 6).contains(&cy) && (cx * 7 + cy * 13) % 29 == 0 {
                named += 1;
                let mut turn = (cuts[1].1 - cuts[0].1).atan2(cuts[1].0 - cuts[0].0).to_degrees();
                if turn.abs() > 90.0 {
                    turn -= 180.0 * turn.signum();
                }
                names.push(Label { text: format!("{level:.0}"), at: cuts[0], size: 9.5, turn, color: c.contour, style: "", rank: 900.0, peak: false, from: None });
            }
        }
    }
    let _ = write!(svg, r#"<g fill="none" stroke="{}" stroke-linecap="round"><path stroke-width=".6" opacity=".75" d="{thin}"/><path stroke-width="1.2" d="{thick}"/></g>"#, c.contour);
}

/// Dibuja un cuadro. `get` da los datos de otro; `dem`, el terreno de la ruta, para las curvas de nivel.
pub fn draw(at: At, topo: bool, theme: &str, dem: Option<&Patch>, get: &dyn Fn(At) -> Option<Arc<Tile>>) -> Option<String> {
    let c = colors(theme);
    let (from, tile) = nearest(at, get)?;
    let v = View::new(at, from);
    let z = v.z;
    let mut s = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256"><rect width="256" height="256" fill="{}"/>"##, c.land);
    let layer = |n: &str| tile.0.get(n).map(Vec::as_slice).unwrap_or_default();
    let fill = |s: &mut String, l: &[Feature], color: &dyn Fn(&Feature) -> Option<&'static str>, opacity: f64| {
        let mut by: BTreeMap<&str, String> = BTreeMap::new();
        for f in l.iter().filter(|f| f.shape == Shape::Area) {
            if let Some(k) = color(f) {
                by.entry(k).or_default().push_str(&v.path(f, 0.0));
            }
        }
        for (k, d) in by.iter().filter(|(_, d)| !d.is_empty()) {
            let _ = write!(s, r#"<path fill="{k}" fill-rule="evenodd" opacity="{opacity}" d="{d}"/>"#);
        }
    };
    fill(&mut s, layer("landcover"), &|f| Some(match f.get("class") { "wood" => c.wood, "grass" | "wetland" => c.grass, "farmland" => c.farm, "rock" | "sand" | "ice" => c.bare, _ => return None }), 1.0);
    fill(&mut s, layer("landuse"), &|f| match f.get("class") {
        "residential" | "suburb" | "neighbourhood" | "commercial" | "industrial" | "retail" | "quarter" => Some(c.town),
        "cemetery" | "pitch" | "playground" | "stadium" | "park" => Some(c.grass),
        "quarry" => Some(c.bare),
        _ => None,
    }, 0.9);
    let mut names = Vec::new();
    if topo && let Some(d) = dem {
        contours(at, d, c, &mut s, &mut names);
    }
    fill(&mut s, layer("water"), &|_| Some(c.water), 1.0);
    // La orilla, para que se vea dónde acaba.
    let shore: String = layer("water").iter().filter(|f| f.shape == Shape::Area).map(|f| v.path(f, 0.0)).collect();
    if !shore.is_empty() {
        let _ = write!(s, r#"<path fill="none" stroke="{}" stroke-width=".9" opacity=".45" d="{shore}"/>"#, c.water_text);
    }
    let line = |s: &mut String, d: &str, color: &str, w: f64, more: &str| {
        if !d.is_empty() {
            let _ = write!(s, r#"<path fill="none" stroke="{color}" stroke-width="{w:.2}" stroke-linecap="round" stroke-linejoin="round" {more} d="{d}"/>"#);
        }
    };
    let pick = |l: &[Feature], ok: &dyn Fn(&Feature) -> bool| l.iter().filter(|f| f.shape == Shape::Line && ok(f)).map(|f| v.path(f, 12.0)).collect::<String>();
    let ways = layer("waterway");
    line(&mut s, &pick(ways, &|f| f.get("class") == "river"), c.water, grow(z, (8.0, 0.8), (17.0, 7.0)), "");
    if z >= 11.5 {
        line(&mut s, &pick(ways, &|f| f.get("class") != "river" && f.get("brunnel") != "tunnel"), c.water, grow(z, (12.0, 0.7), (17.0, 3.0)), "");
    }
    if z >= 14.0 {
        fill(&mut s, layer("building"), &|_| Some(c.building), 1.0);
    }
    line(&mut s, &pick(layer("boundary"), &|f| f.get("admin_level") == "2" && f.get("maritime") != "1"), c.border, 1.6, r#"stroke-dasharray="9 3 2 3" opacity=".8""#);

    let roads = layer("transportation");
    let open = |f: &Feature| f.get("brunnel") != "tunnel";
    if z >= 12.0 {
        let w = grow(z, (12.0, 0.6), (17.0, 2.2)) * if topo { 1.25 } else { 1.0 };
        // Las pistas, de trazo largo; las sendas, de puntos.
        line(&mut s, &pick(roads, &|f| f.get("class") == "track" && open(f)), c.path, w, &format!(r#"opacity=".8" stroke-dasharray="{:.1} {:.1}""#, w * 5.0, w * 2.2));
        line(&mut s, &pick(roads, &|f| f.get("class") == "path" && open(f) && (z >= 14.0 || topo)), c.path, w, &format!(r#"stroke-dasharray="{:.1} {:.1}""#, w * 1.6, w * 2.0));
    }
    let rails = pick(roads, &|f| f.get("class") == "rail" && open(f));
    if z >= 10.0 {
        line(&mut s, &rails, c.rail, grow(z, (10.0, 0.8), (17.0, 3.0)), "");
        line(&mut s, &rails, c.land, grow(z, (10.0, 0.4), (17.0, 1.8)), r#"stroke-dasharray="6 6""#);
    }
    let kinds = ["service", "minor", "busway", "tertiary", "secondary", "primary", "trunk", "motorway"];
    let mut drawn: Vec<(String, usize, f64)> = Vec::new();
    for k in kinds {
        let (color, zoom, a, b) = road(k).unwrap_or((3, 99.0, 1.0, 1.0));
        if z >= zoom {
            drawn.push((pick(roads, &|f| f.get("class") == k), color, grow(z, (7.0, a), (18.0, b))));
        }
    }
    // Primero todos los bordes: así los cruces quedan limpios.
    for (d, _, w) in drawn.iter().filter(|d| d.2 > 1.0) {
        line(&mut s, d, c.edge, w + grow(z, (10.0, 0.9), (17.0, 2.0)), "");
    }
    for (d, color, w) in &drawn {
        line(&mut s, d, c.roads[*color], *w, "");
    }

    // Los rótulos se colocan mirando también los cuadros de al lado: los que caen en medio salen enteros en los dos.
    let edge = 1i64 << at.0;
    let mut seen = Vec::new();
    for (dx, dy) in (-1..=1i64).flat_map(|x| (-1..=1i64).map(move |y| (x, y))) {
        let (x, y) = (i64::from(at.1) + dx, i64::from(at.2) + dy);
        if x < 0 || y < 0 || x >= edge || y >= edge {
            continue;
        }
        if let Some((f, t)) = nearest((at.0, x as u32, y as u32), get)
            && !seen.contains(&f)
        {
            seen.push(f);
            labels(&t, &View::new(at, f), topo, c, &mut names);
        }
    }
    names.retain(|l| l.at.0 > -SIDE && l.at.0 < 2.0 * SIDE && l.at.1 > -SIDE && l.at.1 < 2.0 * SIDE);
    // El orden no puede depender del cuadro: si no, un rótulo saldría en uno y no en el de al lado.
    names.sort_by(|a, b| a.rank.total_cmp(&b.rank).then_with(|| a.text.cmp(&b.text)).then_with(|| a.at.0.total_cmp(&b.at.0)));
    // Lo ocupado por cada rótulo puesto: esquina, otra esquina y su rango.
    let mut taken: Vec<Taken> = Vec::new();
    let mut texts = String::new();
    for (i, l) in names.iter().enumerate() {
        let (w, h) = l.half();
        let near = |t: &((f64, f64), (f64, f64), usize)| {
            let gap = if names[t.2].text == l.text { 130.0 } else { 3.0 }; // el mismo nombre, no tan seguido
            (t.0.0 - l.at.0).abs() < t.1.0 + w + gap && (t.0.1 - l.at.1).abs() < t.1.1 + h + gap.min(60.0)
        };
        if taken.iter().any(near) {
            continue;
        }
        // Solo los que caben enteros: el cuadro de al lado no siempre ve los mismos, y saldrían cortados.
        if l.from.is_some() && (l.at.0 - w < 1.0 || l.at.0 + w > SIDE - 1.0 || l.at.1 - h < 1.0 || l.at.1 + h > SIDE - 1.0) {
            continue;
        }
        taken.push((l.at, (w, h), i));
        if l.at.0 + w < -4.0 || l.at.0 - w > SIDE + 4.0 || l.at.1 + h < -14.0 || l.at.1 - h > SIDE + 14.0 {
            continue;
        }
        if l.peak {
            let _ = write!(texts, r#"<path d="M{:.1} {:.1}l4 7h-8z" fill="{}" stroke="{}" stroke-width="1"/>"#, l.at.0, l.at.1 - 15.0, c.path, c.halo);
        }
        let turn = if l.turn == 0.0 { String::new() } else { format!(r#" transform="rotate({:.0} {:.1} {:.1})""#, l.turn, l.at.0, l.at.1) };
        let _ = write!(texts, r#"<text x="{:.1}" y="{:.1}" font-size="{:.1}" fill="{}" style="{}"{turn}>{}</text>"#, l.at.0, l.at.1, l.size, l.color, l.style, escape(&l.text));
    }
    let _ = write!(s, r#"<g font-family="Segoe UI,Roboto,Arial,sans-serif" text-anchor="middle" dominant-baseline="central" paint-order="stroke" stroke="{}" stroke-width="2.6" stroke-linejoin="round">{texts}</g></svg>"#, c.halo);
    Some(s)
}


type Taken = ((f64, f64), (f64, f64), usize);

#[cfg(test)]
mod tests {
    use super::*;

    fn num(mut n: u64) -> Vec<u8> {
        let mut o = vec![];
        while n >= 0x80 {
            o.push(n as u8 | 0x80);
            n >>= 7;
        }
        o.push(n as u8);
        o
    }

    fn field(n: u64, b: &[u8]) -> Vec<u8> {
        [num(n << 3 | 2), num(b.len() as u64), b.to_vec()].concat()
    }

    /// Un cuadro con una carretera que lo cruza y un pueblo en el centro.
    fn sample() -> Vec<u8> {
        let zig = |n: i64| num(((n << 1) ^ (n >> 63)) as u64);
        let layer = |name: &str, shape: u64, geo: Vec<u8>, class: &str, town: &str| {
            let f = [field(2, &[0, 0, 1, 1]), num(3 << 3), num(shape), field(4, &geo)].concat();
            field(3, &[field(1, name.as_bytes()), field(2, &f), field(3, b"class"), field(3, b"name"), field(4, &field(1, class.as_bytes())), field(4, &field(1, town.as_bytes()))].concat())
        };
        let road = [num(1 << 3 | 1), zig(0), zig(2048), num(1 << 3 | 2), zig(4096), zig(0)].concat();
        [layer("transportation", 2, road, "primary", ""), layer("place", 1, [num(1 << 3 | 1), zig(2048), zig(2048)].concat(), "village", "Edale & Hope")].concat()
    }

    #[test]
    fn reads_and_draws() {
        let t = Arc::new(parse(&sample()).unwrap());
        assert_eq!(t.0["transportation"][0].parts, [[(0, 2048), (4096, 2048)]]);
        let s = draw((14, 8109, 5309), false, "claro", None, &|a| (a == (14, 8109, 5309)).then(|| t.clone())).unwrap();
        assert!(s.contains("M0.0 128.0L256.0 128.0") && s.contains("Edale &amp; Hope") && s.contains(LIGHT.roads[1]));
        assert!(parse(&sample()[..20]).is_none() && parse(&[0xff; 12]).is_none());
    }

    #[test]
    fn closer_than_the_data() {
        // En el nivel 16 se ve un cuarto de cuarto: la carretera cae en el borde de arriba del cuadro de abajo.
        let t = Arc::new(parse(&sample()).unwrap());
        assert_eq!(source((16, 8109 * 4 + 1, 5309 * 4 + 2)), (14, 8109, 5309));
        let s = draw((16, 8109 * 4 + 1, 5309 * 4 + 2), true, "", None, &|a| (a == (14, 8109, 5309)).then(|| t.clone())).unwrap();
        assert!(s.contains("M-256.0 0.0L768.0 0.0"), "{s}");
    }

    #[test]
    fn contour_lines() {
        let dem = Patch { at: [53.0, -2.0, 54.0, -1.0], w: 50, h: 50, data: (0..2500).map(|i| (i % 50) as f32 * 40.0).collect() };
        let mut s = String::new();
        contours((14, 8109, 5309), &dem, &LIGHT, &mut s, &mut vec![]);
        assert!(s.matches('M').count() > 40, "una ladera tiene curvas");
        s.clear();
        contours((8, 126, 82), &dem, &LIGHT, &mut s, &mut vec![]);
        assert!(s.is_empty(), "de lejos no se distinguen");
    }
}
