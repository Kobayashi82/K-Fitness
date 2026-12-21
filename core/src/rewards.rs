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

use crate::{activity::Activity, agenda::{self, Amounts, State}, menu::monday, plan, progress::{self, Goal}, train, walk};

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
        shop INTEGER NOT NULL,
        reserved TEXT
    );
    CREATE INDEX IF NOT EXISTS rewards_user ON rewards(user_id);";

/// Vales sin gastar que se pueden tener a la vez.
pub const MAX_HELD: usize = 3;
/// El comodín de la tienda: se guarda en `rewards` con este id y paga un fallo de la racha cuando ya no queda el de la semana.
pub const JOKER: &str = "comodin";
/// Como mucho, tantos guardados.
pub const MAX_JOKERS: i64 = 3;

/// Lo que cuesta el próximo: 500 el primero y 250 más por cada uno que ya se tenga guardado.
pub fn joker_price(held: i64) -> i64 {
    500 + 250 * held
}

/// Compra un comodín, si no hay ya los que caben y llegan los puntos.
pub fn buy_joker(db: &Connection, user: i64, ts: i64, wallet: &Wallet) -> Result<()> {
    let today = walk::day(ts);
    let held = agenda::reserve(db, user, today)?;
    if held >= MAX_JOKERS {
        return Err(anyhow!("ya tienes {MAX_JOKERS} comodines guardados"));
    }
    let price = joker_price(held);
    if wallet.points < price {
        return Err(anyhow!("no tienes puntos suficientes"));
    }
    db.execute(
        "INSERT INTO rewards (user_id, item, price, ts, week, state, shop) VALUES (?1, ?2, ?3, ?4, ?5, 'joker', 0)",
        params![user, JOKER, price, ts, monday(today).to_string()],
    )?;
    Ok(())
}
/// Lo que da cumplir todo lo del día, además de lo hecho.
const DAY_BONUS: i64 = 15;
/// En el escaparate.
const WINDOW: usize = 8;
/// Descuento del de oferta, en %.
const SALE: i64 = 30;
/// Hasta aquí (kcal), siempre a la venta.
const SMALL: i64 = 150;
/// Cuántos de los pequeños, siempre a la venta.
const ALWAYS: usize = 5;
/// Semanas en las que cuenta lo comprado para saber qué te gusta.
const TASTE_WEEKS: u64 = 8;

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
    /// Solo sale en esa temporada (`navidad`, `reyes`, `pascua`, `santos`, `verano`), y entonces siempre.
    #[serde(default)]
    pub season: Option<String>,
    /// En esas temporadas sale más (`verano`, `invierno`, `navidad`…).
    #[serde(default)]
    pub boost: Vec<String>,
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
        "vales" => &[(1.0, 10), (10.0, 60), (50.0, 200)],
        "premios-distintos" => &[(5.0, 30), (15.0, 100), (30.0, 250)],
        "plan-dias" => &[(1.0, 20), (10.0, 60), (50.0, 200), (100.0, 400)],
        "semanas-perfectas" => &[(1.0, 50), (4.0, 150), (12.0, 400)],
        "sin-red" => &[(4.0, 150), (12.0, 400), (26.0, 800)],
        "cinta-horas" => &[(10.0, 60), (50.0, 200), (100.0, 400)],
        "km-dia" => &[(8.0, 60), (12.0, 150), (20.0, 300)],
        "series" => &[(100.0, 30), (500.0, 120), (1000.0, 300)],
        "recetas" => &[(1.0, 10), (10.0, 40), (50.0, 150), (150.0, 350)],
        "tomas" => &[(10.0, 20), (50.0, 80), (100.0, 150)],
        "estirar" => &[(1.0, 10), (10.0, 40), (50.0, 150), (100.0, 300)],
        "estirar-minutos" => &[(60.0, 50), (300.0, 150), (1000.0, 400)],
        "estirar-distintos" => &[(7.0, 30), (f64::MAX, 80)],
        "estirar-despues" => &[(5.0, 30), (20.0, 100), (60.0, 300)],
        "estirar-seguidos" => &[(3.0, 20), (7.0, 60)],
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
                "road-met" if g.target == 1.0 => 300,
                "road-met" => 800,
                "road-back" => 600,
                "road-long" => 1000,
                "secreto-redondo" | "secreto-ano" | "secreto-vuelta" => 10,
                "secreto-sietes" | "secreto-mezcla" => 50,
                "secreto-capicua" => 75,
                "secreto-maraton" => 150,
                // Comprar un comodín no devuelve puntos.
                "comodin-comprado" => 0,
                "comodin-salva" => 50,
                "oferta" | "temporada" => 20,
                "raro" => 30,
                "secreto-romper" => 10,
                "secreto-pizza" | "secreto-reyes" | "secreto-valentin" => 20,
                "secreto-metro" => 30,
                "secreto-ardilla" => 50,
                "secreto-lunes" => 75,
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
    /// Cuándo se ganó o se gastó, para ordenarlos. Lo que se suma por días (ejercicio, estirar) va al acabar lo último.
    #[serde(skip)]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Voucher {
    pub id: i64,
    pub item: Item,
    pub price: i64,
    pub day: String,
    /// Guardado para una comida que aún no se ha comido: «2026-12-17|cena».
    pub reserved: Option<String>,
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

