//! Cada ejercicio, visto por una cámara: cuenta las repeticiones bien hechas, o dice si se aguanta la postura, y avisa de
//! los fallos. Los números salen de filmar a los muñecos desde varios sitios, haciéndolo bien y mal (ui/test/entrenador.ts);
//! se terminan de afinar con gente de verdad, uno a uno.

use crate::moves::{ANKLES, Body, Floor, HIPS, KNEES, Legs, SHOULDERS, Solid, Squats, aside, at, dist};

const NOSE: [usize; 2] = [0, 0];
const EARS: [usize; 2] = [7, 8];
const ELBOWS: [usize; 2] = [13, 14];
const WRISTS: [usize; 2] = [15, 16];
const HEELS: [usize; 2] = [29, 30];
const TOES: [usize; 2] = [31, 32];

type P = (f32, f32);

/// Ángulo en `b`, en grados: 180, estirado.
fn angle(a: P, b: P, c: P) -> f32 {
    let (u, v) = ((a.0 - b.0, a.1 - b.1), (c.0 - b.0, c.1 - b.1));
    (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1).to_degrees().abs()
}

/// Inclinación del tronco: 0, tumbado; 90, de pie. Negativa, con los hombros más abajo que la cadera.
fn slope(hip: P, shoulder: P) -> f32 {
    (hip.1 - shoulder.1).atan2((hip.0 - shoulder.0).abs()).to_degrees()
}

/// Los mismos puntos del lado que mejor se ve.
fn side<const N: usize>(b: &Body, joints: [[usize; 2]; N], wide: f32) -> Option<[P; N]> {
    let seen = |k: usize| joints.iter().map(|j| b[j[k]][2]).fold(1.0f32, f32::min);
    one(b, joints, if seen(0) >= seen(1) { 0 } else { 1 }, wide)
}

/// Los de un lado: 0, el izquierdo.
fn one<const N: usize>(b: &Body, joints: [[usize; 2]; N], k: usize, wide: f32) -> Option<[P; N]> {
    let mut out = [(0.0, 0.0); N];
    for (o, j) in out.iter_mut().zip(joints) {
        *o = at(b, j[k], wide)?;
    }
    Some(out)
}

/// Cuánto se sale la cadera de la recta entre el hombro y el pie (o la rodilla): ángulo, y si cuelga hacia el suelo.
fn line(b: &Body, knees: bool, wide: f32) -> Option<(f32, bool)> {
    let [s, h, f] = if knees { side(b, [SHOULDERS, HIPS, KNEES], wide)? } else { side(b, [SHOULDERS, HIPS, ANKLES], wide).or_else(|| side(b, [SHOULDERS, HIPS, KNEES], wide))? };
    Some(bent(s, h, f))
}

fn bent(s: P, h: P, f: P) -> (f32, bool) {
    let there = if (f.0 - s.0).abs() < 0.01 { s.1 } else { s.1 + (f.1 - s.1) * (h.0 - s.0) / (f.0 - s.0) };
    (angle(s, h, f), h.1 > there)
}

/// Qué decir de la cadera si no está en la recta. Hundida se nota antes que levantada, y es peor para la espalda.
fn hips(a: f32, low: bool) -> Option<&'static str> {
    if low && a < 165.5 { Some("cadera-baja") } else if !low && a < 154.0 { Some("cadera-alta") } else { None }
}

