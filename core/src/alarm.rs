//! Despertador y comienzo del día.
//!
//! La Raspberry solo enciende el PC. Aquí se decide qué hacer, una vez al día: despertar con música si no hay nadie
//! usándolo, o dar los buenos días sin ruido si ya está levantado. Un reinicio no vuelve a empezar el día.

use anyhow::{Result, anyhow};
use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use rusqlite::Connection;
use serde::{Deserialize, Deserializer, Serialize};

use crate::settings;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alarm {
    pub enabled: bool,
    /// Minutos desde medianoche.
    pub minute: i64,
    /// De lunes a domingo.
    pub days: [bool; 7],
    /// Día que se salta («mañana no»), AAAA-MM-DD.
    pub skip: Option<NaiveDate>,
    /// Volumen de Windows mientras suena, en %.
    pub volume: i64,
    /// Carpetas y canciones sueltas. Cada vez que suena se elige una al azar, todas con las mismas posibilidades.
    #[serde(default, deserialize_with = "lista")]
    pub music: Vec<String>,
}

/// Antes era una sola carpeta: se sigue leyendo.
fn lista<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Una {
        Una(String),
        Varias(Vec<String>),
    }
    let v = match Una::deserialize(d)? {
        Una::Una(s) => vec![s],
        Una::Varias(v) => v,
    };
    Ok(v.into_iter().filter(|s| !s.is_empty()).collect())
}

