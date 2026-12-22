//! Menú de la semana y lista de la compra.
//!
//! Las recetas van en `recetas.json`, para una ración y con los gramos en limpio. Los valores de los ingredientes son
//! por 100 g y salen de USDA FoodData Central (dominio público), salvo el atún y el pollo, aproximados.
//! El menú lo hacen reglas fijas (`menu/rate.rs`): mira lo comido estas semanas, lo que hay en casa y lo que le falta al
//! día. Una vez hecho, se queda como está, salvo lo que repita algo que se haya comido hace poco.

use std::{collections::BTreeMap, sync::LazyLock};

use anyhow::{Result, anyhow};
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension, params};
use crate::walk;
use serde::{Deserialize, Serialize};

mod adjust;
mod mine;
mod rate;
mod title;
pub use adjust::{Extra, Home, Tweak, adjust, propose, set_always, settle, use_home};
pub use mine::{Mine, drop_mine, get_mine, save_mine};
pub(crate) use mine::load as load_mine;
pub(crate) use adjust::forget;
use adjust::{TWEAK, apart, differ, dish, made, respend, wants};
use title::title;
pub use rate::{Card, Choice, Soon, UseUp, catalog, options, remake, use_up, vary};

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
    CREATE TABLE IF NOT EXISTS pantry (item TEXT PRIMARY KEY, grams REAL NOT NULL);
    CREATE TABLE IF NOT EXISTS pantry_extra (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        amount TEXT NOT NULL DEFAULT '',
        bought TEXT,
        expires TEXT
    );
    CREATE TABLE IF NOT EXISTS dislikes (
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        kind TEXT NOT NULL,
        id TEXT NOT NULL,
        PRIMARY KEY (user_id, kind, id)
    );
    CREATE TABLE IF NOT EXISTS recipe_tweaks (
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        recipe TEXT NOT NULL,
        tweak TEXT NOT NULL,
        PRIMARY KEY (user_id, recipe)
    );
    CREATE TABLE IF NOT EXISTS my_recipes (
        id TEXT PRIMARY KEY,
        recipe TEXT NOT NULL,
        gone INTEGER NOT NULL DEFAULT 0
    );";

/// Columnas añadidas después: (tabla, columna, definición).
pub(crate) const LATER: [(&str, &str, &str); 18] = [
    // Lo que de verdad se descontó de la despensa al hacerla (JSON, alimento → gramos).
    ("menu", "used", "TEXT"),
    // Cambios en la receta de esa comida (JSON de `Tweak`).
    ("menu", "tweak", "TEXT"),
    // Lo de casa que lleva lo comido fuera de las recetas (JSON de `Home`).
    ("eaten", "home", "TEXT"),
    // El plato lo ha elegido él: no se cambia solo.
    ("menu", "picked", "INTEGER NOT NULL DEFAULT 0"),
    // Raciones de sobra que ya no quedan, sin haber ido a otra comida del menú.
    ("menu", "gone", "INTEGER NOT NULL DEFAULT 0"),
    // Lo que se escribió de lo comido, para la IA; el nombre es lo que se enseña.
    ("eaten", "detail", "TEXT"),
    // Lo de la despensa se puso en gramos: se enseña y se edita en gramos.
    ("pantry", "in_grams", "INTEGER NOT NULL DEFAULT 0"),
    // No se compra para ella, aunque entre en los días de la lista.
    ("menu", "nobuy", "INTEGER NOT NULL DEFAULT 0"),
    // Gramos de proteína de lo comido.
    ("eaten", "protein", "REAL"),
    // Gramos de hidratos, grasa y fibra de lo comido.
    ("eaten", "carbs", "REAL"),
    ("eaten", "fat", "REAL"),
    ("eaten", "fiber", "REAL"),
    // Otra cosa en lugar de la receta (JSON de `Custom`): se come eso, comido ya o por comer.
    ("menu", "custom", "TEXT"),
    // Se la salta: ni se compra ni se cocina.
    ("menu", "skipped", "INTEGER NOT NULL DEFAULT 0"),
    ("menu", "portions", "INTEGER NOT NULL DEFAULT 1"),
    // «día|comida» de la que son las sobras.
    ("menu", "leftover_of", "TEXT"),
    ("pantry", "bought", "TEXT"),
    ("pantry", "expires", "TEXT"),
];

/// Un ingrediente tal como está en recetas.json (por posición).
type RawIngredient = (String, String, String, f64, f64, f64, String, String);

#[derive(Deserialize)]
struct Raw {
    ingredientes: Vec<RawIngredient>,
    basicos: Vec<(String, String, f64, f64)>,
    recetas: Vec<Recipe>,
    /// Lo que no sale en ninguna receta pero se come: para apuntarlo y para que el modelo cuadre las calorías.
    #[serde(default)]
    alimentos: Vec<(String, String, f64, f64)>,
    /// Hidratos, grasa y fibra por 100 g de cada uno de los de arriba.
    nutrientes: BTreeMap<String, [f64; 3]>,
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
    /// Lo añadido que no está en la tabla.
    #[serde(default, skip_serializing)]
    pub extra: Vec<Extra>,
    /// La ha añadido él (`menu/mine.rs`).
    #[serde(default)]
    pub mine: bool,
}

pub struct Ingredient {
    pub name: String,
    pub aisle: String,
    kcal: f64,
    protein: f64,
    /// Hidratos, grasa y fibra por 100 g.
    more: [f64; 3],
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
    let more = |id: &str| *raw.nutrientes.get(id).unwrap_or_else(|| panic!("recetas.json: faltan los nutrientes de {id}"));
    for (id, name, aisle, kcal, protein, g, one, many) in raw.ingredientes {
        ingredients.insert(id.clone(), Ingredient { name, aisle, kcal, protein, more: more(&id), pack: Some((g, one, many)) });
    }
    for (id, name, kcal, protein) in raw.basicos {
        ingredients.insert(id.clone(), Ingredient { name, aisle: "Básicos".into(), kcal, protein, more: more(&id), pack: None });
    }
    for (id, name, kcal, protein) in raw.alimentos {
        ingredients.insert(id.clone(), Ingredient { name, aisle: "Otros".into(), kcal, protein, more: more(&id), pack: None });
    }
    Book { ingredients, recipes: raw.recetas }
});

pub const MEALS: [&str; 4] = ["desayuno", "comida", "merienda", "cena"];

/// Del recetario o de las suyas, también las que ha borrado: lo ya comido o puesto sigue teniendo su receta.
pub fn recipe(id: &str) -> Option<&'static Recipe> {
    BOOK.recipes.iter().find(|r| r.id == id).or_else(|| mine::find(id))
}

/// Las que se pueden proponer y elegir: las del recetario y las suyas que no ha borrado.
pub(crate) fn all() -> Vec<&'static Recipe> {
    BOOK.recipes.iter().chain(mine::listed()).collect()
}

/// (kcal, gramos de proteína) de una ración.
pub fn nutrition(r: &Recipe) -> (f64, f64) {
    let extra = r.extra.iter().fold((0.0, 0.0), |(k, p), e| (k + e.kcal100 * e.grams / 100.0, p + e.protein100 * e.grams / 100.0));
    r.con.iter().fold(extra, |(k, p), (id, g)| {
        let i = &BOOK.ingredients[id];
        (k + i.kcal * g / 100.0, p + i.protein * g / 100.0)
    })
}

/// Hidratos, grasa y fibra (gramos) de una ración.
pub fn more(r: &Recipe) -> [f64; 3] {
    let add = |a: [f64; 3], m: [f64; 3], g: f64| [a[0] + m[0] * g / 100.0, a[1] + m[1] * g / 100.0, a[2] + m[2] * g / 100.0];
    let extra = r.extra.iter().fold([0.0; 3], |a, e| add(a, [e.carbs100, e.fat100, e.fiber100], e.grams));
    r.con.iter().fold(extra, |a, (id, g)| add(a, BOOK.ingredients[id].more, *g))
}

/// Fibra al día: la ingesta adecuada para adultos de la EFSA (y de la AESAN).
pub const FIBER: f64 = 25.0;

/// Lo que se recorta para bajar de peso: un 15 % con un IMC de 25 o más. De 25 a 24 se va quitando, para que al llegar a su
/// peso no suban de golpe 300 kcal de un día para otro.
pub fn cut(weight: f64, height_cm: f64) -> f64 {
    let bmi = weight / (height_cm / 100.0).powi(2);
    0.15 * (bmi - 24.0).clamp(0.0, 1.0)
}

/// Calorías y proteína diarias: Mifflin-St Jeor con actividad ligera, menos el recorte si sobra peso, y `fix` kcal más o
/// menos según cómo vaya el peso de verdad. Nunca por debajo de 1.500 (hombres) o 1.200 (mujeres).
pub fn target(weight: f64, height_cm: f64, age: i32, male: bool, fix: f64) -> (f64, f64) {
    let rest = 10.0 * weight + 6.25 * height_cm - 5.0 * age as f64 + if male { 5.0 } else { -161.0 };
    let kcal = (rest * 1.4 * (1.0 - cut(weight, height_cm)) + fix).max(if male { 1500.0 } else { 1200.0 });
    ((kcal / 10.0).round() * 10.0, (weight * 1.2).round())
}

pub fn monday(day: NaiveDate) -> NaiveDate {
    day - Days::new(day.weekday().num_days_from_monday() as u64)
}

/// Lo que no le gusta a alguien: platos e ingredientes.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Dislikes {
    pub recipes: Vec<String>,
    pub ingredients: Vec<String>,
}

impl Dislikes {
    pub fn hits(&self, r: &Recipe) -> bool {
        self.recipes.contains(&r.id) || r.con.keys().any(|i| self.ingredients.contains(i))
    }
}

pub fn dislikes(db: &Connection, user: i64) -> Result<Dislikes> {
    let mut st = db.prepare("SELECT kind, id FROM dislikes WHERE user_id=?1 ORDER BY kind, id")?;
    let mut d = Dislikes::default();
    for row in st.query_map([user], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (kind, id) = row?;
        if kind == "recipe" { d.recipes.push(id) } else { d.ingredients.push(id) }
    }
    Ok(d)
}

/// Marca o desmarca algo que no gusta. Al marcarlo, lo que quede por comer desde `today` y lo lleve se cambia.
pub fn dislike(db: &Connection, user: i64, kind: &str, id: &str, on: bool, today: NaiveDate) -> Result<()> {
    let valid = match kind {
        "recipe" => recipe(id).is_some(),
        "ingredient" => BOOK.ingredients.get(id).is_some_and(|i| i.pack.is_some()),
        _ => false,
    };
    if !valid {
        return Err(anyhow!("eso no está en el recetario"));
    }
    if !on {
        db.execute("DELETE FROM dislikes WHERE user_id=?1 AND kind=?2 AND id=?3", params![user, kind, id])?;
        return Ok(());
    }
    db.execute("INSERT OR IGNORE INTO dislikes (user_id, kind, id) VALUES (?1, ?2, ?3)", params![user, kind, id])?;
    let d = dislikes(db, user)?;
    let mut st = db.prepare(&format!("SELECT day, meal, recipe, {TWEAK} FROM menu m WHERE user_id=?1 AND day>=?2 AND NOT done AND custom IS NULL"))?;
    let rows: Vec<(String, String, String, Option<String>)> = st.query_map(params![user, today.to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    for (day, meal, id, tweak) in rows {
        if made(&id, tweak.as_deref()).is_some_and(|r| d.hits(&r)) {
            swap(db, user, &day, &meal)?;
        }
    }
    Ok(())
}

/// Las recetas de una comida que puede tomar alguien. Si no le gusta ninguna, todas.
fn pool_for(meal: &str, d: &Dislikes) -> Vec<&'static Recipe> {
    let ok: Vec<_> = all().into_iter().filter(|r| r.comida == meal && !d.hits(r)).collect();
    if ok.is_empty() { pool(meal) } else { ok }
}

fn pool(meal: &str) -> Vec<&'static Recipe> {
    all().into_iter().filter(|r| r.comida == meal).collect()
}

