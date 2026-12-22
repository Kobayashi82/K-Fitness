//! Sesión guiada en la cinta: la app lleva la velocidad y la inclinación, por tramos.
//!
//! La arranca siempre la persona, con el botón de la cinta. Si la para, la sesión espera. Si cambia la velocidad o la
//! inclinación, se respeta, y ese ajuste vale para lo que queda. No sabe nada de Bluetooth: recibe lo que marca la cinta
//! y devuelve la orden que toca.

use anyhow::{Result, anyhow};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{injury::Ease, settings, walk, treadmill::{Phase, SLACK, Seen, burn}};

/// Milisegundos desde que arranca hasta que la app toma el mando.
const TAKE: i64 = 5_000;
/// Entre una orden y la siguiente.
const PACE: i64 = 3_000;
/// Un valor quieto este tiempo es el que quiere quien anda: con los botones se pasa por los de en medio.
const STILL: i64 = 2_000;
/// Si la cinta no ha hecho caso en este tiempo, es que se ha tocado a la vez.
const DEAF: i64 = 6_000;
/// Sin datos durante este tiempo se vuelve a tomar el mando desde cero.
const GAP: i64 = 5_000;
/// Sin datos tanto rato, ya no está andando.
const LOST: i64 = 15 * 60_000;
/// La del día anterior no sigue sola, salvo que se parara hace menos de esto: puede haber dado la medianoche.
const NIGHT: i64 = 3_600_000;
/// Cambio de velocidad en cada orden.
const STEP: f64 = 0.5;
const SLOWEST: f64 = 1.5;
/// Al acabar, antes de parar la banda: (hasta cuántos segundos, a qué velocidad), en llano.
const COOL: [(f64, f64); 2] = [(60.0, 2.0), (100.0, 1.5)];
/// Con la sesión acabada y la banda sin moverse este tiempo, se da por parada aunque la cinta diga «pausa».
const STOPPED: i64 = 15_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Caps {
    pub speed: f64,
    pub incline: f64,
    /// La inclinación, cuando las cuestas son las de la ruta.
    #[serde(default = "steepest")]
    pub route: f64,
    /// Lo más rápido al correr: el tope de `speed` es para andar.
    #[serde(default = "run_top")]
    pub run: f64,
}

fn steepest() -> f64 {
    15.0
}

fn run_top() -> f64 {
    8.0
}

fn run_start() -> f64 {
    7.0
}

impl Default for Caps {
    fn default() -> Self {
        Self { speed: 6.0, incline: 6.0, route: steepest(), run: run_top() }
    }
}

/// Lo que se ha aprendido de cada uno: su ritmo cómodo y sus cuestas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub speed: f64,
    pub incline: f64,
    /// Sesiones terminadas: cada vez toca otro tipo.
    pub done: i64,
    /// Al correr: el trote cómodo y las sesiones de correr terminadas, que van alargando los ratos de trote.
    #[serde(default = "run_start")]
    pub run: f64,
    #[serde(default)]
    pub runs: i64,
    /// Cuando las cuestas son las de la ruta: lo que se les suma (o quita), en %.
    #[serde(default)]
    pub ground: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    /// Por distancia; si no, por tiempo.
    pub km: bool,
    /// Kilómetros o minutos.
    pub amount: f64,
    /// Correr: ratos de trote con ratos andando, en vez de un paseo.
    #[serde(default)]
    pub run: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub speed: f64,
    pub incline: f64,
    /// Lo que dura al ritmo previsto.
    pub seconds: f64,
}

