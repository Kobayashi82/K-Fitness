//! Qué plato va mejor en cada comida: el que no se ha comido hace poco, completa la proteína y la fibra del día, no
//! lleva lo mismo que el de al lado y gasta lo que hay en casa antes de que caduque.
//!
//! Cada plato tiene un coste y se pone el más barato. Los puntos solo sirven para comparar unos con otros.

use super::*;

/// Esto no: repetido, o más carne de la cuenta. Solo si no queda otra cosa.
pub(super) const NO: f64 = 1000.0;

/// Días sin repetir un plato.
fn window(meal: &str) -> i64 {
    match meal {
        "desayuno" => 2,
        "merienda" => 4,
        _ => 7,
    }
}

/// Minúsculas, sin acentos y con un solo espacio: «Revuelto de Champiñones » es «revuelto de champiñones».
fn fold(s: &str) -> String {
    let flat: String = s.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Los platos del recetario (y los suyos) que se nombran en algo escrito a mano.
fn named(text: &str) -> impl Iterator<Item = &'static str> {
    let text = fold(text);
    all().into_iter().filter(move |r| text.contains(fold(&r.nombre).as_str())).map(|r| r.id.as_str())
}

/// Un plato comido o puesto en el menú.
#[derive(Debug, Clone)]
pub(super) struct Seen {
    pub day: NaiveDate,
    pub slot: usize,
    pub id: &'static str,
    /// Comido, o elegido por él: no se cambia solo.
    pub firm: bool,
}

fn slot(meal: &str) -> usize {
    MEALS.iter().position(|m| *m == meal).unwrap_or(1)
}

/// Lo comido y lo puesto entre dos días, sin contar la comida `except` ni las sobras (son el mismo plato).
pub(super) fn seen(db: &Connection, user: i64, from: NaiveDate, to: NaiveDate, except: Option<(&str, &str)>) -> Result<Vec<Seen>> {
    let mut out = Vec::new();
    let mut st = db.prepare("SELECT day, meal, recipe, custom, done OR chosen OR picked FROM menu WHERE user_id=?1 AND day>=?2 AND day<=?3 AND NOT skipped AND leftover_of IS NULL")?;
    let rows = st.query_map(params![user, from.to_string(), to.to_string()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, bool>(4)?)))?;
    for row in rows {
        let (day, meal, id, custom, firm) = row?;
        if except == Some((&day, &meal)) {
            continue;
        }
        let (day, slot) = (day.parse()?, slot(&meal));
        match custom.and_then(|c| serde_json::from_str::<Custom>(&c).ok()) {
            // En su lugar va otra cosa: cuenta lo que se escribió.
            Some(c) => out.extend(named(&format!("{} · {}", c.name, c.detail.unwrap_or_default())).map(|id| Seen { day, slot, id, firm: true })),
            None => out.extend(recipe(&id).map(|r| Seen { day, slot, id: &r.id, firm })),
        }
    }
    let t = |d: NaiveDate| d.and_hms_opt(0, 0, 0).expect("hora válida").and_utc().timestamp();
    let mut st = db.prepare("SELECT ts, meal, name, detail FROM eaten WHERE user_id=?1 AND ts>=?2 AND ts<?3")?;
    let rows = st.query_map(params![user, t(from) - 86_400, t(to) + 2 * 86_400], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?)))?;
    for row in rows {
        let (ts, meal, name, detail) = row?;
        let day = walk::day(ts);
        if (from..=to).contains(&day) && except != Some((&day.to_string(), &meal)) {
            out.extend(named(&format!("{name} · {}", detail.unwrap_or_default())).map(|id| Seen { day, slot: slot(&meal), id, firm: true }));
        }
    }
    Ok(out)
}

