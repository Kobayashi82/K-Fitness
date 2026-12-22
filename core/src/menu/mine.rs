//! Las recetas que añade él, escritas a mano o rellenadas por la IA. Se guardan en `my_recipes` y salen en el menú y
//! en la lista de recetas como las del recetario. Al borrar una se queda en la base, retirada: lo ya comido o puesto
//! sigue teniendo su receta, pero no se vuelve a proponer.

use std::collections::BTreeSet;

use super::*;

/// Una receta suya, para una ración, tal como se escribe y se guarda.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mine {
    pub name: String,
    /// «desayuno», «comida», «merienda» o «cena». Las de comida y cena valen para las dos.
    pub meal: String,
    pub minutes: u32,
    /// Gramos de cada alimento de la tabla.
    #[serde(default)]
    pub con: BTreeMap<String, f64>,
    /// Lo que no está en la tabla, con lo que tiene por 100 g.
    #[serde(default)]
    pub extra: Vec<Extra>,
    #[serde(default)]
    pub steps: Vec<String>,
}

impl Mine {
    fn recipe(&self, id: &str) -> Recipe {
        Recipe {
            id: id.into(),
            nombre: self.name.clone(),
            comida: self.meal.clone(),
            minutos: self.minutes,
            ocasional: false,
            con: self.con.clone(),
            pasos: self.steps.clone(),
            extra: self.extra.clone(),
            mine: true,
        }
    }

    /// Recortada y con valores razonables, o un error que dice qué revisar.
    pub fn clean(self) -> Result<Mine> {
        let name: String = self.name.trim().chars().take(80).collect();
        if name.is_empty() {
            return Err(anyhow!("ponle un nombre"));
        }
        if !MEALS.contains(&self.meal.as_str()) {
            return Err(anyhow!("elige para qué comida es"));
        }
        if !(1..=600).contains(&self.minutes) {
            return Err(anyhow!("revisa los minutos"));
        }
        let ok = |g: f64| g > 0.0 && g <= 3000.0;
        if self.con.iter().any(|(i, g)| !BOOK.ingredients.contains_key(i) || !ok(*g)) || self.extra.iter().any(|e| !ok(e.grams) || !e.valid()) {
            return Err(anyhow!("revisa las cantidades"));
        }
        match self.con.len() + self.extra.len() {
            0 => return Err(anyhow!("añade lo que lleva")),
            41.. => return Err(anyhow!("lleva demasiadas cosas: como mucho, 40")),
            _ => {}
        }
        let steps: Vec<String> = self.steps.iter().map(|p| p.trim().chars().take(600).collect::<String>()).filter(|p| !p.is_empty()).take(30).collect();
        if steps.is_empty() {
            return Err(anyhow!("escribe cómo se hace"));
        }
        let m = Mine {
            name,
            meal: self.meal,
            minutes: self.minutes,
            con: self.con.into_iter().map(|(i, g)| (i, (g * 10.0).round() / 10.0)).collect(),
            extra: self.extra.into_iter().map(Extra::tidy).collect(),
            steps,
        };
        let kcal = nutrition(&m.recipe("")).0;
        if !(1.0..=3000.0).contains(&kcal) {
            return Err(anyhow!("revisa las cantidades: salen {kcal:.0} kcal la ración"));
        }
        Ok(m)
    }
}

/// Las suyas, cargadas: las borradas siguen aquí para lo ya puesto, pero no se proponen.
#[derive(Default)]
struct Shelf {
    list: Vec<&'static Recipe>,
    gone: BTreeSet<String>,
}

#[cfg(not(test))]
static SHELF: LazyLock<std::sync::Mutex<Shelf>> = LazyLock::new(Default::default);

#[cfg(not(test))]
fn shelf<R>(f: impl FnOnce(&mut Shelf) -> R) -> R {
    f(&mut SHELF.lock().unwrap())
}

// En las pruebas, cada una con las suyas: corren a la vez y cada una con su base.
#[cfg(test)]
thread_local! { static SHELF: std::cell::RefCell<Shelf> = Default::default(); }

#[cfg(test)]
fn shelf<R>(f: impl FnOnce(&mut Shelf) -> R) -> R {
    SHELF.with(|s| f(&mut s.borrow_mut()))
}

