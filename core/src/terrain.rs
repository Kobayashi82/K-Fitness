//! Las cuentas para preparar una ruta nueva: su perfil, los pueblos por los que pasa, el relieve del fondo y qué cuadros de
//! los mapas hacen falta. Lo mismo que hacen scripts/alturas.py, relieve_mapa.py y mapas.py con las del programa. Los
//! datos los baja `app/src/newroute.rs`.

use std::{collections::BTreeSet, f64::consts::PI};

use crate::made::{Point, meters};

/// Sur, oeste, norte y este.
pub type Bounds = [f64; 4];
/// Nivel, columna y fila de un cuadro de los mapas.
pub type Tile = (u32, u32, u32);

/// Un trozo del modelo del terreno: la primera fila es la del norte.
pub struct Patch {
    pub at: Bounds,
    pub w: usize,
    pub h: usize,
    pub data: Vec<f32>,
}

impl Patch {
    pub fn has(&self, p: Point) -> bool {
        p.0 >= self.at[0] && p.0 <= self.at[2] && p.1 >= self.at[1] && p.1 <= self.at[3]
    }

    /// Altura en un punto, suavizada entre las 16 casillas de alrededor.
    pub fn height(&self, p: Point) -> f64 {
        let [s, o, n, e] = self.at;
        let y = (n - p.0) / (n - s) * self.h as f64 - 0.5;
        let x = (p.1 - o) / (e - o) * self.w as f64 - 0.5;
        let cell = |i: i64, j: i64| f64::from(self.data[i.clamp(0, self.h as i64 - 1) as usize * self.w + j.clamp(0, self.w as i64 - 1) as usize]);
        let (i, j) = (y.floor() as i64, x.floor() as i64);
        let c = |t: f64, v: [f64; 4]| v[1] + 0.5 * t * (v[2] - v[0] + t * (2.0 * v[0] - 5.0 * v[1] + 4.0 * v[2] - v[3] + t * (3.0 * (v[1] - v[2]) + v[3] - v[0])));
        let row = |i: i64| c(x - j as f64, [cell(i, j - 1), cell(i, j), cell(i, j + 1), cell(i, j + 2)]);
        c(y - i as f64, [row(i - 1), row(i), row(i + 1), row(i + 2)])
    }
}

/// Altura en un punto. Donde el IGN no tiene dato (el mar, u otro país) pone 0 o menos: ahí, la del segundo modelo.
pub fn height(ign: &[Patch], other: &[Patch], p: Point) -> f64 {
    let look = |l: &[Patch]| l.iter().find(|q| q.has(p)).map_or(0.0, |q| q.height(p));
    let h = look(ign);
    if h > 0.3 { h } else { look(other).max(0.0) }
}

/// Lo que se ve con el mapa entero, en el PC y en el móvil (igual que `plano` en ui/src/Mapa.tsx), y algo más.
pub fn frame(line: &[Point]) -> Bounds {
    let span = |f: fn(&Point) -> f64| line.iter().map(f).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
    let ((y0, y1), (lo0, lo1)) = (span(|p| p.0), span(|p| p.1));
    let k = ((y0 + y1) / 2.0).to_radians().cos();
    let (x0, x1) = (lo0 * k, lo1 * k);
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for tall in [560.0, 900.0] {
        let s = f64::min(840.0 / (x1 - x0).max(1e-6), (tall - 160.0) / (y1 - y0).max(1e-6));
        let h = f64::max(380.0, (y1 - y0) * s + 160.0);
        let (mx, my) = ((1000.0 / s - (x1 - x0)) / 2.0, (h / s - (y1 - y0)) / 2.0);
        b = [b[0].min(y0 - my), b[1].min((x0 - mx) / k), b[2].max(y1 + my), b[3].max((x1 + mx) / k)];
    }
    let (dy, dx) = ((b[2] - b[0]) * 0.04, (b[3] - b[1]) * 0.3);
    [b[0] - dy, b[1] - dx, b[2] + dy, b[3] + dx]
}

