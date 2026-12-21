//! Lo que se está haciendo, a partir de los puntos del cuerpo que saca una cámara: contar repeticiones y saber si se anda.
//!
//! Los puntos son los de MediaPipe (los da la carpeta `pose`), de 0 a 1 sobre el ancho y el alto de la imagen, más lo que
//! se ven. `wide` es el ancho de la imagen entre su alto.

pub type Body = [[f32; 3]; 33];

const SEEN: f32 = 0.5;
pub(crate) const SHOULDERS: [usize; 2] = [11, 12];
pub(crate) const HIPS: [usize; 2] = [23, 24];
pub(crate) const KNEES: [usize; 2] = [25, 26];
pub(crate) const ANKLES: [usize; 2] = [27, 28];

pub(crate) fn at(b: &Body, i: usize, wide: f32) -> Option<(f32, f32)> {
    (b[i][2] > SEEN).then_some((b[i][0] * wide, b[i][1]))
}

pub(crate) fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Las piernas en 3D, en metros (x a la derecha de la imagen, y hacia abajo, z hacia el fondo): caderas, rodillas y tobillos.
/// Solo las dan los modelos de la gráfica (`kfitness_pose::Solids`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Legs {
    pub hips: [[f32; 3]; 2],
    pub knees: [[f32; 3]; 2],
    pub ankles: [[f32; 3]; 2],
    /// De las caderas a los hombros.
    pub trunk: [f32; 3],
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Grados entre dos direcciones en 3D.
fn between(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    (dot(a, b) / (dot(a, a) * dot(b, b)).sqrt().max(1e-6)).clamp(-1.0, 1.0).acos().to_degrees()
}

impl Legs {
    pub fn of(s: &Solid) -> Self {
        let mid = |j: [usize; 2]| [0, 1, 2].map(|k| (s[j[0]][k] + s[j[1]][k]) / 2.0);
        Self { hips: HIPS.map(|i| s[i]), knees: KNEES.map(|i| s[i]), ankles: ANKLES.map(|i| s[i]), trunk: minus(mid(SHOULDERS), mid(HIPS)) }
    }

    /// Lo que se separa cada muslo de `down`, hacia donde cuelga: 0 de pie, 90 horizontal.
    pub fn thighs(&self, down: [f32; 3]) -> [f32; 2] {
        [0, 1].map(|i| between(minus(self.knees[i], self.hips[i]), down))
    }

    /// Lo que se inclina el tronco.
    pub fn lean(&self, down: [f32; 3]) -> f32 {
        180.0 - between(self.trunk, down)
    }

    /// Lo que se doblan las rodillas, de media: 0, rectas.
    pub fn knees(&self) -> f32 {
        [0, 1].map(|i| between(minus(self.knees[i], self.hips[i]), minus(self.ankles[i], self.knees[i]))).iter().sum::<f32>() / 2.0
    }

    /// Lo que se separan las rodillas, sobre lo que se separan los pies, de un lado a otro del cuerpo.
    pub fn knock(&self, down: [f32; 3]) -> Option<f32> {
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let u = minus(self.hips[0], self.hips[1]);
        let t = dot(u, down);
        let u = [0, 1, 2].map(|k| u[k] - down[k] * t);
        let feet = dot(minus(self.ankles[0], self.ankles[1]), u);
        (feet > 0.15 * dot(u, u).sqrt()).then(|| dot(minus(self.knees[0], self.knees[1]), u) / feet)
    }

    /// De pie, con las dos piernas rectas: hacia dónde cuelgan, o sea, dónde está el suelo para esa cámara.
    pub fn down(&self) -> Option<[f32; 3]> {
        let straight = |i: usize| 180.0 - between(minus(self.knees[i], self.hips[i]), minus(self.ankles[i], self.knees[i]));
        let d = minus([0, 1, 2].map(|k| self.ankles[0][k] + self.ankles[1][k]), [0, 1, 2].map(|k| self.hips[0][k] + self.hips[1][k]));
        (straight(0) > 150.0 && straight(1) > 150.0 && self.lean(d) < 25.0).then_some(d)
    }

