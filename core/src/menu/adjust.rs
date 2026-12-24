//! Recetas ajustadas: con algo de más, de menos o con otra cantidad. El ajuste es de una comida del menú (`menu.tweak`)
//! o, si se pide, de la receta para siempre (`recipe_tweaks`). El de la comida manda sobre el de siempre.
//! Las sobras también se ajustan: solo gastan lo que se les añade, y lo que se les quita sigue en casa.
//! Y lo que gasta de la despensa cada comida: la receta (`menu.used`) y lo comido fuera de ellas (`eaten.home`).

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

impl Extra {
    pub(super) fn valid(&self) -> bool {
        (0.0..=3000.0).contains(&self.grams) && !self.name.trim().is_empty() && (0.0..=900.0).contains(&self.kcal100)
            && [self.protein100, self.carbs100, self.fat100, self.fiber100].iter().all(|x| (0.0..=100.0).contains(x))
    }

    pub(super) fn tidy(self) -> Extra {
        Extra { name: self.name.trim().chars().take(60).collect(), grams: (self.grams * 10.0).round() / 10.0, ..self }
    }
}

/// Gramos de cada alimento de la tabla.
pub(super) type Amounts = BTreeMap<String, f64>;

/// Lo que cambia de la receta, para una ración. Vacío, es la receta tal cual.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tweak {
    /// Gramos de cada ingrediente que cambia o se añade; 0, se quita.
    #[serde(default)]
    pub con: BTreeMap<String, f64>,
    /// Lo que no está en la tabla, entero. Sin decirlo, lo de la receta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Vec<Extra>>,
    /// El nombre que le ha puesto él. Sin él, sale solo de lo que lleva.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// El ajuste de una comida (`m`, de `menu`): el suyo o, si no tiene, el de siempre de su receta.
pub(super) const TWEAK: &str = "COALESCE(m.tweak, (SELECT t.tweak FROM recipe_tweaks t WHERE t.user_id=m.user_id AND t.recipe=m.recipe))";

impl Tweak {
    /// Solo lo que de verdad cambia de `base`, con valores razonables, o un error.
    fn clean(self, base: &Recipe) -> Result<Tweak> {
        let extra = self.extra.unwrap_or_else(|| base.extra.clone());
        if self.con.iter().any(|(i, g)| !BOOK.ingredients.contains_key(i) || !(0.0..=3000.0).contains(g)) || !extra.iter().all(Extra::valid) || self.con.len() + extra.len() > 40 {
            return Err(anyhow!("revisa las cantidades"));
        }
        let con = self.con.into_iter().map(|(i, g)| (i, (g * 10.0).round() / 10.0)).filter(|(i, g)| base.con.get(i).copied().unwrap_or(0.0) != *g).collect();
        let extra = Some(extra.into_iter().filter(|e| e.grams > 0.0).map(Extra::tidy).collect()).filter(|e| *e != base.extra);
        let mut t = Tweak { con, extra, name: None };
        let r = t.apply(base);
        if (r.con.is_empty() && r.extra.is_empty()) || nutrition(&r).0 > 5000.0 {
            return Err(anyhow!("revisa las cantidades"));
        }
        t.name = self.name.map(|n| n.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect::<String>()).filter(|n| !n.is_empty());
        Ok(t)
    }

    /// Sin el nombre, si es el que le tocaría solo. `plate`: el plato del que son estas sobras, si él le puso nombre; el
    /// suyo sale de ese.
    fn named(mut self, base: &Recipe, plate: Option<&Recipe>) -> Tweak {
        let r = self.apply(base);
        let auto = title(plate.unwrap_or(base), &r.con, &r.extra);
        self.name = self.name.filter(|n| *n != auto).or(plate.map(|_| auto));
        self
    }

    pub fn is_empty(&self) -> bool {
        self.con.is_empty() && self.extra.is_none() && self.name.is_none()
    }

    /// La receta con el ajuste puesto, con el nombre que le haya dado él o, si no, el que le toca (`title`).
    fn apply(&self, base: &Recipe) -> Recipe {
        let mut r = base.clone();
        for (id, g) in self.con.iter().filter(|(id, _)| BOOK.ingredients.contains_key(*id)) {
            if *g > 0.0 {
                r.con.insert(id.clone(), *g);
            } else {
                r.con.remove(id);
            }
        }
        if let Some(extra) = &self.extra {
            r.extra = extra.clone();
        }
        r.nombre = self.name.clone().unwrap_or_else(|| title(base, &r.con, &r.extra));
        r
    }

    /// El ajuste de unas sobras (`t`, sobre el plato del que son, ya ajustado con `self`), sobre la receta.
    fn then(mut self, t: Tweak) -> Tweak {
        self.con.extend(t.con);
        Tweak { con: self.con, extra: t.extra.or(self.extra), name: t.name }
    }

