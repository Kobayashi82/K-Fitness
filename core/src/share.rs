//! Caminar juntos: la tarjeta que se envía a la familia y lo que llega de los demás (docs/CAMINAR-JUNTOS.md).
//!
//! Habla el formato de Weight Tracker. Lo que no está activado no se mete en la tarjeta. Lo que llega es texto ajeno:
//! aquí se recorta y se comprueba antes de enseñarlo.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use anyhow::{Result, anyhow};
use chrono::{DateTime, Days, NaiveDate, SecondsFormat, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{activity::Activity, db, made, menu, pressure, progress, settings, train, waist, walk};

pub const APP: &str = "weight-tracker-coop";
pub const SERVER: &str = "fitness.share.kobayashi82.net";

/// Lo que se comparte con un grupo, aparte de la ruta, los km y el nombre, que siempre van.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sharing {
    pub exercise: bool,
    pub routines: bool,
    pub food: bool,
    pub stats: bool,
    pub achievements: bool,
    pub weight: bool,
    pub pressure: bool,
    /// La cintura, en cm: una medida por día.
    pub waist: bool,
}

impl Sharing {
    /// Lo de un grupo nuevo: la ruta, los km y los logros; lo de salud, apagado (su decisión, 2026-12-18).
    pub fn new_group() -> Self {
        Self { stats: true, achievements: true, ..Self::default() }
    }
}

/// Un grupo: un código, con su nombre, lo que se le comparte y a quién no quiero ver. Ocultarlo solo deja de enseñarlo
/// aquí: la tarjeta se sigue enviando (su decisión, 2026-12-18: ocultar, sin pausar).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Es una contraseña. `código` o `código@servidor`.
    pub code: String,
    pub hidden: bool,
    /// Las personas que no quiero ver en este grupo, por su id.
    pub hide: Vec<String>,
    #[serde(flatten)]
    pub what: Sharing,
}

impl Group {
    /// ¿Veo a esta persona en este grupo?
    pub fn shows(&self, id: &str) -> bool {
        !self.hidden && !self.hide.iter().any(|h| h.eq_ignore_ascii_case(id))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Share {
    pub enabled: bool,
    /// El código de antes de los grupos: al cargar, pasa a ser el grupo «Familia».
    pub code: String,
    /// Mis grupos (familia, amigos…): uno por código.
    pub groups: Vec<Group>,
    /// Dónde vivo: de aquí salen mis caminos con cada uno.
    pub home: crate::roads::Home,
    /// Cómo me ven los demás.
    pub name: String,
    /// Mi avatar: un emoji de los que ofrece la interfaz.
    pub icon: String,
    /// O una foto mía, ya pequeña: `data:image/webp;base64,…`. Va con el emoji, para quien no la entienda.
    pub photo: String,
    /// La foto es el avatar elegido; si no, el emoji. La foto se guarda igual, para volver a ella.
    #[serde(default = "yes")]
    pub photo_on: bool,
    /// Lo que se compartía antes de los grupos: pasa al grupo «Familia».
    #[serde(flatten)]
    pub what: Sharing,
}

/// Un emoji, y nada más: ni letras ni texto largo.
pub(crate) fn emoji(s: &str) -> Option<&str> {
    let s = s.trim();
    (!s.is_empty() && s.chars().count() <= 8 && s.chars().all(|c| c as u32 >= 0x200D)).then_some(s)
}

impl Share {
    pub fn avatar(&self) -> &str {
        emoji(&self.icon).unwrap_or("🏃")
    }

    pub fn photo(&self) -> Option<&str> {
        photo(&self.photo).filter(|_| self.photo_on)
    }

    /// ¿Veo a esta persona? En alguno de sus grupos, sin ocultar.
    pub fn shows(&self, f: &Friend) -> bool {
        self.groups.iter().any(|g| f.groups.contains(&g.id) && g.shows(&f.id))
    }
}

fn yes() -> bool {
    true
}

/// Lo más que ocupa una foto de avatar, en caracteres (unos 18 KB de imagen).
pub const PHOTO_MAX: usize = 24_000;

/// Una foto pequeña en `data:` (webp, jpeg o png) y nada más: ni enlaces ni otra cosa.
pub fn photo(s: &str) -> Option<&str> {
    let body = ["data:image/webp;base64,", "data:image/jpeg;base64,", "data:image/png;base64,"].iter().find_map(|p| s.strip_prefix(p))?;
    (s.len() <= PHOTO_MAX && !body.is_empty() && body.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))).then_some(s)
}

/// Lo que no decide la persona: quién soy en la familia y los ánimos.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub member: String,
    sent: Vec<Cheer>,
    /// Último ánimo ya contado de cada uno.
    seen: BTreeMap<String, String>,
    pub cheers: i64,
    /// Con qué código camino y desde qué día hay alguien más: de ahí cuenta el camino de la familia.
    family: String,
    since: String,
    /// El día que los dos lados del camino se juntaron, y en qué kilómetro desde Londres. Ya no cambia.
    pub met: Option<(String, f64)>,
    /// Hasta qué ánimo he cerrado en Hoy.
    closed: String,
    /// Todos los ánimos enviados: `sent` solo guarda los últimos.
    sent_total: i64,
    /// Duelos, por el lunes de su semana: si lo gané.
    duels: BTreeMap<String, bool>,
    /// Lo más que se ha llegado en cada logro de «Juntos», y el día en que se consiguió. Depende de otros y no se puede
    /// volver a calcular: lo ganado se queda.
    top: BTreeMap<String, f64>,
    won: BTreeMap<String, String>,
    /// Los días de cada uno (`days`: km, pasos y, si los manda, minutos): solo mandan los 14 últimos, y aquí se guardan
    /// para ver semanas más viejas.
    days: BTreeMap<String, BTreeMap<String, Vec<f64>>>,
    /// Mi camino con cada persona, por su id.
    pub roads: BTreeMap<String, crate::roads::Road>,
    /// Dónde vive alguien, elegido aquí porque lo que manda no estaba claro. Solo vale aquí.
    pub fix: BTreeMap<String, crate::roads::Home>,
    /// Lo que salió al buscar un nombre (en minúsculas): los sitios que se llaman así.
    pub found: BTreeMap<String, Vec<crate::roads::Home>>,
}

/// Cuántos días de los demás se guardan: las 12 semanas de «Semana a semana».
const KEEP_DAYS: u64 = 84;

impl State {
    /// Guarda sus días. Lo que cae en sus 14 días y no viene es que ese día no anduvo.
    fn keep_days(&mut self, id: &str, card: &Value, today: NaiveDate) {
        if !card["days"].is_array() {
            return;
        }
        let end = day_of(&card["todayDate"]).and_then(|d| d.parse::<NaiveDate>().ok()).filter(|d| *d <= today + Days::new(1)).unwrap_or(today);
        // Minutos desde el 2026-12-18 (mensaje 56): si los manda, un día que no viene son cero minutos también.
        let with_minutes = list(&card["days"], 14).any(|d| d["minutes"].is_number());
        let kept = self.days.entry(id.to_string()).or_default();
        for d in 0..14 {
            kept.insert((end - Days::new(d)).to_string(), if with_minutes { vec![0.0; 3] } else { vec![0.0; 2] });
        }
        let oldest = (end - Days::new(13)).to_string();
        for d in list(&card["days"], 14) {
            if let Some(date) = day_of(&d["date"]).filter(|x| *x >= oldest && *x <= end.to_string()) {
                let mut v = vec![number(&d["km"], 300.0), number(&d["steps"], 200_000.0).round()];
                if d["minutes"].is_number() {
                    v.push(number(&d["minutes"], 1440.0).round());
                }
                kept.insert(date, v);
            }
        }
        // Ni lo de antes de empezar de cero.
        let gone = (today - Days::new(KEEP_DAYS)).to_string().max(self.since.clone());
        kept.retain(|d, _| *d >= gone);
    }

    /// Desde qué día cuenta lo de los demás: cuando apareció alguien, o el último «empezar de cero».
    pub fn start(&self) -> Option<NaiveDate> {
        self.since.parse().ok()
    }

    /// Lo de su tarjeta que es de antes de empezar no cuenta: una semana solo si empezó ese día o después, como los duelos.
    fn trim(&self, f: &mut Friend) {
        let Some(start) = self.start() else { return };
        let monday = menu::monday(crate::walk::today());
        if monday < start {
            (f.week_km, f.week_steps, f.week) = (None, None, None);
        }
        if monday - Days::new(7) < start {
            (f.last_week_km, f.last_week_steps) = (None, None);
        }
        f.active.retain(|d| *d >= start);
    }

    /// Los días guardados de alguien.
    pub fn days_of(&self, id: &str) -> BTreeMap<String, Vec<f64>> {
        self.days.iter().find(|(k, _)| k.eq_ignore_ascii_case(id)).map(|(_, v)| v.clone()).unwrap_or_default()
    }
}

/// Logros de «Juntos»: identificador (los de Weight Tracker), de qué dependen, meta, icono, título y unidad.
const TOGETHER: [(&str, &str, f64, &str, &str, &str); 14] = [
    ("pal-1", "pals", 1.0, "👫", "Caminar con alguien", "persona"),
    ("cheer-1", "sent", 1.0, "👏", "Primer ánimo enviado", "ánimos"),
    ("cheer-25", "sent", 25.0, "🎉", "25 ánimos enviados", "ánimos"),
    ("cheer-got-1", "got", 1.0, "📣", "Alguien te anima", "ánimos"),
    ("both-route", "route", 1.0, "🎌", "Terminar los dos la misma ruta", "rutas"),
    ("both-days-7", "days", 7.0, "🤜", "Moveros los dos 7 días seguidos, los mismos", "días"),
    ("duel-1", "duel", 1.0, "🏆", "Ganar el duelo de una semana", "duelos"),
    ("duel-5", "duel", 5.0, "🥊", "Ganar 5 duelos", "duelos"),
    ("team-100", "team", 100.0, "🤝", "100 km de rutas entre todos", "km"),
    ("team-500", "team", 500.0, "🌐", "500 km de rutas entre todos", "km"),
    // Los caminos de dos (core/src/roads.rs), en lugar de los de Dover, París y Madrid (su decisión, 2026-12-18).
    ("road-met-1", "met", 1.0, "🤗", "Juntarte con alguien en vuestro camino", "personas"),
    ("road-met-3", "met", 3.0, "🫂", "Juntarte con 3 personas", "personas"),
    ("road-back-1", "back", 1.0, "🔁", "Ida y vuelta: volver a casa después de juntaros", "caminos"),
    ("road-long-1000", "long", 1000.0, "🌍", "Juntaros en un camino de 1.000 km o más", "km"),
];

impl State {
    /// Los logros de los caminos de dos: con cuántos me he juntado, cuántos de ida y vuelta, y el más largo.
    pub fn record_roads(&mut self, today: NaiveDate) {
        let met: Vec<f64> = self.roads.values().filter(|r| r.met.is_some()).map(|r| r.km).collect();
        let back = self.roads.values().filter(|r| r.back.is_some()).count();
        self.reach("met", met.len() as f64, today);
        self.reach("back", back as f64, today);
        self.reach("long", met.iter().copied().fold(0.0, f64::max), today);
    }

    fn reach(&mut self, what: &str, value: f64, today: NaiveDate) {
        // Nunca antes del día en que se empezó: de madrugada aún es ayer.
        let day = self.start().map_or(today, |s| s.max(today)).to_string();
        let top = self.top.entry(what.into()).or_default();
        *top = top.max(value);
        for (id, ..) in TOGETHER.iter().filter(|g| g.1 == what && *top >= g.2) {
            self.won.entry((*id).into()).or_insert_with(|| day.clone());
        }
    }
}

/// Los días con algo de ejercicio de las dos últimas semanas.
pub fn active_days(all: &[Activity], today: NaiveDate) -> BTreeSet<NaiveDate> {
    all.iter().map(|a| walk::day(a.ts)).filter(|d| *d > today - Days::new(14) && *d <= today).collect()
}

/// Los que coinciden, los más seguidos.
fn together_in_a_row(mine: &BTreeSet<NaiveDate>, theirs: &BTreeSet<NaiveDate>) -> usize {
    let (mut best, mut run, mut last) = (0, 0, None);
    for d in mine.intersection(theirs) {
        run = if last.is_some_and(|l: NaiveDate| l + Days::new(1) == *d) { run + 1 } else { 1 };
        last = Some(*d);
        best = best.max(run);
    }
    best
}

