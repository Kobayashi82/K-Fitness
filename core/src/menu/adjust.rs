//! Recetas ajustadas: con algo de más, de menos o con otra cantidad. El ajuste es de una comida del menú (`menu.tweak`)
//! o, si se pide, de la receta para siempre (`recipe_tweaks`). El de la comida manda sobre el de siempre.
//! Y lo que gasta de la despensa lo comido fuera de las recetas (`eaten.home`).

use super::*;

/// Algo que no está en la tabla, con lo que tiene por 100 g (lo calcula la IA).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Extra {
    pub name: String,
    pub grams: f64,
    pub kcal100: f64,
    pub protein100: f64,
    pub carbs100: f64,
    pub fat100: f64,
    pub fiber100: f64,
}

/// Lo que cambia de la receta, para una ración. Vacío, es la receta tal cual.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tweak {
    /// Gramos de cada ingrediente que cambia o se añade; 0, se quita.
    #[serde(default)]
    pub con: BTreeMap<String, f64>,
    #[serde(default)]
    pub extra: Vec<Extra>,
}

/// El ajuste de una comida (`m`, de `menu`): el suyo o, si no tiene, el de siempre de su receta.
pub(super) const TWEAK: &str = "COALESCE(m.tweak, (SELECT t.tweak FROM recipe_tweaks t WHERE t.user_id=m.user_id AND t.recipe=m.recipe))";

/// «huevo, tomate y maíz».
fn join(l: &[String]) -> String {
    match l {
        [] => String::new(),
        [a] => a.clone(),
        [a @ .., z] => format!("{} y {z}", a.join(", ")),
    }
}

impl Tweak {
    /// Solo lo que de verdad cambia de `base`, con valores razonables, o un error.
    fn clean(self, base: &Recipe) -> Result<Tweak> {
        let ok = |g: f64| (0.0..=3000.0).contains(&g);
        let per100 = |e: &Extra| (0.0..=900.0).contains(&e.kcal100) && [e.protein100, e.carbs100, e.fat100, e.fiber100].iter().all(|x| (0.0..=100.0).contains(x));
        if self.con.iter().any(|(i, g)| !BOOK.ingredients.contains_key(i) || !ok(*g))
            || self.extra.iter().any(|e| !ok(e.grams) || e.name.trim().is_empty() || !per100(e))
            || self.con.len() + self.extra.len() > 40
        {
            return Err(anyhow!("revisa las cantidades"));
        }
        let con = self.con.into_iter().map(|(i, g)| (i, (g * 10.0).round() / 10.0)).filter(|(i, g)| base.con.get(i).copied().unwrap_or(0.0) != *g).collect();
        let extra = self.extra.into_iter().filter(|e| e.grams > 0.0).map(|e| Extra { name: e.name.trim().chars().take(60).collect(), ..e }).collect();
        let t = Tweak { con, extra };
        let r = t.apply(base);
        if (r.con.is_empty() && r.extra.is_empty()) || nutrition(&r).0 > 5000.0 {
            return Err(anyhow!("revisa las cantidades"));
        }
        Ok(t)
    }

    pub fn is_empty(&self) -> bool {
        self.con.is_empty() && self.extra.is_empty()
    }

    /// La receta con el ajuste puesto; el nombre dice lo que se añade y lo que se quita.
    fn apply(&self, base: &Recipe) -> Recipe {
        let mut r = base.clone();
        let (mut more, mut less) = (Vec::new(), Vec::new());
        for (id, g) in &self.con {
            let Some(i) = BOOK.ingredients.get(id) else { continue };
            if *g > 0.0 {
                if r.con.insert(id.clone(), *g).is_none() {
                    more.push(i.name.to_lowercase());
                }
            } else if r.con.remove(id).is_some() {
                less.push(i.name.to_lowercase());
            }
        }
        more.extend(self.extra.iter().map(|e| e.name.to_lowercase()));
        r.extra = self.extra.clone();
        if !more.is_empty() {
            r.nombre += &format!(" + {}", join(&more));
        }
        if !less.is_empty() {
            r.nombre += &format!(" sin {}", join(&less));
        }
        r.nombre = r.nombre.chars().take(200).collect();
        r
    }
}