pub(super) fn find(id: &str) -> Option<&'static Recipe> {
    shelf(|s| s.list.iter().find(|r| r.id == id).copied())
}

pub(super) fn listed() -> Vec<&'static Recipe> {
    shelf(|s| s.list.iter().filter(|r| !s.gone.contains(&r.id)).copied().collect())
}

/// La pone (o la cambia) entre las cargadas. Las de antes no se sueltan: puede haber quien aún las esté leyendo, y
/// son pocas y pequeñas.
fn keep(id: &str, m: &Mine, gone: bool) {
    let r: &'static Recipe = Box::leak(Box::new(m.recipe(id)));
    shelf(|s| {
        match s.list.iter_mut().find(|x| x.id == id) {
            Some(x) => *x = r,
            None => s.list.push(r),
        }
        if gone {
            s.gone.insert(id.into());
        } else {
            s.gone.remove(id);
        }
    });
}

/// Carga las suyas de la base (al abrirla).
pub(crate) fn load(db: &Connection) -> Result<()> {
    let mut st = db.prepare("SELECT id, recipe, gone FROM my_recipes")?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))? {
        let (id, json, gone) = row?;
        // Una que no se entiende no impide abrir el programa: simplemente no sale.
        if let Ok(m) = serde_json::from_str::<Mine>(&json) {
            keep(&id, &m, gone);
        }
    }
    Ok(())
}

/// Una de las suyas, para corregirla.
pub fn get_mine(db: &Connection, id: &str) -> Result<Mine> {
    let json: String = db.query_row("SELECT recipe FROM my_recipes WHERE id=?1 AND NOT gone", [id], |r| r.get(0)).optional()?.ok_or_else(|| anyhow!("esa receta ya no está"))?;
    Ok(serde_json::from_str(&json)?)
}

/// Guarda una nueva (`id` vacío) o corrige una suya. Devuelve su id.
pub fn save_mine(db: &Connection, id: Option<&str>, m: Mine) -> Result<String> {
    let m = m.clean()?;
    let id = match id {
        Some(id) => {
            get_mine(db, id)?;
            id.to_string()
        }
        None => {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_micros();
            (0..).map(|n| format!("mia-{:x}", t + n)).find(|id| find(id).is_none()).unwrap_or_default()
        }
    };
    db.execute("INSERT INTO my_recipes (id, recipe) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET recipe=excluded.recipe, gone=0", params![id, serde_json::to_string(&m)?])?;
    keep(&id, &m, false);
    Ok(id)
}