impl Default for Alarm {
    fn default() -> Self {
        Self { enabled: false, minute: 10 * 60, days: [true; 7], skip: None, volume: 35, music: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Despertar con música.
    Ring,
    /// Buenos días, sin ruido.
    Greet,
}

/// El día empieza a las 5: lo de antes es la noche anterior.
const DAY_START: i64 = 5 * 60;
/// Si el PC se enciende más tarde que esto, ya no se despierta a nadie.
const LATE: i64 = 30;

impl Alarm {
    fn rings_on(&self, day: NaiveDate) -> bool {
        self.enabled && self.days[day.weekday().num_days_from_monday() as usize] && self.skip != Some(day)
    }

    /// Qué toca hacer ahora. `started`: último día ya empezado. `pc`: cómo se está usando el PC.
    pub fn action(&self, now: NaiveDateTime, started: Option<NaiveDate>, pc: Pc) -> Option<Action> {
        let minute = (now.hour() * 60 + now.minute()) as i64;
        if minute < DAY_START || started == Some(now.date()) {
            return None;
        }
        let idle = pc.idle.unwrap_or(i64::MAX);
        let active = idle < ACTIVE;
        // Ha dormido, o acaba de encender el PC: si lo usa, es que se ha levantado. Si sigue despierto de la noche, no.
        let up = active && (pc.slept || pc.fresh);
        if self.rings_on(now.date()) {
            if minute < self.minute {
                // Recién encendido sin tocar nada poco antes de la hora: es la Raspberry, y suena en cuanto arranca (su
                // decisión, 2026-12-17: no esperar a la hora en punto).
                // Antes de eso lo ha encendido él a mano: buenos días ya, sin esperar a que mueva el ratón (2026-12-18).
                if pc.fresh && pc.idle.is_none() {
                    return Some(if minute >= self.minute - EARLY { Action::Ring } else { Action::Greet });
                }
                // Levantado poco antes de la hora: ya no suena, y buenos días.
                return (up && minute >= self.minute - BEFORE).then_some(Action::Greet);
            }
            if minute < self.minute + LATE {
                // Si ha usado el PC en la última media hora, está despierto: no suena.
                return if idle >= BEFORE * 60 { Some(Action::Ring) } else { up.then_some(Action::Greet) };
            }
        }
        (up || (pc.fresh && pc.idle.is_none())).then_some(Action::Greet)
    }
}

/// Cómo se está usando el PC.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pc {
    /// Segundos sin tocar nada; `None` si no se ha tocado desde que arrancó el programa.
    pub idle: Option<i64>,
    /// Se acaba de encender.
    pub fresh: bool,
    /// Hoy (desde las 5:00) ha pasado 3 horas o más sin tocarlo: ha dormido.
    pub slept: bool,
}

/// Usarlo hace menos de esto es estar delante, en segundos.
const ACTIVE: i64 = 10 * 60;
/// Encendido sin tocar nada en estos minutos antes de la hora, suena ya. La Raspberry lo enciende 4 minutos antes.
const EARLY: i64 = 10;
/// Usado en estos minutos antes de la hora, el despertador ya no suena.
const BEFORE: i64 = 30;
/// Tanto rato sin tocar el PC es haber dormido, en segundos.
pub const SLEEP: i64 = 3 * 3600;

pub fn load(db: &Connection) -> Alarm {
    settings::text(db, "alarm").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(db: &Connection, a: &Alarm) -> Result<()> {
    let mut a = a.clone();
    let mut vistas = std::collections::HashSet::new();
    a.music = a.music.iter().map(|m| m.trim().trim_matches('"').trim().to_string()).filter(|m| !m.is_empty() && vistas.insert(m.to_lowercase().replace('/', "\\").trim_end_matches('\\').to_string())).collect();
    let a = &a;
    if !(DAY_START..24 * 60).contains(&a.minute) {
        return Err(anyhow!("la hora tiene que estar entre las 5:00 y las 23:59"));
    }
    if !(5..=100).contains(&a.volume) {
        return Err(anyhow!("el volumen tiene que estar entre 5 y 100"));
    }
    settings::set_text(db, "alarm", &serde_json::to_string(a)?)
}

pub fn started(db: &Connection) -> Option<NaiveDate> {
    settings::text(db, "day_started")?.parse().ok()
}

pub fn start_day(db: &Connection, day: NaiveDate) -> Result<()> {
    settings::set_text(db, "day_started", &day.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2027, 3, d).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    fn on() -> Alarm {
        Alarm { enabled: true, ..Alarm::default() }
    }

    /// `active`: lo está usando, tras haber dormido. Si no, lleva horas sin tocarlo (o no lo ha tocado desde que se encendió).
    fn pc(active: bool, fresh: bool) -> Pc {
        Pc { idle: if active { Some(60) } else if fresh { None } else { Some(4 * 3600) }, fresh, slept: true }
    }

    #[test]
    fn wakes_once() {
        let a = on();
        // Encendido por la Raspberry a las 9:57, o encendido desde ayer: suena a su hora.
        assert_eq!(a.action(at(1, 9, 58), None, pc(false, false)), None);
        assert_eq!(a.action(at(1, 10, 0), None, pc(false, false)), Some(Action::Ring));
        // Reinicio: el día ya ha empezado.
        assert_eq!(a.action(at(1, 10, 5), Some(at(1, 0, 0).date()), pc(false, false)), None);
        assert_eq!(a.action(at(2, 10, 0), Some(at(1, 0, 0).date()), pc(false, false)), Some(Action::Ring));
    }

    #[test]
    fn no_noise_if_already_up() {
        let a = on();
        assert_eq!(a.action(at(1, 9, 20), None, pc(true, false)), None, "muy pronto: puede volver a dormirse");
        // Usándolo en la media hora de antes: ya está levantado, no suena.
        assert_eq!(a.action(at(1, 9, 40), None, pc(true, false)), Some(Action::Greet));
        assert_eq!(a.action(at(1, 10, 0), None, pc(true, false)), Some(Action::Greet));
        assert_eq!(a.action(at(1, 10, 0), None, Pc { idle: Some(20 * 60), ..pc(true, false) }), None, "lo usó hace 20 minutos: no suena");
        assert_eq!(a.action(at(1, 10, 0), None, Pc { idle: Some(40 * 60), ..pc(true, false) }), Some(Action::Ring));
        // Encendido a mano a mediodía: ni suena ni saluda hasta que haya alguien.
        assert_eq!(a.action(at(1, 12, 56), None, pc(false, false)), None);
        assert_eq!(a.action(at(1, 12, 57), None, pc(true, false)), Some(Action::Greet));
        // Recién encendido a mano, sin despertador ese día o pasada su hora: saluda ya, sin esperar a que se toque nada.
        assert_eq!(a.action(at(1, 12, 56), None, pc(false, true)), Some(Action::Greet));
        assert_eq!(Alarm::default().action(at(1, 8, 0), None, pc(false, true)), Some(Action::Greet));
        // La Raspberry lo enciende antes de la hora: suena en cuanto arranca.
        assert_eq!(a.action(at(1, 9, 57), None, pc(false, true)), Some(Action::Ring));
        // Encendido a mano antes de eso: buenos días ya, sin tocar nada.
        assert_eq!(a.action(at(1, 9, 36), None, pc(false, true)), Some(Action::Greet));
        assert_eq!(a.action(at(1, 7, 0), None, pc(false, true)), Some(Action::Greet));
        assert_eq!(a.action(at(1, 10, 0), None, pc(false, true)), Some(Action::Ring));
        assert_eq!(a.action(at(1, 3, 0), None, pc(false, true)), None, "de madrugada no empieza el día");
    }

    #[test]
    fn up_all_night() {
        // Con el PC encendido y usándolo toda la noche: ni suena ni da los buenos días hasta que duerma.
        let awake = Pc { idle: Some(60), fresh: false, slept: false };
        assert_eq!(on().action(at(1, 5, 0), None, awake), None);
        assert_eq!(on().action(at(1, 10, 0), None, awake), None);
        assert_eq!(Alarm::default().action(at(1, 7, 0), None, awake), None);
        assert_eq!(Alarm::default().action(at(1, 14, 0), None, Pc { slept: true, ..awake }), Some(Action::Greet));
    }

    #[test]
    fn nights_days_off_and_skips() {
        let mut a = on();
        assert_eq!(a.action(at(1, 3, 0), None, pc(true, false)), None, "de madrugada sigue siendo ayer");
        a.skip = Some(at(1, 0, 0).date());
        assert_eq!(a.action(at(1, 10, 0), None, pc(false, false)), None);
        assert_eq!(a.action(at(1, 9, 0), None, pc(true, false)), Some(Action::Greet));
        assert_eq!(a.action(at(2, 10, 0), None, pc(false, false)), Some(Action::Ring));
        a.days[1] = false;
        assert_eq!(a.action(at(2, 10, 0), None, pc(false, false)), None, "martes libre");
        assert_eq!(Alarm::default().action(at(1, 10, 0), None, pc(false, false)), None);
    }

    #[test]
    fn saves() {
        let db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        assert_eq!(load(&db), Alarm::default());
        let a = Alarm { minute: 570, skip: Some(at(5, 0, 0).date()), ..on() };
        save(&db, &a).unwrap();
        assert_eq!(load(&db), a);
        assert!(save(&db, &Alarm { minute: 60, ..a.clone() }).is_err());
        start_day(&db, at(1, 0, 0).date()).unwrap();
        assert_eq!(started(&db), Some(at(1, 0, 0).date()));
    }

    #[test]
    fn music_list() {
        let db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        // Como se guardaba antes: una sola carpeta, o ninguna.
        settings::set_text(&db, "alarm", r#"{"enabled":true,"minute":600,"days":[true,true,true,true,true,true,true],"skip":null,"volume":35,"music":"D:\\Música"}"#).unwrap();
        assert_eq!(load(&db).music, ["D:\\Música"]);
        settings::set_text(&db, "alarm", r#"{"enabled":true,"minute":600,"days":[true,true,true,true,true,true,true],"skip":null,"volume":35,"music":""}"#).unwrap();
        assert!(load(&db).music.is_empty());
        let a = Alarm { music: vec![" \"D:\\Música\" ".into(), "".into(), "D:/música/".into(), "E:\\una.mp3".into()], ..on() };
        save(&db, &a).unwrap();
        assert_eq!(load(&db).music, ["D:\\Música", "E:\\una.mp3"]);
    }
}
