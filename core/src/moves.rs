//! Lo que se está haciendo, a partir de los puntos del cuerpo que saca una cámara: contar repeticiones y saber si se anda.
//!
//! Los puntos son los de MediaPipe (los da la carpeta `pose`), de 0 a 1 sobre el ancho y el alto de la imagen, más lo que
//! se ven. `wide` es el ancho de la imagen entre su alto.

pub type Body = [[f32; 3]; 33];

const SEEN: f32 = 0.5;
const SHOULDERS: [usize; 2] = [11, 12];
const HIPS: [usize; 2] = [23, 24];
const KNEES: [usize; 2] = [25, 26];
const ANKLES: [usize; 2] = [27, 28];

fn at(b: &Body, i: usize, wide: f32) -> Option<(f32, f32)> {
    (b[i][2] > SEEN).then_some((b[i][0] * wide, b[i][1]))
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Ejercicios que se saben contar. Los demás, por tiempo, como sin cámara.
pub fn countable(exercise: &str) -> bool {
    matches!(exercise, "sentadilla" | "sentarse")
}

/// Cuánto hay que bajar la cadera, respecto a tenerla de pie, y hasta dónde hay que volver a subirla.
const DOWN: f32 = 0.78;
const UP: f32 = 0.9;
/// Más deprisa que esto, en segundos, no es una repetición.
const QUICK: f64 = 0.6;

/// Sentadillas, y sentarse y levantarse: la cadera baja hacia los tobillos y vuelve arriba. Vale de lado y de frente.
#[derive(Debug, Default)]
pub struct Squats {
    pub n: u32,
    /// De la cadera al tobillo, de pie.
    tall: f32,
    /// Altura de ahora, suavizada, sobre la de pie.
    now: f32,
    /// Desde cuándo está abajo.
    down: Option<f64>,
    /// Última vez que se le vio bien.
    pub seen: Option<f64>,
}

impl Squats {
    /// `t`, en segundos. Sin `count` solo aprende cómo es estar de pie.
    pub fn feed(&mut self, t: f64, b: Option<&Body>, wide: f32, count: bool) {
        let Some(b) = b else { return };
        // El lado que mejor se ve.
        let side = |k: usize| b[HIPS[k]][2].min(b[ANKLES[k]][2]);
        let k = if side(0) >= side(1) { 0 } else { 1 };
        let (Some(hip), Some(ankle), Some(shoulder)) = (at(b, HIPS[k], wide), at(b, ANKLES[k], wide), at(b, SHOULDERS[k], wide)) else { return };
        let (height, trunk) = (ankle.1 - hip.1, dist(shoulder, hip));
        // Tumbado o medio fuera no se puede saber.
        if trunk < 0.04 || height < 0.02 {
            return;
        }
        if self.seen.is_none_or(|s| t - s > 5.0) {
            // Se ha ido y ha vuelto: puede estar más cerca o más lejos.
            (self.tall, self.now, self.down) = (0.0, 0.0, None);
        }
        self.seen = Some(t);
        // Sentado también se ve alto si nunca se le ha visto de pie: de pie, la pierna mide al menos como el tronco.
        self.tall = (self.tall * 0.9995).max(height).max(trunk * 1.25);
        let h = height / self.tall;
        self.now = if self.now == 0.0 { h } else { self.now + (h - self.now) * 0.6 };
        if !count {
            self.down = None;
        } else if self.now < DOWN {
            self.down.get_or_insert(t);
        } else if self.now > UP && let Some(d) = self.down.take() && t - d >= QUICK / 2.0 {
            self.n += 1;
        }
    }

    pub fn low(&self) -> bool {
        self.down.is_some()
    }
}

/// Sin dar un paso en este tiempo, en segundos, no está andando. El paso más lento en la cinta dura algo más de uno.
const STEP_MAX: f64 = 2.5;
/// Pasos seguidos para darlo por bueno.
const STEPS: usize = 4;
/// Tiempo mirando antes de decir que no anda.
const SURE: f64 = 4.0;

/// Andar o correr: las piernas se cruzan una y otra vez. No mira lo que marca la cinta, que se mueve igual sin nadie.
#[derive(Debug, Default)]
pub struct Steps {
    from: Option<f64>,
    last: f64,
    /// Qué pierna iba delante (o arriba, visto de frente), y cuándo cambió las últimas veces.
    lead: [i8; 2],
    turns: [Vec<f64>; 2],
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
        let pair = |j: [usize; 2]| Some((at(b, j[0], wide)?, at(b, j[1], wide)?));
        let Some((l, r, far)) = pair(ANKLES).map(|(l, r)| (l, r, 0.22)).or_else(|| pair(KNEES).map(|(l, r)| (l, r, 0.14))) else { return };
        // De lado se separan a lo ancho; de frente, una sube mientras la otra apoya.
        for (i, (d, far)) in [((l.0 - r.0) / trunk, far), ((r.1 - l.1) / trunk, far * 0.5)].into_iter().enumerate() {
            let lead = if d > far { 1 } else if d < -far { -1 } else { continue };
            if lead != self.lead[i] {
                if self.lead[i] != 0 {
                    self.turns[i].push(t);
                }
                self.lead[i] = lead;
            }
        }
        for v in &mut self.turns {
            v.retain(|x| t - x < STEP_MAX * STEPS as f64);
        }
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
        let mut s = Squats::default();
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
        assert_eq!(squats(10, 1.6, 0.4).n, 10, "deprisa");
        assert_eq!(squats(10, 3.0, 0.1).n, 0, "doblar un poco las rodillas no vale");
        assert_eq!(squats(1, 60.0, 0.5).n, 1, "quedarse abajo es una");
    }

    #[test]
    fn half_done_or_hidden_do_not_count() {
        let mut s = squats(3, 3.0, 0.5);
        for i in 0..20 {
            s.feed(30.0 + i as f64 / FPS, Some(&body(0.5, 0.05, 0.0, 0.0)), 1.33, true);
        }
        assert_eq!((s.n, s.low()), (3, true), "al volver sentado, se nota por el tronco");
        let mut hidden = body(0.5, 0.05, 0.0, 0.0);
        hidden[27][2] = 0.1;
        hidden[28][2] = 0.1;
        let seen = s.seen;
        s.feed(40.0, Some(&hidden), 1.33, true);
        assert_eq!(s.seen, seen, "sin verle los pies no cuenta como visto");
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
