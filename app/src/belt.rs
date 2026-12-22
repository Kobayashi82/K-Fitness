//! La cinta: lo que se ve en directo, la sesión guiada y el paseo que se guarda al parar.

use std::{
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    time::Duration,
};

use anyhow::Result;
use kfitness_core::{
    db,
    guide::{self, Caps, Goal, Guide, State as Stage},
    injury::{self, Ease}, relief, settings, walk,
    treadmill::{self, Phase, Recorder, Seen, Walk},
};
use kfitness_devices::treadmill::{self as device, Event};
use rusqlite::Connection;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc::UnboundedSender;

use crate::{App, Cmd, cameras, active_user, err, now, show_main, window};

/// Cada cuántos segundos se guarda lo que está en curso, por si el programa se cierra.
const SAVE: i64 = 10;
/// En pausa tantos milisegundos, se quita la pantalla completa: se habrá ido.
const AWAY: i64 = 15 * 60_000;

#[derive(Default)]
pub struct Belt {
    on: Arc<AtomicBool>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    connected: bool,
    recorder: Recorder,
    guide: Option<Guide>,
    orders: Option<UnboundedSender<device::Order>>,
    /// Se ha dejado para luego: al arrancar la cinta, la sesión vuelve a salir en la ventana.
    away: bool,
    /// Lo último que ha marcado, para los programas del enlace.
    last: Option<device::Data>,
    /// Lo que ve la cámara de la cinta, si la hay.
    walking: Option<bool>,
    saved: i64,
}

fn read<T: serde::de::DeserializeOwned>(db: &Connection, key: &str) -> Option<T> {
    serde_json::from_str(&settings::text(db, key)?).ok()
}

fn millis() -> i64 {
    chrono::Local::now().timestamp_millis()
}

impl Belt {
    pub fn load(db: &Connection) -> Self {
        let state = State { recorder: read(db, "treadmill").unwrap_or_default(), guide: read(db, "guide").unwrap_or_default(), away: true, ..State::default() };
        Self { on: Arc::new((settings::number(db, "treadmill_off") != Some(1)).into()), state: Mutex::new(state) }
    }
}

/// Calorías de lo que se está andando, aún sin guardar.
pub fn live_kcal(app: &App) -> f64 {
    app.belt.state.lock().unwrap().recorder.walk.as_ref().map_or(0.0, |w| w.kcal)
}

/// ¿Se está andando en la cinta ahora mismo?
pub fn moving(app: &App) -> bool {
    app.belt.state.lock().unwrap().recorder.walk.as_ref().is_some_and(|w| w.speed > 0.0)
}

/// Una sesión cortada antes de acabar y ya cerrada: se puede seguir el mismo día donde se dejó.
#[derive(serde::Serialize, serde::Deserialize)]
struct Left {
    day: String,
    guide: Guide,
}

fn left(db: &Connection) -> Option<Guide> {
    read::<Left>(db, "guide-left").filter(|l| l.day == walk::today().to_string()).map(|l| l.guide)
}

fn forget_left(db: &Connection) {
    if settings::text(db, "guide-left").is_some_and(|t| t != "null") && let Err(e) = settings::set_text(db, "guide-left", "null") {
        eprintln!("no se pudo olvidar la sesión a medias: {e:#}");
    }
}

/// «Sigue donde lo dejaste»: vuelve la sesión cortada hoy, con lo andado y el tramo en que iba.
pub fn carry_on(handle: &AppHandle, app: &App) -> Cmd<()> {
    if !app.belt.on.load(Ordering::Relaxed) {
        return Err("la lectura de la cinta está desactivada en Ajustes".into());
    }
    let mut g = left(&app.db.lock().unwrap()).ok_or("ya no está la sesión de antes")?;
    g.reopen(millis());
    {
        let mut s = app.belt.state.lock().unwrap();
        if s.guide.as_ref().is_some_and(Guide::active) {
            return Err("ya hay una sesión en marcha".into());
        }
        s.guide = Some(g.clone());
        s.away = false;
    }
    forget_left(&app.db.lock().unwrap());
    keep(app, Some(&g));
    stage(handle, app);
    Ok(())
}