/// ¿Desayuna café? Lo dicen sus diez últimas mañanas: lo apuntado en el desayuno y lo de antes de las 12 apuntado como
/// picoteo, que es donde va el botón del café.
fn coffee(db: &Connection, user: i64) -> Result<bool> {
    let mut st = db.prepare("SELECT ts, meal, name FROM eaten WHERE user_id=?1 AND meal IN ('desayuno', 'picoteo', 'extra') ORDER BY ts DESC LIMIT 200")?;
    let rows = st.query_map([user], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    use chrono::TimeZone;
    let morning = |ts: i64| chrono::Local.timestamp_opt(ts, 0).earliest().is_some_and(|t| walk::minute_of(t.naive_local()) < 12 * 60);
    let mut days: Vec<NaiveDate> = Vec::new();
    let mut yes = false;
    for (ts, _, name) in rows.iter().filter(|(ts, meal, _)| meal == "desayuno" || morning(*ts)) {
        let day = walk::day(*ts);
        if !days.contains(&day) {
            if days.len() == 10 {
                break;
            }
            days.push(day);
        }
        yes |= fold(name).contains("cafe");
    }
    Ok(yes)
}

/// Fruta y verdura que solo es buena (y barata) en su temporada; lo demás se encuentra todo el año.
fn in_season(item: &str, month: u32) -> bool {
    let months: &[u32] = match item {
        "fresas" => &[2, 3, 4, 5, 6],
        "caqui" => &[10, 11, 12, 1],
        "uvas" => &[8, 9, 10, 11, 12],
        "mandarina" => &[10, 11, 12, 1, 2, 3],
        "esparragos" => &[3, 4, 5, 6],
        _ => return true,
    };
    months.contains(&month)
}

/// Lleva carne o pescado.
fn animal(r: &Recipe) -> bool {
    r.con.keys().any(|i| MEAT.contains(&i.as_str()) || FISH.contains(&i.as_str()))
}

/// De qué es el plato, para no poner garbanzos dos días seguidos, ni huevos a mediodía y por la noche.
fn base(r: &Recipe) -> Option<&'static str> {
    ["pollo", "hamburguesa_pollo", "pavo", "filete_pavo", "ternera", "lomo_cerdo", "pinchitos", "merluza", "sardinas", "caballa", "gambas_peladas", "garbanzos", "lentejas", "alubias", "alubias_rojas", "habas", "pasta", "arroz", "atun", "huevo"].into_iter().find(|i| r.con.contains_key(*i))
}

pub(super) struct Rater {
    pub seen: Vec<Seen>,
    /// Gramos que hay en casa, y cuándo caducan.
    home: BTreeMap<String, f64>,
    expires: BTreeMap<String, NaiveDate>,
    kcal: f64,
    /// Desayuna café: lo dice lo que apunta.
    coffee: bool,
    seed: u64,
    /// Lo que se acaba de descartar: mejor otra cosa.
    pub tired: Vec<String>,
}

