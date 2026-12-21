//! De lo que va marcando la cinta, los paseos: cuándo empieza cada uno, cuándo acaba y qué se guarda.
//!
//! La cinta no sabe si hay alguien encima. Si una cámara la está viendo (y el ajuste `belt_camera` lo pide), cuenta solo lo que se anda de verdad; si no, se
//! da por hecho que sí, y al terminar se puede decir que no.

use anyhow::{Result, anyhow};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{activity::{self, Activity}, settings, walk};

/// Sin noticias de la cinta durante este tiempo, el paseo ha terminado. Un corte más breve no lo parte.
const LOST: i64 = 180;
/// Una pausa más larga que esto es el final. Y si tras una parada (la llave que salta, la cinta apagada) se vuelve a andar
/// antes, es el mismo paseo: el trozo de antes ya se guardó, y se cambia por el entero al acabar.
const PAUSE: i64 = 600;
/// Lo que dure menos no se guarda. Tampoco se aparta un rato corriendo (o andando) más corto: va con el resto.
const MIN_SECONDS: i64 = 60;
/// Segundos de margen entre lo que marca la cinta y el reloj.
pub(crate) const SLACK: i64 = 3;
/// Desde esta velocidad, en km/h, se corre.
pub const RUN: f64 = 7.0;
/// Cada cuánto, en segundos, se apunta la velocidad y la cuesta para la gráfica del paseo.
const EVERY: i64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// Parada: los totales vuelven a cero.
    #[default]
    Idle,
    /// Se mueve, aunque sea frenando.
    Moving,
    /// En pausa, en la cuenta atrás o con la llave quitada: los totales siguen guardados.
    Held,
}

/// Lo que marca la cinta. Los totales son desde que arrancó la banda.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    pub phase: Phase,
    pub speed: f64,
    pub incline: f64,
    pub meters: f64,
    pub seconds: i64,
    pub pulse: i64,
    /// Kilos de quien anda. La cinta no lo sabe, y por eso sus calorías no valen.
    pub weight: f64,
    /// Otro programa dice que se está jugando.
    pub playing: bool,
    /// Una cámara ve que nadie anda: la cinta se mueve sola y no cuenta. Sin cámara, se da por hecho que sí.
    pub alone: bool,
}

/// Calorías de andar o correr, contando las que se gastan en reposo: fórmulas del ACSM. La inclinación, en %.
pub fn burn(weight: f64, speed: f64, incline: f64, seconds: f64) -> f64 {
    let (v, slope) = (speed * 1000.0 / 60.0, incline / 100.0);
    // Oxígeno, en ml por kilo y minuto; cada litro son unas 5 kcal.
    let oxygen = 3.5 + if speed >= 7.0 { 0.2 * v + 0.9 * v * slope } else { 0.1 * v + 1.8 * v * slope };
    oxygen * weight / 1000.0 * 5.0 * seconds / 60.0
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Walk {
    pub start: i64,
    /// Último dato.
    pub last: i64,
    pub seconds: i64,
    pub meters: f64,
    /// De esos, los andados jugando.
    pub played: f64,
    pub kcal: f64,
    pub speed: f64,
    pub incline: f64,
    pub pulse: i64,
    /// De todo eso, lo corrido: lo que se hizo a `RUN` o más, contado en el momento. `run_from`, cuándo se empezó a correr.
    pub run_seconds: i64,
    pub run_meters: f64,
    pub run_from: i64,
    /// Para la gráfica: segundos desde `start` (del reloj, con las paradas), km/h y cuesta. Un punto cada `EVERY`, y al
    /// cambiar la cuesta o pararse.
    pub trace: Vec<[f64; 3]>,
    /// Sigue a uno que ya terminó y se guardó con el mismo `start`: al guardarlo, lo sustituye.
    pub joined: bool,
    /// Inclinación por segundos, para la media.
    slope: f64,
    /// Última vez que se movía.
    moved: i64,
}

impl Walk {
    /// Un punto para la gráfica, si toca: cada `EVERY` segundos, o en cuanto cambia la cuesta o se para.
    fn mark(&mut self, now: i64, speed: f64, incline: f64) {
        let t = (now - self.start) as f64;
        let changed = |p: &[f64; 3]| (p[2] - incline).abs() >= 0.5 || (p[1] > 0.0) != (speed > 0.0);
        if self.trace.last().is_none_or(|p| t - p[0] >= EVERY as f64 || (changed(p) && t > p[0])) {
            self.trace.push([t, (speed * 10.0).round() / 10.0, (incline * 10.0).round() / 10.0]);
        }
    }

    pub fn mean_incline(&self) -> f64 {
        if self.seconds > 0 { (self.slope / self.seconds as f64 * 10.0).round() / 10.0 } else { 0.0 }
    }
}

/// Totales de la cinta que ya están contados en un paseo anterior.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Base {
    seconds: i64,
    meters: f64,
    at: i64,
}

