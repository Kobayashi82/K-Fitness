//! Base de datos (SQLite): perfiles y pesadas.
//!
//! De cada pesada se guarda lo que midió la báscula (peso e impedancias) y una copia de los datos de la
//! persona en ese momento (altura, edad, sexo), así el historial no cambia si luego se edita el perfil.
//! La composición corporal se calcula al leer, con `body::compose`.

use anyhow::{Result, anyhow};
use chrono::{Datelike, Local, NaiveDate, TimeZone};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{body::{Composition, Measurement, Profile, Sex, compose}, settings};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub sex: Sex,
    /// AAAA-MM-DD
    pub birth_date: String,
    pub height_cm: f64,
    pub color: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInput {
    pub id: Option<i64>,
    pub name: String,
    pub sex: Sex,
    pub birth_date: String,
    pub height_cm: f64,
    pub color: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasurementView {
    pub id: i64,
    pub timestamp: i64,
    pub weight: f64,
    pub r50: i32,
    pub r500: i32,
    pub user_id: Option<i64>,
    /// `live` (medida con la app abierta) o `stored` (guardada en la báscula).
    pub source: String,
    /// Solo si está asignada a alguien.
    pub composition: Option<Composition>,
}

pub fn open(path: &std::path::Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            sex TEXT NOT NULL,
            birth_date TEXT NOT NULL,
            height_cm REAL NOT NULL,
            color TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS measurements (
            id INTEGER PRIMARY KEY,
            ts INTEGER NOT NULL,
            weight REAL NOT NULL,
            r50 INTEGER NOT NULL,
            r500 INTEGER NOT NULL,
            source TEXT NOT NULL,
            user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
            height_cm REAL,
            age INTEGER,
            sex TEXT
         );
         CREATE INDEX IF NOT EXISTS measurements_ts ON measurements(ts);",
    )?;
    db.execute_batch(crate::activity::SCHEMA)?;
    db.execute_batch(crate::sitting::SCHEMA)?;
    db.execute_batch(crate::pressure::SCHEMA)?;
    db.execute_batch(crate::waist::SCHEMA)?;
    db.execute_batch(crate::settings::SCHEMA)?;
    db.execute_batch(crate::menu::SCHEMA)?;
    db.execute_batch(crate::injury::SCHEMA)?;
    db.execute_batch(crate::train::SCHEMA)?;
    db.execute_batch(crate::agenda::SCHEMA)?;
    db.execute_batch(crate::trip::SCHEMA)?;
    db.execute_batch(crate::rewards::SCHEMA)?;
    db.execute_batch(crate::stretch::SCHEMA)?;
    // Columnas añadidas después: las bases de datos anteriores no las tienen.
    if !db.prepare("SELECT 1 FROM pragma_table_info('activities') WHERE name='route'")?.exists([])? {
        db.execute("ALTER TABLE activities ADD COLUMN route TEXT", [])?;
    }
    if !db.prepare("SELECT 1 FROM pragma_table_info('rewards') WHERE name='reserved'")?.exists([])? {
        db.execute("ALTER TABLE rewards ADD COLUMN reserved TEXT", [])?;
    }
    if !db.prepare("SELECT 1 FROM pragma_table_info('activities') WHERE name='played'")?.exists([])? {
        db.execute("ALTER TABLE activities ADD COLUMN played REAL NOT NULL DEFAULT 0", [])?;
    }
    // De lo corrido, el paseo (id) del mismo rato en la cinta.
    if !db.prepare("SELECT 1 FROM pragma_table_info('activities') WHERE name='part_of'")?.exists([])? {
        db.execute("ALTER TABLE activities ADD COLUMN part_of INTEGER", [])?;
        // Los de antes: guardados seguidos y uno dentro del otro, solo pueden ser el mismo rato.
        db.execute(
            "UPDATE activities SET part_of = id - 1 WHERE kind = 'run' AND source = 'treadmill' AND EXISTS (SELECT 1 FROM activities w
             WHERE w.id = activities.id - 1 AND w.user_id = activities.user_id AND w.kind = 'walk' AND w.source = 'treadmill'
             AND activities.ts > w.ts AND activities.ts < w.ts + w.seconds)", [])?;
    }
    // La gráfica de cada rato en la cinta (JSON de [segundos, km/h, cuesta]), desde el 2026-12-21.
    if !db.prepare("SELECT 1 FROM pragma_table_info('activities') WHERE name='trace'")?.exists([])? {
        db.execute("ALTER TABLE activities ADD COLUMN trace TEXT", [])?;
    }
    // Al corregir lo corrido en un rato de cinta se pasaba a «caminar» si la media era baja (hasta el 2026-12-19).
    db.execute("UPDATE activities SET kind='run' WHERE part_of IS NOT NULL AND kind='walk' AND source='treadmill'", [])?;
    for (table, column, def) in crate::menu::LATER {
        if !db.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name='{column}'"))?.exists([])? {
            db.execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {def}"), [])?;
        }
    }
    crate::menu::load_mine(&db)?;
    Ok(db)
}

