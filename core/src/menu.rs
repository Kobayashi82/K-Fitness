//! Menú de la semana y lista de la compra.
//!
//! Las recetas van en `recetas.json`, para una ración y con los gramos en limpio. Los valores de los ingredientes son
//! por 100 g y salen de USDA FoodData Central (dominio público), salvo el atún y el pollo, aproximados.
//! El menú lo hacen reglas fijas: la misma semana da siempre el mismo, sin repetir comidas ni cenas.

use std::{collections::BTreeMap, sync::LazyLock};

use anyhow::{Result, anyhow};
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, Timelike};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS menu (
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        day TEXT NOT NULL,
        meal TEXT NOT NULL,
        recipe TEXT NOT NULL,
        chosen INTEGER NOT NULL DEFAULT 0,
        done INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (user_id, day, meal)
    );
    CREATE TABLE IF NOT EXISTS pantry (item TEXT PRIMARY KEY, grams REAL NOT NULL);";

#[derive(Deserialize)]
struct Raw {
    ingredientes: Vec<(String, String, String, f64, f64, f64, String, String)>,
    basicos: Vec<(String, String, f64, f64)>,
    recetas: Vec<Recipe>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Recipe {
    pub id: String,
    #[serde(rename(serialize = "name"))]
    pub nombre: String,
    #[serde(rename(serialize = "meal"))]
    pub comida: String,
    #[serde(rename(serialize = "minutes"))]
    pub minutos: u32,
    /// Solo de vez en cuando: como mucho, una por semana.
    #[serde(default, skip_serializing)]
    pub ocasional: bool,
    #[serde(skip_serializing)]
    pub con: BTreeMap<String, f64>,
    #[serde(rename(serialize = "steps"))]
    pub pasos: Vec<String>,
}

pub struct Ingredient {
    pub name: String,
    pub aisle: String,
    kcal: f64,
    protein: f64,
    /// Cómo se compra: gramos de cada envase o pieza, y su nombre. `None` en los básicos, que siempre hay.
    pack: Option<(f64, String, String)>,
}

struct Book {
    ingredients: BTreeMap<String, Ingredient>,
    recipes: Vec<Recipe>,
}

static BOOK: LazyLock<Book> = LazyLock::new(|| {
    let raw: Raw = serde_json::from_str(include_str!("recetas.json")).expect("recetas.json no es válido");
    let mut ingredients = BTreeMap::new();
    for (id, name, aisle, kcal, protein, g, one, many) in raw.ingredientes {
        ingredients.insert(id, Ingredient { name, aisle, kcal, protein, pack: Some((g, one, many)) });
    }
    for (id, name, kcal, protein) in raw.basicos {
        ingredients.insert(id, Ingredient { name, aisle: "Básicos".into(), kcal, protein, pack: None });
    }
    Book { ingredients, recipes: raw.recetas }
});

pub const MEALS: [&str; 4] = ["desayuno", "comida", "merienda", "cena"];

pub fn recipe(id: &str) -> Option<&'static Recipe> {
    BOOK.recipes.iter().find(|r| r.id == id)
}

/// (kcal, gramos de proteína) de una ración.
pub fn nutrition(r: &Recipe) -> (f64, f64) {
    r.con.iter().fold((0.0, 0.0), |(k, p), (id, g)| {
        let i = &BOOK.ingredients[id];
        (k + i.kcal * g / 100.0, p + i.protein * g / 100.0)
    })
}

/// Calorías y proteína diarias: Mifflin-St Jeor con actividad ligera y un 15 % menos si sobra peso. Nunca por debajo
/// de 1.500 (hombres) o 1.200 (mujeres).
pub fn target(weight: f64, height_cm: f64, age: i32, male: bool) -> (f64, f64) {
    let rest = 10.0 * weight + 6.25 * height_cm - 5.0 * age as f64 + if male { 5.0 } else { -161.0 };
    let bmi = weight / (height_cm / 100.0).powi(2);
    let cut = if bmi >= 25.0 { 0.85 } else { 1.0 };
    let kcal = (rest * 1.4 * cut).max(if male { 1500.0 } else { 1200.0 });
    ((kcal / 10.0).round() * 10.0, (weight * 1.2).round())
}