/// Se guarda cada poco: si el programa se cierra a mitad, el paseo sigue al volver a abrirlo.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recorder {
    pub walk: Option<Walk>,
    base: Base,
    /// Última vez que se la vio parada: lo que marque al arrancar no puede ser más largo que lo que ha pasado desde entonces.
    idle: i64,
    /// El último que terminó, por si se vuelve a andar enseguida.
    prev: Option<Walk>,
}

impl Recorder {
    /// Un dato de la cinta. Devuelve el paseo que acaba de terminar, si alguno.
    pub fn feed(&mut self, now: i64, s: Seen) -> Option<Walk> {
        let ended = self.tick(now);
        match s.phase {
            Phase::Idle => {
                (self.base, self.idle) = (Base::default(), now);
                return ended.or_else(|| self.finish());
            }
            Phase::Held => {
                if let Some(w) = &mut self.walk {
                    (w.last, w.speed, w.pulse) = (now, 0.0, 0);
                    w.mark(now, 0.0, w.incline);
                }
                return ended;
            }
            Phase::Moving => {}
        }
        // La cuenta ha vuelto a empezar sin que se viera la parada.
        let before = self.base.seconds + self.walk.as_ref().map_or(0, |w| w.seconds);
        let mut restarted = None;
        if s.seconds < before || (self.walk.is_none() && now - self.base.at > 3600) {
            restarted = self.finish();
            self.base = Base::default();
        }
        // A veces dice que está parada y al seguir trae la cuenta de antes: eso ya está guardado, no se suma otra vez.
        if self.walk.is_none() && s.seconds - self.base.seconds > now - self.idle + SLACK {
            self.base = Base { seconds: s.seconds, meters: s.meters, at: now };
        }
        if s.alone {
            // Lo que marque mientras va sola se da por contado, sin sumarlo a nadie.
            let (seconds, meters) = self.walk.as_ref().map_or((0, 0.0), |w| (w.seconds, w.meters));
            self.base = Base { seconds: s.seconds - seconds, meters: (s.meters - meters).max(0.0), at: now };
            if let Some(w) = &mut self.walk {
                (w.last, w.speed, w.incline, w.pulse) = (now, s.speed, s.incline, 0);
            }
            return ended.or(restarted);
        }
        let mut seconds = s.seconds - self.base.seconds;
        // Se ha vuelto a andar poco después de parar: lo de ahora se suma al de antes.
        if self.walk.is_none()
            && let Some(p) = self.prev.take().filter(|p| now - seconds - p.moved <= PAUSE)
        {
            (self.base.seconds, self.base.meters) = (self.base.seconds - p.seconds, self.base.meters - p.meters);
            seconds += p.seconds;
            self.walk = Some(Walk { joined: true, ..p });
        }
        let w = self.walk.get_or_insert_with(|| Walk { start: now - seconds, moved: now, ..Walk::default() });
        let step = (seconds - w.seconds) as f64;
        w.slope += s.incline * step;
        w.kcal += burn(s.weight, s.speed, s.incline, step);
        w.moved = now;
        (w.last, w.seconds, w.speed, w.incline, w.pulse) = (now, seconds, s.speed, s.incline, s.pulse);
        let meters = (s.meters - self.base.meters).max(0.0);
        let ahead = (meters - w.meters).max(0.0);
        if s.playing {
            w.played += ahead;
        }
        if s.speed >= RUN {
            if w.run_seconds == 0 && step > 0.0 {
                w.run_from = now - step as i64;
            }
            w.run_seconds += step as i64;
            // Manda dos datos por segundo: los metros también suben en el que no cambia el segundo.
            w.run_meters += ahead;
        }
        w.meters = meters;
        w.mark(now, s.speed, s.incline);
        ended.or(restarted)
    }