    /// Sentado, los muslos van horizontales (medido en su silla: 80-116 grados; de pie, también echado sobre la mesa, 14-35).
    pub fn standing(&self) -> bool {
        let [l, r] = self.thighs([0.0, 1.0, 0.0]);
        l < 50.0 && r < 50.0
    }
}

/// Los mismos 33 puntos, en 3D y en metros, con los ejes de la cámara: x a la derecha, y hacia abajo, z hacia el fondo.
pub type Solid = [[f32; 3]; 33];

/// Qué punto de los 70 de MHR es cada uno de los 33.
const SAME: [usize; 33] = [0, 1, 1, 1, 2, 2, 2, 3, 4, 0, 0, 5, 6, 7, 8, 62, 41, 58, 37, 46, 25, 42, 21, 9, 10, 11, 12, 13, 14, 17, 20, 15, 18];

pub fn solid(joints: &[[f32; 3]]) -> Solid {
    SAME.map(|i| joints[i])
}

/// Hacia dónde cae el suelo, visto desde una cámara: puede mirar desde arriba. Se aprende de verle de pie.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Floor([f32; 3], u32);

impl Floor {
    /// Primero deprisa y luego despacio. Tumbado y recto se está igual que de pie: una vez sabido, solo se corrige un poco, y
    /// la primera vez tiene que caer hacia abajo en la imagen, sin ir de lado.
    pub fn learn(&mut self, legs: &Legs) {
        let Some(d) = legs.down() else { return };
        let size = d.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        if match self.down() {
            Some(o) => between(d, o) > 30.0,
            None => d[1] < 0.35 * size || d[0].abs() > 0.35 * size,
        } {
            return;
        }
        self.1 = self.1.saturating_add(1);
        (0..3).for_each(|k| self.0[k] += (d[k] / size - self.0[k]) * (1.0 / self.1 as f32).max(0.03));
    }

    /// Ya se sabe, sin tener que verle.
    pub fn known(down: [f32; 3]) -> Self {
        Self(down, if down == [0.0; 3] { 0 } else { 100 })
    }

    pub fn down(&self) -> Option<[f32; 3]> {
        (self.1 > 0).then_some(self.0)
    }
}

/// El cuerpo visto de perfil, esté como esté la cámara: lo que miran las reglas de siempre. Con el ancho de la imagen igual al
/// alto (`wide`, 1). `both`: los dos lados hacen lo mismo, y con su media se quita parte del error.
pub fn aside(s: &Solid, down: [f32; 3], both: bool) -> Option<Body> {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f32; 3]| {
        let l = dot(a, a).sqrt();
        (l > 0.05).then(|| a.map(|v| v / l))
    };
    let down = unit(down)?;
    // De un lado a otro del cuerpo, sin lo que tenga de arriba abajo; lo que queda cruzado es hacia delante.
    let (a, b) = (minus(s[11], s[12]), minus(s[23], s[24]));
    let across = [0, 1, 2].map(|k| a[k] + b[k]);
    let tilt = dot(across, down);
    let u = unit([0, 1, 2].map(|k| across[k] - down[k] * tilt))?;
    let ahead = [u[1] * down[2] - u[2] * down[1], u[2] * down[0] - u[0] * down[2], u[0] * down[1] - u[1] * down[0]];
    let mid = [0, 1, 2].map(|k| (s[23][k] + s[24][k]) / 2.0);
    let mut out = s.map(|p| {
        let p = minus(p, mid);
        [0.5 + dot(p, ahead) / 3.0, 0.5 + dot(p, down) / 3.0, 0.95]
    });
    if both {
        for i in [7, 11, 13, 15, 23, 25, 27, 29, 31] {
            let m = [0, 1, 2].map(|k| (out[i][k] + out[i + 1][k]) / 2.0);
            (out[i], out[i + 1]) = (m, m);
        }
    }
    Some(out)
}