impl Part {
    fn meters(&self) -> f64 {
        self.speed / 3.6 * self.seconds
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Esperando a que arranque la cinta.
    Waiting,
    /// Acaba de arrancar: aún no se toca nada.
    Taking,
    Going,
    Paused,
    /// Se quedó a medias otro día: sigue guardada, pero hay que decir que se sigue.
    Parked,
    /// Hecha del todo: un rato suave antes de parar.
    Cooling,
    /// Hecha del todo, o terminada antes: solo falta que se pare la banda.
    Ending,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    Set { speed: f64, incline: f64 },
    Stop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Guide {
    pub title: String,
    pub goal: Goal,
    pub parts: Vec<Part>,
    pub state: State,
    /// Tramo actual y lo que se lleva de él, en segundos o metros.
    pub part: usize,
    pub at: f64,
    pub seconds: f64,
    pub meters: f64,
    #[serde(default)]
    pub kcal: f64,
    /// Lo que se ha cambiado con los botones, sobre lo previsto.
    pub more_speed: f64,
    pub more_incline: f64,
    /// Las cuestas son las de la ruta.
    #[serde(default)]
    pub ground: bool,
    /// De correr: lo que se ajusta es el trote.
    #[serde(default)]
    pub run: bool,
    /// Se ha llegado al final, sin cortarla antes.
    pub complete: bool,
    /// Milisegundos Unix del último cambio de estado.
    pub since: i64,
    /// Ya se ha ajustado el nivel con ella: al seguirla después de terminarla, no se ajusta otra vez.
    #[serde(default)]
    pub learned: bool,
    caps: Caps,
    asked: Option<(f64, f64)>,
    asked_at: i64,
    reached: bool,
    last: (f64, f64),
    last_at: i64,
    still: i64,
    /// Segundos que marcaba la cinta, y cuándo (milisegundos). -1: aún no se sabe, lo primero que marque es el punto de partida.
    count: i64,
    #[serde(default)]
    count_at: i64,
    /// De los tramos ya pasados, la velocidad y la cuesta que llevaban al acabar.
    #[serde(default)]
    went: Vec<(f64, f64)>,
    /// Cuánto rato se ha llevado cada ajuste, sin contar calentar y aflojar.
    #[serde(default)]
    kept: Vec<Kept>,
    /// Segundos que se lleva del rato suave del final, y si lo ha tocado quien anda (entonces no se le manda más velocidad).
    #[serde(default)]
    cooled: f64,
    #[serde(default)]
    own_cool: bool,
}

/// Un ajuste (km/h y %, sobre lo previsto) y los segundos que se ha llevado. `trot`: trotando.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kept {
    speed: f64,
    incline: f64,
    trot: bool,
    seconds: f64,
}

/// El valor que parte el tiempo por la mitad: un rato corto muy por encima o por debajo no lo mueve.
fn middle(mut l: Vec<(f64, f64)>) -> f64 {
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = l.iter().map(|x| x.1).sum::<f64>() / 2.0;
    let mut sum = 0.0;
    l.iter().find(|x| { sum += x.1; sum >= half }).map_or(0.0, |x| x.0)
}

/// Los ratos de correr según las sesiones de correr ya hechas: segundos trotando, segundos andando y cuántas veces.
/// Empieza como los planes de «del sofá a 5 km»: un minuto de trote, dos andando, y sube poco a poco.
const RUNS: [(f64, f64, usize); 12] = [
    (60.0, 120.0, 6), (60.0, 90.0, 8), (90.0, 120.0, 6), (90.0, 90.0, 8), (120.0, 90.0, 6), (180.0, 90.0, 5),
    (240.0, 120.0, 4), (300.0, 120.0, 4), (480.0, 120.0, 3), (600.0, 120.0, 3), (900.0, 120.0, 2), (1500.0, 0.0, 1),
];

/// Correr para quien empieza: calentar andando, ratos de trote con ratos andando entre medias, y aflojar. Lo que
/// sobra del tiempo, andando. Cada sesión de correr terminada alarga un poco el trote. Cuestas del plan: el trote al
/// 1 % (como fuera), los ratos andando a media cuesta y lo que sobra, cuesta y llano cada 2 minutos; calentar y aflojar, en llano.
fn build_run(level: &Level, caps: Caps, goal: Goal, now: i64) -> Result<Guide> {
    let walk = level.speed.clamp(SLOWEST, caps.speed.max(SLOWEST));
    let run = level.run.clamp(walk + 0.5, caps.run.max(walk + 0.5));
    let part = |name: &str, speed: f64, seconds: f64| Part { name: name.into(), speed: (speed.max(SLOWEST) * 10.0).round() / 10.0, incline: 0.0, seconds };
    let up = |p: Part, incline: f64| Part { incline: incline.clamp(0.0, caps.incline).round(), ..p };
    let hill = level.incline.clamp(1.0, caps.incline.max(1.0));
    let size = |p: &Part| if goal.km { p.meters() } else { p.seconds };
    let total = if goal.km { goal.amount * 1000.0 } else { goal.amount * 60.0 };
    let (on, off, times) = RUNS[(level.runs.max(0) as usize).min(RUNS.len() - 1)];
    let mut parts = vec![part("Calentar", walk - 0.8, 120.0), part("Calentar", walk, 180.0)];
    let cool = [part("Aflojar", walk - 0.5, 120.0), part("Aflojar", walk - 1.2, 60.0)];
    let mut left = total - parts.iter().chain(&cool).map(size).sum::<f64>();
    for i in 0..times {
        let trot = up(part("Trotar", run, on), 1.0);
        if left < size(&trot) {
            break;
        }
        left -= size(&trot);
        parts.push(trot);
        // Tras el último trote ya viene aflojar, o andar lo que sobra.
        let rest = up(part("Andar", walk, off), (hill / 2.0).max(1.0));
        if i + 1 < times && off > 0.0 && left >= size(&rest) {
            left -= size(&rest);
            parts.push(rest);
        }
    }
    // Lo que sobra, andando: 2 minutos de cuesta y 2 de llano, y así; un resto muy corto se suma al último.
    let mut cuesta = true;
    while left > 1.0 {
        let p = up(part("Andar", walk, 120.0), if cuesta { hill } else { 0.0 });
        let s = size(&p);
        let take = if left < s * 1.4 { left } else { s };
        let seconds = if goal.km { take / (p.speed / 3.6) } else { take };
        parts.push(Part { seconds, ..p });
        left -= take;
        cuesta = !cuesta;
    }
    parts.extend(cool);
    Ok(Guide {
        title: "Correr: trote y andar".into(), ground: false, run: true, goal, parts, state: State::Waiting, part: 0, at: 0.0, seconds: 0.0, meters: 0.0, kcal: 0.0, more_speed: 0.0, more_incline: 0.0, complete: false, since: now,
        caps: Caps { speed: caps.run.max(caps.speed), ..caps }, asked: None, asked_at: 0, reached: false, last: (0.0, 0.0), last_at: 0, still: 0, count: 0, count_at: 0, went: vec![], learned: false, kept: vec![], cooled: 0.0, own_cool: false,
    })
}

/// Dos tramos seguidos iguales son uno; y sin cuesta, que no se llame cuesta.
fn tidy(parts: Vec<Part>) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for mut p in parts {
        if p.incline == 0.0 && p.name.starts_with("Cuesta") {
            p.name = "Tranquilo".into();
        }
        match out.last_mut() {
            // Los de calentar y aflojar se cuentan de dos en dos: se quedan.
            Some(l) if !matches!(p.name.as_str(), "Calentar" | "Aflojar") && l.name == p.name && l.speed == p.speed && l.incline == p.incline => l.seconds += p.seconds,
            _ => out.push(p),
        }
    }
    out
}

/// Los tramos de una sesión. `level.done` decide de qué tipo es, para que cada día sea distinta.
pub fn build(level: &Level, caps: Caps, goal: Goal, now: i64) -> Result<Guide> {
    if !(if goal.km { 0.5..=15.0 } else { 5.0..=120.0 }).contains(&goal.amount) {
        return Err(anyhow!(if goal.km { "elige entre medio kilómetro y 15" } else { "elige entre 5 minutos y 2 horas" }));
    }
    if goal.run {
        return build_run(level, caps, goal, now);
    }
    let part = |name: &str, speed: f64, incline: f64, seconds: f64| Part {
        name: name.into(),
        speed: (speed.clamp(SLOWEST, caps.speed.max(SLOWEST)) * 10.0).round() / 10.0,
        incline: incline.clamp(0.0, caps.incline).round(),
        seconds,
    };
    let (v, c) = (level.speed, level.incline);
    let (title, cycle) = match level.done.rem_euclid(5) {
        0 => ("Cambios de ritmo", vec![part("A tu ritmo", v, 0.0, 150.0), part("Más rápido", v + 0.8, 0.0, 90.0), part("Cuesta suave", v - 0.4, c * 2.0 / 3.0, 90.0)]),
        1 => ("Cuestas", vec![part("Llano", v, 0.0, 120.0), part("Cuesta", v - 0.5, c, 120.0)]),
        2 => ("Paseo tranquilo", vec![part("Tranquilo", v - 0.3, 0.0, 240.0), part("Cuesta suave", v - 0.3, (c / 3.0).max(1.0), 180.0)]),
        3 => ("Escalera", [(1.0, "Subiendo"), (2.0, "Subiendo"), (3.0, "Arriba"), (2.0, "Bajando"), (1.0, "Bajando"), (0.0, "Llano")].map(|(k, n)| part(n, v - 0.3, c * k / 3.0, 90.0)).into()),
        _ => ("De todo un poco", vec![part("A tu ritmo", v, 0.0, 120.0), part("Cuesta", v - 0.5, c, 90.0), part("Más rápido", v + 0.8, 0.0, 90.0), part("Cuesta suave", v - 0.5, c / 2.0, 90.0)]),
    };
    // En distancia, los tramos se miden en metros al ritmo previsto: si se va más despacio, se tarda más.
    let size = |p: &Part| if goal.km { p.meters() } else { p.seconds };
    let total = if goal.km { goal.amount * 1000.0 } else { goal.amount * 60.0 };
    let short = if goal.km { total / (v / 3.6) } else { total } < 900.0;
    let k = if short { 0.5 } else { 1.0 };
    let mut parts = vec![part("Calentar", v - 1.2, 0.0, 90.0 * k), part("Calentar", v - 0.5, 0.0, 90.0 * k)];
    let cool = [part("Aflojar", v - 0.7, 0.0, 90.0 * k), part("Aflojar", v - 1.8, 0.0, 60.0 * k)];
    let mut left = total - parts.iter().chain(&cool).map(size).sum::<f64>();
    for p in cycle.iter().cycle() {
        let s = size(p);
        // Un resto muy corto no da para otro tramo: se suma al que hay.
        if left < s * 1.4 {
            let mut p = p.clone();
            p.seconds *= (left / s).max(0.0);
            parts.push(p);
            break;
        }
        parts.push(p.clone());
        left -= s;
    }
    parts.extend(cool);
    let parts = tidy(parts);
    Ok(Guide {
        title: title.into(), ground: false, run: false, goal, parts, state: State::Waiting, part: 0, at: 0.0, seconds: 0.0, meters: 0.0, kcal: 0.0, more_speed: 0.0, more_incline: 0.0, complete: false, since: now,
        caps, asked: None, asked_at: 0, reached: false, last: (0.0, 0.0), last_at: 0, still: 0, count: 0, count_at: 0, went: vec![], learned: false, kept: vec![], cooled: 0.0, own_cool: false,
    })
}