/// Tamaño de la imagen del relieve y los metros de cada píxel. Más fina que el modelo no da más.
pub fn picture(b: Bounds) -> (usize, usize, f64) {
    let k = ((b[0] + b[2]) / 2.0).to_radians().cos();
    let wide = (b[3] - b[1]) * k * 111_200.0;
    let w = (wide / 9.0).clamp(600.0, 2400.0).round();
    (w as usize, (w * (b[2] - b[0]) / ((b[3] - b[1]) * k)).round().max(1.0) as usize, wide / w)
}

/// Las alturas de la imagen, promediando donde el modelo es más fino que ella.
pub fn grid(b: Bounds, w: usize, h: usize, at: impl Fn(Point) -> f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            out.push([(0.25, 0.25), (0.25, 0.75), (0.75, 0.25), (0.75, 0.75)].iter().map(|(dy, dx)| at((b[2] - (b[2] - b[0]) * (y as f64 + dy) / h as f64, b[1] + (b[3] - b[1]) * (x as f64 + dx) / w as f64))).sum::<f64>() / 4.0);
        }
    }
    out
}

/// Luces y sombras, en grises: se mezclan con el color del tema, y el gris medio lo deja igual. `m`, metros por píxel.
pub fn shade(h: &[f64], w: usize, m: f64) -> Vec<u8> {
    let rows = h.len() / w;
    let mut s = h.to_vec();
    s.sort_by(f64::total_cmp);
    let part = |p: f64| s[((s.len() - 1) as f64 * p) as usize];
    let (lo, hi) = (part(0.01), part(0.995));
    let tall = (hi - lo).max(1.0);
    let steep = 1.5 * f64::max(1.0, m / 11.0).powf(0.45);
    let mut out = Vec::with_capacity(h.len());
    for y in 0..rows {
        for x in 0..w {
            let c = |y: usize, x: usize| h[y * w + x];
            let here = c(y, x);
            if here <= 0.3 {
                out.push((127.5 - 127.5 * 0.3) as u8); // el mar, liso y más oscuro
                continue;
            }
            let (x0, x1, y0, y1) = (x.saturating_sub(1), (x + 1).min(w - 1), y.saturating_sub(1), (y + 1).min(rows - 1));
            let gx = (c(y, x1) - c(y, x0)) / ((x1 - x0).max(1) as f64 * m);
            let gy = (c(y1, x) - c(y0, x)) / ((y1 - y0).max(1) as f64 * m);
            let (slope, face) = ((steep * gx.hypot(gy)).atan(), gy.atan2(-gx));
            let sun = |az: f64, up: f64| {
                let (z, a) = ((90.0 - up).to_radians(), (450.0 - az).to_radians());
                z.cos() * slope.cos() + z.sin() * slope.sin() * (a - face).cos() - up.to_radians().sin()
            };
            let light = 0.62 * sun(315.0, 42.0) + 0.2 * sun(270.0, 50.0) + 0.18 * sun(0.0, 50.0);
            let mut v = light * 0.95 + (((here - lo) / tall).clamp(0.0, 1.0) - 0.45) * 0.2;
            let grad = gx.hypot(gy) * m + 1e-3;
            for (each, force) in [(100.0, if m < 25.0 { 0.05 } else { 0.0 }), (500.0, if m < 45.0 { 0.1 } else { 0.0 })] {
                if grad > 0.2 {
                    let far = ((here / each) - (here / each).round()).abs() * each / grad; // píxeles hasta la curva de nivel
                    v += force * (1.2 - far).clamp(0.0, 1.0);
                }
            }
            let v = if v < 0.0 { v.max(-0.62) } else { (v * 0.75).min(0.42) };
            out.push((127.5 + 127.5 * v).round() as u8);
        }
    }
    out
}