/// Hasta dónde hay que volver a subir, en troncos (de hombro a cadera).
const UP: f32 = 0.16;
/// Lo que no llega a contar pero se ha intentado.
const TRY: f32 = 0.2;
/// De pie y quieto este tiempo, en segundos, se sabe ya a qué altura está.
const STILL: f64 = 0.6;

/// Sentadillas, y sentarse y levantarse: la cadera baja y vuelve arriba en el mismo sitio. Le bastan los hombros y las
/// caderas: los pies quedan a menudo fuera de la imagen o tapados. Vale de lado y de frente.
#[derive(Debug)]
pub struct Squats {
    pub n: u32,
    /// Intentos que se han quedado cortos.
    pub short: u32,
    /// Veces que ha vuelto a bajar sin haber subido del todo.
    pub half: u32,
    /// Lo que está bajado ahora, en troncos.
    pub drop: f32,
    /// Lo más que ha subido después de llegar abajo.
    rise: f32,
    /// Cuánto hay que bajar, en troncos, para que cuente. Con el muslo horizontal se baja unos 0,8; a media sentadilla, 0,35.
    down: f32,
    /// De pie: dónde está, la altura de la cadera y la de los hombros, y cuánto mide el tronco.
    stand: Option<(f32, f32, f32, f32)>,
    /// Para encontrarlo: desde cuándo está quieto y dónde.
    still: Option<(f64, f32, f32)>,
    /// Alturas de ahora, suavizadas: la cadera y los hombros.
    y: f32,
    up: f32,
    /// Lo más que ha bajado desde que estaba arriba, y desde cuándo.
    low: f32,
    since: Option<f64>,
    /// Última vez que se le vio bien.
    pub seen: Option<f64>,
}

impl Squats {
    pub fn to(down: f32) -> Self {
        Self { down, n: 0, short: 0, half: 0, drop: 0.0, rise: f32::MAX, stand: None, still: None, y: 0.0, up: 0.0, low: 0.0, since: None, seen: None }
    }

    /// `t`, en segundos. Sin `count` solo aprende cómo es estar de pie.
    pub fn feed(&mut self, t: f64, b: Option<&Body>, wide: f32, count: bool) {
        let Some(b) = b else { return };
        let mid = |j: [usize; 2]| match (at(b, j[0], wide), at(b, j[1], wide)) {
            (Some(l), Some(r)) => Some(((l.0 + r.0) / 2.0, (l.1 + r.1) / 2.0)),
            (l, r) => l.or(r),
        };
        let (Some(hip), Some(shoulder)) = (mid(HIPS), mid(SHOULDERS)) else { return };
        let trunk = dist(hip, shoulder);
        if trunk < 0.04 {
            return;
        }
        if self.seen.is_none_or(|s| t - s > 3.0) {
            // Se ha ido y ha vuelto: puede estar más cerca o más lejos.
            self.lost();
        }
        self.seen = Some(t);
        self.y = if self.y == 0.0 { hip.1 } else { self.y + (hip.1 - self.y) * 0.6 };
        self.up = if self.up == 0.0 { shoulder.1 } else { self.up + (shoulder.1 - self.up) * 0.6 };
        let Some((x, top, head, size)) = self.stand else {
            let (from, sx, sy) = *self.still.get_or_insert((t, hip.0, self.y));
            if (hip.0 - sx).abs() > trunk * 0.25 || (self.y - sy).abs() > trunk * 0.12 {
                self.still = Some((t, hip.0, self.y));
            // Sentado o agachado no vale: el tronco, derecho.
            } else if t - from >= STILL && shoulder.1 < hip.1 - trunk * 0.8 {
                self.stand = Some((sx, self.y, self.up, trunk));
            }
            return;
        };
        if (hip.0 - x).abs() > size * 1.3 {
            return self.lost();
        }
        // Bajan los dos a la vez. Si solo se mueve la cadera, es un tropiezo del detector; si solo los hombros, se agacha.
        let drop = (self.y - top).min(self.up - head) / size;
        self.drop = drop;
        if drop > UP {
            if self.low >= self.down && count {
                self.rise = self.rise.min(drop);
                if drop > self.rise + 0.3 && self.rise < self.low * 0.5 {
                    (self.half, self.rise) = (self.half + 1, f32::MAX);
                }
            }
            self.low = self.low.max(drop);
            let from = *self.since.get_or_insert(t);
            // Tanto rato abajo no es una repetición: se ha sentado, o se ha movido hacia otro sitio.
            if t - from > 20.0 {
                self.lost();
            }
            return;
        }
        if self.since.take().is_some_and(|f| t - f > 0.25) && count {
            if self.low >= self.down { self.n += 1 } else if self.low >= TRY { self.short += 1 }
        }
        (self.low, self.rise) = (0.0, f32::MAX);
        // De pie se mueve uno un poco: lo sigue despacio. Si de pronto está más alto, aún no estaba de pie del todo.
        let near = |old: f32, new: f32| old + (new - old) * if drop < -0.1 { 0.3 } else if drop.abs() < 0.08 { 0.02 } else { 0.0 };
        self.stand = Some((x + (hip.0 - x) * 0.02, near(top, self.y), near(head, self.up), size + (trunk - size) * 0.02));
    }