/// Apunta lo conseguido con lo que acaba de llegar. `routes`, lo mío en cada ruta; `active`, mis días con ejercicio.
pub fn record(state: &mut State, me: &Mine, routes: &BTreeMap<&str, f64>, active: &BTreeSet<NaiveDate>, friends: &[Friend], today: NaiveDate) {
    state.reach("got", state.cheers as f64, today);
    if friends.is_empty() {
        return;
    }
    state.reach("pals", friends.len() as f64, today);
    let ended = |id: &str, km: f64| walk::route(id).is_some_and(|r| km >= r.len() - 0.05);
    let both = routes.iter().filter(|(id, km)| ended(id, **km) && friends.iter().any(|f| ended(id, f.routes.get(**id).copied().unwrap_or(0.0)))).count();
    state.reach("route", both as f64, today);
    state.reach("days", friends.iter().map(|f| together_in_a_row(active, &f.active)).max().unwrap_or(0) as f64, today);
    state.reach("team", routes.values().sum::<f64>() + friends.iter().map(|f| f.total_km).sum::<f64>(), today);
    // En kilómetros: los pasos los cuenta cada programa a su manera (acordado con Weight Tracker, 2026-12-16).
    if let Some(best) = friends.iter().filter_map(|f| f.last_week_km).max_by(f64::total_cmp) {
        // Solo semanas enteras desde que se empezó: lo de antes no era un duelo.
        let week = menu::monday(today) - Days::new(7);
        if state.since.parse::<NaiveDate>().is_ok_and(|s| week < s) {
            state.duels.remove(&week.to_string());
        } else {
            state.duels.insert(week.to_string(), me.last_week_km > best);
        }
        state.reach("duel", state.duels.values().filter(|w| **w).count() as f64, today);
    }
    let (south, north): (Vec<_>, Vec<_>) = friends.iter().partition(|f| f.from_lanjaron);
    let north = north.iter().map(|f| f.fam_km).sum::<f64>();
    let south = me.fam_km + south.iter().map(|f| f.fam_km).sum::<f64>();
    let _ = (north, south);
    state.record_roads(today);
}

pub fn together(db: &Connection, user: i64) -> Vec<progress::Goal> {
    let s = state(db, user);
    TOGETHER.iter().map(|(id, what, target, icon, title, unit)| {
        let date = s.won.get(*id).cloned();
        let now = if date.is_some() { *target } else { s.top.get(*what).copied().unwrap_or(0.0).min(*target) };
        progress::Goal { id: (*id).into(), group: progress::TOGETHER, title: (*title).into(), icon, now, target: *target, unit, date, desc: crate::explica::explain(id, *target), at: None }
    }).collect()
}

impl State {
    /// Otra familia empieza su camino de cero. Dice si ha cambiado.
    /// El camino de Londres a Lanjarón es del grupo con el que se empezó; si ya no está, del primero.
    pub fn join_groups(&mut self, groups: &[Group]) -> bool {
        match groups.iter().find(|g| g.code.trim() == self.family) {
            Some(_) => false,
            None => self.join(groups.first().map_or("", |g| g.code.trim())),
        }
    }

    /// El grupo del camino de Londres a Lanjarón.
    pub fn family_group<'a>(&self, groups: &'a [Group]) -> Option<&'a Group> {
        groups.iter().find(|g| g.code.trim() == self.family)
    }

    pub fn join(&mut self, code: &str) -> bool {
        let new = self.family != code;
        if new {
            self.family = code.into();
            self.since.clear();
            self.met = None;
        }
        new
    }
}

/// De Londres a Lanjarón, en kilómetros. Lo mismo que en Weight Tracker.
const FAMILY_ROAD: f64 = 2415.0;

/// Yo salgo de Lanjarón. Cuando entre todos se completa, se han juntado, en el kilómetro de
/// quien salió de Londres. Igual que en Weight Tracker.
pub fn meet(state: &mut State, my_km: f64, friends: &[Friend], today: NaiveDate) {
    let from_london: f64 = friends.iter().filter(|f| !f.from_lanjaron).map(|f| f.fam_km).sum();
    let total = my_km + friends.iter().map(|f| f.fam_km).sum::<f64>();
    if state.met.is_none() && from_london > 0.0 && total >= FAMILY_ROAD {
        state.met = Some((today.to_string(), from_london.min(FAMILY_ROAD)));
    }
}

/// Lo mío para el duelo de la semana y el camino de la familia.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mine {
    pub week_steps: i64,
    pub last_week_steps: i64,
    pub week_km: f64,
    pub last_week_km: f64,
    pub fam_km: f64,
}

