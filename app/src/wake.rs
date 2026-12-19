//! El despertador en Windows: ventana, música y volumen.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Result, anyhow};
use chrono::{Local, Timelike};
use serde::Serialize;
use kfitness_core::{
    alarm::{self, Action},
    settings, trip, walk,
};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::{
    Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender},
    System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
};

use crate::{App, BROWSER_ARGS, now, pc};

/// Si nadie lo para, se calla solo.
const MAX_RING: i64 = 30 * 60;
const SNOOZE: i64 = 10 * 60;

#[derive(Default)]
pub struct Ring {
    since: Option<i64>,
    /// Volumen y silencio que tenía Windows antes de sonar.
    before: Option<(f32, bool)>,
    /// Lo que queda por sonar esta vez: todas las canciones de la lista, las de las carpetas y las sueltas.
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

const MUSIC: [&str; 6] = ["mp3", "flac", "ogg", "opus", "m4a", "wav"];

fn is_song(path: &Path) -> bool {
    path.extension().is_some_and(|x| MUSIC.contains(&x.to_string_lossy().to_lowercase().as_str()))
}

fn songs(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            if depth > 0 {
                songs(&path, depth - 1, out);
            }
        } else if is_song(&path) {
            out.push(path);
        }
    }
}

/// Las canciones de una carpeta, o la canción suelta.
fn songs_of(entry: &str) -> Vec<PathBuf> {
    let path = Path::new(entry);
    if path.is_file() {
        return if is_song(path) { vec![path.to_path_buf()] } else { Vec::new() };
    }
    let mut found = Vec::new();
    songs(path, 4, &mut found);
    found
}

pub fn check_music(list: &[String]) -> Result<()> {
    match list.iter().find(|m| !m.trim().is_empty() && songs_of(m.trim().trim_matches('"').trim()).is_empty()) {
        Some(m) => Err(anyhow!("no hay música en «{}»", m.trim())),
        None => Ok(()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    path: String,
    folder: bool,
    songs: usize,
}

/// Lo que hay en la lista, con las canciones de cada cosa (0 si ya no está).
pub fn sources(list: &[String]) -> Vec<Source> {
    list.iter().map(|m| Source { path: m.clone(), folder: !Path::new(m).is_file(), songs: songs_of(m).len() }).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    /// Vacío: la lista de discos.
    path: String,
    parent: Option<String>,
    folders: Vec<String>,
    songs: Vec<String>,
}

/// Para elegir carpetas y canciones desde la ventana o el móvil: solo carpetas y música, nada más.
pub fn browse(dir: &str) -> Result<Folder> {
    let dir = dir.trim().trim_matches('"').trim().replace('/', "\\");
    if dir.is_empty() {
        let folders = (b'A'..=b'Z').map(|c| format!("{}:\\", c as char)).filter(|d| Path::new(d).is_dir()).collect();
        return Ok(Folder { path: String::new(), parent: None, folders, songs: Vec::new() });
    }
    let path = Path::new(&dir);
    let entries = std::fs::read_dir(path).map_err(|_| anyhow!("no se puede abrir «{dir}»"))?;
    let (mut folders, mut found) = (Vec::new(), Vec::new());
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = e.path();
        if path.is_dir() {
            if !name.starts_with(['.', '$']) && name != "System Volume Information" {
                folders.push(name);
            }
        } else if is_song(&path) {
            found.push(name);
        }
    }
    let key = |s: &String| s.to_lowercase();
    folders.sort_by_key(key);
    found.sort_by_key(key);
    let parent = Some(path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
    Ok(Folder { path: path.to_string_lossy().into_owned(), parent, folders, songs: found })
}

/// Un número al azar menor que `n`.
fn random(n: usize) -> usize {
    let mut x = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    // SplitMix64: los nanosegundos solos se parecen mucho entre una llamada y la siguiente.
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) % n as u64) as usize
}