    fn lost(&mut self) {
        *self = Self { n: self.n, short: self.short, half: self.half, seen: self.seen, ..Self::to(self.down) };
    }

    /// Ya sabe a qué altura está de pie: puede contar.
    pub fn ready(&self) -> bool {
        self.stand.is_some()
    }
}

/// Sin dar un paso en este tiempo, en segundos, no está andando. El paso más lento en la cinta dura algo más de uno.
const STEP_MAX: f64 = 2.5;
/// Pasos seguidos para darlo por bueno.
const STEPS: usize = 4;
/// Tiempo mirando antes de decir que no anda.
const SURE: f64 = 4.0;
/// Para los pasos vale un pie que se ve a medias: de lado, el de detrás casi nunca pasa de SEEN (medido en la cinta).
const FEET_SEEN: f32 = 0.3;
/// Las piernas se cuentan alrededor de dónde suelen estar estos últimos segundos, no del centro: despacio, un pie apenas
/// pasa del otro hacia un lado (andando a 1 km/h, 0,17 troncos hacia delante y 0,35 hacia atrás).
const CENTER: f64 = 2.0;
/// Lo que se aparta del medio para contar como cambio de pierna, en troncos: de lado y, de frente, a lo alto. En los
/// laterales de la cinta, quieto, los pies se mueven menos de esto.
const SWING: [f32; 2] = [0.10, 0.05];

/// Lo que tiene que ir y venir el pie que mejor se ve, respecto a la cadera, en troncos. Quieto en los laterales, el de detrás
/// tiembla como si diera pasos, pero el otro no pasa de 0,12 (medido); andando, va y viene más de 0,5.
const MOVES: f32 = 0.16;
/// Dos cambios de pierna más seguidos que esto, en segundos, son un tropiezo del detector: ni corriendo se va tan deprisa.
const TWITCH: f64 = 0.15;

/// Un pie respecto a la cadera (x, y) y cuánto se veía.
type Foot = (f32, f32, f32);

