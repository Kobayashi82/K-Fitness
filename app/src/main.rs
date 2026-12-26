// En release, sin consola.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod log;

mod backup;
mod belt;
mod cameras;
mod chat;
mod duck;
mod ground;
mod link;
mod logro;
mod maps;
mod newroute;
mod ia;
mod pc;
mod pdf;
mod report;
mod roads;
mod together;
mod voice;
mod wake;
mod web;
mod weekly;
mod window;

use std::{path::Path, time::Duration};

use anyhow::Result;
use chrono::{Datelike, Days, Local, NaiveDate, NaiveTime, TimeZone, Timelike};
use kfitness_core::{
    activity::{self, Activity},
    agenda,
    made,
    rewards,
    terrain,
    snacks,
    alarm::{self, Alarm},
    db::{self, MeasurementView, User, UserInput},
    forecast,
    injury,
    menu::{self, Line, Meal},
    plan,
    pressure::{self, Level, Reading},
    progress,
    relief,
    settings,
    share::{self, Share},
    sitting::{self, Config, Seen, Tracker},
    stretch,
    train::{self, Session},
    treadmill,
    trip,
    waist,
    walk,
};
use kfitness_devices::{hands, scale::{self, Event as Scale}};
use parking_lot::Mutex;
use rusqlite::Connection;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;

/// Las mismas en todas las ventanas, o WebView2 no las deja convivir. La última, para que el despertador suene sin
/// que nadie haya tocado la ventana.
const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";
const TICK: Duration = Duration::from_secs(5);
/// Arranque con Windows: sin abrir la ventana.
const HIDDEN: &str = "--oculto";
/// Hora de la medición de la mañana, en minutos: 10:30.
const MORNING: i64 = 10 * 60 + 30;

struct App {
    /// Carpeta de los datos.
    dir: std::path::PathBuf,
    db: Mutex<Connection>,
    tracker: Mutex<Tracker>,
    scale: Mutex<Scale>,
    ring: wake::Ringing,
    together: together::Together,
    routes: newroute::Routes,
    belt: belt::Belt,
    cameras: cameras::Cameras,
    /// Otros programas del PC (BodyLink) que reciben lo de la cinta.
    link: link::Link,
    /// La música, bajada mientras habla la voz.
    duck: duck::Duck,
    /// Ha cambiado alguna ruta: puede haber sitios sin grabar en las voces.
    voices: tokio::sync::Notify,
}

type Cmd<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    format!("{e:#}")
}

fn now() -> i64 {
    Local::now().timestamp()
}

/// Comienzo y fin del día de hoy: de las 5:00 a las 5:00.
fn today() -> (i64, i64) {
    let day = kfitness_core::walk::today();
    let start = NaiveTime::from_hms_opt(walk::DAY_START_HOUR, 0, 0).expect("hora válida");
    let at = |d: chrono::NaiveDate| Local.from_local_datetime(&d.and_time(start)).earliest().map_or(0, |t| t.timestamp());
    (at(day), at(day + Days::new(1)))
}

