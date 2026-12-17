//! Premios: puntos por moverse y por los logros, que se gastan en caprichos de la tienda.
//!
//! Los puntos se calculan del historial, como los logros: si se corrige un dato, se corrigen solos. Solo se guardan los
//! vales comprados. Fallar un día que tocaba resta el doble de lo que habría dado, salvo que lo pague el comodín de la
//! semana o sea uno de los días de enfermo. El saldo puede quedar en negativo; entonces no se puede comprar.
//!
//! La tienda cambia cada lunes: unos pocos caprichos pequeños siempre y un escaparate elegido del catálogo
//! (`premios.json`), con pocas unidades de cada uno y uno de oferta.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Result, anyhow};
use chrono::{Datelike, Days, NaiveDate};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::{activity::Activity, agenda::{self, Amounts, State}, menu::monday, plan, progress::Goal, train, walk};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS rewards (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        item TEXT NOT NULL,
        price INTEGER NOT NULL,
        ts INTEGER NOT NULL,
        week TEXT NOT NULL,
        state TEXT NOT NULL,
        eaten_id INTEGER,
        shop INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS rewards_user ON rewards(user_id);";

/// Vales sin gastar que se pueden tener a la vez.
pub const MAX_HELD: usize = 3;
/// Lo que da cumplir todo lo del día, además de lo hecho.
const DAY_BONUS: i64 = 15;
/// En el escaparate.
const WINDOW: usize = 8;
/// Descuento del de oferta, en %.
const SALE: i64 = 30;
/// Hasta aquí (kcal), siempre a la venta.
const SMALL: i64 = 150;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// Cuánto es: «una bolsa de 45 g».
    pub portion: String,
    pub kcal: i64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub fiber: f64,
    /// salado, bolleria, dulces, helados o bebidas.
    pub group: String,
    /// Cómo se escribe, para reconocerlo en lo apuntado.
    #[serde(default)]
    pub words: Vec<String>,
    /// Sale poco en el escaparate.
    #[serde(default)]
    pub rare: bool,
    /// Solo esos meses; vacío, todo el año.
    #[serde(default)]
    pub months: Vec<u32>,
}

static CATALOG: LazyLock<Vec<Item>> = LazyLock::new(|| serde_json::from_str(include_str!("premios.json")).expect("premios.json no es válido"));

pub fn catalog() -> &'static [Item] {
    &CATALOG
}

pub fn item(id: &str) -> Option<&'static Item> {
    CATALOG.iter().find(|i| i.id == id)
}

/// Lo que cuesta: la mitad de sus calorías, de 5 en 5.
pub fn price(i: &Item) -> i64 {
    ((i.kcal as f64 * 0.5 / 5.0).round() as i64 * 5).max(20)
}

fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' | 'ö' => 'o', 'ú' | 'ü' => 'u', _ => c }).collect()
}

/// El premio de algo escrito («pizza 4 quesos» → la pizza), por la palabra más larga que encaje entera.
pub fn find(text: &str) -> Option<&'static Item> {
    let t = format!(" {} ", plain(text).replace(|c: char| !c.is_alphanumeric(), " "));
    let mut best: Option<(usize, &Item)> = None;
    for i in CATALOG.iter() {
        for w in i.words.iter().chain([&i.name]) {
            let w = plain(w);
            if t.contains(&format!(" {w} ")) && best.is_none_or(|b| w.len() > b.0) {
                best = Some((w.len(), i));
            }
        }
    }
    best.map(|b| b.1)
}

// ---------- Puntos ----------

/// Minutos de un ejercicio de fuerza por sus series, como en la agenda.
fn strength_minutes(a: &Activity) -> f64 {
    let each = if train::exercise(&a.kind).is_some_and(|e| e.unit == "reps") { 3.2 } else { 1.0 };
    a.sets.iter().map(|n| *n as f64 * each + 35.0).sum::<f64>() / 60.0
}

/// Puntos de una actividad: un punto por minuto andando o en bici; más si es con cuesta o deprisa, corriendo o de fuerza.
pub fn session(a: &Activity) -> i64 {
    let min = a.seconds as f64 / 60.0;
    let p = match a.kind.as_str() {
        "walk" => {
            let kmh = if a.seconds > 0 { a.meters.unwrap_or(0.0) * 3.6 / a.seconds as f64 } else { 0.0 };
            min * if a.incline.unwrap_or(0.0) >= 4.0 || kmh >= 5.5 { 1.25 } else { 1.0 }
        }
        "run" => min * 1.5,
        "bike" => min,
        _ if !a.sets.is_empty() => strength_minutes(a) * 1.5,
        _ => min * 1.5,
    };
    p.round() as i64
}