    /// Los cambios que unas sobras (`mine`) tenían sobre su plato (`old`), con el plato como queda ahora (`new`).
    fn follow(base: &Recipe, mine: &Recipe, old: &Recipe, new: &Recipe) -> Tweak {
        let at = |r: &Recipe, i: &str| r.con.get(i).copied().unwrap_or(0.0);
        let con = [base, mine, old, new].iter().flat_map(|r| r.con.keys()).map(|i| (i.clone(), if at(mine, i) == at(old, i) { at(new, i) } else { at(mine, i) })).collect();
        Tweak { con, extra: Some(if mine.extra == old.extra { new.extra.clone() } else { mine.extra.clone() }), name: None }
    }
}

/// La receta `id` con su ajuste (JSON), si lo tiene.
pub(super) fn made(id: &str, tweak: Option<&str>) -> Option<Recipe> {
    let r = recipe(id)?;
    Some(tweak.and_then(|t| serde_json::from_str::<Tweak>(t).ok()).map_or_else(|| r.clone(), |t| t.apply(r)))
}

/// El ajuste que manda en una comida.
fn tweak_of(db: &Connection, user: i64, day: &str, meal: &str) -> Result<Tweak> {
    let t: Option<String> = db.query_row(&format!("SELECT {TWEAK} FROM menu m WHERE m.user_id=?1 AND m.day=?2 AND m.meal=?3"), params![user, day, meal], |r| r.get(0)).optional()?.flatten();
    Ok(t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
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

/// El ajuste `t` de una comida, sobre su receta. Si son sobras, viene sobre el plato del que son.
fn over(db: &Connection, user: i64, base: &Recipe, of: Option<&str>, t: Tweak) -> Result<Tweak> {
    let Some((d, m)) = of.and_then(|k| k.split_once('|')) else { return Ok(t.clean(base)?.named(base, None)) };
    let from = tweak_of(db, user, d, m)?;
    let plate = from.name.is_some().then(|| from.apply(base));
    Ok(from.then(t).clean(base)?.named(base, plate.as_ref()))
}

/// Cómo se llamaría una comida con ese ajuste, si no se le pone otro nombre.
pub fn propose(db: &Connection, user: i64, day: &str, meal: &str, t: Tweak) -> Result<String> {
    let (id, _, _, of) = full_row(db, user, day, meal)?;
    let base = recipe(&id).ok_or_else(|| anyhow!("esa receta ya no está"))?;
    Ok(over(db, user, base, of.as_deref(), Tweak { name: None, ..t })?.apply(base).nombre)
}

/// Ajusta la receta de una comida; con `keep`, también para las próximas veces. Las sobras que salgan de ella van igual,
/// salvo lo que se les haya cambiado a ellas. Si son sobras, `t` es sobre el plato del que son, y solo las cambia a ellas.
/// Si ya estaba hecha, corrige lo gastado de casa; si ya estaba comida, lo apuntado.
pub fn adjust(db: &Connection, user: i64, day: &str, meal: &str, t: Tweak, keep: bool, today: NaiveDate) -> Result<()> {
    let (id, _, _, of) = full_row(db, user, day, meal)?;
    if custom_of(db, user, day, meal)?.is_some() {
        return Err(anyhow!("en esa comida va otra cosa, no la receta"));
    }
    let base = recipe(&id).ok_or_else(|| anyhow!("esa receta ya no está"))?;
    let t = over(db, user, base, of.as_deref(), t)?;
    let was_named = tweak_of(db, user, day, meal)?.name.is_some();
    let old = dish(db, user, day, meal)?.unwrap_or_else(|| base.clone());
    let new = t.apply(base);
    let mut all = vec![(day.to_string(), meal.to_string(), t.clone())];
    let mut st = db.prepare("SELECT day, meal FROM menu WHERE user_id=?1 AND leftover_of=?2 AND custom IS NULL")?;
    for row in st.query_map(params![user, format!("{day}|{meal}")], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (d, m) = row?;
        let Some(mine) = dish(db, user, &d, &m)? else { continue };
        // Su nombre, si se lo puso él; si no, el que le toque ahora.
        let own = Some(mine.nombre.clone()).filter(|n| *n != title(if was_named { &old } else { base }, &mine.con, &mine.extra));
        let follows = Tweak { name: own, ..Tweak::follow(base, &mine, &old, &new) }.clean(base);
        all.push((d, m, follows.map_or_else(|_| t.clone(), |f| f.named(base, t.name.is_some().then_some(&new)))));
    }
    // Lo que pedían antes de cambiar nada: el de unas sobras depende de su plato.
    let was = all.iter().map(|(d, m, _)| wants(db, user, d, m)).collect::<Result<Vec<_>>>()?;
    let tx = db.unchecked_transaction()?;
    if keep && of.is_none() {
        set_always(&tx, user, &id, Some(&t), today)?;
    }
    for ((d, m, t), was) in all.iter().zip(was) {
        tx.execute("UPDATE menu SET tweak=?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, d, m, serde_json::to_string(t)?])?;
        respend(&tx, user, d, m, was)?;
        let r = t.apply(base);
        let (k, p) = nutrition(&r);
        let [c, f, fi] = more(&r);
        let n = crate::agenda::Amounts { kcal: Some(k.round() as i64), protein: Some(p.round()), carbs: Some(c.round()), fat: Some(f.round()), fiber: Some(fi.round()) };
        for e in crate::agenda::eaten(&tx, user, d.parse()?)?.iter().filter(|e| e.planned && e.meal == *m) {
            crate::agenda::fix_eaten(&tx, user, e.id, &r.nombre, n)?;
        }
    }
    // Lo ha tocado él: el menú no la cambia sola.
    tx.execute("UPDATE menu SET picked=1 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal])?;
    tx.commit()?;
    Ok(())
}

/// Saca de la despensa esos gramos, hasta donde haya, o los devuelve si son negativos. Dice los que ha movido.
fn draw(db: &Connection, item: &str, g: f64) -> Result<f64> {
    let Some(have) = db.query_row("SELECT grams FROM pantry WHERE item=?1", [item], |r| r.get::<_, f64>(0)).optional()? else { return Ok(0.0) };
    let g = g.min(have.max(0.0));
    db.execute("UPDATE pantry SET grams=grams-?2 WHERE item=?1", params![item, g])?;
    Ok(g)
}

/// Los alimentos de la tabla de una ración de lo que se come ahí: de la otra cosa o, si no, de la receta.
fn portion(db: &Connection, user: i64, day: &str, meal: &str) -> Result<Option<Amounts>> {
    if let Some(c) = custom_of(db, user, day, meal)?.and_then(|c| serde_json::from_str::<Custom>(&c).ok()) {
        return Ok(Some(sum(&c.items)));
    }
    Ok(dish(db, user, day, meal)?.map(|r| r.con))
}

fn sum(items: &[(String, f64)]) -> Amounts {
    items.iter().fold(Amounts::new(), |mut a, (i, g)| {
        *a.entry(i.clone()).or_default() += g;
        a
    })
}

/// Lo que cambia de `was` a `now`: en positivo, lo añadido; en negativo, lo quitado.
pub(super) fn differ(was: &Amounts, now: &Amounts) -> Amounts {
    let at = |a: &Amounts, i: &str| a.get(i).copied().unwrap_or(0.0);
    was.keys().chain(now.keys()).map(|i| (i.clone(), at(now, i) - at(was, i))).filter(|(_, g)| *g != 0.0).collect()
}

/// Lo que llevan de más o de menos unas sobras (`now`, de la comida `key`) que el plato del que son.
pub(super) fn apart(db: &Connection, user: i64, key: &str, now: &Amounts) -> Result<Amounts> {
    let Some((d, m)) = key.split_once('|') else { return Ok(Amounts::new()) };
    Ok(portion(db, user, d, m)?.map_or_else(Amounts::new, |was| differ(&was, now)))
}

/// Lo que unas sobras gastan de casa: lo añadido. Lo quitado vuelve, si de verdad se había gastado al hacer su plato.
fn leftover_wants(db: &Connection, user: i64, key: &str, now: &Amounts) -> Result<Amounts> {
    let mut w = apart(db, user, key, now)?;
    if let Some((d, m)) = key.split_once('|').filter(|_| w.values().any(|g| *g < 0.0)) {
        let was = portion(db, user, d, m)?.unwrap_or_default();
        let others = (full_row(db, user, d, m)?.2 - 1) as f64;
        let used = if custom_of(db, user, d, m)?.is_some() {
            let mut all = Vec::new();
            for e in crate::agenda::eaten(db, user, d.parse()?)?.iter().filter(|e| !e.planned && e.meal == m) {
                all.extend(home_of(db, user, e.id)?.unwrap_or_default().used);
            }
            sum(&all)
        } else {
            used_of(db, user, d, m)?.unwrap_or_default()
        };
        for (i, g) in w.iter_mut().filter(|(_, g)| **g < 0.0) {
            let spare = used.get(i).copied().unwrap_or(0.0) - was.get(i).copied().unwrap_or(0.0) * others;
            *g = g.max(-spare.max(0.0));
        }
    }
    Ok(w)
}

/// Lo que una comida ya hecha pide a la despensa: sus raciones o, si son sobras, lo suyo de más. Sin hacer, nada.
pub(super) fn wants(db: &Connection, user: i64, day: &str, meal: &str) -> Result<Amounts> {
    let (_, done, portions, of) = full_row(db, user, day, meal)?;
    let Some(r) = dish(db, user, day, meal)?.filter(|_| done) else { return Ok(Amounts::new()) };
    let mut w = match of {
        Some(key) => leftover_wants(db, user, &key, &r.con)?,
        None => r.con.into_iter().map(|(i, g)| (i, g * portions as f64)).collect(),
    };
    w.retain(|i, g| *g != 0.0 && BOOK.ingredients[i].pack.is_some());
    Ok(w)
}

/// Lo que de verdad se descontó al hacer esa comida, si se sabe.
fn used_of(db: &Connection, user: i64, day: &str, meal: &str) -> Result<Option<Amounts>> {
    let u: Option<String> = db.query_row("SELECT used FROM menu WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal], |r| r.get(0)).optional()?.flatten();
    Ok(u.and_then(|u| serde_json::from_str(&u).ok()))
}

/// Pone al día lo descontado de casa por una comida, después de cambiarla: antes pedía `was`.
pub(super) fn respend(db: &Connection, user: i64, day: &str, meal: &str, was: Amounts) -> Result<()> {
    let now = wants(db, user, day, meal)?;
    // Lo hecho antes de guardarlo (2026-12-22) se da por gastado entero.
    let mut used = used_of(db, user, day, meal)?.unwrap_or_else(|| was.clone());
    let items: std::collections::BTreeSet<String> = was.keys().chain(now.keys()).chain(used.keys()).cloned().collect();
    for i in items {
        let at = |a: &Amounts| a.get(&i).copied().unwrap_or(0.0);
        let (a, b, u) = (at(&was), at(&now), at(&used));
        // Si solo cambia la cantidad, se mueve la diferencia: lo comprado después no se gasta ahora.
        let next = if a > 0.0 && b > a {
            u + draw(db, &i, b - a)?
        } else if a > 0.0 && b > 0.0 {
            u - draw(db, &i, u.min(b) - u)?.abs()
        } else {
            draw(db, &i, -u)?;
            draw(db, &i, b)?
        };
        used.insert(i, next);
    }
    used.retain(|_, g| *g != 0.0);
    let json = if now.is_empty() { None } else { Some(serde_json::to_string(&used)?) };
    db.execute("UPDATE menu SET used=?4 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, day, meal, json])?;
    Ok(())
}

/// Lo de casa que lleva algo comido fuera de las recetas (`eaten.home`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Home {
    #[serde(default)]
    pub items: Vec<(String, f64)>,
    /// Lo que lleva que no está en la tabla.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<Extra>,
    /// Comido fuera, o de otro: no gasta nada.
    #[serde(default)]
    pub away: bool,
    /// Una ración de las sobras de esa comida («día|comida»), comida fuera del menú.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leftover: Option<String>,
    /// Lo descontado de verdad, para devolverlo igual.
    #[serde(default)]
    used: Vec<(String, f64)>,
}

impl Home {
    pub fn new(items: Vec<(String, f64)>, extra: Vec<Extra>, away: bool, leftover: Option<String>) -> Home {
        Home { items, extra, away, leftover, used: Vec::new() }
    }
}

fn home_of(db: &Connection, user: i64, eaten: i64) -> Result<Option<Home>> {
    let home: Option<String> = db.query_row("SELECT home FROM eaten WHERE id=?1 AND user_id=?2", params![eaten, user], |r| r.get(0)).optional()?.flatten();
    Ok(home.and_then(|h| serde_json::from_str(&h).ok()))
}

/// Devuelve a la despensa lo que gastó algo comido.
fn give_back(db: &Connection, user: i64, eaten: i64) -> Result<()> {
    let Some(mut h) = home_of(db, user, eaten)? else { return Ok(()) };
    for (item, g) in std::mem::take(&mut h.used) {
        draw(db, &item, -g)?;
    }
    db.execute("UPDATE eaten SET home=?2 WHERE id=?1", params![eaten, serde_json::to_string(&h)?])?;
    Ok(())
}

/// Algo comido se quita: vuelve lo que gastó y, si era una ración de sobras, vuelve a quedar.
pub(crate) fn forget(db: &Connection, user: i64, eaten: i64) -> Result<()> {
    give_back(db, user, eaten)?;
    if let Some(key) = home_of(db, user, eaten)?.and_then(|h| h.leftover) {
        db.execute("UPDATE menu SET gone=MAX(0, gone-1) WHERE user_id=?1 AND day||'|'||meal=?2", params![user, key])?;
    }
    Ok(())
}

/// Gasta de la despensa los alimentos de algo comido, `portions` veces, o, si es una ración de sobras, solo lo que se le
/// añade. Si ya se habían descontado, los de antes vuelven.
pub fn use_home(db: &Connection, user: i64, eaten: i64, mut h: Home, portions: f64) -> Result<()> {
    match (home_of(db, user, eaten)?.and_then(|h| h.leftover), &h.leftover) {
        // Al corregirlo, sigue siendo la misma ración.
        (Some(key), _) => h.leftover = Some(key),
        (None, Some(key)) => {
            let (d, m) = key.split_once('|').ok_or_else(|| anyhow!("no se sabe de qué son las sobras"))?;
            full_row(db, user, d, m)?;
            if free(db, user, d, m)? < 1 {
                return Err(anyhow!("no quedan raciones de sobra"));
            }
            db.execute("UPDATE menu SET gone=gone+1 WHERE user_id=?1 AND day=?2 AND meal=?3", params![user, d, m])?;
        }
        _ => {}
    }
    let want = match &h.leftover {
        Some(key) => leftover_wants(db, user, key, &sum(&h.items))?,
        None => sum(&h.items).into_iter().map(|(i, g)| (i, g * portions)).collect(),
    };
    fill(db, user, eaten, h, want)
}

/// Cambia lo que gasta algo comido por `want` (en negativo, lo que vuelve a casa).
fn fill(db: &Connection, user: i64, eaten: i64, mut h: Home, want: Amounts) -> Result<()> {
    give_back(db, user, eaten)?;
    let have = |i: &str| -> Result<f64> { Ok(db.query_row("SELECT grams FROM pantry WHERE item=?1", [i], |r| r.get(0)).optional()?.unwrap_or(0.0)) };
    h.used.clear();
    for (item, g) in want.iter().filter(|_| !h.away) {
        // La leche que haya, si no es de la misma clase.
        let item = match item.as_str() {
            "leche" if *g > 0.0 && have("leche")? <= 0.0 => "leche_entera",
            "leche_entera" if *g > 0.0 && have("leche_entera")? <= 0.0 => "leche",
            i => i,
        };
        if BOOK.ingredients.get(item).is_some_and(|i| i.pack.is_some()) {
            let g = draw(db, item, *g)?;
            if g != 0.0 {
                h.used.push((item.into(), g));
            }
        }
    }
    db.execute("UPDATE eaten SET home=?3 WHERE id=?1 AND user_id=?2", params![eaten, user, serde_json::to_string(&h)?])?;
    Ok(())
}

/// Pone al día lo que gasta de casa la otra cosa de una comida, si ya está comida: con sus raciones de más o, si son
/// sobras de otra, solo lo que se les ha añadido.
pub fn settle(db: &Connection, user: i64, day: &str, meal: &str) -> Result<()> {
    let Some(c) = custom_of(db, user, day, meal)?.and_then(|c| serde_json::from_str::<Custom>(&c).ok()) else { return Ok(()) };
    let (_, _, portions, of) = full_row(db, user, day, meal)?;
    let mut leftover = None;
    if let Some(key) = &of && let Some((d, m)) = key.split_once('|') && custom_of(db, user, d, m)?.is_some() {
        leftover = Some(key);
    }
    if let Some(e) = crate::agenda::eaten(db, user, day.parse()?)?.iter().find(|e| !e.planned && e.meal == meal) {
        let h = Home::new(c.items, c.extra, c.away, None);
        match leftover {
            Some(key) => {
                let want = leftover_wants(db, user, key, &sum(&h.items))?;
                fill(db, user, e.id, h, want)?;
            }
            None => use_home(db, user, e.id, h, portions as f64)?,
        }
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
        Tweak { con: BTreeMap::from([("huevo".to_string(), 55.0), ("pepino".into(), 0.0), ("lentejas".into(), 180.0)]), ..Default::default() }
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
        assert_eq!((before.recipe.nombre.as_str(), m.recipe.nombre.as_str()), ("Ensalada de lentejas, tomate y queso fresco", "Ensalada de lentejas, tomate y queso fresco con huevo, sin pepino"));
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
        assert!(bad(Tweak { con: BTreeMap::from([("nada".to_string(), 5.0)]), ..Default::default() }));
        assert!(bad(Tweak { con: recipe(R).unwrap().con.keys().map(|k| (k.clone(), 0.0)).collect(), ..Default::default() }), "sin nada, no");
    }

    #[test]
    fn what_is_not_in_the_table_counts_too() {
        let (c, u) = mem();
        let before = get(&c, u, 0, "comida");
        let e = Extra { name: "Kimchi".into(), grams: 200.0, kcal100: 50.0, protein100: 5.0, carbs100: 5.0, fat100: 0.0, fiber100: 2.0 };
        adjust(&c, u, &day(0), "comida", Tweak { extra: Some(vec![e]), ..Default::default() }, false, mon()).unwrap();
        let m = get(&c, u, 0, "comida");
        assert_eq!((m.kcal, m.protein), (before.kcal + 100, before.protein + 10));
        assert!(m.recipe.nombre.ends_with(" con kimchi") && m.needs.last().unwrap() == "200 g de kimchi");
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
    }

    fn change(con: &[(&str, f64)]) -> Tweak {
        Tweak { con: con.iter().map(|(i, g)| (i.to_string(), *g)).collect(), ..Default::default() }
    }

    fn missing_of(c: &Connection, u: i64, n: u64, meal: &str) -> Option<Vec<String>> {
        missing(c, mon().and_hms_opt(9, 0, 0).unwrap()).unwrap().get(&(day(n), meal.into(), u)).cloned()
    }

    /// Lo que piden el pisto y sus sobras, sin contar lo que hay en casa.
    fn to_get(c: &Connection) -> Amounts {
        let all = pending(c, mon().and_hms_opt(9, 0, 0).unwrap()).unwrap();
        sum(&all.into_iter().filter(|p| p.day <= day(1) && p.name.starts_with("Pisto")).flat_map(|p| p.con).collect::<Vec<_>>())
    }

    #[test]
    fn leftovers_can_change_too() {
        let (c, u) = mem();
        let key = format!("{}|comida", day(0));
        set_recipe(&c, u, &day(0), "comida", "pisto_huevo").unwrap();
        for (i, g) in [("huevo", 660.0), ("patata", 1000.0), ("calabacin", 1000.0)] {
            set_have(&c, i, g, mon()).unwrap();
        }
        cook(&c, u, &day(0), "comida", true).unwrap();
        spare(&c, u, &day(0), "comida", true).unwrap();
        assert_eq!((stock_of(&c, "huevo"), stock_of(&c, "calabacin")), (440.0, 750.0));
        use_leftover(&c, u, &key, &day(0), "cena").unwrap();
        assert_eq!(missing_of(&c, u, 0, "cena"), None, "tal cual, no les falta nada");
        // En vez de huevo, patatas.
        adjust(&c, u, &day(0), "cena", change(&[("huevo", 0.0), ("patata", 200.0)]), true, mon()).unwrap();
        let (from, m) = (get(&c, u, 0, "comida"), get(&c, u, 0, "cena"));
        assert_eq!((from.recipe.nombre.as_str(), m.recipe.nombre.as_str()), ("Pisto con huevo", "Pisto con patatas"));
        assert_eq!((from.kcal, m.kcal, m.adds.as_slice()), (491, 488, ["200 g de patatas".to_string()].as_slice()));
        assert!(m.parts.iter().any(|p| p.id == "huevo" && p.grams == 0.0 && p.base == 110.0) && !m.always, "solo esa ración");
        assert_eq!((m.leftover_of.as_ref(), from.free), (Some(&key), 0));
        assert_eq!(missing_of(&c, u, 0, "cena"), Some(vec![]));
        set_have(&c, "patata", 0.0, mon()).unwrap();
        assert_eq!(missing_of(&c, u, 0, "cena"), Some(vec!["Patatas".to_string()]));
        assert_eq!(to_get(&c), BTreeMap::from([("patata".to_string(), 200.0)]), "solo se compra lo añadido");
        set_have(&c, "patata", 1000.0, mon()).unwrap();
        // Al comerlas gastan las patatas, y los huevos siguen en casa.
        let stock = || (stock_of(&c, "huevo"), stock_of(&c, "patata"), stock_of(&c, "calabacin"));
        cook(&c, u, &day(0), "cena", true).unwrap();
        eat(&c, u, "cena", "Pisto", true);
        assert_eq!(stock(), (550.0, 800.0, 750.0));
        adjust(&c, u, &day(0), "cena", change(&[("patata", 300.0)]), false, mon()).unwrap();
        assert_eq!(stock(), (440.0, 700.0, 750.0));
        assert!(agenda::eaten(&c, u, mon()).unwrap()[0].name.ends_with("huevo y patatas"));
        cook(&c, u, &day(0), "cena", false).unwrap();
        assert_eq!(stock(), (440.0, 1000.0, 750.0));
    }

    #[test]
    fn leftovers_keep_their_own_changes() {
        let (c, u) = mem();
        set_recipe(&c, u, &day(0), "comida", "pisto_huevo").unwrap();
        leftovers(&c, u, &day(0), "comida", Some((&day(1), "cena"))).unwrap();
        assert_eq!(to_get(&c)["huevo"], 220.0);
        adjust(&c, u, &day(1), "cena", change(&[("huevo", 0.0), ("patata", 200.0)]), false, mon()).unwrap();
        assert_eq!((to_get(&c)["huevo"], to_get(&c)["patata"], to_get(&c)["calabacin"]), (110.0, 200.0, 250.0), "lo que no llevarán no se compra");
        // Lo que se cambie luego en el plato va también a ellas, menos lo que ya era suyo.
        adjust(&c, u, &day(0), "comida", change(&[("pan", 0.0), ("huevo", 55.0)]), false, mon()).unwrap();
        let m = get(&c, u, 1, "cena");
        let at = |i: &str| m.parts.iter().find(|p| p.id == i).map_or(0.0, |p| p.grams);
        assert_eq!((at("pan"), at("huevo"), at("patata")), (0.0, 0.0, 200.0));
        // Otras sobras en su lugar: las de antes quedan libres.
        set_recipe(&c, u, &day(0), "cena", "pisto_huevo").unwrap();
        spare(&c, u, &day(0), "cena", true).unwrap();
        use_leftover(&c, u, &format!("{}|cena", day(0)), &day(1), "cena").unwrap();
        assert_eq!((get(&c, u, 0, "comida").free, get(&c, u, 0, "cena").free, name(&c, u, 1, "cena").as_str()), (1, 0, "Pisto con huevo"));
    }

    #[test]
    fn he_can_name_it() {
        let (c, u) = mem();
        set_recipe(&c, u, &day(0), "comida", "pisto_huevo").unwrap();
        leftovers(&c, u, &day(0), "comida", Some((&day(1), "cena"))).unwrap();
        let named = |t: Tweak, n: &str| Tweak { name: Some(n.into()), ..t };
        let potato = || change(&[("huevo", 0.0), ("patata", 200.0)]);
        assert_eq!(propose(&c, u, &day(0), "comida", named(potato(), "Otro")).unwrap(), "Pisto con patatas", "la propuesta no mira el suyo");
        // Lo propuesto no se guarda como suyo: si cambia lo que lleva, cambia el nombre.
        adjust(&c, u, &day(0), "comida", named(potato(), "Pisto con patatas"), false, mon()).unwrap();
        assert_eq!(tweak_of(&c, u, &day(0), "comida").unwrap().name, None);
        adjust(&c, u, &day(0), "comida", named(potato(), "  Pisto   de la casa "), false, mon()).unwrap();
        assert!(tweak_of(&c, u, &day(0), "comida").unwrap().name.is_some());
        assert_eq!((name(&c, u, 0, "comida").as_str(), name(&c, u, 1, "cena").as_str()), ("Pisto de la casa", "Pisto de la casa"), "y sus sobras");
        assert!(!get(&c, u, 1, "cena").recipe.con.contains_key("huevo"), "lo quitado antes no les vuelve al ajustar otra vez el plato");
        // Las sobras cambiadas parten del nombre de su plato, o llevan el suyo.
        adjust(&c, u, &day(1), "cena", change(&[("atun", 80.0)]), false, mon()).unwrap();
        assert_eq!(name(&c, u, 1, "cena"), "Pisto de la casa con atún");
        adjust(&c, u, &day(0), "comida", named(potato(), "Pisto de mi madre"), false, mon()).unwrap();
        assert_eq!(name(&c, u, 1, "cena"), "Pisto de mi madre con atún", "sigue al plato");
        adjust(&c, u, &day(0), "comida", potato(), false, mon()).unwrap();
        assert_eq!(name(&c, u, 1, "cena"), "Pisto con atún y patatas", "también cuando deja de tener nombre");
        adjust(&c, u, &day(1), "cena", named(change(&[]), "Cena rápida"), false, mon()).unwrap();
        adjust(&c, u, &day(0), "comida", Tweak::default(), false, mon()).unwrap();
        assert_eq!((name(&c, u, 0, "comida").as_str(), name(&c, u, 1, "cena").as_str()), ("Pisto con huevo", "Cena rápida"));
    }

    #[test]
    fn only_what_was_spent_comes_back() {
        let (c, u) = mem();
        set_recipe(&c, u, &day(0), "comida", "pisto_huevo").unwrap();
        set_have(&c, "huevo", 110.0, mon()).unwrap();
        spare(&c, u, &day(0), "comida", true).unwrap();
        cook(&c, u, &day(0), "comida", true).unwrap();
        assert_eq!(stock_of(&c, "huevo"), 0.0);
        use_leftover(&c, u, &format!("{}|comida", day(0)), &day(0), "cena").unwrap();
        adjust(&c, u, &day(0), "cena", change(&[("huevo", 0.0)]), false, mon()).unwrap();
        cook(&c, u, &day(0), "cena", true).unwrap();
        assert_eq!(stock_of(&c, "huevo"), 0.0, "solo había para el plato");
        cook(&c, u, &day(0), "cena", false).unwrap();
        cook(&c, u, &day(0), "comida", false).unwrap();
        assert_eq!(stock_of(&c, "huevo"), 110.0);
    }

    #[test]
    fn leftovers_of_something_else_change_alone() {
        let (c, u) = mem();
        for (i, g) in [("lentejas", 1000.0), ("huevo", 330.0), ("patata", 1000.0)] {
            set_have(&c, i, g, mon()).unwrap();
        }
        let rare = Extra { name: "Kimchi".into(), grams: 50.0, kcal100: 20.0, protein100: 1.0, carbs100: 2.0, fat100: 0.0, fiber100: 1.0 };
        let food = |items: &[(&str, f64)]| Custom { name: "Lentejas".into(), items: items.iter().map(|(i, g)| (i.to_string(), *g)).collect(), extra: vec![rare.clone()], ..Default::default() };
        let stock = || (stock_of(&c, "lentejas"), stock_of(&c, "huevo"), stock_of(&c, "patata"));
        let key = format!("{}|comida", day(0));
        set_custom(&c, u, &day(0), "comida", Some(food(&[("lentejas", 150.0), ("huevo", 55.0)]))).unwrap();
        eat(&c, u, "comida", "Lentejas", false);
        spare(&c, u, &day(0), "comida", true).unwrap();
        assert_eq!(stock(), (700.0, 220.0, 1000.0));
        use_leftover(&c, u, &key, &day(0), "cena").unwrap();
        let custom = |meal: &str| get(&c, u, 0, meal).custom.unwrap();
        assert_eq!(custom("cena").extra, std::slice::from_ref(&rare), "va también lo que no está en la tabla");
        fix_custom(&c, u, &day(0), "cena", food(&[("lentejas", 150.0), ("patata", 100.0)])).unwrap();
        assert_eq!((get(&c, u, 0, "cena").leftover_of, get(&c, u, 0, "comida").free, custom("comida").items.len()), (Some(key.clone()), 0, 2));
        let id = eat(&c, u, "cena", "Lentejas", false);
        settle(&c, u, &day(0), "cena").unwrap();
        assert_eq!(stock(), (700.0, 275.0, 900.0), "las patatas, y el huevo que no lleva");
        fix_custom(&c, u, &day(0), "comida", food(&[("lentejas", 200.0), ("huevo", 55.0)])).unwrap();
        assert_eq!(custom("cena").items[1].0, "patata", "corregir el plato no quita lo que se cambió en las sobras");
        agenda::uneat(&c, u, id).unwrap();
        assert_eq!(stock(), (700.0, 220.0, 1000.0));
    }

    #[test]
    fn leftovers_outside_the_menu() {
        let (c, u) = mem();
        let key = format!("{}|comida", day(0));
        set_recipe(&c, u, &day(0), "comida", "pisto_huevo").unwrap();
        for (i, g) in [("huevo", 660.0), ("patata", 1000.0)] {
            set_have(&c, i, g, mon()).unwrap();
        }
        cook(&c, u, &day(0), "comida", true).unwrap();
        spare(&c, u, &day(0), "comida", true).unwrap();
        let home = |items: &[(&str, f64)]| Home::new(items.iter().map(|(i, g)| (i.to_string(), *g)).collect(), vec![], false, Some(key.clone()));
        let free = || get(&c, u, 0, "comida").free;
        let id = eat(&c, u, "extra", "Pisto", false);
        let same: Vec<(&str, f64)> = recipe("pisto_huevo").unwrap().con.iter().map(|(i, g)| (i.as_str(), *g)).collect();
        use_home(&c, u, id, home(&same), 1.0).unwrap();
        assert_eq!((free(), stock_of(&c, "huevo")), (0, 440.0));
        let other = eat(&c, u, "extra", "Pisto", false);
        assert!(use_home(&c, u, other, home(&same), 1.0).is_err(), "solo quedaba una");
        // Corregirlo no gasta otra ración ni la suelta.
        let with: Vec<(&str, f64)> = same.iter().copied().chain([("patata", 200.0)]).collect();
        use_home(&c, u, id, Home { leftover: None, ..home(&with) }, 1.0).unwrap();
        assert_eq!((free(), stock_of(&c, "patata"), stock_of(&c, "huevo")), (0, 800.0, 440.0));
        agenda::uneat(&c, u, id).unwrap();
        assert_eq!((free(), stock_of(&c, "patata")), (1, 1000.0));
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
