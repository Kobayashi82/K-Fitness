//! El despertador en Windows: ventana, música y volumen.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Result, anyhow};
use chrono::Local;
use kfitness_core::{
    alarm::{self, Action},
    settings,
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::{
    Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender},
    System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
};

use crate::{App, BROWSER_ARGS, now, pc, show_main};

/// Si nadie lo para, se calla solo.
const MAX_RING: i64 = 30 * 60;
const SNOOZE: i64 = 10 * 60;

#[derive(Default)]
pub struct Ring {
    since: Option<i64>,
    /// Volumen y silencio que tenía Windows antes de sonar.
    before: Option<(f32, bool)>,
    songs: Vec<PathBuf>,
}

pub type Ringing = Mutex<Ring>;

fn endpoint() -> Result<IAudioEndpointVolume> {
    // SAFETY: llamadas COM normales; si COM ya estaba iniciado en este hilo, no pasa nada.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        Ok(devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?)
    }
}

/// Pone el volumen y devuelve el que había.
fn set_volume(level: f32, mute: bool) -> Result<(f32, bool)> {
    let v = endpoint()?;
    // SAFETY: `v` es una interfaz válida y el nivel está entre 0 y 1.
    unsafe {
        let before = (v.GetMasterVolumeLevelScalar()?, v.GetMute()?.as_bool());
        v.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null())?;
        v.SetMute(mute, std::ptr::null())?;
        Ok(before)
    }
}

fn songs(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            if depth > 0 {
                songs(&path, depth - 1, out);
            }
        } else if path.extension().is_some_and(|x| ["mp3", "flac", "ogg", "opus", "m4a", "wav"].contains(&x.to_string_lossy().to_lowercase().as_str())) {
            out.push(path);
        }
    }
}

pub fn check_music(dir: &str) -> Result<()> {
    let mut found = Vec::new();
    songs(Path::new(dir), 4, &mut found);
    if dir.is_empty() || !found.is_empty() { Ok(()) } else { Err(anyhow!("no hay música en esa carpeta")) }
}

/// Una canción al azar de la carpeta elegida. La ventana la pide al empezar y cada vez que acaba una.
pub fn song(app: &AppHandle) -> Result<Vec<u8>> {
    let st = app.state::<App>();
    let dir = alarm::load(&st.db.lock().unwrap()).music;
    let mut ring = st.ring.lock().unwrap();
    if ring.songs.is_empty() && !dir.is_empty() {
        songs(Path::new(&dir), 4, &mut ring.songs);
    }
    if ring.songs.is_empty() {
        return Err(anyhow!("no hay música"));
    }
    let seed = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as usize / 100;
    let n = seed % ring.songs.len();
    let path = ring.songs.swap_remove(n);
    drop(ring);
    Ok(std::fs::read(path)?)
}

pub fn start(app: &AppHandle) -> Result<()> {
    let st = app.state::<App>();
    let cfg = alarm::load(&st.db.lock().unwrap());
    {
        let mut ring = st.ring.lock().unwrap();
        if ring.since.is_some() {
            return Ok(());
        }
        ring.since = Some(now());
        ring.songs.clear();
        ring.before = set_volume(cfg.volume as f32 / 100.0, false).inspect_err(|e| eprintln!("volumen: {e:#}")).ok();
    }
    pc::wake_screen();
    WebviewWindowBuilder::new(app, "despertador", WebviewUrl::App("index.html#despertador".into()))
        .title("K-Fitness: despertador")
        .additional_browser_args(BROWSER_ARGS)
        .fullscreen(true)
        .always_on_top(true)
        .background_color(tauri::window::Color(16, 54, 57, 255))
        .build()?;
    Ok(())
}

/// Calla el despertador y deja el volumen como estaba.
pub fn stop(app: &AppHandle, snooze: bool) -> Result<()> {
    let st = app.state::<App>();
    let before = {
        let mut ring = st.ring.lock().unwrap();
        if ring.since.take().is_none() {
            return Ok(());
        }
        ring.songs.clear();
        ring.before.take()
    };
    if let Some(w) = app.get_webview_window("despertador") {
        w.destroy()?;
    }
    if let Some((level, mute)) = before
        && let Err(e) = set_volume(level, mute)
    {
        eprintln!("volumen: {e:#}");
    }
    settings::set(&st.db.lock().unwrap(), "snooze_until", if snooze { now() + SNOOZE } else { 0 })
}

pub fn greet(app: &AppHandle) {
    show_main(app);
    let app = app.clone();
    // La ventana puede estar recién creada: se le da tiempo a cargar.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1200));
        let _ = app.emit_to("main", "go", "dia");
    });
}

/// Empieza el día cuando toca, y vigila la siesta de «10 minutos más».
pub fn watch(app: AppHandle) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        if let Err(e) = step(&app) {
            eprintln!("despertador: {e:#}");
        }
    }
}

fn step(app: &AppHandle) -> Result<()> {
    let st = app.state::<App>();
    let since = st.ring.lock().unwrap().since;
    if let Some(since) = since {
        return if now() - since > MAX_RING { stop(app, false) } else { Ok(()) };
    }
    let (idle, busy) = pc::seen();
    let active = pc::used_since_start() && idle < 10 * 60;
    let action = {
        let db = st.db.lock().unwrap();
        let snooze = settings::number(&db, "snooze_until").unwrap_or(0);
        if snooze > 0 && now() >= snooze {
            settings::set(&db, "snooze_until", 0)?;
            // Si el PC ha estado apagado un buen rato, ya no viene a cuento.
            (now() - snooze < MAX_RING).then_some(Action::Ring)
        } else {
            let local = Local::now().naive_local();
            let action = alarm::load(&db).action(local, alarm::started(&db), active).filter(|a| *a == Action::Ring || !busy);
            if action.is_some() {
                alarm::start_day(&db, local.date())?;
            }
            action
        }
    };
    match action {
        Some(Action::Ring) => start(app),
        Some(Action::Greet) => {
            greet(app);
            Ok(())
        }
        None => Ok(()),
    }
}