/// Un punto cada 50 m: kilómetro y sitio.
pub fn samples(line: &[(f64, Point)]) -> Vec<(f64, Point)> {
    let len = line.last().map_or(0.0, |p| p.0);
    let mut ks: Vec<f64> = (0..=(len * 20.0) as usize).map(|k| k as f64 / 20.0).collect();
    if len - ks[ks.len() - 1] > 0.001 {
        ks.push(len);
    }
    let mut i = 0;
    ks.into_iter().map(|k| {
        while i + 2 < line.len() && line[i + 1].0 < k {
            i += 1;
        }
        let (a, b) = (line[i], line[(i + 1).min(line.len() - 1)]);
        let t = if b.0 > a.0 { ((k - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
        (k, (a.1.0 + (b.1.0 - a.1.0) * t, a.1.1 + (b.1.1 - a.1.1) * t))
    }).collect()
}

/// Trozos del modelo que hacen falta para el perfil, con su detalle entero.
pub fn along(points: &[(f64, Point)]) -> Vec<Bounds> {
    let mut out: Vec<Bounds> = Vec::new();
    for (_, p) in points {
        match out.last_mut() {
            Some(b) if b[2].max(p.0) - b[0].min(p.0) < 0.09 && b[3].max(p.1) - b[1].min(p.1) < 0.09 => *b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)],
            _ => out.push([p.0, p.1, p.0, p.1]),
        }
    }
    out.into_iter().map(|b| [b[0] - 0.003, b[1] - 0.003, b[2] + 0.003, b[3] + 0.003]).collect()
}

/// Solo los puntos que hacen falta para no apartarse más de 2 m.
pub fn profile(h: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if h.len() < 2 {
        return h.to_vec();
    }
    let mut keep = vec![false; h.len()];
    (keep[0], keep[h.len() - 1]) = (true, true);
    let mut todo = vec![(0, h.len() - 1)];
    while let Some((a, b)) = todo.pop() {
        let off = |n: usize| (h[n].1 - (h[a].1 + (h[b].1 - h[a].1) * (h[n].0 - h[a].0) / (h[b].0 - h[a].0).max(1e-9))).abs();
        if let Some(n) = (a + 1..b).max_by(|x, y| off(*x).total_cmp(&off(*y)))
            && off(n) > 2.0
        {
            keep[n] = true;
            todo.extend([(a, n), (n, b)]);
        }
    }
    h.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| (p.0, p.1.round())).collect()
}

