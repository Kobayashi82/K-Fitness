//! Tiempo seguido sentado delante del PC y avisos para levantarse.
//!
//! No sabe nada de Windows: quien lo usa llama a `tick` cada pocos segundos con lo que ve del equipo.

use anyhow::Result;
use rusqlite::{Connection, params};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS sitting (
        start INTEGER PRIMARY KEY,
        end INTEGER NOT NULL
    );";

#[derive(Debug, Clone)]
pub struct Config {
    /// Segundos seguidos hasta el primer aviso.
    pub limit: i64,
    /// Segundos entre un aviso ignorado y el siguiente, más insistente.
    pub step: i64,
    /// Sin tocar nada durante este tiempo se da por hecho que se ha levantado.
    pub away: i64,
    /// Cuánto se puede retrasar un aviso por un juego, un vídeo o una llamada.
    pub busy_grace: i64,
}

impl Default for Config {
    fn default() -> Self {
        Self { limit: 50 * 60, step: 10 * 60, away: 5 * 60, busy_grace: 15 * 60 }
    }
}

/// Lo que se ve del equipo en un momento dado.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    /// Segundos sin teclado, ratón ni mando.
    pub idle: i64,
    /// Juego o vídeo a pantalla completa, o llamada: retrasa los avisos. Sin cámara, además, se da por hecho que está delante.
    pub busy: bool,
    /// Hay una cámara que mira la silla: es ella quien dice si está, no la pantalla completa.
    pub camera: bool,
    /// La cinta se está moviendo: no está sentado, diga lo que diga lo demás.
    pub walking: bool,
    /// Horas de silencio o avisos en pausa: se cuenta el tiempo, pero no se avisa.
    pub quiet: bool,
    /// Lo que dice la cámara que ve la silla; sin cámara, `Unknown`, y vale solo lo demás.
    pub chair: Chair,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Chair {
    #[default]
    Unknown,
    Taken,
    /// Vacía desde hace tantos segundos. Aunque se toque el PC: puede ser desde la cama.
    Empty(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Toca levantarse. Nivel de 1 (discreto) a 3 (el último).
    Alert(u8),
    /// Se ha levantado: rato que ha estado sentado.
    Ended { start: i64, end: i64 },
}

/// Con más tiempo que esto entre dos `tick`, el PC ha estado suspendido.
const GAP: i64 = 120;
/// Lo que se tarda en irse después de decir que se levanta. Si entonces sigue ahí, es que no se ha levantado.
const LEAVE: i64 = 120;
/// Tras decirlo, con verle fuera esto basta. También, lo que lleva la cinta andando.
const SURE: i64 = 20;
/// Con la silla vacía este tiempo, se ha levantado. Con cámara no hay que esperar tanto como sin tocar nada.
pub const OUT: i64 = 120;
/// Un rato más corto no es estar sentado (y no cuenta como levantarse): suele ser la cámara, que se ha confundido.
const SHORT: i64 = 60;

pub struct Tracker {
    pub config: Config,
    start: Option<i64>,
    /// Se acaba de levantar: hasta aquí no se vuelve a contar, aunque siga tocando algo.
    resume: i64,
    last: Option<i64>,
    level: u8,
    next: i64,
    /// Cuándo debía haber salido el aviso que se está retrasando.
    held: Option<i64>,
    /// Cuándo ha dicho que se levanta, hasta saber si es verdad, y lo más que ha estado desde entonces sin tocar nada.
    promised: Option<(i64, i64)>,
    /// Lo dijo y no se levantó.
    stayed: bool,
    walking: Option<i64>,
}

impl Tracker {
    pub fn new(config: Config) -> Self {
        Self { config, start: None, resume: 0, last: None, level: 0, next: 0, held: None, promised: None, stayed: false, walking: None }
    }

    /// ¿Hay alguien sentado ahora?
    pub fn present(&self) -> bool {
        self.start.is_some()
    }

    /// Cambia el límite, también para el rato en curso.
    pub fn set_limit(&mut self, limit: i64) {
        self.config.limit = limit;
        if let Some(start) = self.start
            && self.level == 0
        {
            self.next = start + limit;
        }
    }

    /// Cuándo empezó el rato en curso.
    pub fn start(&self) -> Option<i64> {
        self.start
    }

    /// Sigue un rato que quedó a medias al cerrarse el programa, si se cerró hace menos de lo que se tarda en darlo por
    /// terminado (un reinicio). Si no, el rato acabó al cerrarse: lo devuelve para guardarlo.
    pub fn restore(&mut self, start: i64, last: i64, now: i64) -> Option<Event> {
        if start >= last || last > now {
            return None;
        }
        if now - last < self.config.away {
            self.start = Some(start);
            self.level = 0;
            // Si ya se ha pasado del límite, el aviso sale enseguida.
            self.next = start + self.config.limit;
            return None;
        }
        Some(Event::Ended { start, end: last })
    }

    /// Cuándo saldrá el siguiente aviso del rato en curso; `None` si no hay nadie o ya salió el último.
    pub fn next_alert(&self) -> Option<i64> {
        (self.start.is_some() && self.level < 3).then_some(self.next)
    }

    /// Segundos seguidos sentado.
    pub fn seated(&self, now: i64) -> i64 {
        self.start.map_or(0, |s| (now - s).max(0))
    }

    pub fn tick(&mut self, now: i64, seen: Seen) -> Option<Event> {
        let last = self.last.replace(now);
        if let Some(last) = last
            && !(0..=GAP).contains(&(now - last))
        {
            // Suspensión o cambio de hora: lo de en medio no cuenta.
            return self.end(last.min(now));
        }
        self.walking = seen.walking.then(|| self.walking.unwrap_or(now));
        if let Some(from) = self.walking {
            return if now - from >= SURE { self.end(from) } else { None };
        }
        if let Some((at, still)) = self.promised {
            let still = still.max(seen.idle);
            self.promised = Some((at, still));
            match seen.chair {
                Chair::Empty(since) if since >= SURE => return self.end(now - since),
                _ if now - at < LEAVE => return None,
                // Se le sigue viendo o, si no hay cámara, no ha soltado el ratón: se le vuelve a decir.
                Chair::Unknown if still >= SURE => {
                    self.resume = now + LEAVE;
                    return self.end(at);
                }
                Chair::Empty(_) => return None,
                _ => {
                    self.promised = None;
                    self.stayed = true;
                    self.level = self.level.saturating_sub(1);
                    self.next = now;
                }
            }
        }
        if let Chair::Empty(since) = seen.chair {
            // Un momento de pie no corta el rato, pero tampoco se avisa a quien ya se ha levantado.
            return if since >= OUT { self.end(now - since) } else { None };
        }
        // Viendo a alguien en la silla, da igual que no toque nada.
        if seen.chair != Chair::Taken && seen.idle >= self.config.away && (seen.camera || !seen.busy) {
            return self.end(now - seen.idle);
        }
        let Some(start) = self.start else {
            // Quien sigue sin tocar nada después de irse no ha vuelto.
            if now >= self.resume && ((seen.busy && !seen.camera) || seen.idle < GAP || seen.chair == Chair::Taken) {
                self.start = Some(now);
                self.level = 0;
                self.next = now + self.config.limit;
            }
            return None;
        };
        debug_assert!(start <= now);
        if now < self.next || self.level >= 3 || seen.quiet {
            return None;
        }
        let due = *self.held.get_or_insert(now);
        if seen.busy && now - due < self.config.busy_grace {
            return None;
        }
        self.held = None;
        self.level += 1;
        self.next = now + self.config.step;
        Some(Event::Alert(self.level))
    }

    /// Dice que se levanta. Se apunta cuando se ve que es verdad.
    pub fn stood(&mut self, now: i64) {
        if self.start.is_some() {
            self.promised = Some((now, 0));
            self.stayed = false;
        }
    }

    /// Al final no se levanta: deja de esperarlo, sin que cuente como haberse quedado.
    pub fn unpromise(&mut self) {
        self.promised = None;
        self.stayed = false;
    }

    /// Se está esperando a ver si se levanta.
    pub fn promised(&self) -> bool {
        self.promised.is_some()
    }

    /// Dijo que se levantaba y ahí sigue.
    pub fn stayed(&self) -> bool {
        self.stayed
    }

    /// Se cierra el programa: lo que lleve sentado acaba aquí.
    pub fn close(&mut self, now: i64) -> Option<Event> {
        self.end(now)
    }

    /// «En 10 minutos»: repite el mismo nivel de aviso más tarde.
    pub fn snooze(&mut self, now: i64, seconds: i64) {
        self.level = self.level.saturating_sub(1);
        self.next = now + seconds;
        self.held = None;
        self.promised = None;
    }

    fn end(&mut self, at: i64) -> Option<Event> {
        self.held = None;
        self.level = 0;
        self.promised = None;
        self.stayed = false;
        let start = self.start.take()?;
        (at - start >= SHORT).then_some(Event::Ended { start, end: at })
    }
}

pub fn save(db: &Connection, start: i64, end: i64) -> Result<()> {
    db.execute("INSERT OR REPLACE INTO sitting (start, end) VALUES (?1, ?2)", params![start, end])?;
    Ok(())
}

/// Veces que se ha levantado: ratos que han terminado dentro de `[from, to)`.
pub fn stands(db: &Connection, from: i64, to: i64) -> Result<i64> {
    Ok(db.query_row("SELECT COUNT(*) FROM sitting WHERE end >= ?1 AND end < ?2", params![from, to], |r| r.get(0))?)
}

/// Segundos sentado y rato más largo dentro de `[from, to)`.
pub fn summary(db: &Connection, from: i64, to: i64) -> Result<(i64, i64)> {
    Ok(db.query_row(
        "SELECT COALESCE(SUM(d), 0), COALESCE(MAX(d), 0) FROM
            (SELECT MIN(end, ?2) - MAX(start, ?1) AS d FROM sitting WHERE end > ?1 AND start < ?2)",
        params![from, to],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60;

    /// Pasa el tiempo de 10 en 10 segundos y devuelve lo ocurrido, con su minuto.
    fn run(t: &mut Tracker, from: i64, to: i64, seen: impl Fn(i64) -> Seen) -> Vec<(i64, Event)> {
        (from..to).step_by(10).filter_map(|s| t.tick(s, seen(s)).map(|e| (s / MIN, e))).collect()
    }

    fn typing(_: i64) -> Seen {
        Seen::default()
    }

    #[test]
    fn insists_three_times() {
        let mut t = Tracker::new(Config::default());
        let ev = run(&mut t, 0, 120 * MIN, typing);
        assert_eq!(ev, vec![(50, Event::Alert(1)), (60, Event::Alert(2)), (70, Event::Alert(3))]);
    }

    #[test]
    fn a_few_seconds_is_not_a_stretch() {
        let mut t = Tracker::new(Config::default());
        // La cámara le ve un momento con la silla vacía: ni rato sentado ni una vez más que se levanta.
        assert_eq!(t.tick(0, Seen { idle: 3000, camera: true, chair: Chair::Taken, ..Seen::default() }), None);
        assert!(t.present());
        let ev = run(&mut t, 10, 300, |s| Seen { idle: 3000 + s, camera: true, chair: Chair::Empty(s), ..Seen::default() });
        assert_eq!(ev, vec![]);
        assert!(!t.present());
    }

    #[test]
    fn leaving_resets() {
        let mut t = Tracker::new(Config::default());
        run(&mut t, 0, 40 * MIN, typing);
        let ev = run(&mut t, 40 * MIN, 47 * MIN, |s| Seen { idle: s - 40 * MIN, ..Seen::default() });
        assert_eq!(ev, vec![(45, Event::Ended { start: 0, end: 40 * MIN })]);
        assert_eq!(t.seated(47 * MIN), 0);
        let ev = run(&mut t, 47 * MIN, 98 * MIN, typing);
        assert_eq!(ev, vec![(97, Event::Alert(1))]);
    }

    #[test]
    fn film_counts_and_delays_the_alert() {
        let mut t = Tracker::new(Config::default());
        let ev = run(&mut t, 0, 70 * MIN, |s| Seen { idle: s, busy: true, ..Seen::default() });
        assert_eq!(ev, vec![(65, Event::Alert(1))]);
    }

    #[test]
    fn snooze_repeats_level() {
        let mut t = Tracker::new(Config::default());
        run(&mut t, 0, 50 * MIN + 10, typing);
        t.snooze(50 * MIN, 10 * MIN);
        let ev = run(&mut t, 50 * MIN + 10, 61 * MIN, typing);
        assert_eq!(ev, vec![(60, Event::Alert(1))]);
    }

    #[test]
    fn quiet_hours_and_sleep() {
        let mut t = Tracker::new(Config::default());
        assert!(run(&mut t, 0, 90 * MIN, |_| Seen { quiet: true, ..Seen::default() }).is_empty());
        let last = 90 * MIN - 10;
        assert_eq!(t.tick(500 * MIN, Seen::default()), Some(Event::Ended { start: 0, end: last }));
    }

    #[test]
    fn changing_mind_cancels_the_promise() {
        let mut t = Tracker::new(Config::default());
        run(&mut t, 0, 30 * MIN, typing);
        t.stood(30 * MIN);
        t.unpromise();
        assert!(!t.promised() && !t.stayed());
        // Sigue sentado: el rato sigue, sin cortarse.
        assert!(run(&mut t, 30 * MIN, 35 * MIN, typing).iter().all(|(_, e)| !matches!(e, Event::Ended { .. })));
    }

    #[test]
    fn saying_it_counts_once() {
        let mut t = Tracker::new(Config::default());
        run(&mut t, 0, 30 * MIN, typing);
        t.stood(30 * MIN);
        assert!(t.promised());
        // Suelta el ratón un poco después y se va: no es otro rato sentado.
        let ev = run(&mut t, 30 * MIN, 40 * MIN, |s| Seen { idle: (s - 30 * MIN - 20).max(0), ..Seen::default() });
        assert_eq!(ev, vec![(32, Event::Ended { start: 0, end: 30 * MIN })]);
        run(&mut t, 40 * MIN, 41 * MIN, typing);
        assert!(t.present());
    }

    #[test]
    fn a_restart_keeps_the_stretch() {
        let mut t = Tracker::new(Config::default());
        assert_eq!(t.restore(0, 40 * MIN, 42 * MIN), None);
        assert_eq!(t.seated(42 * MIN), 42 * MIN, "sigue contando desde el principio");
        let ev = run(&mut t, 42 * MIN, 52 * MIN, typing);
        assert_eq!(ev.first().map(|e| e.1), Some(Event::Alert(1)), "y el aviso llega a su hora");
        // Cerrado mucho rato: el rato acabó al cerrarse.
        let mut t = Tracker::new(Config::default());
        assert_eq!(t.restore(0, 40 * MIN, 60 * MIN), Some(Event::Ended { start: 0, end: 40 * MIN }));
        assert!(!t.present());
        assert_eq!(t.restore(50, 40, 60), None, "datos sin sentido, nada");
    }

    #[test]
    fn the_camera_knows_better() {
        // Una hora sin tocar nada, pero sentado.
        let mut t = Tracker::new(Config::default());
        let taken = |s: i64| Seen { idle: s, chair: Chair::Taken, ..Seen::default() };
        assert_eq!(run(&mut t, 0, 55 * MIN, taken), vec![(50, Event::Alert(1))]);
        // Se va y maneja el PC desde la cama: se ha levantado cuando dejó la silla.
        let left = 55 * MIN;
        let bed = |s: i64| Seen { idle: 0, chair: Chair::Empty(s - left), ..Seen::default() };
        assert_eq!(run(&mut t, left, left + 90 * MIN, bed), vec![(57, Event::Ended { start: 0, end: left })]);
        assert!(!t.present(), "desde la cama no cuenta");
        // Vuelve, y se levanta un momento: es el mismo rato.
        let back = left + 90 * MIN;
        run(&mut t, back, back + 10 * MIN, |_| Seen { chair: Chair::Taken, ..Seen::default() });
        assert!(run(&mut t, back + 10 * MIN, back + 11 * MIN, |s| Seen { chair: Chair::Empty(s - back - 10 * MIN), ..Seen::default() }).is_empty());
        assert_eq!(t.start(), Some(back));
    }

    #[test]
    fn standing_up_resets() {
        let mut t = Tracker::new(Config::default());
        run(&mut t, 0, 30 * MIN, typing);
        assert_eq!(t.close(30 * MIN), Some(Event::Ended { start: 0, end: 30 * MIN }));
        assert_eq!(t.close(30 * MIN), None);
    }

    #[test]
    fn saying_it_is_not_doing_it() {
        // Con cámara, se le sigue viendo; sin ella, no suelta el ratón.
        for chair in [Chair::Taken, Chair::Unknown] {
            let mut t = Tracker::new(Config::default());
            let here = |_| Seen { chair, ..Seen::default() };
            run(&mut t, 0, 51 * MIN, here);
            t.stood(51 * MIN);
            assert_eq!(run(&mut t, 51 * MIN, 54 * MIN, here), vec![(53, Event::Alert(1))]);
            assert!(t.stayed() && t.present());
            assert_eq!(t.start(), Some(0), "el rato sigue siendo el mismo");
        }
        // Si la silla se queda vacía, se apunta enseguida.
        let mut t = Tracker::new(Config::default());
        run(&mut t, 0, 51 * MIN, |_| Seen { chair: Chair::Taken, ..Seen::default() });
        t.stood(51 * MIN);
        let ev = run(&mut t, 51 * MIN, 52 * MIN, |s| Seen { chair: Chair::Empty(s - 51 * MIN), ..Seen::default() });
        assert_eq!(ev, vec![(51, Event::Ended { start: 0, end: 51 * MIN })]);
    }

    #[test]
    fn on_the_belt_nobody_is_sitting() {
        let mut t = Tracker::new(Config::default());
        run(&mut t, 0, 10 * MIN, typing);
        // Con un juego a pantalla completa, y aunque la cámara vea a alguien.
        let ev = run(&mut t, 10 * MIN, 30 * MIN, |_| Seen { busy: true, walking: true, chair: Chair::Taken, ..Seen::default() });
        assert_eq!(ev, vec![(10, Event::Ended { start: 0, end: 10 * MIN })]);
        assert!(!t.present());
    }

    #[test]
    fn full_screen_is_not_someone_if_there_is_a_camera() {
        let mut t = Tracker::new(Config::default());
        assert!(run(&mut t, 0, 60 * MIN, |_| Seen { idle: 999, busy: true, camera: true, ..Seen::default() }).is_empty());
        assert!(!t.present());
    }

    #[test]
    fn day_summary_cuts_at_midnight() {
        let db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        save(&db, 50, 150).unwrap();
        save(&db, 200, 230).unwrap();
        assert_eq!(summary(&db, 100, 300).unwrap(), (80, 50));
        assert_eq!(summary(&db, 300, 400).unwrap(), (0, 0));
    }
}