pub fn monday(day: NaiveDate) -> NaiveDate {
    day - Days::new(day.weekday().num_days_from_monday() as u64)
}

fn pool(meal: &str) -> Vec<&'static Recipe> {
    BOOK.recipes.iter().filter(|r| r.comida == meal).collect()
}

/// Orden fijo para cada semana, distinto de una a otra. Cada vuelta completa al recetario cambia de orden.
fn ordered(meal: &str, week: i64) -> Vec<&'static Recipe> {
    let all = pool(meal);
    let n = all.len() as i64;
    let start = week * 7;
    (0..n * 2)
        .map(|k| {
            let pos = start + k;
            let (turn, i) = (pos.div_euclid(n), pos.rem_euclid(n));
            let step = (1..n).filter(|s| gcd(*s, n) == 1).nth((turn.rem_euclid(3) + 1) as usize).unwrap_or(1);
            all[((i * step + turn) % n) as usize]
        })
        .collect()
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Menú propuesto para la semana que empieza en `monday`: [día][comida] → receta.
fn propose(monday: NaiveDate, kcal: f64) -> Vec<[&'static Recipe; 4]> {
    let week = monday.num_days_from_ce() as i64 / 7;
    let pick = |meal: &str| {
        let mut out: Vec<&'static Recipe> = Vec::new();
        for r in ordered(meal, week) {
            let repeated = out.iter().any(|o| o.id == r.id);
            let enough_meat = r.ocasional && out.iter().any(|o| o.ocasional);
            if out.len() < 7 && !repeated && !enough_meat {
                out.push(r);
            }
        }
        // Con pocas recetas (los desayunos) se vuelve a empezar.
        for i in 0.. {
            if out.len() >= 7 {
                break;
            }
            out.push(out[i]);
        }
        out
    };
    let (breakfast, lunch, dinner) = (pick("desayuno"), pick("comida"), pick("cena"));
    let snacks = pool("merienda");
    let mut recent: Vec<&str> = Vec::new();
    (0..7)
        .map(|d| {
            let left = kcal - [breakfast[d], lunch[d], dinner[d]].iter().map(|r| nutrition(r).0).sum::<f64>();
            // La merienda que mejor cierra el día, sin repetir las de los tres anteriores.
            let snack = snacks
                .iter()
                .filter(|r| !recent.iter().rev().take(3).any(|x| *x == r.id))
                .min_by(|a, b| (nutrition(a).0 - left).abs().total_cmp(&(nutrition(b).0 - left).abs()))
                .expect("no hay meriendas");
            recent.push(&snack.id);
            [breakfast[d], lunch[d], *snack, dinner[d]]
        })
        .collect()
}

#[derive(Debug, Serialize)]
pub struct Meal {
    pub day: String,
    #[serde(flatten)]
    pub recipe: Recipe,
    pub kcal: i64,
    pub protein: i64,
    pub chosen: bool,
    pub done: bool,
    /// «120 g de patata», para cocinar.
    pub needs: Vec<String>,
}

fn grams(id: &str, g: f64) -> String {
    let i = &BOOK.ingredients[id];
    match &i.pack {
        None => i.name.clone(),
        // Lo que se cuenta por piezas.
        Some((unit, one, many)) if ["huevo", "yogur", "lata", "tortilla", "bola"].contains(&one.as_str()) => {
            let n = (g / unit * 2.0).round() / 2.0;
            let n = if n.fract() == 0.0 { format!("{n}") } else if n < 1.0 { "½".into() } else { format!("{} y ½", n.trunc()) };
            let word = if g / unit > 1.25 { many } else { one };
            if i.name.to_lowercase().starts_with(&one[..one.len().min(4)]) { format!("{n} {word}") } else { format!("{n} {word} de {}", i.name.to_lowercase()) }
        }
        Some(_) if id == "leche" => format!("{g} ml de leche"),
        Some(_) => format!("{g} g de {}", i.name.to_lowercase()),
    }
}