/// Metros hasta el camino, y el kilómetro en que se pasa más cerca.
fn near(p: Point, line: &[(f64, Point)]) -> (f64, f64) {
    let k = p.0.to_radians().cos();
    let xy = |q: Point| ((q.1 - p.1) * 111_200.0 * k, (q.0 - p.0) * 111_200.0);
    line.windows(2).map(|w| {
        let ((ax, ay), (bx, by)) = (xy(w[0].1), xy(w[1].1));
        let (dx, dy) = (bx - ax, by - ay);
        let l = dx * dx + dy * dy;
        let t = if l > 0.0 { (-(ax * dx + ay * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        ((ax + t * dx).hypot(ay + t * dy), w[0].0 + t * (w[1].0 - w[0].0))
    }).fold((f64::MAX, 0.0), |a, b| if b.0 < a.0 { b } else { a })
}

/// Los pueblos por los que se pasa, además de las paradas. `geonames`, el archivo de un país de geonames.org.
pub fn places(geonames: &str, line: &[(f64, Point)], stops: &[(String, f64)]) -> Vec<(String, f64)> {
    let towns = ["PPLC", "PPLA", "PPLA2", "PPLA3", "PPL", "PPLL"];
    let around = line.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, (_, p)| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
    let mut found: Vec<(u8, i64, f64, &str, f64)> = geonames.lines().filter_map(|l| {
        let c: Vec<&str> = l.split('\t').collect();
        let (name, class) = (*c.get(1)?, *c.get(7)?);
        if c[6] != "P" && !["FRM", "FRMT", "PASS", "CH", "MSTY", "LCTY", "HSE", "HSEC", "RUIN", "CSTL", "BDG"].contains(&class) {
            return None;
        }
        let p: Point = (c[4].parse().ok()?, c[5].parse().ok()?);
        if p.0 < around[0] - 0.01 || p.0 > around[2] + 0.01 || p.1 < around[1] - 0.01 || p.1 > around[3] + 0.01 {
            return None;
        }
        let people: i64 = c.get(14).and_then(|n| n.parse().ok()).unwrap_or(0);
        // Un pueblo se da por pasado desde más lejos que un cortijo o un paraje.
        let (order, reach) = if class.starts_with("PPLA") || people > 0 { (0, 800.0) } else if towns.contains(&class) { (1, 500.0) } else { (2, 250.0) };
        let (d, km) = near(p, line);
        (d <= reach).then_some((order, -people, d, name, km))
    }).collect();
    found.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
    // Primero los más grandes, sin amontonarlos ni repetir las paradas.
    let len = stops.last().map_or(0.0, |s| s.1);
    let mut taken: Vec<(String, f64)> = stops.to_vec();
    let mut out: Vec<(String, f64)> = Vec::new();
    for (order, _, _, name, km) in found {
        let low = name.to_lowercase();
        let gap = if order <= 1 { 1.5 } else { 2.5 };
        if taken.iter().all(|(n, k)| (km - k).abs() >= gap && !n.to_lowercase().contains(&low) && !low.contains(&n.to_lowercase())) {
            taken.push((name.into(), km));
            let km = (km * 10.0).round() / 10.0;
            if km > 0.0 && km < len {
                out.push((name.into(), km));
            }
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

/// Hasta qué nivel llegan los mapas de una ruta: en las cortas, uno más.
pub fn finest(len: f64) -> u32 {
    if len <= 60.0 { 17 } else { 16 }
}

fn tile_at(p: Point, z: u32) -> Point {
    let n = f64::from(1u32 << z);
    ((p.1 + 180.0) / 360.0 * n, (1.0 - p.0.to_radians().tan().asinh() / PI) / 2.0 * n)
}

/// Los cuadros que hacen falta: el recuadro entero con poco detalle y, con mucho, una franja a los lados del camino.
pub fn tiles(line: &[Point], len: f64) -> BTreeSet<(u32, u32, u32)> {
    let [s, o, n, e] = frame(line);
    let mut out = BTreeSet::new();
    for z in 7..=12 {
        let ((x0, y0), (x1, y1)) = (tile_at((n, o), z), tile_at((s, e), z));
        for x in x0 as u32..=x1 as u32 {
            out.extend((y0 as u32..=y1 as u32).map(|y| (z, x, y)));
        }
        if x1 - x0 > 9.0 {
            break;
        }
    }
    for (z, km) in [(11, 20.0), (12, 10.0), (13, 6.0), (14, 4.0), (15, 2.0), (16, 1.0), (17, 0.7)] {
        if z > finest(len) {
            continue;
        }
        for w in line.windows(2) {
            let ((ax, ay), (bx, by)) = (tile_at(w[0], z), tile_at(w[1], z));
            let m = km * 1000.0 / (40_075_017.0 * w[0].0.to_radians().cos() / f64::from(1u32 << z));
            let steps = ((ax - bx).abs().max((ay - by).abs()) * 4.0) as usize + 1;
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                let (x, y) = (ax + (bx - ax) * t, ay + (by - ay) * t);
                for i in (x - m) as u32..=(x + m) as u32 {
                    out.extend(((y - m) as u32..=(y + m) as u32).map(|j| (z, i, j)));
                }
            }
        }
    }
    out
}

// ---- Las alturas por cuadros, para el mapa en 3D ----

/// Muestras de lado de un cuadro de alturas: 128 casillas y una más alrededor, para que la luz case con la del de al lado.
pub const GROUND_SIDE: usize = 131;
/// Hasta qué nivel: son unos 30 m por casilla, lo que da el modelo. Más cerca, solo es más fina la foto.
pub const GROUND_DEEPEST: u32 = 13;

/// Los cuadros de alturas de una ruta: los mismos que los de los mapas, y los del fondo.
pub fn ground_tiles(line: &[Point]) -> BTreeSet<Tile> {
    let mut out: BTreeSet<Tile> = tiles(line, f64::MAX).into_iter().filter(|t| t.0 <= GROUND_DEEPEST).collect();
    out.extend(far_tiles(line));
    out
}

/// Lo que se ve a lo lejos: hasta unos 70 km alrededor, con poco detalle.
pub fn far_tiles(line: &[Point]) -> BTreeSet<Tile> {
    let b = line.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
    let (dy, dx) = (0.63, 0.63 / b[0].to_radians().cos());
    let mut out = BTreeSet::new();
    for z in 7..=9 {
        let ((x0, y0), (x1, y1)) = (tile_at((b[2] + dy, b[1] - dx), z), tile_at((b[0] - dy, b[3] + dx), z));
        for x in x0 as u32..=x1 as u32 {
            out.extend((y0 as u32..=y1 as u32).map(|y| (z, x, y)));
        }
    }
    out
}

/// Un punto de un cuadro: `x` e `y` van de 0 a 1 desde su esquina de arriba a la izquierda.
fn inside((z, tx, ty): Tile, x: f64, y: f64) -> Point {
    let n = f64::from(1u32 << z);
    ((PI * (1.0 - 2.0 * (f64::from(ty) + y) / n)).sinh().atan().to_degrees(), (f64::from(tx) + x) / n * 360.0 - 180.0)
}

pub fn tile_bounds(t: Tile) -> Bounds {
    let ((n, o), (s, e)) = (inside(t, 0.0, 0.0), inside(t, 1.0, 1.0));
    [s, o, n, e]
}

/// Las alturas de un cuadro, por filas desde el norte. Cada una es la media de su casilla, que quita el ruido del modelo.
pub fn ground(t: Tile, at: impl Fn(Point) -> f64) -> Vec<f64> {
    const CELLS: f64 = (GROUND_SIDE - 3) as f64;
    let mut out = Vec::with_capacity(GROUND_SIDE * GROUND_SIDE);
    for y in 0..GROUND_SIDE {
        for x in 0..GROUND_SIDE {
            out.push([(-0.25, -0.25), (-0.25, 0.25), (0.25, -0.25), (0.25, 0.25)].iter().map(|(dy, dx)| at(inside(t, (x as f64 - 1.0 + dx) / CELLS, (y as f64 - 1.0 + dy) / CELLS))).sum::<f64>() / 4.0);
        }
    }
    out
}

/// En cuartos de metro, cada una como lo que se aparta de lo que dirían las de al lado, y los bytes altos aparte: comprimido
/// se queda en la tercera parte. Se deshace en `ui/src/mapa3d/alturas.ts`.
pub fn pack(h: &[f64]) -> Vec<u8> {
    let v: Vec<i16> = h.iter().map(|m| (m * 4.0).round().clamp(-2000.0, 32000.0) as i16).collect();
    let (mut low, mut high) = (Vec::with_capacity(v.len() * 2), Vec::with_capacity(v.len()));
    for (i, here) in v.iter().enumerate() {
        let (x, y) = (i % GROUND_SIDE, i / GROUND_SIDE);
        let of = |ok: bool, back: usize| if ok { v[i - back] } else { 0 };
        let (left, up, both) = (of(x > 0, 1), of(y > 0, GROUND_SIDE), of(x > 0 && y > 0, GROUND_SIDE + 1));
        let d = here.wrapping_sub(left).wrapping_sub(up).wrapping_add(both);
        let [a, b] = ((d << 1) ^ (d >> 15)).to_le_bytes();
        low.push(a);
        high.push(b);
    }
    low.extend(high);
    low
}

/// Lo que se anda por un trazado, en kilómetros.
pub fn length(line: &[Point]) -> f64 {
    line.windows(2).map(|w| meters(w[0], w[1])).sum::<f64>() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{made::with_km, walk};

    #[test]
    fn the_frame_is_the_one_of_the_pictures() {
        // ui/src/mapas.json lo sacó relieve_mapa.py con las mismas cuentas.
        let r = walk::route("alpujarra").unwrap();
        let b = frame(&r.legs.concat());
        for (a, b) in b.iter().zip([36.89481, -3.58479, 37.02434, -3.15594]) {
            assert!((a - b).abs() < 2e-4, "{a} {b}");
        }
        let (w, h, m) = picture(b);
        assert!(w == 2400 && (900..915).contains(&h) && (15.0..17.0).contains(&m));
    }

    #[test]
    fn tiles_are_the_ones_of_the_script() {
        let r = walk::route("mulhacen").unwrap();
        let t = tiles(&r.legs.concat(), r.len());
        let n = |z| t.iter().filter(|t| t.0 == z).count();
        // scripts/mapas.py --cuenta
        assert!(n(15).abs_diff(116) < 6 && n(17).abs_diff(569) < 20, "{} {}", n(15), n(17));
    }

    #[test]
    fn heights_by_tiles() {
        let r = walk::route("alpujarra").unwrap();
        let line = r.legs.concat();
        let g = ground_tiles(&line);
        // Con lo del fondo, entero alrededor; y el detalle, pegado al camino.
        assert!(g.iter().all(|t| (7..=13).contains(&t.0)) && g.iter().filter(|t| t.0 == 13).count() < 90);
        assert!(far_tiles(&line).is_subset(&g));
        for p in line.iter().step_by(20) {
            let (x, y) = tile_at(*p, 13);
            let t = (13, x as u32, y as u32);
            let b = tile_bounds(t);
            assert!(g.contains(&t) && p.0 >= b[0] && p.0 <= b[2] && p.1 >= b[1] && p.1 <= b[3]);
        }
        // Una cuesta: las del borde de un cuadro son las mismas que las del de al lado.
        let slope = |p: Point| (p.0 - 36.0) * 1000.0 + (p.1 + 4.0) * 300.0;
        let (a, b) = (ground((13, 4019, 3187), slope), ground((13, 4020, 3187), slope));
        assert_eq!(a.len(), GROUND_SIDE * GROUND_SIDE);
        for y in 0..GROUND_SIDE {
            assert!((a[y * GROUND_SIDE + 129] - b[y * GROUND_SIDE + 1]).abs() < 1e-6);
        }
        // Se deshace como lo hace la página.
        let packed = pack(&a);
        let n = a.len();
        let mut v = vec![0i16; n];
        for i in 0..n {
            let z = u16::from_le_bytes([packed[i], packed[n + i]]);
            let d = (z >> 1) as i16 ^ -((z & 1) as i16);
            let (x, y) = (i % GROUND_SIDE, i / GROUND_SIDE);
            let of = |ok: bool, back: usize| if ok { v[i - back] } else { 0 };
            v[i] = d.wrapping_add(of(x > 0, 1)).wrapping_add(of(y > 0, GROUND_SIDE)).wrapping_sub(of(x > 0 && y > 0, GROUND_SIDE + 1));
        }
        assert!(v.iter().zip(&a).all(|(v, a)| (f64::from(*v) / 4.0 - a).abs() <= 0.126));
    }

    #[test]
    fn heights_between_cells() {
        let p = Patch { at: [0.0, 0.0, 1.0, 1.0], w: 10, h: 10, data: (0..100).map(|i| (i % 10) as f32 * 10.0 + 100.0).collect() };
        assert!((p.height((0.5, 0.5)) - 145.0).abs() < 0.01);
        assert!(height(&[p], &[], (2.0, 2.0)) == 0.0);
    }

    #[test]
    fn samples_and_profile() {
        let line = [(0.0, (36.0, -3.0)), (1.0, (36.01, -3.0))];
        let s = samples(&line);
        assert!(s.len() == 21 && (s[10].1.0 - 36.005).abs() < 1e-9 && along(&s).len() == 1);
        let h: Vec<_> = s.iter().map(|(k, _)| (*k, 100.0 + k * 50.0)).collect();
        assert_eq!(profile(&h), [(0.0, 100.0), (1.0, 150.0)]);
    }

    #[test]
    fn towns_on_the_way() {
        let r = walk::route("alpujarra").unwrap();
        let line = with_km(&r.stops, &r.legs);
        let p = line.iter().find(|p| p.0 > 15.0).unwrap().1;
        let row = |name: &str, class: &str, at: Point, people: i64| format!("1\t{name}\t{name}\t\t{}\t{}\tP\t{class}\tES\t\t\t\t\t\t{people}\t\t\t\t", at.0, at.1);
        let g = [row("Pueblo", "PPL", p, 300), row("Al lado", "PPL", (p.0 + 0.001, p.1), 10), row("Lejos", "PPL", (p.0 - 0.03, p.1), 900), row("Cáñar", "PPLA3", p, 999)].join("\n");
        let l = places(&g, &line, &r.stops);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].0, "Pueblo");
    }

    #[test]
    fn light_from_the_north_west() {
        // Una ladera que mira al noroeste, clara; al sureste, oscura; y el mar.
        let hill = |s: f64| (0..100).map(|i| 1000.0 + s * ((i / 10) + (i % 10)) as f64 * 10.0).collect::<Vec<_>>();
        assert!(shade(&hill(1.0), 10, 25.0)[55] > 140 && shade(&hill(-1.0), 10, 25.0)[55] < 100);
        assert_eq!(shade(&[0.0; 100], 10, 25.0)[0], 89);
    }
}
