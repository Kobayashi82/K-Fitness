//! Los botones de «Picoteo y café»: lo que se toma sin pensar, apuntado de un toque. Se cambian en Ajustes → Comida.

use anyhow::{Result, anyhow};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{menu, settings};

const KEY: &str = "snacks";
const MAX: usize = 20;

/// Un botón. De la tabla de alimentos (`food`, con sus gramos o mililitros) o, si no está, con las calorías a mano.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snack {
    pub name: String,
    pub food: Option<String>,
    /// Gramos (o mililitros) de la tabla; 0 si va con las calorías a mano.
    pub grams: f64,
    /// Cómo se dice la cantidad: «30 g», «100 ml», «2 tortitas».
    pub qty: String,
    /// Solo si no es de la tabla.
    pub kcal: Option<f64>,
}

fn of(name: &str, food: &str, grams: f64, qty: &str) -> Snack {
    Snack { name: name.into(), food: Some(food.into()), grams, qty: qty.into(), kcal: None }
}

/// Los de siempre, hasta que se cambien.
fn defaults() -> Vec<Snack> {
    vec![
        // Tres cuartos de taza de leche: lo mismo que cuenta la IA para un café con leche.
        of("Café con leche entera", "leche_entera", 150.0, "150 ml"),
        of("Puñado de pipas", "pipas", 30.0, "30 g"),
        of("Puñado de pistachos", "pistachos", 30.0, "30 g"),
        of("Puñado de almendras", "almendras", 25.0, "25 g"),
        of("Puñado de nueces", "nueces", 25.0, "25 g"),
    ]
}

pub fn load(db: &Connection) -> Vec<Snack> {
    settings::text(db, KEY).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(defaults)
}

pub fn save(db: &Connection, list: &[Snack]) -> Result<()> {
    if list.len() > MAX {
        return Err(anyhow!("como mucho {MAX} botones"));
    }
    let foods = menu::foods();
    let mut clean = Vec::new();
    for s in list {
        let name: String = s.name.trim().chars().take(40).collect();
        if name.is_empty() {
            return Err(anyhow!("falta el nombre de un botón"));
        }
        let qty: String = s.qty.trim().chars().take(30).collect();
        match &s.food {
            Some(f) => {
                if !foods.iter().any(|x| &x.id == f) {
                    return Err(anyhow!("«{name}»: ese alimento no está en la tabla"));
                }
                if !(1.0..=2000.0).contains(&s.grams) {
                    return Err(anyhow!("«{name}»: la cantidad tiene que estar entre 1 y 2000"));
                }
                clean.push(Snack { name, food: Some(f.clone()), grams: s.grams.round(), qty, kcal: None });
            }
            None => {
                let kcal = s.kcal.filter(|k| (0.0..=3000.0).contains(k)).ok_or_else(|| anyhow!("«{name}»: faltan las calorías (de 0 a 3000)"))?;
                clean.push(Snack { name, food: None, grams: 0.0, qty, kcal: Some(kcal.round()) });
            }
        }
    }
    settings::set_text(db, KEY, &serde_json::to_string(&clean)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_then_saved() {
        let db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        assert_eq!(load(&db).len(), 5);
        let mine = vec![
            Snack { name: " Mandarina ".into(), food: Some("mandarina".into()), grams: 80.4, qty: "1 mandarina".into(), kcal: None },
            Snack { name: "Galleta María".into(), food: None, grams: 0.0, qty: "2 galletas".into(), kcal: Some(44.6) },
        ];
        save(&db, &mine).unwrap();
        let l = load(&db);
        assert_eq!((l[0].name.as_str(), l[0].grams, l[1].kcal), ("Mandarina", 80.0, Some(45.0)));
        save(&db, &[]).unwrap();
        assert!(load(&db).is_empty(), "sin ninguno, no vuelven los de siempre");
    }

    #[test]
    fn rejects_bad_ones() {
        let db = crate::db::open(std::path::Path::new(":memory:")).unwrap();
        let bad = |s: Snack| save(&db, &[s]).is_err();
        assert!(bad(Snack { name: "x".into(), food: Some("no_existe".into()), grams: 10.0, qty: String::new(), kcal: None }));
        assert!(bad(Snack { name: "x".into(), food: Some("pipas".into()), grams: 0.0, qty: String::new(), kcal: None }));
        assert!(bad(Snack { name: "x".into(), food: None, grams: 0.0, qty: String::new(), kcal: None }));
        assert!(bad(Snack { name: " ".into(), food: None, grams: 0.0, qty: String::new(), kcal: Some(10.0) }));
    }
}