/// Con las cuestas de la ruta: `grade` da la pendiente a tantos metros del principio. Cambia el ritmo como las demás, y
/// en las subidas baja la velocidad. Al calentar y al aflojar, media cuesta.
pub fn build_on(level: &Level, caps: Caps, goal: Goal, now: i64, route: &str, grade: impl Fn(f64) -> f64) -> Result<Guide> {
    // Se va mirando el terreno cada pocos segundos.
    const LOOK: f64 = 15.0;
    const SHORT: f64 = 45.0;
    let mut g = build(level, caps, goal, now)?;
    // Corriendo, los ratos andando siguen la ruta; el trote, como mucho al 2 %, que en cuesta fuerte se hace muy duro.
    const TROT: f64 = 2.0;
    let total: f64 = g.parts.iter().map(|p| g.size(p)).sum();
    let (warm, cool) = (2, g.parts.len() - 2);
    let (mut out, mut meters, mut done): (Vec<Part>, f64, f64) = (vec![], 0.0, 0.0);
    for (i, p) in g.parts.iter().enumerate() {
        let gentle = i < warm || i >= cool;
        let mut left = g.size(p);
        let mut first = true;
        while left > 0.01 {
            let trot = g.run && p.name == "Trotar";
            let slope = ((grade(meters).max(0.0) + level.ground).clamp(0.0, caps.route) * if gentle { 0.5 } else { 1.0 }).min(if trot { TROT } else { f64::MAX });
            let mut incline = slope.round();
            // Un trozo muy corto, por delante o por detrás, no da tiempo ni a que suba el motor: sigue como estaba.
            if let Some(l) = out.last()
                && !first
                && (l.seconds < SHORT || (if goal.km { left / (l.speed / 3.6) } else { left }) < SHORT - 0.01)
            {
                incline = l.incline;
            }
            let speed = ((p.speed - 0.12 * (incline - 2.0).max(0.0)).max(2.5f64.min(p.speed)) * 10.0).round() / 10.0;
            let full = if goal.km { speed / 3.6 * LOOK } else { LOOK };
            let size = full.min(left);
            let seconds = LOOK * size / full;
            match out.last_mut() {
                Some(l) if !first && l.speed == speed && l.incline == incline => l.seconds += seconds,
                _ => {
                    // Corriendo se quedan «Trotar» y «Andar», que es lo que importa.
                    let name = if gentle || g.run { p.name.clone() } else { match incline as i64 { 0 => "Llano", 1..=7 => "Subida", _ => "Subida fuerte" }.into() };
                    out.push(Part { name, speed, incline, seconds });
                }
            }
            first = false;
            left -= size;
            done += size;
            meters += speed / 3.6 * seconds;
        }
    }
    debug_assert!((done - total).abs() < 1.0);
    g.parts = tidy(out);
    g.caps.incline = caps.route;
    g.title = route.into();
    g.ground = true;
    Ok(g)
}

impl Guide {
    fn size(&self, p: &Part) -> f64 {
        if self.goal.km { p.meters() } else { p.seconds }
    }

    fn go(&mut self, state: State, now: i64) {
        if self.state != state {
            (self.state, self.since) = (state, now);
        }
    }

    /// ¿Lleva, o va a llevar, la cinta?
    pub fn active(&self) -> bool {
        !matches!(self.state, State::Parked | State::Done)
    }

    /// ¿Es de esta sesión un paseo que empezó entonces? En milisegundos.
    pub fn covers(&self, start: i64) -> bool {
        self.seconds > 0.0 && self.last_at >= start
    }

    /// El ajuste de la mayor parte del tiempo (km/h y %): es lo que se aprende, no lo último que se puso. Corriendo, la
    /// velocidad es la del trote.
    pub fn usual(&self) -> (f64, f64) {
        let of = |pick: fn(&Kept) -> f64, trot: bool| middle(self.kept.iter().filter(|k| !trot || k.trot).map(|k| (pick(k), k.seconds)).collect());
        (of(|k| k.speed, self.run), of(|k| k.incline, false))
    }

    fn tally(&mut self, seconds: f64) {
        let name = self.parts[self.part].name.as_str();
        if seconds <= 0.0 || matches!(name, "Calentar" | "Aflojar") {
            return;
        }
        let (trot, speed, incline) = (name == "Trotar", (self.more_speed * 10.0).round() / 10.0, self.more_incline.round());
        match self.kept.iter_mut().find(|k| k.trot == trot && k.speed == speed && k.incline == incline) {
            Some(k) => k.seconds += seconds,
            None => self.kept.push(Kept { speed, incline, trot, seconds }),
        }
    }

    /// Segundos que quedan del rato suave del final.
    pub fn cool_left(&self) -> f64 {
        if self.state == State::Cooling { (COOL[COOL.len() - 1].0 - self.cooled).max(0.0) } else { 0.0 }
    }

    /// Seguir con una que se quedó a medias.
    pub fn resume(&mut self, now: i64) {
        if self.state == State::Parked {
            self.count = -1;
            self.go(State::Waiting, now);
        }
    }

    /// Seguir con una que se terminó antes de tiempo: lo andado y el tramo en que iba se quedan.
    pub fn reopen(&mut self, now: i64) {
        if self.state == State::Done && !self.complete {
            self.learned = true;
            // Lo que se haya andado entre medias no es de la sesión.
            self.count = -1;
            self.go(State::Waiting, now);
        }
    }

    /// «Lo previsto»: olvida lo cambiado con los botones y vuelve a llevar la velocidad y la cuesta del plan.
    pub fn as_planned(&mut self) {
        (self.more_speed, self.more_incline) = (0.0, 0.0);
    }

    /// «Terminar», antes de tiempo. La banda se para si está en marcha.
    pub fn end(&mut self, now: i64) {
        let moving = matches!(self.state, State::Taking | State::Going | State::Cooling);
        self.go(if moving { State::Ending } else { State::Done }, now);
        self.asked_at = 0;
    }

    /// Lo que debería marcar ahora la cinta.
    fn target(&self) -> (f64, f64) {
        self.target_of(&self.parts[self.part])
    }

    /// Los tramos como son de verdad: los pasados, como fueron; este y los que faltan, con lo cambiado con los botones.
    pub fn real(&self) -> Vec<Part> {
        self.parts.iter().enumerate().map(|(i, p)| {
            let (speed, incline) = if i < self.part { self.went.get(i).copied().unwrap_or((p.speed, p.incline)) } else { self.target_of(p) };
            // Por distancia, más deprisa es menos rato.
            let seconds = if self.goal.km { p.meters() / (speed / 3.6) } else { p.seconds };
            Part { name: p.name.clone(), speed, incline, seconds }
        }).collect()
    }