impl Rater {
    pub fn load(db: &Connection, user: i64, kcal: f64, from: NaiveDate, to: NaiveDate, except: Option<(&str, &str)>) -> Result<Rater> {
        let seen = seen(db, user, from - Days::new(21), to + Days::new(6), except)?;
        let mut home = BTreeMap::new();
        let mut expires = BTreeMap::new();
        let mut st = db.prepare("SELECT item, grams, expires FROM pantry WHERE grams>0")?;
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, Option<String>>(2)?)))? {
            let (item, g, e) = row?;
            if let Some(e) = e.and_then(|e| e.parse().ok()) {
                expires.insert(item.clone(), e);
            }
            home.insert(item, g);
        }
        let coffee = coffee(db, user)?;
        Ok(Rater { seen, home, expires, kcal, coffee, seed: 0, tired: Vec::new() })
    }

    /// Sin nada comido ni en casa.
    #[cfg(test)]
    pub fn empty(kcal: f64) -> Rater {
        Rater { seen: Vec::new(), home: BTreeMap::new(), expires: BTreeMap::new(), kcal, coffee: false, seed: 0, tired: Vec::new() }
    }

    pub fn seed(mut self, seed: u64) -> Rater {
        self.seed = seed;
        self
    }

    /// Al elegir a mano, lo que el menú tenga puesto para más adelante no estorba: se puede adelantar, y luego cambia solo.
    pub fn ignore_plans(mut self, today: NaiveDate) -> Rater {
        self.seen.retain(|s| s.firm || s.day <= today);
        self
    }

    pub fn spend(&mut self, r: &Recipe) {
        for (i, g) in &r.con {
            if let Some(h) = self.home.get_mut(i) {
                *h = (*h - g).max(0.0);
            }
        }
    }

    /// Algo de variedad entre platos parecidos, siempre la misma para el mismo día.
    fn noise(&self, r: &Recipe, day: NaiveDate) -> f64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ self.seed;
        for b in r.id.bytes().chain(day.num_days_from_ce().to_le_bytes()) {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        ((h ^ (h >> 32)) % 1000) as f64 / 1000.0 * 14.0
    }

    /// `rest`: los demás platos de ese día que ya se saben.
    pub fn cost(&self, r: &Recipe, day: NaiveDate, meal: &str, rest: &[&Recipe]) -> f64 {
        let (k, p) = nutrition(r);
        let f = more(r)[2];
        let gap = |s: &Seen| (day - s.day).num_days().abs();
        let mut c = self.noise(r, day);
        if self.tired.contains(&r.id) {
            c += 40.0;
        }
        // Fuera de temporada, mejor otra cosa, aunque no se prohíbe.
        if r.con.keys().any(|i| !in_season(i, day.month())) {
            c += 25.0;
        }
        // Carne y pescado, atún incluido: como mucho uno al día y unos cuatro o cinco a la semana; de atún, tres o cuatro
        // (lleva algo de mercurio). Lo de cada día es legumbre, huevo y lácteo.
        if animal(r) {
            if rest.iter().any(|o| animal(o)) {
                c += NO;
            }
            let near = |s: &&Seen| s.day != day && gap(s) < 7;
            let n = self.seen.iter().filter(near).filter(|s| recipe(s.id).is_some_and(animal)).count();
            c += if n >= 4 { NO } else { 2.0 * n as f64 };
            // Que vaya cambiando: pollo, pavo, merluza, gambas… no siempre atún.
            c += 10.0 * self.seen.iter().filter(near).filter(|s| recipe(s.id).and_then(base).is_some_and(|b| Some(b) == base(r))).count() as f64;
            if r.con.contains_key("atun") && self.seen.iter().filter(near).filter(|s| recipe(s.id).is_some_and(|o| o.con.contains_key("atun"))).count() >= 3 {
                c += NO;
            }
        }
        // Le gustan mucho los huevos: que salgan a menudo, unos dos al día.
        if r.con.contains_key("huevo") {
            c -= 8.0;
        }
        let w = window(meal);
        if let Some(g) = self.seen.iter().filter(|s| s.id == r.id).map(gap).min() {
            // Pasado el plazo, cuanto más haga, mejor.
            c += if g < w { NO } else { ((3 * w - g).max(0) * 30 / (2 * w)) as f64 };
        }
        // Lo que hay en casa; más, si corre prisa.
        let fresh: Vec<_> = r.con.iter().filter(|(i, _)| shelf(i).is_some()).collect();
        let have = |i: &str, g: f64| self.home.get(i).is_some_and(|h| *h >= g * 0.5);
        c -= 10.0 * fresh.iter().filter(|(i, g)| have(i, **g)).count() as f64 / fresh.len().max(1) as f64;
        c -= 15.0 * r.con.iter().filter(|(i, g)| have(i, **g) && self.expires.get(*i).is_some_and(|e| (-1..=2).contains(&(*e - day).num_days()))).count() as f64;
        // Proteína del día: unos 1,2 g por kilo, que viene a ser un 19 % de las calorías.
        let protein = self.kcal * 0.19 / 4.0;
        let got = rest.iter().fold((0.0, 0.0, 0.0), |a, r| (a.0 + nutrition(r).0, a.1 + nutrition(r).1, a.2 + more(r)[2]));
        match meal {
            "desayuno" => {
                c += (14.0 - p).max(0.0);
                if self.coffee && !r.con.contains_key("cafe") {
                    c += 60.0;
                }
            }
            "merienda" => {
                // Un bocado. Se deja sitio para el café y el picoteo.
                c += (k - (self.kcal * 0.85 - got.0).clamp(120.0, 200.0)).abs() * 0.08;
                c += ((protein - got.1).clamp(0.0, 14.0) - p).max(0.0) * 1.5 + (25.0 - got.2 - f).clamp(0.0, 6.0);
                // Huevo duro por la mañana y otro por la tarde, el mismo bocado dos veces: mejor en otra comida.
                if r.con.contains_key("huevo") && rest.iter().any(|o| o.comida == "desayuno" && o.con.contains_key("huevo")) {
                    c += 14.0;
                }
            }
            _ => {
                let main = rest.iter().find(|o| ["comida", "cena"].contains(&o.comida.as_str()));
                let want = main.map_or(protein * 0.37, |o| (protein * 0.78 - nutrition(o).1).clamp(20.0, 38.0));
                let fiber = main.map_or(10.0, |o| (20.0 - more(o)[2]).clamp(5.0, 14.0));
                c += (want - p).max(0.0) * 1.3 + (fiber - f).max(0.0);
                c += (k - self.kcal * if meal == "comida" { 0.29 } else { 0.25 }).abs() * 0.04;
                c += (r.minutos as f64 - 25.0).max(0.0) * 0.2;
                let same = |id: &str| recipe(id).and_then(base) == base(r);
                // Los huevos le gustan mucho: repetirlos cuesta menos que repetir lo demás.
                let again = if base(r) == Some("huevo") { 5.0 } else { 14.0 };
                c += again * self.seen.iter().filter(|s| (s.slot == 1 || s.slot == 3) && gap(s) <= 1 && same(s.id)).count().min(3) as f64;
                if meal == "comida" && r.con.keys().any(|i| ["garbanzos", "lentejas", "alubias", "alubias_rojas", "habas"].contains(&i.as_str())) {
                    c -= 10.0;
                }
                // Pescado que cocinar: de vez en cuando.
                if r.con.contains_key("merluza") {
                    c += 8.0;
                }
                if r.ocasional && self.seen.iter().any(|s| gap(s) < 7 && recipe(s.id).is_some_and(|o| o.ocasional)) {
                    c += NO;
                }
            }
        }
        c
    }

    /// El mejor para esa comida, con su coste.
    pub fn best(&self, pool: &[&'static Recipe], day: NaiveDate, meal: &str, rest: &[&Recipe]) -> Option<(f64, &'static Recipe)> {
        pool.iter().map(|r| (self.cost(r, day, meal, rest), *r)).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Rellena las comidas `slots` de una en una, cada una sabiendo las de antes. `fixed`: las que ya están puestas.
    pub fn fill(&mut self, slots: &[(NaiveDate, &'static str)], fixed: &[(NaiveDate, String, &'static Recipe)], d: &Dislikes) -> Vec<(NaiveDate, &'static str, &'static Recipe)> {
        let mut out: Vec<(NaiveDate, &'static str, &'static Recipe)> = Vec::new();
        let mut days: Vec<NaiveDate> = slots.iter().map(|s| s.0).collect();
        days.dedup();
        for day in days {
            // Primero los platos fuertes; el desayuno y la merienda completan lo que falte.
            for meal in ["comida", "cena", "desayuno", "merienda"] {
                if !slots.contains(&(day, meal)) {
                    continue;
                }
                let rest: Vec<&Recipe> = fixed.iter().filter(|f| f.0 == day).map(|f| f.2).chain(out.iter().filter(|o| o.0 == day).map(|o| o.2)).collect();
                let Some((_, r)) = self.best(&pool_for(meal, d), day, meal, &rest) else { continue };
                self.spend(r);
                self.seen.push(Seen { day, slot: slot(meal), id: &r.id, firm: false });
                out.push((day, meal, r));
            }
        }
        out
    }
}

/// La receta que mejor va en una comida, quitando la que hay; con su coste.
pub(super) fn other(db: &Connection, user: i64, day: &str, meal: &str, now: &str) -> Result<Option<(f64, &'static Recipe)>> {
    let date: NaiveDate = day.parse()?;
    let rater = Rater::load(db, user, KCAL, date, date, Some((day, meal)))?;
    let pool: Vec<_> = pool_for(meal, &dislikes(db, user)?).into_iter().filter(|r| r.id != now).collect();
    let rest = rest_of(db, user, day, meal)?;
    // Para hoy o mañana, mejor lo que no haya que ir a comprar.
    let near = (date - walk::today()).num_days() <= 1;
    let cost = |r: &Recipe| rater.cost(r, date, meal, &rest) + if near { 4.0 * choice(r, &rater.home, &[]).missing.len() as f64 } else { 0.0 };
    Ok(pool.into_iter().map(|r| (cost(r), r)).min_by(|a, b| a.0.total_cmp(&b.0)))
}

/// Calorías al día si no se saben: solo afinan un poco la elección.
pub(super) const KCAL: f64 = 1900.0;

/// Las demás recetas puestas ese día.
fn rest_of(db: &Connection, user: i64, day: &str, meal: &str) -> Result<Vec<&'static Recipe>> {
    let mut st = db.prepare("SELECT recipe FROM menu WHERE user_id=?1 AND day=?2 AND meal<>?3 AND custom IS NULL AND NOT skipped")?;
    let ids = st.query_map(params![user, day, meal], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids.iter().filter_map(|id| recipe(id)).collect())
}