/// `bytes` al azar, en hexadecimal.
pub fn random_hex(db: &Connection, bytes: i64) -> Result<String> {
    Ok(db.query_row("SELECT lower(hex(randomblob(?1)))", [bytes], |r| r.get(0))?)
}

/// Copia una base de datos entera sin modificar la original, aunque esté en uso.
pub fn copy(from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    let src = Connection::open_with_flags(from, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    src.execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
    Ok(())
}

fn sex_str(s: Sex) -> &'static str {
    match s {
        Sex::Male => "male",
        Sex::Female => "female",
    }
}

fn parse_sex(s: &str) -> Sex {
    if s == "female" { Sex::Female } else { Sex::Male }
}

/// Edad cumplida en la fecha (local) de `ts`.
pub fn age_at(birth_date: &str, ts: i64) -> Result<i32> {
    let birth = NaiveDate::parse_from_str(birth_date, "%Y-%m-%d").map_err(|_| anyhow!("fecha de nacimiento no válida"))?;
    let day = Local.timestamp_opt(ts, 0).single().ok_or_else(|| anyhow!("fecha no válida"))?.date_naive();
    let mut age = day.year() - birth.year();
    if (day.month(), day.day()) < (birth.month(), birth.day()) {
        age -= 1;
    }
    Ok(age)
}