    fn target_of(&self, p: &Part) -> (f64, f64) {
        // El tope es para lo que pide la app. Si se ha subido a mano por encima, ese pasa a ser el tope.
        let v = (p.speed + self.more_speed).clamp(SLOWEST.min(p.speed + self.more_speed).max(0.8), self.caps.speed);
        let c = (p.incline + self.more_incline).clamp(0.0, self.caps.incline);
        ((v * 10.0).round() / 10.0, c.round())
    }

    /// Segundos que faltan para cambiar de tramo, al ritmo actual.
    pub fn part_left(&self) -> f64 {
        let left = (self.size(&self.parts[self.part]) - self.at).max(0.0);
        if self.goal.km { left / (self.target().0 / 3.6) } else { left }
    }

    /// Parte hecha del tramo actual, de 0 a 1.
    pub fn within(&self) -> f64 {
        (self.at / self.size(&self.parts[self.part]).max(0.1)).min(1.0)
    }

    /// Parte hecha, de 0 a 1.
    pub fn progress(&self) -> f64 {
        let total: f64 = self.parts.iter().map(|p| self.size(p)).sum();
        let done: f64 = self.parts[..self.part].iter().map(|p| self.size(p)).sum::<f64>() + self.at;
        if self.complete { 1.0 } else { (done / total).min(1.0) }
    }

    /// Que pase el tiempo sin datos.
    pub fn idle(&mut self, now: i64) {
        if matches!(self.state, State::Waiting | State::Paused) && now - self.since > NIGHT && walk::day(now / 1000) != walk::day(self.since / 1000) {
            self.go(State::Parked, now);
        } else if matches!(self.state, State::Taking | State::Going | State::Cooling | State::Ending) && now - self.last_at > LOST {
            self.go(if matches!(self.state, State::Cooling | State::Ending) { State::Done } else { State::Paused }, now);
        }
    }

    /// Un dato de la cinta, con la hora en milisegundos.
    pub fn feed(&mut self, now: i64, s: Seen) -> Option<Order> {
        self.idle(now);
        if !self.active() {
            return None;
        }
        let gap = now - self.last_at > GAP;
        self.last_at = now;
        if s.phase != Phase::Moving {
            match self.state {
                State::Taking | State::Going => self.go(State::Paused, now),
                // La ha parado quien anda: ya estaba hecha. Si aún se moviera, se le manda parar.
                State::Cooling => self.go(if s.phase == Phase::Idle { State::Done } else { State::Ending }, now),
                State::Ending if s.phase == Phase::Idle || now - self.since > STOPPED => self.go(State::Done, now),
                _ => {}
            }
            self.asked = None;
            // En la cuenta atrás no dice el tiempo, pero lo conserva: solo parada del todo lo pierde.
            if s.phase == Phase::Idle && self.count >= 0 {
                (self.count, self.count_at) = (0, now);
            }
            return None;
        }
        // También cuenta lo andado mientras no llegaban datos; si la cinta ha empezado otra vez, desde cero.
        let step = if s.seconds >= self.count { s.seconds - self.count } else { s.seconds };
        // Si la cinta va sola, la sesión espera a que se vuelva a andar.
        let step = if s.alone || self.count < 0 { 0 } else { step };
        // Nunca más de lo que ha pasado de verdad: tras decir que está parada, a veces vuelve con la cuenta de antes, y la
        // sesión se daba por hecha de golpe.
        let step = if step > (now - self.count_at) / 1000 + SLACK { 0 } else { step };
        (self.count, self.count_at) = (s.seconds, now);
        let cur = (s.speed, s.incline);
        if cur != self.last || gap {
            (self.last, self.still) = (cur, now);
        }
        if self.state == State::Ending {
            if now - self.asked_at >= PACE {
                self.asked_at = now;
                return Some(Order::Stop);
            }
            return None;
        }
        if self.state == State::Cooling {
            return self.cool(now, s, step as f64);
        }
        if matches!(self.state, State::Waiting | State::Paused) || (gap && self.state == State::Going) {
            self.go(State::Taking, now);
            self.asked = None;
            if matches!(self.part, 0) && self.seconds == 0.0 {
                // Lo que marcara antes de empezar la sesión no es de ella.
                return None;
            }
        }
        self.kcal += burn(s.weight, s.speed, s.incline, step as f64);
        if self.state == State::Going {
            self.tally(step as f64);
        }
        self.advance(step as f64, s.speed);
        if self.complete {
            self.go(State::Cooling, now);
            // Lo que hubiera pedido y aún no haya hecho no es un toque de quien anda.
            (self.asked, self.reached) = (Some(self.asked.unwrap_or(cur)), self.asked.is_none_or(|a| a == cur));
            return None;
        }
        if self.state == State::Taking {
            if now - self.since < TAKE || now - self.still < STILL {
                return None;
            }
            self.go(State::Going, now);
            (self.asked, self.reached) = (Some(cur), true);
        }
        let asked = self.asked.unwrap_or(cur);
        if cur == asked {
            self.reached = true;
        } else if self.reached || now - self.asked_at > DEAF {
            // La ha cambiado quien anda. Hasta que deje de moverla, quieto.
            if now - self.still < STILL {
                return None;
            }
            self.accept(asked, cur);
            (self.asked, self.reached, self.asked_at) = (Some(cur), true, now);
            return None;
        } else {
            return None;
        }
        let (v, c) = self.target();
        if cur == (v, c) || now - self.asked_at < PACE {
            return None;
        }
        let next = if (v - cur.0).abs() <= STEP + 0.01 { v } else { cur.0 + STEP.copysign(v - cur.0) };
        let next = ((next * 10.0).round() / 10.0, c);
        (self.asked, self.reached, self.asked_at) = (Some(next), false, now);
        Some(Order::Set { speed: next.0, incline: next.1 })
    }

    /// Ya está hecha: se baja poco a poco y se anda suave un rato antes de parar. Lo andado también cuenta.
    fn cool(&mut self, now: i64, s: Seen, step: f64) -> Option<Order> {
        self.kcal += burn(s.weight, s.speed, s.incline, step);
        self.seconds += step;
        self.meters += s.speed / 3.6 * step;
        // Con el reloj, no con lo andado: si se baja antes y la cámara la ve sola, la banda tiene que pararse igual.
        self.cooled = (now - self.since) as f64 / 1000.0;
        let Some((_, v)) = COOL.iter().find(|c| self.cooled < c.0) else {
            self.go(State::Ending, now);
            self.asked_at = now;
            return Some(Order::Stop);
        };
        let cur = (s.speed, s.incline);
        if self.asked.is_none_or(|a| a == cur) {
            self.reached = true;
        } else if self.reached || now - self.asked_at > DEAF {
            self.own_cool = true;
        } else {
            return None;
        }
        // Nunca se acelera para esto.
        let to = (v.min(s.speed), 0.0);
        if self.own_cool || cur == to || now - self.asked_at < PACE {
            return None;
        }
        let next = (((s.speed - STEP).max(to.0) * 10.0).round() / 10.0, 0.0);
        (self.asked, self.reached, self.asked_at) = (Some(next), false, now);
        Some(Order::Set { speed: next.0, incline: next.1 })
    }