/// Lo que queda por comer que repite un plato de hace menos de una semana (comido de verdad, o puesto antes) se cambia
/// por otro. No toca lo que él ha elegido, lo que está en la cesta ni las sobras. Devuelve cuántas ha cambiado.
pub fn vary(db: &Connection, user: i64, now: NaiveDateTime) -> Result<usize> {
    let today = walk::day_of(now);
    let eaten = crate::agenda::eaten(db, user, today)?;
    let mut st = db.prepare(
        "SELECT day, meal, recipe FROM menu WHERE user_id=?1 AND day>=?2 AND NOT done AND NOT skipped AND NOT chosen AND NOT picked AND portions=1 AND custom IS NULL AND leftover_of IS NULL",
    )?;
    let mut rows = st.query_map(params![user, today.to_string()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    rows.retain(|(d, m, _)| !passed(d, m, now) && !(*d == today.to_string() && eaten.iter().any(|e| e.meal == *m)));
    rows.sort_by_key(|(d, m, _)| (d.clone(), slot(m)));
    let mut changed = 0;
    for (day, meal, id) in rows {
        let (date, at) = (day.parse::<NaiveDate>()?, slot(&meal));
        let w = window(&meal);
        let repeated = seen(db, user, date - Days::new(w as u64), date + Days::new(w as u64), Some((&day, &meal)))?
            .iter()
            .any(|s| s.id == id && (date - s.day).num_days().abs() < w && (s.firm || (s.day, s.slot) < (date, at)));
        if repeated && let Some((c, r)) = other(db, user, &day, &meal, &id)? && c < NO / 2.0 {
            put(db, user, &day, &meal, &r.id)?;
            changed += 1;
        }
    }
    Ok(changed)
}

/// Vuelve a proponer lo que queda de la semana de `monday`, desde mañana: lo que él no ha tocado. Devuelve cuántas cambia.
pub fn remake(db: &Connection, user: i64, monday: NaiveDate, now: NaiveDateTime, kcal: f64, seed: u64) -> Result<usize> {
    let from = (walk::day_of(now) + Days::new(1)).max(monday);
    let last = monday + Days::new(6);
    week(db, user, monday, kcal)?;
    let mut st = db.prepare(
        "SELECT day, meal, recipe, NOT done AND NOT skipped AND NOT chosen AND NOT picked AND NOT nobuy AND portions=1 AND custom IS NULL AND leftover_of IS NULL, custom IS NULL AND NOT skipped FROM menu WHERE user_id=?1 AND day>=?2 AND day<=?3 ORDER BY day",
    )?;
    let rows = st.query_map(params![user, from.to_string(), last.to_string()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?, r.get::<_, bool>(4)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let (mut slots, mut fixed, mut tired) = (Vec::new(), Vec::new(), Vec::new());
    for (day, meal, id, free, counts) in rows {
        let date: NaiveDate = day.parse()?;
        if free {
            slots.push((date, MEALS[slot(&meal)]));
            tired.push(id);
        } else if let Some(r) = recipe(&id).filter(|_| counts) {
            fixed.push((date, meal, r));
        }
    }
    if slots.is_empty() {
        return Err(anyhow!("no queda nada por cambiar esta semana"));
    }
    let mut rater = Rater::load(db, user, kcal, from, last, None)?.seed(seed);
    rater.seen.retain(|s| s.firm || !slots.contains(&(s.day, MEALS[s.slot])));
    rater.tired = tired;
    fixed.iter().for_each(|f| rater.spend(f.2));
    let tx = db.unchecked_transaction()?;
    let new = rater.fill(&slots, &fixed, &dislikes(db, user)?);
    for (day, meal, r) in &new {
        put(&tx, user, &day.to_string(), meal, &r.id)?;
    }
    tx.commit()?;
    Ok(new.len())
}

/// Un plato que se puede elegir, con lo que ayuda a decidir.
#[derive(Debug, Serialize)]
pub struct Choice {
    pub id: String,
    pub name: String,
    /// De qué comida es en el recetario.
    pub meal: String,
    pub minutes: u32,
    pub kcal: i64,
    pub protein: i64,
    pub fiber: i64,
    /// Lo que faltaría comprar.
    pub missing: Vec<String>,
    /// Lo que gasta de lo que caduca pronto (ids de ingrediente).
    pub uses: Vec<String>,
}

fn choice(r: &Recipe, home: &BTreeMap<String, f64>, soon: &[Soon]) -> Choice {
    let (k, p) = nutrition(r);
    let lacks = |i: &str, g: f64| match BOOK.ingredients[i].pack {
        Some(_) => home.get(i).copied().unwrap_or(0.0) < g * 0.95,
        None => home.get(i).is_some_and(|h| *h <= 0.0),
    };
    Choice {
        id: r.id.clone(),
        name: r.nombre.clone(),
        meal: r.comida.clone(),
        minutes: r.minutos,
        kcal: k.round() as i64,
        protein: p.round() as i64,
        fiber: more(r)[2].round() as i64,
        missing: r.con.iter().filter(|(i, g)| lacks(i, **g)).map(|(i, _)| BOOK.ingredients[i].name.clone()).collect(),
        uses: soon.iter().filter(|s| r.con.contains_key(&s.item)).map(|s| s.item.clone()).collect(),
    }
}

/// Platos por los que cambiar una comida, los que mejor van primero. Lo de casa es lo que dejan las comidas de antes.
pub fn options(db: &Connection, user: i64, day: &str, meal: &str, now: NaiveDateTime, kcal: f64) -> Result<Vec<Choice>> {
    let (current, _) = row(db, user, day, meal)?;
    let date: NaiveDate = day.parse()?;
    let today = walk::day_of(now);
    let rater = Rater::load(db, user, kcal, date, date, Some((day, meal)))?.ignore_plans(today);
    let (_, home) = share_out(db, now, Some((day, meal, user)))?;
    let soon = expiring(db, user, now)?;
    let d = dislikes(db, user)?;
    let rest = rest_of(db, user, day, meal)?;
    let near = (date - today).num_days() <= 2;
    let always = adjust::always(db, user)?;
    let mut all: Vec<(f64, Choice)> = super::all()
        .into_iter()
        .filter(|r| fits(&r.comida, meal) && r.id != current && !d.hits(r))
        .map(|r| {
            let c = choice(&made(&r.id, always.get(&r.id).map(String::as_str)).unwrap_or_else(|| r.clone()), &home, &soon);
            (rater.cost(r, date, meal, &rest) + if r.comida == meal { 0.0 } else { 6.0 } + if near { 3.0 * c.missing.len() as f64 } else { 0.0 }, c)
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    if all.iter().filter(|a| a.0 < NO / 2.0).count() >= 3 {
        all.retain(|a| a.0 < NO / 2.0);
    }
    Ok(all.into_iter().take(20).map(|a| a.1).collect())
}

#[derive(Debug, Serialize)]
pub struct Soon {
    pub item: String,
    pub name: String,
    pub left: i64,
    /// La comida puesta que ya lo gasta a tiempo: (día, comida).
    pub by: Option<(String, String)>,
}

/// Lo del recetario que caduca en dos días o menos. Lo caducado hace más de tres ya no se propone: se ve en «En casa».
fn expiring(db: &Connection, user: i64, now: NaiveDateTime) -> Result<Vec<Soon>> {
    let today = walk::day_of(now);
    let eaten = crate::agenda::eaten(db, user, today)?;
    let mut plans = pending(db, now)?;
    plans.retain(|p| !(p.day == today.to_string() && eaten.iter().any(|e| e.meal == p.meal)));
    plans.sort_by_key(|p| (p.day.clone(), slot(&p.meal)));
    let mut out = Vec::new();
    for s in stock(db, today)? {
        let (Some(item), Some(left)) = (s.key.strip_prefix("i:"), s.left) else { continue };
        if !(-3..=2).contains(&left) {
            continue;
        }
        let until = (today + Days::new(left.max(1) as u64)).to_string();
        let by = plans.iter().find(|p| p.day <= until && p.con.contains_key(item)).map(|p| (p.day.clone(), p.meal.clone()));
        out.push(Soon { item: item.into(), name: s.name, left, by });
    }
    Ok(out)
}

/// Lo que conviene gastar: las sobras, lo que caduca y platos que lo aprovechan.
#[derive(Debug, Serialize)]
pub struct UseUp {
    pub leftovers: Vec<Leftover>,
    pub soon: Vec<Soon>,
    /// Los que más cosas gastan, primero.
    pub ideas: Vec<Choice>,
}

pub fn use_up(db: &Connection, user: i64, now: NaiveDateTime, kcal: f64) -> Result<UseUp> {
    let today = walk::day_of(now);
    let soon = expiring(db, user, now)?;
    let rater = Rater::load(db, user, kcal, today, today, None)?.ignore_plans(today);
    let d = dislikes(db, user)?;
    let home = rater.home.clone();
    let always = adjust::always(db, user)?;
    // Lo que ya gasta una comida puesta cuenta menos que lo que no tiene quien lo gaste.
    let worth = |c: &Choice| soon.iter().filter(|s| c.uses.contains(&s.item)).map(|s| if s.by.is_some() { 0 } else { 1 }).sum::<usize>();
    let mut ideas: Vec<(usize, f64, Choice)> = all()
        .into_iter()
        .filter(|r| r.comida != "desayuno" && !d.hits(r))
        .filter_map(|r| {
            let c = choice(&made(&r.id, always.get(&r.id).map(String::as_str))?, &home, &soon);
            let cost = rater.cost(r, today, &r.comida, &[]) + 3.0 * c.missing.len() as f64;
            (!c.uses.is_empty() && cost < NO / 2.0).then(|| (worth(&c), cost, c))
        })
        .collect();
    ideas.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
    Ok(UseUp { leftovers: leftover_list(db, user, now)?, soon, ideas: ideas.into_iter().map(|i| i.2).collect() })
}

/// Una receta de la lista de recetas: lo de `Choice` y lo que hace falta para buscarla, filtrarla y verla entera.
#[derive(Debug, Serialize)]
pub struct Card {
    #[serde(flatten)]
    pub choice: Choice,
    pub carbs: i64,
    pub fat: i64,
    /// La ha añadido él.
    pub mine: bool,
    /// No le gusta el plato o algo de lo que lleva.
    pub disliked: bool,
    pub tags: Vec<&'static str>,
    /// Los nombres de lo que lleva, para buscar por alimento.
    pub foods: Vec<String>,
    /// «120 g de patata», para una ración.
    pub needs: Vec<String>,
    pub steps: Vec<String>,
    /// La próxima comida en la que está puesta, si lo está: (día, comida).
    pub next: Option<(String, String)>,
}

/// Todas las recetas que se pueden elegir, con lo que falta en casa, lo que gastan de lo que caduca y dónde están puestas.
pub fn catalog(db: &Connection, user: i64, now: NaiveDateTime, kcal: f64) -> Result<Vec<Card>> {
    let today = walk::day_of(now);
    let soon = expiring(db, user, now)?;
    let home = Rater::load(db, user, kcal, today, today, None)?.ignore_plans(today).home;
    let d = dislikes(db, user)?;
    let always = adjust::always(db, user)?;
    let eaten = crate::agenda::eaten(db, user, today)?;
    let mut st = db.prepare("SELECT recipe, day, meal FROM menu WHERE user_id=?1 AND day>=?2 AND NOT done AND NOT skipped AND custom IS NULL")?;
    let mut planned = st.query_map(params![user, today.to_string()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    planned.retain(|(_, d, m)| !passed(d, m, now) && !(*d == today.to_string() && eaten.iter().any(|e| e.meal == *m)));
    planned.sort_by_key(|(_, d, m)| (d.clone(), slot(m)));
    Ok(all()
        .into_iter()
        .map(|base| {
            let r = made(&base.id, always.get(&base.id).map(String::as_str)).unwrap_or_else(|| base.clone());
            let [carbs, fat, _] = more(&r);
            Card {
                choice: choice(&r, &home, &soon),
                carbs: carbs.round() as i64,
                fat: fat.round() as i64,
                mine: base.mine,
                disliked: d.hits(base),
                tags: tags(&r),
                foods: r.con.keys().map(|i| BOOK.ingredients[i].name.clone()).chain(r.extra.iter().map(|e| e.name.clone())).collect(),
                needs: needs(&r, 1.0),
                steps: r.pasos.clone(),
                next: planned.iter().find(|p| p.0 == base.id).map(|p| (p.1.clone(), p.2.clone())),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{agenda, body::Sex, db};
    use chrono::{Local, TimeZone};

    fn mon() -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap()
    }

    fn day(n: u64) -> String {
        (mon() + Days::new(n)).to_string()
    }

    fn at(n: u64, h: u32) -> NaiveDateTime {
        (mon() + Days::new(n)).and_hms_opt(h, 0, 0).unwrap()
    }

    fn mem() -> (Connection, i64) {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let u = db::save_user(&c, &db::UserInput { id: None, name: "A".into(), sex: Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap().id;
        week(&c, u, mon(), 1900.0).unwrap();
        (c, u)
    }

    fn set(c: &Connection, n: u64, meal: &str, id: &str) {
        c.execute("UPDATE menu SET recipe=?3 WHERE day=?1 AND meal=?2", params![day(n), meal, id]).unwrap();
    }

    fn get(c: &Connection, u: i64, n: u64, meal: &str) -> Meal {
        week(c, u, mon(), 1900.0).unwrap().into_iter().find(|m| m.day == day(n) && m.recipe.comida == meal).unwrap()
    }

    fn eat(c: &Connection, u: i64, t: NaiveDateTime, meal: &str, name: &str) {
        agenda::eat(c, u, Local.from_local_datetime(&t).unwrap().timestamp(), meal, name, agenda::Amounts::default(), false).unwrap();
    }

    #[test]
    fn yesterdays_dish_is_not_proposed_again() {
        let (c, u) = mem();
        set(&c, 1, "comida", "revuelto_champinones");
        // Ayer se lo apuntó escrito a mano, en lugar de otra cosa.
        eat(&c, u, at(0, 14), "comida", "Revuelto de CHAMPIÑONES y guisantes con dos rebanadas de pan");
        assert!(vary(&c, u, at(1, 10)).unwrap() >= 1);
        assert_ne!(get(&c, u, 1, "comida").recipe.id, "revuelto_champinones");
        assert_eq!(vary(&c, u, at(1, 10)).unwrap(), 0, "ya no cambia nada más");
        // Si lo elige él, se respeta; y lo mismo puesto para otro día de esa semana deja sitio.
        set(&c, 4, "cena", "shakshuka");
        set_recipe(&c, u, &day(2), "cena", "shakshuka").unwrap();
        vary(&c, u, at(1, 10)).unwrap();
        assert_eq!(get(&c, u, 2, "cena").recipe.id, "shakshuka");
        assert_ne!(get(&c, u, 4, "cena").recipe.id, "shakshuka");
    }

    #[test]
    fn weeks_do_not_repeat_the_one_before() {
        let (c, u) = mem();
        let all: Vec<Meal> = (0..4).flat_map(|w| week(&c, u, mon() + Days::new(w * 7), 1900.0).unwrap()).collect();
        for a in all.iter().filter(|m| ["comida", "cena"].contains(&m.recipe.comida.as_str())) {
            let again = all.iter().filter(|b| b.recipe.id == a.recipe.id && b.day > a.day && (b.day.parse::<NaiveDate>().unwrap() - a.day.parse::<NaiveDate>().unwrap()).num_days() < 7);
            assert_eq!(again.count(), 0, "{} se repite antes de una semana", a.recipe.id);
        }
        assert_eq!(vary(&c, u, at(0, 9)).unwrap(), 0, "recién hecho, no hay nada que cambiar");
    }

    #[test]
    fn expiring_food_gets_used() {
        let (c, u) = mem();
        for (i, g) in [("coliflor", 700.0), ("pimiento_rojo", 160.0)] {
            set_stock(&c, &format!("i:{i}"), "", "", Some(g), None, Some(day(2))).unwrap();
        }
        c.execute("UPDATE menu SET recipe='lentejas_estofadas' WHERE meal='comida'", []).unwrap();
        c.execute("UPDATE menu SET recipe='francesa_champinones' WHERE meal='cena'", []).unwrap();
        let x = use_up(&c, u, at(0, 9), 1900.0).unwrap();
        assert_eq!(x.soon.len(), 2);
        assert!(x.soon.iter().all(|s| s.by.is_none()));
        assert!(x.ideas.len() > 3 && x.ideas.iter().all(|i| !i.uses.is_empty()));
        set_recipe(&c, u, &day(1), "cena", "coliflor_gratinada").unwrap();
        let x = use_up(&c, u, at(0, 9), 1900.0).unwrap();
        assert_eq!(x.soon.iter().find(|s| s.item == "coliflor").unwrap().by, Some((day(1), "cena".into())));
        assert!(x.ideas[0].uses.contains(&"pimiento_rojo".to_string()), "primero, lo que no gasta nadie");
        // Lo caducado hace días ya no se propone.
        assert!(use_up(&c, u, at(6, 9), 1900.0).unwrap().soon.is_empty());
        let o = options(&c, u, &day(2), "comida", at(0, 9), 1900.0).unwrap();
        assert!(o.len() == 20 && o.iter().all(|r| ["comida", "cena"].contains(&r.meal.as_str()) && r.id != "lentejas_estofadas"));
        // Y una semana nueva lo aprovecha sola.
        c.execute("DELETE FROM menu", []).unwrap();
        let m = week(&c, u, mon(), 1900.0).unwrap();
        assert!(m.iter().take(12).any(|m| m.recipe.con.contains_key("coliflor")), "la coliflor se gasta los primeros días");
    }

    #[test]
    fn remaking_keeps_what_he_chose() {
        let (c, u) = mem();
        set_recipe(&c, u, &day(3), "cena", "shakshuka").unwrap();
        choose(&c, u, &day(2), "comida", true).unwrap();
        let before = week(&c, u, mon(), 1900.0).unwrap();
        let n = remake(&c, u, mon(), at(0, 12), 1900.0, 7).unwrap();
        assert_eq!(n, 22, "seis días de cuatro comidas, menos las dos suyas");
        let after = week(&c, u, mon(), 1900.0).unwrap();
        let same = |d: u64, m: &str| before.iter().chain(&after).filter(|x| x.day == day(d) && x.recipe.comida == m).map(|x| &x.recipe.id).collect::<std::collections::BTreeSet<_>>().len() == 1;
        assert!(MEALS.iter().all(|m| same(0, m)), "lo de hoy no cambia");
        assert!(same(3, "cena") && same(2, "comida"));
        assert!(before.iter().zip(&after).filter(|(a, b)| a.recipe.id != b.recipe.id).count() > 14);
        assert!(remake(&c, u, mon(), at(6, 12), 1900.0, 7).is_err());
    }

    /// Cómo salen los menús: `cargo test -p kfitness-core menus_in -- --nocapture --ignored`.
    #[test]
    #[ignore]
    fn menus_in_numbers() {
        let mut rater = Rater::empty(1860.0);
        rater.coffee = true;
        let d = Dislikes { recipes: vec![], ingredients: ["avena", "kiwi", "aguacate", "calabaza", "cuscus", "hummus"].map(String::from).to_vec() };
        let slots: Vec<_> = (0..84).flat_map(|n| MEALS.map(|m| (mon() + Days::new(n), m))).collect();
        let out = rater.fill(&slots, &[], &d);
        let mut uses: BTreeMap<&str, usize> = BTreeMap::new();
        let mut sum = (0.0, 0.0, 0.0);
        for (i, day) in out.chunks(4).enumerate() {
            let t = day.iter().fold((0.0, 0.0, 0.0), |a, (_, _, r)| (a.0 + nutrition(r).0, a.1 + nutrition(r).1, a.2 + more(r)[2]));
            sum = (sum.0 + t.0, sum.1 + t.1, sum.2 + t.2);
            if i < 14 {
                println!("{} {:.0} kcal {:.0} g prot {:.0} g fibra | {}", day[0].0, t.0, t.1, t.2, day.iter().map(|x| x.2.id.as_str()).collect::<Vec<_>>().join(" · "));
            }
            day.iter().for_each(|x| *uses.entry(&x.2.id).or_default() += 1);
        }
        println!("media: {:.0} kcal, {:.0} g proteína, {:.0} g fibra; {} platos distintos en 12 semanas", sum.0 / 84.0, sum.1 / 84.0, sum.2 / 84.0, uses.len());
        let mut u: Vec<_> = uses.into_iter().collect();
        u.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("{u:?}");
        let eggs = |x: &&(NaiveDate, &str, &Recipe)| x.2.con.contains_key("huevo");
        let grams: f64 = out.iter().filter_map(|x| x.2.con.get("huevo")).sum();
        let twice = out.chunks(4).filter(|day| day.iter().filter(|x| ["desayuno", "merienda"].contains(&x.1)).filter(eggs).count() == 2).count();
        println!("huevos: {:.1} al día; {twice} días de 84 en el desayuno y también en la merienda", grams / 55.0 / 84.0);
    }
}
