//! De lo que va marcando la cinta, los paseos: cuándo empieza cada uno, cuándo acaba y qué se guarda.
//!
//! La cinta no sabe si hay alguien encima. Se da por hecho que sí, y solo se duda si mientras tanto se estaba usando el PC.

use anyhow::{Result, anyhow};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{activity::{self, Activity}, settings, walk};

/// Sin noticias de la cinta durante este tiempo, el paseo ha terminado. Un corte más breve no lo parte.
const LOST: i64 = 180;
/// Parada sin poner a cero la cuenta: una pausa. Más larga que esto, se acabó.
const PAUSE: i64 = 600;
/// Lo que dure menos no se guarda.
const MIN_SECONDS: i64 = 60;
/// Con el PC tocado hace menos de esto, hay alguien sentado delante.
const AT_PC: i64 = 15;

/// Lo que marca la cinta. Los totales son desde que arrancó la banda.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    pub speed: f64,
    pub incline: f64,
    pub meters: f64,
    pub seconds: i64,
    pub kcal: i64,
    pub pulse: i64,
    /// Segundos sin tocar el PC.
    pub idle: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Walk {
    pub start: i64,
    /// Último dato.
    pub last: i64,
    pub seconds: i64,
    pub meters: f64,
    pub kcal: i64,
    pub speed: f64,
    pub incline: f64,
    pub pulse: i64,
    /// Inclinación por segundos, para la media.
    slope: f64,
    /// Segundos con el PC en uso, y con las manos en los agarres.
    pc: i64,
    hands: i64,
    /// Última vez que se movía.
    moved: i64,
}

impl Walk {
    pub fn mean_incline(&self) -> f64 {
        if self.seconds > 0 { (self.slope / self.seconds as f64 * 10.0).round() / 10.0 } else { 0.0 }
    }

    /// ¿Puede que no anduviera nadie?
    pub fn doubtful(&self) -> bool {
        self.pc * 2 > self.seconds && self.hands == 0
    }
}

/// Totales de la cinta que ya están contados en un paseo anterior.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Base {
    seconds: i64,
    meters: f64,
    kcal: i64,
    at: i64,
}

/// Se guarda cada poco: si el programa se cierra a mitad, el paseo sigue al volver a abrirlo.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recorder {
    pub walk: Option<Walk>,
    base: Base,
    /// Datos seguidos a cero. Uno suelto no es una parada.
    zeros: u8,
}

impl Recorder {
    /// Un dato de la cinta. Devuelve el paseo que acaba de terminar, si alguno.
    pub fn feed(&mut self, now: i64, s: Seen) -> Option<Walk> {
        let ended = self.tick(now);
        if s.seconds == 0 && s.speed == 0.0 {
            self.zeros = self.zeros.saturating_add(1);
            if self.zeros < 2 {
                return ended;
            }
            self.base = Base::default();
            return ended.or_else(|| self.finish());
        }
        self.zeros = 0;
        // La cuenta ha vuelto a empezar sin que se viera la parada.
        let before = self.base.seconds + self.walk.as_ref().map_or(0, |w| w.seconds);
        let mut restarted = None;
        if s.seconds < before || (self.walk.is_none() && now - self.base.at > 3600) {
            restarted = self.finish();
            self.base = Base::default();
        }
        if self.walk.is_none() && s.speed == 0.0 {
            return ended.or(restarted);
        }
        let seconds = s.seconds - self.base.seconds;
        let w = self.walk.get_or_insert_with(|| Walk { start: now - seconds, moved: now, ..Walk::default() });
        let step = seconds - w.seconds;
        w.slope += s.incline * step as f64;
        if s.idle < AT_PC {
            w.pc += step;
        }
        if s.pulse > 0 {
            w.hands += step;
        }
        if s.speed > 0.0 {
            w.moved = now;
        }
        (w.last, w.seconds, w.speed, w.incline, w.pulse) = (now, seconds, s.speed, s.incline, s.pulse);
        w.meters = (s.meters - self.base.meters).max(0.0);
        w.kcal = (s.kcal - self.base.kcal).max(0);
        ended.or(restarted)
    }

    /// Cierra el paseo si la cinta se ha apagado o lleva mucho en pausa. Hay que llamarlo aunque no lleguen datos.
    pub fn tick(&mut self, now: i64) -> Option<Walk> {
        let w = self.walk.as_ref()?;
        if now - w.last <= LOST && now - w.moved <= PAUSE {
            return None;
        }
        // La cinta puede seguir contando: lo de ahora no se volverá a sumar.
        self.base = Base { seconds: self.base.seconds + w.seconds, meters: self.base.meters + w.meters, kcal: self.base.kcal + w.kcal, at: now };
        self.finish()
    }