/// La receta `id` con su ajuste (JSON), si lo tiene.
pub(super) fn made(id: &str, tweak: Option<&str>) -> Option<Recipe> {
    let r = recipe(id)?;
    Some(tweak.and_then(|t| serde_json::from_str::<Tweak>(t).ok()).map_or_else(|| r.clone(), |t| t.apply(r)))
}

/// Lo que se cocina en esa comida: su receta, ajustada.
pub(super) fn dish(db: &Connection, user: i64, day: &str, meal: &str) -> Result<Option<Recipe>> {
    let (id, t): (String, Option<String>) =
        db.query_row(&format!("SELECT m.recipe, {TWEAK} FROM menu m WHERE m.user_id=?1 AND m.day=?2 AND m.meal=?3"), params![user, day, meal], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(made(&id, t.as_deref()))
}

/// Los ajustes de siempre: receta → ajuste (JSON).
pub(super) fn always(db: &Connection, user: i64) -> Result<BTreeMap<String, String>> {
    let mut st = db.prepare("SELECT recipe, tweak FROM recipe_tweaks WHERE user_id=?1")?;
    Ok(st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
}

/// Deja la receta ajustada así para siempre o, con `None`, como en el recetario. Lo ya hecho o pasado no cambia.
pub fn set_always(db: &Connection, user: i64, id: &str, t: Option<&Tweak>, today: NaiveDate) -> Result<()> {
    db.execute(
        &format!(
            "UPDATE menu AS m SET tweak=COALESCE({TWEAK}, '{{}}') WHERE m.user_id=?1 AND m.recipe=?2 AND m.tweak IS NULL AND (m.done OR m.day<?3
             OR m.leftover_of IN (SELECT x.day||'|'||x.meal FROM menu x WHERE x.user_id=?1 AND (x.done OR x.day<?3)))"
        ),
        params![user, id, today.to_string()],
    )?;
    match t.filter(|t| !t.is_empty()) {
        Some(t) => db.execute("INSERT INTO recipe_tweaks (user_id, recipe, tweak) VALUES (?1, ?2, ?3) ON CONFLICT(user_id, recipe) DO UPDATE SET tweak=?3", params![user, id, serde_json::to_string(t)?])?,
        None => db.execute("DELETE FROM recipe_tweaks WHERE user_id=?1 AND recipe=?2", params![user, id])?,
    };
    Ok(())
}

/// Ajusta la receta de una comida; con `keep`, también para las próximas veces. Las sobras que salgan de ella van igual.
/// Si ya estaba hecha, corrige lo gastado de casa; si ya estaba comida, lo apuntado.
pub fn adjust(db: &Connection, user: i64, day: &str, meal: &str, t: Tweak, keep: bool, today: NaiveDate) -> Result<()> {
    let (id, done, portions, of) = full_row(db, user, day, meal)?;
    if of.is_some() {
        return Err(anyhow!("son sobras: ya están hechas"));
    }
    if custom_of(db, user, day, meal)?.is_some() {
        return Err(anyhow!("en esa comida va otra cosa, no la receta"));
    }
    let base = recipe(&id).ok_or_else(|| anyhow!("esa receta ya no está"))?;
    let t = t.clean(base)?;
    let old = dish(db, user, day, meal)?;
    let new = t.apply(base);
    let json = serde_json::to_string(&t)?;
    let tx = db.unchecked_transaction()?;
    if keep {
        set_always(&tx, user, &id, Some(&t), today)?;
    }
    // Lo ha tocado él: el menú no la cambia sola.
    tx.execute("UPDATE menu SET tweak=?4, picked=1 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, json])?;
    tx.execute("UPDATE menu SET tweak=?3 WHERE user_id=?1 AND leftover_of=?2 AND custom IS NULL", params![user, format!("{day}|{meal}"), json])?;
    if done {
        if let Some(old) = &old {
            spend(&tx, old, -portions as f64)?;
        }
        spend(&tx, &new, portions as f64)?;
    }
    let (k, p) = nutrition(&new);
    let [c, f, fi] = more(&new);
    let n = crate::agenda::Amounts { kcal: Some(k.round() as i64), protein: Some(p.round()), carbs: Some(c.round()), fat: Some(f.round()), fiber: Some(fi.round()) };
    for e in crate::agenda::eaten(&tx, user, day.parse()?)?.iter().filter(|e| e.planned && e.meal == meal) {
        crate::agenda::fix_eaten(&tx, user, e.id, &new.nombre, n)?;
    }
    tx.commit()?;
    Ok(())
}

/// Lo de casa que lleva algo comido fuera de las recetas (`eaten.home`).
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Home {
    pub items: Vec<(String, f64)>,
    /// Comido fuera, o de otro: no gasta nada.
    pub away: bool,
    /// Lo descontado de verdad, para devolverlo igual.
    used: Vec<(String, f64)>,
}

/// Devuelve a la despensa lo que gastó algo comido.
pub(crate) fn give_back(db: &Connection, user: i64, eaten: i64) -> Result<()> {
    let home: Option<String> = db.query_row("SELECT home FROM eaten WHERE id=?1 AND user_id=?2", params![eaten, user], |r| r.get(0)).optional()?.flatten();
    let Some(mut h) = home.and_then(|h| serde_json::from_str::<Home>(&h).ok()) else { return Ok(()) };
    for (item, g) in std::mem::take(&mut h.used) {
        db.execute("UPDATE pantry SET grams=grams+?2 WHERE item=?1", params![item, g])?;
    }
    db.execute("UPDATE eaten SET home=?2 WHERE id=?1", params![eaten, serde_json::to_string(&h)?])?;
    Ok(())
}

/// Gasta de la despensa los alimentos de algo comido, `portions` veces. Si ya se habían descontado, los de antes vuelven.
pub fn use_home(db: &Connection, user: i64, eaten: i64, items: &[(String, f64)], away: bool, portions: f64) -> Result<()> {
    give_back(db, user, eaten)?;
    let have = |i: &str| -> Result<f64> { Ok(db.query_row("SELECT grams FROM pantry WHERE item=?1", [i], |r| r.get(0)).optional()?.unwrap_or(0.0)) };
    let mut h = Home { items: items.to_vec(), away, used: Vec::new() };
    for (item, g) in items.iter().filter(|_| !away) {
        // La leche que haya, si no es de la misma clase.
        let item = match item.as_str() {
            "leche" if have("leche")? <= 0.0 => "leche_entera",
            "leche_entera" if have("leche_entera")? <= 0.0 => "leche",
            i => i,
        };
        let g = (g * portions).min(have(item)?);
        if g > 0.0 && BOOK.ingredients.get(item).is_some_and(|i| i.pack.is_some()) {
            db.execute("UPDATE pantry SET grams=grams-?2 WHERE item=?1", params![item, g])?;
            h.used.push((item.into(), g));
        }
    }
    db.execute("UPDATE eaten SET home=?3 WHERE id=?1 AND user_id=?2", params![eaten, user, serde_json::to_string(&h)?])?;
    Ok(())
}

/// Pone al día lo que gasta de casa la otra cosa de una comida, si ya está comida: con sus raciones de más, y nada si
/// son sobras de otra.
pub fn settle(db: &Connection, user: i64, day: &str, meal: &str) -> Result<()> {
    let Some(c) = custom_of(db, user, day, meal)?.and_then(|c| serde_json::from_str::<Custom>(&c).ok()) else { return Ok(()) };
    let (_, _, portions, of) = full_row(db, user, day, meal)?;
    let leftover = match of.as_deref().and_then(|k| k.split_once('|')) {
        Some((d, m)) => custom_of(db, user, d, m)?.is_some(),
        None => false,
    };
    if let Some(e) = crate::agenda::eaten(db, user, day.parse()?)?.iter().find(|e| !e.planned && e.meal == meal) {
        use_home(db, user, e.id, &c.items, c.away, if leftover { 0.0 } else { portions as f64 })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{agenda, body::Sex, db};
    use chrono::{Local, TimeZone};

    const R: &str = "ensalada_lentejas_fresco";

    fn mon() -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap()
    }

    fn day(n: u64) -> String {
        (mon() + Days::new(n)).to_string()
    }

    fn mem() -> (Connection, i64) {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let u = db::save_user(&c, &db::UserInput { id: None, name: "A".into(), sex: Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap().id;
        week(&c, u, mon(), 1900.0).unwrap();
        c.execute("UPDATE menu SET recipe=?1 WHERE meal='comida' AND day IN (?2, ?3)", params![R, day(0), day(3)]).unwrap();
        (c, u)
    }

    fn get(c: &Connection, u: i64, n: u64, meal: &str) -> Meal {
        week(c, u, mon(), 1900.0).unwrap().into_iter().find(|m| m.day == day(n) && m.recipe.comida == meal).unwrap()
    }

    fn name(c: &Connection, u: i64, n: u64, meal: &str) -> String {
        get(c, u, n, meal).recipe.nombre
    }

    fn stock_of(c: &Connection, item: &str) -> f64 {
        c.query_row("SELECT grams FROM pantry WHERE item=?1", [item], |r| r.get(0)).unwrap()
    }

    /// Con huevo y sin pepino; las lentejas, las mismas.
    fn egg() -> Tweak {
        Tweak { con: BTreeMap::from([("huevo".to_string(), 55.0), ("pepino".into(), 0.0), ("lentejas".into(), 180.0)]), extra: vec![] }
    }

    fn eat(c: &Connection, u: i64, meal: &str, name: &str, planned: bool) -> i64 {
        let ts = Local.from_local_datetime(&mon().and_hms_opt(14, 0, 0).unwrap()).unwrap().timestamp();
        agenda::eat(c, u, ts, meal, name, agenda::Amounts::default(), planned).unwrap()
    }

    #[test]
    fn an_adjusted_dish_counts_everywhere() {
        let (c, u) = mem();
        let before = get(&c, u, 0, "comida");
        adjust(&c, u, &day(0), "comida", egg(), false, mon()).unwrap();
        let m = get(&c, u, 0, "comida");
        assert!(m.recipe.nombre.starts_with(&before.recipe.nombre) && m.recipe.nombre.contains(" + huevo") && m.recipe.nombre.contains(" sin pepino"), "{}", m.recipe.nombre);
        assert!(m.kcal > before.kcal + 50 && m.protein >= before.protein + 6);
        assert_eq!(m.changed.len(), 1);
        assert_eq!(name(&c, u, 3, "comida"), before.recipe.nombre, "solo esa comida");
        choose(&c, u, &day(0), "comida", true).unwrap();
        let ids: Vec<String> = shopping(&c, mon().and_hms_opt(9, 0, 0).unwrap(), &[], &[]).unwrap().into_iter().map(|l| l.id).collect();
        assert!(ids.contains(&"huevo".into()) && !ids.contains(&"pepino".into()));
        // Al cambiarla por la cena, el ajuste va con el plato.
        exchange(&c, u, &day(0)).unwrap();
        assert!(name(&c, u, 0, "cena").contains("sin pepino") && !name(&c, u, 0, "comida").contains("sin pepino"));
        // Y otra receta empieza de cero.
        swap(&c, u, &day(0), "cena").unwrap();
        assert!(c.query_row("SELECT tweak IS NULL FROM menu WHERE day=?1 AND meal='cena'", [day(0)], |r| r.get::<_, bool>(0)).unwrap());
        let bad = |t: Tweak| adjust(&c, u, &day(3), "comida", t, false, mon()).is_err();
        assert!(bad(Tweak { con: BTreeMap::from([("nada".to_string(), 5.0)]), extra: vec![] }));
        assert!(bad(Tweak { con: recipe(R).unwrap().con.keys().map(|k| (k.clone(), 0.0)).collect(), extra: vec![] }), "sin nada, no");
    }

    #[test]
    fn what_is_not_in_the_table_counts_too() {
        let (c, u) = mem();
        let before = get(&c, u, 0, "comida");
        let e = Extra { name: "Kimchi".into(), grams: 200.0, kcal100: 50.0, protein100: 5.0, carbs100: 5.0, fat100: 0.0, fiber100: 2.0 };
        adjust(&c, u, &day(0), "comida", Tweak { con: BTreeMap::new(), extra: vec![e] }, false, mon()).unwrap();
        let m = get(&c, u, 0, "comida");
        assert_eq!((m.kcal, m.protein), (before.kcal + 100, before.protein + 10));
        assert!(m.recipe.nombre.ends_with(" + kimchi") && m.needs.last().unwrap() == "200 g de kimchi");
    }

    #[test]
    fn adjusting_what_is_eaten_fixes_the_log_and_the_pantry() {
        let (c, u) = mem();
        set_have(&c, "huevo", 330.0, mon()).unwrap();
        set_have(&c, "pepino", 500.0, mon()).unwrap();
        cook(&c, u, &day(0), "comida", true).unwrap();
        eat(&c, u, "comida", "Ensalada", true);
        assert_eq!((stock_of(&c, "huevo"), stock_of(&c, "pepino")), (330.0, 400.0));
        adjust(&c, u, &day(0), "comida", egg(), false, mon()).unwrap();
        assert_eq!((stock_of(&c, "huevo"), stock_of(&c, "pepino")), (275.0, 500.0));
        let e = agenda::eaten(&c, u, mon()).unwrap().remove(0);
        assert_eq!((e.kcal, e.name.contains("huevo")), (Some(get(&c, u, 0, "comida").kcal), true));
        cook(&c, u, &day(0), "comida", false).unwrap();
        assert_eq!(stock_of(&c, "huevo"), 330.0);
    }

    #[test]
    fn always_is_for_the_next_ones() {
        let (c, u) = mem();
        cook(&c, u, &day(0), "comida", true).unwrap();
        let plain = name(&c, u, 0, "comida");
        adjust(&c, u, &day(3), "comida", egg(), true, mon() + Days::new(2)).unwrap();
        assert_eq!(name(&c, u, 0, "comida"), plain, "lo ya hecho no cambia");
        set_recipe(&c, u, &day(4), "comida", R).unwrap();
        assert!(name(&c, u, 4, "comida").contains("huevo") && get(&c, u, 4, "comida").always);
        // Por una vez, como en el recetario.
        adjust(&c, u, &day(4), "comida", Tweak::default(), false, mon()).unwrap();
        assert_eq!(name(&c, u, 4, "comida"), plain);
        set_always(&c, u, R, None, mon()).unwrap();
        set_recipe(&c, u, &day(5), "comida", R).unwrap();
        assert_eq!(name(&c, u, 5, "comida"), plain);
    }

    #[test]
    fn leftovers_are_the_same_dish() {
        let (c, u) = mem();
        adjust(&c, u, &day(0), "comida", egg(), false, mon()).unwrap();
        leftovers(&c, u, &day(0), "comida", Some((&day(1), "cena"))).unwrap();
        assert!(name(&c, u, 1, "cena").contains("huevo"));
        adjust(&c, u, &day(0), "comida", Tweak::default(), false, mon()).unwrap();
        assert!(!name(&c, u, 1, "cena").contains("huevo"));
        assert!(adjust(&c, u, &day(1), "cena", egg(), false, mon()).is_err(), "las sobras ya están hechas");
    }

    #[test]
    fn something_else_uses_the_pantry() {
        let (c, u) = mem();
        set_have(&c, "huevo", 165.0, mon()).unwrap();
        set_have(&c, "leche", 1000.0, mon()).unwrap();
        let food = |away| Custom { name: "Huevos".into(), items: vec![("huevo".into(), 110.0), ("leche_entera".into(), 200.0), ("pizza".into(), 100.0)], away, ..Default::default() };
        let left = || (stock_of(&c, "huevo"), stock_of(&c, "leche"));
        set_custom(&c, u, &day(0), "comida", Some(food(false))).unwrap();
        assert_eq!(left().0, 165.0, "sin comer, no gasta");
        let id = eat(&c, u, "comida", "Huevos", false);
        settle(&c, u, &day(0), "comida").unwrap();
        settle(&c, u, &day(0), "comida").unwrap();
        assert_eq!(left(), (55.0, 800.0), "una sola vez, y la leche que haya");
        // Ha sobrado: gasta otra ración, hasta donde hay.
        spare(&c, u, &day(0), "comida", true).unwrap();
        assert_eq!(left(), (0.0, 600.0));
        use_leftover(&c, u, &format!("{}|comida", day(0)), &day(0), "cena").unwrap();
        eat(&c, u, "cena", "Huevos", false);
        settle(&c, u, &day(0), "cena").unwrap();
        assert_eq!(left().1, 600.0, "las sobras no gastan otra vez");
        let fix = |away| {
            fix_custom(&c, u, &day(0), "comida", food(away)).unwrap();
            settle(&c, u, &day(0), "comida").unwrap();
        };
        fix(true);
        assert_eq!(left(), (165.0, 1000.0), "fuera de casa, nada");
        fix(false);
        assert_eq!(left(), (0.0, 600.0));
        agenda::uneat(&c, u, id).unwrap();
        assert_eq!(left(), (165.0, 1000.0), "si al final no, vuelve lo justo");
    }
}