/// Andar o correr: las piernas se cruzan una y otra vez. No mira lo que marca la cinta, que se mueve igual sin nadie.
#[derive(Debug, Default)]
pub struct Steps {
    from: Option<f64>,
    last: f64,
    /// Qué pierna iba delante (o arriba, visto de frente), y cuándo cambió las últimas veces.
    lead: [i8; 2],
    turns: [Vec<f64>; 2],
    /// Lo que se han separado estos últimos segundos, para saber dónde está el medio.
    seen: [std::collections::VecDeque<(f64, f32)>; 2],
    /// Dónde ha estado cada pie respecto a la cadera, y cuánto se veía.
    feet: std::collections::VecDeque<(f64, [Foot; 2])>,
}

impl Steps {
    /// Con cada imagen, se vea a alguien o no.
    pub fn feed(&mut self, t: f64, b: Option<&Body>, wide: f32) {
        if self.from.is_none() || t - self.last > 3.0 || t < self.last {
            *self = Self { from: Some(t), ..Self::default() };
        }
        self.last = t;
        let Some(b) = b else { return };
        let k = if b[HIPS[0]][2] >= b[HIPS[1]][2] { 0 } else { 1 };
        let (Some(hip), Some(shoulder)) = (at(b, HIPS[k], wide), at(b, SHOULDERS[k], wide)) else { return };
        let trunk = dist(hip, shoulder);
        if trunk < 0.04 {
            return;
        }
        // La parte baja de la cinta puede tapar los tobillos: entonces, las rodillas, que se separan menos.
        let foot = |i: usize| (b[i][2] > FEET_SEEN).then_some((b[i][0] * wide, b[i][1]));
        let pair = |j: [usize; 2]| Some((foot(j[0])?, foot(j[1])?));
        let Some((l, r)) = pair(ANKLES).or_else(|| pair(KNEES)) else { return };
        let both = if foot(ANKLES[0]).is_some() && foot(ANKLES[1]).is_some() { ANKLES } else { KNEES };
        self.feet.push_back((t, [(l, both[0]), (r, both[1])].map(|(p, i)| ((p.0 - hip.0) / trunk, (p.1 - hip.1) / trunk, b[i][2]))));
        while self.feet.front().is_some_and(|x| t - x.0 > CENTER) {
            self.feet.pop_front();
        }
        let still = !self.strides();
        // De lado se separan a lo ancho; de frente, una sube mientras la otra apoya.
        for (i, d) in [(l.0 - r.0) / trunk, (r.1 - l.1) / trunk].into_iter().enumerate() {
            let seen = &mut self.seen[i];
            seen.push_back((t, d));
            while seen.front().is_some_and(|x| t - x.0 > CENTER) {
                seen.pop_front();
            }
            let mut all: Vec<f32> = seen.iter().map(|x| x.1).collect();
            all.sort_by(f32::total_cmp);
            let d = d - all[all.len() / 2];
            let lead = if d > SWING[i] { 1 } else if d < -SWING[i] { -1 } else { continue };
            if lead != self.lead[i] {
                if self.lead[i] != 0 && !still {
                    if self.turns[i].last().is_some_and(|x| t - x < TWITCH) {
                        self.turns[i].pop();
                    } else {
                        self.turns[i].push(t);
                    }
                }
                self.lead[i] = lead;
            }
        }
        for v in &mut self.turns {
            v.retain(|x| t - x < STEP_MAX * STEPS as f64);
        }
    }

    /// ¿Va y viene el pie que mejor se ve? Sin contar lo más raro de cada lado, que puede ser un tropiezo del detector.
    fn strides(&self) -> bool {
        let sure = |k: usize| self.feet.iter().map(|f| f.1[k].2).sum::<f32>();
        let k = if sure(0) >= sure(1) { 0 } else { 1 };
        let range = |v: fn(&(f32, f32, f32)) -> f32| {
            let mut l: Vec<f32> = self.feet.iter().map(|f| v(&f.1[k])).collect();
            l.sort_by(f32::total_cmp);
            l[(l.len() - 1) * 9 / 10] - l[l.len() / 10]
        };
        self.feet.len() >= 5 && range(|p| p.0).max(range(|p| p.1)) > MOVES
    }