pub fn mine(all: &[Activity], height_cm: f64, state: &State, today: NaiveDate) -> Mine {
    let monday = menu::monday(today);
    let within = |from: NaiveDate, to: NaiveDate| all.iter().filter(move |a| walk::is_walk(a) && (from..to).contains(&walk::day(a.ts)));
    let km = |from: NaiveDate, to: NaiveDate| within(from, to).map(|a| a.meters.unwrap_or(0.0) / 1000.0).sum::<f64>();
    Mine {
        week_steps: steps(within(monday, NaiveDate::MAX), height_cm),
        last_week_steps: steps(within(monday - Days::new(7), monday), height_cm),
        week_km: (km(monday, NaiveDate::MAX) * 100.0).round() / 100.0 + 0.0, // sin «-0»
        last_week_km: (km(monday - Days::new(7), monday) * 100.0).round() / 100.0 + 0.0,
        fam_km: state.since.parse().map_or(0.0, |d| (km(d, NaiveDate::MAX) * 100.0).round() / 100.0 + 0.0),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cheer {
    to: String,
    at: String,
}

fn get<T: Default + serde::de::DeserializeOwned>(db: &Connection, key: String) -> T {
    settings::text(db, &key).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn load(db: &Connection, user: i64) -> Share {
    let mut s: Share = get(db, format!("share:{user}"));
    // De antes de los grupos: el código que había pasa a ser «Familia», con lo que se compartía.
    if s.groups.is_empty() && s.enabled && !s.code.trim().is_empty() {
        s.groups.push(Group { id: "familia".into(), name: "Familia".into(), code: s.code.trim().into(), what: s.what.clone(), ..Group::default() });
    }
    s
}

pub fn save(db: &Connection, user: i64, s: &Share) -> Result<()> {
    let mut s = s.clone();
    let mut seen = BTreeSet::new();
    for g in &mut s.groups {
        g.name = g.name.trim().into();
        g.code = g.code.trim().into();
        if g.name.is_empty() || g.name.chars().count() > 30 {
            return Err(anyhow!("ponle un nombre al grupo, de 30 letras como mucho"));
        }
        address(&g.code).map_err(|e| anyhow!("{}: {e}", g.name))?;
        if !seen.insert(address(&g.code)?) {
            return Err(anyhow!("ya tienes un grupo con ese código"));
        }
        if g.id.is_empty() {
            g.id = format!("g{}", db::random_hex(db, 4)?);
        }
        g.hide.retain(|h| (8..=32).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    // Ya está todo en los grupos: el código de antes no vuelve a crear «Familia».
    s.enabled = !s.groups.is_empty();
    s.code.clear();
    if s.home.is_set() && !s.home.valid() {
        return Err(anyhow!("ese sitio no vale: búscalo otra vez"));
    }
    if s.enabled && (s.name.trim().is_empty() || s.name.chars().count() > 40) {
        return Err(anyhow!("pon el nombre con el que te verán"));
    }
    if !s.photo.is_empty() && photo(&s.photo).is_none() {
        return Err(anyhow!("esa imagen no vale: prueba con otra"));
    }
    settings::set_text(db, &format!("share:{user}"), &serde_json::to_string(&s)?)
}

pub fn state(db: &Connection, user: i64) -> State {
    get(db, format!("share-state:{user}"))
}

pub fn save_state(db: &Connection, user: i64, s: &State) -> Result<()> {
    settings::set_text(db, &format!("share-state:{user}"), &serde_json::to_string(s)?)
}

/// Dirección de la familia a partir de su código.
pub fn address(code: &str) -> Result<String> {
    let (code, host) = code.trim().split_once('@').unwrap_or((code.trim(), SERVER));
    let local = host.starts_with("localhost:");
    let good = |s: &str, extra: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    if !(12..=64).contains(&code.len()) || !good(code, "-") || !good(host, if local { ".-:" } else { ".-" }) {
        return Err(anyhow!("ese código no es válido"));
    }
    Ok(format!("{}://{host}/v1/{code}", if local { "http" } else { "https" }))
}

fn iso(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// El último ánimo de alguien.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cheered {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub photo: Option<String>,
    pub at: String,
    /// Aún no se lo he devuelto.
    pub owed: bool,
    /// Reciente, sin devolver y sin cerrar: sale en Hoy.
    pub show: bool,
}

/// Quién me ha animado, del más reciente al más antiguo.
pub fn cheered(state: &State, friends: &[Friend], now: DateTime<Utc>) -> Vec<Cheered> {
    let day_ago = iso(now - chrono::Duration::hours(24));
    let mut list: Vec<_> = friends.iter().filter_map(|f| {
        let at = state.seen.get(&f.id)?.clone();
        let owed = !state.sent.iter().any(|c| c.to == f.id && c.at > at);
        Some(Cheered { id: f.id.clone(), name: f.name.clone(), icon: f.icon.clone(), photo: f.photo.clone(), owed, show: owed && at > day_ago && at > state.closed, at })
    }).collect();
    list.sort_by(|a, b| b.at.cmp(&a.at));
    list
}

/// Visto: no vuelve a salir en Hoy hasta el siguiente.
pub fn close_cheers(state: &mut State) {
    state.closed = state.seen.values().max().cloned().unwrap_or_default();
}

pub fn cheer(state: &mut State, to: &str) {
    state.sent_total = state.sent_total.max(state.sent.len() as i64) + 1;
    state.reach("sent", state.sent_total as f64, crate::walk::today());
    state.sent.push(Cheer { to: to.into(), at: iso(Utc::now()) });
    let extra = state.sent.len().saturating_sub(20);
    state.sent.drain(..extra);
}

/// La zancada, sobre la altura: cuanto más deprisa, más larga. Medido en la cinta con la cámara (2026-12-20): andando, 0,365 a
/// 4 km/h, 0,395 a 4,7 y 0,425 a 5,2; corriendo, 0,506 a 8. Corriendo más o menos deprisa no se ha medido: se supone que los pasos
/// por minuto suben poco, unos 3 por cada km/h. Sin saber la velocidad, la de siempre.
fn stride(a: &Activity) -> f64 {
    let speed = if a.seconds > 0 { a.meters.unwrap_or(0.0) / a.seconds as f64 * 3.6 } else { 0.0 };
    let (usual, at, range) = if a.kind == "run" { (0.5, 8.0, 0.4..=0.9) } else { (0.414, 5.0, 0.28..=0.47) };
    // Un paseo apuntado a mano puede no tener bien el tiempo.
    if (1.0..20.0).contains(&speed) { (usual + 0.05 * (speed - at)).clamp(*range.start(), *range.end()) } else { usual }
}

/// Pasos aproximados, por los kilómetros, la altura y la velocidad: no hay podómetro.
pub fn steps<'a>(all: impl IntoIterator<Item = &'a Activity>, height_cm: f64) -> i64 {
    let of = |a: &Activity| a.meters.unwrap_or(0.0) * 100.0 / (height_cm * stride(a));
    all.into_iter().filter(|a| walk::is_walk(a)).map(of).sum::<f64>().round() as i64
}

pub fn common(kind: &str) -> &str {
    match kind {
        "sentadilla" | "sentarse" | "pared" => "squat",
        "paso_atras" => "lunge",
        "plancha_rodillas" | "plancha_alta" => "plank",
        "puente_una" => "bridge",
        "flexion" | "flexion_rodillas" | "flexion_mesa" | "flexion_pared" => "pushup",
        "plancha" => "plank",
        "zancada" => "lunge",
        "puente" => "bridge",
        "abdominal" => "crunch",
        k => k,
    }
}

fn name_of(kind: &str) -> String {
    match kind {
        "walk" => "Caminar".into(),
        "run" => "Correr".into(),
        "bike" => "Bicicleta".into(),
        k => train::exercise(k).map_or_else(|| k.to_string(), |e| e.name.clone()),
    }
}

/// Nombre de los ejercicios comunes, cuando el otro programa no manda el suyo.
fn common_name(kind: &str) -> &str {
    match kind {
        "walk" => "Caminar",
        "run" => "Correr",
        "bike" => "Bicicleta",
        "squat" => "Sentadillas",
        "pushup" => "Flexiones",
        "plank" => "Plancha",
        "lunge" => "Zancadas",
        "bridge" => "Puente de glúteos",
        "crunch" => "Abdominales",
        "row" => "Remo",
        _ => "",
    }
}

/// El nombre que le da su programa; si está en otro idioma y el ejercicio es de los comunes, el nuestro.
fn exercise_name(x: &Value, spanish: bool) -> String {
    let (own, ours) = (text(&x["name"], 60), common_name(x["kind"].as_str().unwrap_or("")));
    match (own.trim().is_empty(), ours) {
        (true, "") => "Otro ejercicio".into(),
        (false, "") => own,
        (empty, _) if empty || !spanish => ours.into(),
        _ => own,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Week {
    pub from: String,
    pub km: f64,
    pub steps: i64,
    pub minutes: i64,
    pub sessions: i64,
}

/// Las 12 últimas semanas, de la más nueva a la más vieja, desde que hay algo apuntado.
pub fn weeks(all: &[Activity], height_cm: f64, today: NaiveDate) -> Vec<Week> {
    let Some(first) = all.first().map(|a| menu::monday(walk::day(a.ts))) else { return vec![] };
    (0..12).map(|w| menu::monday(today) - Days::new(w * 7)).take_while(|from| *from >= first).map(|from| {
        let of: Vec<_> = all.iter().filter(|a| menu::monday(walk::day(a.ts)) == from).collect();
        let km: f64 = of.iter().filter(|a| walk::is_walk(a)).map(|a| a.meters.unwrap_or(0.0) / 1000.0).sum();
        Week { from: from.to_string(), km: (km * 100.0).round() / 100.0, steps: steps(of.iter().copied(), height_cm), minutes: of.iter().map(|a| a.seconds).sum::<i64>() / 60, sessions: of.len() as i64 }
    }).collect()
}

/// Un día de paseos: lo que va en `days` de la tarjeta.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Day {
    pub date: String,
    pub km: f64,
    pub steps: i64,
    /// Todo lo apuntado ese día, como en las semanas.
    pub minutes: i64,
    /// De todo eso, lo corrido. Si no se ha corrido, no va (lo pidió Weight Tracker, mensaje 76; el usuario dijo que sí).
    #[serde(rename = "runKm", skip_serializing_if = "Option::is_none")]
    pub run_km: Option<f64>,
    #[serde(rename = "runSteps", skip_serializing_if = "Option::is_none")]
    pub run_steps: Option<i64>,
}

/// Los `n` últimos días, el más antiguo primero, también los que no hay paseos.
pub fn last_days(all: &[Activity], height_cm: f64, today: NaiveDate, n: u64) -> Vec<Day> {
    (0..n).rev().map(|d| today - Days::new(d)).map(|d| {
        let of = |run: bool| all.iter().filter(move |a| walk::is_walk(a) && walk::day(a.ts) == d && (!run || a.kind == "run"));
        let km = |run| (of(run).map(|a| a.meters.unwrap_or(0.0)).sum::<f64>() / 10.0).round() / 100.0;
        let ran = Some(km(true)).filter(|v| *v > 0.0);
        let minutes = all.iter().filter(|a| walk::day(a.ts) == d).map(|a| a.seconds).sum::<i64>() / 60;
        Day { date: d.to_string(), km: km(false), steps: steps(of(false), height_cm), minutes, run_km: ran, run_steps: ran.map(|_| steps(of(true), height_cm)) }
    }).collect()
}

/// Los logros de Weight Tracker: su título en español y el nuestro que es lo mismo, si lo hay.
static THEIRS: LazyLock<BTreeMap<String, (String, Option<String>)>> = LazyLock::new(|| serde_json::from_str(include_str!("logros-wt.json")).expect("logros-wt.json no es válido"));

/// Cómo se llama un logro nuestro en la tarjeta: con el identificador de Weight Tracker si es uno de los suyos, para que
/// su tabla los empareje. Alguno nuestro vale por dos suyos.
fn card_ids(ours: &str) -> Vec<String> {
    let same: Vec<_> = THEIRS.iter().filter(|(_, (_, o))| o.as_deref() == Some(ours)).map(|(id, _)| id.clone()).collect();
    match ours.strip_prefix("ruta-") {
        _ if !same.is_empty() => same,
        Some(r) => vec![format!("route-{r}")],
        None => vec![ours.into()],
    }
}

/// Un logro suyo, como en mi pantalla de logros: conseguido (`theirs`) o por conseguir (`now` de `target`, de su
/// `goalsProgress`). `mine`: el día que lo conseguí yo, si es también mío.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Theirs {
    pub id: String,
    pub group: String,
    pub title: String,
    pub icon: String,
    pub theirs: Option<String>,
    pub mine: Option<String>,
    pub now: f64,
    pub target: f64,
    pub unit: String,
    /// Qué hay que hacer: el mío si es el mismo; si no, lo que manda su programa (`desc`).
    pub desc: String,
}

/// Grupo de los suyos que no tienen otro igual en K-Fitness.
pub const FROM_WT: &str = "De Weight Tracker";

fn day_of(v: &Value) -> Option<String> {
    v.as_str().and_then(|d| d.parse::<NaiveDate>().ok()).map(|d| d.to_string())
}

/// Sus logros, en mis grupos y en el orden de los míos (los que no tengo, al final): primero los conseguidos
/// (`achievements`) y luego el siguiente escalón de cada serie con lo que lleva (`goalsProgress`, mensaje 54).
fn compare(theirs: &Value, progress: &Value, goals: &[progress::Goal]) -> Vec<Theirs> {
    let mut out: Vec<Theirs> = vec![];
    let mut used = BTreeSet::new();
    let ours = |id: &str| {
        let known = THEIRS.get(id);
        // Sus rutas son las nuestras, con otro principio.
        let same = known.and_then(|k| k.1.clone()).or_else(|| id.strip_prefix("route-").map(|r| format!("ruta-{r}"))).unwrap_or_else(|| id.to_string());
        (known, goals.iter().find(|g| g.id == same), same)
    };
    for (a, got) in list(theirs, 200).map(|a| (a, true)).chain(list(progress, 200).map(|a| (a, false))) {
        let id = text(&a["id"], 60);
        let (known, goal, same) = ours(&id);
        if !used.insert(if goal.is_some() { same } else { id.clone() }) {
            continue;
        }
        let mine = goal.and_then(|g| g.date.clone());
        let (title, icon) = match goal {
            // Que su logro no me destripe un secreto mío.
            Some(g) if g.is_secret() && mine.is_none() => ("Un secreto que tú aún no tienes".into(), "❓".into()),
            Some(g) => (g.title.clone(), g.icon.into()),
            None => (known.map_or_else(|| text(&a["title"], 80), |k| k.0.clone()), emoji(a["icon"].as_str().unwrap_or("")).unwrap_or("🏅").into()),
        };
        let group = goal.map_or(FROM_WT, |g| g.group).to_string();
        let (now, target, unit) = if got {
            (1.0, 1.0, String::new())
        } else {
            let (now, target) = (number(&a["value"], 1e7), number(&a["goal"], 1e7));
            if target <= 0.0 || now >= target {
                continue;
            }
            // Su unidad si la manda; si no, la mía cuando la meta es la misma.
            let unit = Some(text(&a["unit"], 12)).filter(|u| !u.is_empty())
                .or_else(|| goal.filter(|g| (g.target - target).abs() < 0.01).map(|g| g.unit.to_string())).unwrap_or_default();
            (now, target, unit)
        };
        let desc = match goal {
            Some(g) if g.is_secret() && mine.is_none() => "Un logro secreto que tú aún no tienes.".into(),
            Some(g) if !g.desc.is_empty() => g.desc.clone(),
            _ => text(&a["desc"], 300),
        };
        out.push(Theirs { id, group, title, icon, theirs: if got { day_of(&a["date"]) } else { None }, mine, now, target, unit, desc });
    }
    let place = |t: &Theirs| goals.iter().position(|g| g.group == t.group).unwrap_or(usize::MAX);
    out.sort_by_key(|t| place(t));
    out
}

/// Sus logros conseguidos en `[from, to)`, con el título en español: para el resumen de los lunes.
pub fn their_goals_between(card: &Value, goals: &[progress::Goal], from: NaiveDate, to: NaiveDate) -> Vec<Value> {
    let (a, b) = (from.to_string(), to.to_string());
    compare(&card["share"]["achievements"], &Value::Null, goals).into_iter()
        .filter(|t| t.theirs.as_ref().is_some_and(|d| *d >= a && *d < b))
        .map(|t| json!({ "icon": t.icon, "title": t.title })).collect()
}

/// Su rutina con mis ejercicios, para copiarla. Los que no tengo se quedan fuera.
fn to_copy(r: &Value) -> Vec<train::Item> {
    list(&r["items"], 30).filter_map(|x| {
        let name = text(&x["name"], 60).to_lowercase();
        let id = train::exercises().iter().find(|e| e.name.to_lowercase() == name).map(|e| e.id.as_str()).or(match x["kind"].as_str()? {
            "squat" => Some("sentadilla"),
            "pushup" => Some("flexion"),
            "plank" => Some("plancha"),
            "lunge" => Some("zancada"),
            "bridge" => Some("puente"),
            "crunch" => Some("abdominal"),
            _ => None,
        })?;
        let timed = train::exercise(id)?.unit != "reps";
        let amount = number(&x[if timed { "seconds" } else { "reps" }], 600.0) as i32;
        serde_json::from_value(json!({ "exercise": id, "sets": (number(&x["sets"], 10.0) as i32).max(1), "amount": Some(amount).filter(|n| *n > 0).unwrap_or(if timed { 20 } else { 10 }), "rest": 60 })).ok()
    }).collect()
}

/// Lo que me falta, para la tarjeta (`goalsProgress`, mensaje 54): el siguiente escalón de cada serie con lo que llevo,
/// del más cerca al más lejos. También peso, cuerpo y secretos (su decisión, 2026-12-18).
fn next_goals(goals: &[progress::Goal]) -> Vec<Value> {
    let ladder = |id: &str| id.rsplit_once('-').filter(|(_, n)| n.parse::<f64>().is_ok()).map_or(id.to_string(), |(k, _)| k.to_string());
    let mut next: BTreeMap<String, &progress::Goal> = BTreeMap::new();
    for g in goals.iter().filter(|g| g.date.is_none() && g.target > 0.0 && g.now < g.target) {
        let e = next.entry(ladder(&g.id)).or_insert(g);
        if g.target < e.target {
            *e = g;
        }
    }
    let mut list: Vec<&progress::Goal> = next.into_values().collect();
    list.sort_by(|a, b| (b.now / b.target).total_cmp(&(a.now / a.target)));
    list.iter().take(200).map(|g| {
        let mut x = json!({ "id": card_ids(&g.id)[0], "kf": g.id, "title": g.title, "icon": g.icon, "value": (g.now * 100.0).round() / 100.0, "goal": g.target, "desc": g.desc });
        if !g.unit.is_empty() {
            x["unit"] = json!(g.unit);
        }
        x
    }).collect()
}

/// Todo lo que comparte una persona, al lado de lo mío.
/// `start`: desde qué día cuenta (el último «empezar de cero»); lo de antes no sale.
pub fn detail(card: &Value, mine: &[Week], my_days: &[Day], their_days: &BTreeMap<String, Vec<f64>>, goals: &[progress::Goal], start: Option<NaiveDate>, today: NaiveDate) -> Value {
    let s = &card["share"];
    let start = start.map_or(String::new(), |d| d.to_string());
    let my_days: Vec<&Day> = my_days.iter().filter(|d| d.date >= start).collect();
    let mut theirs: BTreeMap<String, Week> = list(&s["stats"]["weeks"], 12).filter_map(|w| {
        let from = day_of(&w["from"]).filter(|f| *f >= start)?;
        Some((from.clone(), Week { from, km: number(&w["km"], 2000.0), steps: number(&w["steps"], 2e6) as i64, minutes: number(&w["minutes"], 10080.0) as i64, sessions: number(&w["sessions"], 500.0) as i64 }))
    }).collect();
    // La semana en que se empezó, a medias: lo suyo, de sus días guardados desde ese día.
    if let Ok(d) = start.parse::<NaiveDate>() {
        let from = menu::monday(d).to_string();
        if from < start {
            let of: Vec<&Vec<f64>> = their_days.iter().filter(|(k, v)| **k >= start && menu::monday(k.parse().unwrap_or(d)).to_string() == from && v.len() >= 2).map(|(_, v)| v).collect();
            if !of.is_empty() {
                let sum = |i: usize| of.iter().map(|v| v.get(i).copied().unwrap_or(0.0)).sum::<f64>();
                theirs.insert(from.clone(), Week { from, km: (sum(0) * 100.0).round() / 100.0, steps: sum(1) as i64, minutes: sum(2) as i64, sessions: 0 });
            }
        }
    }
    let first_week = start.parse::<NaiveDate>().map_or(String::new(), |d| menu::monday(d).to_string());
    // De la más vieja a la más nueva, empezando por la primera en que alguno tiene algo.
    let mut weeks: Vec<Value> = (0..12).map(|w| (menu::monday(today) - Days::new(w * 7)).to_string())
        .take_while(|from| *from >= first_week)
        .map(|from| {
            // Los días de esa semana que ya han llegado: los míos siempre; los suyos, los que se han guardado (`days`).
            let days: Vec<Value> = my_days.iter().filter(|d| menu::monday(d.date.parse().unwrap_or(today)).to_string() == from).map(|d| {
                let theirs = their_days.get(&d.date).filter(|v| v.len() >= 2).map(|v| json!({ "km": v[0], "steps": v[1] as i64, "minutes": v.get(2).map(|m| *m as i64) }));
                json!({ "date": d.date, "mine": { "km": d.km, "steps": d.steps, "minutes": d.minutes }, "theirs": theirs })
            }).collect();
            json!({ "mine": mine.iter().find(|w| w.from == from), "theirs": theirs.get(&from), "from": from, "days": days })
        }).collect();
    let empty = |w: &Value| w.is_null() || (w["km"] == 0.0 && w["steps"] == 0 && w["minutes"] == 0);
    while weeks.last().is_some_and(|w| empty(&w["mine"]) && empty(&w["theirs"])) {
        weeks.pop();
    }
    weeks.reverse();
    let goals_list = compare(&s["achievements"], &s["goalsProgress"], goals);
    let h = &s["health"];
    json!({
        "weeks": weeks, "stats": s["stats"].is_object(),
        "goals": { "shared": s["achievements"].is_array() || s["goalsProgress"].is_array(), "list": goals_list },
        "weight": days(&h["weight"]).into_iter().filter(|(_, v)| v.first().is_some_and(|k| *k >= 20.0)).map(|(d, v)| json!([d.to_string(), v[0]])).collect::<Vec<_>>(),
        "pressure": days(&h["pressure"]).into_iter().filter(|(_, v)| v.len() >= 2 && v[0] >= 40.0 && v[1] >= 20.0).map(|(d, v)| json!([d.to_string(), v[0], v[1]])).collect::<Vec<_>>(),
        "waist": waists(h).into_iter().map(|(d, cm)| json!([d.to_string(), cm])).collect::<Vec<_>>(),
        "copies": list(&s["routines"], 20).map(to_copy).collect::<Vec<_>>(),
    })
}

pub fn card(db: &Connection, user: i64, height_cm: f64, share: &Share, what: &Sharing, state: &State) -> Result<Value> {
    let all = walk::all(db, user)?;
    let today = crate::walk::today();
    let monday = menu::monday(today);
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let km = walk::progress(&all);
    let r = walk::current(db, user);
    let me = mine(&all, height_cm, state, today);
    let goals = progress::goals(db, user, &all, today)?;
    let got = progress::public(&goals);
    let mut c = json!({
        "app": APP, "v": 1, "id": state.member, "name": share.name.trim(), "icon": share.avatar(), "lang": "es", "updated": iso(Utc::now()),
        "route": { "id": r.id, "name": r.wt, "end": r.end, "km": round(km.get(r.id.as_str()).copied().unwrap_or(0.0)), "len": r.len(), "custom": r.custom, "stops": r.stops },
        "routes": km.iter().map(|(k, v)| (k.to_string(), json!(round(*v)))).collect::<Map<_, _>>(),
        "totalKm": round(km.values().sum()),
        "todayDate": today.to_string(), "todaySteps": steps(all.iter().filter(|a| walk::day(a.ts) >= today), height_cm), "stepGoal": 0, "weekSteps": me.week_steps,
        "week": monday.to_string(), "lastWeek": (monday - Days::new(7)).to_string(), "lastWeekSteps": me.last_week_steps, "weekKm": me.week_km, "lastWeekKm": me.last_week_km, "famKm": me.fam_km, "famFrom": "lanjaron",
        "activeDays": active_days(&all, today).iter().map(|d| d.to_string()).collect::<Vec<_>>(),
        // Los últimos 14 días con paseos, el más antiguo primero (acordado con Weight Tracker, mensaje 48; el usuario dijo que sí el 2026-12-17).
        "days": last_days(&all, height_cm, today, 14).into_iter().filter(|d| d.km > 0.0 || d.minutes > 0).collect::<Vec<_>>(),
        "badges": got.len(), "lastBadge": got.last().map(|a| json!({ "icon": a.icon, "title": a.title, "date": a.date })),
        "cheers": state.sent,
    });
    if let Some(p) = share.photo() {
        c["photo"] = json!(p);
    }
    // Dónde vivo, para los caminos de dos (propuesto a Weight Tracker el 2026-12-18).
    if share.home.valid() {
        c["home"] = share.home.for_card();
    }
    // El largo de cada camino lo pone el de `id` menor, para que los dos veamos el mismo (Weight Tracker, mensaje 59).
    let pairs: Vec<Value> = state.roads.iter().filter(|(id, _)| state.member.as_str() < id.as_str()).map(|(id, r)| json!({ "with": id, "km": r.km })).collect();
    if !pairs.is_empty() {
        c["pairs"] = pairs.into();
    }
    let made = made::for_card(db);
    if !made.is_empty() {
        c["myRoutes"] = made.into();
    }
    let mut extra = Map::new();
    if what.exercise {
        let done = |a: &Activity| {
            let mut x = json!({ "kind": common(&a.kind), "name": name_of(&a.kind), "minutes": (a.seconds + 30) / 60, "km": a.meters.map(|m| round(m / 1000.0)) });
            if !a.sets.is_empty() {
                // Repeticiones de cada serie, o lo que se ha aguantado.
                let timed = train::exercise(&a.kind).is_some_and(|e| e.unit != "reps");
                x[if timed { "seconds" } else { "sets" }] = json!(a.sets);
            }
            x
        };
        extra.insert("exercise".into(), all.iter().filter(|a| walk::day(a.ts) == today).map(done).collect());
    }
    if what.routines {
        let item = |i: &train::Item| {
            let e = train::exercise(&i.exercise)?;
            let unit = if e.unit == "reps" { "reps" } else { "seconds" };
            Some(json!({ "kind": common(&i.exercise), "name": e.name, "sets": i.sets, unit: i.amount }))
        };
        let list: Vec<_> = train::sessions(db, user)?.iter().map(|s| json!({ "name": s.name, "items": s.items.iter().filter_map(item).collect::<Vec<_>>() })).collect();
        extra.insert("routines".into(), list.into());
    }
    if what.food {
        extra.insert("food".into(), menu::chosen(db, user, today)?.iter().map(|(meal, r)| {
            let (kcal, protein) = menu::nutrition(r);
            json!({ "meal": meal, "name": r.nombre, "kcal": kcal.round(), "protein": protein.round(), "tags": menu::tags(r) })
        }).collect());
    }
    if what.stats {
        let weeks = weeks(&all, height_cm, today);
        extra.insert("stats".into(), json!({ "weeks": weeks }));
    }
    if what.achievements {
        extra.insert("achievements".into(), got.iter().rev().flat_map(|a| card_ids(&a.id).into_iter().map(move |id| json!({ "id": id, "kf": a.id, "title": a.title, "icon": a.icon, "date": a.date, "desc": a.desc }))).take(200).collect());
        extra.insert("goalsProgress".into(), next_goals(&goals).into());
    }
    // Los 90 últimos días, sin cifrar: así lo decidieron los dos.
    let since = today - Days::new(89);
    let mut body = Map::new();
    if what.weight {
        // Uno por día: el último.
        let days: BTreeMap<NaiveDate, f64> = db::measurements(db)?.iter().filter(|m| m.user_id == Some(user)).map(|m| (walk::day(m.timestamp), m.weight)).filter(|(d, _)| *d >= since).collect();
        body.insert("weight".into(), days.iter().map(|(d, kg)| json!([d.to_string(), (kg * 10.0).round() / 10.0])).collect());
    }
    if what.pressure {
        let list = pressure::sessions(&pressure::all(db, user)?);
        body.insert("pressure".into(), list.iter().filter(|s| walk::day(s.ts) >= since).map(|s| {
            let day = walk::day(s.ts).to_string();
            s.pulse.map_or_else(|| json!([day, s.systolic, s.diastolic]), |p| json!([day, s.systolic, s.diastolic, p]))
        }).collect());
    }
    if what.waist {
        let days: BTreeMap<NaiveDate, f64> = waist::all(db, user)?.iter().map(|w| (walk::day(w.ts), w.cm)).filter(|(d, _)| *d >= since).collect();
        body.insert("waist".into(), days.iter().map(|(d, cm)| json!([d.to_string(), (cm * 10.0).round() / 10.0])).collect());
    }
    if !body.is_empty() {
        extra.insert("health".into(), body.into());
    }
    if !extra.is_empty() {
        extra.insert("v".into(), json!(1));
        extra.insert("date".into(), json!(today.to_string()));
        c["share"] = extra.into();
    }
    Ok(c)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Done {
    pub name: String,
    pub detail: String,
}

/// Otra persona de la familia, ya comprobada.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// Su foto, si manda una (campo `photo`).
    pub photo: Option<String>,
    pub updated: String,
    pub route: String,
    pub route_name: String,
    pub km: f64,
    pub len: f64,
    pub stops: Vec<(String, f64)>,
    /// Kilómetros en cada ruta, para verlo en la mía aunque ahora vaya por otra.
    pub routes: BTreeMap<String, f64>,
    pub total_km: f64,
    /// Solo si son de hoy.
    pub today_steps: i64,
    /// Para el duelo. Nada si su tarjeta no dice de qué semana son.
    pub week_steps: Option<i64>,
    pub last_week_steps: Option<i64>,
    pub week_km: Option<f64>,
    pub last_week_km: Option<f64>,
    /// Lo que pone en el camino de la familia.
    pub fam_km: f64,
    /// Sus días con ejercicio de las dos últimas semanas.
    #[serde(rename = "activeDays")]
    pub active: BTreeSet<NaiveDate>,
    /// Por qué punta del camino empezó.
    pub from_lanjaron: bool,
    pub badges: i64,
    pub last_badge: Option<String>,
    pub exercise: Vec<Done>,
    pub routines: Vec<Done>,
    pub food: Vec<Done>,
    pub week: Option<String>,
    pub achievements: Vec<Done>,
    /// Peso y tensión, si los comparte. Solo se enseñan.
    pub health: Vec<Done>,
    /// En qué grupos míos está (sus id). Puede estar en varios: es la misma persona si tiene el mismo id.
    pub groups: Vec<String>,
}

pub(crate) fn text(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(max).collect()
}

fn number(v: &Value, max: f64) -> f64 {
    v.as_f64().filter(|n| n.is_finite()).unwrap_or(0.0).clamp(0.0, max)
}

pub(crate) fn list(v: &Value, max: usize) -> impl DoubleEndedIterator<Item = &Value> {
    v.as_array().map(Vec::as_slice).unwrap_or_default().iter().take(max)
}

fn comma(n: f64) -> String {
    format!("{n:.1}").replace('.', ",")
}

/// Medidas con su día, en orden: `[["2027-01-10", 80.1]]`.
fn days(v: &Value) -> Vec<(NaiveDate, Vec<f64>)> {
    let mut l: Vec<_> = list(v, 400).filter_map(|x| Some((x[0].as_str()?.parse().ok()?, x.as_array()?.iter().skip(1).take(3).map(|n| number(n, 500.0)).collect()))).collect();
    l.sort_by_key(|x: &(NaiveDate, Vec<f64>)| x.0);
    l
}

/// Cinturas que tienen sentido, en cm.
fn waists(h: &Value) -> Vec<(NaiveDate, f64)> {
    days(&h["waist"]).into_iter().filter_map(|(d, v)| v.first().filter(|cm| (40.0..=200.0).contains(*cm)).map(|cm| (d, *cm))).collect()
}

/// Lo último que ha compartido de peso, tensión y cintura, y cuánto ha cambiado el peso en un mes.
fn health(h: &Value) -> Vec<Done> {
    let on = |d: NaiveDate| d.format("%d/%m/%Y").to_string();
    let mut out = Vec::new();
    let weight: Vec<_> = days(&h["weight"]).into_iter().filter(|(_, v)| v.first().is_some_and(|k| *k >= 20.0)).collect();
    if let Some((day, v)) = weight.last() {
        let before = weight.iter().find(|(d, _)| *d >= *day - Days::new(30) && d != day);
        let change = before.map_or_else(String::new, |(d, b)| format!(", {}{} kg desde el {}", if v[0] > b[0] { "+" } else { "" }, comma(v[0] - b[0]), on(*d)));
        out.push(Done { name: "Peso".into(), detail: format!("{} kg el {}{change}", comma(v[0]), on(*day)) });
    }
    if let Some((day, v)) = days(&h["pressure"]).iter().rfind(|(_, v)| v.len() >= 2 && v[0] >= 40.0 && v[1] >= 20.0) {
        out.push(Done { name: "Tensión".into(), detail: format!("{:.0}/{:.0} el {}", v[0], v[1], on(*day)) });
    }
    if let Some((day, cm)) = waists(h).last() {
        out.push(Done { name: "Cintura".into(), detail: format!("{} cm el {}", comma(*cm), on(*day)) });
    }
    out
}

pub fn friend(c: &Value) -> Option<Friend> {
    let id = c["id"].as_str().filter(|i| (8..=32).contains(&i.len()) && i.bytes().all(|b| b.is_ascii_hexdigit()))?;
    if c["app"] != APP {
        return None;
    }
    let monday = menu::monday(crate::walk::today());
    let week_of = |day: NaiveDate| {
        let day = day.to_string();
        [("week", "weekSteps"), ("lastWeek", "lastWeekSteps")].iter().find(|(w, _)| c[*w] == day.as_str()).map(|(_, n)| number(&c[*n], 2e6) as i64)
    };
    // Sin kilómetros (una versión antigua), sus pasos a 0,75 m: así lo hace también Weight Tracker.
    let km_of = |day: NaiveDate| {
        let day = day.to_string();
        let key = [("week", "weekKm"), ("lastWeek", "lastWeekKm")].into_iter().find(|(w, _)| c[*w] == day.as_str())?.1;
        c[key].as_f64().map_or_else(|| week_of(day.parse().ok()?).map(|s| s as f64 * 0.00075), |k| Some(k.clamp(0.0, 2000.0)))
    };
    let today = crate::walk::today().to_string();
    let s = &c["share"];
    let spanish = c["lang"] != "en";
    // Lo del día solo vale si es de hoy.
    let fresh = if s["date"] == today.as_str() { s } else { &Value::Null };
    let amount = |x: &Value| {
        for (key, max, unit) in [("sets", 999.0, "repeticiones"), ("seconds", 9999.0, "segundos")] {
            let v: Vec<_> = list(&x[key], 10).map(|n| number(n, max).round().to_string()).collect();
            if !v.is_empty() {
                return format!("{} {unit}", v.join(", "));
            }
        }
        let (km, m, min) = (number(&x["km"], 999.0), number(&x["meters"], 1e6), number(&x["minutes"], 1440.0));
        let far = if km > 0.0 { Some(format!("{} km", comma(km))) } else { (m > 0.0).then(|| format!("{m:.0} m")) };
        far.into_iter().chain((min > 0.0).then(|| format!("{min:.0} min"))).collect::<Vec<_>>().join(", ")
    };
    let plan = |x: &Value| {
        let (reps, secs) = (number(&x["reps"], 999.0), number(&x["seconds"], 9999.0));
        format!("{} {} × {}", exercise_name(x, spanish), number(&x["sets"], 99.0), if secs > 0.0 { format!("{secs} s") } else { reps.to_string() })
    };
    let r = &c["route"];
    let route = text(&r["id"], 40);
    Some(Friend {
        groups: vec![],
        id: id.to_lowercase(),
        name: Some(text(&c["name"], 40)).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Sin nombre".into()),
        icon: emoji(c["icon"].as_str().unwrap_or("")).unwrap_or("🚶").into(),
        photo: photo(c["photo"].as_str().unwrap_or("")).map(str::to_string),
        updated: DateTime::parse_from_rfc3339(c["updated"].as_str().unwrap_or("")).map(|d| iso(d.to_utc())).unwrap_or_default(),
        route_name: walk::route(&route).map_or_else(|| text(&r["name"], 80), |x| x.name.clone()),
        km: number(&r["km"], 1e5),
        len: number(&r["len"], 1e5),
        stops: list(&r["stops"], 30).map(|x| (text(&x[0], 60), number(&x[1], 1e5))).collect(),
        route,
        routes: c["routes"].as_object().map(|m| m.iter().take(200).map(|(k, v)| (k.chars().take(40).collect(), number(v, 1e5))).collect()).unwrap_or_default(),
        total_km: number(&c["totalKm"], 1e7),
        today_steps: if c["todayDate"] == today.as_str() { number(&c["todaySteps"], 2e5) as i64 } else { 0 },
        week_steps: week_of(monday),
        last_week_steps: week_of(monday - Days::new(7)),
        week_km: km_of(monday),
        last_week_km: km_of(monday - Days::new(7)),
        fam_km: number(&c["famKm"], 1e5),
        active: list(&c["activeDays"], 31).filter_map(|d| d.as_str()?.parse().ok()).collect(),
        // Si no lo dice, por el idioma: así lo hace también Weight Tracker.
        from_lanjaron: c["famFrom"].as_str().map_or(c["lang"] == "es", |f| f == "lanjaron"),
        badges: number(&c["badges"], 1e4) as i64,
        last_badge: Some(text(&c["lastBadge"]["title"], 80)).filter(|t| !t.is_empty()),
        exercise: list(&fresh["exercise"], 30).map(|x| Done { name: exercise_name(x, spanish), detail: amount(x) }).collect(),
        routines: list(&s["routines"], 20).map(|x| Done { name: text(&x["name"], 60), detail: list(&x["items"], 30).map(plan).collect::<Vec<_>>().join(" · ") }).collect(),
        food: list(&fresh["food"], 10).map(|x| Done { name: text(&x["name"], 80), detail: match number(&x["kcal"], 9999.0) { 0.0 => String::new(), k => format!("{k:.0} kcal") } }).collect(),
        week: Some(&s["stats"]["weeks"][0]).filter(|w| w.is_object() && w["from"] == menu::monday(crate::walk::today()).to_string().as_str())
            .map(|w| format!("{} km y {:.0} minutos esta semana", comma(number(&w["km"], 9999.0)), number(&w["minutes"], 10080.0))),
        achievements: list(&s["achievements"], 8).map(|x| Done { name: text(&x["title"], 80), detail: text(&x["date"], 10) }).collect(),
        health: health(&s["health"]),
    })
}

/// Cómo se ha andado una ruta entre todos: los días en que alguien avanzó y, de cada uno, los km que llevaba al acabarlos.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Past {
    pub days: Vec<String>,
    /// Lo mío, con «yo»; lo de los demás, con su id.
    pub km: BTreeMap<String, Vec<f64>>,
}

/// Lo mío sale de mis paseos. Los demás mandan los km de cada día sin decir en qué ruta: se cuentan hacia atrás desde el último,
/// primero los de la ruta por la que van. Lo que es de antes de sus días guardados se reparte por los días de antes.
pub fn past(all: &[Activity], state: &State, friends: &[Friend], route: &str) -> Past {
    let mut each: BTreeMap<String, (f64, BTreeMap<String, f64>)> = BTreeMap::new();
    let mut mine = BTreeMap::new();
    for a in all.iter().filter(|a| walk::is_walk(a) && a.route.as_deref() == Some(route) && a.route_meters() > 0.0) {
        *mine.entry(walk::day(a.ts).to_string()).or_default() += a.route_meters() / 1000.0;
    }
    each.insert("yo".into(), (walk::progress(all).get(route).copied().unwrap_or(0.0), mine));
    for f in friends {
        let here = f.route == route;
        let total = if here { f.km } else { f.routes.get(route).copied().unwrap_or(0.0) };
        let (mut skip, mut left, mut days) = (if here { 0.0 } else { f.km }, total, BTreeMap::new());
        for (day, v) in state.days_of(&f.id).into_iter().rev() {
            let km = v.first().copied().unwrap_or(0.0);
            let other = km.min(skip);
            skip -= other;
            let km = (km - other).min(left);
            left -= km;
            if km > 0.0 {
                days.insert(day, km);
            }
        }
        each.insert(f.id.clone(), (total, days));
    }
    each.retain(|_, (total, _)| *total > 0.0);
    let days: Vec<String> = each.values().flat_map(|(_, d)| d.keys().cloned()).collect::<BTreeSet<_>>().into_iter().collect();
    let km = each.into_iter().map(|(id, (total, own))| {
        let first = days.iter().position(|d| own.contains_key(d)).map_or(days.len(), |i| i + 1);
        let before = (total - own.values().sum::<f64>()).max(0.0);
        let mut sum = 0.0;
        let km = days.iter().enumerate().map(|(i, d)| {
            sum += own.get(d).copied().unwrap_or(0.0) + if i < first { before / first as f64 } else { 0.0 };
            sum.min(total)
        });
        (id, km.collect())
    });
    Past { km: km.collect(), days }
}

/// Lo que llega del servidor: los demás, y los ánimos nuevos que me han mandado.
pub fn receive(members: &Value, state: &mut State) -> Vec<Friend> {
    let mut out: Vec<Friend> = Vec::new();
    for c in members.as_object().into_iter().flat_map(|m| m.values()).take(50) {
        let Some(mut f) = friend(c).filter(|f| f.id != state.member) else { continue };
        state.trim(&mut f);
        state.keep_days(&f.id, c, crate::walk::today());
        let seen = state.seen.get(&f.id).cloned().unwrap_or_default();
        let new: Vec<String> = list(&c["cheers"], 20).filter(|x| x["to"] == state.member.as_str())
            .filter_map(|x| DateTime::parse_from_rfc3339(x["at"].as_str()?).ok()).map(|d| iso(d.to_utc())).filter(|at| *at > seen).collect();
        if let Some(last) = new.iter().max() {
            state.cheers += new.len() as i64;
            state.seen.insert(f.id.clone(), last.clone());
        }
        out.push(f);
    }
    if state.since.is_empty() && !out.is_empty() {
        state.since = crate::walk::today().to_string();
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};
    use crate::{activity, db};

    fn me() -> State {
        State { member: "0123456789ab".into(), ..State::default() }
    }

    #[test]
    fn how_the_route_was_walked() {
        let at = |d: u32| Local.with_ymd_and_hms(2026, 12, d, 12, 0, 0).unwrap().timestamp();
        let walk = |d: u32, km: f64, route: &str| Activity { kind: "walk".into(), ts: at(d), seconds: 600, meters: Some(km * 1000.0), incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: Some(route.into()), played: 0.0 };
        let all = [walk(21, 4.0, "alpujarra"), walk(21, 2.0, "alpujarra"), walk(22, 9.0, "caminito"), walk(24, 1.0, "alpujarra")];
        let person = |id: &str, route: &str, km: f64, routes: &[(&str, f64)]| Friend {
            routes: routes.iter().map(|(r, k)| (r.to_string(), *k)).collect(),
            ..friend(&serde_json::json!({ "app": APP, "id": id, "route": { "id": route, "km": km } })).unwrap()
        };
        let mut s = me();
        let days = |l: &[(u32, f64)]| l.iter().map(|(d, km)| (format!("2026-12-{d}"), vec![*km, 0.0])).collect::<BTreeMap<_, _>>();
        // Sus últimos 7 km son de esta ruta; los del 20, de otra.
        s.days.insert("aaaaaaaaaaaa".into(), days(&[(20, 4.0), (22, 3.0), (23, 4.0)]));
        // Ahora va por otra: lo último es de allí.
        s.days.insert("bbbbbbbbbbbb".into(), days(&[(21, 5.0), (22, 2.0), (23, 3.0)]));
        // Le faltan días: lo de antes, repartido hasta el primero que se sabe.
        s.days.insert("cccccccccccc".into(), days(&[(22, 1.0)]));
        let l = [person("aaaaaaaaaaaa", "alpujarra", 7.0, &[("alpujarra", 7.0), ("caminito", 4.0)]), person("bbbbbbbbbbbb", "caminito", 3.0, &[("alpujarra", 7.0)]), person("cccccccccccc", "alpujarra", 5.0, &[]), person("dddddddddddd", "caminito", 5.0, &[])];
        let p = past(&all, &s, &l, "alpujarra");
        assert_eq!(p.days, ["2026-12-21", "2026-12-22", "2026-12-23", "2026-12-24"]);
        assert_eq!(p.km["yo"], [6.0, 6.0, 6.0, 7.0]);
        assert_eq!(p.km["aaaaaaaaaaaa"], [0.0, 3.0, 7.0, 7.0]);
        assert_eq!(p.km["bbbbbbbbbbbb"], [5.0, 7.0, 7.0, 7.0]);
        assert_eq!(p.km["cccccccccccc"], [2.0, 5.0, 5.0, 5.0]);
        assert!(!p.km.contains_key("dddddddddddd"), "nunca ha pasado por aquí");
        assert_eq!(past(&[], &me(), &[], "alpujarra"), Past::default());
    }

    #[test]
    fn next_goals_in_the_card() {
        let c = db::test_db();
        let now = Local::now().timestamp();
        activity::add(&c, 1, &Activity { kind: "walk".into(), ts: now, seconds: 1500, meters: Some(2100.0), incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: Some("alpujarra".into()), played: 0.0 }).unwrap();
        let v = card(&c, 1, 175.0, &Share::default(), &Sharing { achievements: true, ..Sharing::default() }, &me()).unwrap();
        let l = v["share"]["goalsProgress"].as_array().unwrap();
        let kf: Vec<&str> = l.iter().map(|g| g["kf"].as_str().unwrap()).collect();
        // Uno por serie: el de 10 km, no los de 50 o 100; y con lo que llevo.
        assert!(kf.contains(&"km-10") && !kf.contains(&"km-50") && !kf.contains(&"km-1"), "{kf:?}");
        let ten = l.iter().find(|g| g["kf"] == "km-10").unwrap();
        assert_eq!((ten["id"].as_str(), ten["value"].as_f64(), ten["goal"].as_f64()), (Some("walked-10"), Some(2.1), Some(10.0)));
        assert!(l.iter().all(|g| g["value"].as_f64() < g["goal"].as_f64()));
        // Sin compartir logros, nada.
        assert!(card(&c, 1, 175.0, &Share::default(), &Sharing::default(), &me()).unwrap().get("share").is_none());
    }

    #[test]
    fn groups() {
        let c = db::test_db();
        // De antes de los grupos: el código pasa a «Familia», con lo que se compartía.
        settings::set_text(&c, "share:1", r#"{"enabled":true,"code":"abcd-efgh-jkmn","name":"Koba","weight":true,"stats":true}"#).unwrap();
        let s = load(&c, 1);
        assert_eq!((s.groups.len(), s.groups[0].name.as_str(), s.groups[0].what.weight, s.groups[0].what.food), (1, "Familia", true, false));
        let mut s2 = s.clone();
        s2.groups.push(Group { name: " Amigos ".into(), code: "zzzz-yyyy-xxxx".into(), what: Sharing::new_group(), ..Group::default() });
        save(&c, 1, &s2).unwrap();
        let s3 = load(&c, 1);
        assert_eq!((s3.groups.len(), s3.groups[1].name.as_str(), s3.groups[1].what.weight, s3.groups[1].what.achievements, s3.code.as_str()), (2, "Amigos", false, true, ""));
        assert!(s3.groups[1].id.starts_with('g'));
        // Sin grupos, el código viejo no vuelve.
        save(&c, 1, &Share { groups: vec![], ..s3.clone() }).unwrap();
        assert!(load(&c, 1).groups.is_empty());
        // Códigos repetidos o grupos sin nombre, no.
        let dup = Share { groups: vec![s3.groups[0].clone(), Group { id: String::new(), ..s3.groups[0].clone() }], ..s3.clone() };
        assert!(save(&c, 1, &dup).is_err());
        assert!(save(&c, 1, &Share { groups: vec![Group { name: " ".into(), ..s3.groups[0].clone() }], ..s3.clone() }).is_err());
        // Ocultar: la persona o el grupo entero.
        let mut f = friend(&json!({ "app": APP, "id": "0123456789abcdef", "name": "Ana" })).unwrap();
        f.groups = vec![s3.groups[0].id.clone(), s3.groups[1].id.clone()];
        let mut s4 = s3.clone();
        s4.groups[0].hide = vec!["0123456789ABCDEF".into()];
        assert!(s4.shows(&f), "en Amigos sí");
        s4.groups[1].hidden = true;
        assert!(!s4.shows(&f));
        // El camino de Londres a Lanjarón sigue en su grupo aunque haya otros.
        let mut st = State::default();
        assert!(st.join_groups(&s3.groups));
        assert!(!st.join_groups(&[s3.groups[1].clone(), s3.groups[0].clone()]));
        assert_eq!(st.family_group(&s3.groups).unwrap().name, "Familia");
    }

    #[test]
    fn addresses() {
        assert_eq!(address("abcd-efgh-jkmn").unwrap(), format!("https://{SERVER}/v1/abcd-efgh-jkmn"));
        assert_eq!(address(" abcd-efgh-jkmn@otro.net ").unwrap(), "https://otro.net/v1/abcd-efgh-jkmn");
        assert_eq!(address("abcd-efgh-jkmn@localhost:4060").unwrap(), "http://localhost:4060/v1/abcd-efgh-jkmn");
        for bad in ["", "corto", "abcd-efgh-jkmn@", "abcd-efgh-jkmn@malo/../x", "abcd/efgh/jkmn/x", "abcd-efgh-jkmn@a:80"] {
            assert!(address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn running_has_its_own_stride() {
        let now = Local::now().timestamp();
        let a = |kind: &str, m: f64| Activity { kind: kind.into(), ts: now, seconds: (m / if kind == "run" { 8.0 } else { 5.0 } * 3.6) as i64, meters: Some(m), incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: None, played: 0.0 };
        let today = walk::today();
        let d = last_days(&[a("walk", 1449.0), a("run", 1750.0), a("puente", 99.0)], 175.0, today, 2).pop().unwrap();
        assert_eq!((d.km, d.run_km), (3.2, Some(1.75)));
        // El tiempo va en segundos enteros: puede bailar un paso.
        assert!((d.steps - 4000).abs() <= 2 && (d.run_steps.unwrap() - 2000).abs() <= 2, "2000 pasos andando y 2000 corriendo: {} {:?}", d.steps, d.run_steps);
        let v = serde_json::to_value(&d).unwrap();
        assert_eq!((v["runKm"].as_f64(), v["runSteps"].as_i64()), (Some(1.75), d.run_steps));
        let d = last_days(&[a("walk", 1449.0)], 175.0, today, 1).pop().unwrap();
        assert!(serde_json::to_value(&d).unwrap().get("runKm").is_none(), "sin correr, no va");
        // Más deprisa, la zancada es más larga: menos pasos por kilómetro, y corriendo, casi los mismos por minuto.
        let rate = |kind: &str, speed: f64| steps(&[Activity { seconds: 3600, ..a(kind, speed * 1000.0) }], 175.0) as f64 / 60.0;
        assert!(rate("walk", 4.0) / 4.0 > rate("walk", 5.5) / 5.5 && rate("run", 8.0) / 8.0 > rate("run", 11.0) / 11.0);
        assert!((145.0..165.0).contains(&rate("run", 8.0)) && (145.0..170.0).contains(&rate("run", 12.0)), "{} {}", rate("run", 8.0), rate("run", 12.0));
        // Apuntado a mano y sin tiempo: la de siempre.
        assert_eq!(steps(&[Activity { seconds: 0, ..a("walk", 2100.0) }], 175.0), 2899);
    }

    #[test]
    fn only_what_is_on_goes_out() {
        let c = db::test_db();
        let now = Local::now().timestamp();
        let a = |kind: &str, m, sets: Vec<i32>| Activity { kind: kind.into(), ts: now, seconds: 1500, meters: m, incline: None, resistance: None, sets, planned: false, source: "manual".into(), route: Some("alpujarra".into()), played: 0.0 };
        activity::add(&c, 1, &a("walk", Some(2100.0), vec![])).unwrap();
        activity::add(&c, 1, &a("sentadilla", None, vec![12, 10])).unwrap();
        let s = Share { enabled: true, name: "Prueba".into(), ..Share::default() };
        let mut what = Sharing::default();
        let v = card(&c, 1, 175.0, &s, &what, &me()).unwrap();
        assert!(v.get("share").is_none());
        assert_eq!((v["route"]["km"].as_f64(), v["totalKm"].as_f64()), (Some(2.1), Some(2.1)));
        assert_eq!(v["todaySteps"], 2885);
        what.exercise = true;
        what.stats = true;
        let v = card(&c, 1, 175.0, &s, &what, &me()).unwrap();
        assert!(v["share"].get("food").is_none() && v["share"].get("achievements").is_none());
        // Y lo que sale de aquí se entiende al otro lado.
        let f = friend(&v).unwrap();
        assert_eq!(f.exercise, [Done { name: "Caminar".into(), detail: "2,1 km, 25 min".into() }, Done { name: "Sentadillas".into(), detail: "12, 10 repeticiones".into() }]);
        assert_eq!(f.week.as_deref(), Some("2,1 km y 50 minutos esta semana"));
        let text = v.to_string().to_lowercase();
        assert!(!["weight\":", "pressure", "birth", "height"].iter().any(|w| text.contains(w)));
    }

    #[test]
    fn shared_achievements_carry_their_ids() {
        assert_eq!(card_ids("pesadas-1"), ["first-weigh"]);
        assert_eq!(card_ids("ejercicios-1"), ["ex-first", "exn-1"]);
        assert_eq!(card_ids("ruta-alpujarra"), ["route-alpujarra"]);
        assert_eq!(card_ids("solo-nuestro"), ["solo-nuestro"]);
    }

    #[test]
    fn exercise_by_seconds_and_without_name() {
        let today = crate::walk::today().to_string();
        let f = friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa", "share": { "date": today, "exercise": [
            { "kind": "plank", "seconds": [30, 25] }, { "kind": "row", "meters": 500, "minutes": 3 }, { "kind": "crunch", "name": "Crunches", "sets": [15] }, { "kind": "xyz" },
        ] } })).unwrap();
        let got: Vec<_> = f.exercise.iter().map(|d| (d.name.as_str(), d.detail.as_str())).collect();
        assert_eq!(got, [("Plancha", "30, 25 segundos"), ("Remo", "500 m, 3 min"), ("Crunches", "15 repeticiones"), ("Otro ejercicio", "")]);
        let f = friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa", "lang": "en", "share": { "date": today, "exercise": [{ "kind": "squat", "name": "Squats" }, { "kind": "other", "name": "Yoga" }] } })).unwrap();
        assert_eq!(f.exercise.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Sentadillas", "Yoga"]);
        let c = db::test_db();
        for kind in ["plancha", "abdominal"] {
            activity::add(&c, 1, &Activity { kind: kind.into(), ts: Local::now().timestamp(), seconds: 60, meters: None, incline: None, resistance: None, sets: vec![20], planned: false, source: "manual".into(), route: None, played: 0.0 }).unwrap();
        }
        let v = card(&c, 1, 175.0, &Share::default(), &Sharing { exercise: true, ..Sharing::default() }, &me()).unwrap();
        let find = |k: &str| v["share"]["exercise"].as_array().unwrap().iter().find(|x| x["kind"] == k).unwrap().clone();
        assert!(find("plank")["seconds"] == json!([20]) && find("plank").get("sets").is_none());
        assert_eq!(find("crunch")["sets"], json!([20]));
    }

    #[test]
    fn photos() {
        let ok = "data:image/webp;base64,UklGRg+/=";
        assert_eq!(photo(ok), Some(ok));
        for bad in ["", "https://x/y.png", "data:image/svg+xml;base64,PHN2Zz4=", "data:image/webp;base64,<script>", &format!("data:image/webp;base64,{}", "A".repeat(PHOTO_MAX))] {
            assert_eq!(photo(bad), None, "{bad:.40}");
        }
        assert_eq!(friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa", "photo": ok })).unwrap().photo.as_deref(), Some(ok));
        let c = db::test_db();
        let s = Share { photo: ok.into(), photo_on: true, ..Share::default() };
        assert_eq!(card(&c, 1, 175.0, &s, &Sharing::default(), &me()).unwrap()["photo"], ok);
        assert!(card(&c, 1, 175.0, &Share { photo_on: false, ..s }, &Sharing::default(), &me()).unwrap()["photo"].is_null(), "con el emoji elegido, sin foto");
        assert!(card(&c, 1, 175.0, &Share::default(), &Sharing::default(), &me()).unwrap()["photo"].is_null());
    }

    #[test]
    fn avatars() {
        let c = db::test_db();
        let mut s = Share::default();
        assert_eq!(card(&c, 1, 175.0, &s, &Sharing::default(), &me()).unwrap()["icon"], "🏃");
        s.icon = "🚶‍♀️".into();
        assert_eq!(friend(&card(&c, 1, 175.0, &s, &Sharing::default(), &me()).unwrap()).unwrap().icon, "🚶‍♀️");
        for bad in [json!("<b>"), json!("hola"), json!(3), json!("🦊".repeat(20)), Value::Null] {
            assert_eq!(friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa", "icon": bad })).unwrap().icon, "🚶");
        }
    }

    #[test]
    fn weight_and_pressure_only_if_on() {
        let c = db::test_db();
        let now = Local::now().timestamp();
        let today = crate::walk::today();
        for (ago, kg, user) in [(200, 90.0, 1), (30, 81.04, 1), (0, 80.1, 1), (1, 60.0, 0)] {
            let a = db::add_measurement(&c, now - ago * 86400, kg, 0, 0, "manual").unwrap().unwrap();
            db::assign(&c, a.id, (user == 1).then_some(1)).unwrap();
        }
        pressure::add(&c, 1, &pressure::Reading { ts: now, systolic: 121, diastolic: 77, pulse: Some(62) }).unwrap();
        let health = |weight, pressure| card(&c, 1, 175.0, &Share::default(), &Sharing { weight, pressure, ..Sharing::default() }, &me()).unwrap()["share"]["health"].clone();
        assert!(health(false, false).is_null());
        // Lo de hace más de 90 días y lo que no es mío no sale.
        assert_eq!(health(true, false), json!({ "weight": [[(today - Days::new(30)).to_string(), 81.0], [today.to_string(), 80.1]] }));
        assert_eq!(health(false, true), json!({ "pressure": [[today.to_string(), 121, 77, 62]] }));
        waist::add(&c, 1, now - 100 * 86400, 99.0).unwrap();
        waist::add(&c, 1, now, 92.44).unwrap();
        let w = card(&c, 1, 175.0, &Share::default(), &Sharing { waist: true, ..Sharing::default() }, &me()).unwrap()["share"]["health"].clone();
        assert_eq!(w, json!({ "waist": [[today.to_string(), 92.4]] }));
        assert_eq!(waists(&json!({ "waist": [["2027-01-10", 92.4], ["2027-01-11", 5], ["x", 90]] })), vec![("2027-01-10".parse().unwrap(), 92.4)]);
    }

    #[test]
    fn family_road_ends_when_they_meet() {
        let other = |km: f64| friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa", "famKm": km })).unwrap();
        let day = |d: &str| d.parse::<NaiveDate>().unwrap();
        let mut st = me();
        meet(&mut st, 1000.0, &[other(1414.9)], day("2027-05-01"));
        assert_eq!(st.met, None);
        meet(&mut st, 1005.0, &[other(1415.0)], day("2027-05-02"));
        assert_eq!(st.met, Some(("2027-05-02".into(), 1415.0)));
        // Ni se mueve ni se deshace.
        meet(&mut st, 10.0, &[other(1500.0)], day("2027-06-01"));
        assert_eq!(st.met, Some(("2027-05-02".into(), 1415.0)));
        assert!(st.join("otra") && st.met.is_none());
        let from = |v: Value| friend(&v).unwrap().from_lanjaron;
        assert!(from(json!({ "app": APP, "id": "aaaaaaaaaaaa", "lang": "es" })) && !from(json!({ "app": APP, "id": "aaaaaaaaaaaa", "lang": "es", "famFrom": "london" })));
        // Solo, o todos por la misma punta, no hay encuentro.
        meet(&mut st, 3000.0, &[], day("2027-06-01"));
        let same = friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa", "famKm": 3000, "famFrom": "lanjaron" })).unwrap();
        meet(&mut st, 3000.0, &[same], day("2027-06-01"));
        assert_eq!(st.met, None);
    }

    #[test]
    fn together_goals_stay() {
        let c = db::test_db();
        let day = |d: &str| d.parse::<NaiveDate>().unwrap();
        let (one, two) = (day("2027-03-10"), day("2027-03-17"));
        let other = |steps: i64, fam: f64, total: f64| Friend { last_week_km: Some(steps as f64 / 1000.0), ..friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa", "famKm": fam, "totalKm": total })).unwrap() };
        let me = |steps: i64, fam| Mine { week_steps: 0, last_week_steps: steps, week_km: 0.0, last_week_km: steps as f64 / 1000.0, fam_km: fam };
        let mut st = State::default();
        let mine = BTreeMap::from([("mulhacen", 20.8), ("ingles", 19.2)]);
        let week: BTreeSet<_> = (0..8).map(|n| one - Days::new(n)).collect();
        record(&mut st, &me(900, 10.0), &mine, &week, &[], one);
        assert!(st.won.is_empty(), "solo no hay nada que ganar");
        record(&mut st, &me(900, 10.0), &mine, &week, &[other(800, 130.0, 50.0)], one);
        // La misma semana no cuenta dos veces.
        record(&mut st, &me(900, 10.0), &mine, &week, &[other(800, 130.0, 50.0)], one);
        record(&mut st, &me(700, 700.0), &BTreeMap::from([("ingles", 60.0)]), &week, &[other(800, 130.0, 50.0)], two);
        assert!(!st.won.contains_key("both-route") && !st.won.contains_key("both-days-7"));
        let with = |days: BTreeSet<NaiveDate>| Friend { routes: BTreeMap::from([("mulhacen".into(), 20.76), ("ingles".into(), 90.0)]), active: days, ..other(800, 130.0, 50.0) };
        // Siete días, pero con un hueco en medio.
        record(&mut st, &me(700, 700.0), &mine, &week, &[with(week.iter().copied().filter(|d| *d != one - Days::new(3)).collect())], two);
        assert!(st.won.contains_key("both-route") && !st.won.contains_key("both-days-7"));
        record(&mut st, &me(700, 700.0), &mine, &week, &[with(week.iter().copied().skip(1).collect())], two);
        assert!(st.won.contains_key("both-days-7"));
        cheer(&mut st, "aaaaaaaaaaaa");
        save_state(&c, 1, &st).unwrap();
        let g = together(&c, 1);
        let get = |id: &str| g.iter().find(|x| x.id == id).map(|x| (x.date.clone(), x.now)).unwrap();
        assert_eq!(get("duel-1"), (Some("2027-03-10".into()), 1.0));
        assert_eq!(get("duel-5"), (None, 1.0));
        assert_eq!(get("team-100"), (Some("2027-03-17".into()), 100.0));
        assert_eq!(get("road-met-1"), (None, 0.0));
        // Un camino de 1.200 km en el que nos juntamos: dos logros; la vuelta, aún no.
        let mut r = crate::roads::Road::new(crate::roads::lanjaron(), crate::roads::london(), 1200.0, vec![], false, 0.0, 0.0);
        r.step(700.0, 600.0, 600.0, "2027-03-20");
        st.roads.insert("x".into(), r);
        st.record_roads(two);
        save_state(&c, 1, &st).unwrap();
        let g = together(&c, 1);
        let get = |id: &str| g.iter().find(|x| x.id == id).map(|x| (x.date.clone(), x.now)).unwrap();
        assert!(get("road-met-1").0.is_some() && get("road-long-1000").0.is_some() && get("road-back-1").0.is_none() && get("road-met-3").1 == 1.0);
        assert!(get("cheer-1").0.is_some() && get("cheer-25") == (None, 1.0));
        assert!(g.iter().all(|x| x.now <= x.target && (x.now >= x.target) == x.date.is_some()));
    }

    #[test]
    fn side_by_side() {
        let c = db::test_db();
        let now = Local::now();
        // El día del programa, que empieza a las 5:00: de madrugada sigue siendo ayer.
        let today = walk::day(now.timestamp());
        let a = |ago: i64, km: f64| Activity { kind: "walk".into(), ts: now.timestamp() - ago * 86400, seconds: 1800, meters: Some(km * 1000.0), incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: None, played: 0.0 };
        for x in [a(7, 2.0), a(0, 9.0)] {
            activity::add(&c, 1, &x).unwrap();
        }
        let all = walk::all(&c, 1).unwrap();
        let goals = progress::goals(&c, 1, &all, today).unwrap();
        // Todos los emparejados existen de verdad.
        for (id, (_, mine)) in THEIRS.iter() {
            assert!(mine.as_ref().is_none_or(|m| goals.iter().any(|g| g.id == *m)), "{id}: {mine:?}");
        }
        let monday = menu::monday(today);
        let card = json!({ "share": {
            "stats": { "weeks": [{ "from": monday.to_string(), "km": 5, "steps": 7000, "minutes": 60, "sessions": 2 }, { "from": (monday - Days::new(21)).to_string(), "km": 3 }, { "from": "mal" }] },
            "achievements": [{ "id": "walked-10", "title": "10 km", "date": "2026-12-01" }, { "id": "walked-50", "title": "50 km", "date": "2026-12-02" }, { "id": "lost-1", "title": "First kilo", "icon": "🌱", "date": "2026-12-03" }, { "id": "secret-xmas", "title": "Christmas walk", "date": "2026-12-25" }, { "id": "nuevo", "title": "Brand new", "icon": "<b>" }],
            "goalsProgress": [{ "id": "walked-100", "title": "100 km", "value": 61.5, "goal": 100 }, { "id": "walked-10", "value": 5, "goal": 10 }, { "id": "raro", "title": "Raro", "value": 3, "goal": 0 }, { "id": "otro", "title": "Otro", "icon": "🐢", "value": 2, "goal": 5, "unit": "veces" }],
            "routines": [{ "name": "R", "items": [{ "kind": "squat", "name": "Squats", "sets": 3, "reps": 10 }, { "kind": "plank", "sets": 2, "seconds": 30 }, { "kind": "row", "name": "Rowing" }] }],
            "health": { "weight": [["2026-12-02", 80.1], ["2026-12-01", 80.5]] },
        } });
        let d = detail(&card, &weeks(&all, 175.0, today), &last_days(&all, 175.0, today, 84), &BTreeMap::new(), &goals, None, today);
        let w = d["weeks"].as_array().unwrap();
        assert_eq!((w.len(), w[0]["theirs"]["km"].as_f64(), w[0]["mine"].is_null(), w[3]["theirs"]["steps"].as_i64()), (4, Some(3.0), true, Some(7000)));
        assert!(w[2]["mine"]["km"].as_f64().is_some() && w[3]["mine"]["km"].as_f64().is_some());
        let l = d["goals"]["list"].as_array().unwrap();
        let get = |t: &str| l.iter().find(|g| g["title"] == t).unwrap_or_else(|| panic!("falta {t}"));
        let titles: Vec<_> = l.iter().map(|g| g["title"].as_str().unwrap()).collect();
        // Conseguidos y por conseguir, sin repetir (su «walked-10» ya conseguido no vuelve como pendiente).
        assert_eq!(l.len(), 7, "{titles:?}");
        assert!(get("10 km caminados")["mine"].is_string() && get("10 km caminados")["theirs"] == "2026-12-01");
        assert!(get("50 km caminados")["mine"].is_null() && get("Un secreto que tú aún no tienes")["theirs"].is_string());
        assert_eq!((get("Brand new")["group"].as_str(), get("Brand new")["icon"].as_str()), (Some(FROM_WT), Some("🏅")));
        let cien = get("100 km caminados");
        assert_eq!((cien["now"].as_f64(), cien["target"].as_f64(), cien["unit"].as_str(), cien["theirs"].is_null()), (Some(61.5), Some(100.0), Some("km"), true));
        assert_eq!((get("Otro")["unit"].as_str(), get("Otro")["group"].as_str()), (Some("veces"), Some(FROM_WT)));
        // En el orden de mis grupos; lo que no es de K-Fitness, al final.
        assert_eq!(l.last().unwrap()["group"], FROM_WT);
        assert_eq!(d["copies"][0].as_array().unwrap().iter().map(|i| (i["exercise"].as_str().unwrap(), i["sets"].as_i64().unwrap(), i["amount"].as_i64().unwrap())).collect::<Vec<_>>(), [("sentadilla", 3, 10), ("plancha", 2, 30)]);
        assert_eq!(d["weight"], json!([["2026-12-01", 80.5], ["2026-12-02", 80.1]]));
        // Sin `days`, los días de la semana llevan solo los míos.
        let hoy = |w: &Value| w["days"].as_array().unwrap().last().unwrap().clone();
        assert_eq!((hoy(&w[3])["mine"]["km"].as_f64(), hoy(&w[3])["theirs"].is_null()), (Some(9.0), true));
        assert!(w[3]["days"].as_array().unwrap().len() <= 7 && w[2]["days"].as_array().unwrap().len() == 7);
        // Con sus días guardados: lo suyo de ese día, cero si no anduvo, y nada de antes.
        let mut st = me();
        st.keep_days("Otro", &json!({ "todayDate": today.to_string(), "days": [{ "date": today.to_string(), "steps": 7232, "km": 4.36, "minutes": 52 }, { "date": "mal" }] }), today);
        // Una tarjeta de otro día no borra lo guardado fuera de sus 14 días.
        st.keep_days("Otro", &json!({ "todayDate": (today - Days::new(20)).to_string(), "days": [{ "date": (today - Days::new(30)).to_string(), "steps": 100, "km": 0.1 }] }), today);
        let kept = st.days_of("otro");
        assert_eq!((kept.len(), kept[&(today - Days::new(30)).to_string()].clone()), (28, vec![0.1, 100.0]));
        let w = detail(&card, &weeks(&all, 175.0, today), &last_days(&all, 175.0, today, 84), &kept, &goals, None, today)["weeks"].as_array().unwrap().clone();
        assert_eq!(hoy(&w[3])["theirs"], json!({ "km": 4.36, "steps": 7232, "minutes": 52 }));
        assert_eq!(w[2]["days"][6]["theirs"], json!({ "km": 0.0, "steps": 0, "minutes": 0 }));
        assert_eq!(hoy(&w[3])["mine"]["minutes"], 30);
        // Desde que se empezó de cero, nada de antes: ni sus semanas, ni sus días, ni la semana pasada para el duelo.
        let start = menu::monday(today);
        let w = detail(&card, &weeks(&all, 175.0, today), &last_days(&all, 175.0, today, 84), &kept, &goals, Some(start), today)["weeks"].as_array().unwrap().clone();
        assert_eq!(w.len(), 1);
        assert!(w[0]["days"].as_array().unwrap().iter().all(|d| d["date"].as_str().unwrap() >= start.to_string().as_str()));
        // Empezado a mitad de semana: esa semana sale, lo suyo solo de sus días desde entonces.
        let (old, mid) = (monday - Days::new(21), monday - Days::new(18));
        let w = detail(&card, &[], &[], &kept, &goals, Some(mid), today)["weeks"].as_array().unwrap().clone();
        let from_days: f64 = kept.iter().filter(|(d, _)| **d >= mid.to_string() && **d < (old + Days::new(7)).to_string()).map(|(_, v)| v[0]).sum();
        let that = w.iter().find(|x| x["from"] == old.to_string().as_str()).map_or(0.0, |x| x["theirs"]["km"].as_f64().unwrap_or(0.0));
        assert_eq!(that, from_days + 0.0);
        assert!(w.iter().all(|x| x["theirs"]["km"] != 3.0));
        assert_eq!(w.last().unwrap()["theirs"]["km"].as_f64(), Some(5.0));
        let mut fresh = State { since: start.to_string(), ..me() };
        fresh.keep_days("Otro", &json!({ "todayDate": today.to_string(), "days": [{ "date": (start - Days::new(1)).to_string(), "steps": 100, "km": 9.0 }] }), today);
        assert!(fresh.days_of("otro").keys().all(|d| *d >= start.to_string()));
        let mut f = Friend { last_week_km: Some(5.0), week_km: Some(1.0), active: [start - Days::new(2), today].into(), ..friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa" })).unwrap() };
        fresh.trim(&mut f);
        // Un logro ganado de madrugada, antes del día de empezar, lleva ese día.
        fresh.reach("pals", 1.0, start - Days::new(1));
        assert_eq!(fresh.won["pal-1"], start.to_string());
        assert_eq!((f.last_week_km, f.week_km, f.active.len()), (None, Some(1.0), 1));
        // Lo guardado antes, sin minutos, se sigue leyendo.
        let viejo: State = serde_json::from_value(json!({ "days": { "otro": { "2026-12-01": [1.5, 2000] } } })).unwrap();
        assert_eq!(viejo.days_of("OTRO")["2026-12-01"], [1.5, 2000.0]);
        // Sin nada compartido, o con basura, no falla.
        assert_eq!(detail(&json!({ "share": [1] }), &[], &[], &BTreeMap::new(), &goals, None, today)["weeks"], json!([]));
    }

    #[test]
    fn health_is_checked() {
        let h = health(&json!({ "weight": [["2027-01-10", 80.1], ["2026-12-20", 81.0], ["2026-10-01", 85], ["mal", 70], ["2027-01-11", "x"], 3], "pressure": [["2027-01-10", 121, 77, 62], ["2027-01-12", 130]] }));
        let got: Vec<_> = h.iter().map(|d| (d.name.as_str(), d.detail.as_str())).collect();
        assert_eq!(got, [("Peso", "80,1 kg el 10/01/2027, -0,9 kg desde el 20/12/2026"), ("Tensión", "121/77 el 10/01/2027")]);
        assert!(health(&json!({ "alg": "A256GCM", "data": "…" })).is_empty() && health(&Value::Null).is_empty());
    }

    #[test]
    fn duel_and_family_road() {
        let c = db::test_db();
        let today = crate::walk::today();
        let monday = menu::monday(today);
        let at = |d: NaiveDate| d.and_hms_opt(12, 0, 0).unwrap().and_local_timezone(Local).unwrap().timestamp();
        for (day, m) in [(monday, 1000.0), (monday - Days::new(1), 2000.0), (monday - Days::new(8), 4000.0)] {
            activity::add(&c, 1, &Activity { kind: "walk".into(), ts: at(day), seconds: 1500, meters: Some(m), incline: None, resistance: None, sets: vec![], planned: false, source: "manual".into(), route: None, played: 0.0 }).unwrap();
        }
        let all = walk::all(&c, 1).unwrap();
        let mut st = me();
        assert!(st.join("una") && !st.join("una"));
        assert_eq!(mine(&all, 175.0, &st, today), Mine { week_steps: 2012, last_week_steps: 2829, week_km: 1.0, last_week_km: 2.0, fam_km: 0.0 });
        // Empieza a contar cuando aparece alguien, y no cambia después.
        receive(&json!({}), &mut st);
        assert_eq!(st.since, "");
        receive(&json!({ "a": { "app": APP, "id": "aaaaaaaaaaaa" } }), &mut st);
        assert_eq!(st.since, today.to_string());
        st.since = (monday - Days::new(1)).to_string();
        receive(&json!({ "a": { "app": APP, "id": "aaaaaaaaaaaa" } }), &mut st);
        let mut v = card(&c, 1, 175.0, &Share::default(), &Sharing::default(), &st).unwrap();
        assert_eq!((v["famKm"].as_f64(), v["lastWeekSteps"].as_i64()), (Some(3.0), Some(2829)));
        let f = friend(&v).unwrap();
        assert_eq!((f.week_steps, f.last_week_steps, f.fam_km, f.week_km, f.last_week_km), (Some(2012), Some(2829), 3.0, Some(1.0), Some(2.0)));
        // Una versión sin kilómetros: sus pasos a 0,75 m.
        let mut old = v.clone();
        old.as_object_mut().unwrap().remove("weekKm");
        assert!((friend(&old).unwrap().week_km.unwrap() - 1.509).abs() < 1e-9);
        // Una tarjeta de la semana pasada, sin abrir desde entonces: su semana es la anterior.
        v["week"] = json!((monday - Days::new(7)).to_string());
        v["lastWeek"] = json!((monday - Days::new(14)).to_string());
        let f = friend(&v).unwrap();
        assert_eq!((f.week_steps, f.last_week_steps), (None, Some(2012)));
        assert!(st.join("otra") && st.since.is_empty());
    }

    #[test]
    fn strangers_are_checked() {
        assert!(friend(&json!({ "app": "otra", "id": "aaaaaaaaaaaa" })).is_none());
        assert!(friend(&json!({ "app": APP, "id": "../../x" })).is_none());
        let f = friend(&json!({ "app": APP, "id": "aaaaaaaaaaaa", "name": "x".repeat(500), "route": { "km": -4, "stops": "no" }, "totalKm": "mucho", "share": [1, 2] })).unwrap();
        assert_eq!((f.name.len(), f.km, f.stops.len(), f.total_km), (40, 0.0, 0, 0.0));
    }

    #[test]
    fn cheers_count_once() {
        let mut st = me();
        let mut other = json!({ "app": APP, "id": "aaaaaaaaaaaa", "name": "B", "cheers": [{ "to": "0123456789ab", "at": "2027-01-10T10:00:00.000Z" }, { "to": "ffffffffffff", "at": "2027-01-10T10:00:00.000Z" }] });
        let all = |o: &Value| json!({ "a": o, "yo": { "app": APP, "id": "0123456789ab" } });
        assert_eq!(receive(&all(&other), &mut st).len(), 1, "yo no salgo");
        receive(&all(&other), &mut st);
        assert_eq!(st.cheers, 1);
        other["cheers"].as_array_mut().unwrap().push(json!({ "to": "0123456789ab", "at": "2027-01-11T10:00:00.000Z" }));
        receive(&all(&other), &mut st);
        assert_eq!(st.cheers, 2);
        // El último es el que sale en Hoy, hasta cerrarlo o devolverlo.
        let friends = receive(&all(&other), &mut st);
        let at = |s: &str| s.parse::<DateTime<Utc>>().unwrap();
        let soon = at("2027-01-11T12:00:00Z");
        let c = cheered(&st, &friends, soon).remove(0);
        assert_eq!((c.name.as_str(), c.at.as_str(), c.owed, c.show), ("B", "2027-01-11T10:00:00.000Z", true, true));
        assert!(!cheered(&st, &friends, at("2027-01-13T12:00:00Z"))[0].show, "de hace dos días");
        let mut closed = st.clone();
        close_cheers(&mut closed);
        assert_eq!(cheered(&closed, &friends, soon).iter().map(|c| (c.owed, c.show)).collect::<Vec<_>>(), [(true, false)]);
        st.sent.push(Cheer { to: "aaaaaaaaaaaa".into(), at: "2027-01-11T11:00:00.000Z".into() });
        assert_eq!(cheered(&st, &friends, soon).iter().map(|c| (c.owed, c.show)).collect::<Vec<_>>(), [(false, false)]);
        for _ in 0..25 {
            cheer(&mut st, "aaaaaaaaaaaa");
        }
        assert_eq!(st.sent.len(), 20);
    }
}