pub fn info(app: &App, user: i64) -> Value {
    let (done, before) = {
        let db = app.db.lock().unwrap();
        (treadmill::pending(&db, user), left(&db))
    };
    let left = before.map(|g| json!({ "title": g.title, "goal": g.goal, "parts": g.real(), "part": g.part, "within": g.within(), "seconds": g.seconds, "meters": g.meters, "progress": g.progress() }));
    let on = app.belt.on.load(Ordering::Relaxed);
    let s = app.belt.state.lock().unwrap();
    let guide = s.guide.as_ref().map(|g| {
        let usual = g.usual();
        json!({
            "title": g.title, "goal": g.goal, "parts": g.real(), "state": g.state, "part": g.part, "left": g.part_left(), "progress": g.progress(), "within": g.within(),
            "seconds": g.seconds, "meters": g.meters, "kcal": g.kcal, "ground": g.ground, "moreSpeed": g.more_speed, "moreIncline": g.more_incline, "usualSpeed": usual.0, "usualIncline": usual.1, "cool": g.cool_left(), "complete": g.complete,
        })
    });
    json!({ "on": on, "connected": s.connected, "walk": s.recorder.walk, "done": done, "guide": guide, "walking": s.walking, "left": left })
}

/// Para el enlace: si está conectada, lo último que ha marcado y si hay una sesión guiada que la está llevando.
pub fn link_state(app: &App) -> (bool, Option<device::Data>, bool) {
    let s = app.belt.state.lock().unwrap();
    (s.connected, s.last, s.guide.as_ref().is_some_and(|g| matches!(g.state, Stage::Waiting | Stage::Taking | Stage::Going | Stage::Cooling | Stage::Paused)))
}

/// Una orden de otro programa (el enlace). Las comprobaciones las hace quien la manda.
pub fn order(app: &App, o: device::Order) -> Cmd<()> {
    let s = app.belt.state.lock().unwrap();
    if !s.connected {
        return Err("la cinta no está conectada".into());
    }
    s.orders.as_ref().ok_or("la cinta no está lista")?.send(o).map_err(|_| "la cinta no está lista".to_string())
}

/// Suelta la cinta para que la use otro programa, o la vuelve a coger.
pub fn set_on(app: &App, on: bool) -> Cmd<()> {
    if !on && app.belt.state.lock().unwrap().guide.as_ref().is_some_and(|g| matches!(g.state, Stage::Taking | Stage::Going | Stage::Cooling | Stage::Ending)) {
        return Err("hay una sesión en marcha: termínala antes".into());
    }
    settings::set(&app.db.lock().unwrap(), "treadmill_off", !on as i64).map_err(err)?;
    app.belt.on.store(on, Ordering::Relaxed);
    Ok(())
}

pub fn answer(app: &App, user: i64, ts: i64, keep: bool, fix: Option<(i64, f64)>) -> Cmd<()> {
    treadmill::answer(&app.db.lock().unwrap(), user, ts, keep, fix).map_err(err)?;
    app.together.changed();
    Ok(())
}

pub fn caps(db: &Connection) -> Caps {
    read(db, "belt-caps").unwrap_or_default()
}

pub fn set_caps(db: &Connection, c: Caps) -> Cmd<()> {
    if !(3.0..=12.0).contains(&c.speed) || !(0.0..=15.0).contains(&c.incline) || !(0.0..=15.0).contains(&c.route) || !(5.0..=12.0).contains(&c.run) {
        return Err("la velocidad va de 3 a 12 km/h, y la inclinación, de 0 a 15 %".into());
    }
    settings::set_text(db, "belt-caps", &serde_json::to_string(&c).map_err(err)?).map_err(err)
}

