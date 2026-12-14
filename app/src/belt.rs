//! La cinta: lo que se ve en directo y el paseo que se guarda al parar.

use std::{
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    time::Duration,
};

use kfitness_core::{settings, treadmill::{self, Recorder, Seen, Walk}};
use kfitness_devices::treadmill::{self as device, Event};
use rusqlite::Connection;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::{App, Cmd, active_user, err, now, pc, save_sitting};

/// Cada cuántos segundos se guarda el paseo en curso, por si el programa se cierra.
const SAVE: i64 = 10;

#[derive(Default)]
pub struct Belt {
    on: Arc<AtomicBool>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    connected: bool,
    recorder: Recorder,
    saved: i64,
}

impl Belt {
    pub fn load(db: &Connection) -> Self {
        let recorder = settings::text(db, "treadmill").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Self { on: Arc::new((settings::number(db, "treadmill_off") != Some(1)).into()), state: Mutex::new(State { recorder, ..State::default() }) }
    }
}

pub fn info(app: &App, user: i64) -> Value {
    let done = treadmill::pending(&app.db.lock().unwrap(), user);
    let on = app.belt.on.load(Ordering::Relaxed);
    let s = app.belt.state.lock().unwrap();
    json!({ "on": on, "connected": s.connected, "walk": s.recorder.walk, "done": done })
}

/// Suelta la cinta para que la use otro programa, o la vuelve a coger.
pub fn set_on(app: &App, on: bool) -> Cmd<()> {
    settings::set(&app.db.lock().unwrap(), "treadmill_off", !on as i64).map_err(err)?;
    app.belt.on.store(on, Ordering::Relaxed);
    Ok(())
}

pub fn answer(app: &App, user: i64, ts: i64, keep: bool, fix: Option<(i64, f64)>) -> Cmd<()> {
    treadmill::answer(&app.db.lock().unwrap(), user, ts, keep, fix).map_err(err)?;
    app.together.changed();
    Ok(())
}

pub async fn watch(handle: AppHandle) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let on = handle.state::<App>().belt.on.clone();
    tauri::async_runtime::spawn(async move { device::watch(tx, &on).await });
    loop {
        let app = handle.state::<App>();
        match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await {
            Ok(Some(ev)) => step(&handle, &app, Some(ev)),
            Ok(None) => return,
            Err(_) => step(&handle, &app, None),
        }
    }
}

fn step(handle: &AppHandle, app: &App, ev: Option<Event>) {
    let t = now();
    let idle = pc::seen().0;
    let (ended, moving, save) = {
        let mut s = app.belt.state.lock().unwrap();
        let had = s.recorder.walk.is_some();
        let (ended, moving) = match ev {
            Some(Event::Data(d)) => {
                let seen = Seen { speed: d.speed, incline: d.incline, meters: d.meters, seconds: d.seconds, kcal: d.kcal, pulse: d.pulse, idle };
                // Tocando el PC no está andando, o lo hace sin levantarse de él: la cuenta de la silla sigue.
                (s.recorder.feed(t, seen), d.speed > 0.0 && d.seconds >= 10 && idle >= 15)
            }
            other => {
                if let Some(e) = other {
                    s.connected = matches!(e, Event::Connected);
                }
                (s.recorder.tick(t), false)
            }
        };
        let has = s.recorder.walk.is_some();
        let save = (had != has || ended.is_some() || (has && t - s.saved >= SAVE)).then(|| serde_json::to_string(&s.recorder));
        if save.is_some() {
            s.saved = t;
        }
        (ended, moving, save)
    };
    // Primero el paseo y luego el estado: si se cerrara en medio, se repetiría antes que perderse.
    if let Some(w) = ended {
        finish(app, &w);
    }
    if let Some(Ok(text)) = save
        && let Err(e) = settings::set_text(&app.db.lock().unwrap(), "treadmill", &text)
    {
        eprintln!("no se pudo guardar el paseo en curso: {e:#}");
    }
    if moving {
        let up = app.tracker.lock().unwrap().stood(t);
        if up.is_some() {
            save_sitting(app, up);
            if let Some(w) = handle.get_webview_window("aviso") {
                let _ = w.close();
            }
        }
    }
}

fn finish(app: &App, w: &Walk) {
    let db = app.db.lock().unwrap();
    let saved = active_user(&db).and_then(|u| u.map_or(Ok(()), |u| treadmill::record(&db, u.id, w)));
    drop(db);
    match saved {
        Ok(()) => app.together.changed(),
        Err(e) => eprintln!("no se pudo guardar el paseo: {e:#}"),
    }
}
