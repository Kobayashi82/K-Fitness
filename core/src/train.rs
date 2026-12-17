//! Catálogo de ejercicios y sesiones hechas a medida.

use std::sync::LazyLock;

use anyhow::{Result, anyhow};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS sessions (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        items TEXT NOT NULL
    );";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Exercise {
    pub id: String,
    pub name: String,
    pub area: String,
    /// `reps` o `seconds`.
    pub unit: String,
    pub sets: i32,
    pub amount: i32,
    /// De 1 (fácil) a 3.
    pub level: i32,
    /// En el suelo: al acabar hay que incorporarse despacio.
    pub floor: bool,
    /// De cardio; los demás son de fuerza.
    #[serde(default)]
    pub cardio: bool,
    /// Lo que hace falta, si hace falta algo.
    pub gear: Option<String>,
    pub tips: Vec<String>,
}

static BOOK: LazyLock<Vec<Exercise>> =
    LazyLock::new(|| serde_json::from_str(include_str!("ejercicios.json")).expect("ejercicios.json no es válido"));

pub fn exercises() -> &'static [Exercise] {
    &BOOK
}

pub fn exercise(id: &str) -> Option<&'static Exercise> {
    BOOK.iter().find(|e| e.id == id)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub exercise: String,
    pub sets: i32,
    /// Repeticiones o segundos, según el ejercicio.
    pub amount: i32,
    /// Descanso entre series, en segundos.
    pub rest: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub id: Option<i64>,
    pub name: String,
    pub items: Vec<Item>,
}

pub fn save(db: &Connection, user: i64, s: &Session) -> Result<i64> {
    let name = s.name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(anyhow!("ponle un nombre, de 60 letras como mucho"));
    }
    if s.items.is_empty() || s.items.len() > 30 {
        return Err(anyhow!("una sesión lleva entre 1 y 30 ejercicios"));
    }
    for i in &s.items {
        if exercise(&i.exercise).is_none() {
            return Err(anyhow!("no conozco el ejercicio «{}»", i.exercise));
        }
        if !(1..=10).contains(&i.sets) || !(1..=600).contains(&i.amount) || !(0..=600).contains(&i.rest) {
            return Err(anyhow!("revisa las series, las repeticiones y los descansos"));
        }
    }
    let items = serde_json::to_string(&s.items)?;
    match s.id {
        Some(id) => {
            if db.execute("UPDATE sessions SET name=?1, items=?2 WHERE id=?3 AND user_id=?4", params![name, items, id, user])? == 0 {
                return Err(anyhow!("esa sesión ya no existe"));
            }
            Ok(id)
        }
        None => {
            db.execute("INSERT INTO sessions (user_id, name, items) VALUES (?1, ?2, ?3)", params![user, name, items])?;
            Ok(db.last_insert_rowid())
        }
    }
}

pub fn delete(db: &Connection, user: i64, id: i64) -> Result<()> {
    db.execute("DELETE FROM sessions WHERE id=?1 AND user_id=?2", params![id, user])?;
    Ok(())
}

pub fn sessions(db: &Connection, user: i64) -> Result<Vec<Session>> {
    let mut st = db.prepare("SELECT id, name, items FROM sessions WHERE user_id=?1 ORDER BY name COLLATE NOCASE")?;
    let rows = st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)))?;
    rows.map(|r| {
        let (id, name, items) = r?;
        Ok(Session { id: Some(id), name, items: serde_json::from_str(&items)? })
    })
    .collect()
}


/// El orden de una sesión: primero los de pie y luego los de suelo, para no subir y bajar; y sin dos seguidos de la
/// misma zona si se puede, para que descanse mientras se hace otra. La misma regla que el botón «Ordenar» (ui/src/orden.ts).
pub fn order(items: Vec<Item>) -> Vec<Item> {
    let info = |i: &Item| exercise(&i.exercise).map(|e| (e.floor, e.area.clone())).unwrap_or_default();
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    let mut prev: Option<String> = None;
    for floor in [false, true] {
        let mut left: Vec<Item> = items.iter().filter(|i| info(i).0 == floor).cloned().collect();
        while !left.is_empty() {
            let count = |a: &str| left.iter().filter(|i| info(i).1 == a).count();
            // De las zonas distintas a la anterior, la que más quedan (para no acabar con varias juntas); a igualdad, la primera.
            let k = (0..left.len())
                .filter(|&k| prev.as_deref() != Some(info(&left[k]).1.as_str()))
                .max_by_key(|&k| (count(&info(&left[k]).1), std::cmp::Reverse(k)))
                .unwrap_or(0);
            let i = left.remove(k);
            prev = Some(info(&i).1);
            out.push(i);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn order_alternates_areas() {
        let it = |id: &str| Item { exercise: id.into(), sets: 2, amount: 10, rest: 60 };
        let ids = |l: Vec<Item>| l.into_iter().map(|i| i.exercise).collect::<Vec<_>>();
        // Tres de piernas, uno de brazos y dos de suelo, de cualquier manera.
        let l = vec![it("plancha"), it("sentadilla"), it("zancada"), it("puente"), it("talones"), it("fondos")];
        assert_eq!(ids(order(l)), ["sentadilla", "fondos", "zancada", "talones", "plancha", "puente"]);
        // Si solo quedan de una zona, van juntos; y ya ordenada, se queda igual.
        let l = vec![it("sentadilla"), it("fondos"), it("zancada"), it("puente")];
        assert_eq!(ids(order(l.clone())), ids(l));
    }

    #[test]
    fn book_is_valid() {
        let mut ids: Vec<_> = exercises().iter().map(|e| &e.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), exercises().len());
        for e in exercises() {
            assert!(["reps", "seconds"].contains(&e.unit.as_str()) && (1..=3).contains(&e.level) && e.tips.len() == 3, "{}", e.id);
        }
    }

    #[test]
    fn sessions_round_trip() {
        let c = db::test_db();
        let item = Item { exercise: "sentadilla".into(), sets: 3, amount: 12, rest: 60 };
        let mut s = Session { id: None, name: " Corta ".into(), items: vec![item.clone()] };
        let id = save(&c, 1, &s).unwrap();
        s = Session { id: Some(id), name: "Larga".into(), items: vec![item.clone(), Item { exercise: "plancha".into(), ..item.clone() }] };
        save(&c, 1, &s).unwrap();
        assert_eq!(sessions(&c, 1).unwrap(), vec![s.clone()]);
        assert!(save(&c, 1, &Session { items: vec![Item { exercise: "volar".into(), ..item.clone() }], ..s.clone() }).is_err());
        assert!(save(&c, 1, &Session { items: vec![Item { sets: 0, ..item }], ..s.clone() }).is_err());
        assert!(save(&c, 1, &Session { id: Some(99), ..s }).is_err());
        delete(&c, 1, id).unwrap();
        assert!(sessions(&c, 1).unwrap().is_empty());
    }
}