/// La cabeza metida hacia el pecho: la nariz queda por detrás de la oreja, hacia los pies. Solo si es muy claro, que según
/// desde dónde se mire cambia bastante.
fn hanging(b: &Body, along: impl Fn(P, P) -> f32, wide: f32) -> bool {
    side(b, [NOSE, EARS], wide).is_some_and(|[n, e]| along(n, e) < -0.15)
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

/// Una pierna que va y viene, a veces con el brazo contrario.
#[derive(Clone, Copy, PartialEq)]
enum Limb {
    /// Boca arriba: se alejan la pierna y el brazo contrario.
    Bug,
    /// A cuatro patas, lo mismo.
    Dog,
    /// A cuatro patas, la pierna doblada hacia el techo.
    Kick,
    /// De pie, la pierna hacia atrás.
    Back,
}

enum Kind {
    Squat { split: bool },
    /// Subir el cuerpo entero: de puntillas o a un escalón. Lo que hay que subir, en troncos, y qué decir si no llega.
    Rise { goal: f32, short: &'static str, lean: bool },
    Bend(Bend),
    /// El puente con una pierna: manda la que apoya.
    OneLegBridge,
    Crunch,
    Plank { knees: bool, arms: bool },
    Wall,
    Knees,
    Climber,
    Pedal,
    Limb(Limb),
    Superman,
    Box,
}

/// Cómo se mira cada uno, y los segundos que debería durar una repetición como poco: más seguidas, van demasiado rápido.
fn kind(exercise: &str) -> Option<(Kind, f64)> {
    let push = |goal, trunk, straight| Kind::Bend(Bend { joints: [SHOULDERS, ELBOWS, WRISTS], rest: 142.0, goal, trunk, short: "pecho", back: Some("estira"), straight });
    let legs = |rest, goal, trunk, short| Kind::Bend(Bend { joints: [SHOULDERS, HIPS, KNEES], rest, goal, trunk, short, back: None, straight: None });
    Some(match exercise {
        "sentadilla" => (Kind::Squat { split: false }, 1.4),
        "sentarse" => (Kind::Squat { split: false }, 1.6),
        "zancada" => (Kind::Squat { split: true }, 1.4),
        "paso_atras" => (Kind::Squat { split: true }, 1.6),
        "talones" => (Kind::Rise { goal: 0.11, short: "sube-talones", lean: false }, 0.8),
        "escalon" => (Kind::Rise { goal: 0.32, short: "sube-escalon", lean: true }, 1.6),
        "flexion" => (push(94.0, (-40.0, 45.0), Some(false)), 1.2),
        "flexion_rodillas" => (push(94.0, (-40.0, 55.0), Some(true)), 1.2),
        "flexion_mesa" => (push(110.0, (20.0, 75.0), Some(false)), 1.2),
        "flexion_pared" => (push(100.0, (45.0, 90.0), None), 1.2),
        "fondos" => (Kind::Bend(Bend { joints: [SHOULDERS, ELBOWS, WRISTS], rest: 140.0, goal: 112.0, trunk: (50.0, 90.0), short: "baja", back: Some("estira"), straight: None }), 1.2),
        "puente" => (legs(142.0, 160.0, (-60.0, 50.0), "sube-cadera"), 1.2),
        "puente_una" => (Kind::OneLegBridge, 1.2),
        "piernas" => (legs(150.0, 115.0, (-25.0, 30.0), "sube-piernas"), 1.6),
        "abdominal" => (Kind::Crunch, 1.2),
        "plancha" => (Kind::Plank { knees: false, arms: false }, 0.0),
        "plancha_alta" => (Kind::Plank { knees: false, arms: true }, 0.0),
        "plancha_rodillas" => (Kind::Plank { knees: true, arms: false }, 0.0),
        "pared" => (Kind::Wall, 0.0),
        "marcha" => (Kind::Knees, 0.0),
        "escalador" => (Kind::Climber, 0.0),
        "bici_suelo" => (Kind::Pedal, 1.1),
        "bicho" => (Kind::Limb(Limb::Bug), 1.6),
        "cuadrupedia" => (Kind::Limb(Limb::Dog), 1.6),
        "patada" => (Kind::Limb(Limb::Kick), 1.1),
        "pierna_atras" => (Kind::Limb(Limb::Back), 1.1),
        "superman" => (Kind::Superman, 1.2),
        "boxeo" => (Kind::Box, 0.0),
        _ => return None,
    })
}

/// ¿Se sabe mirar este ejercicio? Los demás, por tiempo, como sin cámara.
pub fn knows(exercise: &str) -> bool {
    kind(exercise).is_some()
}

/// Todos los fallos que se pueden decir: cada uno tiene su frase en ui/src/voz-guion.json, como `camara-…`.
pub const FAULTS: [&str; 35] = [
    "baja", "sube-del-todo", "rapido", "tronco", "rodillas-dentro", "talones-suelo", "rodilla-pasa", "sube-talones", "sube-escalon", "pecho", "estira", "cadera-baja", "cadera-alta",
    "cabeza", "no-tanto", "banco", "sube-cadera", "sube-piernas", "rodillas-rectas", "estira-pierna", "sube-hombros", "solo-hombros", "codos", "demasiado-baja", "rodillas-altas",
    "rodilla-pecho", "sube-pierna", "sube-brazo", "contrario", "pierna-atras", "sube-mas", "a-la-vez", "guardia", "postura", "mueve",
];

/// Un fallo se dice cuando dura esto, en segundos, y no se repite hasta pasado un rato.
const LASTS: f64 = 1.0;
const AGAIN: f64 = 6.0;

/// Lo que va y vuelve: 0 o menos, en reposo; 1 o más, del todo.
struct Swing {
    /// Lo más lejos que ha llegado y cuándo salió del reposo.
    peak: f32,
    since: Option<f64>,
    /// Lo más que ha vuelto desde que llegó del todo.
    valley: f32,
}

#[derive(PartialEq)]
enum Rep {
    Full,
    Short,
    /// Ha llegado, ha vuelto solo a medias y va otra vez.
    Half,
}

impl Default for Swing {
    fn default() -> Self {
        Self { peak: 0.0, since: None, valley: 1.0 }
    }
}

impl Swing {
    fn feed(&mut self, t: f64, p: f32) -> Option<Rep> {
        if p > 0.0 {
            self.since.get_or_insert(t);
            let mut half = false;
            if self.peak >= 1.0 {
                self.valley = self.valley.min(p);
                if p >= 1.0 {
                    half = self.valley < 0.6;
                    self.valley = 1.0;
                }
            }
            self.peak = self.peak.max(p);
            return half.then_some(Rep::Half);
        }
        let old = std::mem::take(self);
        // Menos de un tercio de segundo es un tropiezo del detector.
        (t - old.since? > 0.3).then_some(())?;
        if old.peak >= 1.0 { Some(Rep::Full) } else { (old.peak > 0.33).then_some(Rep::Short) }
    }
}

/// Lo que se está en reposo, para medir desde ahí: baja enseguida hasta el reposo y se aleja de él muy despacio.
#[derive(Default)]
struct Base(Option<f32>);

impl Base {
    /// `v` crece al alejarse del reposo. Devuelve lo que se ha alejado.
    fn off(&mut self, v: f32) -> f32 {
        let b = self.0.get_or_insert(v);
        *b += (v - *b) * if v < *b { 0.25 } else { 0.004 };
        v - *b
    }
}

/// Lo que se separa el muslo de la vertical, en grados: de pie hasta aquí, y desde aquí es bajar del todo. Medido con él en
/// 3D: de pie, 11 (casi siempre menos de 25); completas, 69-84; a medias, 32-56. En las zancadas, la pierna que más, 71-83.
const REST: f32 = 26.0;
const LOW: f32 = 62.0;
/// Sin las piernas en 3D este tiempo, se vuelve a contar con la imagen.
const STALE: f64 = 1.0;

/// ¿Se mira en 3D? Los demás, con los puntos de siempre. Probado con una grabación de los 28 (2026-12-20): subir de puntillas se
/// nota 2 cm; en el escalón, la encimera y la patada el cuerpo se ve mal; en la plancha alta, unos brazos rectos parecen doblados;
/// en la pared y el boxeo no se gana nada.
pub fn solid(exercise: &str) -> bool {
    knows(exercise) && !matches!(exercise, "talones" | "escalon" | "flexion_mesa" | "patada" | "plancha_alta" | "pared" | "boxeo")
}

/// En las zancadas, lo que se doblan las rodillas: con los pies ya separados, los muslos no vuelven a colgar rectos. Medido:
/// abajo, 85-118 grados; arriba, 15-40 si se juntan los pies y unos 50 si no, así que el reposo se aprende.
const SPLIT: (f32, f32) = (42.0, 82.0);
/// El codo en 3D no llega a verse recto: con el brazo estirado da unos 110-135 grados, y con el pecho abajo, 80 (medido).
const ARM: (f32, f32) = (104.0, 90.0);
/// Los límites están entre el muñeco que lo hace bien y el que lo hace a medias: una persona que empieza no siempre lo hace bien,
/// y su grabación solo dice cuánto se equivoca el modelo. De rodillas: bien, 46; a medias, 115. En el banco: 81 y 120.
const ARM_KNEES: (f32, f32) = (110.0, 94.0);
const ARM_BENCH: (f32, f32) = (122.0, 100.0);
/// La cadera al subir las piernas: bien, 91; a medias, 126.
const LEGS_UP: (f32, f32) = (150.0, 115.0);

pub struct Coach {
    kind: Kind,
    /// Las piernas en 3D y cuándo, y hacia dónde cae el suelo visto desde esa cámara.
    legs: Option<(f64, Legs)>,
    pub floor: Floor,
    /// Lo que se mira ahora viene del 3D.
    solid: bool,
    /// En las zancadas, lo que hay que doblar las rodillas.
    bend: f32,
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
    /// Ángulo suavizado, y lo que va y vuelve (en algunos, uno por pierna).
    now: Option<f32>,
    /// La recta del cuerpo, muy suavizada: hundirse un poco son pocos grados.
    flat: Option<f32>,
    /// Lo que mide el tronco en la imagen, y el medio entre las dos piernas.
    size: Option<f32>,
    mid: f32,
    swing: [Swing; 2],
    /// El reposo de lo que se mide.
    base: [Base; 2],
    /// Desde cuándo dura cada cosa.
    bad: Option<(&'static str, f64)>,
    told: Option<(&'static str, f64)>,
    good: Option<f64>,
    last_good: f64,
    /// En lo más hondo de esta repetición: cuántas imágenes, y en cuántas se ha visto cada fallo.
    deep: u32,
    marks: Vec<(&'static str, u32)>,
    /// Cuánto debería durar una, cuándo acabó la anterior y cuántas van demasiado seguidas.
    least: f64,
    ended: Option<f64>,
    hurry: u32,
    /// Qué pierna va delante, cuándo cambió y cuántas veces.
    lead: i8,
    turned: Option<f64>,
    turns: u32,
    reach: f32,
    /// Lo más lejos que han llegado los brazos y las piernas en esta repetición. A cuatro patas, lo que le falta a cada pie para
    /// llegar a la línea de la espalda, cuando más arriba ha estado.
    far: [f32; 2],
    /// Lo que se han movido las manos hace poco.
    hands: Vec<(f64, f32)>,
    old: Option<[P; 2]>,
}

impl Coach {
    pub fn new(exercise: &str) -> Option<Self> {
        let (kind, least) = kind(exercise)?;
        // En una zancada se baja algo menos que en una sentadilla.
        let squats = Squats::to(if matches!(kind, Kind::Squat { split: true }) { 0.45 } else { 0.6 });
        Some(Self {
            kind, legs: None, floor: Floor::default(), solid: false, bend: if exercise == "paso_atras" { SPLIT.1 + 8.0 } else { SPLIT.1 }, least, squats, n: 0, hold: false, ready: false, fault: "", faults: 0, seen: None, now: None, flat: None, size: None, mid: 0.0, swing: Default::default(), base: Default::default(), bad: None, told: None, good: None,
            last_good: f64::MIN, deep: 0, marks: vec![], ended: None, hurry: 0, lead: 0, turned: None, turns: 0, reach: 0.0, far: [0.0; 2], hands: vec![], old: None,
        })
    }

    /// Otra serie: lo que ya sabe de la persona, vale.
    pub fn restart(&mut self) {
        (self.n, self.faults, self.fault) = (0, 0, "");
        (self.bad, self.told, self.ended, self.hurry, self.turns) = (None, None, None, 0, 0);
        (self.squats.n, self.squats.short, self.squats.half) = (0, 0, 0);
        self.rest();
    }

    /// No hay ninguna repetición a medias.
    fn rest(&mut self) {
        (self.swing, self.deep, self.far) = (Default::default(), 0, [0.0; 2]);
        self.marks.clear();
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

    /// Una imagen de lo más hondo, con los fallos que se ven en ella. Se juzgan juntas al acabar la repetición.
    fn watch(&mut self, what: &[(&'static str, bool)]) {
        self.deep += 1;
        for &(w, _) in what.iter().filter(|x| x.1) {
            match self.marks.iter_mut().find(|m| m.0 == w) {
                Some(m) => m.1 += 1,
                None => self.marks.push((w, 1)),
            }
        }
    }

    /// Acaba una repetición: cuenta, y se dice lo que más se ha hecho mal en ella.
    fn done(&mut self, t: f64) {
        self.n += 1;
        let quick = self.ended.replace(t).is_some_and(|e| t - e < self.least);
        self.hurry = if quick { self.hurry + 1 } else { 0 };
        let worst = self.marks.iter().filter(|m| m.1 >= 3 && m.1 * 5 >= self.deep * 2).max_by_key(|m| m.1).map(|m| m.0);
        if let Some(w) = worst {
            self.say(t, w);
        } else if self.hurry >= 2 {
            self.hurry = 0;
            self.say(t, "rapido");
        }
        self.deep = 0;
        self.marks.clear();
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

    /// Lo que va y vuelve, con lo que se dice si se queda corto o no vuelve del todo.
    fn count(&mut self, t: f64, p: f32, short: &'static str, back: Option<&'static str>) {
        match self.swing[0].feed(t, p) {
            Some(Rep::Full) => self.done(t),
            Some(Rep::Short) => self.say(t, short),
            Some(Rep::Half) => {
                if let Some(w) = back {
                    self.say(t, w);
                }
            }
            None => {}
        }
    }

    fn smooth(&mut self, v: f32) -> f32 {
        let v = self.now.map_or(v, |o| o + (v - o) * 0.6);
        self.now = Some(v);
        v
    }

    /// La cadera respecto a la recta del cuerpo. Los dos lados de la recta, con signo: si no, en el medio no promedia.
    fn straight(&mut self, (a, low): (f32, bool)) -> (f32, bool) {
        let v = if low { a - 180.0 } else { 180.0 - a };
        let v = self.flat.map_or(v, |o| o + (v - o) * 0.2);
        self.flat = Some(v);
        (180.0 - v.abs(), v < 0.0)
    }

    /// Como `feed`, con el cuerpo en 3D. Da `false` si no puede: aún no sabe dónde está el suelo, porque no le ha visto de pie.
    pub fn feed_solid(&mut self, t: f64, s: &Solid, run: bool) -> bool {
        let legs = Legs::of(s);
        // A mitad de una repetición, no: se iría detrás de las piernas.
        if self.swing[0].since.is_none() {
            self.floor.learn(&legs);
        }
        let Some(down) = self.floor.down() else { return false };
        // En los que cada lado hace lo mismo.
        let both = matches!(self.kind, Kind::Bend(_) | Kind::Plank { .. } | Kind::Wall | Kind::Crunch | Kind::Superman | Kind::Rise { .. });
        let Some(b) = aside(s, down, both) else { return false };
        self.change(true);
        self.legs = Some((t, legs));
        if let Kind::Squat { split } = self.kind {
            self.thighs(t, legs, &b, split, run);
        } else {
            self.see(t, Some(&b), 1.0, run);
        }
        true
    }

    /// De la imagen al 3D, o al revés: las medidas de uno no valen para el otro. Lo contado, sí.
    fn change(&mut self, solid: bool) {
        if self.solid != solid {
            self.solid = solid;
            (self.now, self.flat, self.size, self.base, self.bad, self.old) = (None, None, None, Default::default(), None, None);
            self.rest();
        }
    }

    /// Sentadillas y zancadas, por lo que se inclina el muslo: da igual desde dónde se vea.
    fn thighs(&mut self, t: f64, legs: Legs, b: &Body, split: bool, run: bool) {
        self.seen = Some(t);
        let Some(down) = self.floor.down() else { return };
        self.ready = true;
        let [l, r] = legs.thighs(down);
        let v = self.smooth(if split { legs.knees() } else { (l + r) / 2.0 });
        let (rest, goal) = if split {
            let off = self.base[1].off(v);
            (SPLIT.0.max(v - off + 8.0).min(self.bend - 15.0), self.bend)
        } else {
            (REST, LOW)
        };
        let p = (v - rest) / (goal - rest);
        if !run {
            return;
        }
        if p > 0.6 {
            let trunk = side(b, [SHOULDERS, HIPS], 1.0).map_or(0.2, |[s, h]| dist(s, h)).max(0.04);
            // Los talones no se miran: en 3D salen despegados 7-12 cm aunque estén en el suelo.
            let inside = !split && legs.knock(down).is_some_and(|k| k < 0.7);
            self.watch(&[("tronco", legs.lean(down) > if split { 35.0 } else { 53.0 }), ("rodillas-dentro", inside), ("rodilla-pasa", split && knee_over(b, trunk, 1.0, 0.16))]);
        }
        self.count(t, p, "baja", Some("sube-del-todo"));
    }

    /// `t`, en segundos. Sin `run` solo mira, sin contar.
    pub fn feed(&mut self, t: f64, b: Option<&Body>, wide: f32, run: bool) {
        if b.is_some() {
            // Entre medias puede llegar alguna imagen sin 3D: no se mezclan.
            if self.legs.is_some_and(|l| (0.0..STALE).contains(&(t - l.0))) {
                return;
            }
            self.change(false);
        }
        self.see(t, b, wide, run);
    }

    fn see(&mut self, t: f64, b: Option<&Body>, wide: f32, run: bool) {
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
        // Lo lejos que queda un punto de otro a lo largo del cuerpo, hacia la cabeza, en troncos.
        let up = ((shoulder.0 - hip.0) / trunk, (shoulder.1 - hip.1) / trunk);
        let along = |p: P, o: P| ((p.0 - o.0) * up.0 + (p.1 - o.1) * up.1) / trunk;
        // De frente, los hombros se ven separados.
        let front = match (at(b, SHOULDERS[0], wide), at(b, SHOULDERS[1], wide)) {
            (Some(l), Some(r)) => (l.0 - r.0).abs() / trunk,
            _ => 0.0,
        };
        if !run {
            self.rest();
        }
        match &self.kind {
            Kind::Squat { split } => {
                let split = *split;
                let (n, short, half) = (self.squats.n, self.squats.short, self.squats.half);
                self.squats.feed(t, Some(b), wide, run);
                (self.seen, self.ready) = (self.squats.seen, self.squats.ready());
                let drop = self.squats.drop;
                let lift = side(b, [HEELS, TOES], wide).map(|[h, f]| (f.1 - h.1) / trunk);
                if drop < 0.08 && let Some(l) = lift {
                    let b = self.base[0].0.get_or_insert(l);
                    *b += (l - *b) * 0.1;
                }
                if run && drop > 0.35 {
                    let apart = |j: [usize; 2]| Some((at(b, j[0], wide)?.0 - at(b, j[1], wide)?.0).abs());
                    let knees_in = !split && front > 0.5 && matches!((apart(KNEES), apart(ANKLES)), (Some(k), Some(a)) if k < a * 0.8);
                    let heels = !split && front < 0.5 && matches!((lift, self.base[0].0), (Some(l), Some(o)) if l - o > 0.10);
                    self.watch(&[("tronco", lean < if split { 60.0 } else { 37.0 }), ("rodillas-dentro", knees_in), ("talones-suelo", heels), ("rodilla-pasa", split && front < 0.5 && knee_over(b, trunk, wide, 0.07))]);
                }
                if self.squats.short > short {
                    self.say(t, "baja");
                    self.rest();
                }
                if self.squats.half > half {
                    self.say(t, "sube-del-todo");
                }
                if self.squats.n > n {
                    self.done(t);
                }
            }
            Kind::Rise { goal, short, lean: check } => {
                let (goal, short, check) = (*goal, *short, *check);
                self.seen = Some(t);
                // La altura de todo el cuerpo: al subir, en la imagen baja el número.
                let size = *self.size.get_or_insert(trunk);
                self.size = Some(size + (trunk - size) * 0.03);
                let y = self.smooth((shoulder.1 + hip.1) / 2.0 / size);
                let d = self.base[0].off(-y);
                self.ready = lean > 45.0;
                if !run || !self.ready {
                    return;
                }
                let p = (d - goal * 0.35) / (goal * 0.65);
                if p > 0.3 {
                    self.watch(&[("tronco", check && lean < 57.0)]);
                }
                self.count(t, p, short, None);
            }
            Kind::Bend(x) => {
                let Some([a, j, c]) = side(b, x.joints, wide) else { return };
                self.seen = Some(t);
                let (trunk_ok, short, back, straight) = ((x.trunk.0..=x.trunk.1).contains(&lean), x.short, x.back, x.straight);
                let arm = self.solid && short == "pecho";
                let (rest, goal) = match short {
                    "pecho" if arm && straight == Some(true) => ARM_KNEES,
                    "pecho" if arm => ARM,
                    "baja" if self.solid => ARM_BENCH,
                    "sube-piernas" if self.solid => LEGS_UP,
                    _ => (x.rest, x.goal),
                };
                let mut bend = angle(a, j, c);
                // Flexiones en el suelo: con la cámara girada, el codo que se dobla hacia ella parece recto. Lo que baja el hombro
                // sobre la mano, comparado con el brazo estirado, se ve igual desde todas partes: 0,3 con el pecho abajo, 0,6 a medias.
                if short == "pecho" && x.trunk.0 < 0.0 && !self.solid {
                    let h = c.1 - a.1;
                    if !trunk_ok && self.swing[0].since.is_none() {
                        self.base[0].0 = None;
                    } else if bend > 150.0 && h > 0.0 {
                        let top = self.base[0].0.get_or_insert(h);
                        *top += (h - *top) * if h > *top { 0.25 } else { 0.02 };
                    }
                    if let Some(top) = self.base[0].0 {
                        // El ángulo que tendría el codo visto justo de lado.
                        bend = 2.0 * (h / top).clamp(0.0, 1.0).asin().to_degrees();
                    }
                }
                let now = self.smooth(bend);
                self.ready = trunk_ok || self.swing[0].since.is_some();
                if !run {
                    return;
                }
                if !self.ready {
                    return self.wrong(t, Some("postura"));
                }
                let p = (now - rest) / (goal - rest);
                if p > 0.5 {
                    let knee = side(b, [HIPS, KNEES, ANKLES], wide).is_some_and(|[h, k, a]| angle(h, k, a) < 135.0);
                    match short {
                        "sube-piernas" if !self.solid => self.watch(&[("rodillas-rectas", knee)]),
                        "sube-piernas" => self.watch(&[("rodillas-rectas", side(b, [HIPS, KNEES, ANKLES], wide).is_some_and(|[h, k, a]| angle(h, k, a) < 125.0))]),
                        // En el banco, tan abajo sufre el hombro.
                        "baja" if now < 92.0 => self.watch(&[("no-tanto", now < if self.solid { 62.0 } else { 64.0 })]),
                        _ => {}
                    }
                }
                if arm || self.solid && short == "baja" {
                    // Quien estira del todo puede quedarse tan corto que ni pase del reposo: se mira desde lo más que ha estirado.
                    let top = now + self.base[0].off(-now);
                    let high = top - 18.0;
                    if self.swing[1].feed(t, (high - now) / (high - goal).max(10.0)) == Some(Rep::Short) && p <= 0.0 {
                        self.say(t, short);
                    }
                }
                self.count(t, p, short, back);
                let wrong = if short == "baja" {
                    ((hip.0 - c.0).abs() / trunk > 0.58).then_some("banco")
                } else {
                    let l = straight.and_then(|knees| line(b, knees, wide)).map(|l| self.straight(l));
                    // De rodillas, en 3D, la recta sale siempre algo doblada: 149-157.
                    let l = l.map(|(a, low)| (if self.solid && straight == Some(true) && !low { a + 9.0 } else { a }, low));
                    l.and_then(|(a, low)| hips(a, low)).or_else(|| (straight == Some(false) && lean < 45.0 && hanging(b, along, wide)).then_some("cabeza"))
                };
                self.wrong(t, wrong);
            }
            Kind::OneLegBridge => {
                let [Some(l), Some(r)] = [0, 1].map(|k| one(b, [SHOULDERS, HIPS, KNEES, ANKLES], k, wide)) else { return };
                self.seen = Some(t);
                self.ready = lean < 50.0;
                let knee = |x: &[P; 4]| angle(x[1], x[2], x[3]);
                let (on, off) = if knee(&l) < knee(&r) { (l, r) } else { (r, l) };
                let now = self.smooth(angle(on[0], on[1], on[2]));
                if !run {
                    return;
                }
                self.count(t, (now - 142.0) / 18.0, "sube-cadera", None);
                self.wrong(t, (knee(&off) < if self.solid { 113.0 } else { 140.0 }).then_some("estira-pierna"));
            }
            Kind::Crunch => {
                self.seen = Some(t);
                let now = self.smooth(lean);
                let d = self.base[0].off(now);
                self.ready = lean < 60.0;
                if !run {
                    return;
                }
                let p = (d - 6.0) / 10.0;
                if p > 0.8 {
                    self.watch(&[("solo-hombros", d > 50.0)]);
                }
                self.count(t, p, "sube-hombros", None);
            }
            Kind::Plank { knees, arms } => {
                let (knees, arms) = (*knees, *arms);
                let Some(l) = line(b, knees, wide) else { return };
                let (a, low) = self.straight(l);
                self.seen = Some(t);
                let flat = lean < 40.0;
                self.holding(t, flat && a > 145.0);
                if run {
                    let elbow = side(b, [SHOULDERS, ELBOWS, WRISTS], wide);
                    let wrong = if flat {
                        hips(a, low).or_else(|| match elbow {
                            Some([s, e, w]) if arms && angle(s, e, w) < 127.0 => Some("estira"),
                            Some([s, e, _]) if !arms && (e.0 - s.0).abs() / trunk > 0.28 => Some("codos"),
                            _ => hanging(b, along, wide).then_some("cabeza"),
                        })
                    } else {
                        Some("postura")
                    };
                    self.wrong(t, wrong);
                }
            }
            Kind::Wall => {
                let Some([h, k]) = side(b, [HIPS, KNEES], wide) else { return };
                self.seen = Some(t);
                // El muslo, horizontal: de lado y de frente, la rodilla queda a la altura de la cadera.
                let high = (k.1 - h.1) / trunk;
                self.holding(t, lean > 60.0 && high < 0.55);
                if run {
                    // De frente, las rodillas están más cerca de la cámara y parecen más bajas.
                    self.wrong(t, if lean <= 60.0 { Some("tronco") } else if high > if front > 0.5 { 0.5 } else { 0.24 } { Some("baja") } else if high < -0.28 { Some("demasiado-baja") } else { None });
                }
            }
            Kind::Knees => {
                let (Some(l), Some(r)) = (at(b, KNEES[0], wide), at(b, KNEES[1], wide)) else { return };
                self.seen = Some(t);
                // Con la cámara algo girada, una pierna se ve siempre más baja: se cuenta desde el medio.
                let gap = (r.1 - l.1) / trunk;
                self.mid += (gap - self.mid) * if run { 0.04 } else { 0.3 };
                let gap = gap - self.mid;
                // Lo alto que llega la rodilla: 1, a la altura de la cadera.
                self.reach = self.reach.max(1.0 - (l.1.min(r.1) - hip.1) / trunk);
                let low = self.turn(t, gap, 0.15).filter(|_| run).is_some_and(|reach| reach < 0.55);
                if low {
                    self.say(t, "rodillas-altas");
                }
                self.moving(t, run, (lean < 60.0).then_some("tronco"));
            }
            Kind::Climber => {
                let (Some(l), Some(r)) = (at(b, KNEES[0], wide), at(b, KNEES[1], wide)) else { return };
                self.seen = Some(t);
                // Cuánto se separan las rodillas a lo largo del cuerpo, y hasta dónde llega la que va al pecho.
                let (kl, kr) = (along(l, hip), along(r, hip));
                self.reach = self.reach.max(1.0 + kl.max(kr));
                let short = self.turn(t, kl - kr, 0.25).filter(|_| run).is_some_and(|reach| reach < 1.2);
                if lean > 50.0 {
                    self.turned = None;
                    self.holding(t, false);
                    if run {
                        self.wrong(t, Some("postura"));
                    }
                    return;
                }
                if short {
                    self.say(t, "rodilla-pecho");
                }
                // La recta, con la pierna que está estirada.
                let far = [0, 1].into_iter().filter_map(|k| at(b, ANKLES[k], wide)).min_by(|a, b| along(*a, hip).total_cmp(&along(*b, hip)));
                let high = far.map(|f| bent(shoulder, hip, f)).is_some_and(|(a, low)| !low && a < 143.0);
                self.moving(t, run, high.then_some("cadera-alta"));
            }
            Kind::Pedal => {
                let [Some(l), Some(r)] = [0, 1].map(|k| one(b, [HIPS, KNEES, ANKLES], k, wide)) else { return };
                (self.seen, self.ready) = (Some(t), lean < 60.0);
                // La que se aleja tiene que estirarse: se guarda lo más recta que ha estado alguna.
                self.reach = self.reach.max(angle(l[0], l[1], l[2])).max(angle(r[0], r[1], r[2]));
                let turned = self.turn(t, along(l[1], l[0]) - along(r[1], r[0]), 0.4);
                if !run {
                    return;
                }
                self.wrong(t, (lean < 9.0).then_some("sube-hombros"));
                let Some(reach) = turned else { return };
                if reach < 140.0 {
                    self.say(t, "estira-pierna");
                }
                // Una repetición es una vez con cada pierna.
                self.turns += 1;
                if self.turns.is_multiple_of(2) {
                    self.done(t);
                }
            }
            Kind::Limb(how) => {
                let how = *how;
                self.limbs(t, b, wide, run, how, (hip, trunk, lean), along);
            }
            Kind::Superman => {
                let (Some([w]), Some([a])) = (side(b, [WRISTS], wide), side(b, [ANKLES], wide)) else { return };
                (self.seen, self.ready) = (Some(t), lean < 45.0);
                // Lo que suben las manos y los pies desde que estaban en el suelo.
                let (arms, legs) = if self.solid { (0.0, 0.0) } else { (self.base[0].off((hip.1 - w.1) / trunk), self.base[1].off((hip.1 - a.1) / trunk)) };
                if !run {
                    return;
                }
                if self.solid {
                    // Tumbado, en 3D los brazos y los pies apenas se notan: lo que se ve bien es cuánto sube el pecho.
                    let chest = self.base[0].off((hip.1 - shoulder.1) / trunk);
                    // Va despacio, y los puntos tiemblan: se promedia más que en los demás.
                    let chest = self.flat.map_or(chest, |o| o + (chest - o) * 0.25);
                    self.flat = Some(chest);
                    return self.count(t, (chest - 0.07) / 0.09, "sube-mas", None);
                }
                let p = [(arms - 0.10) / 0.28, (legs - 0.07) / 0.18];
                self.far = [self.far[0].max(p[0]), self.far[1].max(p[1])];
                let rep = self.swing[0].feed(t, p[0].max(p[1]));
                if rep.is_none() && self.swing[0].since.is_some() || rep == Some(Rep::Half) {
                    return;
                }
                let [arms, legs] = std::mem::take(&mut self.far);
                if rep.is_some() {
                    if arms >= 1.0 && legs >= 1.0 {
                        self.done(t);
                    } else {
                        self.say(t, if arms.max(legs) >= 1.0 && arms.min(legs) < 0.5 { "a-la-vez" } else { "sube-mas" });
                    }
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
                    let down = (l.1.min(r.1) - shoulder.1) / trunk > 0.5;
                    self.wrong(t, if busy { down.then_some("guardia") } else { Some("mueve") });
                }
            }
        }
    }

    /// Una pierna, y a veces el brazo contrario, que van y vuelven.
    #[allow(clippy::too_many_arguments)]
    fn limbs(&mut self, t: f64, b: &Body, wide: f32, run: bool, how: Limb, (hip, trunk, lean): (P, f32, f32), along: impl Fn(P, P) -> f32) {
        let legs = [0, 1].map(|k| one(b, [SHOULDERS, HIPS, KNEES, ANKLES], k, wide));
        let wrists = [0, 1].map(|k| one(b, [SHOULDERS, WRISTS], k, wide));
        if legs.iter().all(Option::is_none) {
            return;
        }
        self.seen = Some(t);
        self.ready = if how == Limb::Back { lean > 45.0 } else { lean < 50.0 };
        if !run {
            return;
        }
        if !self.ready && self.swing.iter().all(|s| s.since.is_none()) {
            return self.wrong(t, Some("postura"));
        }
        self.wrong(t, None);
        // Hacia dónde mira: las manos están en la pared.
        let ahead = side(b, [WRISTS], wide).map_or(1.0, |[w]| (w.0 - hip.0).signum());
        let shoulder = match (legs[0], legs[1]) {
            (Some(l), Some(r)) => Some(((l[0].0 + r[0].0) / 2.0, (l[0].1 + r[0].1) / 2.0)),
            (l, r) => l.or(r).map(|x| x[0]),
        };
        for k in 0..2 {
            let Some([s, h, n, a]) = legs[k] else { continue };
            let p = match how {
                // En 3D la pierna estirada no se ve recta del todo, y de pie un pie puede quedar algo por detrás del otro.
                Limb::Bug if self.solid => ((-along(a, h) - 0.95) / 0.38).min((angle(h, n, a) - 90.0) / 52.0),
                Limb::Dog if self.solid => ((angle(s, h, n) - 118.0) / 32.0).min((angle(h, n, a) - 80.0) / 32.0),
                Limb::Back if self.solid => (self.base[k].off((h.0 - a.0) * ahead / trunk) - 0.1) / 0.45,
                Limb::Bug => ((-along(a, h) - 1.02) / 0.3).min((angle(h, n, a) - 105.0) / 45.0),
                // También con la rodilla: girado, la pierna que viene hacia la cámara parece larga aunque esté doblada.
                Limb::Dog => ((-along(a, h) - 1.02) / 0.25).min((angle(h, n, a) - 80.0) / 70.0),
                Limb::Kick => (angle(s, h, n) - 114.0) / 38.0,
                Limb::Back => ((h.0 - a.0) * ahead / trunk - 0.2) / 0.42,
            };
            let other = self.swing[1 - k].peak;
            if p > 0.6 && p >= self.swing[k].peak * 0.7 && other < p {
                let reach = |i: usize| wrists[i].is_some_and(|[s, w]| along(w, s) > if how == Limb::Bug { 0.62 } else { 0.45 });
                // Con el brazo de este lado, o con ninguno.
                let (right, wrong) = (reach(1 - k), reach(k));
                let arm = matches!(how, Limb::Bug | Limb::Dog) && wrists.iter().all(Option::is_some);
                self.watch(&[
                    ("contrario", arm && wrong && !right), ("sube-brazo", arm && !wrong && !right),
                    ("tronco", how == Limb::Back && lean < 60.0), ("rodillas-rectas", how == Limb::Back && angle(h, n, a) < if self.solid { 120.0 } else { 138.0 }),
                ]);
            }
            // A cuatro patas, lo alto que llega el pie se mira contra la línea de la espalda, no contra la cadera: con la cámara
            // alta o girada, la perspectiva inclina las dos a la vez. Solo con la pierna ya estirada: doblada, el pie sube sin que suba ella. Bien hecho, queda por encima; baja, al menos 0,2 por debajo.
            if self.swing[k].since.is_none() {
                self.far[k] = f32::MAX;
            }
            if let (Limb::Dog, Some(s), true) = (how, shoulder, p > 0.33 && angle(h, n, a) > 148.0) {
                let slope = (s.1 - hip.1) / (s.0 - hip.0 + f32::EPSILON);
                self.far[k] = self.far[k].min((a.1 - h.1 - slope * (a.0 - h.0)) / trunk);
            }
            let low = how == Limb::Dog && self.far[k] < f32::MAX && self.far[k] > 0.12;
            let short = match how {
                _ if low => "sube-pierna",
                Limb::Bug | Limb::Dog => "estira-pierna",
                Limb::Kick => "sube-pierna",
                Limb::Back => "pierna-atras",
            };
            match self.swing[k].feed(t, p) {
                Some(Rep::Full) => {
                    if low {
                        self.marks.push(("sube-pierna", self.deep.max(3)));
                    }
                    self.done(t);
                }
                // Justo después de una buena, es esa misma pierna acabando de bajar.
                Some(Rep::Short) if other < 0.4 && self.ended.is_none_or(|e| t - e > 0.8) => self.say(t, short),
                _ => {}
            }
        }
    }

    /// Las piernas se turnan. Al cambiar, devuelve lo alto que llegó la anterior.
    fn turn(&mut self, t: f64, gap: f32, far: f32) -> Option<f32> {
        let lead = if gap > far { 1 } else if gap < -far { -1 } else { return None };
        if lead == self.lead {
            return None;
        }
        // Un cambio y otro enseguida es un tropiezo del detector: no dice hasta dónde ha llegado la pierna.
        let whole = self.lead != 0 && self.turned.is_none_or(|x| t - x > 0.25);
        (self.lead, self.turned) = (lead, Some(t));
        let reach = std::mem::take(&mut self.reach);
        whole.then_some(reach)
    }

    /// Sin parar; y, si se mueve, lo que haga mal.
    fn moving(&mut self, t: f64, run: bool, what: Option<&'static str>) {
        let busy = self.turned.is_some_and(|x| t - x < 1.8);
        self.holding(t, busy);
        if run {
            self.wrong(t, if busy { what } else { Some("mueve") });
        }
    }
}

/// En una zancada, la rodilla de delante más allá de la punta del pie.
fn knee_over(b: &Body, trunk: f32, wide: f32, far: f32) -> bool {
    let Some([heel, toe]) = side(b, [HEELS, TOES], wide) else { return false };
    let ahead = (toe.0 - heel.0).signum();
    let legs = [0, 1].map(|k| one(b, [KNEES, ANKLES, TOES], k, wide));
    legs.into_iter().flatten().max_by(|a, b| (a[1].0 * ahead).total_cmp(&(b[1].0 * ahead))).is_some_and(|[k, a, t]| dist(a, t) < trunk * 0.7 && (k.0 - t.0) * ahead / trunk > far)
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
                b[KNEES[k]][0] -= 0.36 * (t / 1.2 * TAU + k as f32 * PI).sin().max(0.0);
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

    /// De pie, con los muslos a `l` y `r` grados y el tronco a `trunk`, en 3D, vistos por una cámara inclinada `tilt` hacia abajo.
    fn legs(l: f32, r: f32, trunk: f32, tilt: f32) -> Solid {
        let turn = |[x, y, z]: [f32; 3]| {
            let (s, c) = tilt.to_radians().sin_cos();
            [x, y * c - z * s, y * s + z * c]
        };
        let (mut b, t) = ([[0.0; 3]; 33], trunk.to_radians());
        for (k, x, a) in [(0, 0.1, l), (1, -0.1, r)] {
            let knee = [x, 0.45 * a.to_radians().cos(), -0.45 * a.to_radians().sin()];
            b[HIPS[k]] = turn([x, 0.0, 0.0]);
            b[SHOULDERS[k]] = turn([x * 1.8, -0.5 * t.cos(), -0.5 * t.sin()]);
            b[KNEES[k]] = turn(knee);
            b[ANKLES[k]] = turn([x, knee[1] + 0.42, knee[2]]);
        }
        b
    }

    #[test]
    fn thighs_count_from_any_angle() {
        let go = |exercise: &str, deep: (f32, f32), trunk: f32, tilt: f32| {
            let mut c = Coach::new(exercise).unwrap();
            for i in 0..(14.0 * FPS) as usize {
                let t = i as f32 / FPS as f32;
                let w = if t < 2.0 { 0.0 } else { wave(t - 2.0, 3.0) };
                assert!(c.feed_solid(t as f64, &legs(5.0 + (deep.0 - 5.0) * w, 5.0 + (deep.1 - 5.0) * w, trunk * w, tilt), t > 1.0));
            }
            (c.n, c.fault)
        };
        for tilt in [0.0, 35.0] {
            assert_eq!(go("sentadilla", (80.0, 78.0), 20.0, tilt), (4, ""), "completas, con la cámara a {tilt}");
            assert_eq!(go("sentadilla", (45.0, 45.0), 18.0, tilt), (0, "baja"), "a medias, con la cámara a {tilt}");
            assert_eq!(go("sentadilla", (80.0, 80.0), 70.0, tilt), (4, "tronco"));
            assert_eq!(go("zancada", (80.0, 100.0), 10.0, tilt), (4, ""), "zancadas, con la cámara a {tilt}");
        }
        assert!(Legs::of(&legs(15.0, 14.0, 60.0, 0.0)).standing(), "echado sobre la mesa");
        assert!(!Legs::of(&legs(85.0, 90.0, 10.0, 0.0)).standing(), "sentado");
        assert!(FAULTS.contains(&"baja") && solid("sentadilla") && !solid("boxeo"));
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
        assert!(all.iter().all(|e| knows(e["id"].as_str().unwrap())));
    }

    #[test]
    fn every_fault_can_be_said() {
        let said: serde_json::Map<String, serde_json::Value> = serde_json::from_str(include_str!("../../ui/src/voz-guion.json")).unwrap();
        for f in FAULTS {
            let any = said.keys().any(|k| k == &format!("camara-{f}") || k.starts_with(&format!("camara-{f}:")));
            assert!(any, "falta la frase de «{f}»");
        }
    }

    #[test]
    fn half_way_back_and_hurried() {
        // De cuclillas a medio subir y otra vez abajo.
        let squat = |drop: f32, i: usize| body(&[(SHOULDERS, (0.5, 0.25 + drop)), (HIPS, (0.5, 0.5 + drop)), (KNEES, (0.6, 0.72)), (ANKLES, (0.5, 0.95)), (HEELS, (0.48, 0.97)), (TOES, (0.6, 0.97))], i);
        let mut c = Coach::new("sentadilla").unwrap();
        run(&mut c, 0.0, 1.5, |_, i| squat(0.0, i));
        run(&mut c, 1.5, 1.5, |t, i| squat(0.2 * (t / 1.5), i));
        run(&mut c, 3.0, 8.0, |t, i| squat(0.2 - 0.14 * wave(t, 2.5), i));
        assert_eq!((c.n, c.fault), (0, "sube-del-todo"));
        let mut c = Coach::new("sentadilla").unwrap();
        run(&mut c, 0.0, 1.5, |_, i| squat(0.0, i));
        run(&mut c, 1.5, 6.0, |t, i| squat(0.2 * wave(t, 1.0), i));
        assert!(c.n >= 4, "deprisa también cuentan: {}", c.n);
        assert_eq!(c.fault, "rapido");
    }
}