    fn accept(&mut self, asked: (f64, f64), cur: (f64, f64)) {
        let p = &self.parts[self.part];
        if cur.0 != asked.0 {
            self.more_speed = cur.0 - p.speed;
            self.caps.speed = self.caps.speed.max(cur.0);
        }
        if cur.1 != asked.1 {
            self.more_incline = cur.1 - p.incline;
            self.caps.incline = self.caps.incline.max(cur.1);
        }
    }

    fn advance(&mut self, seconds: f64, speed: f64) {
        let meters = speed / 3.6 * seconds;
        self.seconds += seconds;
        self.meters += meters;
        self.at += if self.goal.km { meters } else { seconds };
        while self.at >= self.size(&self.parts[self.part]) {
            if self.part + 1 == self.parts.len() {
                self.complete = true;
                return;
            }
            self.at -= self.size(&self.parts[self.part]);
            // Una guardada antes de que se apuntara esto empieza a mitad: lo que falta, como estaba previsto.
            let planned: Vec<_> = self.parts[self.went.len().min(self.part)..self.part].iter().map(|p| (p.speed, p.incline)).collect();
            self.went.extend(planned);
            self.went.push(self.target());
            self.part += 1;
        }
    }
}

fn key(user: i64) -> String {
    format!("belt-level:{user}")
}

/// El de las sesiones guiadas, si ya ha hecho alguna.
pub fn learned(db: &Connection, user: i64) -> Option<Level> {
    settings::text(db, &key(user)).and_then(|s| serde_json::from_str(&s).ok())
}

/// Sin ninguna sesión guiada, se parte de lo que anda por su cuenta; y sin saberlo, de 4 km/h.
pub fn level(db: &Connection, user: i64) -> Level {
    learned(db, user).unwrap_or_else(|| {
        let own = walk::all(db, user).ok().and_then(|all| walk::pace(&all, walk::today() + chrono::Days::new(1)));
        Level { speed: own.unwrap_or(4.0), incline: 3.0, done: 0, run: run_start(), runs: 0, ground: 0.0 }
    })
}

/// Con una lesión que se carga al andar: a su ritmo y en llano, sin cambios. Recién curada, solo cuestas suaves.
pub fn careful(level: Level, caps: Caps, ease: Ease) -> (Level, Caps) {
    match ease {
        Ease::None => (level, caps),
        // El paseo tranquilo es el único sin ratos más rápidos.
        Ease::Flat => (Level { done: 2, ..level }, Caps { speed: caps.speed.min(level.speed), incline: 0.0, route: 0.0, ..caps }),
        Ease::Mild => (level, Caps { incline: caps.incline.min(4.0), route: caps.route.min(4.0), ..caps }),
    }
}