/// ¿Las cuestas son las de la ruta?
pub fn on_route(db: &Connection) -> bool {
    settings::number(db, "belt_flat") != Some(1)
}

/// Cómo sería la sesión, sin empezarla.
pub fn preview(app: &App, user: i64, goal: Goal) -> Cmd<Guide> {
    let db = app.db.lock().unwrap();
    // Con una lesión, ni cuestas ni ratos rápidos, ni correr si no le conviene.
    let hurt = injury::hurt(&db, user, walk::today()).map_err(err)?;
    let (level, caps) = guide::careful(guide::level(&db, user), caps(&db), hurt.belt());
    let goal = Goal { run: goal.run && hurt.cardio().0.contains(&"run"), ..goal };
    let t = millis();
    let route = walk::current(&db, user);
    let km = walk::progress(&walk::all(&db, user).map_err(err)?).get(route.id.as_str()).copied().unwrap_or(0.0);
    if on_route(&db) && treadmill::on_a_route(&db) && km < route.len() {
        guide::build_on(&level, caps, goal, t, &route.name, |m| relief::grade(&route.id, km + m / 1000.0)).map_err(err)
    } else {
        guide::build(&level, caps, goal, t).map_err(err)
    }
}

fn keep(app: &App, g: Option<&Guide>) {
    let saved = serde_json::to_string(&g).map_err(Into::into).and_then(|t| settings::set_text(&app.db.lock().unwrap(), "guide", &t));
    if let Err(e) = saved {
        eprintln!("no se pudo guardar la sesión: {e:#}");
    }
}

/// «Vamos»: desde aquí, cuando la persona arranque la cinta, la lleva la app.
pub fn go(handle: &AppHandle, app: &App, user: i64, goal: Goal) -> Cmd<()> {
    if !app.belt.on.load(Ordering::Relaxed) {
        return Err("la lectura de la cinta está desactivada en Ajustes".into());
    }
    let g = preview(app, user, goal)?;
    // Empezar otra deja la de antes.
    forget_left(&app.db.lock().unwrap());
    {
        let mut s = app.belt.state.lock().unwrap();
        if s.guide.as_ref().is_some_and(Guide::active) {
            return Err("ya hay una sesión en marcha".into());
        }
        s.guide = Some(g.clone());
        s.away = false;
    }
    keep(app, Some(&g));
    stage(handle, app);
    Ok(())
}

/// Pone la sesión en la ventana del PC, aunque se haya pedido desde el móvil.
fn stage(handle: &AppHandle, app: &App) {
    if window::wants_fullscreen(&app.db.lock().unwrap()) {
        let handle = handle.clone();
        std::thread::spawn(move || {
            show_main(&handle);
            let _ = handle.emit_to("main", "go", "cinta");
            window::exercise(&handle, true);
        });
    }
}

/// `resume`: seguir con la que se quedó a medias. `later`: dejarla para luego. `end`: terminar ya. `close`: quitar la terminada.
pub fn guide_do(handle: &AppHandle, app: &App, what: &str) -> Cmd<()> {
    let t = millis();
    let mut cut = None;
    let (g, early) = {
        let mut s = app.belt.state.lock().unwrap();
        let Some(g) = s.guide.as_mut() else { return Ok(()) };
        let before = g.state;
        match what {
            "resume" => g.resume(t),
            "reopen" => g.reopen(t),
            "plan" => g.as_planned(),
            "later" => s.away = true,
            "end" => g.end(t),
            "close" if !g.active() => {
                // Cortada antes de acabar: se guarda (fuera del cerrojo) para seguirla hoy donde se dejó.
                if g.state == Stage::Done && !g.complete && g.seconds >= 30.0 {
                    cut = Some(Left { day: walk::today().to_string(), guide: g.clone() });
                }
                s.guide = None;
            }
            _ => return Err("la sesión sigue en marcha".into()),
        }
        let early = s.guide.as_ref().is_some_and(|g| g.state == Stage::Done) && before != Stage::Done;
        (s.guide.clone(), early)
    };
    if early && let Some(g) = &g {
        learn(app, g);
    }
    if let Some(left) = cut
        && let Err(e) = serde_json::to_string(&left).map_err(Into::into).and_then(|t| settings::set_text(&app.db.lock().unwrap(), "guide-left", &t))
    {
        eprintln!("no se pudo guardar la sesión a medias: {e:#}");
    }
    keep(app, g.as_ref());
    // Al terminarla, la ventana se queda con el resumen; se cierra al cerrarlo, al dejarla para luego o si se queda de otro día.
    if what == "resume" || what == "reopen" {
        stage(handle, app);
    } else if what == "later" || g.as_ref().is_none_or(|g| g.state == Stage::Parked) {
        window::exercise(handle, false);
    }
    Ok(())
}