/// Lo que habría dado un día del plan hecho entero.
fn planned(db: &Connection, user: i64, day: NaiveDate) -> Result<i64> {
    let tasks = plan::on(db, user, day)?.map_or(vec![], |d| d.tasks);
    let items: Vec<_> = tasks.iter().filter_map(|t| t.item.clone()).collect();
    let walk: i64 = tasks.iter().filter(|t| t.item.is_none()).map(|t| t.minutes as i64).sum();
    Ok(walk + (agenda::minutes(&items) as f64 * 1.5).round() as i64 + DAY_BONUS)
}

/// Lo que vale un logro: según lo que cuesta conseguirlo, no según el grupo. (meta, puntos) de cada nivel.
fn worth(g: &Goal) -> i64 {
    let tiers: &[(f64, i64)] = match g.id.rsplit_once('-').filter(|(_, n)| n.parse::<f64>().is_ok()).map_or(g.id.as_str(), |(k, _)| k) {
        "km" => &[(1.0, 10), (10.0, 30), (50.0, 80), (100.0, 150), (250.0, 300), (500.0, 500), (1000.0, 1000)],
        "paseo" => &[(3.0, 20), (5.0, 40), (10.0, 100), (15.0, 180), (21.1, 300)],
        "pasos-dia" => &[(5000.0, 15), (10000.0, 50), (15000.0, 120), (20000.0, 250)],
        "pasos" => &[(1e5, 60), (5e5, 250), (1e6, 500)],
        "paseos" => &[(10.0, 40), (50.0, 150), (100.0, 300)],
        "rato" => &[(30.0, 20), (60.0, 60), (90.0, 120)],
        "ritmo" => &[(5.0, 40), (6.0, 120)],
        "andar-seguidos" => &[(3.0, 20), (7.0, 60), (14.0, 150), (30.0, 400)],
        "correr" => &[(1.0, 20), (10.0, 80), (50.0, 250), (100.0, 500)],
        "correr-rato" => &[(5.0, 20), (15.0, 80), (30.0, 250)],
        "subida" => &[(100.0, 20), (1000.0, 120), (3479.0, 350), (8849.0, 800)],
        "paradas" => &[(1.0, 10), (10.0, 60), (25.0, 150)],
        "dias" => &[(5.0, 20), (20.0, 60), (50.0, 150), (100.0, 300), (250.0, 700)],
        "seguidos" => &[(7.0, 60), (14.0, 150), (30.0, 400)],
        "racha" => &[(2.0, 30), (4.0, 70), (8.0, 150), (12.0, 250), (26.0, 500), (52.0, 1000)],
        "oms" => &[(1.0, 25), (4.0, 80), (12.0, 250), (26.0, 500)],
        "ejercicios" => &[(1.0, 10), (25.0, 50), (100.0, 150), (300.0, 400)],
        "reps" => &[(500.0, 40), (2000.0, 120), (10000.0, 500)],
        "variedad" => &[(5.0, 30), (12.0, 80), (f64::MAX, 200)],
        "entero" => &[(1.0, 30), (4.0, 100), (12.0, 300)],
        "record" => &[(1.0, 15), (10.0, 80), (30.0, 250)],
        "plancha" => &[(30.0, 15), (60.0, 50), (120.0, 150), (180.0, 300)],
        "sentadillas" | "flexiones" => &[(100.0, 30), (1000.0, 200)],
        "abdominales" => &[(500.0, 80)],
        "bici" => &[(10.0, 20), (50.0, 80), (100.0, 150), (500.0, 600)],
        "silla" => &[(1.0, 10), (5.0, 30), (20.0, 100), (60.0, 300)],
        "levantarse" => &[(50.0, 20), (250.0, 80), (1000.0, 250)],
        "pesadas" => &[(1.0, 5), (10.0, 20), (50.0, 60), (100.0, 120), (250.0, 300), (365.0, 450)],
        "pesadas-seguidas" => &[(7.0, 30), (30.0, 120)],
        "peso" | "tension" | "cintura-semanas" => &[(4.0, 20), (12.0, 60), (26.0, 150)],
        "kilos" => &[(1.0, 50), (2.0, 80), (3.0, 100), (5.0, 200), (7.5, 250), (10.0, 400), (15.0, 600)],
        "cintura" => &[(2.0, 50), (5.0, 150), (10.0, 400)],
        "comida" => &[(1.0, 5), (7.0, 30), (30.0, 100), (100.0, 250), (365.0, 600)],
        "comida-seguida" => &[(7.0, 50)],
        id => {
            return match id {
                "imc" if g.id == "imc-30" => 300,
                "imc" => 600,
                "cintura-mitad" => 400,
                "cuesta" => 60,
                "todos" => 2000,
                "pal" => 20,
                "cheer" if g.target == 1.0 => 5,
                "cheer" => 40,
                "cheer-got" => 10,
                "both-route" => 150,
                "both-days" => 80,
                "duel" if g.target == 1.0 => 40,
                "duel" => 150,
                "team" if g.target == 100.0 => 100,
                "team" => 300,
                "fam-dover" => 50,
                "fam-paris" => 150,
                "fam-madrid" => 400,
                "fam-home" => 1000,
                "secreto-redondo" | "secreto-ano" | "secreto-vuelta" => 10,
                "secreto-sietes" | "secreto-mezcla" => 50,
                "secreto-capicua" => 75,
                "secreto-maraton" => 150,
                // Las rutas, por lo que miden.
                _ if g.id.starts_with("ruta-") || g.group == crate::made::GROUP => ((g.target * 3.0).round() as i64).max(30),
                _ => 25,
            };
        }
    };
    tiers.iter().find(|(t, _)| (*t - g.target).abs() < 1e-6).or(tiers.last().filter(|_| tiers.last().is_some_and(|l| l.0 == f64::MAX))).map_or(25, |x| x.1)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Move {
    pub day: String,
    pub what: String,
    pub points: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Voucher {
    pub id: i64,
    pub item: Item,
    pub price: i64,
    pub day: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Wallet {
    pub points: i64,
    /// Lo último primero.
    pub moves: Vec<Move>,
    /// Vales sin gastar.
    pub held: Vec<Voucher>,
    pub max_held: usize,
}

/// (id, item, price, ts, state, eaten_id)
type Row = (i64, String, i64, i64, String, Option<i64>);

fn rows(db: &Connection, user: i64) -> Result<Vec<Row>> {
    let mut st = db.prepare("SELECT id, item, price, ts, state, eaten_id FROM rewards WHERE user_id=?1 ORDER BY ts, id")?;
    let r = st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
    Ok(r.collect::<rusqlite::Result<_>>()?)
}

fn name_of(id: &str) -> String {
    item(id).map_or_else(|| id.to_string(), |i| i.name.clone())
}

/// Los puntos, de dónde salen y los vales. `all`, las actividades; `goals`, los logros.
pub fn wallet(db: &Connection, user: i64, all: &[Activity], goals: &[Goal], today: NaiveDate) -> Result<Wallet> {
    let mut moves = vec![];
    let mut by_day: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for a in all {
        *by_day.entry(walk::day(a.ts)).or_default() += session(a);
    }
    moves.extend(by_day.into_iter().filter(|(_, p)| *p > 0).map(|(d, p)| Move { day: d.to_string(), what: "Ejercicio".into(), points: p }));
    let (days, paid) = agenda::closed(db, user, today)?;
    for (d, s) in &days {
        match s {
            State::Done => moves.push(Move { day: d.to_string(), what: "Día cumplido".into(), points: DAY_BONUS }),
            State::Missed if !paid.contains(d) => moves.push(Move { day: d.to_string(), what: "Día sin hacer".into(), points: -2 * planned(db, user, *d)? }),
            _ => {}
        }
    }
    if !days.iter().any(|(d, _)| *d == today) && plan::on(db, user, today)?.is_some_and(|p| !p.tasks.is_empty() && p.tasks.iter().all(|t| t.done)) {
        moves.push(Move { day: today.to_string(), what: "Día cumplido".into(), points: DAY_BONUS });
    }
    for g in goals {
        if let Some(d) = &g.date {
            moves.push(Move { day: d.clone(), what: format!("Logro: {}", g.title), points: worth(g) });
        }
    }
    let mut held = vec![];
    for (id, it, price, ts, state, _) in rows(db, user)? {
        let day = walk::day(ts).to_string();
        let what = match state.as_str() { "broken" => format!("Vale roto: {}", name_of(&it)), _ => format!("Premio: {}", name_of(&it)) };
        moves.push(Move { day: day.clone(), what, points: -price });
        if state == "held"
            && let Some(i) = item(&it)
        {
            held.push(Voucher { id, item: i.clone(), price, day });
        }
    }
    let points = moves.iter().map(|m| m.points).sum();
    // Por día, lo último primero; dentro del día, como se ha ido sumando.
    moves.sort_by(|a, b| b.day.cmp(&a.day));
    Ok(Wallet { points, moves, held, max_held: MAX_HELD })
}

// ---------- La tienda ----------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Offer {
    pub item: Item,
    pub price: i64,
    /// El precio de siempre, si está de oferta.
    pub was: Option<i64>,
    pub stock: i64,
    pub left: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shop {
    /// El lunes de esta semana y el siguiente, cuando cambia.
    pub week: String,
    pub next: String,
    pub always: Vec<Offer>,
    pub window: Vec<Offer>,
}

/// Un número que depende de la semana y de quién: el escaparate es el mismo toda la semana.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn in_season(i: &Item, day: NaiveDate) -> bool {
    i.months.is_empty() || i.months.contains(&day.month())
}

fn bought_this_week(db: &Connection, user: i64, week: NaiveDate) -> Result<BTreeMap<String, i64>> {
    let mut st = db.prepare("SELECT item, COUNT(*) FROM rewards WHERE user_id=?1 AND week=?2 AND shop=1 GROUP BY item")?;
    let r = st.query_map(params![user, week.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(r.collect::<rusqlite::Result<_>>()?)
}

pub fn shop(db: &Connection, user: i64, today: NaiveDate) -> Result<Shop> {
    let week = monday(today);
    let bought = bought_this_week(db, user, week)?;
    let offer = |i: &Item, sale: bool, stock: i64| {
        let full = price(i);
        let p = if sale { ((full * (100 - SALE)) as f64 / 500.0).round() as i64 * 5 } else { full };
        Offer { item: i.clone(), price: p, was: sale.then_some(full), stock, left: (stock - bought.get(&i.id).copied().unwrap_or(0)).max(0) }
    };
    let season: Vec<&Item> = CATALOG.iter().filter(|i| in_season(i, today)).collect();
    let always: Vec<Offer> = season.iter().filter(|i| i.kcal <= SMALL && !i.rare).map(|i| offer(i, false, 3)).collect();
    // Los de temporada salen siempre en su temporada; el resto, a suertes, los raros con menos papeletas.
    let mut pool: Vec<&Item> = season.iter().copied().filter(|i| i.kcal > SMALL || i.rare).collect();
    let mut dice = Dice((week.num_days_from_ce() as u64).wrapping_mul(2_654_435_761) ^ (user as u64).wrapping_mul(40_503) | 1);
    let mut chosen: Vec<&Item> = pool.iter().copied().filter(|i| !i.months.is_empty()).collect();
    pool.retain(|i| i.months.is_empty());
    while chosen.len() < WINDOW && !pool.is_empty() {
        let tickets: u64 = pool.iter().map(|i| if i.rare { 1 } else { 4 }).sum();
        let mut n = dice.roll() % tickets;
        let k = pool.iter().position(|i| {
            let t = if i.rare { 1 } else { 4 };
            if n < t { true } else { n -= t; false }
        });
        chosen.push(pool.remove(k.unwrap_or(0)));
    }
    let sale = (dice.roll() % chosen.len().max(1) as u64) as usize;
    let window = chosen.iter().enumerate().map(|(k, i)| offer(i, k == sale, if i.kcal >= 500 { 1 } else { 2 })).collect();
    Ok(Shop { week: week.to_string(), next: (week + Days::new(7)).to_string(), always, window })
}

/// Compra un vale de la tienda de esta semana.
pub fn buy(db: &Connection, user: i64, id: &str, ts: i64, wallet: &Wallet) -> Result<()> {
    let today = walk::day(ts);
    let s = shop(db, user, today)?;
    let o = s.always.iter().chain(&s.window).find(|o| o.item.id == id).ok_or_else(|| anyhow!("eso ya no está en la tienda"))?;
    if o.left <= 0 {
        return Err(anyhow!("se ha agotado; vuelve el lunes"));
    }
    if wallet.points < o.price {
        return Err(anyhow!("no tienes puntos suficientes"));
    }
    if wallet.held.len() >= MAX_HELD {
        return Err(anyhow!("ya tienes {MAX_HELD} vales; gasta o rompe uno antes"));
    }
    db.execute(
        "INSERT INTO rewards (user_id, item, price, ts, week, state, shop) VALUES (?1, ?2, ?3, ?4, ?5, 'held', 1)",
        params![user, id, o.price, ts, monday(today).to_string()],
    )?;
    Ok(())
}

/// Rompe un vale sin gastar: los puntos no vuelven, pero queda el hueco libre.
pub fn smash(db: &Connection, user: i64, id: i64) -> Result<()> {
    if db.execute("UPDATE rewards SET state='broken' WHERE id=?1 AND user_id=?2 AND state='held'", params![id, user])? == 0 {
        return Err(anyhow!("ese vale ya no está"));
    }
    Ok(())
}

/// «Me lo como»: apunta el premio (su ración) como picoteo y gasta el vale.
pub fn eat(db: &Connection, user: i64, id: i64, ts: i64) -> Result<i64> {
    let it: String = db
        .query_row("SELECT item FROM rewards WHERE id=?1 AND user_id=?2 AND state='held'", params![id, user], |r| r.get(0))
        .map_err(|_| anyhow!("ese vale ya no está"))?;
    let i = item(&it).ok_or_else(|| anyhow!("ese premio ya no existe"))?;
    let n = Amounts { kcal: Some(i.kcal), protein: Some(i.protein), carbs: Some(i.carbs), fat: Some(i.fat), fiber: Some(i.fiber) };
    let eaten = agenda::eat(db, user, ts, "picoteo", &format!("{} ({})", i.name, i.portion), n, false)?;
    db.execute("UPDATE rewards SET state='eaten', eaten_id=?1 WHERE id=?2", params![eaten, id])?;
    Ok(eaten)
}

/// Lo apuntado en Comer era un premio: con un vale suyo, se gasta; sin él, se paga al precio de siempre (aunque no llegue).
pub fn claim(db: &Connection, user: i64, item_id: &str, eaten: i64, voucher: Option<i64>, ts: i64) -> Result<()> {
    let i = item(item_id).ok_or_else(|| anyhow!("ese premio no existe"))?;
    match voucher {
        Some(v) => {
            if db.execute("UPDATE rewards SET state='eaten', eaten_id=?1 WHERE id=?2 AND user_id=?3 AND state='held'", params![eaten, v, user])? == 0 {
                return Err(anyhow!("ese vale ya no está"));
            }
        }
        None => {
            db.execute(
                "INSERT INTO rewards (user_id, item, price, ts, week, state, eaten_id, shop) VALUES (?1, ?2, ?3, ?4, ?5, 'eaten', ?6, 0)",
                params![user, i.id, price(i), ts, monday(walk::day(ts)).to_string(), eaten],
            )?;
        }
    }
    Ok(())
}

/// Se ha quitado de lo comido: si era un premio, el vale vuelve sin gastar.
pub(crate) fn uneaten(db: &Connection, user: i64, eaten: i64) -> Result<()> {
    db.execute("UPDATE rewards SET state='held', eaten_id=NULL WHERE eaten_id=?1 AND user_id=?2", params![eaten, user])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;

    #[test]
    fn the_catalog_is_fine() {
        let mut ids = std::collections::BTreeSet::new();
        for i in catalog() {
            assert!(ids.insert(&i.id), "repetido: {}", i.id);
            assert!(["salado", "bolleria", "dulces", "helados", "bebidas"].contains(&i.group.as_str()), "{}", i.id);
            assert!(i.kcal > 0 && !i.words.is_empty() && !i.portion.is_empty(), "{}", i.id);
            let svg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../ui/public/premios/{}.svg", i.id));
            assert!(svg.exists(), "falta el dibujo de {}", i.id);
        }
        assert!(catalog().len() >= 50);
    }

    #[test]
    fn it_knows_what_you_ate() {
        let f = |t: &str| find(t).map(|i| i.id.as_str());
        assert_eq!(f("Pizza 4 quesos"), Some("pizza-media"));
        assert_eq!(f("pizza de champiñones"), Some("pizza-media"));
        assert_eq!(f("Una pizza entera de jamón"), Some("pizza"));
        assert_eq!(f("donut de chocolate"), Some("donut-chocolate"));
        assert_eq!(f("2 donuts"), Some("donut"));
        assert_eq!(f("un shawarma de pollo"), Some("shawarma"));
        assert_eq!(f("Coca-Cola zero"), Some("cola"));
        assert_eq!(f("ensalada de pollo"), None);
        assert_eq!(f("patatas cocidas"), None);
    }

    #[test]
    fn prices_follow_calories() {
        let p = |id: &str| price(item(id).unwrap());
        assert!(p("piruleta") < p("donut") && p("donut") < p("pizza-media") && p("pizza-media") < p("pizza"));
        assert_eq!(p("pizza"), 670);
    }

    #[test]
    fn the_shop_changes_every_week() {
        let db = test_db();
        let d = NaiveDate::from_ymd_opt(2026, 6, 8).unwrap();
        let a = shop(&db, 1, d).unwrap();
        assert_eq!(a, shop(&db, 1, d + Days::new(6)).unwrap(), "la misma toda la semana");
        let b = shop(&db, 1, d + Days::new(7)).unwrap();
        assert_ne!(a.window, b.window);
        assert_eq!(a.window.len(), WINDOW);
        assert_eq!(a.window.iter().filter(|o| o.was.is_some()).count(), 1, "uno de oferta");
        assert!(a.always.iter().any(|o| o.item.id == "piruleta"));
        assert!(!a.window.iter().chain(&a.always).any(|o| o.item.id == "turron"), "el turrón, en Navidad");
        assert!(shop(&db, 1, NaiveDate::from_ymd_opt(2026, 12, 14).unwrap()).unwrap().window.iter().any(|o| o.item.id == "turron"));
    }

    #[test]
    fn vouchers() {
        let db = test_db();
        let ts = chrono::Local::now().timestamp();
        let s = shop(&db, 1, walk::day(ts)).unwrap();
        let o = s.window.iter().find(|o| o.stock == 2).or(s.window.first()).unwrap().clone();
        let rich = Wallet { points: 5000, moves: vec![], held: vec![], max_held: MAX_HELD };
        assert!(buy(&db, 1, &o.item.id, ts, &Wallet { points: o.price - 1, ..rich.clone() }).is_err(), "sin puntos no");
        buy(&db, 1, &o.item.id, ts, &rich).unwrap();
        let w = wallet(&db, 1, &[], &[], walk::day(ts)).unwrap();
        assert_eq!((w.points, w.held.len()), (-o.price, 1), "puede quedar en negativo");
        let left = shop(&db, 1, walk::day(ts)).unwrap().window.iter().find(|x| x.item.id == o.item.id).unwrap().left;
        assert_eq!(left, o.stock - 1);
        // Comerlo apunta la ración; quitarlo de lo comido devuelve el vale.
        let v = w.held[0].id;
        let e = eat(&db, 1, v, ts).unwrap();
        assert!(wallet(&db, 1, &[], &[], walk::day(ts)).unwrap().held.is_empty());
        agenda::uneat(&db, 1, e).unwrap();
        assert_eq!(wallet(&db, 1, &[], &[], walk::day(ts)).unwrap().held.len(), 1);
        smash(&db, 1, v).unwrap();
        let w = wallet(&db, 1, &[], &[], walk::day(ts)).unwrap();
        assert_eq!((w.points, w.held.len()), (-o.price, 0), "roto: no vuelven los puntos");
        // Pagado desde Comer, a precio entero y aunque no llegue.
        claim(&db, 1, "pizza", 99, None, ts).unwrap();
        assert_eq!(wallet(&db, 1, &[], &[], walk::day(ts)).unwrap().points, -o.price - 670);
    }

    #[test]
    fn points_for_moving() {
        let a = |kind: &str, min: i64, m: f64, sets: Vec<i32>| Activity { kind: kind.into(), ts: 0, seconds: min * 60, meters: Some(m), incline: None, resistance: None, sets, planned: false, source: "manual".into(), route: None, played: 0.0 };
        assert_eq!(session(&a("walk", 40, 3000.0, vec![])), 40);
        assert_eq!(session(&a("walk", 40, 4000.0, vec![])), 50, "deprisa");
        assert_eq!(session(&a("run", 20, 3000.0, vec![])), 30);
        assert!(session(&a("sentadilla", 0, 0.0, vec![15, 15, 15])) > 0);
    }

    #[test]
    fn harder_goals_are_worth_more() {
        let g = |id: &str, target: f64| Goal { id: id.into(), group: "x", title: String::new(), icon: "", now: 0.0, target, unit: "", date: None };
        assert!(worth(&g("km-1", 1.0)) < worth(&g("km-100", 100.0)));
        assert!(worth(&g("secreto-redondo", 1.0)) < worth(&g("secreto-maraton", 1.0)), "un secreto no vale por ser secreto");
        assert_eq!(worth(&g("imc-25", 1.0)), 600);
        assert_eq!(worth(&g("pasos-1000000", 1e6)), 500);
    }
}
