//! Cada ejercicio, visto por una cámara: cuenta las repeticiones bien hechas, o dice si se aguanta la postura, y avisa de
//! los fallos. Los números están puestos a ojo con movimientos simulados; se afinan con gente de verdad, uno a uno.

use crate::moves::{ANKLES, Body, HIPS, KNEES, SHOULDERS, Squats, at, dist};

const ELBOWS: [usize; 2] = [13, 14];
const WRISTS: [usize; 2] = [15, 16];

type P = (f32, f32);

/// Ángulo en `b`, en grados: 180, estirado.
fn angle(a: P, b: P, c: P) -> f32 {
    let (u, v) = ((a.0 - b.0, a.1 - b.1), (c.0 - b.0, c.1 - b.1));
    (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).to_degrees().abs()
}

/// Inclinación del tronco: 0, tumbado; 90, de pie.
fn slope(hip: P, shoulder: P) -> f32 {
    (hip.1 - shoulder.1).abs().atan2((hip.0 - shoulder.0).abs()).to_degrees()
}

/// Los mismos puntos del lado que mejor se ve.
fn side<const N: usize>(b: &Body, joints: [[usize; 2]; N], wide: f32) -> Option<[P; N]> {
    let seen = |k: usize| joints.iter().map(|j| b[j[k]][2]).fold(1.0f32, f32::min);
    let k = if seen(0) >= seen(1) { 0 } else { 1 };
    let mut out = [(0.0, 0.0); N];
    for (o, j) in out.iter_mut().zip(joints) {
        *o = at(b, j[k], wide)?;
    }
    Some(out)
}

/// Cuánto se sale la cadera de la recta entre el hombro y el pie (o la rodilla): ángulo, y si cuelga hacia el suelo.
fn line(b: &Body, knees: bool, wide: f32) -> Option<(f32, bool)> {
    let [s, h, f] = if knees { side(b, [SHOULDERS, HIPS, KNEES], wide)? } else { side(b, [SHOULDERS, HIPS, ANKLES], wide).or_else(|| side(b, [SHOULDERS, HIPS, KNEES], wide))? };
    let there = if (f.0 - s.0).abs() < 0.01 { s.1 } else { s.1 + (f.1 - s.1) * (h.0 - s.0) / (f.0 - s.0) };
    Some((angle(s, h, f), h.1 > there))
}

/// Una articulación que se dobla y se estira.
struct Bend {
    joints: [[usize; 2]; 3],
    /// Ángulo de partida y el que hay que alcanzar.
    rest: f32,
    goal: f32,
    /// Tronco: entre qué inclinaciones se está en postura.
    trunk: (f32, f32),
    /// Qué decir si se queda corto, y si no vuelve del todo.
    short: &'static str,
    back: Option<&'static str>,
    /// Que la cadera no se salga de la recta; con `true`, hasta la rodilla.
    straight: Option<bool>,
}

enum Kind {
    Squat { lean: bool },
    Bend(Bend),
    Plank { knees: bool },
    Wall,
    Knees,
    Climber,
    Box,
}

fn kind(exercise: &str) -> Option<Kind> {
    let push = |goal, trunk, straight| Kind::Bend(Bend { joints: [SHOULDERS, ELBOWS, WRISTS], rest: 150.0, goal, trunk, short: "pecho", back: Some("estira"), straight });
    Some(match exercise {
        "sentadilla" | "sentarse" => Kind::Squat { lean: false },
        "zancada" | "paso_atras" => Kind::Squat { lean: true },
        "flexion" => push(100.0, (0.0, 45.0), Some(false)),
        "flexion_rodillas" => push(105.0, (0.0, 55.0), Some(true)),
        "flexion_mesa" => push(110.0, (20.0, 75.0), Some(false)),
        "flexion_pared" => push(110.0, (50.0, 90.0), None),
        "fondos" => Kind::Bend(Bend { joints: [SHOULDERS, ELBOWS, WRISTS], rest: 148.0, goal: 110.0, trunk: (50.0, 90.0), short: "baja", back: Some("estira"), straight: None }),
        "puente" => Kind::Bend(Bend { joints: [SHOULDERS, HIPS, KNEES], rest: 142.0, goal: 160.0, trunk: (0.0, 50.0), short: "sube-cadera", back: None, straight: None }),
        "piernas" => Kind::Bend(Bend { joints: [SHOULDERS, HIPS, KNEES], rest: 150.0, goal: 115.0, trunk: (0.0, 30.0), short: "sube-piernas", back: None, straight: None }),
        "plancha" | "plancha_alta" => Kind::Plank { knees: false },
        "plancha_rodillas" => Kind::Plank { knees: true },
        "pared" => Kind::Wall,
        "marcha" => Kind::Knees,
        "escalador" => Kind::Climber,
        "boxeo" => Kind::Box,
        _ => return None,
    })
}