fn learn(app: &App, g: &Guide) {
    // Sin haber andado no se aprende nada; y una ya terminada y seguida luego, solo la primera vez.
    if g.seconds < 60.0 || g.learned {
        return;
    }
    let db = app.db.lock().unwrap();
    let learn = |id| match injury::hurt(&db, id, walk::today())?.belt() {
        Ease::None => guide::learn(&db, id, g),
        // Lo que se hace con cuidado no dice cómo va cuando está bien.
        _ => Ok(()),
    };
    if let Err(e) = active_user(&db).and_then(|u| u.map_or(Ok(()), |u| learn(u.id))) {
        eprintln!("no se pudo ajustar el nivel de la cinta: {e:#}");
    }
}

pub async fn watch(handle: AppHandle) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let (orders, orders_rx) = tokio::sync::mpsc::unbounded_channel();
    let on = {
        let app = handle.state::<App>();
        app.belt.state.lock().unwrap().orders = Some(orders);
        app.belt.on.clone()
    };
    tauri::async_runtime::spawn(async move { device::watch(tx, orders_rx, &on).await });
    loop {
        let app = handle.state::<App>();
        expire(&app);
        match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await {
            Ok(Some(ev)) => step(&handle, &app, Some(ev)),
            Ok(None) => return,
            Err(_) => step(&handle, &app, None),
        }
    }
}

/// Una sesión que quedó a medias otro día ya no se sigue: al cambiar de día se aparca, y aquí se da por terminada con
/// lo andado y deja de salir.
fn expire(app: &App) {
    let ms = millis();
    let old = {
        let mut s = app.belt.state.lock().unwrap();
        let stale = s.guide.as_ref().is_some_and(|g| g.state == Stage::Parked);
        if !stale || s.recorder.walk.is_some() {
            return;
        }
        s.guide.take()
    };
    if let Some(mut g) = old {
        if g.state != Stage::Done {
            g.end(ms);
            learn(app, &g);
        }
        keep(app, None);
    }
}