/// Quien usa el programa: hay un solo perfil.
fn active_user(db: &Connection) -> Result<Option<User>> {
    Ok(db::users(db)?.into_iter().next())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Today {
    seated: i64,
    limit: i64,
    total: i64,
    longest: i64,
    stands: i64,
    paused: bool,
    /// Hay alguien delante del PC.
    present: bool,
    /// Segundos hasta el siguiente aviso, si va a haber otro.
    next_in: Option<i64>,
    /// La cámara no lo ve en la silla: segundos que faltan para darlo por levantado.
    out: Option<i64>,
    /// Ha dicho que se levanta y aún no se sabe si es verdad; o lo dijo y sigue ahí.
    promised: bool,
    stayed: bool,
}

fn paused(db: &Connection) -> bool {
    settings::number(db, "paused_until").is_some_and(|t| t > now())
}

fn get_today(app: &App) -> Cmd<Today> {
    let (seated, limit, present, next_in, promised, stayed) = {
        let t = app.tracker.lock();
        (t.seated(now()), t.config.limit, t.present(), t.next_alert().map(|n| (n - now()).max(0)), t.promised(), t.stayed())
    };
    let out = cameras::chair_empty(app).filter(|_| present).map(|t| (sitting::OUT - t).max(0));
    let db = app.db.lock();
    let (from, to) = today();
    let (total, longest) = sitting::summary(&db, from, to).map_err(err)?;
    let current = seated.min(now() - from);
    let stands = sitting::stands(&db, from, to).map_err(err)?;
    Ok(Today { seated, limit, total: total + current, longest: longest.max(current), stands, paused: paused(&db), present, next_in, out, promised, stayed })
}

fn set_limit(app: &App, minutes: i64) -> Cmd<()> {
    if !(20..=120).contains(&minutes) {
        return Err("el aviso tiene que estar entre 20 y 120 minutos".into());
    }
    settings::set(&app.db.lock(), "limit", minutes * 60).map_err(err)?;
    app.tracker.lock().set_limit(minutes * 60);
    Ok(())
}

/// «Vamos» en el aviso de medirse: abre la ventana ya en la guía de lo que toque.
#[tauri::command]
async fn open_measure(handle: AppHandle, go: bool, view: Option<String>) -> Cmd<()> {
    if let Some(w) = handle.get_webview_window("aviso") {
        w.close().map_err(err)?;
    }
    if go {
        show_main(&handle);
        handle.emit_to("main", "go", view.as_deref().unwrap_or("medirse")).map_err(err)?;
    }
    Ok(())
}

/// Un aviso (`aviso`, `logro` o `animo`) dice lo alto que es lo que enseña, para que no se quede nada fuera: el texto
/// cambia de uno a otro. Crece hacia arriba si está abajo, hacia abajo si está arriba, y hacia los dos lados en el centro.
#[tauri::command]
fn fit_alert(window: tauri::WebviewWindow, height: f64) -> Cmd<()> {
    if !["aviso", logro::LABEL, "animo"].contains(&window.label()) {
        return Ok(());
    }
    let (at, size) = (window.outer_position().map_err(err)?, window.inner_size().map_err(err)?);
    let new = (height.clamp(100.0, 700.0) * window.scale_factor().map_err(err)?).ceil() as u32;
    let more = new as i32 - size.height as i32;
    if more == 0 {
        return Ok(());
    }
    let center = window.url().is_ok_and(|u| u.fragment() == Some("aviso-3"));
    let up = if window.label() == "animo" { 0 } else if center { more / 2 } else { more };
    window.set_size(tauri::PhysicalSize::new(size.width, new)).map_err(err)?;
    window.set_position(tauri::PhysicalPosition::new(at.x, at.y - up)).map_err(err)
}

fn set_paused(app: &App, paused: bool) -> Cmd<()> {
    settings::set(&app.db.lock(), "paused_until", if paused { today().1 } else { 0 }).map_err(err)
}

fn answer_alert(handle: &AppHandle, app: &App, stand: bool) -> Cmd<()> {
    {
        let mut t = app.tracker.lock();
        if stand { t.stood(now()) } else { t.snooze(now(), 10 * 60) }
    }
    if let Some(w) = handle.get_webview_window("aviso") {
        w.close().map_err(err)?;
    }
    Ok(())
}

fn get_users(app: &App) -> Cmd<Vec<User>> {
    db::users(&app.db.lock()).map_err(err)
}

fn save_user(app: &App, user: UserInput) -> Cmd<User> {
    if user.id.is_none() && !get_users(app)?.is_empty() {
        return Err("ya hay un perfil".into());
    }
    db::save_user(&app.db.lock(), &user).map_err(err)
}

fn get_weights(app: &App, user_id: i64) -> Cmd<Vec<MeasurementView>> {
    let all = db::measurements(&app.db.lock()).map_err(err)?;
    Ok(all.into_iter().filter(|m| m.user_id == Some(user_id)).collect())
}

fn add_weight(app: &App, user_id: i64, weight: f64) -> Cmd<()> {
    if !(20.0..=300.0).contains(&weight) {
        return Err("ese peso no parece correcto".into());
    }
    let db = app.db.lock();
    if let Some(a) = db::add_measurement(&db, now(), weight, 0, 0, "manual").map_err(err)? {
        db::assign(&db, a.id, Some(user_id)).map_err(err)?;
    }
    app.together.changed();
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pressure {
    due: usize,
    /// El día de la próxima vez (hoy, si toca esta mañana).
    next: String,
    readings: Vec<Reading>,
    /// Las mismas, juntando las seguidas: es lo que se enseña.
    sessions: Vec<pressure::Session>,
    mean: Option<(i32, i32)>,
    level: Option<Level>,
    /// Media de las tomas de esta misma mañana o noche, y si aconseja no hacer ejercicio.
    current: Option<(i32, i32)>,
    rest: bool,
}

fn get_pressure(app: &App, user_id: i64) -> Cmd<Pressure> {
    let readings = pressure::all(&app.db.lock(), user_id).map_err(err)?;
    let slot = pressure::slot(now());
    let these: Vec<_> = readings.iter().filter(|r| pressure::slot(r.ts) == slot).copied().collect();
    let mean = pressure::recent(&readings);
    let current = pressure::mean(&these);
    let sessions = pressure::sessions(&readings);
    Ok(Pressure { due: pressure::due(&readings, now()), next: pressure::upcoming(&readings, now()).to_string(), mean, level: mean.map(pressure::level), current, rest: current.is_some_and(pressure::rest_today), readings, sessions })
}

fn add_pressure(app: &App, user_id: i64, systolic: i32, diastolic: i32, pulse: Option<i32>) -> Cmd<()> {
    pressure::add(&app.db.lock(), user_id, &Reading { ts: now(), systolic, diastolic, pulse }).map_err(err)?;
    app.together.changed();
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WaistView {
    list: Vec<waist::Waist>,
    due: bool,
    height: f64,
    /// Cintura entre altura, de la última, y lo que indica.
    ratio: Option<f64>,
    level: Option<waist::Level>,
    /// Los dos límites de la OMS, en cm, según el sexo.
    limits: (f64, f64),
}

fn get_waist(app: &App, user_id: i64) -> Cmd<WaistView> {
    let db = app.db.lock();
    let user = db::users(&db).map_err(err)?.into_iter().find(|u| u.id == user_id).ok_or("ese perfil no existe")?;
    let list = waist::all(&db, user_id).map_err(err)?;
    let ratio = list.last().map(|w| waist::ratio(w.cm, user.height_cm));
    Ok(WaistView {
        due: waist::due(&list, kfitness_core::walk::today()),
        height: user.height_cm,
        ratio,
        level: ratio.map(waist::level),
        limits: waist::limits(matches!(user.sex, kfitness_core::body::Sex::Male)),
        list,
    })
}

/// Lo que lleva el plato del menú de esa comida, ese día (sin las calorías, que las manda quien lo apunta).
fn planned_amounts(db: &Connection, user: i64, day: NaiveDate, meal: &str) -> Option<agenda::Amounts> {
    let (kcal, _) = day_target(db, user).ok()?;
    let m = menu::week(db, user, menu::monday(day), kcal).ok()?.into_iter().find(|m| m.day == day.to_string() && m.recipe.comida == meal)?;
    Some(agenda::Amounts { kcal: None, protein: Some(m.protein as f64), carbs: Some(m.carbs as f64), fat: Some(m.fat as f64), fiber: Some(m.fiber as f64) })
}

/// El peso objetivo, si se ha puesto.
fn goal_weight(db: &Connection, user: i64) -> Option<f64> {
    settings::text(db, &format!("goal-weight:{user}")).and_then(|t| t.parse().ok())
}

/// Hacia dónde va el peso.
fn get_trend(app: &App, user: i64) -> Cmd<Value> {
    let db = app.db.lock();
    let scale: Vec<(i64, f64)> = db::measurements(&db).map_err(err)?.into_iter().filter(|m| m.user_id == Some(user)).map(|m| (m.timestamp, m.weight)).collect();
    let goal = goal_weight(&db, user);
    out(serde_json::json!({ "goal": goal, "trend": forecast::trend(&forecast::daily(&scale), kfitness_core::walk::today(), goal) }))
}

fn get_scale(app: &App) -> Scale {
    app.scale.lock().clone()
}

#[derive(Serialize)]
struct Week {
    today: String,
    monday: String,
    kcal: i64,
    /// Lo que se han corregido las calorías por cómo va el peso.
    fix: i64,
    protein: i64,
    meals: Vec<Meal>,
}

/// Calorías y proteína de cada día, con el último peso y corregidas según cómo va.
fn day_target(db: &Connection, user_id: i64) -> Result<(f64, f64)> {
    target_and_fix(db, user_id).map(|t| (t.0, t.1))
}

/// Lo mismo, y cuántas calorías se han corregido.
fn target_and_fix(db: &Connection, user_id: i64) -> Result<(f64, f64, f64)> {
    let user = db::users(db)?.into_iter().find(|u| u.id == user_id).ok_or_else(|| anyhow::anyhow!("ese perfil no existe"))?;
    let scale: Vec<(i64, f64)> = db::measurements(db)?.into_iter().filter(|m| m.user_id == Some(user_id)).map(|m| (m.timestamp, m.weight)).collect();
    let weight = scale.last().map_or(23.0 * (user.height_cm / 100.0).powi(2), |m| m.1);
    let fix = forecast::trend(&forecast::daily(&scale), walk::today(), None).map_or(0.0, |t| forecast::fix(&t, menu::cut(weight, user.height_cm) > 0.0));
    let of = |fix| Ok::<_, anyhow::Error>(menu::target(weight, user.height_cm, db::age_at(&user.birth_date, now())?, matches!(user.sex, kfitness_core::body::Sex::Male), fix));
    let (kcal, protein) = of(fix)?;
    Ok((kcal, protein, kcal - of(0.0)?.0))
}

/// `offset`: 0 es esta semana y 1 la que viene.
fn get_menu(app: &App, user_id: i64, offset: i64) -> Cmd<Week> {
    if !(0..=3).contains(&offset) {
        return Err("solo se ven esta semana y las tres siguientes".into());
    }
    let db = app.db.lock();
    let today = kfitness_core::walk::today();
    let monday = menu::monday(today) + Days::new(offset as u64 * 7);
    // Lo que repita un plato comido hace poco se cambia antes de enseñarlo.
    menu::vary(&db, user_id, Local::now().naive_local()).map_err(err)?;
    let (kcal, protein, fix) = target_and_fix(&db, user_id).map_err(err)?;
    let mut meals = menu::week(&db, user_id, monday, kcal).map_err(err)?;
    let missing = menu::missing(&db, Local::now().naive_local()).map_err(err)?;
    for m in &mut meals {
        m.missing = missing.get(&(m.day.clone(), m.recipe.comida.clone(), user_id)).cloned();
    }
    Ok(Week { today: today.to_string(), monday: monday.to_string(), kcal: kcal as i64, fix: fix as i64, protein: protein as i64, meals })
}

/// Lo que hay que comprar: lo de la cesta y lo que falta para las comidas de hoy y los `days` - 1 días siguientes, sin
/// lo ya comido hoy.
fn get_to_buy(app: &App, user_id: i64, days: u64) -> Cmd<Vec<Line>> {
    let db = app.db.lock();
    let now = Local::now().naive_local();
    let today = walk::day_of(now);
    let skip: Vec<(String, String)> = agenda::eaten(&db, user_id, today).map_err(err)?.into_iter().map(|e| (today.to_string(), e.meal)).collect();
    menu::to_buy(&db, now, today + Days::new(days.clamp(1, 7) - 1), &skip).map_err(err)
}

fn get_shopping(app: &App, days: Option<Vec<String>>, meals: Option<Vec<String>>) -> Cmd<Vec<Line>> {
    menu::shopping(&app.db.lock(), Local::now().naive_local(), &days.unwrap_or_default(), &meals.unwrap_or_default()).map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AlarmView {
    #[serde(flatten)]
    alarm: Alarm,
    tomorrow: NaiveDate,
    sources: Vec<wake::Source>,
    /// De viaje: la Raspberry no enciende el PC desde el día siguiente al de salida hasta el de vuelta.
    away: Option<trip::Trip>,
}

fn get_alarm(app: &App) -> AlarmView {
    let today = walk::today();
    let (alarm, away) = {
        let db = app.db.lock();
        (alarm::load(&db), trip::now(&db, today).ok().flatten())
    };
    AlarmView { sources: wake::sources(&alarm.music), alarm, tomorrow: today + Days::new(1), away }
}

#[derive(Serialize)]
struct TripView {
    today: NaiveDate,
    /// El que está en curso o el que viene.
    trip: Option<trip::Trip>,
    /// Uno que se ha quedado en nada hace poco, por haber vuelto enseguida.
    void: Option<trip::Trip>,
    /// Cuándo se ha usado el PC por última vez con las manos, y cuándo por control remoto (0: nunca), para comprobarlo.
    hands: (i64, i64),
}

fn get_trip(app: &App) -> Cmd<TripView> {
    let (db, today) = (app.db.lock(), walk::today());
    Ok(TripView { today, trip: trip::now(&db, today).map_err(err)?, void: trip::void(&db, today).map_err(err)?, hands: hands::last() })
}

/// Alguien usa el PC, la cinta o la báscula: si estaba de viaje, es que ha vuelto.
fn seen_home(db: &Connection, how: &str) {
    match trip::seen_home(db, walk::today()) {
        Ok(true) => log!("fin del viaje: {how}"),
        Ok(false) => {}
        Err(e) => log!("viaje: {e:#}"),
    }
}

/// Para despertar, el programa tiene que arrancar con Windows: al activarlo se deja puesto.
fn set_alarm(handle: &AppHandle, app: &App, alarm: Alarm) -> Cmd<()> {
    wake::check_music(&alarm.music).map_err(err)?;
    alarm::save(&app.db.lock(), &alarm).map_err(err)?;
    if alarm.enabled && !test_copy() {
        handle.autolaunch().enable().map_err(err)?;
    }
    Ok(())
}

/// Una copia de pruebas, con otra carpeta de datos (KFITNESS_DATA): no toca el arranque con Windows, que apunta al
/// programa con el que se registra.
fn test_copy() -> bool {
    std::env::var_os("KFITNESS_DATA").is_some()
}

fn stop_alarm(handle: &AppHandle, snooze: bool) -> Cmd<()> {
    wake::stop(handle, snooze).map_err(err)?;
    if !snooze {
        wake::greet(handle);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewActivity {
    kind: String,
    seconds: i64,
    km: Option<f64>,
    incline: Option<f64>,
    resistance: Option<i32>,
    #[serde(default)]
    sets: Vec<i32>,
    /// Días hacia atrás: 0 es hoy.
    #[serde(default)]
    days_ago: i64,
}

fn add_activity(app: &App, user_id: i64, n: NewActivity) -> Cmd<()> {
    let known = ["walk", "run", "bike"].contains(&n.kind.as_str()) || train::exercise(&n.kind).is_some();
    if !known || !(1..=12 * 3600).contains(&n.seconds) || !(0..=30).contains(&n.days_ago) {
        return Err("revisa el ejercicio y el tiempo".into());
    }
    let speed = n.km.map_or(0.0, |k| k / (n.seconds as f64 / 3600.0));
    if n.resistance.is_some_and(|r| !(1..=8).contains(&r)) {
        return Err("la resistencia de la bici va del 1 al 8".into());
    }
    if n.km.is_some_and(|k| !(0.0..=200.0).contains(&k)) || (n.kind != "bike" && speed > 25.0) {
        return Err("esos kilómetros no cuadran con el tiempo".into());
    }
    let db = app.db.lock();
    let walks = n.kind == "walk" || n.kind == "run";
    let a = Activity {
        // Andar o correr se distingue por la velocidad.
        kind: if walks && n.km.is_some() { if speed >= 7.0 { "run" } else { "walk" }.into() } else { n.kind },
        ts: now() - n.days_ago * 86_400 - if n.days_ago == 0 { n.seconds.min(now() - today().0) } else { 0 },
        seconds: n.seconds,
        meters: n.km.map(|k| k * 1000.0),
        incline: n.incline,
        resistance: n.resistance,
        sets: n.sets,
        planned: false,
        source: "manual".into(),
        route: walks.then(|| walk::current(&db, user_id).id.clone()),
        played: 0.0,
    };
    activity::add(&db, user_id, &a).map_err(err)?;
    drop(db);
    app.together.changed();
    Ok(())
}

fn get_activities(app: &App, user_id: i64) -> Cmd<Value> {
    let db = app.db.lock();
    let all = walk::all(&db, user_id).map_err(err)?;
    let last: Vec<_> = all.iter().rev().take(60).collect();
    out(serde_json::json!({ "last": last, "achievements": progress::earned(&progress::goals(&db, user_id, &all, kfitness_core::walk::today()).map_err(err)?) }))
}

fn get_progress(app: &App, user_id: i64, days: u64) -> Cmd<Value> {
    let today = kfitness_core::walk::today();
    let db = app.db.lock();
    let all = walk::all(&db, user_id).map_err(err)?;
    let mut v = out(progress::stats(&db, &all, today, days.min(3650)).map_err(err)?)?;
    v["stretch"] = out(stretch::stats(&db, user_id, today, days.min(3650)).map_err(err)?)?;
    Ok(v)
}

/// Los puntos y los vales.
fn wallet(db: &Connection, user_id: i64) -> Cmd<rewards::Wallet> {
    let (all, today) = (walk::all(db, user_id).map_err(err)?, kfitness_core::walk::today());
    let mut goals = progress::goals(db, user_id, &all, today).map_err(err)?;
    progress::stamp(db, user_id, &mut goals, now()).map_err(err)?;
    rewards::wallet(db, user_id, &all, &goals, today).map_err(err)
}

/// Lo apuntado lleva premios de la tienda (`rewards`: cada premio y, si se gasta uno, su vale).
fn claim(db: &Connection, user: i64, v: &Value, eaten: i64, ts: i64) -> Cmd<()> {
    #[derive(serde::Deserialize)]
    struct Claim {
        item: String,
        voucher: Option<i64>,
    }
    for c in arg::<Option<Vec<Claim>>>(v, "rewards")?.unwrap_or_default().into_iter().take(12) {
        rewards::claim(db, user, &c.item, eaten, c.voucher, ts).map_err(err)?;
    }
    Ok(())
}

/// Cambiada por otra cosa que aún no se ha comido: sus vales quedan guardados para esa comida.
fn reserve(db: &Connection, user: i64, v: &Value, day: &str, meal: &str) -> Cmd<()> {
    #[derive(serde::Deserialize)]
    struct Claim {
        voucher: Option<i64>,
    }
    for c in arg::<Option<Vec<Claim>>>(v, "rewards")?.unwrap_or_default().into_iter().take(12) {
        if let Some(id) = c.voucher {
            rewards::reserve(db, user, id, day, meal).map_err(err)?;
        }
    }
    Ok(())
}

fn goals(db: &Connection, user_id: i64) -> Cmd<Vec<progress::Goal>> {
    let mut goals = progress::goals(db, user_id, &walk::all(db, user_id).map_err(err)?, kfitness_core::walk::today()).map_err(err)?;
    progress::stamp(db, user_id, &mut goals, now()).map_err(err)?;
    Ok(goals)
}

/// Las rutas con lo andado en cada una. El trazado, solo el de la actual: los demás no hacen falta.
fn get_route(app: &App, user_id: i64) -> Cmd<Value> {
    let (km, current, played) = {
        let db = app.db.lock();
        (walk::progress(&walk::all(&db, user_id).map_err(err)?), walk::current(&db, user_id), walk::played_counts(&db))
    };
    let list: Vec<_> = walk::routes().iter().filter(|r| !r.hidden).map(|r| serde_json::json!({ "id": r.id, "name": r.name, "group": r.group, "len": r.len(), "km": km.get(r.id.as_str()).copied().unwrap_or(0.0) })).collect();
    let mut v = together::info(app, user_id);
    v["share"] = Value::Null;
    v["current"] = out(current)?;
    v["played"] = played.into();
    v["places"] = out(relief::places(&current.id))?;
    v["heights"] = out(relief::heights(&current.id))?;
    v["routes"] = list.into();
    let made = newroute::info(app);
    // Los del IGN son solo de España: fuera, los que se dibujan aquí, si se han bajado sus datos.
    let abroad = made.iter().find(|m| m["id"] == current.id.as_str() && m["spain"] == false);
    v["maps"] = match abroad {
        Some(m) if m["ready"] != true => vec![],
        Some(_) => maps::VIEWS.to_vec(),
        None => maps::views(),
    }.into();
    v["world"] = abroad.is_some().into();
    v["ground"] = out(app.routes.ground.lock().get(&current.id))?;
    v["fine"] = (terrain::finest(current.len()) == 17).into();
    v["made"] = made.into();
    Ok(v)
}

fn set_share(app: &App, user_id: i64, s: Share) -> Cmd<()> {
    share::save(&app.db.lock(), user_id, &s).map_err(err)?;
    app.together.changed();
    Ok(())
}

#[tauri::command]
async fn voice_clip(handle: AppHandle, voice: String, name: String) -> Cmd<tauri::ipc::Response> {
    voice::clip(&handle.state::<App>(), &voice, &name).map(tauri::ipc::Response::new).map_err(err)
}

#[tauri::command]
async fn alarm_song(handle: AppHandle) -> Cmd<tauri::ipc::Response> {
    wake::song(&handle).map(tauri::ipc::Response::new).map_err(err)
}

fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> Cmd<T> {
    serde_json::from_value(args.get(name).cloned().unwrap_or(Value::Null)).map_err(|_| format!("falta «{name}» o no es válido"))
}

fn out(v: impl Serialize) -> Cmd<Value> {
    serde_json::to_value(v).map_err(err)
}

/// Órdenes comunes a la ventana y a la web.
pub(crate) fn run(handle: &AppHandle, cmd: &str, v: &Value) -> Cmd<Value> {
    let state = handle.state::<App>();
    let app = state.inner();
    if let Some(r) = newroute::run(app, cmd, v) {
        return r;
    }
    match cmd {
        "get_today" => out(get_today(app)?),
        "set_limit" => out(set_limit(app, arg(v, "minutes")?)?),
        "set_paused" => out(set_paused(app, arg(v, "paused")?)?),
        "answer_alert" => out(answer_alert(handle, app, arg(v, "stand")?)?),
        // «Al final no me levanto»: otro toque en la tarjeta de la silla.
        "cancel_stand" => {
            app.tracker.lock().unpromise();
            out(())
        }
        "get_users" => out(get_users(app)?),
        "save_user" => out(save_user(app, arg(v, "user")?)?),
        "get_weights" => out(get_weights(app, arg(v, "userId")?)?),
        "add_weight" => out(add_weight(app, arg(v, "userId")?, arg(v, "weight")?)?),
        "get_pressure" => out(get_pressure(app, arg(v, "userId")?)?),
        "add_pressure" => out(add_pressure(
            app,
            arg(v, "userId")?,
            arg(v, "systolic")?,
            arg(v, "diastolic")?,
            arg(v, "pulse")?,
        )?),
        "get_waist" => out(get_waist(app, arg(v, "userId")?)?),
        "add_waist" => {
            waist::add(&app.db.lock(), arg(v, "userId")?, now(), arg(v, "cm")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "fix_waist" => {
            waist::fix(&app.db.lock(), arg(v, "userId")?, arg(v, "id")?, arg(v, "cm")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "fix_pressure" => {
            let r = pressure::Reading { ts: arg(v, "ts")?, systolic: arg(v, "systolic")?, diastolic: arg(v, "diastolic")?, pulse: arg(v, "pulse")? };
            pressure::fix(&app.db.lock(), arg(v, "userId")?, &r).map_err(err)?;
            app.together.changed();
            out(())
        }
        "fix_weight" => {
            db::fix_measurement(&app.db.lock(), arg(v, "id")?, arg(v, "weight")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "delete_waist" => {
            waist::delete(&app.db.lock(), arg(v, "userId")?, arg(v, "id")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "get_backup" => {
            let db = app.db.lock();
            out(serde_json::json!({ "auto": backup::auto(&db), "last": backup::last(&db) }))
        }
        "set_backup" => out(backup::set_auto(&app.db.lock(), &arg(v, "auto")?).map_err(err)?),
        "backup_now" => out(backup::now_and_record(app).map_err(err)?),
        "get_ai" => out(ia::config()),
        "get_chat" => out(serde_json::json!({ "messages": chat::messages(&app.db.lock()), "job": chat::JOBS.running() })),
        "chat_ask" => out(chat::ask(handle, arg(v, "userId")?, arg(v, "text")?, arg(v, "about")?).map_err(err)?),
        "chat_result" => out(chat::JOBS.get(arg(v, "id")?).ok_or("esa respuesta ya no está")?),
        "chat_clear" => out(chat::clear(&app.db.lock()).map_err(err)?),
        // Lo que recibe el coach: el resumen o, con `about`, lo de esa comida o receta.
        "chat_context" => {
            let (user, about, db): (i64, Option<chat::About>, _) = (arg(v, "userId")?, arg(v, "about")?, app.db.lock());
            out(match about {
                Some(a) => chat::subject(&db, user, &a).map_err(err)?.1,
                None => chat::summary(&db, user).1,
            })
        }
        "get_trend" => get_trend(app, arg(v, "userId")?),
        "get_weekly" => out(weekly::get(&app.db.lock(), arg(v, "userId")?, false).map_err(err)?),
        "weekly_seen" => out(weekly::seen(&app.db.lock(), arg(v, "userId")?, &arg::<String>(v, "monday")?).map_err(err)?),
        "get_report" => out(report::build(&app.db.lock(), arg(v, "userId")?, arg(v, "days")?).map_err(err)?),
        "get_report_name" => out(settings::text(&app.db.lock(), "report-name").unwrap_or_default()),
        "set_report_name" => out(settings::set_text(&app.db.lock(), "report-name", arg::<String>(v, "name")?.trim().chars().take(100).collect::<String>().as_str()).map_err(err)?),
        "get_report_notes" => out(settings::text(&app.db.lock(), "report-notes").unwrap_or_default()),
        "set_report_notes" => out(settings::set_text(&app.db.lock(), "report-notes", &arg::<String>(v, "text")?.chars().take(3000).collect::<String>()).map_err(err)?),
        "get_day_protein" => {
            let (user, db) = (arg(v, "userId")?, app.db.lock());
            let (kcal, protein) = day_target(&db, user).map_err(err)?;
            out(kfitness_core::protein::day(&db, user, Local::now().naive_local(), protein, kcal).map_err(err)?)
        }
        "set_goal_weight" => {
            let (user, w): (i64, Option<f64>) = (arg(v, "userId")?, arg(v, "weight")?);
            if w.is_some_and(|w| !(30.0..=250.0).contains(&w)) {
                return Err("ese peso no parece correcto".into());
            }
            out(settings::set_text(&app.db.lock(), &format!("goal-weight:{user}"), &w.map_or(String::new(), |w| w.to_string())).map_err(err)?)
        }
        "get_scale" => out(get_scale(app)),
        "get_treadmill" => Ok(belt::info(app, arg(v, "userId")?)),
        "get_cameras" => Ok(cameras::info(app)),
        "find_cameras" => out(cameras::find(handle, app, arg(v, "addr")?)?),
        "save_camera" => out(cameras::save(app, arg(v, "id")?, arg(v, "name")?, arg(v, "place")?, arg(v, "view")?)?),
        "remove_camera" => out(cameras::remove(app, &arg::<String>(v, "id")?)?),
        "look_camera" => cameras::look(handle, app, &arg::<String>(v, "id")?, arg(v, "after")?, v["photo"] != false),
        "count_reps" => cameras::count(handle, app, &arg::<String>(v, "exercise")?, &arg::<String>(v, "key")?, arg(v, "run")?, v["record"] == true),
        "camera_app" => cameras::install(),
        "update_camera" => out(cameras::update(app, &arg::<String>(v, "id")?)?),
        "turn_camera" => out(cameras::turn(app, &arg::<String>(v, "id")?, &arg::<String>(v, "how")?)?),
        "flip_camera" => out(cameras::flip(app, &arg::<String>(v, "id")?)?),
        "set_treadmill" => out(belt::set_on(app, arg(v, "on")?)?),
        "belt_preview" => out(belt::preview(app, arg(v, "userId")?, arg(v, "goal")?)?),
        "belt_go" => out(belt::go(handle, app, arg(v, "userId")?, arg(v, "goal")?)?),
        "belt_carry_on" => out(belt::carry_on(handle, app)?),
        "belt_do" => out(belt::guide_do(handle, app, &arg::<String>(v, "what")?)?),
        "get_exercise" => {
            let db = app.db.lock();
            out(serde_json::json!({ "fullscreen": window::wants_fullscreen(&db), "caps": belt::caps(&db), "route": settings::number(&db, "belt_route_off") != Some(1), "ground": belt::on_route(&db), "played": walk::played_counts(&db), "onRoute": kfitness_core::treadmill::on_a_route(&db), "camera": settings::number(&db, "belt_camera") == Some(1), "bike": kfitness_core::injury::bike(&db) }))
        }
        "set_belt_caps" => out(belt::set_caps(&app.db.lock(), arg(v, "caps")?)?),
        "set_belt_ground" => out(settings::set(&app.db.lock(), "belt_flat", !arg::<bool>(v, "on")? as i64).map_err(err)?),
        "set_bike" => {
            kfitness_core::injury::set_bike(&app.db.lock(), arg(v, "on")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "set_route_played" => {
            walk::set_played_counts(&app.db.lock(), arg(v, "on")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "set_belt_on_route" => out(kfitness_core::treadmill::set_on_a_route(&app.db.lock(), arg(v, "on")?).map_err(err)?),
        "set_belt_camera" => out(settings::set(&app.db.lock(), "belt_camera", arg::<bool>(v, "on")? as i64).map_err(err)?),
        "set_belt_route" => out(settings::set(&app.db.lock(), "belt_route_off", !arg::<bool>(v, "on")? as i64).map_err(err)?),
        "set_exercise_fullscreen" => out(settings::set(&app.db.lock(), "exercise_window", !arg::<bool>(v, "on")? as i64).map_err(err)?),
        "answer_walk" => {
            let fix: Option<(i64, f64)> = arg(v, "fix")?;
            out(belt::answer(app, arg(v, "userId")?, arg(v, "ts")?, arg(v, "keep")?, fix)?)
        }
        "get_menu" => out(get_menu(app, arg(v, "userId")?, arg(v, "offset")?)?),
        "menu_choose" | "menu_swap" | "menu_cook" | "menu_skip" | "menu_nobuy" => {
            let (user, day, meal): (i64, String, String) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?);
            let db = app.db.lock();
            let res = match cmd {
                "menu_choose" => menu::choose(&db, user, &day, &meal, arg(v, "on")?),
                "menu_swap" => menu::swap(&db, user, &day, &meal),
                "menu_skip" => menu::skip(&db, user, &day, &meal, arg(v, "on")?),
                "menu_nobuy" => menu::nobuy(&db, user, &day, &meal, arg(v, "on")?),
                _ => menu::cook(&db, user, &day, &meal, arg(v, "on")?),
            };
            drop(db);
            app.together.changed();
            out(res.map_err(err)?)
        }
        "menu_leftovers" => {
            let (user, day, meal): (i64, String, String) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?);
            let to: Option<(String, String)> = match (arg::<Option<String>>(v, "toDay")?, arg::<Option<String>>(v, "toMeal")?) {
                (Some(d), Some(m)) => Some((d, m)),
                _ => None,
            };
            let res = menu::leftovers(&app.db.lock(), user, &day, &meal, to.as_ref().map(|(d, m)| (d.as_str(), m.as_str())));
            app.together.changed();
            out(res.map_err(err)?)
        }
        // La comida y la cena de un día, una por otra.
        "menu_exchange" => {
            let res = menu::exchange(&app.db.lock(), arg(v, "userId")?, &arg::<String>(v, "day")?);
            app.together.changed();
            out(res.map_err(err)?)
        }
        // Una ración de más, para otro día: antes de hacerla («el doble») o después («ha sobrado»).
        "menu_spare" => {
            let (user, day, meal): (i64, String, String) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?);
            out(menu::spare(&app.db.lock(), user, &day, &meal, arg(v, "on")?).map_err(err)?)
        }
        // Sobras (`key`: «día|comida» de la que son): a una comida, o ya no quedan.
        "leftover_use" => {
            let (user, key, day, meal): (i64, String, String, String) = (arg(v, "userId")?, arg(v, "key")?, arg(v, "day")?, arg(v, "meal")?);
            let res = menu::use_leftover(&app.db.lock(), user, &key, &day, &meal);
            app.together.changed();
            out(res.map_err(err)?)
        }
        "leftover_drop" => out(menu::drop_leftover(&app.db.lock(), arg(v, "userId")?, &arg::<String>(v, "key")?).map_err(err)?),
        // Platos por los que cambiar una comida.
        "get_options" => {
            let (user, day, meal): (i64, String, String) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?);
            let db = app.db.lock();
            let (kcal, _) = day_target(&db, user).map_err(err)?;
            out(menu::options(&db, user, &day, &meal, Local::now().naive_local(), kcal).map_err(err)?)
        }
        // Propone otra vez lo que queda de la semana, sin tocar lo elegido.
        "menu_remake" => {
            let (user, offset): (i64, u64) = (arg(v, "userId")?, arg(v, "offset")?);
            let db = app.db.lock();
            let (kcal, _) = day_target(&db, user).map_err(err)?;
            let monday = menu::monday(kfitness_core::walk::today()) + Days::new(offset.min(3) * 7);
            let res = menu::remake(&db, user, monday, Local::now().naive_local(), kcal, now() as u64);
            drop(db);
            app.together.changed();
            out(res.map_err(err)?)
        }
        "menu_set" => {
            let (user, day, meal, recipe): (i64, String, String, String) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?, arg(v, "recipe")?);
            let res = menu::set_recipe(&app.db.lock(), user, &day, &meal, &recipe);
            app.together.changed();
            out(res.map_err(err)?)
        }
        // La receta de una comida, o unas sobras, con algo de más, de menos o en otra cantidad; con `always`, también las próximas veces.
        "menu_adjust" => {
            let (user, day, meal, tweak): (i64, String, String, menu::Tweak) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?, arg(v, "tweak")?);
            let res = menu::adjust(&app.db.lock(), user, &day, &meal, tweak, arg(v, "always")?, kfitness_core::walk::today());
            app.together.changed();
            out(res.map_err(err)?)
        }
        // Cómo se llamaría con ese ajuste, para proponerlo.
        "menu_name" => {
            let (user, day, meal, tweak): (i64, String, String, menu::Tweak) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?, arg(v, "tweak")?);
            out(menu::propose(&app.db.lock(), user, &day, &meal, tweak).map_err(err)?)
        }
        // La receta, otra vez como en el recetario.
        "recipe_plain" => {
            let res = menu::set_always(&app.db.lock(), arg(v, "userId")?, &arg::<String>(v, "recipe")?, None, kfitness_core::walk::today());
            app.together.changed();
            out(res.map_err(err)?)
        }
        "get_dislikes" => {
            let d = menu::dislikes(&app.db.lock(), arg(v, "userId")?).map_err(err)?;
            let foods: std::collections::HashMap<String, String> = menu::foods().into_iter().map(|f| (f.id, f.name)).collect();
            let name = |id: &String, r: bool| if r { menu::recipe(id).map(|x| x.nombre.clone()) } else { foods.get(id).cloned() }.unwrap_or_else(|| id.clone());
            out(serde_json::json!({
                "recipes": d.recipes.iter().map(|i| (i, name(i, true))).collect::<Vec<_>>(),
                "ingredients": d.ingredients.iter().map(|i| (i, name(i, false))).collect::<Vec<_>>(),
            }))
        }
        "set_dislike" => {
            let (user, kind, id, on): (i64, String, String, bool) = (arg(v, "userId")?, arg(v, "kind")?, arg(v, "id")?, arg(v, "on")?);
            let res = menu::dislike(&app.db.lock(), user, &kind, &id, on, kfitness_core::walk::today());
            app.together.changed();
            out(res.map_err(err)?)
        }
        "get_foods" => out(menu::foods()),
        "get_snacks" => out(snacks::load(&app.db.lock())),
        "set_snacks" => out(snacks::save(&app.db.lock(), &arg::<Vec<snacks::Snack>>(v, "snacks")?).map_err(err)?),
        "get_stock" => out(menu::stock(&app.db.lock(), kfitness_core::walk::today()).map_err(err)?),
        "set_stock" => {
            let (key, name, amount): (String, Option<String>, Option<String>) = (arg(v, "key")?, arg(v, "name")?, arg(v, "amount")?);
            let (grams, bought, expires): (Option<f64>, Option<String>, Option<String>) = (arg(v, "grams")?, arg(v, "bought")?, arg(v, "expires")?);
            let db = app.db.lock();
            menu::set_stock(&db, &key, &name.unwrap_or_default(), &amount.unwrap_or_default(), grams, bought, expires).map_err(err)?;
            // Puesto en gramos o en envases: así se enseña después. Sin decirlo (− / +), se queda como estaba.
            if let (Some(item), Some(on)) = (key.strip_prefix("i:"), arg::<Option<bool>>(v, "inGrams")?) {
                menu::stock_in_grams(&db, item, on).map_err(err)?;
            }
            out(())
        }
        "drop_stock" => out(menu::drop_stock(&app.db.lock(), &arg::<String>(v, "key")?).map_err(err)?),
        "get_use_soon" => {
            let (db, user) = (app.db.lock(), arg(v, "userId")?);
            let (kcal, _) = day_target(&db, user).map_err(err)?;
            out(menu::use_up(&db, user, Local::now().naive_local(), kcal).map_err(err)?)
        }
        // La lista de recetas (Comida → Recetas) y las suyas.
        "get_recipes" => {
            let user: i64 = arg(v, "userId")?;
            let db = app.db.lock();
            let (kcal, _) = day_target(&db, user).map_err(err)?;
            out(menu::catalog(&db, user, Local::now().naive_local(), kcal).map_err(err)?)
        }
        "get_my_recipe" => out(menu::get_mine(&app.db.lock(), &arg::<String>(v, "id")?).map_err(err)?),
        "save_recipe" => {
            let (id, recipe): (Option<String>, menu::Mine) = (arg(v, "id")?, arg(v, "recipe")?);
            let res = menu::save_mine(&app.db.lock(), id.as_deref(), recipe);
            app.together.changed();
            out(res.map_err(err)?)
        }
        "drop_recipe" => {
            let res = menu::drop_mine(&app.db.lock(), &arg::<String>(v, "id")?, kfitness_core::walk::today());
            app.together.changed();
            out(res.map_err(err)?)
        }
        // La IA escribe una receta a partir de lo que se cuenta de ella.
        "recipe_draft" => out(ia::DRAFTS.start(arg(v, "text")?)?),
        "recipe_draft_result" => out(ia::DRAFTS.get(arg(v, "id")?).ok_or("esa receta ya no está")?),
        "food_guess" => out(ia::GUESSES.start(handle.clone(), arg(v, "text")?)?),
        "food_guess_result" => out(ia::GUESSES.get(arg(v, "id")?).ok_or("ese cálculo ya no está")?),
        "get_shopping" => out(get_shopping(app, arg(v, "days")?, arg(v, "meals")?)?),
        // Cambiar lo que se compra de algo en la lista: `packs` envases, `null` para quitarlo, o `clear` para volver a lo que diga el menú.
        "set_buy" => out(menu::set_buy(&app.db.lock(), &arg::<String>(v, "item")?, arg(v, "packs")?, arg::<Option<bool>>(v, "grams")?.unwrap_or(false), arg::<Option<bool>>(v, "clear")?.unwrap_or(false), kfitness_core::walk::today()).map_err(err)?),
        // Apuntar algo a mano en la cesta: un alimento (`item`, en `packs` envases o, con `grams`, en gramos) o cualquier
        // otra cosa (`name` y `amount` escrita). `drop_buy` lo quita.
        "add_buy" => out(menu::add_buy(&app.db.lock(), arg::<Option<String>>(v, "item")?.as_deref(), &arg::<Option<String>>(v, "name")?.unwrap_or_default(), arg::<Option<f64>>(v, "packs")?.unwrap_or(0.0), arg::<Option<bool>>(v, "grams")?.unwrap_or(false), &arg::<Option<String>>(v, "amount")?.unwrap_or_default()).map_err(err)?),
        "drop_buy" => out(menu::drop_buy(&app.db.lock(), &arg::<String>(v, "key")?).map_err(err)?),
        "get_to_buy" => out(get_to_buy(app, arg(v, "userId")?, arg::<Option<u64>>(v, "days")?.unwrap_or(3))?),
        "get_basket" => out(menu::basket(&app.db.lock(), Local::now().naive_local()).map_err(err)?),
        "set_have" => {
            let (item, grams): (String, f64) = (arg(v, "item")?, arg(v, "grams")?);
            out(menu::set_have(&app.db.lock(), &item, grams, kfitness_core::walk::today()).map_err(err)?)
        }
        "get_alarm" => out(get_alarm(app)),
        "add_activity" => out(add_activity(app, arg(v, "userId")?, arg(v, "activity")?)?),
        "get_activities" => get_activities(app, arg(v, "userId")?),
        "get_progress" => get_progress(app, arg(v, "userId")?, arg(v, "days")?),
        "get_goals" => out(goals(&app.db.lock(), arg(v, "userId")?)?.into_iter().map(progress::Goal::veiled).collect::<Vec<_>>()),
        "new_goals" => {
            let (user, db) = (arg(v, "userId")?, app.db.lock());
            out(progress::unseen(&db, user, &goals(&db, user)?).map_err(err)?)
        }
        "get_wallet" => out(wallet(&app.db.lock(), arg(v, "userId")?)?),
        "get_shop" => out(rewards::shop(&app.db.lock(), arg(v, "userId")?, kfitness_core::walk::today()).map_err(err)?),
        "get_rewards" => out(rewards::catalog().iter().map(|i| serde_json::json!({ "item": i, "price": rewards::price(i) })).collect::<Vec<_>>()),
        "reward_buy" => {
            let (user, id, db): (i64, String, _) = (arg(v, "userId")?, arg(v, "item")?, app.db.lock());
            let w = wallet(&db, user)?;
            out(rewards::buy(&db, user, &id, now(), &w).map_err(err)?)
        }
        "joker_buy" => {
            let (user, db): (i64, _) = (arg(v, "userId")?, app.db.lock());
            let w = wallet(&db, user)?;
            out(rewards::buy_joker(&db, user, now(), &w).map_err(err)?)
        }
        "reward_hide" => {
            let (user, id, on): (i64, String, bool) = (arg(v, "userId")?, arg(v, "item")?, arg(v, "on")?);
            out(rewards::hide(&app.db.lock(), user, &id, on).map_err(err)?)
        }
        "reward_smash" => out(rewards::smash(&app.db.lock(), arg(v, "userId")?, arg(v, "id")?).map_err(err)?),
        "reward_eat" => out(rewards::eat(&app.db.lock(), arg(v, "userId")?, arg(v, "id")?, now()).map_err(err)?),
        "seen_goals" => out(progress::mark_seen(&app.db.lock(), arg(v, "userId")?, &arg::<Vec<String>>(v, "ids")?).map_err(err)?),
        "get_stretches" => out(stretch::all()),
        // Los que tocan: después de `done` (lo que se acaba de hacer) o, sin él, para hacerlos cuando sea.
        "propose_stretches" => {
            let done: Vec<String> = arg::<Option<Vec<String>>>(v, "done")?.unwrap_or_default();
            let incline: f64 = arg::<Option<f64>>(v, "incline")?.unwrap_or(0.0);
            let done: Vec<_> = done.into_iter().map(|k| (k, incline)).collect();
            out(stretch::for_user(&app.db.lock(), arg(v, "userId")?, &done, walk::today()).map_err(err)?)
        }
        "get_stretch_offer" => out(stretch::offer(&app.db.lock(), arg(v, "userId")?, now()).map_err(err)?),
        "refuse_stretch" => out(stretch::refuse(&app.db.lock(), arg(v, "userId")?, arg(v, "since")?).map_err(err)?),
        "add_stretch" => {
            let seconds: i64 = arg(v, "seconds")?;
            let items: Vec<(String, i64)> = arg(v, "items")?;
            out(stretch::add(&app.db.lock(), arg(v, "userId")?, (now() - seconds).max(today().0), seconds, &items).map_err(err)?)
        }
        "get_stretch_history" => out(stretch::history(&app.db.lock(), arg(v, "userId")?).map_err(err)?),
        "delete_stretch" => out(stretch::delete(&app.db.lock(), arg(v, "userId")?, arg(v, "id")?).map_err(err)?),
        "get_soreness" => out(stretch::sore(&app.db.lock(), arg(v, "userId")?, walk::today()).map_err(err)?),
        "set_soreness" => out(stretch::set_sore(&app.db.lock(), arg(v, "userId")?, walk::today(), &arg::<stretch::Sore>(v, "areas")?).map_err(err)?),
        "get_injuries" => out(injury::view(&app.db.lock(), arg(v, "userId")?, walk::today()).map_err(err)?),
        "set_injury" => out(injury::set(&app.db.lock(), arg(v, "userId")?, walk::today(), &arg::<String>(v, "part")?, arg(v, "pain")?).map_err(err)?),
        "stop_injury" => out(injury::stop(&app.db.lock(), arg(v, "userId")?, walk::today(), &arg::<String>(v, "part")?).map_err(err)?),
        "get_burned" => {
            let live = belt::live_kcal(app);
            out(agenda::burned(&app.db.lock(), arg(v, "userId")?, Local::now().naive_local(), live).map_err(err)?)
        }
        "get_agenda" => out(agenda::get(&app.db.lock(), arg(v, "userId")?, Local::now().naive_local()).map_err(err)?),
        "agenda_do" => {
            let (user, what, id): (i64, String, String) = (arg(v, "userId")?, arg(v, "what")?, arg(v, "id")?);
            let (db, t) = (app.db.lock(), Local::now().naive_local());
            let r = match what.as_str() {
                "later" => agenda::move_to(&db, user, t, &id, arg(v, "at")?),
                "skip" => agenda::skip(&db, user, t, &id, true),
                "unskip" => agenda::skip(&db, user, t, &id, false),
                "go" => agenda::going(&db, user, t, &id),
                "how" => agenda::set_how(&db, user, t, &arg::<String>(v, "how")?),
                "ill" => agenda::ill(&db, user, t, true),
                "well" => agenda::ill(&db, user, t, false),
                "seen" => agenda::seen(&db, user, &id),
                _ => return Err("no se sabe qué hacer".into()),
            };
            drop(db);
            if let Some(w) = handle.get_webview_window("aviso").filter(|_| !["ill", "well", "seen"].contains(&what.as_str())) {
                let _ = w.close();
            }
            out(r.map_err(err)?)
        }
        "set_hour" => out(agenda::set_hour(&app.db.lock(), &arg::<String>(v, "id")?, arg(v, "at")?).map_err(err)?),
        "get_hours" => out(agenda::hours(&app.db.lock())),
        "get_eaten" => {
            let (user, day): (i64, String) = (arg(v, "userId")?, arg(v, "day")?);
            out(agenda::eaten(&app.db.lock(), user, day.parse().map_err(err)?).map_err(err)?)
        }
        "eat" => {
            let (user, meal, name): (i64, String, String) = (arg(v, "userId")?, arg(v, "meal")?, arg(v, "name")?);
            let (kcal, planned, ago): (Option<i64>, bool, i64) = (arg(v, "kcal")?, arg(v, "planned")?, arg(v, "minutesAgo")?);
            if !(0..=24 * 60).contains(&ago) {
                return Err("¿cuándo?".into());
            }
            let db = app.db.lock();
            let ts = now() - ago * 60;
            let mut n = agenda::Amounts { kcal, protein: arg(v, "protein")?, carbs: arg(v, "carbs")?, fat: arg(v, "fat")?, fiber: arg(v, "fiber")? };
            // El plato del menú: lo que lleva sale de su receta.
            if planned && n.protein.is_none() {
                n = agenda::Amounts { kcal, ..planned_amounts(&db, user, walk::day(ts), &meal).unwrap_or_default() };
            }
            let tx = db.unchecked_transaction().map_err(err)?;
            let id = agenda::eat(&tx, user, ts, &meal, &name, n, planned).map_err(err)?;
            agenda::set_detail(&tx, user, id, arg::<Option<String>>(v, "detail")?.as_deref()).map_err(err)?;
            claim(&tx, user, v, id, ts)?;
            // Lo que no es del menú gasta lo de casa, salvo que sea comido fuera o una ración de sobras (`leftover`).
            if !planned {
                let day = walk::day(ts);
                let items: Option<Vec<(String, f64)>> = arg(v, "items")?;
                let (extra, away): (Option<Vec<menu::Extra>>, Option<bool>) = (arg(v, "extra")?, arg(v, "away")?);
                let home = menu::Home::new(items.unwrap_or_default(), extra.unwrap_or_default(), away.unwrap_or(false), arg(v, "leftover")?);
                menu::use_home(&tx, user, id, home, 1.0).map_err(err)?;
                menu::settle(&tx, user, &day.to_string(), &meal).map_err(err)?;
            }
            tx.commit().map_err(err)?;
            out(id)
        }
        // Otra cosa en lugar de la receta: ya comida (`minutesAgo`) o por comer (sin él).
        "menu_other" => {
            let (user, day, meal, custom): (i64, String, String, menu::Custom) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?, arg(v, "custom")?);
            let ago: Option<i64> = arg(v, "minutesAgo")?;
            if ago.is_some_and(|a| !(0..=24 * 60).contains(&a)) {
                return Err("¿cuándo?".into());
            }
            let custom = custom.clean().map_err(err)?;
            let db = app.db.lock();
            let tx = db.unchecked_transaction().map_err(err)?;
            menu::set_custom(&tx, user, &day, &meal, Some(custom.clone())).map_err(err)?;
            rewards::unreserve(&tx, user, &day, &meal).map_err(err)?;
            if ago.is_none() {
                reserve(&tx, user, v, &day, &meal)?;
            }
            if let Some(ago) = ago {
                let ts = now() - ago * 60;
                if walk::day(ts).to_string() != day {
                    return Err("solo se apunta como comido lo de hoy".into());
                }
                let n = agenda::Amounts { kcal: custom.kcal, protein: custom.protein, carbs: custom.carbs, fat: custom.fat, fiber: custom.fiber };
                let id = agenda::eat(&tx, user, ts, &meal, &custom.name, n, false).map_err(err)?;
                agenda::set_detail(&tx, user, id, custom.detail.as_deref()).map_err(err)?;
                claim(&tx, user, v, id, ts)?;
                menu::settle(&tx, user, &day, &meal).map_err(err)?;
            }
            tx.commit().map_err(err)?;
            drop(db);
            app.together.changed();
            out(())
        }
        // Vuelve a la receta: quita la otra cosa y lo apuntado de ella.
        "menu_restore" => {
            let (user, day, meal): (i64, String, String) = (arg(v, "userId")?, arg(v, "day")?, arg(v, "meal")?);
            let db = app.db.lock();
            let tx = db.unchecked_transaction().map_err(err)?;
            menu::set_custom(&tx, user, &day, &meal, None).map_err(err)?;
            rewards::unreserve(&tx, user, &day, &meal).map_err(err)?;
            agenda::uneat_other(&tx, user, day.parse().map_err(err)?, &meal).map_err(err)?;
            tx.commit().map_err(err)?;
            drop(db);
            app.together.changed();
            out(())
        }
        // Corrige lo apuntado (`id`) y, si era otra cosa en lugar de una comida del menú, también esa (`day`, `meal`).
        "fix_eaten" => {
            let (user, food): (i64, menu::Custom) = (arg(v, "userId")?, arg(v, "food")?);
            let (id, day, meal): (Option<i64>, Option<String>, Option<String>) = (arg(v, "id")?, arg(v, "day")?, arg(v, "meal")?);
            let food = food.clean().map_err(err)?;
            let db = app.db.lock();
            let tx = db.unchecked_transaction().map_err(err)?;
            if let (Some(day), Some(meal)) = (&day, &meal) {
                menu::fix_custom(&tx, user, day, meal, food.clone()).map_err(err)?;
            }
            if let Some(id) = id {
                let n = agenda::Amounts { kcal: food.kcal, protein: food.protein, carbs: food.carbs, fat: food.fat, fiber: food.fiber };
                agenda::fix_eaten(&tx, user, id, &food.name, n).map_err(err)?;
                agenda::set_detail(&tx, user, id, food.detail.as_deref()).map_err(err)?;
                menu::use_home(&tx, user, id, menu::Home::new(food.items, food.extra, food.away, None), 1.0).map_err(err)?;
            }
            if let (Some(day), Some(meal)) = (&day, &meal) {
                menu::settle(&tx, user, day, meal).map_err(err)?;
            }
            tx.commit().map_err(err)?;
            drop(db);
            app.together.changed();
            out(())
        }
        "uneat" => out(agenda::uneat(&app.db.lock(), arg(v, "userId")?, arg(v, "id")?).map_err(err)?),
        "get_plan" => out(agenda::week(&app.db.lock(), arg(v, "userId")?, kfitness_core::walk::today()).map_err(err)?),
        "get_voice" => out(voice::load(app)),
        "set_voice" => out(voice::save(app, arg(v, "voice")?).map_err(err)?),
        "assess" => out(plan::assess(&app.db.lock(), arg(v, "userId")?, &arg(v, "answers")?, kfitness_core::walk::today()).map_err(err)?),
        "session_feedback" => {
            let (user, list, feel): (i64, Vec<plan::Did>, i64) = (arg(v, "userId")?, arg(v, "did")?, arg(v, "feel")?);
            out(plan::feedback(&app.db.lock(), user, &list, feel, walk::today()).map_err(err)?)
        }
        "get_history" => out(activity::history(&app.db.lock(), arg(v, "userId")?).map_err(err)?),
        "get_trace" => out(activity::trace(&app.db.lock(), arg(v, "userId")?, arg(v, "id")?).map_err(err)?),
        "delete_activity" => {
            let (user, id): (i64, i64) = (arg(v, "userId")?, arg(v, "id")?);
            let db = app.db.lock();
            activity::delete(&db, user, id).and_then(|()| treadmill::forget(&db, user, id)).map_err(err)?;
            drop(db);
            app.together.changed();
            out(())
        }
        "fix_walk" => {
            let (user, id, seconds, km): (i64, i64, i64, f64) = (arg(v, "userId")?, arg(v, "id")?, arg(v, "seconds")?, arg(v, "km")?);
            let db = app.db.lock();
            activity::fix_walk(&db, user, id, seconds, km * 1000.0).and_then(|()| treadmill::forget(&db, user, id)).map_err(err)?;
            drop(db);
            app.together.changed();
            out(())
        }
        "fix_activity" => {
            let (user, id): (i64, i64) = (arg(v, "userId")?, arg(v, "id")?);
            let (seconds, km, sets): (Option<i64>, Option<f64>, Option<Vec<i32>>) = (arg(v, "seconds")?, arg(v, "km")?, arg(v, "sets")?);
            let db = app.db.lock();
            activity::fix(&db, user, id, seconds, km.map(|k| k * 1000.0), sets).and_then(|()| treadmill::forget(&db, user, id)).map_err(err)?;
            drop(db);
            app.together.changed();
            out(())
        }
        "delete_weight" => {
            db::delete_measurement(&app.db.lock(), arg(v, "id")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "delete_pressure" => {
            pressure::delete(&app.db.lock(), arg(v, "userId")?, arg(v, "ts")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "get_exercises" => out(train::exercises()),
        "get_sessions" => out(train::sessions(&app.db.lock(), arg(v, "userId")?).map_err(err)?),
        "save_session" => {
            let (user, session): (i64, Session) = (arg(v, "userId")?, arg(v, "session")?);
            let id = train::save(&app.db.lock(), user, &session).map_err(err)?;
            app.together.changed();
            out(id)
        }
        "delete_session" => {
            train::delete(&app.db.lock(), arg(v, "userId")?, arg(v, "id")?).map_err(err)?;
            app.together.changed();
            out(())
        }
        "get_route" => get_route(app, arg(v, "userId")?),
        "set_route" => {
            let (user, id): (i64, String) = (arg(v, "userId")?, arg(v, "id")?);
            walk::choose(&app.db.lock(), user, &id).map_err(err)?;
            app.together.changed();
            out(())
        }
        "get_share" => Ok(together::info(app, arg(v, "userId")?)),
        // Vuelve a enviar lo mío a cada grupo y trae lo de los demás, sin esperar.
        "share_refresh" => {
            app.together.changed();
            out(())
        }
        "get_week_together" => Ok(together::week(app, arg(v, "userId")?).map_err(err)?),
        "set_share" => out(set_share(app, arg(v, "userId")?, arg(v, "share")?)?),
        "get_friend" => Ok(together::friend(app, arg(v, "userId")?, &arg::<String>(v, "id")?).map_err(err)?),
        // Dónde vive alguien, elegido aquí porque lo suyo no estaba claro; sin sitio, vuelve a valer lo que manda.
        "set_home_fix" => {
            let (user, id, home): (i64, String, Option<kfitness_core::roads::Home>) = (arg(v, "userId")?, arg(v, "id")?, arg(v, "home")?);
            let db = app.db.lock();
            let mut state = share::state(&db, user);
            match home {
                Some(h) if h.valid() => state.fix.insert(id.to_lowercase(), h),
                Some(_) => return Err("ese sitio no vale".into()),
                None => state.fix.remove(&id.to_lowercase()),
            };
            share::save_state(&db, user, &state).map_err(err)?;
            drop(db);
            app.together.changed();
            out(())
        }
        "cheer" => {
            let to: String = arg(v, "to")?;
            together::cheer(app, &to).map_err(err)?;
            close_cheer_window(handle);
            out(())
        }
        "cheer_seen" => {
            together::close_cheers(app).map_err(err)?;
            close_cheer_window(handle);
            out(())
        }
        // El aviso se va solo: sigue en Hoy.
        "goal_alert" => {
            let db = app.db.lock();
            out(active_user(&db).map_err(err)?.map(|u| logro::alert(&db, u.id)).unwrap_or_default())
        }
        "goal_alert_close" => {
            logro::close(handle, arg::<bool>(v, "open")?);
            out(())
        }
        "cheer_hide" => {
            close_cheer_window(handle);
            out(())
        }
        // Una pantalla que ha fallado: se apunta para poder arreglarlo.
        "ui_error" => {
            log!("pantalla: {}", arg::<String>(v, "text")?.chars().take(600).collect::<String>());
            out(())
        }
        "get_trip" => out(get_trip(app)?),
        "set_trip" => out(trip::set(&app.db.lock(), walk::today(), arg(v, "from")?, arg(v, "until")?).map_err(err)?),
        "stop_trip" => out(trip::stop(&app.db.lock(), walk::today()).map_err(err)?),
        "set_alarm" => out(set_alarm(handle, app, arg(v, "alarm")?)?),
        "test_alarm" => out(wake::start(handle).map_err(err)?),
        "browse_music" => out(wake::browse(&arg::<Option<String>>(v, "dir")?.unwrap_or_default()).map_err(err)?),
        "stop_alarm" => out(stop_alarm(handle, arg(v, "snooze")?)?),
        _ => Err(format!("no existe la orden «{cmd}»")),
    }
}

#[tauri::command]
/// En un hilo aparte, como en la web: alguna espera a internet, y no puede parar la ventana.
async fn api(handle: AppHandle, cmd: String, args: Value) -> Cmd<Value> {
    tauri::async_runtime::spawn_blocking(move || run(&handle, &cmd, &args)).await.map_err(err)?
}

/// Exportar desde la ventana: donde se elija. `None` si se cancela.
#[tauri::command]
async fn export_data(handle: AppHandle) -> Cmd<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || backup::save_as(&handle).map(|p| p.map(|p| p.display().to_string())).map_err(err)).await.map_err(err)?
}

/// Importar, solo desde la ventana: elegir el archivo (y comprobar que vale)…
#[tauri::command]
async fn pick_backup(handle: AppHandle) -> Cmd<Option<backup::Picked>> {
    tauri::async_runtime::spawn_blocking(move || backup::pick(&handle).map_err(err)).await.map_err(err)?
}

/// … y, cuando se confirma, cargarlo.
#[tauri::command]
async fn import_data(handle: AppHandle, path: String) -> Cmd<String> {
    tauri::async_runtime::spawn_blocking(move || backup::import(&handle, std::path::Path::new(&path)).map(|p| p.display().to_string()).map_err(err)).await.map_err(err)?
}

/// Ajustes → IA, solo desde la ventana: uno de los campos es el programa que se arranca, y la web de la red no tiene contraseña.
#[tauri::command]
async fn set_ai(handle: AppHandle, ai: ia::Config) -> Cmd<()> {
    ia::save(&handle.state::<App>().db.lock(), ai).map_err(err)
}

/// Probar la conexión con lo que hay en Ajustes → Coach, aunque no esté guardado.
#[tauri::command]
async fn ai_test(ai: ia::Config) -> Cmd<Vec<ia::Check>> {
    Ok(ia::test(ai).await)
}

/// Los modelos que ofrece un servidor, para elegir en Ajustes → Coach.
#[tauri::command]
async fn ai_models(url: String) -> Cmd<Vec<String>> {
    ia::models(&url).await.map_err(err)
}

/// Mientras habla la voz, en la ventana: la música del PC baja `seconds`; con 0, vuelve.
#[tauri::command]
async fn duck(handle: AppHandle, seconds: f64) -> Cmd<()> {
    tauri::async_runtime::spawn_blocking(move || duck::set(&handle, seconds).map_err(err)).await.map_err(err)?
}

/// La carpeta de las copias automáticas, con el diálogo de Windows.
#[tauri::command]
async fn pick_backup_dir(handle: AppHandle) -> Cmd<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || backup::pick_dir(&handle).map_err(err)).await.map_err(err)?
}

/// Imprimir el informe desde la ventana: se abre su PDF.
#[tauri::command]
async fn report_print(handle: AppHandle, spec: String) -> Cmd<()> {
    tauri::async_runtime::spawn_blocking(move || pdf::print(&handle, &spec).map_err(err)).await.map_err(err)?
}

/// El informe en PDF, desde la ventana: se elige dónde guardarlo.
#[tauri::command]
async fn report_pdf(handle: AppHandle, spec: String) -> Cmd<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || pdf::save_as(&handle, &spec).map_err(err)).await.map_err(err)?
}

/// La ventana oculta del informe ya lo ha pintado.
#[tauri::command]
fn report_ready() {
    pdf::ready();
}

#[tauri::command]
fn get_autostart(handle: AppHandle) -> Cmd<bool> {
    handle.autolaunch().is_enabled().map_err(err)
}

#[tauri::command]
fn set_autostart(handle: AppHandle, on: bool) -> Cmd<()> {
    if test_copy() {
        return Err("es una copia de pruebas: no cambia el arranque con Windows".into());
    }
    let a = handle.autolaunch();
    if on { a.enable() } else { a.disable() }.map_err(err)
}

fn save_sitting(app: &App, ev: Option<sitting::Event>) {
    if let Some(sitting::Event::Ended { start, end }) = ev {
        let db = app.db.lock();
        if let Err(e) = sitting::save(&db, start, end).and_then(|_| settings::set_text(&db, SITTING_NOW, "")) {
            log!("no se pudo guardar el rato sentado: {e:#}");
        }
    }
}

/// El rato sentado en curso, «inicio,último», por si el programa se cierra sin «Salir» (reinicio, apagón).
const SITTING_NOW: &str = "sitting-now";

/// Apunta cada minuto el rato en curso.
fn keep_sitting(app: &App, last_kept: &mut i64) {
    let t = now();
    if t - *last_kept < 60 {
        return;
    }
    *last_kept = t;
    let start = app.tracker.lock().start();
    let text = start.map_or(String::new(), |s| format!("{s},{t}"));
    if let Err(e) = settings::set_text(&app.db.lock(), SITTING_NOW, &text) {
        log!("no se pudo apuntar el rato en curso: {e:#}");
    }
}

/// Al arrancar: sigue el rato que quedó a medias o, si hace rato que se cerró, lo guarda como terminado.
fn restore_sitting(app: &App) {
    let text = settings::text(&app.db.lock(), SITTING_NOW).unwrap_or_default();
    let Some((start, last)) = text.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))) else { return };
    let ev = app.tracker.lock().restore(start, last, now());
    if ev.is_some() {
        save_sitting(app, ev);
    }
}

fn show_main(app: &AppHandle) {
    show_main_at(app, None);
}

/// Abre la ventana en una pantalla: si ya está, se cambia antes de enseñarla; si no, se crea con ella.
pub(crate) fn show_main_at(app: &AppHandle, view: Option<&str>) {
    if let Some(w) = app.get_webview_window("main") {
        if let Some(v) = view {
            let _ = app.emit_to("main", "go", v);
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(view.map_or_else(|| "index.html".into(), |v| format!("index.html#{v}")).into()))
        .title("K-Fitness")
        .inner_size(1320.0, 860.0)
        .min_inner_size(760.0, 560.0)
        .additional_browser_args(BROWSER_ARGS)
        .background_color(tauri::window::Color(23, 73, 77, 255))
        .center()
        .visible(false)
        .build();
    let shown = w.map_err(anyhow::Error::from).and_then(|w| {
        if let Err(e) = window::restore(app, &w) {
            log!("no se pudo colocar la ventana: {e:#}");
        }
        w.show()?;
        Ok(w.set_focus()?)
    });
    if let Err(e) = shown {
        log!("no se pudo abrir la ventana: {e:#}");
    }
}

/// ¿Toca medirse y aún no se ha avisado esta mañana? Desde la hora de estar levantado: el peso cada día, la tensión dos
/// a la semana y la cintura una.
fn measure_due(db: &Connection) -> Result<bool> {
    let t = Local::now();
    let minute = (t.hour() * 60 + t.minute()) as i64;
    let morning = settings::number(db, "morning").unwrap_or(MORNING);
    let today = t.num_days_from_ce() as i64;
    if !(morning..14 * 60).contains(&minute) || settings::number(db, "measure_notified") == Some(today) {
        return Ok(false);
    }
    let Some(user) = active_user(db)? else { return Ok(false) };
    // De viaje no tiene aquí ni el tensiómetro ni la báscula.
    if trip::away(db, walk::today())? {
        return Ok(false);
    }
    let weighed = db::measurements(db)?.iter().any(|m| m.user_id == Some(user.id) && walk::day(m.timestamp) == walk::today());
    let due = !weighed || pressure::due(&pressure::all(db, user.id)?, now()) > 0 || waist::due(&waist::all(db, user.id)?, walk::today());
    if due {
        settings::set(db, "measure_notified", today)?;
    }
    Ok(due)
}

/// Aviso: para levantarse, de la esquina (1) al centro (3); para medirse (0) o hacer ejercicio (4), en la esquina. No
/// quita el foco.
fn show_alert(app: &AppHandle, level: u8) -> Result<()> {
    if let Some(w) = app.get_webview_window("aviso") {
        // `destroy` es inmediato; con `close` la etiqueta seguiría ocupada al crear la siguiente.
        w.destroy()?;
        std::thread::sleep(Duration::from_millis(200));
    }
    let (w, h) = [(470.0, 190.0), (640.0, 270.0), (800.0, 350.0), (560.0, 230.0)][level.clamp(1, 4) as usize - 1];
    let mut b = WebviewWindowBuilder::new(app, "aviso", WebviewUrl::App(format!("index.html#aviso-{level}").into()))
        .title("K-Fitness")
        .inner_size(w, h)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .additional_browser_args(BROWSER_ARGS)
        .background_color(tauri::window::Color(16, 54, 57, 255));
    if let Some(m) = app.primary_monitor()? {
        let k = m.scale_factor();
        let area = m.work_area();
        let (x, y) = (area.position.x as f64 / k, area.position.y as f64 / k);
        let (aw, ah) = (area.size.width as f64 / k, area.size.height as f64 / k);
        b = if level == 3 { b.position(x + (aw - w) / 2.0, y + (ah - h) / 2.0) } else { b.position(x + aw - w - 20.0, y + ah - h - 20.0) };
    }
    b.build()?;
    Ok(())
}

/// Alguien me anima: una ventana aparte, arriba a la derecha, para no tapar ni quitar los demás avisos.
fn show_cheer(app: &AppHandle) -> Result<()> {
    if app.get_webview_window("animo").is_some() {
        return Ok(());
    }
    let (w, h) = (430.0, 150.0);
    let mut b = WebviewWindowBuilder::new(app, "animo", WebviewUrl::App("index.html#aviso-5".into()))
        .title("K-Fitness")
        .inner_size(w, h)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .additional_browser_args(BROWSER_ARGS)
        .background_color(tauri::window::Color(16, 54, 57, 255));
    if let Some(m) = app.primary_monitor()? {
        let k = m.scale_factor();
        let area = m.work_area();
        b = b.position((area.position.x as f64 + area.size.width as f64) / k - w - 20.0, area.position.y as f64 / k + 20.0);
    }
    b.build()?;
    Ok(())
}

/// Para ver un aviso sin esperar: `K-Fitness.exe --aviso=2`. Con 6, los últimos logros que salieron, sin campanitas.
fn show_asked(app: &AppHandle) -> Result<()> {
    match std::env::args().find_map(|a| a.strip_prefix("--aviso=").and_then(|n| n.parse().ok())) {
        None => Ok(()),
        Some(5) => show_cheer(app),
        Some(6) => logro::show(app),
        Some(level) => show_alert(app, level),
    }
}

fn close_cheer_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("animo") {
        let _ = w.close();
    }
}

/// Cuenta el tiempo sentado mientras el programa esté abierto.
fn watch_sitting(app: AppHandle) {
    restore_sitting(app.state::<App>().inner());
    let started = std::time::Instant::now();
    let mut kept = 0;
    loop {
        std::thread::sleep(TICK);
        log::guard(|| look_around(&app, started.elapsed(), &mut kept));
    }
}

/// Una mirada: el rato sentado, y los avisos que toquen.
fn look_around(app: &AppHandle, open: Duration, kept: &mut i64) {
    keep_sitting(app.state::<App>().inner(), kept);
    if let Err(e) = window::remember(app) {
        log!("no se pudo guardar el sitio de la ventana: {e:#}");
    }
    let st = app.state::<App>();
    let (idle, busy) = pc::seen();
    // Jugando con BodyLink no se le pone nada encima del juego (su decisión): ya está andando. Recién abierto, se espera
    // a que BodyLink se conecte y lo diga.
    let playing = st.link.playing() || open < Duration::from_secs(20);
    let quiet = {
        let db = st.db.lock();
        if hands::here() {
            seen_home(&db, "se usa el PC");
        } else if belt::moving(st.inner()) {
            seen_home(&db, "se usa la cinta");
        }
        paused(&db)
    };
    // Lo que toca hacer y a qué hora. Si está ocupado a pantalla completa, jugando o no hay nadie, se espera.
    let free = !quiet && !busy && !playing;
    let plan = free && idle < 300 && {
        let db = st.db.lock();
        active_user(&db).ok().flatten().is_some_and(|u| agenda::notice(&db, u.id, Local::now().naive_local()).ok().flatten().is_some())
    };
    // Los avisos comparten ventana, y el de medirse sale una vez al día: no quita otro que se esté viendo, espera.
    let measure = free && !plan && idle < 60 && app.get_webview_window("aviso").is_none() && measure_due(&st.db.lock()).unwrap_or(false);
    if (plan || measure)
        && let Err(e) = show_alert(app, if plan { 4 } else { 0 })
    {
        log!("no se pudo mostrar el aviso: {e:#}");
    }
    // Con K-Fitness delante no hace falta el aviso (su decisión): ya sale en Hoy, y en la cinta lo dice la voz.
    let front = app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false));
    if front {
        st.together.take_cheer();
    } else if free && (idle < 300 || belt::moving(st.inner())) && st.together.take_cheer()
        && let Err(e) = show_cheer(app)
    {
        log!("no se pudo mostrar el aviso: {e:#}");
    }
    let chair = cameras::chair(st.inner());
    let ev = st.tracker.lock().tick(now(), Seen { idle, busy, quiet, chair, camera: cameras::on_chair(st.inner()), walking: belt::moving(st.inner()) });
    match ev {
        Some(sitting::Event::Alert(level)) => {
            if let Err(e) = show_alert(app, level) {
                log!("no se pudo mostrar el aviso: {e:#}");
            }
        }
        Some(_) => {
            save_sitting(&st, ev);
            // Ya se ha levantado: el aviso sobra.
            if let Some(w) = app.get_webview_window("aviso") {
                let _ = w.close();
            }
        }
        None => {}
    }
}

/// Guarda lo que llega de la báscula.
async fn watch_scale(app: AppHandle, mut rx: tokio::sync::mpsc::UnboundedReceiver<Scale>) {
    while let Some(ev) = rx.recv().await {
        log::guard(|| weighed(&app.state::<App>(), ev));
    }
}

fn weighed(st: &App, ev: Scale) {
    let saved = match &ev {
        Scale::Measured { timestamp, weight, r50, r500 } => db::add_measurement(&st.db.lock(), *timestamp, *weight, *r50, *r500, "live"),
        Scale::Stored { timestamp, weight, r50, r500 } => db::add_measurement(&st.db.lock(), *timestamp, *weight, *r50, *r500, "stored"),
        _ => Ok(None),
    };
    if matches!((&ev, &saved), (Scale::Measured { .. }, Ok(_))) {
        seen_home(&st.db.lock(), "se usa la báscula");
    }
    if matches!(saved, Ok(Some(_))) {
        st.together.changed();
    }
    if let Scale::Error { message } = &ev {
        log!("báscula: {message}");
    }
    if let Err(e) = saved {
        log!("no se pudo guardar la pesada: {e:#}");
        *st.scale.lock() = Scale::Error { message: format!("no se pudo guardar la pesada: {e:#}") };
    } else if !matches!(ev, Scale::Stored { .. }) {
        *st.scale.lock() = ev;
    }
}

/// La primera vez, parte de una copia de los datos de K-Scale. Los originales no se tocan.
fn open_db(dir: &Path) -> Result<Connection> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join("kfitness.db");
    let old = dir.with_file_name("com.kobayashi82.kscale").join("kscale.db");
    if !path.exists() && old.exists() {
        db::copy(&old, &path)?;
    }
    db::open(&path)
}

fn main() {
    pc::mark_start();
    let mut builder = tauri::Builder::default();
    if !test_copy() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![HIDDEN])))
        // Los mapas de la ventana; en la web los da `web.rs`.
        .register_asynchronous_uri_scheme_protocol("mapa", |_, req, res| {
            std::thread::spawn(move || {
                let out = tauri::http::Response::builder();
                let out = match maps::image(req.uri().path(), req.uri().query().unwrap_or("")) {
                    // El origen: el 3D lee los cuadros, no solo los enseña, y para la ventana esto es otro sitio.
                    Some((b, kind)) => out.header("content-type", kind).header("cache-control", "max-age=604800").header("access-control-allow-origin", "*").body(b),
                    None => out.status(204).header("cache-control", "no-store").header("access-control-allow-origin", "*").body(vec![]),
                };
                res.respond(out.expect("respuesta sin nada raro"));
            });
        })
        .setup(|app| {
            // KFITNESS_DATA: otra carpeta de datos, para hacer pruebas.
            let dir = std::env::var_os("KFITNESS_DATA").map_or_else(|| app.path().app_local_data_dir(), |d| Ok(d.into()))?;
            std::fs::create_dir_all(&dir)?;
            log::start(&dir);
            let conn = open_db(&dir).inspect_err(|e| log!("no se pudieron abrir los datos: {e:#}"))?;
            made::load(&conn);
            ia::load(&conn);
            let mut config = Config::default();
            if let Some(limit) = settings::number(&conn, "limit") {
                config.limit = limit;
            }
            let belt = belt::Belt::load(&conn);
            let cameras = cameras::Cameras::load(&conn);
            app.manage(App { belt, cameras, dir, db: Mutex::new(conn), tracker: Mutex::new(Tracker::new(config)), scale: Mutex::new(Scale::Searching), ring: Default::default(), together: Default::default(), routes: Default::default(), link: Default::default(), duck: Default::default(), voices: Default::default() });

            // KFITNESS_PORT: una copia de pruebas con la de verdad abierta. Solo la web: ni icono, ni avisos (salvo con --aviso), ni báscula, ni cinta.
            // Tampoco se conecta con los demás, salvo con KFITNESS_GRUPO: mandaría su tarjeta en lugar de la de verdad.
            if std::env::var_os("KFITNESS_PORT").is_some() {
                tauri::async_runtime::spawn(web::serve(app.handle().clone()));
                if std::env::var_os("KFITNESS_GRUPO").is_some() {
                    tauri::async_runtime::spawn(together::run(app.handle().clone()));
                }
                tauri::async_runtime::spawn(roads::run(app.handle().clone()));
                tauri::async_runtime::spawn(newroute::prepare(app.handle().clone()));
                show_asked(app.handle())?;
                return Ok(());
            }

            duck::recover(&app.state::<App>());
            let open = MenuItem::with_id(app, "open", "Abrir K-Fitness", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().expect("falta el icono").clone())
                .tooltip("K-Fitness")
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => {
                        let app = app.clone();
                        std::thread::spawn(move || show_main(&app));
                    }
                    "quit" => {
                        let st = app.state::<App>();
                        let ended = st.tracker.lock().close(now());
                        save_sitting(&st, ended);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        let app = tray.app_handle().clone();
                        std::thread::spawn(move || show_main(&app));
                    }
                })
                .build(app)?;

            // Si arranca con Windows, que sea este programa, esté donde esté. Si se ha quitado (también desde el
            // Administrador de tareas), no se vuelve a poner.
            let auto = app.autolaunch();
            if !test_copy() && auto.is_enabled().unwrap_or(false) {
                auto.enable().inspect_err(|e| log!("arranque con Windows: {e:#}")).ok();
            }
            if !std::env::args().any(|a| a == HIDDEN) {
                show_main(app.handle());
            }
            show_asked(app.handle())?;
            hands::watch();
            let handle = app.handle().clone();
            std::thread::spawn(move || watch_sitting(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || cameras::watch_chair(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || wake::watch(handle));
            let handle = app.handle().clone();
            std::thread::spawn(move || backup::watch(handle));
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            tauri::async_runtime::spawn(web::serve(app.handle().clone()));
            tauri::async_runtime::spawn(link::serve(app.handle().clone()));
            tauri::async_runtime::spawn(roads::run(app.handle().clone()));
            tauri::async_runtime::spawn(together::run(app.handle().clone()));
            tauri::async_runtime::spawn(logro::run(app.handle().clone()));
            tauri::async_runtime::spawn(newroute::prepare(app.handle().clone()));
            tauri::async_runtime::spawn(voice::record_missing(app.handle().clone()));
            tauri::async_runtime::spawn(scale::watch(tx));
            tauri::async_runtime::spawn(watch_scale(app.handle().clone(), rx));
            tauri::async_runtime::spawn(belt::watch(app.handle().clone()));
            Ok(())
        })
        // Cerrar la ventana la esconde: el programa sigue en la bandeja.
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e
                && w.label() == "main"
            {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![api, alarm_song, voice_clip, open_measure, fit_alert, duck, report_pdf, report_ready, pick_backup_dir, export_data, pick_backup, import_data, window::toggle_fullscreen, window::exercise_fullscreen, get_autostart, set_autostart, set_ai, ai_models, ai_test, report_print])
        .build(tauri::generate_context!())
        .expect("error al arrancar K-Fitness")
        .run(|_, e| {
            // Sin ventanas sigue en la bandeja: solo se sale con «Salir», que trae un código.
            if let RunEvent::ExitRequested { code: None, api, .. } = e {
                api.prevent_exit();
            }
        });
}