/// Comidas de la semana; la primera vez que se pide, la crea.
pub fn week(db: &Connection, user: i64, monday: NaiveDate, kcal: f64) -> Result<Vec<Meal>> {
    let end = monday + Days::new(7);
    let (from, to) = (monday.to_string(), end.to_string());
    let exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM menu WHERE user_id=?1 AND day>=?2 AND day<?3)", params![user, from, to], |r| r.get(0))?;
    if !exists {
        let tx = db.unchecked_transaction()?;
        for (d, meals) in propose(monday, kcal).iter().enumerate() {
            for (meal, r) in MEALS.iter().zip(meals) {
                tx.execute(
                    "INSERT INTO menu (user_id, day, meal, recipe) VALUES (?1, ?2, ?3, ?4)",
                    params![user, (monday + Days::new(d as u64)).to_string(), meal, r.id],
                )?;
            }
        }
        tx.commit()?;
    }
    let mut st = db.prepare("SELECT day, meal, recipe, chosen, done FROM menu WHERE user_id=?1 AND day>=?2 AND day<?3")?;
    let rows = st.query_map(params![user, from, to], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get(3)?, r.get(4)?)))?;
    let mut out = Vec::new();
    for row in rows {
        let (day, _, id, chosen, done) = row?;
        // Una receta retirada del recetario no rompe el historial: simplemente no sale.
        if let Some(r) = recipe(&id) {
            let (k, p) = nutrition(r);
            out.push(Meal { day, recipe: r.clone(), kcal: k.round() as i64, protein: p.round() as i64, chosen, done, needs: r.con.iter().map(|(i, g)| grams(i, *g)).collect() });
        }
    }
    out.sort_by_key(|m| (m.day.clone(), MEALS.iter().position(|x| *x == m.recipe.comida)));
    Ok(out)
}