/// La retira. Donde está puesta y queda por comer, va otra (salvo si en su lugar ya va otra cosa).
pub fn drop_mine(db: &Connection, id: &str, today: NaiveDate) -> Result<()> {
    let m = get_mine(db, id)?;
    db.execute("UPDATE my_recipes SET gone=1 WHERE id=?1", [id])?;
    keep(id, &m, true);
    let mut st = db.prepare("SELECT user_id, day, meal FROM menu WHERE recipe=?1 AND day>=?2 AND NOT done AND custom IS NULL AND leftover_of IS NULL")?;
    let rows = st.query_map(params![id, today.to_string()], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for (user, day, meal) in rows {
        swap(db, user, &day, &meal)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{body::Sex, db};

    fn mem() -> (Connection, i64) {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let u = db::save_user(&c, &db::UserInput { id: None, name: "A".into(), sex: Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap().id;
        (c, u)
    }

    fn tortilla() -> Mine {
        Mine {
            name: " Tortilla de calabacín ".into(),
            meal: "cena".into(),
            minutes: 20,
            con: [("huevo".to_string(), 110.0), ("calabacin".to_string(), 150.0)].into(),
            extra: vec![Extra { name: "salsa rara".into(), grams: 20.0, kcal100: 200.0, protein100: 1.0, carbs100: 10.0, fat100: 15.0, fiber100: 0.0 }],
            steps: vec!["Pica el calabacín.".into(), "  ".into(), "Cuájalo con el huevo.".into()],
        }
    }

    #[test]
    fn a_new_one_is_like_the_others() {
        let (c, _) = mem();
        let n = all().len();
        let id = save_mine(&c, None, tortilla()).unwrap();
        let r = recipe(&id).unwrap();
        assert!(r.mine && r.nombre == "Tortilla de calabacín" && r.pasos.len() == 2, "{r:?}");
        assert_eq!(all().len(), n + 1);
        assert!(pool("cena").iter().any(|x| x.id == id), "entra en el menú");
        // Corregida, la misma.
        save_mine(&c, Some(&id), Mine { minutes: 25, ..tortilla() }).unwrap();
        assert_eq!(recipe(&id).unwrap().minutos, 25);
        assert_eq!(all().len(), n + 1);
        assert_eq!(get_mine(&c, &id).unwrap().minutes, 25);
    }

    #[test]
    fn adjusting_it_keeps_what_is_not_in_the_table() {
        let (c, u) = mem();
        let id = save_mine(&c, None, tortilla()).unwrap();
        let monday = NaiveDate::from_ymd_opt(2027, 3, 1).unwrap();
        week(&c, u, monday, 2000.0).unwrap();
        set_recipe(&c, u, &monday.to_string(), "cena", &id).unwrap();
        let get = || week(&c, u, monday, 2000.0).unwrap().into_iter().find(|m| m.recipe.id == id).unwrap();
        adjust(&c, u, &monday.to_string(), "cena", Tweak { con: [("patata".to_string(), 100.0)].into(), extra: Some(tortilla().extra), name: None }, false, monday).unwrap();
        assert_eq!((get().recipe.nombre.as_str(), get().extra.len(), get().changed.len()), ("Tortilla de calabacín con patatas", 1, 1));
        adjust(&c, u, &monday.to_string(), "cena", Tweak::default(), false, monday).unwrap();
        assert_eq!((get().recipe.nombre.as_str(), get().extra.len()), ("Tortilla de calabacín", 1));
        adjust(&c, u, &monday.to_string(), "cena", Tweak { extra: Some(vec![]), ..Default::default() }, false, monday).unwrap();
        assert_eq!((get().recipe.nombre.as_str(), get().extra.len(), get().base_extra.len()), ("Tortilla de calabacín, sin salsa rara", 0, 1));
    }

    #[test]
    fn nonsense_is_refused() {
        let (c, _) = mem();
        assert!(save_mine(&c, None, Mine { name: " ".into(), ..tortilla() }).is_err());
        assert!(save_mine(&c, None, Mine { meal: "almuerzo".into(), ..tortilla() }).is_err());
        assert!(save_mine(&c, None, Mine { con: [("unicornio".to_string(), 10.0)].into(), ..tortilla() }).is_err());
        assert!(save_mine(&c, None, Mine { con: BTreeMap::new(), extra: vec![], ..tortilla() }).is_err());
        assert!(save_mine(&c, None, Mine { steps: vec![" ".into()], ..tortilla() }).is_err());
        assert!(save_mine(&c, Some("mia-no"), tortilla()).is_err(), "corregir una que no existe");
    }

    #[test]
    fn dropped_leaves_the_menu_but_not_the_past() {
        let (c, u) = mem();
        let id = save_mine(&c, None, tortilla()).unwrap();
        let monday = NaiveDate::from_ymd_opt(2027, 3, 1).unwrap();
        week(&c, u, monday, 2000.0).unwrap();
        let (past, next) = ((monday).to_string(), (monday + Days::new(3)).to_string());
        set_recipe(&c, u, &past, "cena", &id).unwrap();
        cook(&c, u, &past, "cena", true).unwrap();
        set_recipe(&c, u, &next, "cena", &id).unwrap();
        drop_mine(&c, &id, monday + Days::new(1)).unwrap();
        let w = week(&c, u, monday, 2000.0).unwrap();
        let at = |d: &str| w.iter().find(|m| m.day == d && m.recipe.comida == "cena").unwrap().recipe.id.clone();
        assert_eq!(at(&past), id, "lo comido sigue");
        assert_ne!(at(&next), id, "lo que queda, por otra");
        assert!(!all().iter().any(|r| r.id == id));
        assert!(get_mine(&c, &id).is_err());
    }
}