/// Una canción al azar entre todas, las de las carpetas y las sueltas, todas con las mismas posibilidades. Mientras suena
/// no se repite ninguna; otro día puede volver a salir la misma. La ventana la pide al empezar y al acabar cada una.
pub fn song(app: &AppHandle) -> Result<Vec<u8>> {
    let st = app.state::<App>();
    let list = alarm::load(&st.db.lock().unwrap()).music;
    let mut ring = st.ring.lock().unwrap();
    if ring.songs.is_empty() {
        ring.songs = all_songs(&list);
    }
    let path = pick(&mut ring.songs).ok_or_else(|| anyhow!("no hay música"))?;
    drop(ring);
    Ok(std::fs::read(path)?)
}

/// Todas las canciones de la lista, sin contar dos veces una que esté también dentro de una carpeta de la lista.
fn all_songs(list: &[String]) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    list.iter().flat_map(|m| songs_of(m)).filter(|p| seen.insert(p.to_string_lossy().to_lowercase().replace('/', "\\"))).collect()
}

fn pick(songs: &mut Vec<PathBuf>) -> Option<PathBuf> {
    (!songs.is_empty()).then(|| songs.swap_remove(random(songs.len())))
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

/// Buenos días: la ventana se abre ya en el resumen del día, sin pasar por Hoy.
pub fn greet(app: &AppHandle) {
    crate::show_main_at(app, Some("dia"));
}

/// ¿Ha dormido? Hoy (desde las 5:00) ha pasado 3 horas o más sin tocar el PC, o lo ha encendido después de las 5.
fn slept(idle: i64) -> bool {
    static SLEPT: std::sync::Mutex<Option<chrono::NaiveDate>> = std::sync::Mutex::new(None);
    let today = kfitness_core::walk::today();
    let mut s = SLEPT.lock().unwrap();
    // El encendido cuenta si ha sido hoy, ya pasadas las 5.
    let booted_today = pc::just_booted() && chrono::Local::now().naive_local().hour() >= kfitness_core::walk::DAY_START_HOUR;
    if idle >= alarm::SLEEP || booted_today {
        *s = Some(today);
    }
    *s == Some(today)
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
    let pc = alarm::Pc { idle: pc::used_since_start().then_some(idle), fresh: pc::just_booted(), slept: slept(idle) };
    let action = {
        let db = st.db.lock().unwrap();
        let snooze = settings::number(&db, "snooze_until").unwrap_or(0);
        if snooze > 0 && now() >= snooze {
            settings::set(&db, "snooze_until", 0)?;
            // Si el PC ha estado apagado un buen rato, ya no viene a cuento.
            (now() - snooze < MAX_RING).then_some(Action::Ring)
        } else {
            let local = Local::now().naive_local();
            let mut cfg = alarm::load(&db);
            // De viaje no suena, desde el día siguiente al de salida.
            cfg.enabled &= !trip::now(&db, walk::today())?.is_some_and(|t| t.silent(walk::today()));
            let action = cfg.action(local, alarm::started(&db), pc).filter(|a| *a == Action::Ring || !busy);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn songs() -> Vec<PathBuf> {
        std::iter::once("sola.mp3".into()).chain((0..100).map(|i| format!("carpeta/{i}.mp3").into())).collect()
    }

    #[test]
    fn every_song_has_the_same_chance() {
        let alone = (0..10_000).filter(|_| pick(&mut songs()).is_some_and(|p| p == Path::new("sola.mp3"))).count();
        // Una canción suelta junto a una carpeta de 100 sale una vez de cada 101, como las demás.
        assert!((50..200).contains(&alone), "{alone}");
    }

    #[test]
    fn no_repeats_while_ringing() {
        let mut s = songs();
        let mut seen = std::collections::HashSet::new();
        while let Some(p) = pick(&mut s) {
            assert!(seen.insert(p));
        }
        assert_eq!(seen.len(), 101);
    }
}