#[derive(Debug, Serialize)]
pub struct Meal {
    pub day: String,
    #[serde(flatten)]
    pub recipe: Recipe,
    pub kcal: i64,
    pub protein: i64,
    pub carbs: i64,
    pub fat: i64,
    pub fiber: i64,
    pub chosen: bool,
    pub done: bool,
    /// «120 g de patata», para cocinar.
    pub needs: Vec<String>,
    /// 2 si se hace el doble para tener sobras.
    pub portions: i64,
    /// Si son las sobras de otra: «día|comida».
    pub leftover_of: Option<String>,
    /// Se la salta.
    pub skipped: bool,
    /// Ingredientes que se compran (no los básicos): (id, nombre).
    pub items: Vec<(String, String)>,
    /// Lo que falta en casa para hacerla, con lo que hay repartido entre las comidas de antes. `None` si no viene al
    /// caso: ya hecha, ya pasada o sobras.
    pub missing: Option<Vec<String>>,
    /// Otra cosa en lugar de la receta. Mientras la haya, la receta ni se compra ni se cocina.
    pub custom: Option<Custom>,
    /// No se compra para ella, aunque entre en los días de la lista de la compra.
    pub nobuy: bool,
    /// Raciones de sobra sin sitio todavía.
    pub free: i64,
    /// Ingredientes de una ración: los de la receta y los añadidos, con lo que hay ahora de cada uno.
    pub parts: Vec<Part>,
    /// Lo que lleva que no está en la tabla.
    pub extra: Vec<Extra>,
    /// Lo mismo, de la receta sin ajustar o, si son sobras, del plato del que son.
    pub base_extra: Vec<Extra>,
    /// Si son sobras, lo que se les añade: «200 g de patatas».
    pub adds: Vec<String>,
    /// De `needs`, los añadidos o con otra cantidad.
    pub changed: Vec<usize>,
    /// La receta se hace siempre ajustada.
    pub always: bool,
}

#[derive(Debug, Serialize)]
pub struct Part {
    pub id: String,
    pub name: String,
    /// Gramos que lleva (0, quitado) y los de la receta o, si son sobras, los del plato del que son (0, añadido).
    pub grams: f64,
    pub base: f64,
}

/// Raciones de más de una comida (`m`) que no tienen sitio: las cocinadas, menos la suya, las que van a otra comida y las
/// que ya no quedan. Si en esa otra comida al final va otra cosa, o se la salta, la ración vuelve a quedar libre.
const FREE: &str = "(m.portions - 1 - m.gone - (SELECT COUNT(*) FROM menu x WHERE x.user_id=m.user_id AND x.leftover_of=m.day||'|'||m.meal AND NOT x.skipped AND (m.custom IS NOT NULL OR x.custom IS NULL)))";

/// Lo que se come en lugar de la receta: escrito, con lo que diga el cálculo o la tabla.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    pub name: String,
    pub kcal: Option<i64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub fiber: Option<f64>,
    /// Lo que se escribió (lo que lee la IA), si el nombre es otro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Los alimentos de la tabla que lleva, con sus gramos: se gastan de la despensa al comerlo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<(String, f64)>,
    /// Lo que lleva que no está en la tabla.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<Extra>,
    /// Comido fuera o de otro: no gasta nada de casa.
    #[serde(default)]
    pub away: bool,
}

impl Custom {
    /// Recortado y con valores razonables, o un error.
    pub fn clean(self) -> Result<Custom> {
        let name: String = self.name.trim().chars().take(200).collect();
        let grams = |g: Option<f64>| g.map(|g| (g.max(0.0) * 10.0).round() / 10.0);
        if name.is_empty() || self.kcal.is_some_and(|k| !(0..=5000).contains(&k)) || [self.protein, self.carbs, self.fat, self.fiber].iter().flatten().any(|g| *g > 1000.0) {
            return Err(anyhow!("revisa lo que vas a comer"));
        }
        let detail = self.detail.map(|d| d.trim().chars().take(300).collect::<String>()).filter(|d| !d.is_empty() && *d != name);
        let items = self.items.into_iter().filter(|(i, g)| BOOK.ingredients.contains_key(i) && *g > 0.0 && *g <= 5000.0).take(40).collect();
        let extra = self.extra.into_iter().filter(|e| e.valid() && e.grams > 0.0).map(Extra::tidy).take(40).collect();
        Ok(Custom { name, kcal: self.kcal, protein: grams(self.protein), carbs: grams(self.carbs), fat: grams(self.fat), fiber: grams(self.fiber), detail, items, extra, away: self.away })
    }
}

fn grams(id: &str, g: f64) -> String {
    let i = &BOOK.ingredients[id];
    match &i.pack {
        None if i.aisle == "Otros" => format!("{g} g de {}", i.name.to_lowercase()),
        None => i.name.clone(),
        // Lo que se cuenta por piezas.
        Some((unit, one, many)) if ["huevo", "yogur", "lata", "tortilla", "bola"].contains(&one.as_str()) => {
            let n = (g / unit * 2.0).round() / 2.0;
            let n = if n.fract() == 0.0 { format!("{n}") } else if n < 1.0 { "½".into() } else { format!("{} y ½", n.trunc()) };
            let word = if g / unit > 1.25 { many } else { one };
            if i.name.to_lowercase().starts_with(&one[..one.len().min(4)]) { format!("{n} {word}") } else { format!("{n} {word} de {}", i.name.to_lowercase()) }
        }
        Some(_) if id.starts_with("leche") => format!("{g} ml de {}", i.name.to_lowercase()),
        Some(_) => format!("{g} g de {}", i.name.to_lowercase()),
    }
}

/// «120 g de patata», de cada cosa que lleva, para `portions` raciones.
fn needs(r: &Recipe, portions: f64) -> Vec<String> {
    r.con.iter().map(|(i, g)| grams(i, *g * portions)).chain(r.extra.iter().map(|e| format!("{:.0} g de {}", e.grams * portions, e.name.to_lowercase()))).collect()
}

/// Lo que se añade a unas sobras (`r`) del plato `from`, para una ración.
fn added(from: &Recipe, r: &Recipe) -> Vec<String> {
    let more = r.extra.iter().map(|e| (e, e.grams - from.extra.iter().find(|x| x.name == e.name).map_or(0.0, |x| x.grams))).filter(|(_, g)| *g > 0.0);
    differ(&from.con, &r.con).iter().filter(|(_, g)| **g > 0.0).map(|(i, g)| grams(i, *g)).chain(more.map(|(e, g)| format!("{g:.0} g de {}", e.name.to_lowercase()))).collect()
}

/// Comidas de la semana; la primera vez que se pide, la crea.
pub fn week(db: &Connection, user: i64, monday: NaiveDate, kcal: f64) -> Result<Vec<Meal>> {
    let end = monday + Days::new(7);
    let (from, to) = (monday.to_string(), end.to_string());
    let exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM menu WHERE user_id=?1 AND day>=?2 AND day<?3)", params![user, from, to], |r| r.get(0))?;
    if !exists {
        let slots: Vec<_> = (0..7).flat_map(|d| MEALS.map(|m| (monday + Days::new(d), m))).collect();
        let new = rate::Rater::load(db, user, kcal, monday, end, None)?.fill(&slots, &[], &dislikes(db, user)?);
        let tx = db.unchecked_transaction()?;
        for (day, meal, r) in new {
            tx.execute("INSERT INTO menu (user_id, day, meal, recipe) VALUES (?1, ?2, ?3, ?4)", params![user, day.to_string(), meal, r.id])?;
        }
        tx.commit()?;
    }
    // Lo que aún no se ha comido y lleva una receta retirada del recetario, por otra.
    let gone: Vec<(String, String)> = db
        .prepare("SELECT day, meal, recipe FROM menu WHERE user_id=?1 AND day>=?2 AND day<?3 AND NOT done")?
        .query_map(params![user, from, to], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|(_, _, id)| recipe(id).is_none())
        .map(|(d, m, _)| (d, m))
        .collect();
    for (d, m) in gone {
        swap(db, user, &d, &m)?;
    }
    let mut st = db.prepare(&format!("SELECT day, meal, recipe, chosen, done, portions, leftover_of, skipped, custom, nobuy, {FREE}, {TWEAK} FROM menu m WHERE user_id=?1 AND day>=?2 AND day<?3"))?;
    let rows = st.query_map(params![user, from, to], |r| {
        Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get::<_, Option<String>>(8)?, (r.get::<_, bool>(9)?, r.get::<_, i64>(10)?, r.get::<_, Option<String>>(11)?)))
    })?;
    let always = adjust::always(db, user)?;
    let mut out = Vec::new();
    for row in rows {
        let (day, meal, id, chosen, done, portions, leftover_of, skipped, custom, (nobuy, free, tweak)) = row?;
        let leftover_of: Option<String> = leftover_of;
        // Una receta retirada del recetario no rompe el historial: simplemente no sale.
        if let (Some(r), Some(base)) = (made(&id, tweak.as_deref()), recipe(&id)) {
            let (k, p) = nutrition(&r);
            let [c, f, fi] = more(&r);
            // Las sobras se comparan con el plato del que son; lo demás, con la receta.
            let from = match leftover_of.as_deref().and_then(|k| k.split_once('|')) {
                Some((d, m)) => dish(db, user, d, m)?.filter(|f| f.id == id),
                None => None,
            };
            let adds = from.as_ref().map(|f| added(f, &r)).unwrap_or_default();
            let base = from.as_ref().unwrap_or(base);
            let at = |r: &Recipe, i: &str| r.con.get(i).copied().unwrap_or(0.0);
            let ids: std::collections::BTreeSet<&String> = base.con.keys().chain(r.con.keys()).collect();
            let parts = ids.into_iter().map(|i| Part { id: i.clone(), name: BOOK.ingredients[i].name.clone(), grams: at(&r, i), base: at(base, i) }).collect();
            let changed = r.con.iter().enumerate().filter(|(_, (i, g))| at(base, i) != **g).map(|(n, _)| n)
                .chain(r.extra.iter().enumerate().filter(|(_, e)| !base.extra.contains(e)).map(|(n, _)| r.con.len() + n)).collect();
            let needs = needs(&r, portions as f64);
            let items = r.con.keys().filter(|i| BOOK.ingredients[*i].pack.is_some()).map(|i| (i.clone(), BOOK.ingredients[i].name.clone())).collect();
            out.push(Meal {
                day,
                // Una cena puede ir a mediodía, y al revés: manda dónde está puesta.
                extra: r.extra.clone(),
                base_extra: base.extra.clone(),
                adds,
                always: always.contains_key(&r.id),
                parts,
                changed,
                recipe: Recipe { comida: meal, ..r },
                kcal: k.round() as i64,
                protein: p.round() as i64,
                carbs: c.round() as i64,
                fat: f.round() as i64,
                fiber: fi.round() as i64,
                chosen,
                done,
                needs,
                portions,
                leftover_of,
                skipped,
                items,
                missing: None,
                custom: custom.and_then(|c| serde_json::from_str(&c).ok()),
                nobuy,
                free: free.max(0),
            });
        }
    }
    out.sort_by_key(|m| (m.day.clone(), MEALS.iter().position(|x| *x == m.recipe.comida)));
    Ok(out)
}

fn row(db: &Connection, user: i64, day: &str, meal: &str) -> Result<(String, bool)> {
    full_row(db, user, day, meal).map(|(r, d, _, _)| (r, d))
}