    fn finish(&mut self) -> Option<Walk> {
        self.walk.take().filter(|w| w.seconds >= MIN_SECONDS && w.meters > 0.0)
    }
}

/// Un paseo terminado, para enseñarlo. Con `id`, ya está en el historial; sin él, hay que preguntar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Done {
    pub id: Option<i64>,
    pub ts: i64,
    pub seconds: i64,
    pub meters: f64,
    pub incline: f64,
    pub kcal: i64,
}

fn key(user: i64) -> String {
    format!("treadmill-done:{user}")
}

/// Los que faltan por ver.
pub fn pending(db: &Connection, user: i64) -> Vec<Done> {
    settings::text(db, &key(user)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn set_pending(db: &Connection, user: i64, l: &[Done]) -> Result<()> {
    settings::set_text(db, &key(user), &serde_json::to_string(l)?)
}

fn add(db: &Connection, user: i64, d: &Done) -> Result<i64> {
    let kmh = d.meters / 1000.0 / (d.seconds as f64 / 3600.0);
    activity::add(db, user, &Activity {
        kind: if kmh >= 7.0 { "run" } else { "walk" }.into(),
        ts: d.ts,
        seconds: d.seconds,
        meters: Some(d.meters),
        incline: Some(d.incline),
        resistance: None,
        sets: vec![],
        planned: false,
        source: "treadmill".into(),
        route: Some(walk::current(db, user).id.clone()),
    })
}

/// Guarda un paseo que ha terminado, o lo deja para preguntar. Los vistos de otros días se van solos.
pub fn record(db: &Connection, user: i64, w: &Walk) -> Result<()> {
    let mut d = Done { id: None, ts: w.start, seconds: w.seconds, meters: w.meters, incline: w.mean_incline(), kcal: w.kcal };
    if !w.doubtful() {
        d.id = Some(add(db, user, &d)?);
    }
    let mut l = pending(db, user);
    l.retain(|x| x.id.is_none() || walk::day(x.ts) == walk::day(w.start));
    l.push(d);
    set_pending(db, user, &l)
}

/// Respuesta a un paseo: `keep`, si lo anduvo. Con `fix` (segundos, metros), corregido.
pub fn answer(db: &Connection, user: i64, ts: i64, keep: bool, fix: Option<(i64, f64)>) -> Result<()> {
    let mut l = pending(db, user);
    let i = l.iter().position(|d| d.ts == ts).ok_or_else(|| anyhow!("ese paseo ya no está"))?;
    let mut d = l.remove(i);
    if let Some((seconds, meters)) = fix.filter(|_| keep) {
        if !(1..=12 * 3600).contains(&seconds) || !(meters > 0.0 && meters / seconds as f64 * 3.6 <= 25.0) {
            return Err(anyhow!("esos kilómetros no cuadran con el tiempo"));
        }
        (d.seconds, d.meters) = (seconds, meters);
    }
    if let Some(id) = d.id.filter(|_| !keep || fix.is_some()) {
        activity::delete(db, user, id)?;
        d.id = None;
    }
    if keep && d.id.is_none() {
        add(db, user, &d)?;
    }
    set_pending(db, user, &l)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Anda a 3,6 km/h (un metro por segundo) desde que la cinta marca `from` hasta `to`.
    fn go(r: &mut Recorder, t0: i64, from: i64, to: i64, idle: i64, pulse: i64) -> Vec<Walk> {
        (from..=to).filter_map(|s| r.feed(t0 + s, Seen { speed: 3.6, incline: 4.0, meters: s as f64, seconds: s, kcal: s / 10, pulse, idle })).collect()
    }

    fn stop(r: &mut Recorder, now: i64) -> Option<Walk> {
        r.feed(now, Seen::default()).or_else(|| r.feed(now + 1, Seen::default()))
    }

    #[test]
    fn a_walk_ends_when_the_belt_resets() {
        let mut r = Recorder::default();
        assert!(stop(&mut r, 0).is_none());
        assert!(go(&mut r, 1000, 1, 300, 900, 0).is_empty());
        assert!(r.feed(1301, Seen::default()).is_none(), "un cero suelto no la acaba");
        go(&mut r, 1002, 300, 310, 900, 0);
        let w = stop(&mut r, 1320).unwrap();
        assert_eq!((w.start, w.seconds, w.meters, w.kcal, w.mean_incline()), (1000, 310, 310.0, 31, 4.0));
        assert!(!w.doubtful());
        assert!(r.walk.is_none());
    }

    #[test]
    fn short_ones_do_not_count() {
        let mut r = Recorder::default();
        go(&mut r, 0, 1, 50, 900, 0);
        assert!(stop(&mut r, 60).is_none());
        assert!(r.walk.is_none());
    }

    #[test]
    fn cuts_and_restarts() {
        let mut r = Recorder::default();
        go(&mut r, 0, 1, 200, 900, 0);
        // Corte de un minuto, con el programa cerrado y abierto: sigue siendo el mismo.
        let mut r: Recorder = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert!(r.tick(260).is_none());
        assert!(go(&mut r, 0, 260, 300, 900, 0).is_empty());
        assert_eq!(r.walk.as_ref().unwrap().seconds, 300);
        // Uno largo lo cierra, y lo que siga contando la cinta no se suma dos veces.
        assert_eq!(r.tick(600).unwrap().seconds, 300);
        assert!(go(&mut r, 0, 700, 800, 900, 0).is_empty());
        let w = stop(&mut r, 810).unwrap();
        assert_eq!((w.seconds, w.meters), (500, 500.0));
        // Parada sin verla: la cuenta ha vuelto a empezar.
        go(&mut r, 2000, 1, 100, 900, 0);
        let w = go(&mut r, 2110, 5, 70, 900, 0);
        assert_eq!(w.len(), 1);
        assert_eq!((w[0].seconds, r.walk.unwrap().seconds), (100, 70));
    }

    #[test]
    fn a_pause_goes_on() {
        let mut r = Recorder::default();
        go(&mut r, 0, 1, 100, 900, 0);
        let paused = Seen { seconds: 100, meters: 100.0, idle: 900, ..Seen::default() };
        assert!((101..400).all(|t| r.feed(t, paused).is_none()));
        go(&mut r, 300, 101, 200, 900, 0);
        assert_eq!(r.walk.as_ref().unwrap().seconds, 200);
        let paused = Seen { seconds: 200, meters: 200.0, ..paused };
        let ended: Vec<_> = (501..1300).filter_map(|t| r.feed(t, paused)).collect();
        assert_eq!(ended.len(), 1, "una pausa de más de diez minutos es el final");
        assert!(r.walk.is_none());
    }

    #[test]
    fn nobody_on_it() {
        let seen = |idle, pulse| {
            let mut r = Recorder::default();
            go(&mut r, 0, 1, 120, idle, pulse);
            stop(&mut r, 130).unwrap().doubtful()
        };
        assert!(seen(0, 0), "alguien estaba usando el PC");
        assert!(!seen(0, 90), "pero tenía las manos en la cinta");
        assert!(!seen(900, 0));
    }

    #[test]
    fn saved_asked_and_fixed() {
        let db = crate::db::test_db();
        let all = |db: &Connection| activity::between(db, 1, 0, i64::MAX).unwrap();
        let w = Walk { start: 1000, seconds: 600, meters: 600.0, slope: 1200.0, ..Walk::default() };
        record(&db, 1, &w).unwrap();
        assert_eq!((all(&db)[0].source.as_str(), all(&db)[0].incline, all(&db)[0].kind.as_str()), ("treadmill", Some(2.0), "walk"));
        assert!(all(&db)[0].route.is_some(), "avanza en la ruta");
        answer(&db, 1, 1000, true, Some((300, 300.0))).unwrap();
        assert_eq!((all(&db).len(), all(&db)[0].meters), (1, Some(300.0)));
        assert!(pending(&db, 1).is_empty());

        record(&db, 1, &Walk { start: 2000, pc: 600, ..w.clone() }).unwrap();
        assert_eq!(all(&db).len(), 1, "con duda, antes se pregunta");
        answer(&db, 1, 2000, true, None).unwrap();
        assert_eq!(all(&db).len(), 2);

        record(&db, 1, &Walk { start: 3000, ..w }).unwrap();
        assert!(answer(&db, 1, 3000, true, Some((60, 5000.0))).is_err());
        assert_eq!((all(&db).len(), pending(&db, 1).len()), (3, 1), "un error no borra nada");
        answer(&db, 1, 3000, false, None).unwrap();
        assert_eq!(all(&db).len(), 2, "no era yo");
        assert!(answer(&db, 1, 3000, false, None).is_err());
    }
}