/// (id, item, price, ts, state, reserved)
type Row = (i64, String, i64, i64, String, Option<String>);

fn rows(db: &Connection, user: i64) -> Result<Vec<Row>> {
    let mut st = db.prepare("SELECT id, item, price, ts, state, reserved FROM rewards WHERE user_id=?1 ORDER BY ts, id")?;
    let r = st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
    Ok(r.collect::<rusqlite::Result<_>>()?)
}

fn name_of(id: &str) -> String {
    item(id).map_or_else(|| id.to_string(), |i| i.name.clone())
}

/// Los puntos, de dónde salen y los vales. `all`, las actividades; `goals`, los logros.
pub fn wallet(db: &Connection, user: i64, all: &[Activity], goals: &[Goal], today: NaiveDate) -> Result<Wallet> {
    let mut moves = vec![];
    // Por día: los puntos y cuándo acabó lo último.
    let mut by_day: BTreeMap<NaiveDate, (i64, i64)> = BTreeMap::new();
    // Cuándo acabó lo último del día, sea ejercicio o estirar: los logros y el día cumplido llegan con eso.
    let mut last: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    // Lo mismo por tipo, para los logros: los de caminar llegan al acabar de andar, y los de la tabla, con la tabla.
    let mut last_of: BTreeMap<(NaiveDate, &str), i64> = BTreeMap::new();
    for a in all {
        let (d, end) = (walk::day(a.ts), a.ts + a.seconds);
        let l = last_of.entry((d, if walk::is_walk(a) { progress::WALK } else { progress::STRENGTH })).or_default();
        *l = (*l).max(end);
        let e = by_day.entry(d).or_default();
        e.0 += session(a);
        e.1 = e.1.max(end);
        let l = last.entry(d).or_default();
        *l = (*l).max(end);
    }
    // Estirar da un punto por minuto, hasta diez al día: es un extra, no sustituye al ejercicio.
    let mut soft: BTreeMap<NaiveDate, (i64, i64)> = BTreeMap::new();
    for s in crate::stretch::history(db, user)? {
        let (d, end) = (walk::day(s.ts), s.ts + s.seconds);
        let l = last_of.entry((d, progress::STRETCH)).or_default();
        *l = (*l).max(end);
        let e = soft.entry(d).or_default();
        e.0 += s.seconds;
        e.1 = e.1.max(end);
        let l = last.entry(d).or_default();
        *l = (*l).max(end);
    }
    // Sin nada hecho ese día, al acabarlo.
    let late = |d: &NaiveDate| last.get(d).copied().unwrap_or_else(|| d.and_hms_opt(23, 59, 59).and_then(|t| t.and_local_timezone(chrono::Local).earliest()).map_or(0, |t| t.timestamp()));
    moves.extend(soft.iter().map(|(d, (s, at))| Move { day: d.to_string(), what: "Estirar".into(), points: ((s + 30) / 60).min(10), at: *at }).filter(|m| m.points > 0));
    moves.extend(by_day.iter().filter(|(_, (p, _))| *p > 0).map(|(d, (p, at))| Move { day: d.to_string(), what: "Ejercicio".into(), points: *p, at: *at }));
    let (days, paid) = agenda::closed(db, user, today)?;
    for (d, s) in &days {
        match s {
            State::Done => moves.push(Move { day: d.to_string(), what: "Día cumplido".into(), points: DAY_BONUS, at: late(d) + 2 }),
            State::Missed if !paid.contains(d) => moves.push(Move { day: d.to_string(), what: "Día sin hacer".into(), points: -2 * planned(db, user, *d)?, at: late(d) }),
            _ => {}
        }
    }
    if !days.iter().any(|(d, _)| *d == today) && plan::on(db, user, today)?.is_some_and(|p| !p.tasks.is_empty() && p.tasks.iter().all(|t| t.done)) {
        moves.push(Move { day: today.to_string(), what: "Día cumplido".into(), points: DAY_BONUS, at: late(&today) + 2 });
    }
    for g in goals {
        if let Some(d) = &g.date {
            // Desde el 2026-12-21 se guarda la hora. Los de antes solo saben el día: llegan con lo último que se hizo de su tipo.
            let at = g.at.unwrap_or_else(|| d.parse::<NaiveDate>().map_or(0, |d| last_of.get(&(d, g.group)).copied().unwrap_or_else(|| late(&d)) + 1));
            moves.push(Move { day: d.clone(), what: format!("Logro: {}", g.title), points: worth(g), at });
        }
    }
    let mut held = vec![];
    for (id, it, price, ts, state, reserved) in rows(db, user)? {
        let day = walk::day(ts).to_string();
        // `gift`: puntos dados a mano para probar (precio negativo).
        let what = match state.as_str() { "broken" => format!("Vale roto: {}", name_of(&it)), "gift" => "Puntos de prueba".into(), "joker" => "Comodín".into(), _ => format!("Premio: {}", name_of(&it)) };
        moves.push(Move { day: day.clone(), what, points: -price, at: ts });
        if state == "held"
            && let Some(i) = item(&it)
        {
            held.push(Voucher { id, item: i.clone(), price, day, reserved });
        }
    }
    let points = moves.iter().map(|m| m.points).sum();
    // Lo último primero, en el orden en que se ganó o se gastó.
    moves.sort_by(|a, b| (&b.day, b.at).cmp(&(&a.day, a.at)));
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
    /// Las épocas de esta semana: «Navidad», «Reyes»…
    pub seasons: Vec<String>,
    /// Los que no le interesan.
    pub hidden: Vec<Item>,
    /// El comodín: los guardados, el tope y lo que cuesta el próximo.
    pub jokers: Jokers,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Jokers {
    pub held: i64,
    pub max: i64,
    pub price: i64,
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

/// El domingo de Pascua (algoritmo de Meeus para el calendario gregoriano).
fn easter(y: i32) -> NaiveDate {
    let (a, b, c) = (y % 19, y / 100, y % 100);
    let (d, e) = (b / 4, b % 4);
    let g = (8 * b + 13) / 25;
    let h = (19 * a + b - d - g + 15) % 30;
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 19 * l) / 433;
    let month = (h + l - 7 * m + 90) / 25;
    let day = (h + l - 7 * m + 33 * month + 19) % 32;
    NaiveDate::from_ymd_opt(y, month as u32, day as u32).expect("la Pascua es una fecha")
}

/// Las temporadas, por su nombre para enseñarlas.
pub const SEASONS: [(&str, &str); 6] = [("navidad", "Navidad"), ("reyes", "Reyes"), ("pascua", "Semana Santa"), ("santos", "Todos los Santos"), ("verano", "Verano"), ("invierno", "Invierno")];

/// Si la semana que empieza el lunes `week` toca algo de esa temporada.
fn season_on(season: &str, week: NaiveDate) -> bool {
    if season == "reyes" {
        // La semana del 6 de enero y, si cae de lunes a miércoles, también la anterior.
        return [week.year(), week.year() + 1].iter().any(|y| {
            let six = NaiveDate::from_ymd_opt(*y, 1, 6).expect("6 de enero");
            week == monday(six) || (six.weekday().num_days_from_monday() <= 2 && week + Days::new(7) == monday(six))
        });
    }
    (0..7).map(|k| week + Days::new(k)).any(|d| {
        let (m, n) = (d.month(), d.day());
        match season {
            "navidad" => (m == 12 && n >= 15) || (m == 1 && n <= 6),
            "santos" => (m == 10 && n >= 25) || (m == 11 && n <= 2),
            "verano" => (6..=9).contains(&m),
            "invierno" => [11, 12, 1, 2].contains(&m) || (m == 3 && n <= 15),
            "pascua" => {
                let e = easter(d.year());
                d >= e - Days::new(14) && d <= e + Days::new(1)
            }
            _ => false,
        }
    })
}

fn in_season(i: &Item, week: NaiveDate) -> bool {
    i.season.as_deref().is_none_or(|s| season_on(s, week))
}

/// Veces que se ha comprado o pagado cada premio en las últimas semanas: lo que te gusta.
fn tastes(db: &Connection, user: i64, week: NaiveDate) -> Result<BTreeMap<String, i64>> {
    let from = (week - Days::new(7 * TASTE_WEEKS)).to_string();
    let mut st = db.prepare("SELECT item, COUNT(*) FROM rewards WHERE user_id=?1 AND week>=?2 AND state IN ('held','eaten') GROUP BY item")?;
    let r = st.query_map(params![user, from], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(r.collect::<rusqlite::Result<_>>()?)
}

fn hidden_key(user: i64) -> String {
    format!("rewards-hidden:{user}")
}

/// Los que no le interesan: no salen en la tienda.
pub fn hidden(db: &Connection, user: i64) -> Vec<String> {
    crate::settings::text(db, &hidden_key(user)).map_or(vec![], |s| s.split(',').filter(|x| item(x).is_some()).map(str::to_string).collect())
}

/// «No me interesa», o deshacerlo.
pub fn hide(db: &Connection, user: i64, id: &str, on: bool) -> Result<()> {
    if item(id).is_none() {
        return Err(anyhow!("ese premio no existe"));
    }
    let mut l = hidden(db, user);
    l.retain(|x| x != id);
    if on {
        l.push(id.to_string());
    }
    crate::settings::set_text(db, &hidden_key(user), &l.join(","))
}

fn bought_this_week(db: &Connection, user: i64, week: NaiveDate) -> Result<BTreeMap<String, i64>> {
    let mut st = db.prepare("SELECT item, COUNT(*) FROM rewards WHERE user_id=?1 AND week=?2 AND shop=1 GROUP BY item")?;
    let r = st.query_map(params![user, week.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(r.collect::<rusqlite::Result<_>>()?)
}

pub fn shop(db: &Connection, user: i64, today: NaiveDate) -> Result<Shop> {
    let week = monday(today);
    let bought = bought_this_week(db, user, week)?;
    let taste = tastes(db, user, week)?;
    let no = hidden(db, user);
    let offer = |i: &Item, sale: bool, stock: i64| {
        let full = price(i);
        let p = if sale { ((full * (100 - SALE)) as f64 / 500.0).round() as i64 * 5 } else { full };
        Offer { item: i.clone(), price: p, was: sale.then_some(full), stock, left: (stock - bought.get(&i.id).copied().unwrap_or(0)).max(0) }
    };
    let mut dice = Dice((week.num_days_from_ce() as u64).wrapping_mul(2_654_435_761) ^ (user as u64).wrapping_mul(40_503) | 1);
    let liked = |i: &Item| taste.get(&i.id).copied().unwrap_or(0);
    let open: Vec<&Item> = CATALOG.iter().filter(|i| in_season(i, week) && !no.contains(&i.id)).collect();
    // Siempre a la venta: los pequeños, primero los que más compra; el resto, a suertes cada semana.
    let mut small: Vec<(i64, u64, &Item)> = open.iter().filter(|i| i.kcal <= SMALL && !i.rare && i.season.is_none()).map(|i| (liked(i), dice.roll(), *i)).collect();
    small.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let always: Vec<Offer> = small.iter().take(ALWAYS).map(|x| offer(x.2, false, 3)).collect();
    // Los de temporada salen siempre en su temporada; el resto, a suertes: más papeletas lo que le gusta y lo de la época,
    // menos los raros.
    let mut chosen: Vec<&Item> = open.iter().copied().filter(|i| i.season.is_some()).take(WINDOW - 3).collect();
    let mut pool: Vec<&Item> = open.iter().copied().filter(|i| i.season.is_none() && (i.kcal > SMALL || i.rare)).collect();
    let tickets = |i: &Item| (if i.rare { 1 } else { 4 }) * (1 + liked(i).min(2) as u64) * if i.boost.iter().any(|s| season_on(s, week)) { 2 } else { 1 };
    while chosen.len() < WINDOW && !pool.is_empty() {
        let mut n = dice.roll() % pool.iter().map(|i| tickets(i)).sum::<u64>();
        let k = pool.iter().position(|i| {
            let t = tickets(i);
            if n < t { true } else { n -= t; false }
        });
        chosen.push(pool.remove(k.unwrap_or(0)));
    }
    let sale = (dice.roll() % chosen.len().max(1) as u64) as usize;
    let window = chosen.iter().enumerate().map(|(k, i)| offer(i, k == sale, if i.kcal >= 500 { 1 } else { 2 })).collect();
    let seasons = SEASONS.iter().filter(|(s, _)| *s != "invierno" && season_on(s, week)).map(|x| x.1.to_string()).collect();
    let hidden = no.iter().filter_map(|x| item(x)).cloned().collect();
    let held = agenda::reserve(db, user, today)?;
    let jokers = Jokers { held, max: MAX_JOKERS, price: joker_price(held) };
    Ok(Shop { week: week.to_string(), next: (week + Days::new(7)).to_string(), always, window, seasons, hidden, jokers })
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

fn slot(day: &str, meal: &str) -> String {
    format!("{day}|{meal}")
}

/// Guarda un vale para una comida del menú cambiada por otra cosa que aún no se ha comido.
pub fn reserve(db: &Connection, user: i64, voucher: i64, day: &str, meal: &str) -> Result<()> {
    if db.execute("UPDATE rewards SET reserved=?1 WHERE id=?2 AND user_id=?3 AND state='held' AND reserved IS NULL", params![slot(day, meal), voucher, user])? == 0 {
        return Err(anyhow!("ese vale ya no está"));
    }
    Ok(())
}

/// Esa comida ya no lleva lo de los vales (se vuelve a la receta o se cambia otra vez): quedan libres.
pub fn unreserve(db: &Connection, user: i64, day: &str, meal: &str) -> Result<()> {
    db.execute("UPDATE rewards SET reserved=NULL WHERE user_id=?1 AND state='held' AND reserved=?2", params![user, slot(day, meal)])?;
    Ok(())
}

/// Se ha comido algo de esa comida: los vales guardados para ella se gastan.
pub(crate) fn eaten_slot(db: &Connection, user: i64, day: NaiveDate, meal: &str, eaten: i64) -> Result<()> {
    db.execute(
        "UPDATE rewards SET state='eaten', eaten_id=?1, reserved=NULL WHERE user_id=?2 AND state='held' AND reserved=?3",
        params![eaten, user, slot(&day.to_string(), meal)],
    )?;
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
    fn jokers_cost_more_each_and_three_at_most() {
        let db = test_db();
        crate::db::save_user(&db, &crate::db::UserInput { id: None, name: "A".into(), sex: crate::body::Sex::Male, birth_date: "1990-01-01".into(), height_cm: 175.0, color: "#fff".into() }).unwrap();
        let rich = Wallet { points: 10_000, moves: vec![], held: vec![], max_held: MAX_HELD };
        let ts = chrono::Local::now().timestamp();
        assert!(buy_joker(&db, 1, ts, &Wallet { points: 499, ..rich.clone() }).is_err(), "sin puntos");
        for _ in 0..3 {
            buy_joker(&db, 1, ts, &rich).unwrap();
        }
        assert!(buy_joker(&db, 1, ts, &rich).is_err(), "como mucho tres");
        let prices: Vec<i64> = db.prepare("SELECT price FROM rewards WHERE item='comodin' ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(prices, [500, 750, 1000]);
        let w = wallet(&db, 1, &[], &[], walk::today()).unwrap();
        assert!(w.held.is_empty() && w.moves.iter().filter(|m| m.what == "Comodín").count() == 3);
    }

    #[test]
    fn the_catalog_is_fine() {
        let mut ids = std::collections::BTreeSet::new();
        for i in catalog() {
            assert!(ids.insert(&i.id), "repetido: {}", i.id);
            assert!(["salado", "bolleria", "dulces", "helados", "bebidas"].contains(&i.group.as_str()), "{}", i.id);
            assert!(i.kcal > 0 && !i.words.is_empty() && !i.portion.is_empty(), "{}", i.id);
            let svg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../ui/public/premios/{}.svg", i.id));
            assert!(svg.exists(), "falta el dibujo de {}", i.id);
            assert!(i.season.iter().chain(&i.boost).all(|s| SEASONS.iter().any(|x| x.0 == s)), "{}", i.id);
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
        assert!(a.always.len() <= ALWAYS);
        let xmas = shop(&db, 1, NaiveDate::from_ymd_opt(2026, 12, 14).unwrap()).unwrap();
        assert!(xmas.window.iter().any(|o| o.item.id == "turron") && xmas.seasons == ["Navidad"]);
    }

    #[test]
    fn seasons() {
        let d = |y, m, n| NaiveDate::from_ymd_opt(y, m, n).unwrap();
        assert_eq!(easter(2026), d(2026, 4, 5));
        assert_eq!(easter(2027), d(2027, 3, 28));
        // El 6 de enero de 2027 es miércoles: el roscón, esa semana y la anterior.
        assert!(season_on("reyes", monday(d(2027, 1, 6))) && season_on("reyes", monday(d(2026, 12, 30))));
        assert!(!season_on("reyes", monday(d(2026, 12, 23))));
        // En 2029 cae en sábado: solo esa semana.
        assert!(season_on("reyes", monday(d(2029, 1, 6))) && !season_on("reyes", monday(d(2028, 12, 30))));
        assert!(season_on("pascua", monday(d(2026, 3, 30))) && !season_on("pascua", monday(d(2026, 5, 4))));
        assert!(season_on("santos", monday(d(2026, 10, 26))) && season_on("verano", monday(d(2026, 7, 13))));
        let db = test_db();
        let ids = |day: NaiveDate| shop(&db, 1, day).unwrap().window.into_iter().map(|o| o.item.id).collect::<Vec<_>>();
        assert!(ids(d(2026, 3, 30)).contains(&"torrijas".to_string()));
        assert!(ids(d(2026, 7, 13)).contains(&"horchata".to_string()));
        assert!(ids(d(2026, 10, 28)).contains(&"bunuelos".to_string()));
        assert!(ids(d(2027, 1, 4)).contains(&"roscon".to_string()));
        assert!(!ids(d(2026, 12, 14)).contains(&"roscon".to_string()), "el roscón, solo en Reyes");
    }

    #[test]
    fn it_learns_what_you_like() {
        let db = test_db();
        let ts = chrono::Local::now().timestamp();
        let today = walk::day(ts);
        hide(&db, 1, "vino", true).unwrap();
        let s = shop(&db, 1, today).unwrap();
        assert!(!s.always.iter().chain(&s.window).any(|o| o.item.id == "vino") && s.hidden.len() == 1);
        // Lo que compra sale más: con muchas compras de algo, casi siempre está.
        for _ in 0..3 {
            claim(&db, 1, "brownie", 1, None, ts).unwrap();
            claim(&db, 1, "polo", 1, None, ts).unwrap();
        }
        let weeks = (0..20).filter(|k| shop(&db, 1, today + Days::new(7 * k)).unwrap().window.iter().any(|o| o.item.id == "brownie")).count();
        assert!(weeks >= 4, "{weeks}");
        assert_eq!(shop(&db, 1, today).unwrap().always[0].item.id, "polo");
        hide(&db, 1, "vino", false).unwrap();
        assert!(shop(&db, 1, today).unwrap().hidden.is_empty());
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
        // Guardado para la cena: se gasta al apuntarla; volver a la receta lo suelta.
        buy(&db, 1, &o.item.id, ts, &rich).unwrap();
        let v = wallet(&db, 1, &[], &[], walk::day(ts)).unwrap().held[0].id;
        let day = walk::day(ts).to_string();
        reserve(&db, 1, v, &day, "cena").unwrap();
        assert!(reserve(&db, 1, v, &day, "comida").is_err(), "ya está guardado");
        assert_eq!(wallet(&db, 1, &[], &[], walk::day(ts)).unwrap().held[0].reserved, Some(format!("{day}|cena")));
        unreserve(&db, 1, &day, "cena").unwrap();
        reserve(&db, 1, v, &day, "cena").unwrap();
        agenda::eat(&db, 1, ts, "picoteo", "Otra cosa", Amounts::default(), false).unwrap();
        assert_eq!(wallet(&db, 1, &[], &[], walk::day(ts)).unwrap().held.len(), 1, "lo de otra comida no lo gasta");
        let e = agenda::eat(&db, 1, ts, "cena", "Pizza", Amounts::default(), false).unwrap();
        assert!(wallet(&db, 1, &[], &[], walk::day(ts)).unwrap().held.is_empty());
        agenda::uneat(&db, 1, e).unwrap();
        smash(&db, 1, v).unwrap();
        // Pagado desde Comer, a precio entero y aunque no llegue.
        claim(&db, 1, "pizza", 99, None, ts).unwrap();
        assert_eq!(wallet(&db, 1, &[], &[], walk::day(ts)).unwrap().points, -2 * o.price - 670);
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
        let g = |id: &str, target: f64| Goal { id: id.into(), group: "x", title: String::new(), icon: "", now: 0.0, target, unit: "", date: None, desc: String::new(), at: None };
        assert!(worth(&g("km-1", 1.0)) < worth(&g("km-100", 100.0)));
        assert!(worth(&g("secreto-redondo", 1.0)) < worth(&g("secreto-maraton", 1.0)), "un secreto no vale por ser secreto");
        assert_eq!(worth(&g("imc-25", 1.0)), 600);
        assert_eq!(worth(&g("pasos-1000000", 1e6)), 500);
    }
}