/// (receta, hecha, raciones, de qué son sobras).
fn full_row(db: &Connection, user: i64, day: &str, meal: &str) -> Result<(String, bool, i64, Option<String>)> {
    db.query_row("SELECT recipe, done, portions, leftover_of FROM menu WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
        .optional()?
        .ok_or_else(|| anyhow!("esa comida no está en el menú"))
}

/// «Me la salto», o deshacerlo.
pub fn skip(db: &Connection, user: i64, day: &str, meal: &str, on: bool) -> Result<()> {
    let (_, done) = row(db, user, day, meal)?;
    if done && on {
        return Err(anyhow!("esa comida ya está hecha"));
    }
    db.execute("UPDATE menu SET skipped=?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, on])?;
    Ok(())
}

/// A la cesta (se compra aunque quede lejos). Quita el «no comprar».
pub fn choose(db: &Connection, user: i64, day: &str, meal: &str, chosen: bool) -> Result<()> {
    row(db, user, day, meal)?;
    db.execute("UPDATE menu SET chosen=?4, nobuy=CASE WHEN ?4 THEN 0 ELSE nobuy END WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, chosen])?;
    Ok(())
}

/// No comprar para ella aunque entre en los días de la lista; quita la cesta.
pub fn nobuy(db: &Connection, user: i64, day: &str, meal: &str, on: bool) -> Result<()> {
    row(db, user, day, meal)?;
    db.execute("UPDATE menu SET nobuy=?4, chosen=CASE WHEN ?4 THEN 0 ELSE chosen END WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, on])?;
    Ok(())
}

/// Cambia una comida por la que mejor vaya, sin repetir lo de esa semana.
pub fn swap(db: &Connection, user: i64, day: &str, meal: &str) -> Result<()> {
    let (now, done) = row(db, user, day, meal)?;
    if done {
        return Err(anyhow!("esa comida ya está hecha"));
    }
    let (_, next) = rate::other(db, user, day, meal, &now)?.ok_or_else(|| anyhow!("no hay otra receta"))?;
    put(db, user, day, meal, &next.id)
}

/// Pone una receta concreta en una comida. Si eran sobras, dejan de serlo; si se hacía el doble, las sobras la siguen.
fn put(db: &Connection, user: i64, day: &str, meal: &str, id: &str) -> Result<()> {
    db.execute("UPDATE menu SET recipe=?4, tweak=NULL, leftover_of=NULL, custom=NULL, picked=0 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, id])?;
    db.execute("UPDATE menu SET recipe=?3, tweak=NULL WHERE user_id=?1 AND leftover_of=?2", params![user, format!("{day}|{meal}"), id])?;
    Ok(())
}

/// Los platos de la comida y de la cena valen para las dos; los del desayuno y la merienda, solo para lo suyo.
fn fits(of: &str, meal: &str) -> bool {
    let main = |m: &str| m == "comida" || m == "cena";
    of == meal || (main(of) && main(meal))
}

/// Cambia entre sí la comida y la cena de un día. Va con el plato todo lo suyo (la cesta, el doble, la otra cosa puesta
/// en su lugar y su vale); saltársela es de la hora, y se queda.
pub fn exchange(db: &Connection, user: i64, day: &str) -> Result<()> {
    let date: NaiveDate = day.parse()?;
    let eaten = crate::agenda::eaten(db, user, date)?;
    for meal in ["comida", "cena"] {
        if row(db, user, day, meal)?.1 || eaten.iter().any(|e| e.meal == meal) {
            return Err(anyhow!("la {meal} ya está comida"));
        }
    }
    let (lunch, dinner) = (format!("{day}|comida"), format!("{day}|cena"));
    if full_row(db, user, day, "cena")?.3.as_deref() == Some(&lunch) {
        return Err(anyhow!("la cena son las sobras de la comida"));
    }
    let get = |meal: &str| {
        db.query_row("SELECT recipe, chosen, nobuy, custom, portions, leftover_of, picked, tweak FROM menu WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?, r.get::<_, bool>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, i64>(4)?, r.get::<_, Option<String>>(5)?, r.get::<_, bool>(6)?, r.get::<_, Option<String>>(7)?))
        })
    };
    let (a, b) = (get("comida")?, get("cena")?);
    let tx = db.unchecked_transaction()?;
    for (meal, x) in [("cena", a), ("comida", b)] {
        tx.execute(
            "UPDATE menu SET recipe=?4, chosen=?5, nobuy=?6, custom=?7, portions=?8, leftover_of=?9, picked=?10, tweak=?11 WHERE user_id=?1 AND day=?2 AND meal=?3",
            params![user, day, meal, x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7],
        )?;
    }
    // Las sobras que salgan de ellas, y los vales guardados, siguen al plato.
    for (table, column) in [("menu", "leftover_of"), ("rewards", "reserved")] {
        tx.execute(&format!("UPDATE {table} SET {column}=CASE {column} WHEN ?2 THEN ?3 ELSE ?2 END WHERE user_id=?1 AND {column} IN (?2, ?3)"), params![user, lunch, dinner])?;
    }
    tx.commit()?;
    Ok(())
}

/// Pone una receta del recetario en una comida que aún no se ha hecho.
pub fn set_recipe(db: &Connection, user: i64, day: &str, meal: &str, id: &str) -> Result<()> {
    let (_, done) = row(db, user, day, meal)?;
    if done {
        return Err(anyhow!("esa comida ya está hecha"));
    }
    if recipe(id).is_none_or(|r| !fits(&r.comida, meal)) {
        return Err(anyhow!("esa receta no es para esa comida"));
    }
    put(db, user, day, meal, id)?;
    db.execute("UPDATE menu SET picked=1 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal])?;
    Ok(())
}

/// Pone otra cosa en lugar de la receta, o, con `None`, vuelve a la receta. Si con ella se hacía el doble, las sobras
/// dejan de serlo: ya no se cocina. Si solo se corrige la otra cosa, sus sobras se corrigen con ella.
pub fn set_custom(db: &Connection, user: i64, day: &str, meal: &str, custom: Option<Custom>) -> Result<()> {
    let (_, done, portions, of) = full_row(db, user, day, meal)?;
    if done {
        return Err(anyhow!("esa comida ya está hecha"));
    }
    let json = match custom {
        Some(c) => Some(serde_json::to_string(&c.clean()?)?),
        None => None,
    };
    if portions > 1 {
        if json.is_some() && custom_of(db, user, day, meal)?.is_some() {
            let before = custom_of(db, user, day, meal)?;
            db.execute("UPDATE menu SET custom=?3 WHERE user_id=?1 AND leftover_of=?2 AND custom=?4", params![user, format!("{day}|{meal}"), json, before])?;
        } else {
            leftovers(db, user, day, meal, None)?;
        }
    }
    // Lo que había eran sobras de otra cosa: al quitarlas de aquí, vuelven a quedar libres.
    if let Some((d, m)) = of.as_deref().and_then(|k| k.split_once('|'))
        && custom_of(db, user, d, m)?.is_some()
    {
        db.execute("UPDATE menu SET leftover_of=NULL WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal])?;
    }
    db.execute("UPDATE menu SET custom=?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, json])?;
    Ok(())
}

/// Corrige la otra cosa ya puesta en una comida, y la de sus sobras si seguían igual que ella.
pub fn fix_custom(db: &Connection, user: i64, day: &str, meal: &str, custom: Custom) -> Result<()> {
    let Some(before) = custom_of(db, user, day, meal)? else {
        return set_custom(db, user, day, meal, Some(custom));
    };
    let json = serde_json::to_string(&custom.clean()?)?;
    db.execute(
        "UPDATE menu SET custom=?4 WHERE user_id=?1 AND ((day=?2 AND meal=?3) OR (leftover_of=?2||'|'||?3 AND custom=?5))",
        params![user, day, meal, json, before],
    )?;
    Ok(())
}

fn custom_of(db: &Connection, user: i64, day: &str, meal: &str) -> Result<Option<String>> {
    Ok(db.query_row("SELECT custom FROM menu WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal], |r| r.get(0)).optional()?.flatten())
}

/// Días que aguantan las sobras en la nevera.
pub const KEEPS: i64 = 3;

fn main_meal(meal: &str) -> bool {
    ["comida", "cena"].contains(&meal)
}

/// Hace el doble de una comida o cena para tener sobras en `to` («día|comida»), o, con `None`, deja de hacerlo.
pub fn leftovers(db: &Connection, user: i64, day: &str, meal: &str, to: Option<(&str, &str)>) -> Result<()> {
    let (_, done, _, of) = full_row(db, user, day, meal)?;
    let key = format!("{day}|{meal}");
    let tx = db.unchecked_transaction()?;
    // Las de antes vuelven a ser una comida normal.
    let mut st = tx.prepare("SELECT day, meal FROM menu WHERE user_id=?1 AND leftover_of=?2")?;
    let old: Vec<(String, String)> = st.query_map(params![user, key], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    drop(st);
    tx.execute("UPDATE menu SET leftover_of=NULL WHERE user_id=?1 AND leftover_of=?2", params![user, key])?;
    tx.execute("UPDATE menu SET portions=1, gone=0 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal])?;
    for (d, m) in old {
        // Si ya se comió, ahí se queda.
        if !row(&tx, user, &d, &m)?.1 {
            swap(&tx, user, &d, &m)?;
        }
    }
    if let Some((to_day, to_meal)) = to {
        if done || of.is_some() {
            return Err(anyhow!("de esa comida ya no se puede hacer el doble"));
        }
        tx.execute("UPDATE menu SET portions=2 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal])?;
        place(&tx, user, &key, to_day, to_meal)?;
    }
    tx.commit()?;
    Ok(())
}

/// Pone una ración de sobra de la comida `key` («día|comida») en otra de después. Si ahí iban otras sobras, quedan libres.
fn place(db: &Connection, user: i64, key: &str, day: &str, meal: &str) -> Result<()> {
    let (from_day, from_meal) = key.split_once('|').ok_or_else(|| anyhow!("no se sabe de qué son las sobras"))?;
    let (id, _, _, from_of) = full_row(db, user, from_day, from_meal)?;
    let custom = custom_of(db, user, from_day, from_meal)?;
    let tweak: Option<String> = db.query_row("SELECT tweak FROM menu WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, from_day, from_meal], |r| r.get(0))?;
    let (_, done, portions, _) = full_row(db, user, day, meal)?;
    let at = |m: &str| MEALS.iter().position(|x| *x == m);
    let days = day.parse::<NaiveDate>()?.signed_duration_since(from_day.parse::<NaiveDate>()?).num_days();
    if done || from_of.is_some() || (day, at(meal)) <= (from_day, at(from_meal)) || days > KEEPS || !main_meal(meal) || !main_meal(from_meal) {
        return Err(anyhow!("las sobras van a una comida o cena de después, como mucho tres días más tarde"));
    }
    // La que se quita de en medio ya no se cocina, ni doble ni sencilla.
    if portions > 1 {
        return Err(anyhow!("de esa comida ibas a hacer el doble: quítalo antes"));
    }
    if free(db, user, from_day, from_meal)? < 1 {
        return Err(anyhow!("no quedan raciones de sobra"));
    }
    db.execute(
        "UPDATE menu SET recipe=CASE WHEN ?4 IS NULL THEN ?5 ELSE recipe END, tweak=CASE WHEN ?4 IS NULL THEN ?7 ELSE tweak END, custom=?4, leftover_of=?6, chosen=0, picked=0, skipped=0, nobuy=0 WHERE user_id=?1 AND day=?2 AND meal=?3",
        params![user, day, meal, custom, id, key, tweak],
    )?;
    Ok(())
}

fn free(db: &Connection, user: i64, day: &str, meal: &str) -> Result<i64> {
    Ok(db.query_row(&format!("SELECT {FREE} FROM menu m WHERE user_id=?1 AND day=?2 AND meal=?3"), params![user, day, meal], |r| r.get(0))?)
}

/// Come en esa comida una ración de las que sobraron de `key`.
pub fn use_leftover(db: &Connection, user: i64, key: &str, day: &str, meal: &str) -> Result<()> {
    if crate::agenda::eaten(db, user, day.parse()?)?.iter().any(|e| e.meal == meal) {
        return Err(anyhow!("esa comida ya está comida"));
    }
    place(db, user, key, day, meal)
}

/// Una ración de más de esa comida, sin decir aún para cuándo, o una menos. Si ya estaba hecha, se ha gastado el doble.
pub fn spare(db: &Connection, user: i64, day: &str, meal: &str, on: bool) -> Result<()> {
    let (_, _, portions, of) = full_row(db, user, day, meal)?;
    if !main_meal(meal) || of.is_some() || (on && portions >= 4) || (!on && free(db, user, day, meal)? < 1) {
        return Err(anyhow!("eso no se puede guardar como sobras"));
    }
    let was = wants(db, user, day, meal)?;
    let tx = db.unchecked_transaction()?;
    tx.execute("UPDATE menu SET portions=portions+?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, if on { 1 } else { -1 }])?;
    respend(&tx, user, day, meal, was)?;
    settle(&tx, user, day, meal)?;
    tx.commit()?;
    Ok(())
}

/// Ya no queda de esas sobras: se han comido por su cuenta o se han tirado.
pub fn drop_leftover(db: &Connection, user: i64, key: &str) -> Result<()> {
    let (day, meal) = key.split_once('|').ok_or_else(|| anyhow!("no se sabe de qué son las sobras"))?;
    let n = free(db, user, day, meal)?.max(0);
    db.execute("UPDATE menu SET gone=gone+?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, n])?;
    Ok(())
}

/// Sobras en la nevera, sin comida puesta.
#[derive(Debug, Serialize)]
pub struct Leftover {
    /// «día|comida» de la que son.
    pub key: String,
    pub name: String,
    pub kcal: Option<i64>,
    pub protein: Option<i64>,
    pub carbs: Option<i64>,
    pub fat: Option<i64>,
    pub fiber: Option<i64>,
    /// Lo que lleva una ración: alimentos de la tabla, con sus gramos, y lo demás.
    pub items: Vec<(String, f64)>,
    pub extra: Vec<Extra>,
    pub portions: i64,
    /// Días que les quedan.
    pub left: i64,
}

/// Lo que sobró de las comidas ya hechas de estos días, primero lo más antiguo.
fn leftover_list(db: &Connection, user: i64, now: NaiveDateTime) -> Result<Vec<Leftover>> {
    let today = walk::day_of(now);
    let eaten = crate::agenda::eaten(db, user, today)?;
    let mut st = db.prepare(&format!("SELECT day, meal, recipe, custom, done, {FREE}, {TWEAK} FROM menu m WHERE user_id=?1 AND day>=?2 AND day<=?3 AND portions>1 AND NOT skipped ORDER BY day, meal='cena'"))?;
    let rows = st.query_map(params![user, (today - Days::new(KEEPS as u64)).to_string(), today.to_string()], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, bool>(4)?, r.get::<_, i64>(5)?, r.get::<_, Option<String>>(6)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (day, meal, id, custom, done, portions, tweak) = row?;
        if portions < 1 || !(done || passed(&day, &meal, now) || eaten.iter().any(|e| e.meal == meal && day == today.to_string())) {
            continue;
        }
        let g = |x: Option<f64>| x.map(|x| x.round() as i64);
        let (name, kcal, [protein, carbs, fat, fiber], items, extra) = match custom.and_then(|c| serde_json::from_str::<Custom>(&c).ok()) {
            Some(c) => (c.name, c.kcal, [g(c.protein), g(c.carbs), g(c.fat), g(c.fiber)], c.items, c.extra),
            None => {
                let Some(r) = made(&id, tweak.as_deref()) else { continue };
                let (k, p) = nutrition(&r);
                let [c, f, fi] = more(&r);
                (r.nombre, g(Some(k)), [g(Some(p)), g(Some(c)), g(Some(f)), g(Some(fi))], r.con.into_iter().collect(), r.extra)
            }
        };
        let left = KEEPS - today.signed_duration_since(day.parse::<NaiveDate>()?).num_days();
        out.push(Leftover { key: format!("{day}|{meal}"), name, kcal, protein, carbs, fat, fiber, items, extra, portions, left });
    }
    Ok(out)
}

/// Marca una comida como hecha, y descuenta lo gastado; o la desmarca, y lo devuelve.
pub fn cook(db: &Connection, user: i64, day: &str, meal: &str, done: bool) -> Result<()> {
    if row(db, user, day, meal)?.1 == done {
        return Ok(());
    }
    if done && custom_of(db, user, day, meal)?.is_some() {
        return Err(anyhow!("en esa comida va otra cosa, no la receta"));
    }
    let was = wants(db, user, day, meal)?;
    let tx = db.unchecked_transaction()?;
    tx.execute("UPDATE menu SET done=?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, done])?;
    respend(&tx, user, day, meal, was)?;
    tx.commit()?;
    Ok(())
}

/// Comidas marcadas o hechas de un día: (cuál, receta).
pub fn chosen(db: &Connection, user: i64, day: NaiveDate) -> Result<Vec<(String, Recipe)>> {
    let mut st = db.prepare(&format!("SELECT meal, recipe, {TWEAK} FROM menu m WHERE user_id=?1 AND day=?2 AND (chosen OR done) AND custom IS NULL"))?;
    let rows = st.query_map(params![user, day.to_string()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)))?;
    let mut out: Vec<_> = rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().filter_map(|(m, id, t)| Some((m, made(&id, t.as_deref())?))).collect();
    out.sort_by_key(|(m, _)| MEALS.iter().position(|x| x == m));
    Ok(out.into_iter().map(|(m, r)| (["breakfast", "lunch", "snack", "dinner"][MEALS.iter().position(|x| *x == m).unwrap_or(1)].into(), r)).collect())
}

/// Lo de la tabla que es carne, pescado, huevo o lácteo. Lo que no está aquí es vegetal: un alimento nuevo de origen animal
/// tiene que entrar en su lista, o un plato con él saldría como vegano.
pub(crate) const MEAT: [&str; 12] = ["pollo", "pavo", "filete_pavo", "ternera", "lomo_cerdo", "pinchitos", "hamburguesa_pollo", "jamon_serrano", "chorizo", "salchichas", "lomo", "hamburguesa"];
pub(crate) const FISH: [&str; 7] = ["atun", "merluza", "sardinas", "salmon", "gambas", "caballa", "gambas_peladas"];
const EGG: [&str; 6] = ["huevo", "tortilla_patata", "mayonesa", "flan", "natillas", "magdalena"];
const DAIRY: [&str; 17] = [
    "leche", "leche_entera", "leche_desnatada", "yogur", "yogur_griego", "skyr", "requeson", "mozzarella", "feta", "queso", "queso_curado",
    "queso_fresco", "mantequilla", "helado", "flan", "natillas", "chocolate_leche",
];

/// Qué lleva, para quien no come de todo.
pub fn tags(r: &Recipe) -> Vec<&'static str> {
    let any = |list: &[&str]| r.con.keys().any(|i| list.contains(&i.as_str()));
    let (meat, fish, egg, dairy) = (any(&MEAT), any(&FISH), any(&EGG), any(&DAIRY));
    let mut t = Vec::new();
    for (yes, tag) in [(meat, "meat"), (fish, "fish"), (egg, "egg"), (dairy, "dairy")] {
        if yes {
            t.push(tag);
        }
    }
    if !meat && !fish {
        t.push(if egg || dairy { "vegetarian" } else { "vegan" });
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
    /// Para qué comidas es: (día, comida, receta).
    pub uses: Vec<(String, String, String)>,
    /// Envases o piezas que se compran y lo que pesa cada uno (0 en los básicos).
    pub packs: f64,
    pub unit: f64,
    /// Cambiado a mano en la lista: otra cantidad (`fixed`) o quitado (`skip`).
    pub fixed: bool,
    pub skip: bool,
    /// La cantidad se puso en gramos.
    pub grams: bool,
    /// Apuntado a mano en la cesta: se queda hasta que se compra o se quita, mire los días que mire la lista.
    pub manual: bool,
}

/// Lo cambiado a mano en la lista de la compra: cuántos envases comprar, o nada (`None`). Dura una semana o hasta que se
/// compra.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BuyFix {
    packs: Option<f64>,
    /// Se puso en gramos: se muestra en gramos (o kilos) y los envases pueden quedar a medias.
    #[serde(default)]
    grams: bool,
    day: String,
}

/// «500 g» o «1,5 kg».
fn weight(g: f64) -> String {
    if g >= 1000.0 { format!("{} kg", ((g / 100.0).round() / 10.0).to_string().replace('.', ",")) } else { format!("{} g", g.round()) }
}

const BUY_FIX: &str = "buy-fix";

fn buy_fixes(db: &Connection, today: NaiveDate) -> BTreeMap<String, BuyFix> {
    let all: BTreeMap<String, BuyFix> = crate::settings::text(db, BUY_FIX).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let from = (today - Days::new(6)).to_string();
    all.into_iter().filter(|(_, f)| f.day >= from).collect()
}

/// Cambia lo que se compra de algo: `packs` envases (con `grams`, puesto en gramos), nada (`None`) o, con `clear`, lo
/// que diga el menú.
pub fn set_buy(db: &Connection, item: &str, packs: Option<f64>, grams: bool, clear: bool, today: NaiveDate) -> Result<()> {
    if !BOOK.ingredients.contains_key(item) || packs.is_some_and(|p| !(0.0..=50.0).contains(&p)) {
        return Err(anyhow!("eso no se puede cambiar"));
    }
    let mut all = buy_fixes(db, today);
    if clear {
        all.remove(item);
    } else {
        all.insert(item.to_string(), BuyFix { packs: packs.map(|p| if grams { (p * 1000.0).round() / 1000.0 } else { p.round() }), grams, day: today.to_string() });
    }
    crate::settings::set_text(db, BUY_FIX, &serde_json::to_string(&all)?)
}

/// Lo apuntado a mano en la cesta: un alimento (`item`, en `packs` envases o en gramos) o cualquier otra cosa, con la
/// cantidad escrita (`amount`). Va por clave: el id del alimento, o «x:» y el nombre en minúsculas.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Manual {
    name: String,
    #[serde(default)]
    item: Option<String>,
    #[serde(default)]
    packs: f64,
    #[serde(default)]
    grams: bool,
    #[serde(default)]
    amount: String,
}

const BUY_MANUAL: &str = "buy-manual";

fn manuals(db: &Connection) -> BTreeMap<String, Manual> {
    crate::settings::text(db, BUY_MANUAL).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn set_manuals(db: &Connection, all: &BTreeMap<String, Manual>) -> Result<()> {
    crate::settings::set_text(db, BUY_MANUAL, &serde_json::to_string(all)?)
}

/// Apunta algo a mano en la cesta, o cambia su cantidad: un alimento del libro (`item`; con envase, `packs` envases o,
/// con `grams`, gramos puestos en envases) o cualquier otra cosa (`name`, con la cantidad escrita en `amount`).
pub fn add_buy(db: &Connection, item: Option<&str>, name: &str, packs: f64, grams: bool, amount: &str) -> Result<()> {
    let amount: String = amount.trim().chars().take(40).collect();
    let (key, m) = match item {
        Some(id) => {
            let Some(i) = BOOK.ingredients.get(id) else { return Err(anyhow!("ese alimento no está en la lista")) };
            if i.pack.is_some() && !(packs > 0.0 && packs <= 50.0) {
                return Err(anyhow!("pon cuánto (un número mayor que 0)"));
            }
            let packs = if grams { (packs * 1000.0).round() / 1000.0 } else { packs.round().max(1.0) };
            (id.to_string(), Manual { name: i.name.clone(), item: Some(id.into()), packs: if i.pack.is_some() { packs } else { 0.0 }, grams: grams && i.pack.is_some(), amount })
        }
        None => {
            let name: String = name.trim().chars().take(80).collect();
            if name.is_empty() {
                return Err(anyhow!("pon qué hay que comprar"));
            }
            // Si se escribe el nombre de un alimento, cuenta como ese alimento.
            if let Some((id, _)) = BOOK.ingredients.iter().find(|(_, i)| i.name.to_lowercase() == name.to_lowercase()) {
                let id = id.clone();
                return add_buy(db, Some(&id), "", if packs > 0.0 { packs } else { 1.0 }, grams, &amount);
            }
            (format!("x:{}", name.to_lowercase()), Manual { name, item: None, packs: 0.0, grams: false, amount })
        }
    };
    let mut all = manuals(db);
    all.insert(key, m);
    set_manuals(db, &all)
}

/// Quita de la cesta lo apuntado a mano.
pub fn drop_buy(db: &Connection, key: &str) -> Result<()> {
    let mut all = manuals(db);
    if all.remove(key).is_some() {
        set_manuals(db, &all)?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct InBasket {
    pub day: String,
    pub meal: String,
    pub name: String,
}

/// Lo que falta en casa para cada comida por hacer desde `now`, de todos los perfiles (la despensa es de la casa): (día,
/// comida, perfil) → nombres. Lo que hay se reparte por orden: primero las comidas de la cesta, por fecha; después las
/// demás, con lo que sobre. Así, si hay para la comida y no para la cena, a la cena le falta.
pub fn missing(db: &Connection, now: NaiveDateTime) -> Result<Missing> {
    Ok(share_out(db, now, None)?.0)
}

/// (día, comida, perfil) → lo que falta.
pub type Missing = BTreeMap<(String, String, i64), Vec<String>>;

/// Una comida por hacer y lo que gasta de casa: todas sus raciones o, si son sobras, lo que se les añade.
struct Pending {
    day: String,
    meal: String,
    user: i64,
    name: String,
    /// En la cesta, o sin comprar para ella.
    chosen: bool,
    nobuy: bool,
    con: BTreeMap<String, f64>,
}

/// Las comidas por hacer desde `now`, de todos los perfiles, con receta. De las sobras, solo las que llevan algo más; lo
/// que se les quita tampoco hace falta para cocinar su plato.
fn pending(db: &Connection, now: NaiveDateTime) -> Result<Vec<Pending>> {
    let mut st = db.prepare(&format!("SELECT day, meal, user_id, recipe, chosen, nobuy, portions, leftover_of, {TWEAK} FROM menu m WHERE NOT done AND NOT skipped AND custom IS NULL AND day>=?1"))?;
    let rows = st.query_map([walk::day_of(now).to_string()], |r| {
        let p = Pending { day: r.get(0)?, meal: r.get(1)?, user: r.get(2)?, name: String::new(), chosen: r.get(4)?, nobuy: r.get(5)?, con: BTreeMap::new() };
        Ok((p, r.get::<_, String>(3)?, r.get::<_, f64>(6)?, r.get::<_, Option<String>>(7)?, r.get::<_, Option<String>>(8)?))
    })?;
    let (mut out, mut leftovers) = (Vec::new(), Vec::new());
    for row in rows {
        let (p, id, portions, of, tweak) = row?;
        let Some(r) = made(&id, tweak.as_deref()).filter(|_| !passed(&p.day, &p.meal, now)) else { continue };
        match of {
            Some(key) => {
                let con = apart(db, p.user, &key, &r.con)?;
                leftovers.push((key, Pending { name: r.nombre, con, ..p }));
            }
            None => out.push(Pending { name: r.nombre, con: r.con.into_iter().map(|(i, g)| (i, g * portions)).collect(), ..p }),
        }
    }
    for (key, mut p) in leftovers {
        if let Some(from) = out.iter_mut().find(|o| o.user == p.user && format!("{}|{}", o.day, o.meal) == key) {
            for (i, g) in p.con.iter().filter(|(_, g)| **g < 0.0) {
                from.con.entry(i.clone()).and_modify(|x| *x += g);
            }
            from.con.retain(|_, g| *g > 0.0);
        }
        p.con.retain(|_, g| *g > 0.0);
        if !p.con.is_empty() {
            out.push(p);
        }
    }
    Ok(out)
}

/// El reparto de `missing`, y los gramos que quedan al llegar a la comida `stop` (o al final).
fn share_out(db: &Connection, now: NaiveDateTime, stop: Option<(&str, &str, i64)>) -> Result<(Missing, BTreeMap<String, f64>)> {
    let mut have: BTreeMap<String, f64> =
        db.prepare("SELECT item, grams FROM pantry")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut rows = pending(db, now)?;
    rows.sort_by_key(|p| (!p.chosen, p.day.clone(), MEALS.iter().position(|x| *x == p.meal), p.user));
    let mut out = BTreeMap::new();
    for Pending { day, meal, user, con, .. } in rows {
        if stop == Some((&day, &meal, user)) {
            break;
        }
        let mut lacks = Vec::new();
        for (item, need) in con {
            let i = &BOOK.ingredients[&item];
            if i.pack.is_none() {
                // Los básicos se dan por tenidos hasta que se diga que se han acabado.
                if have.get(&item).is_some_and(|h| *h <= 0.0) {
                    lacks.push(i.name.clone());
                }
                continue;
            }
            let got = have.entry(item).or_default();
            // El mismo margen que en la compra: por 10 g no falta nada.
            if *got < need * 0.95 {
                lacks.push(i.name.clone());
            }
            *got = (*got - need).max(0.0);
        }
        out.insert((day, meal, user), lacks);
    }
    Ok((out, have))
}

/// Hora a la que se da por pasada cada comida.
const PASSES: [u32; 4] = [12, 17, 20, 24];

/// Si una comida ya ha pasado: de un día anterior, o de hoy y pasada su hora.
pub fn passed(day: &str, meal: &str, now: NaiveDateTime) -> bool {
    let today = walk::day_of(now).to_string();
    day < today.as_str() || (day == today && MEALS.iter().position(|m| *m == meal).is_some_and(|i| walk::minute_of(now) >= PASSES[i] as i64 * 60))
}

/// Las comidas marcadas y aún sin hacer que no han pasado, de todos los perfiles.
pub fn basket(db: &Connection, now: NaiveDateTime) -> Result<Vec<InBasket>> {
    let mut out: Vec<InBasket> = pending(db, now)?.into_iter().filter(|p| p.chosen).map(|p| InBasket { day: p.day, meal: p.meal, name: p.name }).collect();
    out.sort_by_key(|b| (b.day.clone(), MEALS.iter().position(|x| *x == b.meal)));
    Ok(out)
}

/// Lo que piden las comidas marcadas, desde `today`, de todos los perfiles: la compra es de la casa. Con `days` o
/// `meals` no vacíos, solo esos días o esas comidas.
pub fn shopping(db: &Connection, now: NaiveDateTime, days: &[String], meals: &[String]) -> Result<Vec<Line>> {
    lines(db, now, |day, meal, chosen| chosen && (days.is_empty() || days.iter().any(|d| d == day)) && (meals.is_empty() || meals.iter().any(|m| m == meal)))
}

/// La lista de la compra de verdad: lo de la cesta y lo que piden las comidas hasta `last` (incluido), salvo las de
/// `skip` («día», «comida»: ya comidas). Solo lo que falta.
pub fn to_buy(db: &Connection, now: NaiveDateTime, last: NaiveDate, skip: &[(String, String)]) -> Result<Vec<Line>> {
    let last = last.to_string();
    let l = lines(db, now, |day, meal, chosen| (chosen || day <= last.as_str()) && !skip.iter().any(|(d, m)| d == day && m == meal))?;
    let fixes = buy_fixes(db, walk::day_of(now));
    let mut hand = manuals(db);
    let mut out: Vec<Line> = l
        .into_iter()
        .filter_map(|mut l| {
            // Lo apuntado a mano manda sobre lo que pide el menú.
            if let Some(m) = hand.remove(&l.id) {
                hand_line(&mut l, &m);
                return Some(l);
            }
            if !l.missing {
                return None;
            }
            match fixes.get(&l.id) {
                Some(BuyFix { packs: None, .. }) => l.skip = true,
                Some(BuyFix { packs: Some(p), grams, .. }) if l.unit > 0.0 => {
                    let (one, many) = BOOK.ingredients[&l.id].pack.as_ref().map(|(_, o, m)| (o.clone(), m.clone())).unwrap_or_default();
                    l.packs = *p;
                    l.after = l.have + p * l.unit;
                    l.amount = if *grams { weight(p * l.unit) } else { format!("{p} {}", if *p == 1.0 { one } else { many }) };
                    l.fixed = true;
                    l.grams = *grams;
                    l.skip = *p == 0.0;
                }
                _ => {}
            }
            Some(l)
        })
        .collect();
    let mut st = db.prepare("SELECT item, grams FROM pantry")?;
    let have: BTreeMap<String, f64> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for (key, m) in hand {
        let i = m.item.as_ref().and_then(|id| BOOK.ingredients.get(id));
        let got = m.item.as_ref().and_then(|id| have.get(id).copied()).unwrap_or(if i.is_some_and(|i| i.pack.is_none()) { 1.0 } else { 0.0 });
        let mut l = Line {
            id: key,
            name: m.name.clone(),
            aisle: i.map(|i| i.aisle.clone()).unwrap_or_else(|| "Otras cosas".into()),
            amount: String::new(),
            have: got,
            after: got,
            missing: true,
            uses: Vec::new(),
            packs: 0.0,
            unit: 0.0,
            fixed: false,
            skip: false,
            grams: false,
            manual: true,
        };
        hand_line(&mut l, &m);
        out.push(l);
    }
    let order = |l: &Line| BOOK_AISLES.iter().position(|a| *a == l.aisle).unwrap_or(BOOK_AISLES.len());
    out.sort_by(|a, b| order(a).cmp(&order(b)).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// Pone en la línea lo apuntado a mano: su cantidad, y lo que habrá en casa al comprarlo.
fn hand_line(l: &mut Line, m: &Manual) {
    l.manual = true;
    l.missing = true;
    l.skip = false;
    l.fixed = false;
    match m.item.as_ref().and_then(|id| BOOK.ingredients[id].pack.as_ref()) {
        Some((unit, one, many)) => {
            l.unit = *unit;
            l.packs = m.packs;
            l.grams = m.grams;
            l.after = l.have + m.packs * unit;
            l.amount = if m.grams { weight(m.packs * unit) } else { format!("{} {}", m.packs, if m.packs == 1.0 { one } else { many }) };
        }
        None => {
            l.unit = 0.0;
            l.packs = 0.0;
            l.amount = m.amount.clone();
            // Un básico: al comprarlo, vuelve a haber.
            l.after = if m.item.is_some() { 1.0f64.max(l.have) } else { 0.0 };
        }
    }
}

/// Lo que piden las comidas por hacer desde `now` que deja pasar `pick(día, comida, en la cesta)`.
fn lines(db: &Connection, now: NaiveDateTime, pick: impl Fn(&str, &str, bool) -> bool) -> Result<Vec<Line>> {
    let mut need: BTreeMap<String, f64> = BTreeMap::new();
    let mut uses: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
    for p in pending(db, now)?.into_iter().filter(|p| !p.nobuy && pick(&p.day, &p.meal, p.chosen)) {
        for (i, g) in p.con {
            uses.entry(i.clone()).or_default().push((p.day.clone(), p.meal.clone(), p.name.clone()));
            *need.entry(i).or_default() += g;
        }
    }
    let mut st = db.prepare("SELECT item, grams FROM pantry")?;
    let have: BTreeMap<String, f64> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut out: Vec<Line> = need
        .into_iter()
        .map(|(id, g)| {
            let id = id.as_str();
            let i = &BOOK.ingredients[id];
            let Some((unit, one, many)) = &i.pack else {
                // Los básicos se dan por tenidos hasta que se diga que se han acabado.
                let have = have.get(id).copied().unwrap_or(1.0);
                return Line { id: id.into(), name: i.name.clone(), aisle: i.aisle.clone(), amount: String::new(), have, after: 1.0, missing: have <= 0.0, uses: uses.remove(id).unwrap_or_default(), packs: 0.0, unit: 0.0, fixed: false, skip: false, grams: false, manual: false };
            };
            let got = have.get(id).copied().unwrap_or(0.0);
            // Un pequeño margen: por 10 g no se compra otro bote.
            let missing = got < g * 0.95;
            let packs = if missing { ((g * 0.95 - got) / unit).ceil().max(1.0) } else { (g / unit).ceil() };
            let amount = format!("{packs} {}", if packs == 1.0 { one } else { many });
            let mut u = uses.remove(id).unwrap_or_default();
            u.sort_by_key(|(d, m, _)| (d.clone(), MEALS.iter().position(|x| x == m)));
            Line { id: id.into(), name: i.name.clone(), aisle: i.aisle.clone(), amount, have: got, after: got + packs * unit, missing, uses: u, packs, unit: *unit, fixed: false, skip: false, grams: false, manual: false }
        })
        .collect();
    let order = |l: &Line| BOOK_AISLES.iter().position(|a| *a == l.aisle).unwrap_or(BOOK_AISLES.len());
    out.sort_by(|a, b| order(a).cmp(&order(b)).then(a.name.cmp(&b.name)));
    Ok(out)
}

const BOOK_AISLES: [&str; 9] =
    ["Verdura", "Fruta", "Legumbres y conservas", "Huevos y lácteos", "Despensa", "Frescos", "Carne", "Congelados", "Básicos"];

/// Cuánto hay de algo. Al pasar de no haber a haber, se apunta como comprado hoy, con la caducidad de siempre.
pub fn set_have(db: &Connection, item: &str, grams: f64, today: NaiveDate) -> Result<()> {
    if !BOOK.ingredients.contains_key(item) || !(0.0..=100_000.0).contains(&grams) {
        return Err(anyhow!("ese ingrediente no es válido"));
    }
    let before: Option<f64> = db.query_row("SELECT grams FROM pantry WHERE item=?1", [item], |r| r.get(0)).optional()?;
    // Comprado o apuntado: lo cambiado a mano en la lista ya no hace falta.
    if grams > before.unwrap_or(0.0) {
        let mut all = buy_fixes(db, today);
        if all.remove(item).is_some() {
            crate::settings::set_text(db, BUY_FIX, &serde_json::to_string(&all)?)?;
        }
    }
    // Lo apuntado a mano sale de la cesta al comprarlo (un básico que ya había cuenta igual).
    if grams > 0.0 && grams >= before.unwrap_or(0.0) {
        drop_buy(db, item)?;
    }
    if grams <= 0.0 {
        db.execute("INSERT INTO pantry (item, grams) VALUES (?1, 0) ON CONFLICT(item) DO UPDATE SET grams=0, bought=NULL, expires=NULL, in_grams=0", [item])?;
    } else if before.unwrap_or(0.0) <= 0.0 {
        let expires = shelf(item).map(|d| (today + Days::new(d)).to_string());
        db.execute(
            "INSERT INTO pantry (item, grams, bought, expires) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(item) DO UPDATE SET grams=?2, bought=?3, expires=?4",
            params![item, grams, today.to_string(), expires],
        )?;
    } else {
        db.execute("UPDATE pantry SET grams=?2 WHERE item=?1", params![item, grams])?;
    }
    Ok(())
}

/// Días que suele durar algo fresco desde que se compra. `None`: no corre prisa.
pub fn shelf(item: &str) -> Option<u64> {
    match item {
        "huevo" => Some(21),
        "yogur" | "yogur_griego" | "skyr" => Some(20),
        "col" | "lombarda" => Some(14),
        "queso_curado" | "queso" => Some(45),
        "pavo" => Some(7),
        "leche" | "leche_entera" => Some(7),
        "pan" => Some(4),
        "patata" | "cebolla" | "boniato" => Some(21),
        "manzana" | "naranja" | "mandarina" | "pera" => Some(12),
        "platano" | "fresas" | "champinones" | "espinacas" | "lechuga" => Some(4),
        _ => match BOOK.ingredients.get(item)?.aisle.as_str() {
            "Verdura" => Some(7),
            "Fruta" => Some(7),
            "Huevos y lácteos" | "Frescos" => Some(10),
            "Carne" => Some(3),
            _ => None,
        },
    }
}

#[derive(Debug, Serialize)]
pub struct Stock {
    /// «i:huevo» si es del recetario, «x:3» si se apuntó a mano.
    pub key: String,
    pub name: String,
    pub amount: String,
    /// Gramos, si es del recetario; y su envase: (gramos, uno, varios).
    pub grams: Option<f64>,
    pub pack: Option<(f64, String, String)>,
    pub bought: Option<String>,
    pub expires: Option<String>,
    /// Días que le quedan; negativo si ya ha caducado.
    pub left: Option<i64>,
    /// Se puso en gramos: la cantidad va en gramos (o kilos).
    pub in_grams: bool,
}

/// Lo que hay en casa: lo que lleva gramos (los básicos no) y lo apuntado a mano. Primero lo que caduca antes.
pub fn stock(db: &Connection, today: NaiveDate) -> Result<Vec<Stock>> {
    let left = |e: &Option<String>| e.as_deref().and_then(|e| e.parse::<NaiveDate>().ok()).map(|e| e.signed_duration_since(today).num_days());
    let mut out = Vec::new();
    let mut st = db.prepare("SELECT item, grams, bought, expires, in_grams FROM pantry WHERE grams > 0")?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, bool>(4)?)))? {
        let (item, g, bought, expires, in_grams) = row?;
        let Some(i) = BOOK.ingredients.get(&item).filter(|i| i.pack.is_some()) else { continue };
        let amount = if in_grams { weight(g) } else { packs(i, g) };
        out.push(Stock { key: format!("i:{item}"), name: i.name.clone(), amount, grams: Some(g), pack: i.pack.clone(), left: left(&expires), bought, expires, in_grams });
    }
    let mut st = db.prepare("SELECT id, name, amount, bought, expires FROM pantry_extra")?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?)))? {
        let (id, name, amount, bought, expires) = row?;
        out.push(Stock { key: format!("x:{id}"), name, amount, grams: None, pack: None, left: left(&expires), bought, expires, in_grams: false });
    }
    out.sort_by(|a, b| a.left.unwrap_or(i64::MAX).cmp(&b.left.unwrap_or(i64::MAX)).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// «1 bote», «2 latas», «½ bolsa».
fn packs(i: &Ingredient, g: f64) -> String {
    let Some((unit, one, many)) = &i.pack else { return String::new() };
    let n = (g / unit * 2.0).round() / 2.0;
    if n < 0.5 {
        return format!("un poco ({} g)", g.round());
    }
    let num = if n.fract() == 0.0 { format!("{n}") } else if n < 1.0 { "½".into() } else { format!("{} y ½", n.trunc()) };
    format!("{num} {}", if n > 1.0 { many } else { one })
}

fn date_ok(d: &Option<String>) -> Result<()> {
    match d {
        Some(d) if d.parse::<NaiveDate>().is_err() => Err(anyhow!("esa fecha no es válida")),
        _ => Ok(()),
    }
}

/// Cambia algo de la despensa. Con «i:…», gramos y fechas; con «x:…» o «x:» (nuevo), nombre, cantidad y fechas.
pub fn set_stock(db: &Connection, key: &str, name: &str, amount: &str, grams: Option<f64>, bought: Option<String>, expires: Option<String>) -> Result<()> {
    date_ok(&bought)?;
    date_ok(&expires)?;
    if let Some(item) = key.strip_prefix("i:") {
        if !BOOK.ingredients.get(item).is_some_and(|i| i.pack.is_some()) {
            return Err(anyhow!("ese ingrediente no es válido"));
        }
        let g = grams.filter(|g| (0.0..=100_000.0).contains(g)).ok_or_else(|| anyhow!("¿cuánto hay?"))?;
        db.execute(
            "INSERT INTO pantry (item, grams, bought, expires) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(item) DO UPDATE SET grams=?2, bought=?3, expires=?4",
            params![item, g, bought, expires],
        )?;
        return Ok(());
    }
    let id = key.strip_prefix("x:").ok_or_else(|| anyhow!("no se sabe qué es"))?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || amount.chars().count() > 40 {
        return Err(anyhow!("revisa el nombre y la cantidad"));
    }
    if id.is_empty() {
        db.execute("INSERT INTO pantry_extra (name, amount, bought, expires) VALUES (?1, ?2, ?3, ?4)", params![name, amount.trim(), bought, expires])?;
    } else {
        db.execute("UPDATE pantry_extra SET name=?2, amount=?3, bought=?4, expires=?5 WHERE id=?1", params![id.parse::<i64>()?, name, amount.trim(), bought, expires])?;
    }
    Ok(())
}

/// Si lo de la despensa se enseña en gramos (`on`) o en envases.
pub fn stock_in_grams(db: &Connection, item: &str, on: bool) -> Result<()> {
    db.execute("UPDATE pantry SET in_grams=?2 WHERE item=?1", params![item, on])?;
    Ok(())
}

/// Ya no queda.
pub fn drop_stock(db: &Connection, key: &str) -> Result<()> {
    match key.split_once(':') {
        Some(("i", item)) => db.execute("UPDATE pantry SET grams=0, bought=NULL, expires=NULL, in_grams=0 WHERE item=?1", [item])?,
        Some(("x", id)) => db.execute("DELETE FROM pantry_extra WHERE id=?1", [id.parse::<i64>()?])?,
        _ => return Err(anyhow!("no se sabe qué es")),
    };
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Food {
    pub id: String,
    pub name: String,
    pub aisle: String,
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub fiber: f64,
    pub pack: Option<(f64, String, String)>,
}

/// Todos los ingredientes del recetario, con lo que tienen por 100 g.
pub fn foods() -> Vec<Food> {
    BOOK.ingredients.iter().map(|(id, i)| Food { id: id.clone(), name: i.name.clone(), aisle: i.aisle.clone(), kcal: i.kcal, protein: i.protein, carbs: i.more[0], fat: i.more[1], fiber: i.more[2], pack: i.pack.clone() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dinner_lasts_until_five() {
        let t = |d: u32, h: u32| NaiveDate::from_ymd_opt(2027, 3, d).unwrap().and_hms_opt(h, 0, 0).unwrap();
        assert!(!passed("2027-03-01", "cena", t(1, 23)));
        assert!(passed("2027-03-01", "cena", t(2, 1)), "a la 1 la cena de ayer ya ha pasado");
        assert!(!passed("2027-03-02", "desayuno", t(2, 1)), "y el desayuno de hoy aún no ha llegado: hoy sigue siendo ayer");
    }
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
                "desayuno" => 150.0..520.0,
                "merienda" => 90.0..260.0,
                _ => 380.0..680.0,
            };
            assert!(range.contains(&k), "{}: {k:.0} kcal", r.id);
            let least = match r.comida.as_str() { "merienda" => 0.0, "desayuno" => 6.0, _ => 11.0 };
            assert!(p >= least, "{}: {p:.0} g", r.id);
        }
        for i in BOOK.ingredients.values().filter(|i| i.pack.is_some()) {
            assert!(BOOK_AISLES.contains(&i.aisle.as_str()), "{}", i.aisle);
        }
    }

    #[test]
    fn nutrients_add_up() {
        // Las kcal que salen de proteína, hidratos y grasa cuadran con las de la tabla. El alcohol y la fibra van aparte.
        for (id, i) in BOOK.ingredients.iter().filter(|(id, _)| !["cerveza", "vino"].contains(&id.as_str())) {
            let [c, f, fi] = i.more;
            assert!(fi <= c + 0.01 || fi <= 15.0, "{id}: más fibra que hidratos");
            let k = 4.0 * (i.protein + c - fi) + 9.0 * f + 2.0 * fi;
            assert!((k - i.kcal).abs() <= 25.0_f64.max(i.kcal * 0.15), "{id}: {k:.0} kcal calculadas, {} en la tabla", i.kcal);
        }
        let r = recipe("avena_platano").unwrap();
        assert!(more(r)[2] > 5.0, "la avena con plátano lleva fibra");
    }

    #[test]
    fn to_buy_is_the_real_list() {
        let (c, u) = mem();
        week(&c, u, mon(), 1900.0).unwrap();
        let d0 = mon().to_string();
        c.execute("UPDATE menu SET recipe='garbanzos_espinacas' WHERE meal='comida' AND day=?1", [&d0]).unwrap();
        let has = |skip: &[(String, String)], id: &str| to_buy(&c, at9(mon()), mon(), skip).unwrap().iter().any(|l| l.id == id);
        assert!(has(&[], "garbanzos"), "sin estar en la cesta, lo de hoy hay que comprarlo");
        assert!(!has(&[(d0.clone(), "comida".into())], "garbanzos"), "lo ya comido, no");
        set_have(&c, "garbanzos", 1000.0, mon()).unwrap();
        assert!(!has(&[], "garbanzos"), "lo que hay en casa, no");
        // Lo de la cesta de otro día, aunque quede lejos, sí.
        let d5 = (mon() + Days::new(5)).to_string();
        c.execute("UPDATE menu SET recipe='lentejas_verduras', chosen=1 WHERE meal='comida' AND day=?1", [&d5]).unwrap();
        assert!(has(&[], "zanahoria"));
        nobuy(&c, u, &d5, "comida", true).unwrap();
        assert!(!has(&[], "zanahoria") || week(&c, u, mon(), 1900.0).unwrap().iter().any(|m| m.day == d0 && m.recipe.con.contains_key("zanahoria")), "no comprar la quita de la cesta");
        choose(&c, u, &d5, "comida", true).unwrap();
        assert!(has(&[], "zanahoria"), "y volver a la cesta quita el no comprar");
        let get = |id: &str| to_buy(&c, at9(mon()), mon(), &[]).unwrap().into_iter().find(|l| l.id == id).unwrap();
        set_buy(&c, "zanahoria", Some(3.0), false, false, mon()).unwrap();
        let z = get("zanahoria");
        assert!(z.fixed && z.packs == 3.0 && z.amount.starts_with("3 "), "{}", z.amount);
        set_buy(&c, "zanahoria", None, false, false, mon()).unwrap();
        assert!(get("zanahoria").skip, "quitada de la lista, sin decir que se tiene");
        set_buy(&c, "zanahoria", Some(5.0), true, false, mon()).unwrap();
        assert!(get("zanahoria").amount.ends_with(" g") || get("zanahoria").amount.ends_with(" kg"), "en gramos: {}", get("zanahoria").amount);
        set_buy(&c, "zanahoria", None, false, false, mon()).unwrap();
        set_have(&c, "zanahoria", 1.0, mon()).unwrap();
        assert!(!get("zanahoria").skip, "al comprar algo, lo cambiado a mano se olvida");
        set_have(&c, "zanahoria", 0.0, mon()).unwrap();
        set_buy(&c, "zanahoria", None, false, false, mon()).unwrap();
        assert!(!to_buy(&c, at9(mon() + Days::new(7)), mon() + Days::new(7), &[]).unwrap().iter().any(|l| l.skip), "dura una semana");
        choose(&c, u, &d5, "comida", false).unwrap();
        assert!(!has(&[], "zanahoria") || week(&c, u, mon(), 1900.0).unwrap().iter().any(|m| m.day == d0 && m.recipe.con.contains_key("zanahoria")), "fuera de la cesta y lejos, no");
    }

    #[test]
    fn added_by_hand_stays_until_bought() {
        let (c, _) = mem();
        let get = |id: &str| to_buy(&c, at9(mon()), mon(), &[]).unwrap().into_iter().find(|l| l.id == id);
        add_buy(&c, None, " Lavavajillas ", 0.0, false, "1 bote").unwrap();
        let l = get("x:lavavajillas").unwrap();
        assert!(l.manual && l.amount == "1 bote" && l.aisle == "Otras cosas");
        assert!(add_buy(&c, None, "  ", 0.0, false, "").is_err());
        // Escrito con el nombre de un alimento, cuenta como ese alimento.
        add_buy(&c, None, "garbanzos cocidos", 2.0, false, "").unwrap();
        let g = get("garbanzos").unwrap();
        assert!(g.manual && g.packs == 2.0 && g.unit > 0.0 && g.after == g.have + 2.0 * g.unit);
        assert!(add_buy(&c, Some("garbanzos"), "", 0.0, false, "").is_err(), "un alimento con envase necesita cuánto");
        set_have(&c, "garbanzos", g.after, mon()).unwrap();
        assert!(get("garbanzos").is_none(), "comprado, sale");
        drop_buy(&c, "x:lavavajillas").unwrap();
        assert!(get("x:lavavajillas").is_none());
        // Un básico que ya había: al comprarlo, también sale.
        add_buy(&c, Some("sal"), "", 0.0, false, "").unwrap();
        assert!(get("sal").is_some_and(|l| l.manual));
        set_have(&c, "sal", 1.0, mon()).unwrap();
        assert!(get("sal").is_none());
    }

    #[test]
    fn custom_replaces_the_recipe() {
        let (c, u) = mem();
        let day = mon().to_string();
        week(&c, u, mon(), 1900.0).unwrap();
        choose(&c, u, &day, "comida", true).unwrap();
        assert!(!basket(&c, at9(mon())).unwrap().is_empty());
        let other = Custom { name: " Pizza ".into(), kcal: Some(800), protein: Some(30.04), carbs: None, fat: None, fiber: None, detail: None, ..Default::default() };
        set_custom(&c, u, &day, "comida", Some(other)).unwrap();
        let m = week(&c, u, mon(), 1900.0).unwrap().into_iter().find(|m| m.day == day && m.recipe.comida == "comida").unwrap();
        let got = m.custom.unwrap();
        assert_eq!((got.name.as_str(), got.protein), ("Pizza", Some(30.0)));
        assert!(basket(&c, at9(mon())).unwrap().is_empty(), "lo que lleva otra cosa no se compra");
        assert!(cook(&c, u, &day, "comida", true).is_err());
        set_custom(&c, u, &day, "comida", None).unwrap();
        assert_eq!(basket(&c, at9(mon())).unwrap().len(), 1, "al volver a la receta, vuelve a la cesta");
        let bad = Custom { name: "  ".into(), kcal: None, protein: None, carbs: None, fat: None, fiber: None, detail: None, ..Default::default() };
        assert!(set_custom(&c, u, &day, "comida", Some(bad)).is_err());
        set_custom(&c, u, &day, "cena", Some(Custom { name: "Sopa".into(), kcal: None, protein: None, carbs: None, fat: None, fiber: None, detail: None, ..Default::default() })).unwrap();
        swap(&c, u, &day, "cena").unwrap();
        assert!(week(&c, u, mon(), 1900.0).unwrap().iter().all(|m| m.custom.is_none()), "cambiar la receta quita lo otro");
    }

    #[test]
    fn weeks_are_varied() {
        for w in 0..30 {
            let m = mon() + Days::new(w * 7);
            let slots: Vec<_> = (0..7).flat_map(|d| MEALS.map(|x| (m + Days::new(d), x))).collect();
            let mut p = rate::Rater::empty(1900.0).fill(&slots, &[], &Dislikes::default());
            p.sort_by_key(|x| (x.0, MEALS.iter().position(|m| *m == x.1)));
            let p: Vec<Vec<&Recipe>> = p.chunks(4).map(|d| d.iter().map(|x| x.2).collect()).collect();
            for meal in [1, 3] {
                let ids: std::collections::BTreeSet<_> = p.iter().map(|d| &d[meal].id).collect();
                assert_eq!(ids.len(), 7, "semana {w}");
            }
            assert!(p.iter().flatten().filter(|r| r.ocasional).count() <= 1);
            assert!(p.windows(4).all(|d| d[..3].iter().all(|x| x[2].id != d[3][2].id)));
            assert!(p.windows(2).all(|d| d[0][0].id != d[1][0].id));
            let legumes = p.iter().filter(|d| d[1].con.keys().any(|i| BOOK.ingredients[i].aisle.starts_with("Leg"))).count();
            assert!(legumes >= 3, "semana {w}: {legumes} de legumbres");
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
        set_have(&c, "aceite", 0.0, mon()).unwrap();
        assert!(get("aceite").missing);
        set_have(&c, "garbanzos", chick.after, mon()).unwrap();
        assert!(!get("garbanzos").missing);
        cook(&c, u, &day, "comida", true).unwrap();
        cook(&c, u, &day, "comida", true).unwrap();
        assert_eq!(get("garbanzos").have, 560.0, "se descuenta una sola vez");
        cook(&c, u, &day, "comida", false).unwrap();
        assert_eq!(get("garbanzos").have, 800.0);
        // Pasado el día, esa comida ya no pide nada.
        assert_eq!(shopping(&c, at9(mon() + Days::new(1)), &[], &[]).unwrap().iter().find(|l| l.id == "huevo").unwrap().amount, "1 huevo");
        assert!(set_have(&c, "nada", 1.0, mon()).is_err());
        // Una receta retirada del recetario se cambia por otra si aún no se ha comido.
        c.execute("UPDATE menu SET recipe='retirada' WHERE meal='merienda' AND day=?1", [(mon() + Days::new(3)).to_string()]).unwrap();
        assert_eq!(week(&c, u, mon(), 1900.0).unwrap().len(), 28);
        let next = (mon() + Days::new(1)).to_string();
        assert_eq!(basket(&c, at9(mon())).unwrap().len(), 2);
        assert_eq!(basket(&c, at9(mon() + Days::new(1))).unwrap().len(), 1, "lo de días pasados ya no está");
        assert!(!shopping(&c, at9(mon()), std::slice::from_ref(&next), &["comida".into()]).unwrap().is_empty());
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
        // Pescado que no es atún y lácteos que no son la leche de siempre: antes salían como veganos.
        assert_eq!(t("merluza_horno_patatas"), ["fish"]);
        assert_eq!(t("sardinas_pimientos"), ["fish"]);
        assert_eq!(t("tostada_curado"), ["dairy", "vegetarian"]);
        assert_eq!(t("skyr_nueces"), ["dairy", "vegetarian"]);
        // Ningún plato vegano lleva algo de la tabla que no sea vegetal.
        let animal = ["huevo", "leche", "queso", "yogur", "atun", "pollo", "merluza", "sardinas", "requeson", "mozzarella", "feta", "skyr"];
        for r in BOOK.recipes.iter().filter(|r| tags(r) == ["vegan"]) {
            assert!(!r.con.keys().any(|i| animal.iter().any(|a| i.starts_with(a))), "{} no es vegano", r.id);
        }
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
    fn lunch_and_dinner_change_places() {
        let (c, u) = mem();
        week(&c, u, mon(), 1900.0).unwrap();
        let (d0, d1) = (mon().to_string(), (mon() + Days::new(1)).to_string());
        let at = |day: &str, meal: &str| week(&c, u, mon(), 1900.0).unwrap().into_iter().find(|m| m.day == day && m.recipe.comida == meal).unwrap();
        let (lunch, dinner) = (at(&d0, "comida").recipe.id, at(&d0, "cena").recipe.id);
        choose(&c, u, &d0, "cena", true).unwrap();
        leftovers(&c, u, &d0, "cena", Some((&d1, "comida"))).unwrap();
        exchange(&c, u, &d0).unwrap();
        let (a, b) = (at(&d0, "comida"), at(&d0, "cena"));
        assert_eq!((a.recipe.id.as_str(), b.recipe.id.as_str()), (dinner.as_str(), lunch.as_str()));
        assert!(a.chosen && !b.chosen && a.portions == 2 && b.portions == 1, "la cesta y el doble van con el plato");
        assert_eq!(at(&d1, "comida").leftover_of, Some(format!("{d0}|comida")), "y sus sobras lo siguen");
        assert_eq!(week(&c, u, mon(), 1900.0).unwrap().len(), 28);
        // Otra vez, como estaba.
        exchange(&c, u, &d0).unwrap();
        assert_eq!((at(&d0, "comida").recipe.id, at(&d0, "cena").recipe.id), (lunch.clone(), dinner));
        leftovers(&c, u, &d0, "cena", None).unwrap();
        leftovers(&c, u, &d0, "comida", Some((&d0, "cena"))).unwrap();
        assert!(exchange(&c, u, &d0).is_err(), "las sobras no van antes que el plato");
        leftovers(&c, u, &d0, "comida", None).unwrap();
        cook(&c, u, &d0, "comida", true).unwrap();
        assert!(exchange(&c, u, &d0).is_err(), "ya comida, no");
        // Una receta de cena se puede poner a mediodía; una de merienda, no.
        set_recipe(&c, u, &d1, "comida", "revuelto_champinones").unwrap();
        assert_eq!(at(&d1, "comida").recipe.id, "revuelto_champinones");
        assert!(set_recipe(&c, u, &d1, "comida", "tortitas_atun").is_err());
    }

    #[test]
    fn dislikes_leave_the_menu() {
        let (c, u) = mem();
        let meals = |c: &Connection| week(c, u, mon(), 1900.0).unwrap();
        let egg = meals(&c).iter().filter(|m| m.recipe.con.contains_key("huevo")).count();
        assert!(egg > 0);
        dislike(&c, u, "ingredient", "huevo", true, mon()).unwrap();
        assert!(meals(&c).iter().all(|m| !m.recipe.con.contains_key("huevo")), "fuera los huevos");
        let first = meals(&c)[1].recipe.id.clone();
        dislike(&c, u, "recipe", &first, true, mon()).unwrap();
        assert_ne!(meals(&c)[1].recipe.id, first);
        assert_eq!(dislikes(&c, u).unwrap().recipes, std::slice::from_ref(&first));
        dislike(&c, u, "recipe", &first, false, mon()).unwrap();
        assert!(dislikes(&c, u).unwrap().recipes.is_empty());
        assert!(dislike(&c, u, "ingredient", "sal", true, mon()).is_err(), "los básicos, no");
        // Y una semana nueva ya sale sin ellos.
        assert!(week(&c, u, mon() + Days::new(7), 1900.0).unwrap().iter().all(|m| !m.recipe.con.contains_key("huevo")));
    }

    #[test]
    fn leftovers_cook_twice_and_buy_once() {
        let (c, u) = mem();
        week(&c, u, mon(), 1900.0).unwrap();
        let (d0, d1) = (mon().to_string(), (mon() + Days::new(1)).to_string());
        c.execute("UPDATE menu SET recipe='garbanzos_espinacas', chosen=1 WHERE meal='comida' AND day=?1", [&d0]).unwrap();
        c.execute("UPDATE menu SET chosen=0", []).unwrap();
        c.execute("UPDATE menu SET chosen=1 WHERE meal='comida' AND day=?1", [&d0]).unwrap();
        let chick = |c: &Connection| shopping(c, at9(mon()), &[], &[]).unwrap().into_iter().find(|l| l.id == "garbanzos").map(|l| l.amount);
        assert_eq!(chick(&c).as_deref(), Some("1 bote"));
        leftovers(&c, u, &d0, "comida", Some((&d1, "comida"))).unwrap();
        let m = week(&c, u, mon(), 1900.0).unwrap();
        let next = m.iter().find(|x| x.day == d1 && x.recipe.comida == "comida").unwrap();
        assert_eq!((next.recipe.id.as_str(), next.leftover_of.as_deref()), ("garbanzos_espinacas", Some(format!("{d0}|comida").as_str())));
        assert_eq!(chick(&c).as_deref(), Some("2 botes"), "el doble, una sola vez");
        // Cambiar el plato de hoy cambia también las sobras.
        swap(&c, u, &d0, "comida").unwrap();
        let m = week(&c, u, mon(), 1900.0).unwrap();
        let (a, b) = (m.iter().find(|x| x.day == d0 && x.recipe.comida == "comida").unwrap(), m.iter().find(|x| x.day == d1 && x.recipe.comida == "comida").unwrap());
        assert_eq!(a.recipe.id, b.recipe.id);
        assert_eq!(a.portions, 2);
        leftovers(&c, u, &d0, "comida", None).unwrap();
        let m = week(&c, u, mon(), 1900.0).unwrap();
        assert!(m.iter().all(|x| x.leftover_of.is_none() && x.portions == 1));
        assert!(leftovers(&c, u, &d1, "comida", Some((&d0, "cena"))).is_err(), "hacia atrás, no");
        assert!(leftovers(&c, u, &d0, "merienda", Some((&d1, "comida"))).is_err());
    }

    #[test]
    fn spare_portions_wait_in_the_fridge() {
        let (c, u) = mem();
        week(&c, u, mon(), 1900.0).unwrap();
        let d = |n: u64| (mon() + Days::new(n)).to_string();
        let at = |n: u64, h: u32| (mon() + Days::new(n)).and_hms_opt(h, 0, 0).unwrap();
        let get = |day: &str, meal: &str| week(&c, u, mon(), 1900.0).unwrap().into_iter().find(|m| m.day == day && m.recipe.comida == meal).unwrap();
        let list = |n: u64, h: u32| use_up(&c, u, at(n, h), 1900.0).unwrap().leftovers;
        c.execute("UPDATE menu SET recipe='garbanzos_espinacas' WHERE meal='comida' AND day=?1", [&d(0)]).unwrap();
        set_have(&c, "garbanzos", 800.0, mon()).unwrap();
        spare(&c, u, &d(0), "comida", true).unwrap();
        assert!(list(0, 9).is_empty(), "sin cocinar, aún no hay sobras");
        cook(&c, u, &d(0), "comida", true).unwrap();
        let garbanzos = || c.query_row("SELECT grams FROM pantry WHERE item='garbanzos'", [], |r| r.get::<_, f64>(0)).unwrap();
        assert_eq!(garbanzos(), 320.0, "gasta las dos raciones");
        let key = format!("{}|comida", d(0));
        let l = list(0, 18);
        assert_eq!((l.len(), l[0].key.as_str(), l[0].portions, l[0].left), (1, key.as_str(), 1, 3));
        // Con sitio, deja de estar suelta; si al final se la salta, vuelve.
        use_leftover(&c, u, &key, &d(1), "cena").unwrap();
        let m = get(&d(1), "cena");
        assert_eq!((m.recipe.id.as_str(), m.leftover_of.as_deref()), ("garbanzos_espinacas", Some(key.as_str())));
        assert!(list(0, 18).is_empty());
        assert!(use_leftover(&c, u, &key, &d(2), "cena").is_err(), "solo había una");
        skip(&c, u, &d(1), "cena", true).unwrap();
        assert_eq!(list(1, 9).len(), 1);
        assert!(list(4, 9).is_empty(), "a los tres días ya no");
        assert!(use_leftover(&c, u, &key, &d(4), "comida").is_err());
        drop_leftover(&c, u, &key).unwrap();
        assert!(list(1, 9).is_empty());
        // Sobró al comerla, sin haberlo previsto: gasta otra ración. Y al deshacerlo, la devuelve.
        spare(&c, u, &d(0), "comida", true).unwrap();
        assert_eq!((garbanzos(), list(1, 9).len()), (80.0, 1));
        spare(&c, u, &d(0), "comida", false).unwrap();
        assert_eq!((garbanzos(), list(1, 9).len()), (320.0, 0));
        assert!(spare(&c, u, &d(0), "merienda", true).is_err());
        // De otra cosa que no es del recetario, también.
        let before = get(&d(3), "comida").recipe.id;
        set_custom(&c, u, &d(2), "comida", Some(Custom { name: "Cocido".into(), kcal: Some(600), protein: Some(30.0), carbs: None, fat: None, fiber: None, detail: None, ..Default::default() })).unwrap();
        spare(&c, u, &d(2), "comida", true).unwrap();
        let key = format!("{}|comida", d(2));
        assert_eq!(list(2, 18)[0].name, "Cocido");
        use_leftover(&c, u, &key, &d(3), "comida").unwrap();
        assert_eq!(get(&d(3), "comida").custom.unwrap().name, "Cocido");
        assert!(list(2, 18).is_empty());
        set_custom(&c, u, &d(3), "comida", None).unwrap();
        let m = get(&d(3), "comida");
        assert!(m.recipe.id == before && m.leftover_of.is_none() && list(2, 18).len() == 1, "al volver a la receta, quedan libres otra vez");
    }

    #[test]
    fn what_is_missing_goes_in_order() {
        let (c, u) = mem();
        week(&c, u, mon(), 1900.0).unwrap();
        let d = mon().to_string();
        c.execute("UPDATE menu SET recipe='garbanzos_espinacas' WHERE meal='comida' AND day=?1", [&d]).unwrap();
        c.execute("UPDATE menu SET recipe='potaje_acelgas' WHERE meal='cena' AND day=?1", [&d]).unwrap();
        c.execute("UPDATE menu SET done=1 WHERE meal IN ('desayuno', 'merienda') AND day=?1", [&d]).unwrap();
        for (i, g) in [("garbanzos", 500.0), ("huevo", 55.0), ("espinacas", 250.0), ("tomate_triturado", 400.0), ("acelgas", 500.0), ("patata", 300.0), ("cebolla", 200.0)] {
            set_have(&c, i, g, mon()).unwrap();
        }
        let get = |c: &Connection| missing(c, at9(mon())).unwrap();
        let m = get(&c);
        assert!(m[&(d.clone(), "comida".into(), u)].is_empty(), "para la comida hay de todo");
        assert_eq!(m[&(d.clone(), "cena".into(), u)], ["Huevos"], "el único huevo se lo lleva la comida");
        // Si la cena va en la cesta y la comida no, el huevo es para la cena.
        choose(&c, u, &d, "cena", true).unwrap();
        let m = get(&c);
        assert!(m[&(d.clone(), "cena".into(), u)].is_empty());
        assert_eq!(m[&(d.clone(), "comida".into(), u)], ["Huevos"]);
        // Saltada, no se queda nada.
        skip(&c, u, &d, "cena", true).unwrap();
        let m = get(&c);
        assert!(!m.contains_key(&(d.clone(), "cena".into(), u)));
        assert!(m[&(d.clone(), "comida".into(), u)].is_empty(), "el huevo vuelve a la comida");
        assert!(basket(&c, at9(mon())).unwrap().iter().all(|b| b.meal != "cena"), "ni se compra");
        skip(&c, u, &d, "cena", false).unwrap();
        // Lo hecho ya no cuenta.
        cook(&c, u, &d, "cena", true).unwrap();
        assert!(!get(&c).contains_key(&(d, "cena".into(), u)));
    }

    #[test]
    fn pantry_dates() {
        let (c, u) = mem();
        set_have(&c, "espinacas", 250.0, mon()).unwrap();
        set_have(&c, "garbanzos", 400.0, mon()).unwrap();
        set_stock(&c, "i:garbanzos", "", "", Some(200.0), None, None).unwrap();
        stock_in_grams(&c, "garbanzos", true).unwrap();
        let g = stock(&c, mon()).unwrap().into_iter().find(|s| s.key == "i:garbanzos").unwrap();
        assert!(g.in_grams && g.amount == "200 g", "{}", g.amount);
        drop_stock(&c, "i:garbanzos").unwrap();
        set_stock(&c, "i:garbanzos", "", "", Some(400.0), None, None).unwrap();
        assert!(!stock(&c, mon()).unwrap().into_iter().find(|s| s.key == "i:garbanzos").unwrap().in_grams, "acabado, se olvida");
        set_stock(&c, "x:", "Sobrasada", "1 paquete", None, None, Some((mon() + Days::new(1)).to_string())).unwrap();
        let s = stock(&c, mon() + Days::new(1)).unwrap();
        assert_eq!(s.iter().map(|x| (x.name.as_str(), x.left)).collect::<Vec<_>>(), [("Sobrasada", Some(0)), ("Espinacas", Some(3)), ("Garbanzos cocidos", None)]);
        let soon = use_up(&c, u, at9(mon() + Days::new(2)), 1900.0).unwrap();
        assert!(soon.soon.iter().any(|x| x.item == "espinacas") && soon.ideas.iter().any(|r| r.id == "garbanzos_espinacas"));
        drop_stock(&c, "i:espinacas").unwrap();
        drop_stock(&c, &s[0].key).unwrap();
        assert_eq!(stock(&c, mon()).unwrap().iter().map(|x| x.amount.as_str()).collect::<Vec<_>>(), ["1 bote"]);
        assert!(set_stock(&c, "x:", "", "", None, None, None).is_err());
        assert!(set_stock(&c, "i:espinacas", "", "", Some(100.0), Some("mañana".into()), None).is_err());
    }

    #[test]
    fn targets() {
        assert_eq!(target(80.0, 175.0, 40, true, 0.0), (2020.0, 96.0));
        assert_eq!(target(48.0, 160.0, 60, false, 0.0).0, 1430.0);
        assert!(target(52.0, 150.0, 80, false, -100.0).0 >= 1200.0);
        assert_eq!(target(80.0, 175.0, 40, true, 150.0).0, 2170.0);
        // Al bajar del peso que sobra, la referencia sube poco a poco.
        let steps: Vec<f64> = (0..40).map(|i| target(78.0 - i as f64 * 0.1, 175.0, 40, true, 0.0).0).collect();
        assert!(steps.windows(2).all(|w| (w[1] - w[0]).abs() <= 20.0), "{steps:?}");
    }

    #[test]
    fn amounts_read_well() {
        assert_eq!(grams("huevo", 110.0), "2 huevos");
        assert_eq!(grams("atun", 56.0), "1 lata de atún al natural");
        assert_eq!(grams("mozzarella", 60.0), "½ bola de mozzarella fresca");
        assert_eq!(grams("patata", 150.0), "150 g de patatas");
        assert_eq!(grams("leche_entera", 150.0), "150 ml de leche entera");
    }
}