/// Lo que enseña una sesión: si se ajustó, la próxima ya sale como se fue la mayor parte del tiempo; y si se acabó sin
/// bajarla ni subirla, un poco más dura.
pub fn learn(db: &Connection, user: i64, g: &Guide) -> Result<()> {
    let mut l = level(db, user);
    let (speed, incline) = g.usual();
    // Cortarla pronto no dice que se quisiera más.
    let ease = |x: f64, max: f64| if g.complete { x.clamp(-max, max) } else { x.clamp(-max, 0.0) };
    let (speed, incline) = (ease(speed, 1.5), ease(incline, 4.0));
    let same = g.complete && speed.abs() < 0.05 && incline.abs() < 0.5;
    if g.ground {
        // Las cuestas de la ruta no dicen nada de las que pone la app: se apunta aparte.
        l.ground = (l.ground + incline).clamp(-10.0, 6.0);
    } else {
        l.incline = (l.incline + incline + if same && !g.run { 0.2 } else { 0.0 }).clamp(1.0, 12.0);
    }
    if g.run {
        // Lo que cuenta es el trote. Andar se queda como estaba.
        l.run = (l.run + speed).clamp(5.5, 12.0);
        l.runs += (g.complete && speed > -0.05 && incline > -0.5) as i64;
    } else {
        l.speed = (l.speed + speed + if same { 0.1 } else { 0.0 }).clamp(2.5, 10.0);
        l.done += g.complete as i64;
    }
    settings::set_text(db, &key(user), &serde_json::to_string(&l)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una cinta de mentira: hace caso a los dos segundos, como la de verdad, y la pueden tocar.
    struct Belt {
        now: i64,
        s: Seen,
        order: Option<(i64, f64, f64)>,
        sent: Vec<(f64, f64)>,
        stops: usize,
        half: bool,
    }

    impl Belt {
        fn new() -> Self {
            Self { now: 1_797_200_000_000, s: Seen::default(), order: None, sent: vec![], stops: 0, half: false }
        }

        fn start(&mut self) {
            (self.s.phase, self.s.speed, self.s.incline) = (Phase::Moving, 0.8, 0.0);
        }

        fn pause(&mut self) {
            (self.s.phase, self.s.speed, self.s.incline, self.order) = (Phase::Held, 0.0, 0.0, None);
        }

        /// Como la de verdad: tres segundos de cuenta atrás, sin decir el tiempo, y sigue con el que llevaba.
        fn again(&mut self, g: &mut Guide) {
            let kept = self.s.seconds;
            self.s = Seen { phase: Phase::Held, ..Seen::default() };
            self.run(g, 3);
            self.s.seconds = kept;
            self.start();
        }

        /// Pasan `seconds` segundos, con dos datos en cada uno.
        fn run(&mut self, g: &mut Guide, seconds: i64) {
            for _ in 0..seconds * 2 {
                self.now += 500;
                if self.s.phase == Phase::Moving {
                    self.half = !self.half;
                    self.s.seconds += self.half as i64;
                }
                if let Some((t, v, c)) = self.order
                    && self.now >= t
                {
                    (self.s.speed, self.s.incline, self.order) = (v, c, None);
                }
                match g.feed(self.now, self.s) {
                    Some(Order::Set { speed, incline }) => {
                        assert!(self.s.phase == Phase::Moving, "orden con la cinta parada");
                        self.sent.push((speed, incline));
                        self.order = Some((self.now + 1500, speed, incline));
                    }
                    Some(Order::Stop) => {
                        self.stops += 1;
                        (self.s, self.order) = (Seen::default(), None);
                    }
                    None => {}
                }
            }
        }
    }

    fn lv(done: i64) -> Level {
        Level { speed: 4.0, incline: 3.0, done, run: 7.0, runs: 0, ground: 0.0 }
    }

    fn guide(done: i64, km: bool, amount: f64) -> Guide {
        build(&lv(done), Caps::default(), Goal { km, amount, run: false }, 1_797_200_000_000).unwrap()
    }

    #[test]
    fn sessions_last_what_was_asked() {
        for done in 0..5 {
            for (km, amount) in [(false, 5.0), (false, 10.0), (false, 30.0), (false, 75.0), (true, 0.5), (true, 3.0), (true, 8.0)] {
                let g = guide(done, km, amount);
                let total: f64 = g.parts.iter().map(|p| g.size(p)).sum();
                assert!((total - amount * if km { 1000.0 } else { 60.0 }).abs() < 1.0, "{} {amount}: {total}", g.title);
                assert!(g.parts.iter().all(|p| (SLOWEST..=6.0).contains(&p.speed) && (0.0..=6.0).contains(&p.incline) && p.seconds >= 10.0), "{:?}", g.parts);
                assert!(amount < 10.0 || g.parts.windows(2).any(|w| w[0].speed != w[1].speed), "varía");
            }
        }
        assert!(build(&lv(0), Caps::default(), Goal { km: false, amount: 1.0, run: false }, 0).is_err());
    }

    #[test]
    fn corriendo_sigue_la_ruta_con_el_trote_suave() {
        // Una subida del 8 % todo el rato.
        let g = build_on(&lv(0), Caps { route: 10.0, ..Caps::default() }, Goal { km: false, amount: 45.0, run: true }, 0, "x", |_| 8.0).unwrap();
        let trote: Vec<_> = g.parts.iter().filter(|p| p.name == "Trotar").collect();
        let andar: Vec<_> = g.parts.iter().filter(|p| p.name == "Andar").collect();
        assert!(!trote.is_empty() && trote.iter().all(|p| p.incline <= 2.0 && p.speed >= 6.5), "{trote:?}");
        assert!(andar.iter().any(|p| p.incline == 8.0), "{andar:?}");
        let mins = g.parts.iter().map(|p| p.seconds).sum::<f64>() / 60.0;
        assert!((mins - 45.0).abs() < 0.1, "{mins}");
    }

    #[test]
    fn los_tramos_de_verdad() {
        let (mut g, mut b) = (guide(0, false, 30.0), Belt::new());
        assert_eq!(g.real(), g.parts, "sin tocar nada, lo previsto");
        b.start();
        b.run(&mut g, 260);
        let k = g.part;
        (b.s.speed, b.s.incline) = (g.parts[k].speed + 0.6, g.parts[k].incline + 2.0);
        b.run(&mut g, 10);
        let r = g.real();
        assert_eq!(r[..k], g.parts[..k], "lo de antes de tocarla se queda");
        for (r, p) in r[k..].iter().zip(&g.parts[k..]) {
            assert!((r.speed - (p.speed + 0.6).min(6.0)).abs() < 0.01 && (r.incline - (p.incline + 2.0).min(6.0)).abs() < 0.01, "{r:?} {p:?}");
        }
        while g.part == k {
            b.run(&mut g, 1);
        }
        g.as_planned();
        let r = g.real();
        assert!((r[k].speed - g.parts[k].speed - 0.6).abs() < 0.01, "el pasado, como fue");
        assert_eq!(r[k + 1..], g.parts[k + 1..], "lo que falta, otra vez lo previsto");
        // Por distancia, los metros son los mismos y dura menos.
        let mut g = guide(0, true, 3.0);
        g.more_speed = 0.5;
        let m = |l: &[Part]| l.iter().map(Part::meters).sum::<f64>();
        assert!((m(&g.real()) - m(&g.parts)).abs() < 0.01 && g.real()[0].seconds < g.parts[0].seconds);
        // Una guardada de antes, sin lo que llevaban los pasados.
        let mut t = serde_json::to_value(guide(0, false, 30.0)).unwrap();
        t.as_object_mut().unwrap().remove("went");
        t["part"] = 2.into();
        let mut g: Guide = serde_json::from_value(t).unwrap();
        g.more_speed = 0.5;
        g.advance(g.parts[2].seconds, 4.0);
        assert_eq!((g.part, g.real()[0].speed, g.real()[2].speed), (3, g.parts[0].speed, g.parts[2].speed + 0.5));
    }

    #[test]
    fn lo_previsto_olvida_los_botones() {
        let mut g = guide(0, false, 20.0);
        (g.more_speed, g.more_incline) = (0.6, -2.0);
        g.as_planned();
        assert_eq!((g.more_speed, g.more_incline), (0.0, 0.0));
    }

    #[test]
    fn terminada_antes_se_puede_seguir() {
        let mut g = guide(0, false, 20.0);
        (g.part, g.at, g.seconds, g.meters) = (2, 30.0, 400.0, 500.0);
        g.end(1);
        assert_eq!(g.state, State::Done);
        g.reopen(2);
        assert_eq!((g.state, g.part, g.seconds, g.meters, g.learned), (State::Waiting, 2, 400.0, 500.0, true));
        // Una acabada del todo no se vuelve a abrir.
        let mut h = guide(0, false, 20.0);
        (h.state, h.complete) = (State::Done, true);
        h.reopen(3);
        assert_eq!(h.state, State::Done);
    }

    #[test]
    fn correr_alterna_trote_y_andar() {
        let g = build(&lv(0), Caps::default(), Goal { km: false, amount: 45.0, run: true }, 0).unwrap();
        let mins = g.parts.iter().map(|p| p.seconds).sum::<f64>() / 60.0;
        assert!((mins - 45.0).abs() < 0.1, "{mins}");
        let trot: Vec<_> = g.parts.iter().filter(|p| p.name == "Trotar").collect();
        assert_eq!(trot.len(), 6);
        assert!(trot.iter().all(|p| p.speed == 7.0 && p.seconds == 60.0));
        assert!(g.parts.iter().filter(|p| p.name != "Trotar").all(|p| p.speed <= 6.0));
        // Cuestas del plan: el trote al 1 %, andando hay cuestas, y calentar y aflojar van en llano.
        assert!(g.parts.iter().filter(|p| p.name == "Trotar").all(|p| p.incline == 1.0));
        assert!(g.parts.iter().any(|p| p.name == "Andar" && p.incline >= 2.0));
        assert!(g.parts.iter().filter(|p| p.name == "Calentar" || p.name == "Aflojar").all(|p| p.incline == 0.0));
        // El tope de andar no frena el trote.
        assert_eq!(g.caps.speed, 8.0);
        // Más hechas, trotes más largos; en poco tiempo caben menos.
        let g = build(&Level { runs: 5, ..lv(0) }, Caps::default(), Goal { km: false, amount: 20.0, run: true }, 0).unwrap();
        assert!(g.parts.iter().filter(|p| p.name == "Trotar").all(|p| p.seconds == 180.0));
        assert!((g.parts.iter().map(|p| p.seconds).sum::<f64>() - 1200.0).abs() < 1.0);
        let g = build(&lv(0), Caps::default(), Goal { km: true, amount: 3.0, run: true }, 0).unwrap();
        assert!((g.parts.iter().map(|p| p.meters()).sum::<f64>() - 3000.0).abs() < 5.0);
        assert_ne!(guide(0, false, 30.0).title, guide(1, false, 30.0).title);
    }

    #[test]
    fn the_ground_leaves_no_scraps() {
        // Un terreno que cambia sin parar.
        let ground = |m: f64| 7.0 + 7.0 * (m / 40.0).sin();
        for done in 0..5 {
            for (km, amount) in [(false, 20.0), (false, 45.0), (false, 60.0), (true, 2.0), (true, 5.0)] {
                let g = build_on(&lv(done), Caps::default(), Goal { km, amount, run: false }, 0, "La Alpujarra", ground).unwrap();
                let total: f64 = g.parts.iter().map(|p| g.size(p)).sum();
                assert!((total - amount * if km { 1000.0 } else { 60.0 }).abs() < 1.0, "{total}");
                assert!(g.parts.iter().all(|p| p.seconds >= 35.0), "{done} {amount}: {:?}", g.parts.iter().map(|p| p.seconds).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn the_ground_sets_the_slopes() {
        // Medio kilómetro llano, 500 m al 9 % y después cuesta abajo.
        let ground = |m: f64| if m < 500.0 { 0.2 } else if m < 1000.0 { 9.0 } else { -7.0 };
        for (done, km, amount) in [(0, true, 1.5), (3, false, 25.0), (4, false, 60.0)] {
            let mut g = build_on(&lv(done), Caps::default(), Goal { km, amount, run: false }, 1_797_200_000_000, "La Alpujarra", ground).unwrap();
            let total: f64 = g.parts.iter().map(|p| g.size(p)).sum();
            assert!((total - amount * if km { 1000.0 } else { 60.0 }).abs() < 1.0, "{total}");
            let mut m = 0.0;
            for p in &g.parts {
                assert!(p.seconds >= 10.0 && p.incline <= 9.0, "{p:?}");
                assert!(p.incline == 0.0 || (m > 400.0 && m < 1100.0), "{m}: {p:?}");
                assert!(p.incline < 9.0 || p.speed <= 4.0, "en la cuesta, más despacio");
                m += p.meters();
            }
            assert!(g.parts.iter().any(|p| p.incline == 9.0), "no manda el tope del 6");
            let mut b = Belt::new();
            b.start();
            b.run(&mut g, 5000);
            assert!(g.complete && b.sent.iter().any(|o| o.1 == 9.0));
            assert_eq!((g.more_speed, g.more_incline), (0.0, 0.0));
        }
        let low = Caps { route: 4.0, ..Caps::default() };
        let g = build_on(&lv(0), low, Goal { km: true, amount: 1.5, run: false }, 0, "x", ground).unwrap();
        assert!(g.parts.iter().all(|p| p.incline <= 4.0));
    }

    #[test]
    fn a_whole_session() {
        for (done, km, amount) in [(1, false, 20.0), (3, false, 30.0), (4, true, 2.0)] {
            let (mut g, mut b) = (guide(done, km, amount), Belt::new());
            b.run(&mut g, 60);
            assert_eq!((g.state, b.sent.len()), (State::Waiting, 0), "no la arranca nunca");
            b.start();
            b.run(&mut g, 4);
            assert!(b.sent.is_empty(), "los primeros segundos, quieta");
            b.run(&mut g, 4000);
            assert_eq!((g.state, g.complete, b.stops), (State::Done, true, 1));
            if km { assert!((40.0..75.0).contains(&(g.meters - amount * 1000.0)), "{}", g.meters) } else { assert!((g.seconds - amount * 60.0 - 100.0).abs() < 4.0, "{}", g.seconds) }
            let mut last = 0.8;
            for (v, _) in &b.sent {
                assert!((v - last).abs() <= STEP + 0.01 && *v <= 6.0, "de {last} a {v}");
                last = *v;
            }
            assert!((g.more_speed, g.more_incline) == (0.0, 0.0), "nadie la ha tocado");
        }
    }

    #[test]
    fn a_pause_waits() {
        let (mut g, mut b) = (guide(1, false, 20.0), Belt::new());
        b.start();
        b.run(&mut g, 400);
        let (at, n) = (g.seconds, b.sent.len());
        b.pause();
        b.run(&mut g, 300);
        assert_eq!((g.state, g.seconds, b.sent.len()), (State::Paused, at, n), "ni cuenta ni manda");
        b.again(&mut g);
        b.run(&mut g, 60);
        assert_eq!(g.state, State::Going);
        assert!((g.seconds - at - 60.0).abs() <= 1.0);
        assert_eq!(b.sent[n].0, 1.3, "vuelve a subir poco a poco");
        assert_eq!((g.more_speed, g.more_incline), (0.0, 0.0), "volver a 0,8 no es un ajuste");
        // La para del todo: la cinta pierde la cuenta, la sesión no.
        let at = g.seconds;
        b.s = Seen::default();
        b.run(&mut g, 30);
        b.start();
        b.run(&mut g, 20);
        assert!((g.seconds - at - 20.0).abs() <= 1.0, "{} {at}", g.seconds);
        b.pause();
        b.run(&mut g, 40 * 60);
        let n = b.sent.len();
        b.again(&mut g);
        b.run(&mut g, 60);
        assert!(g.state == State::Going && b.sent.len() > n, "el mismo día, sigue sola");
        b.pause();
        b.run(&mut g, 2);
        b.now += 24 * 3_600_000;
        b.run(&mut g, 2);
        assert_eq!(g.state, State::Parked);
        let n = b.sent.len();
        b.start();
        b.run(&mut g, 60);
        assert_eq!(b.sent.len(), n, "otro día, no toma el mando sin decirlo");
        g.resume(b.now);
        b.run(&mut g, 30);
        assert!(b.sent.len() > n);
    }

    /// Visto el 2026-12-18: la cinta dice «parada» un momento y sigue con la cuenta de antes. La sesión saltaba al final.
    #[test]
    fn an_old_count_after_a_stop_does_not_skip_ahead() {
        let (mut g, mut b) = (guide(1, false, 20.0), Belt::new());
        b.start();
        b.run(&mut g, 700);
        let (at, kept) = (g.seconds, b.s.seconds);
        b.s = Seen::default();
        b.run(&mut g, 9);
        b.s.seconds = kept;
        b.start();
        b.run(&mut g, 30);
        assert!((g.seconds - at - 30.0).abs() <= 1.0 && !g.complete, "{at} {}", g.seconds);
        // O la enseña un momento y empieza de cero.
        let at = g.seconds;
        let old = b.s.seconds;
        b.s = Seen::default();
        b.run(&mut g, 9);
        b.s.seconds = old;
        b.start();
        g.feed(b.now, b.s);
        b.s.seconds = 0;
        b.run(&mut g, 30);
        assert!((g.seconds - at - 30.0).abs() <= 1.0, "{at} {}", g.seconds);
        // Terminada antes, se anda por libre y luego se sigue: lo de en medio no cuenta.
        b.pause();
        b.run(&mut g, 5);
        g.end(b.now);
        let at = g.seconds;
        b.s.seconds += 300;
        b.now += 400_000;
        g.reopen(b.now);
        b.start();
        b.run(&mut g, 30);
        assert!((g.seconds - at - 30.0).abs() <= 1.0, "{at} {}", g.seconds);
    }

    #[test]
    fn buttons_are_respected() {
        let (mut g, mut b) = (guide(0, false, 30.0), Belt::new());
        b.start();
        b.run(&mut g, 260);
        assert_eq!((b.s.speed, g.parts[g.part].name.as_str()), (4.0, "A tu ritmo"));
        // Baja de toque en toque.
        let n = b.sent.len();
        for v in [3.8, 3.6, 3.5] {
            b.s.speed = v;
            b.run(&mut g, 1);
        }
        b.run(&mut g, 20);
        assert_eq!((b.sent.len(), b.s.speed), (n, 3.5), "no se lo discute");
        while g.parts[g.part].name == "A tu ritmo" {
            b.run(&mut g, 1);
        }
        b.run(&mut g, 20);
        assert_eq!(b.s.speed, 4.3, "el siguiente, también medio menos");
        b.s.incline = 2.0;
        b.run(&mut g, 60);
        assert_eq!((b.s.speed, b.s.incline), (4.3, 2.0));
        // Por encima del tope, si lo pone quien anda.
        b.s.speed = 7.0;
        b.run(&mut g, 4);
        assert_eq!((b.s.speed, g.caps.speed), (7.0, 7.0));
        b.run(&mut g, 2000);
        assert!(b.sent.iter().all(|(v, _)| *v <= 7.0));
        assert!(g.complete);
    }

    #[test]
    fn touching_it_at_the_same_time_as_an_order() {
        let (mut g, mut b) = (guide(0, false, 30.0), Belt::new());
        b.start();
        while b.order.is_none() {
            b.run(&mut g, 1);
        }
        (b.order, b.s.speed) = (None, 2.2);
        b.run(&mut g, 30);
        assert_eq!(b.s.speed, 2.2, "gana quien anda");
    }

    #[test]
    fn lost_signal_and_ending_early() {
        let (mut g, mut b) = (guide(0, false, 30.0), Belt::new());
        b.start();
        b.run(&mut g, 200);
        let at = g.seconds;
        // Un minuto sin Bluetooth, con la banda en marcha.
        b.now += 60_000;
        b.s.seconds += 60;
        let mut g: Guide = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        b.run(&mut g, 20);
        assert!((g.seconds - at - 80.0).abs() <= 1.0, "cuenta lo andado");
        assert_eq!((g.state, g.more_speed), (State::Going, 0.0));
        g.end(b.now);
        b.run(&mut g, 5);
        assert_eq!((g.state, g.complete, b.stops), (State::Done, false, 1));
        let n = b.sent.len();
        b.start();
        b.run(&mut g, 60);
        assert_eq!(b.sent.len(), n, "terminada, la cinta es suya");
    }

    #[test]
    fn it_slows_down_before_stopping() {
        let (mut g, mut b) = (guide(1, false, 10.0), Belt::new());
        b.start();
        while g.state != State::Cooling {
            b.run(&mut g, 1);
        }
        assert!(g.complete && b.stops == 0);
        b.run(&mut g, 40);
        assert_eq!((b.s.speed, b.s.incline), (2.0, 0.0));
        b.run(&mut g, 40);
        assert_eq!((b.s.speed, b.stops), (1.5, 0));
        b.run(&mut g, 30);
        assert_eq!((g.state, b.stops), (State::Done, 1));
        // Si la toca quien anda, no se le discute; y para igual.
        let (mut g, mut b) = (guide(1, false, 10.0), Belt::new());
        b.start();
        while g.state != State::Cooling {
            b.run(&mut g, 1);
        }
        b.run(&mut g, 30);
        b.s.speed = 3.0;
        b.run(&mut g, 50);
        assert_eq!((b.s.speed, g.state), (3.0, State::Cooling));
        b.run(&mut g, 30);
        assert_eq!((g.state, b.stops), (State::Done, 1));
        // Se baja antes: la cámara la ve sola, y la banda se para igual.
        let (mut g, mut b) = (guide(1, false, 10.0), Belt::new());
        b.start();
        while g.state != State::Cooling {
            b.run(&mut g, 1);
        }
        let meters = g.meters;
        b.s.alone = true;
        b.run(&mut g, 110);
        assert_eq!((g.state, b.stops, g.meters), (State::Done, 1, meters));
        // La para con su botón, o con «Terminar».
        for button in [true, false] {
            let (mut g, mut b) = (guide(1, false, 10.0), Belt::new());
            b.start();
            while g.state != State::Cooling {
                b.run(&mut g, 1);
            }
            if button { b.pause() } else { g.end(b.now) }
            b.run(&mut g, 20);
            assert_eq!((g.state, b.s.speed), (State::Done, 0.0));
        }
    }

    #[test]
    fn most_of_the_time_is_what_counts() {
        let (mut g, mut b) = (guide(2, false, 45.0), Belt::new());
        b.start();
        b.run(&mut g, 260);
        b.s.speed = g.parts[g.part].speed + 1.0;
        b.run(&mut g, 1500);
        b.s.speed = g.parts[g.part].speed + 3.0;
        b.run(&mut g, 300);
        assert!((g.more_speed - 3.0).abs() < 0.01);
        assert_eq!(g.usual(), (1.0, 0.0), "cinco minutos a +3 no cuentan como todo a +3");
        b.run(&mut g, 3000);
        assert!(g.complete);
        let g: Guide = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        // Solo un rato corto, sin más: nada.
        let (mut h, mut b) = (guide(2, false, 45.0), Belt::new());
        b.start();
        b.run(&mut h, 1000);
        (b.s.speed, b.s.incline) = (h.parts[h.part].speed + 2.0, h.parts[h.part].incline + 3.0);
        b.run(&mut h, 300);
        h.as_planned();
        b.run(&mut h, 3000);
        assert_eq!((h.complete, h.usual()), (true, (0.0, 0.0)));
        let db = crate::db::test_db();
        learn(&db, 1, &g).unwrap();
        assert!((level(&db, 1).speed - 5.0).abs() < 1e-9);
    }

    #[test]
    fn the_slopes_of_the_route_are_learned_apart() {
        let db = crate::db::test_db();
        let mut g = build_on(&lv(0), Caps::default(), Goal { km: false, amount: 30.0, run: false }, 0, "x", |_| 8.0).unwrap();
        g.complete = true;
        g.kept = vec![Kept { speed: 0.0, incline: -3.0, trot: false, seconds: 900.0 }];
        learn(&db, 1, &g).unwrap();
        let l = level(&db, 1);
        assert_eq!((l.speed, l.incline, l.ground), (4.0, 3.0, -3.0));
        let g = build_on(&l, Caps::default(), Goal { km: false, amount: 30.0, run: false }, 0, "x", |_| 8.0).unwrap();
        assert_eq!(g.parts.iter().map(|p| p.incline).fold(0.0, f64::max), 5.0, "la próxima, 3 % menos");
    }

    #[test]
    fn learns_from_the_buttons() {
        let db = crate::db::test_db();
        let mut g = guide(0, false, 20.0);
        let all = |speed: f64| vec![Kept { speed, incline: 0.0, trot: false, seconds: 600.0 }];
        g.complete = true;
        learn(&db, 1, &g).unwrap();
        assert_eq!(level(&db, 1), Level { speed: 4.1, incline: 3.2, done: 1, run: 7.0, runs: 0, ground: 0.0 });
        g.kept = all(-0.6);
        learn(&db, 1, &g).unwrap();
        assert!((level(&db, 1).speed - 3.5).abs() < 1e-9);
        (g.complete, g.kept) = (false, all(2.0));
        learn(&db, 1, &g).unwrap();
        assert!((level(&db, 1).speed - 3.5).abs() < 1e-9, "a medias no sube");
        assert_eq!(level(&db, 1).done, 2);
    }
}