/// ¿Se sabe mirar este ejercicio? Los demás, por tiempo, como sin cámara.
pub fn knows(exercise: &str) -> bool {
    kind(exercise).is_some()
}

/// Un fallo se dice cuando dura esto, en segundos, y no se repite hasta pasado un rato.
const LASTS: f64 = 1.0;
const AGAIN: f64 = 6.0;

pub struct Coach {
    kind: Kind,
    pub n: u32,
    /// En los ejercicios por tiempo: ¿está en la postura, o moviéndose? Mientras no, el reloj se para.
    pub hold: bool,
    /// Ya sabe cómo está colocado: puede contar.
    pub ready: bool,
    /// El último fallo y cuántos van: al subir el número, hay uno nuevo.
    pub fault: &'static str,
    pub faults: u32,
    pub seen: Option<f64>,
    squats: Squats,
    /// Ángulo suavizado, lo más lejos que ha llegado (1, del todo) y cuándo salió del reposo.
    now: Option<f32>,
    peak: f32,
    since: Option<f64>,
    /// Lo más que ha vuelto desde que llegó del todo.
    valley: f32,
    /// Desde cuándo dura cada cosa.
    bad: Option<(&'static str, f64)>,
    told: Option<(&'static str, f64)>,
    good: Option<f64>,
    last_good: f64,
    /// Qué pierna va delante y cuándo cambió.
    lead: i8,
    turned: Option<f64>,
    reach: f32,
    /// Lo que se han movido las manos hace poco.
    hands: Vec<(f64, f32)>,
    old: Option<[P; 2]>,
}

impl Coach {
    pub fn new(exercise: &str) -> Option<Self> {
        let kind = kind(exercise)?;
        // En una zancada se baja algo menos que en una sentadilla.
        let squats = Squats::to(if matches!(kind, Kind::Squat { lean: true }) { 0.45 } else { 0.6 });
        Some(Self { kind, n: 0, hold: false, ready: false, fault: "", faults: 0, seen: None, squats, now: None, peak: 0.0, since: None, valley: 1.0, bad: None, told: None, good: None, last_good: f64::MIN, lead: 0, turned: None, reach: 0.0, hands: vec![], old: None })
    }

    /// Otra serie: lo que ya sabe de la persona, vale.
    pub fn restart(&mut self) {
        (self.n, self.faults, self.fault) = (0, 0, "");
        (self.peak, self.since, self.valley, self.bad, self.told) = (0.0, None, 1.0, None, None);
        (self.squats.n, self.squats.short) = (0, 0);
    }

    fn say(&mut self, t: f64, what: &'static str) {
        if self.told.is_some_and(|(w, at)| t - at < if w == what { AGAIN } else { 2.0 }) {
            return;
        }
        self.told = Some((what, t));
        self.fault = what;
        self.faults += 1;
    }

    /// Un fallo de postura: se dice si dura.
    fn wrong(&mut self, t: f64, what: Option<&'static str>) {
        match (what, self.bad) {
            (None, _) => self.bad = None,
            (Some(w), Some((b, from))) if w == b => {
                if t - from >= LASTS {
                    self.say(t, w);
                }
            }
            (Some(w), _) => self.bad = Some((w, t)),
        }
    }

    /// La postura, sin que un tropiezo del detector pare el reloj.
    fn holding(&mut self, t: f64, ok: bool) {
        if ok {
            let from = *self.good.get_or_insert(t);
            self.last_good = t;
            if t - from >= 0.3 {
                (self.hold, self.ready) = (true, true);
            }
        } else if t - self.last_good > LASTS {
            (self.hold, self.good) = (false, None);
        }
    }

    /// `t`, en segundos. Sin `run` solo mira, sin contar.
    pub fn feed(&mut self, t: f64, b: Option<&Body>, wide: f32, run: bool) {
        // Sin verle, la postura no se mantiene.
        if self.seen.is_some_and(|s| t - s > LASTS) {
            (self.hold, self.good) = (false, None);
        }
        let Some(b) = b else { return };
        let Some([shoulder, hip]) = side(b, [SHOULDERS, HIPS], wide) else { return };
        let trunk = dist(shoulder, hip);
        if trunk < 0.04 {
            return;
        }
        let lean = slope(hip, shoulder);
        match &self.kind {
            Kind::Squat { lean: check } => {
                let check = *check;
                let short = self.squats.short;
                self.squats.feed(t, Some(b), wide, run);
                (self.seen, self.n, self.ready) = (self.squats.seen, self.squats.n, self.squats.ready());
                if self.squats.short > short {
                    self.say(t, "baja");
                }
                if run {
                    self.wrong(t, (check && lean < 50.0).then_some("tronco"));
                }
            }
            Kind::Bend(x) => {
                let Some([a, j, c]) = side(b, x.joints, wide) else { return };
                self.seen = Some(t);
                let (trunk_ok, short, back, straight, legs) = ((x.trunk.0..=x.trunk.1).contains(&lean), x.short, x.back, x.straight, x.short == "sube-piernas");
                let (rest, goal) = (x.rest, x.goal);
                let now = angle(a, j, c);
                let now = self.now.map_or(now, |o| o + (now - o) * 0.6);
                self.now = Some(now);
                self.ready = trunk_ok || self.since.is_some();
                if !run {
                    (self.peak, self.since) = (0.0, None);
                    return;
                }
                if !self.ready {
                    return self.wrong(t, Some("postura"));
                }
                let p = (now - rest) / (goal - rest);
                self.swing(t, p, short, back);
                let wrong = match straight {
                    Some(knees) => line(b, knees, wide).filter(|l| l.0 < 155.0).map(|(_, low)| if low { "cadera-baja" } else { "cadera-alta" }),
                    None if legs && p > 0.5 => side(b, [HIPS, KNEES, ANKLES], wide).filter(|[h, k, a]| angle(*h, *k, *a) < 135.0).map(|_| "rodillas-rectas"),
                    None => None,
                };
                self.wrong(t, wrong);
            }
            Kind::Plank { knees } => {
                let Some((a, low)) = line(b, *knees, wide) else { return };
                self.seen = Some(t);
                let flat = lean < 40.0;
                self.holding(t, flat && a > 145.0);
                if run {
                    self.wrong(t, if !flat { Some("postura") } else if a < 160.0 { Some(if low { "cadera-baja" } else { "cadera-alta" }) } else { None });
                }
            }
            Kind::Wall => {
                let Some([h, k]) = side(b, [HIPS, KNEES], wide) else { return };
                self.seen = Some(t);
                // El muslo, horizontal: de lado y de frente, la rodilla queda a la altura de la cadera.
                let high = (k.1 - h.1) / trunk;
                self.holding(t, lean > 60.0 && high < 0.55);
                if run {
                    self.wrong(t, if lean <= 60.0 { Some("tronco") } else if high > 0.4 { Some("baja") } else { None });
                }
            }
            Kind::Knees => {
                let (Some(l), Some(r)) = (at(b, KNEES[0], wide), at(b, KNEES[1], wide)) else { return };
                self.seen = Some(t);
                let gap = (r.1 - l.1) / trunk;
                // Lo alto que llega la rodilla: 0, a la altura de la cadera.
                self.reach = self.reach.max(1.0 - (l.1.min(r.1) - hip.1) / trunk);
                let low = self.turn(t, gap, 0.22).filter(|_| run).is_some_and(|reach| reach < 0.55);
                if low {
                    self.say(t, "rodillas-altas");
                }
                self.moving(t, run);
            }
            Kind::Climber => {
                let (Some(l), Some(r)) = (at(b, KNEES[0], wide), at(b, KNEES[1], wide)) else { return };
                self.seen = Some(t);
                // Cuánto se separan las rodillas a lo largo del cuerpo.
                let d = ((shoulder.0 - hip.0) / trunk, (shoulder.1 - hip.1) / trunk);
                let gap = ((l.0 - r.0) * d.0 + (l.1 - r.1) * d.1) / trunk;
                self.turn(t, gap, 0.25);
                if lean > 50.0 {
                    self.turned = None;
                    self.holding(t, false);
                    if run {
                        self.wrong(t, Some("postura"));
                    }
                } else {
                    self.moving(t, run);
                }
            }
            Kind::Box => {
                let (Some(l), Some(r)) = (at(b, WRISTS[0], wide), at(b, WRISTS[1], wide)) else { return };
                self.seen = Some(t);
                if let Some(o) = self.old.replace([l, r]) {
                    self.hands.push((t, (dist(o[0], l) + dist(o[1], r)) / trunk));
                }
                self.hands.retain(|h| t - h.0 < 2.0);
                // De frente, los golpes hacia la cámara se notan poco: se mira cuánto se mueven las dos manos.
                let busy = self.hands.iter().map(|h| h.1).sum::<f32>() > 1.8;
                self.holding(t, busy);
                if run {
                    self.wrong(t, (!busy).then_some("mueve"));
                }
            }
        }
    }

    /// Va y vuelve. `p`: 0 o menos, en reposo; 1 o más, del todo.
    fn swing(&mut self, t: f64, p: f32, short: &'static str, back: Option<&'static str>) {
        if p > 0.0 {
            self.since.get_or_insert(t);
            if self.peak >= 1.0 {
                self.valley = self.valley.min(p);
                // Ha llegado, ha vuelto solo a medias y va otra vez.
                if p >= 1.0 && self.valley < 0.6 && let Some(w) = back {
                    self.say(t, w);
                }
                if p >= 1.0 {
                    self.valley = 1.0;
                }
            }
            self.peak = self.peak.max(p);
            return;
        }
        if let Some(from) = self.since.take() && t - from > 0.35 {
            if self.peak >= 1.0 { self.n += 1 } else if self.peak > 0.4 { self.say(t, short) }
        }
        (self.peak, self.valley) = (0.0, 1.0);
    }

    /// Las piernas se turnan. Al cambiar, devuelve lo alto que llegó la anterior.
    fn turn(&mut self, t: f64, gap: f32, far: f32) -> Option<f32> {
        let lead = if gap > far { 1 } else if gap < -far { -1 } else { return None };
        if lead == self.lead {
            return None;
        }
        let first = self.lead == 0;
        (self.lead, self.turned) = (lead, Some(t));
        let reach = std::mem::take(&mut self.reach);
        (!first).then_some(reach)
    }

    fn moving(&mut self, t: f64, run: bool) {
        let busy = self.turned.is_some_and(|x| t - x < 1.8);
        self.holding(t, busy);
        if run {
            self.wrong(t, (!busy).then_some("mueve"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{PI, TAU};

    const FPS: f64 = 15.0;

    fn noise(i: usize) -> f32 {
        ((i * 7919) % 13) as f32 / 13.0 * 0.008 - 0.004
    }

    /// Los dos lados iguales, menos lo que se diga de cada uno.
    fn body(points: &[([usize; 2], P)], i: usize) -> Body {
        let mut b = [[0.5, 0.5, 0.9]; 33];
        for (j, p) in points {
            j.iter().for_each(|&j| b[j] = [p.0 + noise(i + j), p.1 - noise(i + j), 0.9]);
        }
        b
    }

    /// Pasa `secs` segundos y devuelve cuánto tiempo ha aguantado la postura.
    fn run(c: &mut Coach, from: f64, secs: f64, f: impl Fn(f32, usize) -> Body) -> f64 {
        let mut held = 0;
        for i in 0..(secs * FPS) as usize {
            let t = i as f64 / FPS;
            c.feed(from + t, Some(&f(t as f32, i)), 1.0, true);
            held += c.hold as usize;
        }
        held as f64 / FPS
    }

    /// De 0 a 1 y vuelta, cada `each` segundos.
    fn wave(t: f32, each: f32) -> f32 {
        (1.0 - (t / each * TAU).cos()) / 2.0
    }

    /// Flexión de lado: brazo doblado `elbow` grados y la cadera movida `sag`.
    fn push(elbow: f32, sag: f32, i: usize) -> Body {
        let half = (elbow / 2.0).to_radians();
        let (reach, out) = (0.3 * half.sin(), 0.15 * half.cos());
        let s = (0.3, 0.8 - reach);
        let foot = (0.95, 0.8);
        let hip = (s.0 + (foot.0 - s.0) * 0.42, s.1 + (foot.1 - s.1) * 0.42 + sag);
        let knee = ((hip.0 + foot.0) / 2.0, (hip.1 + foot.1) / 2.0);
        body(&[(SHOULDERS, s), (ELBOWS, (s.0 + out, s.1 + reach / 2.0)), (WRISTS, (s.0, 0.8)), (HIPS, hip), (KNEES, knee), (ANKLES, foot)], i)
    }

    #[test]
    fn push_ups() {
        let go = |low: f32, high: f32, sag: f32| {
            let mut c = Coach::new("flexion").unwrap();
            run(&mut c, 0.0, 1.0, |_, i| push(172.0, sag, i));
            run(&mut c, 1.0, 12.0, |t, i| push(high - (high - low) * wave(t, 2.4), sag, i));
            c
        };
        let c = go(80.0, 172.0, 0.0);
        assert!((4..=5).contains(&c.n) && c.faults == 0, "{} {}", c.n, c.fault);
        let c = go(125.0, 172.0, 0.0);
        assert_eq!((c.n, c.fault), (0, "pecho"));
        let c = go(80.0, 135.0, 0.0);
        assert_eq!(c.fault, "estira", "sin estirar los brazos no cuenta");
        assert!(c.n <= 1);
        assert_eq!(go(80.0, 172.0, 0.1).fault, "cadera-baja");
        assert_eq!(go(80.0, 172.0, -0.14).fault, "cadera-alta");
    }

    #[test]
    fn standing_is_not_a_push_up() {
        let mut c = Coach::new("flexion").unwrap();
        run(&mut c, 0.0, 10.0, |t, i| {
            let e = (172.0 - 90.0 * wave(t, 2.0)).to_radians();
            body(&[(SHOULDERS, (0.5, 0.3)), (HIPS, (0.5, 0.55)), (KNEES, (0.5, 0.75)), (ANKLES, (0.5, 0.95)), (ELBOWS, (0.5, 0.45)), (WRISTS, (0.5 + 0.15 * e.sin(), 0.45 - 0.15 * e.cos()))], i)
        });
        assert_eq!((c.n, c.fault), (0, "postura"), "mover los brazos de pie");
    }

    /// Tumbado boca arriba: `hip` sube la cadera; `legs`, grados que suben las piernas; si no, rodillas dobladas.
    fn back(hip: f32, legs: Option<f32>, i: usize) -> Body {
        let h = (0.5, 0.85 - hip);
        let (k, a) = match legs {
            Some(d) => {
                let d = d.to_radians();
                ((h.0 + 0.2 * d.cos(), h.1 - 0.2 * d.sin()), (h.0 + 0.4 * d.cos(), h.1 - 0.4 * d.sin()))
            }
            None => ((0.64, 0.68), (0.68, 0.87)),
        };
        body(&[(SHOULDERS, (0.25, 0.85)), (HIPS, h), (KNEES, k), (ANKLES, a)], i)
    }

    #[test]
    fn bridge_and_leg_raises() {
        let go = |id: &str, f: &dyn Fn(f32, usize) -> Body| {
            let mut c = Coach::new(id).unwrap();
            run(&mut c, 0.0, 1.0, |_, i| f(0.0, i));
            run(&mut c, 1.0, 12.4, |t, i| f(wave(t, 3.0), i));
            (c.n, c.fault)
        };
        assert_eq!(go("puente", &|w, i| back(0.14 * w, None, i)), (4, ""));
        assert_eq!(go("puente", &|w, i| back(0.055 * w, None, i)), (0, "sube-cadera"));
        assert_eq!(go("piernas", &|w, i| back(0.0, Some(85.0 * w), i)), (4, ""));
        assert_eq!(go("piernas", &|w, i| back(0.0, Some(50.0 * w), i)), (0, "sube-piernas"));
    }

    #[test]
    fn planks() {
        let mut c = Coach::new("plancha").unwrap();
        assert!(run(&mut c, 0.0, 10.0, |_, i| push(172.0, 0.0, i)) > 9.0);
        assert_eq!(c.faults, 0);
        assert!(run(&mut c, 10.0, 5.0, |_, i| push(172.0, 0.08, i)) > 4.0, "un poco hundida: avisa, pero cuenta");
        assert_eq!(c.fault, "cadera-baja");
        assert!(run(&mut c, 15.0, 6.0, |_, i| push(172.0, 0.2, i)) < 1.5, "hundida del todo, se para");
        assert!(run(&mut c, 21.0, 6.0, |_, i| body(&[(SHOULDERS, (0.5, 0.3)), (HIPS, (0.5, 0.55)), (KNEES, (0.5, 0.75)), (ANKLES, (0.5, 0.95))], i)) < 0.1, "de pie");
        let mut c = Coach::new("plancha").unwrap();
        run(&mut c, 0.0, 3.0, |_, i| push(172.0, 0.0, i));
        (0..40).for_each(|i| c.feed(3.0 + i as f64 / FPS, None, 1.0, true));
        assert!(!c.hold, "si se va, el reloj se para");
    }

    #[test]
    fn wall_sit() {
        let sit = |drop: f32, i: usize| body(&[(SHOULDERS, (0.4, 0.35)), (HIPS, (0.4, 0.6)), (KNEES, (0.6, 0.6 + drop)), (ANKLES, (0.6, 0.85))], i);
        let mut c = Coach::new("pared").unwrap();
        assert!(run(&mut c, 0.0, 6.0, |_, i| sit(0.02, i)) > 5.0);
        assert_eq!(c.faults, 0);
        run(&mut c, 6.0, 4.0, |_, i| sit(0.12, i));
        assert_eq!((c.fault, c.hold), ("baja", true));
        run(&mut c, 10.0, 4.0, |_, i| sit(0.2, i));
        assert!(!c.hold, "casi de pie");
    }

    #[test]
    fn moving_ones() {
        // Rodillas arriba: suben `up`, en troncos, por turnos.
        let march = |t: f32, up: f32, i: usize| {
            let mut b = body(&[(SHOULDERS, (0.5, 0.3)), (HIPS, (0.5, 0.55))], i);
            for k in 0..2 {
                let w = (t / 1.2 * TAU + k as f32 * PI).sin().max(0.0);
                b[KNEES[k]] = [0.5, 0.75 - up * 0.25 * w + noise(i), 0.9];
            }
            b
        };
        let mut c = Coach::new("marcha").unwrap();
        assert!(run(&mut c, 0.0, 10.0, |t, i| march(t, 0.75, i)) > 8.0);
        assert_eq!(c.faults, 0, "{}", c.fault);
        run(&mut c, 10.0, 6.0, |t, i| march(t, 0.3, i));
        assert_eq!((c.hold, c.fault), (true, "rodillas-altas"));
        run(&mut c, 16.0, 6.0, |_, i| march(0.0, 0.0, i));
        assert_eq!((c.hold, c.fault), (false, "mueve"));

        let climb = |t: f32, i: usize| {
            let mut b = push(172.0, 0.0, i);
            for k in 0..2 {
                b[KNEES[k]][0] -= 0.2 * (t / 1.2 * TAU + k as f32 * PI).sin().max(0.0);
            }
            b
        };
        let mut c = Coach::new("escalador").unwrap();
        assert!(run(&mut c, 0.0, 10.0, climb) > 8.0);
        assert_eq!(c.faults, 0);
        assert!(run(&mut c, 10.0, 6.0, |_, i| climb(0.0, i)) < 3.0, "quieto en plancha no es escalar");

        let punch = |t: f32, i: usize, on: f32| {
            let mut b = body(&[(SHOULDERS, (0.5, 0.3)), (HIPS, (0.5, 0.55))], i);
            for k in 0..2 {
                b[WRISTS[k]] = [0.55 + 0.25 * on * wave(t + k as f32 * 0.5, 1.0) + noise(i) * 0.4, 0.35, 0.9];
            }
            b
        };
        let mut c = Coach::new("boxeo").unwrap();
        assert!(run(&mut c, 0.0, 8.0, |t, i| punch(t, i, 1.0)) > 6.0);
        assert!(run(&mut c, 8.0, 8.0, |t, i| punch(t, i, 0.0)) < 4.0);
        assert_eq!(c.fault, "mueve");
    }

    #[test]
    fn lunges_ask_for_less_and_watch_the_back() {
        let lunge = |drop: f32, lean: f32, i: usize| {
            let h = (0.5, 0.5 + drop);
            let l = lean.to_radians();
            body(&[(HIPS, h), (SHOULDERS, (h.0 + 0.25 * l.sin(), h.1 - 0.25 * l.cos())), (KNEES, (0.6, 0.72)), (ANKLES, (0.6, 0.92))], i)
        };
        let go = |drop: f32, lean: f32| {
            let mut c = Coach::new("zancada").unwrap();
            run(&mut c, 0.0, 1.5, |_, i| lunge(0.0, 0.0, i));
            run(&mut c, 1.5, 12.4, |t, i| lunge(drop * wave(t, 3.0), lean * wave(t, 3.0).min(0.5) * 2.0, i));
            (c.n, c.fault)
        };
        assert_eq!(go(0.14, 10.0), (4, ""));
        assert_eq!(go(0.08, 0.0), (0, "baja"));
        assert_eq!(go(0.14, 55.0).1, "tronco");
    }

    #[test]
    fn every_known_exercise_exists() {
        let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("ejercicios.json")).unwrap();
        assert_eq!(all.iter().filter(|e| knows(e["id"].as_str().unwrap())).count(), 18);
    }
}
