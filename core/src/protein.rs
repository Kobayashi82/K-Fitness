//! Cerrar el día: la proteína que lleva, la que traerán las comidas que quedan, la que faltaría y con qué completarla.
//!
//! La proteína ayuda a no perder músculo mientras se baja de peso y quita hambre. Las ideas son raciones normales de
//! cosas que no hay que cocinar, primero lo que hay en casa y nunca lo que no le gusta.

use anyhow::Result;
use chrono::NaiveDateTime;
use rusqlite::Connection;
use serde::Serialize;

use crate::{agenda, menu};

/// (alimento, cómo se dice la ración, gramos).
const IDEAS: [(&str, &str, f64); 9] = [
    ("skyr", "Un skyr (150 g)", 150.0),
    ("atun", "Una lata de atún al natural", 56.0),
    ("huevo", "Dos huevos cocidos", 110.0),
    ("queso_fresco", "Dos lonchas de queso fresco (60 g)", 60.0),
    ("jamon_serrano", "Tres lonchas de jamón serrano (30 g)", 30.0),
    ("queso_curado", "30 g de queso curado", 30.0),
    ("mozzarella", "Media bola de mozzarella", 62.0),
    ("lentejas", "Medio bote de lentejas", 200.0),
    ("leche_entera", "Un vaso de leche (250 ml)", 250.0),
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Idea {
    pub text: String,
    pub protein: f64,
    pub kcal: f64,
    /// Lo hay en casa.
    pub home: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub target: f64,
    /// Lo comido hoy que se sabe.
    pub eaten: f64,
    /// Cosas apuntadas sin proteína conocida.
    pub unknown: usize,
    /// Lo que traerán las comidas del menú que quedan hoy, y cuáles son.
    pub pending: f64,
    pub pending_meals: Vec<String>,
    /// Lo que faltaría aun comiendo lo que queda.
    pub left: f64,
    pub ideas: Vec<Idea>,
    /// La fibra: lo comido que se sabe, lo que traerá lo que queda y la de referencia.
    pub fiber: f64,
    pub fiber_pending: f64,
    pub fiber_target: f64,
}

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0 + 0.0
}

pub fn day(db: &Connection, user: i64, now: NaiveDateTime, target: f64, kcal: f64) -> Result<Day> {
    let today = crate::walk::day_of(now);
    let eaten = agenda::eaten(db, user, today)?;
    let got: f64 = eaten.iter().filter_map(|e| e.protein).sum();
    let fiber: f64 = eaten.iter().filter_map(|e| e.fiber).sum();
    let unknown = eaten.iter().filter(|e| e.protein.is_none()).count();
    let (mut pending, mut fiber_pending) = (0.0, 0.0);
    let mut pending_meals = Vec::new();
    for m in menu::week(db, user, menu::monday(today), kcal)?.into_iter().filter(|m| m.day == today.to_string()) {
        let done = eaten.iter().any(|e| e.meal == m.recipe.comida);
        if !m.skipped && !done && !menu::passed(&m.day, &m.recipe.comida, now) {
            // Si en lugar de la receta va otra cosa, lo de esa otra cosa (lo que se sepa).
            let (p, f) = m.custom.as_ref().map_or((m.protein as f64, m.fiber as f64), |c| (c.protein.unwrap_or(0.0), c.fiber.unwrap_or(0.0)));
            pending += p;
            fiber_pending += f;
            pending_meals.push(m.recipe.comida.clone());
        }
    }
    let left = (target - got - pending).max(0.0);
    let dislikes = menu::dislikes(db, user)?;
    let home: Vec<String> = menu::stock(db, today)?.into_iter().map(|s| s.key).collect();
    let foods = menu::foods();
    let mut ideas: Vec<Idea> = IDEAS
        .iter()
        .filter(|(id, _, _)| !dislikes.ingredients.iter().any(|d| d == id))
        .filter_map(|(id, text, g)| {
            let f = foods.iter().find(|f| f.id == *id)?;
            Some(Idea { text: (*text).into(), protein: r1(f.protein * g / 100.0), kcal: (f.kcal * g / 100.0).round(), home: home.contains(&format!("i:{id}")) })
        })
        .collect();
    // Primero lo que hay en casa; luego, lo que más proteína da por caloría.
    ideas.sort_by(|a, b| b.home.cmp(&a.home).then((b.protein / b.kcal).total_cmp(&(a.protein / a.kcal))));
    ideas.truncate(3);
    Ok(Day { target: target.round(), eaten: r1(got), unknown, pending: r1(pending), pending_meals, left: r1(left), ideas, fiber: r1(fiber), fiber_pending: r1(fiber_pending), fiber_target: menu::FIBER })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn counts_what_is_known_and_what_is_coming() {
        let c = crate::db::test_db();
        let now = NaiveDate::from_ymd_opt(2027, 3, 3).unwrap().and_hms_opt(18, 0, 0).unwrap();
        let ts = now.and_local_timezone(chrono::Local).unwrap().timestamp();
        agenda::eat(&c, 1, ts - 3600, "comida", "Lentejas", agenda::Amounts { kcal: Some(500), protein: Some(25.0), fiber: Some(9.0), ..Default::default() }, false).unwrap();
        agenda::eat(&c, 1, ts - 600, "picoteo", "Galletas", agenda::Amounts::kcal(Some(200), None), false).unwrap();
        menu::dislike(&c, 1, "ingredient", "atun", true, now.date()).unwrap();
        let d = day(&c, 1, now, 90.0, 1800.0).unwrap();
        assert_eq!((d.eaten, d.unknown, d.fiber), (25.0, 1, 9.0));
        let before = d.pending;
        let cena = menu::Custom { name: "Pizza".into(), kcal: Some(800), protein: Some(1.0), carbs: None, fat: None, fiber: None, detail: None, ..Default::default() };
        menu::set_custom(&c, 1, &now.date().to_string(), "cena", Some(cena)).unwrap();
        let d2 = day(&c, 1, now, 90.0, 1800.0).unwrap();
        assert!(d2.pending < before, "la cena la cuenta con lo que lleva la pizza");
        // A las 18:00 quedan la merienda (hasta las 20) y la cena.
        assert_eq!(d.pending_meals, ["merienda", "cena"]);
        assert!((d.left - (90.0 - 25.0 - d.pending)).abs() < 0.11 || d.left == 0.0);
        assert_eq!(d.ideas.len(), 3);
        assert!(!d.ideas.iter().any(|i| i.text.contains("atún")), "no le gusta");
    }
}