    /// Cierra el paseo si la cinta se ha apagado o lleva mucho en pausa. Hay que llamarlo aunque no lleguen datos.
    pub fn tick(&mut self, now: i64) -> Option<Walk> {
        let w = self.walk.as_ref()?;
        if now - w.last <= LOST && now - w.moved <= PAUSE {
            return None;
        }
        // La cinta puede seguir contando: lo de ahora no se volverá a sumar.
        self.base = Base { seconds: self.base.seconds + w.seconds, meters: self.base.meters + w.meters, at: now };
        self.finish()
    }

    fn finish(&mut self) -> Option<Walk> {
        let mut w = self.walk.take()?;
        // Se ha parado: la velocidad baja a cero en la gráfica (si se sigue, el hueco se ve).
        w.mark(w.last.max(w.moved), 0.0, w.incline);
        self.prev = (w.meters > 0.0).then(|| w.clone());
        Some(w).filter(|w| w.seconds >= MIN_SECONDS && w.meters > 0.0)
    }
}

/// Un paseo terminado y guardado en el historial, para enseñarlo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Done {
    pub id: i64,
    pub ts: i64,
    pub seconds: i64,
    pub meters: f64,
    pub incline: f64,
    pub kcal: i64,
    #[serde(default)]
    pub played: f64,
    /// `walk` o `run`; vacío en los de antes, que van por la media.
    #[serde(default)]
    pub kind: String,
    /// Si se anduvo y se corrió: lo corrido, guardado aparte. Entonces `id` es lo andado, y los totales, de todo.
    #[serde(default)]
    pub run: Option<Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: i64,
    pub ts: i64,
    pub seconds: i64,
    pub meters: f64,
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

/// ¿Lo de la cinta avanza la ruta elegida? Con «Ninguna» al prepararla, no: va al historial y nada más.
pub fn on_a_route(db: &Connection) -> bool {
    settings::number(db, "belt_no_route") != Some(1)
}

pub fn set_on_a_route(db: &Connection, on: bool) -> Result<()> {
    settings::set(db, "belt_no_route", !on as i64)
}

/// Lo guarda: una actividad, o dos si se anduvo y se corrió. Lo jugado se reparte por los metros.
fn add(db: &Connection, user: i64, d: &mut Done) -> Result<()> {
    let route = on_a_route(db).then(|| walk::current(db, user).id.clone());
    let one = |kind: &str, ts: i64, seconds: i64, meters: f64| {
        activity::add(db, user, &Activity {
            kind: kind.into(),
            ts,
            seconds,
            meters: Some(meters),
            incline: Some(d.incline),
            resistance: None,
            sets: vec![],
            planned: false,
            source: "treadmill".into(),
            route: route.clone(),
            played: if d.meters > 0.0 { d.played * meters / d.meters } else { 0.0 },
        })
    };
    if let Some(r) = &mut d.run {
        d.id = one("walk", d.ts, d.seconds - r.seconds, d.meters - r.meters)?;
        r.id = one("run", r.ts, r.seconds, r.meters)?;
        return activity::join(db, d.id, r.id);
    }
    let kmh = d.meters / 1000.0 / (d.seconds as f64 / 3600.0);
    let kind = if d.kind.is_empty() { if kmh >= RUN { "run" } else { "walk" } } else { d.kind.as_str() };
    d.id = one(kind, d.ts, d.seconds, d.meters)?;
    Ok(())
}