    /// `None`: todavía no lo sabe.
    pub fn walking(&self) -> Option<bool> {
        let steady = |v: &Vec<f64>| {
            let l = &v[v.len().saturating_sub(STEPS)..];
            l.len() == STEPS && self.last - l[STEPS - 1] < STEP_MAX && l.windows(2).all(|w| (0.15..STEP_MAX).contains(&(w[1] - w[0])))
        };
        if self.turns.iter().any(steady) {
            return Some(true);
        }
        // Dando los primeros pasos aún no se sabe.
        let starting = self.turns.iter().any(|v| v.last().is_some_and(|t| self.last - t < STEP_MAX));
        (self.last - self.from? >= SURE && !starting).then_some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const FPS: f64 = 15.0;

    /// De pie y de lado, con la cadera bajada `low` (de 0 a 1) y los pies separados `gap` a lo ancho y `lift` a lo alto.
    fn body(low: f32, gap: f32, lift: f32, shake: f32) -> Body {
        let mut b = [[0.5, 0.5, 0.9]; 33];
        let hip = 0.5 + 0.35 * low;
        for k in 0..2 {
            let s = if k == 0 { 1.0 } else { -1.0 };
            b[SHOULDERS[k]] = [0.5 + shake, hip - 0.25, 0.9];
            b[HIPS[k]] = [0.5 - 0.1 * low, hip + shake, 0.9];
            b[KNEES[k]] = [0.5 + s * gap * 0.4, 0.68, 0.9];
            b[ANKLES[k]] = [0.5 + s * gap / 2.0, 0.85 - (s * lift).max(0.0) + shake, 0.9];
        }
        b
    }

    fn noise(i: usize) -> f32 {
        ((i * 7919) % 13) as f32 / 13.0 * 0.01 - 0.005
    }

    fn squats(times: usize, each: f64, depth: f32) -> Squats {
        let mut s = Squats::to(0.6);
        (0..30).for_each(|i| s.feed(i as f64 / FPS, Some(&body(0.0, 0.05, 0.0, noise(i))), 1.33, false));
        let total = (times as f64 * each * FPS) as usize;
        for i in 0..total + 15 {
            let t = i as f64 / FPS;
            let low = if i < total { depth * (1.0 - (t as f32 / each as f32 * TAU).cos()) / 2.0 } else { 0.0 };
            s.feed(2.0 + t, Some(&body(low, 0.05, 0.0, noise(i))), 1.33, true);
        }
        s
    }

    #[test]
    fn counts_squats() {
        assert_eq!(squats(12, 3.0, 0.5).n, 12);
        assert_eq!(squats(10, 1.6, 0.6).n, 10, "deprisa");
        assert_eq!(squats(10, 3.0, 0.1).n, 0, "doblar un poco las rodillas no vale");
        assert_eq!(squats(1, 12.0, 0.5).n, 1, "despacio es una");
    }

    #[test]
    fn short_hidden_or_moving() {
        for depth in [0.18, 0.25, 0.36] {
            let s = squats(5, 3.0, depth);
            assert_eq!((s.n, s.short), (0, 5), "se quedan cortas: {depth}");
        }
        // Sin verle las piernas, cuenta igual.
        let mut s = Squats::to(0.6);
        for i in 0..210 {
            let t = i as f64 / FPS;
            let mut b = body(if t < 2.0 { 0.0 } else { 0.5 * (1.0 - ((t - 2.0) as f32 / 3.0 * TAU).cos()) / 2.0 }, 0.05, 0.0, noise(i));
            (25..33).for_each(|j| b[j][2] = 0.1);
            s.feed(t, Some(&b), 1.33, t >= 2.0);
        }
        assert_eq!(s.n, 4);
        // El detector tropieza y sube la cadera un instante, o se agacha a coger algo.
        for bend in [false, true] {
            let mut s = Squats::to(0.6);
            for i in 0..150 {
                let mut b = body(0.0, 0.05, 0.0, noise(i));
                if (60..80).contains(&i) {
                    let (who, to) = if bend { (SHOULDERS, 0.2) } else { (HIPS, -0.12) };
                    who.iter().for_each(|&j| b[j][1] += to);
                }
                s.feed(i as f64 / FPS, Some(&b), 1.33, true);
            }
            assert_eq!((s.n, s.short), (0, 0), "{bend}");
        }
        // Ir de un sitio a otro, acercándose, no es una sentadilla.
        let mut s = Squats::to(0.6);
        for i in 0..150 {
            let k = (i as f32 / 75.0 - 0.4).clamp(0.0, 1.0);
            let mut b = body(0.4 * k, 0.05, 0.0, noise(i));
            b.iter_mut().for_each(|p| p[0] -= 0.4 * k);
            s.feed(i as f64 / FPS, Some(&b), 1.33, true);
        }
        assert_eq!((s.n, s.ready()), (0, true), "y en el sitio nuevo vuelve a saber cómo es estar de pie");
    }

    /// Anda `secs` segundos con un paso cada `step`, visto de lado o de frente.
    fn walk(s: &mut Steps, from: f64, secs: f64, step: f32, front: bool) -> Option<bool> {
        for i in 0..(secs * FPS) as usize {
            let t = i as f64 / FPS;
            let w = (t as f32 / step * TAU / 2.0).sin();
            s.feed(from + t, Some(&if front { body(0.0, 0.1, w * 0.06, noise(i)) } else { body(0.0, w * 0.2, 0.0, noise(i)) }), 1.33);
        }
        s.walking()
    }

    #[test]
    fn knows_when_one_walks() {
        for front in [false, true] {
            assert_eq!(walk(&mut Steps::default(), 0.0, 8.0, 0.6, front), Some(true), "andando");
            assert_eq!(walk(&mut Steps::default(), 0.0, 6.0, 0.35, front), Some(true), "corriendo");
            assert_eq!(walk(&mut Steps::default(), 0.0, 12.0, 1.2, front), Some(true), "muy despacio");
        }
    }

    #[test]
    fn a_trembling_far_foot_is_not_walking() {
        // En los laterales, con la cinta en marcha: el pie que se ve, quieto; el de detrás, medio tapado, baila.
        let mut s = Steps::default();
        for i in 0..(10.0 * FPS) as usize {
            let mut b = body(0.0, 0.25, 0.0, noise(i) * 0.5);
            b[ANKLES[1]][0] += 0.09 * (i as f32 / FPS as f32 / 0.6 * TAU).sin();
            b[ANKLES[1]][2] = 0.5;
            s.feed(i as f64 / FPS, Some(&b), 1.33);
        }
        assert_eq!(s.walking(), Some(false));
    }

    #[test]
    fn the_belt_alone_is_not_walking() {
        let mut s = Steps::default();
        let still = |s: &mut Steps, from: f64, secs: f64, who: bool| {
            (0..(secs * FPS) as usize).for_each(|i| s.feed(from + i as f64 / FPS, who.then(|| body(0.0, 0.05, 0.0, noise(i))).as_ref(), 1.33));
            s.walking()
        };
        assert_eq!(still(&mut s, 0.0, 2.0, false), None, "aún no ha mirado bastante");
        assert_eq!(still(&mut s, 2.0, 4.0, false), Some(false), "nadie encima");
        assert_eq!(still(&mut s, 6.0, 8.0, true), Some(false), "de pie, con los pies a los lados");
        assert_eq!(walk(&mut s, 14.0, 5.0, 0.6, false), Some(true));
        assert_eq!(still(&mut s, 19.0, 4.0, true), Some(false), "se ha parado");
        assert_eq!(walk(&mut s, 23.0, 0.9, 0.6, false), None, "un paso suelto no es andar, pero puede empezar");
    }
}
