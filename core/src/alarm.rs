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

    /// `started`: último día ya empezado. `active`: hay alguien usando el PC, no solo encendido. `fresh`: el PC se acaba
    /// de encender; si no lo ha encendido la Raspberry para el despertador, es que hay alguien, y se saluda ya.
    pub fn action(&self, now: NaiveDateTime, started: Option<NaiveDate>, active: bool, fresh: bool) -> Option<Action> {
        let minute = (now.hour() * 60 + now.minute()) as i64;
        if minute < DAY_START || started == Some(now.date()) {
            return None;
        }
        if self.rings_on(now.date()) {
            if minute < self.minute {
                return None;
            }
            if !active && minute < self.minute + LATE {
                return Some(Action::Ring);
            }
        }
        (active || fresh).then_some(Action::Greet)
    }
}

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

    #[test]
    fn wakes_once() {
        let a = on();
        // Encendido por la Raspberry a las 9:57, o encendido desde ayer: suena a su hora.
        assert_eq!(a.action(at(1, 9, 58), None, false, false), None);
        assert_eq!(a.action(at(1, 10, 0), None, false, false), Some(Action::Ring));
        // Reinicio: el día ya ha empezado.
        assert_eq!(a.action(at(1, 10, 5), Some(at(1, 0, 0).date()), false, false), None);
        assert_eq!(a.action(at(2, 10, 0), Some(at(1, 0, 0).date()), false, false), Some(Action::Ring));
    }

    #[test]
    fn no_noise_if_already_up() {
        let a = on();
        assert_eq!(a.action(at(1, 9, 40), None, true, false), None);
        assert_eq!(a.action(at(1, 10, 0), None, true, false), Some(Action::Greet));
        // Encendido a mano a mediodía: ni suena ni saluda hasta que haya alguien.
        assert_eq!(a.action(at(1, 12, 56), None, false, false), None);
        assert_eq!(a.action(at(1, 12, 57), None, true, false), Some(Action::Greet));
        // Recién encendido a mano, sin despertador ese día o pasada su hora: saluda ya, sin esperar a que se toque nada.
        assert_eq!(a.action(at(1, 12, 56), None, false, true), Some(Action::Greet));
        assert_eq!(Alarm::default().action(at(1, 8, 0), None, false, true), Some(Action::Greet));
        // La Raspberry lo enciende antes de la hora: espera a sonar.
        assert_eq!(a.action(at(1, 9, 57), None, false, true), None);
        assert_eq!(a.action(at(1, 10, 0), None, false, true), Some(Action::Ring));
        assert_eq!(a.action(at(1, 3, 0), None, false, true), None, "de madrugada no empieza el día");
    }

    #[test]
    fn nights_days_off_and_skips() {
        let mut a = on();
        assert_eq!(a.action(at(1, 3, 0), None, true, false), None, "de madrugada sigue siendo ayer");
        a.skip = Some(at(1, 0, 0).date());
        assert_eq!(a.action(at(1, 10, 0), None, false, false), None);
        assert_eq!(a.action(at(1, 9, 0), None, true, false), Some(Action::Greet));
        assert_eq!(a.action(at(2, 10, 0), None, false, false), Some(Action::Ring));
        a.days[1] = false;
        assert_eq!(a.action(at(2, 10, 0), None, false, false), None, "martes libre");
        assert_eq!(Alarm::default().action(at(1, 10, 0), None, false, false), None);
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