fn row(db: &Connection, user: i64, day: &str, meal: &str) -> Result<(String, bool)> {
    db.query_row("SELECT recipe, done FROM menu WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| anyhow!("esa comida no está en el menú"))
}

pub fn choose(db: &Connection, user: i64, day: &str, meal: &str, chosen: bool) -> Result<()> {
    row(db, user, day, meal)?;
    db.execute("UPDATE menu SET chosen=?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, chosen])?;
    Ok(())
}

/// Cambia una comida por la siguiente que no esté ya esa semana.
pub fn swap(db: &Connection, user: i64, day: &str, meal: &str) -> Result<()> {
    let (now, done) = row(db, user, day, meal)?;
    if done {
        return Err(anyhow!("esa comida ya está hecha"));
    }
    let start = monday(day.parse()?);
    let mut st = db.prepare("SELECT recipe FROM menu WHERE user_id=?1 AND day>=?2 AND day<?3 AND meal=?4")?;
    let used: Vec<String> =
        st.query_map(params![user, start.to_string(), (start + Days::new(7)).to_string(), meal], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let all = pool(meal);
    let at = all.iter().position(|r| r.id == now).unwrap_or(0);
    let others = || (1..all.len()).map(|k| all[(at + k) % all.len()]);
    let next = others().find(|r| !used.contains(&r.id)).or_else(|| others().next()).ok_or_else(|| anyhow!("no hay otra receta"))?;
    db.execute("UPDATE menu SET recipe=?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, next.id])?;
    Ok(())
}

/// Marca una comida como hecha, y descuenta lo gastado; o la desmarca, y lo devuelve.
pub fn cook(db: &Connection, user: i64, day: &str, meal: &str, done: bool) -> Result<()> {
    let (id, was) = row(db, user, day, meal)?;
    if was == done {
        return Ok(());
    }
    let tx = db.unchecked_transaction()?;
    tx.execute("UPDATE menu SET done=?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, done])?;
    if let Some(r) = recipe(&id) {
        for (item, g) in r.con.iter().filter(|(i, _)| BOOK.ingredients[*i].pack.is_some()) {
            let delta = if done { -g } else { *g };
            tx.execute("UPDATE pantry SET grams=MAX(0, grams + ?2) WHERE item=?1", params![item, delta])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Comidas marcadas o hechas de un día: (cuál, receta).
pub fn chosen(db: &Connection, user: i64, day: NaiveDate) -> Result<Vec<(String, &'static Recipe)>> {
    let mut st = db.prepare("SELECT meal, recipe FROM menu WHERE user_id=?1 AND day=?2 AND (chosen OR done)")?;
    let rows = st.query_map(params![user, day.to_string()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out: Vec<_> = rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().filter_map(|(m, id)| Some((m, recipe(&id)?))).collect();
    out.sort_by_key(|(m, _)| MEALS.iter().position(|x| x == m));
    Ok(out.into_iter().map(|(m, r)| (["breakfast", "lunch", "snack", "dinner"][MEALS.iter().position(|x| *x == m).unwrap_or(1)].into(), r)).collect())
}

/// Qué lleva, para quien no come de todo.
pub fn tags(r: &Recipe) -> Vec<&'static str> {
    let has = |id: &str| r.con.contains_key(id);
    let dairy = ["leche", "yogur", "yogur_griego", "requeson", "mozzarella", "feta", "queso"].iter().any(|i| has(i));
    let mut t = Vec::new();
    for (yes, tag) in [(has("pollo"), "meat"), (has("atun"), "fish"), (has("huevo"), "egg"), (dairy, "dairy")] {
        if yes {
            t.push(tag);
        }
    }
    if !has("pollo") && !has("atun") {
        t.push(if has("huevo") || dairy { "vegetarian" } else { "vegan" });
    }
    t
}

#[derive(Debug, Serialize)]
pub struct Line {
    pub id: String,
    pub name: String,
    pub aisle: String,
    /// «2 botes».
    pub amount: String,
    /// Gramos que hay en casa, y los que habrá al comprar lo que falta.
    pub have: f64,
    pub after: f64,
    pub missing: bool,
}

#[derive(Debug, Serialize)]
pub struct InBasket {
    pub day: String,
    pub meal: String,
    pub name: String,
}

/// Hora a la que se da por pasada cada comida.
const PASSES: [u32; 4] = [12, 17, 20, 24];

/// Si una comida ya ha pasado: de un día anterior, o de hoy y pasada su hora.
pub fn passed(day: &str, meal: &str, now: NaiveDateTime) -> bool {
    let today = now.date().to_string();
    day < today.as_str() || (day == today && MEALS.iter().position(|m| *m == meal).is_some_and(|i| now.hour() >= PASSES[i]))
}

/// Las comidas marcadas y aún sin hacer que no han pasado, de todos los perfiles.
pub fn basket(db: &Connection, now: NaiveDateTime) -> Result<Vec<InBasket>> {
    let today = now.date();
    let mut st = db.prepare("SELECT day, meal, recipe FROM menu WHERE chosen AND NOT done AND day>=?1")?;
    let rows = st.query_map([today.to_string()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
    let mut out: Vec<InBasket> = rows
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|(day, meal, _)| !passed(day, meal, now))
        .filter_map(|(day, meal, id)| Some(InBasket { day, meal, name: recipe(&id)?.nombre.clone() }))
        .collect();
    out.sort_by_key(|b| (b.day.clone(), MEALS.iter().position(|x| *x == b.meal)));
    Ok(out)
}

/// Lo que piden las comidas marcadas, desde `today`, de todos los perfiles: la compra es de la casa. Con `days` o
/// `meals` no vacíos, solo esos días o esas comidas.
pub fn shopping(db: &Connection, now: NaiveDateTime, days: &[String], meals: &[String]) -> Result<Vec<Line>> {
    let mut need: BTreeMap<&str, f64> = BTreeMap::new();
    let mut st = db.prepare("SELECT day, meal, recipe FROM menu WHERE chosen AND NOT done AND day>=?1")?;
    let rows: Vec<(String, String, String)> = st.query_map([now.date().to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    for (day, meal, id) in rows {
        if passed(&day, &meal, now) || (!days.is_empty() && !days.contains(&day)) || (!meals.is_empty() && !meals.contains(&meal)) {
            continue;
        }
        if let Some(r) = recipe(&id) {
            for (i, g) in &r.con {
                *need.entry(i).or_default() += g;
            }
        }
    }
    let mut st = db.prepare("SELECT item, grams FROM pantry")?;
    let have: BTreeMap<String, f64> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut out: Vec<Line> = need
        .into_iter()
        .map(|(id, g)| {
            let i = &BOOK.ingredients[id];
            let Some((unit, one, many)) = &i.pack else {
                // Los básicos se dan por tenidos hasta que se diga que se han acabado.
                let have = have.get(id).copied().unwrap_or(1.0);
                return Line { id: id.into(), name: i.name.clone(), aisle: i.aisle.clone(), amount: String::new(), have, after: 1.0, missing: have <= 0.0 };
            };
            let got = have.get(id).copied().unwrap_or(0.0);
            // Un pequeño margen: por 10 g no se compra otro bote.
            let missing = got < g * 0.95;
            let packs = if missing { ((g * 0.95 - got) / unit).ceil().max(1.0) } else { (g / unit).ceil() };
            let amount = format!("{packs} {}", if packs == 1.0 { one } else { many });
            Line { id: id.into(), name: i.name.clone(), aisle: i.aisle.clone(), amount, have: got, after: got + packs * unit, missing }
        })
        .collect();
    let order = |l: &Line| BOOK_AISLES.iter().position(|a| *a == l.aisle).unwrap_or(BOOK_AISLES.len());
    out.sort_by(|a, b| order(a).cmp(&order(b)).then(a.name.cmp(&b.name)));
    Ok(out)
}

const BOOK_AISLES: [&str; 9] =
    ["Verdura", "Fruta", "Legumbres y conservas", "Huevos y lácteos", "Despensa", "Frescos", "Carne", "Congelados", "Básicos"];

pub fn set_have(db: &Connection, item: &str, grams: f64) -> Result<()> {
    if !BOOK.ingredients.contains_key(item) || !(0.0..=100_000.0).contains(&grams) {
        return Err(anyhow!("ese ingrediente no es válido"));
    }
    db.execute("INSERT OR REPLACE INTO pantry (item, grams) VALUES (?1, ?2)", params![item, grams])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{body::Sex, db};

    fn mem() -> (Connection, i64) {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let u = db::save_user(&c, &db::UserInput { id: None, name: "A".into(), sex: Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap();
        (c, u.id)
    }

    fn at9(d: NaiveDate) -> NaiveDateTime {
        d.and_hms_opt(9, 0, 0).unwrap()
    }

    fn mon() -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap()
    }

    #[test]
    fn book_is_complete() {
        let mut ids = std::collections::BTreeSet::new();
        for r in &BOOK.recipes {
            assert!(ids.insert(&r.id), "{} repetida", r.id);
            assert!(MEALS.contains(&r.comida.as_str()) && !r.pasos.is_empty());
            for i in r.con.keys() {
                assert!(BOOK.ingredients.contains_key(i), "{}: falta {i}", r.id);
            }
            let (k, p) = nutrition(r);
            let range = match r.comida.as_str() {
                "desayuno" => 300.0..520.0,
                "merienda" => 130.0..330.0,
                _ => 380.0..680.0,
            };
            assert!(range.contains(&k), "{}: {k:.0} kcal", r.id);
            assert!(r.comida == "merienda" || p >= 11.0, "{}: {p:.0} g", r.id);
        }
        for i in BOOK.ingredients.values().filter(|i| i.pack.is_some()) {
            assert!(BOOK_AISLES.contains(&i.aisle.as_str()), "{}", i.aisle);
        }
    }

    #[test]
    fn weeks_are_varied() {
        for w in 0..30 {
            let m = mon() + Days::new(w * 7);
            let p = propose(m, 1900.0);
            for meal in [1, 3] {
                let ids: std::collections::BTreeSet<_> = p.iter().map(|d| &d[meal].id).collect();
                assert_eq!(ids.len(), 7, "semana {w}");
            }
            assert!(p.iter().flatten().filter(|r| r.ocasional).count() <= 1);
            assert!(p.windows(4).all(|d| d[..3].iter().all(|x| x[2].id != d[3][2].id)));
            assert!(p.windows(2).all(|d| d[0][0].id != d[1][0].id));
            let legumes = p.iter().filter(|d| d[1].con.keys().any(|i| BOOK.ingredients[i].aisle.starts_with("Leg"))).count();
            assert!(legumes >= 5);
        }
    }

    #[test]
    fn shopping_cycle() {
        let (c, u) = mem();
        let day = mon().to_string();
        assert_eq!(week(&c, u, mon(), 1900.0).unwrap().len(), 28);
        assert!(shopping(&c, at9(mon()), &[], &[]).unwrap().is_empty());
        for d in [0, 1] {
            c.execute("UPDATE menu SET recipe='garbanzos_espinacas', chosen=1 WHERE meal='comida' AND day=?1", [(mon() + Days::new(d)).to_string()]).unwrap();
        }
        let get = |id: &str| shopping(&c, at9(mon()), &[], &[]).unwrap().into_iter().find(|l| l.id == id).unwrap();
        let chick = get("garbanzos");
        assert_eq!((chick.amount.as_str(), chick.missing), ("2 botes", true), "480 g entre las dos");
        assert!(!get("aceite").missing);
        set_have(&c, "aceite", 0.0).unwrap();
        assert!(get("aceite").missing);
        set_have(&c, "garbanzos", chick.after).unwrap();
        assert!(!get("garbanzos").missing);
        cook(&c, u, &day, "comida", true).unwrap();
        cook(&c, u, &day, "comida", true).unwrap();
        assert_eq!(get("garbanzos").have, 560.0, "se descuenta una sola vez");
        cook(&c, u, &day, "comida", false).unwrap();
        assert_eq!(get("garbanzos").have, 800.0);
        // Pasado el día, esa comida ya no pide nada.
        assert_eq!(shopping(&c, at9(mon() + Days::new(1)), &[], &[]).unwrap().iter().find(|l| l.id == "huevo").unwrap().amount, "1 huevo");
        assert!(set_have(&c, "nada", 1.0).is_err());
        let next = (mon() + Days::new(1)).to_string();
        assert_eq!(basket(&c, at9(mon())).unwrap().len(), 2);
        assert_eq!(basket(&c, at9(mon() + Days::new(1))).unwrap().len(), 1, "lo de días pasados ya no está");
        assert!(!shopping(&c, at9(mon()), &[next.clone()], &["comida".into()]).unwrap().is_empty());
        assert!(shopping(&c, at9(mon()), &[next], &["cena".into()]).unwrap().is_empty(), "solo lo de las cenas");
        let late = (mon() + Days::new(1)).and_hms_opt(18, 0, 0).unwrap();
        assert!(basket(&c, late).unwrap().is_empty(), "pasada la hora de comer, la comida de ese día ya no se compra");
    }

    #[test]
    fn tags_tell_what_is_inside() {
        let t = |id| tags(recipe(id).unwrap());
        assert_eq!(t("pollo_verduras"), ["meat"]);
        assert_eq!(t("garbanzos_espinacas"), ["egg", "vegetarian"]);
        assert_eq!(t("lentejas_verduras"), ["vegan"]);
    }

    #[test]
    fn swap_avoids_repeats() {
        let (c, u) = mem();
        week(&c, u, mon(), 1900.0).unwrap();
        let day = mon().to_string();
        for _ in 0..4 {
            swap(&c, u, &day, "comida").unwrap();
            let ids: std::collections::BTreeSet<_> =
                week(&c, u, mon(), 1900.0).unwrap().into_iter().filter(|m| m.recipe.comida == "comida").map(|m| m.recipe.id).collect();
            assert_eq!(ids.len(), 7);
        }
        assert!(swap(&c, u, "2020-01-01", "comida").is_err());
    }

    #[test]
    fn targets() {
        assert_eq!(target(80.0, 175.0, 40, true), (2020.0, 96.0));
        assert_eq!(target(48.0, 160.0, 60, false).0, 1430.0);
        assert!(target(52.0, 150.0, 80, false).0 >= 1200.0);
    }

    #[test]
    fn amounts_read_well() {
        assert_eq!(grams("huevo", 110.0), "2 huevos");
        assert_eq!(grams("atun", 56.0), "1 lata de atún al natural");
        assert_eq!(grams("mozzarella", 60.0), "½ bola de mozzarella");
        assert_eq!(grams("patata", 150.0), "150 g de patatas");
    }
}