/// Andado, corrido o las dos cosas, por lo que se contó en el momento.
fn split(w: &Walk) -> (String, Option<Part>) {
    let walked = w.seconds - w.run_seconds;
    if w.run_seconds < MIN_SECONDS {
        ("walk".into(), None)
    } else if walked < MIN_SECONDS {
        ("run".into(), None)
    } else {
        ("walk".into(), Some(Part { id: 0, ts: w.run_from.max(w.start + 1), seconds: w.run_seconds, meters: w.run_meters.min(w.meters) }))
    }
}

/// Guarda un paseo que ha terminado. Con `notice`, queda un aviso para descartarlo o corregirlo. Los avisos de otros días se van solos.
pub fn record(db: &Connection, user: i64, w: &Walk, notice: bool) -> Result<()> {
    if w.joined {
        // El trozo de antes, con lo corrido que lleve aparte, y su aviso.
        let mut st = db.prepare("SELECT id FROM activities WHERE user_id=?1 AND source='treadmill' AND (ts=?2 OR part_of IN (SELECT id FROM activities WHERE user_id=?1 AND source='treadmill' AND ts=?2))")?;
        let ids: Vec<i64> = st.query_map(rusqlite::params![user, w.start], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for id in ids {
            activity::delete(db, user, id)?;
        }
        let mut l = pending(db, user);
        l.retain(|d| d.ts != w.start);
        set_pending(db, user, &l)?;
    }
    let (kind, run) = split(w);
    let mut d = Done { id: 0, ts: w.start, seconds: w.seconds, meters: w.meters, incline: w.mean_incline(), kcal: w.kcal.round() as i64, played: w.played, kind, run };
    add(db, user, &mut d)?;
    activity::set_trace(db, d.id, &w.trace)?;
    if !notice {
        return Ok(());
    }
    let mut l = pending(db, user);
    l.retain(|x| walk::day(x.ts) == walk::day(w.start));
    l.push(d);
    set_pending(db, user, &l)
}

/// Quita el aviso de un paseo que se ha cambiado o borrado en otro sitio.
pub fn forget(db: &Connection, user: i64, id: i64) -> Result<()> {
    let mut l = pending(db, user);
    l.retain(|d| d.id != id && d.run.is_none_or(|r| r.id != id));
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
        d.played *= meters / d.meters;
        // Lo corrido, en la misma proporción.
        if let Some(r) = &mut d.run {
            (r.seconds, r.meters) = ((r.seconds as f64 * seconds as f64 / d.seconds as f64).round() as i64, r.meters * meters / d.meters);
        }
        (d.seconds, d.meters) = (seconds, meters);
    }
    let trace = activity::trace(db, user, d.id)?;
    if !keep || fix.is_some() {
        activity::delete(db, user, d.id)?;
        if let Some(r) = d.run {
            activity::delete(db, user, r.id)?;
        }
    }
    if keep && fix.is_some() {
        add(db, user, &mut d)?;
        activity::set_trace(db, d.id, &trace)?;
    }
    set_pending(db, user, &l)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Anda a 3,6 km/h (un metro por segundo) desde que la cinta marca `from` hasta `to`.
    fn go(r: &mut Recorder, t0: i64, from: i64, to: i64) -> Vec<Walk> {
        (from..=to).filter_map(|s| r.feed(t0 + s, Seen { phase: Phase::Moving, speed: 3.6, incline: 4.0, meters: s as f64, seconds: s, pulse: 0, weight: 70.0, ..Seen::default() })).collect()
    }

    fn stop(r: &mut Recorder, now: i64) -> Option<Walk> {
        r.feed(now, Seen::default())
    }

    #[test]
    fn a_walk_ends_when_the_belt_resets() {
        let mut r = Recorder::default();
        assert!(stop(&mut r, 0).is_none());
        assert!(go(&mut r, 1000, 1, 300).is_empty());
        let w = stop(&mut r, 1320).unwrap();
        assert_eq!((w.start, w.seconds, w.meters, w.kcal.round(), w.mean_incline()), (1000, 300, 300.0, 24.0, 4.0));
        assert!(r.walk.is_none());
    }

    /// Visto el 2026-12-21: salta la llave, la cinta vuelve a cero y a los 54 segundos se sigue. Eran dos paseos.
    #[test]
    fn a_short_stop_is_the_same_walk() {
        let mut r = Recorder::default();
        go(&mut r, 1000, 1, 300);
        let first = stop(&mut r, 1301).unwrap();
        assert!(!first.joined);
        assert!(go(&mut r, 1360, 1, 200).is_empty());
        let w = stop(&mut r, 1561).unwrap();
        assert_eq!((w.start, w.seconds, w.meters, w.joined), (1000, 500, 500.0, true));
        assert!((w.kcal - first.kcal * 5.0 / 3.0).abs() < 0.5);
        // Lo guardado: uno solo, con un aviso.
        let db = crate::db::test_db();
        let all = |db: &Connection| activity::between(db, 1, 0, i64::MAX).unwrap();
        record(&db, 1, &first, true).unwrap();
        record(&db, 1, &w, true).unwrap();
        assert_eq!((all(&db).len(), all(&db)[0].seconds, pending(&db, 1).len()), (1, 500, 1));
        // Y otra vez, aunque el primero no llegara al minuto.
        go(&mut r, 2200, 1, 30);
        assert!(stop(&mut r, 2231).is_none());
        go(&mut r, 2300, 1, 100);
        assert_eq!(stop(&mut r, 2401).unwrap().seconds, 130);
        // Pasados diez minutos, es otro.
        go(&mut r, 3000, 1, 100);
        assert!(stop(&mut r, 3101).is_some());
        go(&mut r, 3800, 1, 100);
        let w = stop(&mut r, 3901).unwrap();
        assert_eq!((w.seconds, w.joined), (100, false));
        // Una pausa larga que acaba no se junta con lo que venga.
        go(&mut r, 5000, 1, 100);
        let paused = Seen { phase: Phase::Held, ..Seen::default() };
        assert_eq!((5101..5800).filter_map(|t| r.feed(t, paused)).count(), 1);
        go(&mut r, 5800, 1, 100);
        assert!(!stop(&mut r, 5901).unwrap().joined);
    }

    /// Visto el 2026-12-21: 18 minutos en llano y uno a 15 % salía «cuesta 0,7 %». La gráfica dice lo que fue.
    #[test]
    fn the_hill_as_it_was() {
        let mut r = Recorder::default();
        let at = |s: i64| Seen { phase: Phase::Moving, speed: 3.6, incline: if s > 1080 { 15.0 } else { 0.0 }, meters: s as f64, seconds: s, weight: 70.0, ..Seen::default() };
        (1..=1140).for_each(|s| assert!(r.feed(1000 + s, at(s)).is_none()));
        let w = stop(&mut r, 2141).unwrap();
        assert_eq!(w.mean_incline(), 0.8);
        assert!(w.trace.len() < 130, "{}", w.trace.len());
        assert!(w.trace.iter().any(|p| p[0] == 1081.0 && p[2] == 15.0), "el cambio de cuesta, en su segundo");
        assert_eq!(w.trace.last().unwrap()[1], 0.0, "al parar, a cero");
        let h = activity::hills(&w.trace).unwrap();
        assert_eq!((h.flat, h.hill, h.low, h.high), (1080, 59, 15.0, 15.0));
        // Se guarda con el paseo, y al corregirlo sigue ahí.
        let db = crate::db::test_db();
        record(&db, 1, &w, true).unwrap();
        let saved = activity::history(&db, 1).unwrap();
        assert_eq!(saved[0].hills, Some(h));
        answer(&db, 1, w.start, true, Some((1100, 1100.0))).unwrap();
        let id = activity::history(&db, 1).unwrap()[0].id;
        assert_eq!(activity::trace(&db, 1, id).unwrap(), w.trace);
    }

    #[test]
    fn calories() {
        // 74 kg, a 3,9 km/h en llano durante 12 minutos.
        assert_eq!(burn(73.9, 3.91, 0.0, 718.0).round(), 44.0);
        assert!(burn(70.0, 4.0, 6.0, 600.0) > 1.6 * burn(70.0, 4.0, 0.0, 600.0), "las cuestas cuestan");
        assert!((burn(70.0, 10.0, 0.0, 3600.0) - 773.5).abs() < 1.0, "corriendo, cerca de 1 kcal por kilo y kilómetro");
    }

    #[test]
    fn short_ones_do_not_count() {
        let mut r = Recorder::default();
        go(&mut r, 0, 1, 50);
        assert!(stop(&mut r, 60).is_none());
        assert!(r.walk.is_none());
    }

    #[test]
    fn cuts_and_restarts() {
        let mut r = Recorder::default();
        go(&mut r, 0, 1, 200);
        // Corte de un minuto, con el programa cerrado y abierto: sigue siendo el mismo.
        let mut r: Recorder = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert!(r.tick(260).is_none());
        assert!(go(&mut r, 0, 260, 300).is_empty());
        assert_eq!(r.walk.as_ref().unwrap().seconds, 300);
        // Uno largo lo cierra, y lo que siga contando la cinta no se suma dos veces. Al volver antes de diez minutos, es el mismo.
        assert_eq!(r.tick(600).unwrap().seconds, 300);
        assert!(go(&mut r, 0, 700, 800).is_empty());
        let w = stop(&mut r, 810).unwrap();
        assert_eq!((w.seconds, w.meters, w.joined), (800, 800.0, true));
        // Parada sin verla: la cuenta ha vuelto a empezar. Se guarda lo de antes, y al seguir enseguida se le suma.
        go(&mut r, 2000, 1, 100);
        let w = go(&mut r, 2110, 5, 70);
        assert_eq!(w.len(), 1);
        assert_eq!((w[0].seconds, r.walk.unwrap().seconds), (100, 170));
    }

    /// Visto el 2026-12-18: la cinta dice «parada» y, al seguir, trae la cuenta de antes. El paseo se guardaba dos veces.
    #[test]
    fn an_old_count_after_a_stop_is_not_saved_twice() {
        let mut r = Recorder::default();
        go(&mut r, 0, 1, 715);
        assert_eq!(stop(&mut r, 716).unwrap().seconds, 715);
        // Sigue con la cuenta vieja: solo cuenta lo nuevo.
        // (Pasados diez minutos: antes, sería el mismo paseo.)
        assert!(go(&mut r, 608, 717, 900).is_empty());
        let w = stop(&mut r, 1509).unwrap();
        assert_eq!((w.seconds, w.meters, w.start), (183, 183.0, 1325));
        // O la enseña un momento y empieza de cero.
        assert!(go(&mut r, 2200 - 900, 900, 900).is_empty());
        assert!(go(&mut r, 2201, 0, 100).is_empty());
        let w = stop(&mut r, 2302).unwrap();
        assert_eq!((w.seconds, w.meters), (100, 100.0));
    }

    #[test]
    fn only_the_played_part_is_marked() {
        let mut r = Recorder::default();
        go(&mut r, 0, 1, 100);
        let game = |s: i64| Seen { phase: Phase::Moving, speed: 3.6, meters: s as f64, seconds: s, weight: 70.0, playing: true, ..Seen::default() };
        (101..=250).for_each(|s| assert!(r.feed(s, game(s)).is_none()));
        go(&mut r, 0, 251, 300);
        let w = r.walk.unwrap();
        assert_eq!((w.meters, w.played), (300.0, 150.0));
    }

    #[test]
    fn the_belt_alone_does_not_count() {
        let mut r = Recorder::default();
        let alone = |s: i64| Seen { phase: Phase::Moving, speed: 3.6, meters: s as f64, seconds: s, weight: 70.0, alone: true, ..Seen::default() };
        (1..=100).for_each(|s| assert!(r.feed(s, alone(s)).is_none()));
        assert!(r.walk.is_none(), "nadie se ha subido");
        go(&mut r, 0, 101, 300);
        (301..=400).for_each(|s| assert!(r.feed(s, alone(s)).is_none()));
        go(&mut r, 0, 401, 500);
        let w = stop(&mut r, 520).unwrap();
        assert_eq!((w.start, w.seconds, w.meters), (100, 300, 300.0), "solo los dos ratos andados");
        // Se baja y la deja andando: a los diez minutos, el paseo acaba, y no se suma nada después.
        go(&mut r, 2000, 1, 100);
        let ended: Vec<_> = (101..1000).filter_map(|s| r.feed(2000 + s, alone(s))).collect();
        assert_eq!((ended.len(), ended[0].seconds), (1, 100));
        assert!(stop(&mut r, 3100).is_none());
    }

    #[test]
    fn a_pause_goes_on() {
        let mut r = Recorder::default();
        go(&mut r, 0, 1, 100);
        let paused = Seen { phase: Phase::Held, ..Seen::default() };
        assert!((101..400).all(|t| r.feed(t, paused).is_none()));
        go(&mut r, 300, 101, 200);
        assert_eq!(r.walk.as_ref().unwrap().seconds, 200);
        let ended: Vec<_> = (501..1300).filter_map(|t| r.feed(t, paused)).collect();
        assert_eq!(ended.len(), 1, "una pausa de más de diez minutos es el final");
        assert!(r.walk.is_none());
    }

    #[test]
    fn saved_and_fixed() {
        let db = crate::db::test_db();
        let all = |db: &Connection| activity::between(db, 1, 0, i64::MAX).unwrap();
        let w = Walk { start: 1000, seconds: 600, meters: 600.0, slope: 1200.0, ..Walk::default() };
        record(&db, 1, &w, true).unwrap();
        assert_eq!((all(&db)[0].source.as_str(), all(&db)[0].incline, all(&db)[0].kind.as_str()), ("treadmill", Some(2.0), "walk"));
        assert!(all(&db)[0].route.is_some(), "avanza en la ruta");
        answer(&db, 1, 1000, true, Some((300, 300.0))).unwrap();
        assert_eq!((all(&db).len(), all(&db)[0].meters), (1, Some(300.0)));
        assert!(pending(&db, 1).is_empty());

        record(&db, 1, &Walk { start: 2000, ..w.clone() }, true).unwrap();
        answer(&db, 1, 2000, true, None).unwrap();
        assert_eq!(all(&db).len(), 2);

        record(&db, 1, &Walk { start: 3000, ..w.clone() }, true).unwrap();
        assert!(answer(&db, 1, 3000, true, Some((60, 5000.0))).is_err());
        assert_eq!((all(&db).len(), pending(&db, 1).len()), (3, 1), "un error no borra nada");
        answer(&db, 1, 3000, false, None).unwrap();
        assert_eq!(all(&db).len(), 2, "no era yo");
        assert!(answer(&db, 1, 3000, false, None).is_err());
        record(&db, 1, &Walk { start: 4000, ..w }, false).unwrap();
        assert_eq!((all(&db).len(), pending(&db, 1).len()), (3, 0), "en una sesión no se pregunta");
    }

    /// Dos datos por segundo, y los metros suben en el segundo de ellos: lo corrido no puede perderlos.
    #[test]
    fn running_meters_between_seconds() {
        let mut r = Recorder::default();
        let mut feed = |t: i64, speed: f64, meters: f64| r.feed(1000 + t, Seen { phase: Phase::Moving, speed, meters, seconds: t, weight: 70.0, ..Seen::default() });
        let mut m = 0.0;
        for t in 1..=240 {
            let speed = if t > 120 { 7.2 } else { 3.6 };
            feed(t, speed, m);
            m += speed / 3.6;
            feed(t, speed, m);
        }
        let w = r.walk.unwrap();
        assert_eq!((w.run_seconds, w.run_meters.round(), w.meters.round()), (120, 240.0, 360.0));
    }

    /// Cinco minutos a 3,6 km/h, dos a 9 y uno más andando: se cuenta lo corrido en el momento, no por la media.
    #[test]
    fn walking_and_running_apart() {
        let mut r = Recorder::default();
        let mut m = 0.0;
        for t in 1..=480 {
            let speed = if (301..=420).contains(&t) { 9.0 } else { 3.6 };
            m += speed / 3.6;
            r.feed(10_000 + t, Seen { phase: Phase::Moving, speed, meters: m, seconds: t, weight: 70.0, ..Seen::default() });
        }
        let w = r.walk.clone().unwrap();
        assert_eq!((w.run_seconds, w.run_meters.round(), w.run_from), (120, 300.0, 10_300));
        assert!(w.meters / w.seconds as f64 * 3.6 < RUN, "por la media, sería andar");

        let db = crate::db::test_db();
        let all = |db: &Connection| activity::between(db, 1, 0, i64::MAX).unwrap();
        record(&db, 1, &w, true).unwrap();
        let l = all(&db);
        assert!(l.iter().all(|a| a.route.is_some()), "por defecto cuenta en la ruta elegida");
        let got: Vec<_> = l.iter().map(|a| (a.kind.as_str(), a.seconds, a.meters.unwrap().round())).collect();
        assert_eq!(got, [("walk", 360, 360.0), ("run", 120, 300.0)]);
        let h = activity::history(&db, 1).unwrap();
        assert_eq!((h[0].part_of, h[1].part_of), (Some(h[1].id), None), "lo corrido sabe de qué rato es");
        // Corregir el total corrige las dos partes; «no era yo» quita las dos.
        answer(&db, 1, w.start, true, Some((960, 1320.0))).unwrap();
        let got: Vec<_> = all(&db).iter().map(|a| (a.kind.clone(), a.seconds, a.meters.unwrap().round())).collect();
        assert_eq!(got, [("walk".into(), 720, 720.0), ("run".into(), 240, 600.0)]);
        record(&db, 1, &Walk { start: 50_000, ..w.clone() }, true).unwrap();
        answer(&db, 1, 50_000, false, None).unwrap();
        assert_eq!(all(&db).len(), 2);
        // Con «Ninguna», va al historial sin avanzar ninguna ruta.
        set_on_a_route(&db, false).unwrap();
        record(&db, 1, &Walk { start: 90_000, ..w.clone() }, true).unwrap();
        let nuevos: Vec<_> = all(&db).into_iter().filter(|a| a.ts >= 90_000).collect();
        assert!(!nuevos.is_empty() && nuevos.iter().all(|a| a.route.is_none()), "{nuevos:?}");
        set_on_a_route(&db, true).unwrap();
        assert!(on_a_route(&db));

        // Un ratito corriendo no se aparta, y todo corrido es correr.
        assert_eq!(split(&Walk { seconds: 600, run_seconds: 40, ..Walk::default() }), ("walk".into(), None));
        assert_eq!(split(&Walk { seconds: 600, run_seconds: 570, ..Walk::default() }), ("run".into(), None));
    }
}