fn step(handle: &AppHandle, app: &App, ev: Option<Event>) {
    let (t, ms) = (now(), millis());
    let weight = {
        let db = app.db.lock().unwrap();
        // Sin ninguna pesada, uno corriente: mejor que nada.
        active_user(&db).ok().flatten().and_then(|u| db::last_weight(&db, u.id).ok().flatten()).unwrap_or(70.0)
    };
    // Si una cámara ve la cinta y el ajuste lo pide, manda ella: la banda se mueve igual sin nadie encima. Apagado (lo normal
    // desde 2026-12-21: con poca luz dejó sin contar 15 minutos), cuenta lo que marca la cinta.
    let moving = matches!(&ev, Some(Event::Data(d)) if matches!(d.phase, device::Phase::Running | device::Phase::Stopping));
    let camera = settings::number(&app.db.lock().unwrap(), "belt_camera") == Some(1);
    let seen_walking = (moving && camera).then(|| cameras::walking(handle, app)).flatten();
    let mut s = app.belt.state.lock().unwrap();
    s.walking = seen_walking;
    let had = s.recorder.walk.is_some();
    let stage = s.guide.as_ref().map(|g| g.state);
    let ended = match ev {
        Some(Event::Data(d)) => {
            s.last = Some(d);
            app.link.treadmill(&d);
            if moving {
                app.link.steps(seen_walking);
            }
            let phase = match d.phase {
                device::Phase::Idle => Phase::Idle,
                device::Phase::Running | device::Phase::Stopping => Phase::Moving,
                device::Phase::Countdown | device::Phase::Paused | device::Phase::Fault => Phase::Held,
            };
            let seen = Seen { phase, speed: d.speed, incline: d.incline, meters: d.meters, seconds: d.seconds, pulse: d.pulse, weight, playing: app.link.playing(), alone: seen_walking == Some(false) };
            // Mientras frena no se le manda nada: alguien la ha parado.
            let braking = d.phase == device::Phase::Stopping;
            let for_guide = if braking { Seen { phase: Phase::Held, ..seen } } else { seen };
            let order = s.guide.as_mut().and_then(|g| g.feed(ms, for_guide)).map(|o| match o {
                guide::Order::Set { speed, incline } => device::Order::Set { speed, incline },
                guide::Order::Stop => device::Order::Stop,
            });
            if let (Some(o), Some(tx)) = (order, &s.orders) {
                let _ = tx.send(o);
            }
            s.recorder.feed(t, seen)
        }
        other => {
            if let Some(e) = other {
                s.connected = matches!(e, Event::Connected);
                if !s.connected {
                    s.last = None;
                }
                app.link.connected(s.connected);
            }
            if let Some(g) = s.guide.as_mut() {
                g.idle(ms);
            }
            s.recorder.tick(t)
        }
    };
    let has = s.recorder.walk.is_some();
    let state = s.guide.as_ref().map(|g| g.state);
    let changed = state != stage;
    let mut back = false;
    let mut leave = false;
    if changed && state == Some(Stage::Taking) {
        back = std::mem::take(&mut s.away);
    } else if !s.away && s.guide.as_ref().is_some_and(|g| g.state == Stage::Paused && ms - g.since > AWAY) {
        (s.away, leave) = (true, true);
    }
    let save = had != has || ended.is_some() || changed || (t - s.saved >= SAVE && (has || s.guide.as_ref().is_some_and(Guide::active)));
    let copy = save.then(|| {
        s.saved = t;
        (serde_json::to_string(&s.recorder), s.guide.clone())
    });
    let guided = ended.as_ref().is_some_and(|w| s.guide.as_ref().is_some_and(|g| g.covers(w.start * 1000)));
    drop(s);
    if back {
        self::stage(handle, app);
    } else if leave {
        window::exercise(handle, false);
    }
    // Primero el paseo y luego el estado: si se cerrara en medio, se repetiría antes que perderse.
    if let Some(w) = ended {
        finish(app, &w, !guided);
    }
    let Some((recorder, guide)) = copy else { return };
    if let Err(e) = recorder.map_err(Into::into).and_then(|r| settings::set_text(&app.db.lock().unwrap(), "treadmill", &r)) {
        eprintln!("no se pudo guardar el paseo en curso: {e:#}");
    }
    keep(app, guide.as_ref());
    if changed && let Some(g) = guide.as_ref().filter(|g| g.state == Stage::Done) {
        learn(app, g);
    }
}

fn finish(app: &App, w: &Walk, notice: bool) {
    let db = app.db.lock().unwrap();
    let saved: Result<()> = active_user(&db).and_then(|u| u.map_or(Ok(()), |u| treadmill::record(&db, u.id, w, notice)));
    drop(db);
    match saved {
        Ok(()) => app.together.changed(),
        Err(e) => eprintln!("no se pudo guardar el paseo: {e:#}"),
    }
}