pub fn users(db: &Connection) -> Result<Vec<User>> {
    let mut st = db.prepare("SELECT id, name, sex, birth_date, height_cm, color FROM users ORDER BY name COLLATE NOCASE")?;
    let rows = st.query_map([], |r| {
        Ok(User {
            id: r.get(0)?,
            name: r.get(1)?,
            sex: parse_sex(&r.get::<_, String>(2)?),
            birth_date: r.get(3)?,
            height_cm: r.get(4)?,
            color: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn user(db: &Connection, id: i64) -> Result<User> {
    users(db)?.into_iter().find(|u| u.id == id).ok_or_else(|| anyhow!("ese perfil no existe"))
}

pub fn save_user(db: &Connection, u: &UserInput) -> Result<User> {
    let name = u.name.trim();
    if name.is_empty() {
        return Err(anyhow!("falta el nombre"));
    }
    if !(50.0..=250.0).contains(&u.height_cm) {
        return Err(anyhow!("la altura tiene que estar entre 50 y 250 cm"));
    }
    age_at(&u.birth_date, Local::now().timestamp())?;
    let id = match u.id {
        Some(id) => {
            db.execute(
                "UPDATE users SET name=?1, sex=?2, birth_date=?3, height_cm=?4, color=?5 WHERE id=?6",
                params![name, sex_str(u.sex), u.birth_date, u.height_cm, u.color, id],
            )?;
            id
        }
        None => {
            db.execute(
                "INSERT INTO users (name, sex, birth_date, height_cm, color) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![name, sex_str(u.sex), u.birth_date, u.height_cm, u.color],
            )?;
            db.last_insert_rowid()
        }
    };
    user(db, id)
}

/// Borra el perfil. Sus pesadas se quedan sin asignar (no se pierden).
pub fn delete_user(db: &Connection, id: i64) -> Result<()> {
    db.execute("UPDATE measurements SET user_id=NULL, height_cm=NULL, age=NULL, sex=NULL WHERE user_id=?1", [id])?;
    db.execute("DELETE FROM users WHERE id=?1", [id])?;
    Ok(())
}

pub fn measurements(db: &Connection) -> Result<Vec<MeasurementView>> {
    let mut st = db.prepare("SELECT id, ts, weight, r50, r500, source, user_id, height_cm, age, sex FROM measurements ORDER BY ts")?;
    let rows = st.query_map([], |r| {
        let (weight, r50, r500): (f64, i32, i32) = (r.get(2)?, r.get(3)?, r.get(4)?);
        let user_id: Option<i64> = r.get(6)?;
        let snapshot: (Option<f64>, Option<i32>, Option<String>) = (r.get(7)?, r.get(8)?, r.get(9)?);
        let composition = match (user_id, snapshot) {
            (Some(_), (Some(height_cm), Some(age), Some(sex))) => Some(compose(
                &Profile { height_cm, age, sex: parse_sex(&sex) },
                &Measurement { weight_kg: weight, r50, r500 },
            )),
            _ => None,
        };
        Ok(MeasurementView { id: r.get(0)?, timestamp: r.get(1)?, weight, r50, r500, user_id, source: r.get(5)?, composition })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Asigna (o quita, con `None`) una pesada a un perfil, guardando sus datos de ese momento.
pub fn assign(db: &Connection, id: i64, user_id: Option<i64>) -> Result<()> {
    match user_id {
        None => {
            db.execute("UPDATE measurements SET user_id=NULL, height_cm=NULL, age=NULL, sex=NULL WHERE id=?1", [id])?;
        }
        Some(uid) => {
            let u = user(db, uid)?;
            let ts: i64 = db.query_row("SELECT ts FROM measurements WHERE id=?1", [id], |r| r.get(0))?;
            let age = age_at(&u.birth_date, ts)?;
            db.execute(
                "UPDATE measurements SET user_id=?1, height_cm=?2, age=?3, sex=?4 WHERE id=?5",
                params![uid, u.height_cm, age, sex_str(u.sex), id],
            )?;
        }
    }
    Ok(())
}

/// Lo que pesaba en un momento: la última pesada anterior o, si no hay, la primera que haya.
pub fn weight_at(db: &Connection, user_id: i64, ts: i64) -> Result<Option<f64>> {
    Ok(db.query_row("SELECT weight FROM measurements WHERE user_id=?1 ORDER BY ts > ?2, ABS(ts - ?2) LIMIT 1", [user_id, ts], |r| r.get(0)).optional()?)
}

/// Último peso de una persona.
pub fn last_weight(db: &Connection, user_id: i64) -> Result<Option<f64>> {
    Ok(db.query_row("SELECT weight FROM measurements WHERE user_id=?1 ORDER BY ts DESC LIMIT 1", [user_id], |r| r.get(0)).optional()?)
}

/// Las últimas pesadas borradas (hora, peso y r50): la báscula las puede mandar otra vez como «guardadas».
const GONE: &str = "measurements-gone";

fn gone(db: &Connection) -> Vec<(i64, f64, i32)> {
    settings::text(db, GONE).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Apunta como ida la pesada tal como llegó, para que la báscula no la vuelva a traer al devolver las guardadas.
fn forget(db: &Connection, id: i64) -> Result<()> {
    let row = db.query_row("SELECT ts, weight, r50 FROM measurements WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    if let Some(row) = row {
        let mut l = gone(db);
        l.push(row);
        let from = l.len().saturating_sub(30);
        settings::set_text(db, GONE, &serde_json::to_string(&l[from..])?)?;
    }
    Ok(())
}

pub fn delete_measurement(db: &Connection, id: i64) -> Result<()> {
    forget(db, id)?;
    db.execute("DELETE FROM measurements WHERE id=?1", [id])?;
    Ok(())
}

/// Corregir el peso de una pesada. La grasa y lo demás salen otra vez del peso nuevo con la misma impedancia.
pub fn fix_measurement(db: &Connection, id: i64, weight: f64) -> Result<()> {
    if !(20.0..=300.0).contains(&weight) {
        return Err(anyhow::anyhow!("ese peso no parece correcto: va en kilos"));
    }
    forget(db, id)?;
    db.execute("UPDATE measurements SET weight=?2 WHERE id=?1", params![id, (weight * 100.0).round() / 100.0])?;
    Ok(())
}

/// Resultado de guardar una pesada nueva.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Added {
    pub id: i64,
    pub user_id: Option<i64>,
}

/// Guarda una pesada llegada de la báscula. `None` si ya estaba (la báscula devuelve como «guardadas»
/// pesadas que ya se recibieron en directo).
pub fn add_measurement(db: &Connection, ts: i64, weight: f64, r50: i32, r500: i32, source: &str) -> Result<Option<Added>> {
    let now = Local::now().timestamp();
    // Si el reloj de la báscula lo puso otra app con otra época, la hora puede salir absurda.
    let ts = if ts > now + 300 || ts < 1_577_836_800 { now } else { ts };

    let dup: Option<i64> = db
        .query_row(
            "SELECT id FROM measurements WHERE ABS(ts - ?1) <= 180 AND ABS(weight - ?2) < 0.06 AND r50 = ?3 LIMIT 1",
            params![ts, weight, r50],
            |r| r.get(0),
        )
        .optional()?;
    if dup.is_some() || (source == "stored" && gone(db).iter().any(|g| (g.0 - ts).abs() <= 180 && (g.1 - weight).abs() < 0.06 && g.2 == r50)) {
        return Ok(None);
    }

    db.execute(
        "INSERT INTO measurements (ts, weight, r50, r500, source) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![ts, weight, r50, r500, source],
    )?;
    let id = db.last_insert_rowid();
    let user_id = guess_user(db, ts, weight)?;
    if let Some(uid) = user_id {
        assign(db, id, Some(uid))?;
    }
    Ok(Some(Added { id, user_id }))
}

/// ¿De quién es esta pesada? Por cercanía al último peso de cada uno.
fn guess_user(db: &Connection, ts: i64, weight: f64) -> Result<Option<i64>> {
    let all = users(db)?;
    if all.len() == 1 {
        return Ok(Some(all[0].id));
    }
    let mut dists = Vec::new();
    for u in &all {
        let last: Option<f64> = db
            .query_row(
                "SELECT weight FROM measurements WHERE user_id=?1 AND ts <= ?2 ORDER BY ts DESC LIMIT 1",
                params![u.id, ts],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(w) = last {
            dists.push(((w - weight).abs(), u.id));
        }
    }
    dists.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(match dists.as_slice() {
        [(d, id)] if *d <= 3.0 => Some(*id),
        [(d1, id), (d2, _), ..] if *d1 <= 3.0 && d2 - d1 >= 1.5 => Some(*id),
        _ => None, // dudosa: la app pregunta
    })
}

/// Base de datos en memoria con un perfil, el 1.
#[cfg(test)]
pub(crate) fn test_db() -> Connection {
    let c = open(std::path::Path::new(":memory:")).unwrap();
    let u = UserInput { id: None, name: "A".into(), sex: Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() };
    assert_eq!(save_user(&c, &u).unwrap().id, 1);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        open(std::path::Path::new(":memory:")).unwrap()
    }

    fn add_user(db: &Connection, name: &str) -> User {
        save_user(db, &UserInput { id: None, name: name.into(), sex: Sex::Male, birth_date: "1982-06-15".into(), height_cm: 167.0, color: "#3ddc97".into() }).unwrap()
    }

    #[test]
    fn copies_without_touching_the_original() {
        let dir = std::env::temp_dir().join(format!("kfitness-copy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.db"), dir.join("b.db"));
        let db = open(&a).unwrap();
        add_user(&db, "A");
        copy(&a, &b).unwrap();
        let new = open(&b).unwrap();
        add_user(&new, "B");
        assert_eq!((users(&db).unwrap().len(), users(&new).unwrap().len()), (1, 2));
        drop((db, new));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn age() {
        let ts = Local.with_ymd_and_hms(2026, 6, 14, 12, 0, 0).unwrap().timestamp();
        assert_eq!(age_at("1982-06-15", ts).unwrap(), 43);
        let ts = Local.with_ymd_and_hms(2026, 6, 15, 12, 0, 0).unwrap().timestamp();
        assert_eq!(age_at("1982-06-15", ts).unwrap(), 44);
    }

    #[test]
    fn single_user_and_dedup() {
        let db = mem();
        let u = add_user(&db, "Kobayashi");
        let now = Local::now().timestamp();
        let a = add_measurement(&db, now, 63.4, 551, 508, "live").unwrap().unwrap();
        assert_eq!(a.user_id, Some(u.id));
        // La misma pesada devuelta luego como guardada: no se duplica.
        assert!(add_measurement(&db, now + 20, 63.4, 551, 508, "stored").unwrap().is_none());
        delete_measurement(&db, a.id).unwrap();
        assert!(add_measurement(&db, now + 20, 63.4, 551, 508, "stored").unwrap().is_none(), "borrada, no vuelve sola");
        // Corregida, tampoco vuelve la de antes; la grasa sale del peso nuevo.
        let b = add_measurement(&db, now + 600, 70.0, 551, 508, "live").unwrap().unwrap();
        fix_measurement(&db, b.id, 64.0).unwrap();
        assert!(add_measurement(&db, now + 620, 70.0, 551, 508, "stored").unwrap().is_none());
        assert!(fix_measurement(&db, b.id, 6.4).is_err());
        delete_measurement(&db, b.id).unwrap();
        add_measurement(&db, now, 63.4, 551, 508, "live").unwrap().unwrap();
        let m = measurements(&db).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].composition.unwrap().fat, 21.8);
    }

    #[test]
    fn guesses_by_weight() {
        let db = mem();
        let a = add_user(&db, "A");
        let b = add_user(&db, "B");
        let t = Local::now().timestamp() - 10_000;
        let m1 = add_measurement(&db, t, 63.0, 550, 500, "live").unwrap().unwrap();
        assert_eq!(m1.user_id, None); // nadie tiene historial todavía
        assign(&db, m1.id, Some(a.id)).unwrap();
        let m2 = add_measurement(&db, t + 100, 82.0, 480, 450, "live").unwrap().unwrap();
        assert_eq!(m2.user_id, None); // lejos de A, y B sin historial
        assign(&db, m2.id, Some(b.id)).unwrap();
        assert_eq!(add_measurement(&db, t + 5000, 63.8, 545, 500, "live").unwrap().unwrap().user_id, Some(a.id));
        assert_eq!(add_measurement(&db, t + 6000, 81.1, 470, 440, "live").unwrap().unwrap().user_id, Some(b.id));
    }
}
