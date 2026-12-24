//! Mientras habla la voz, la música del PC baja (Spotify, el navegador, un juego…) y luego vuelve a como estaba.
//!
//! Se baja el volumen de cada aplicación en el mezclador de Windows, menos el de K-Fitness (su WebView, que es el que
//! habla) y los sonidos del sistema. Solo en la ventana del PC: desde el móvil, la web no puede tocar otras apps.
//! Windows recuerda el volumen de cada aplicación, así que lo que se baja se apunta (texto `ducked`): si el programa se
//! cerrara a media frase, al abrirse lo devuelve. Y si nadie dice que ha terminado, vuelve solo al cabo de un rato.

use std::time::{Duration, Instant};

use anyhow::Result;
use kfitness_core::settings;
use parking_lot::Mutex;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use windows::{
    Win32::{
        Foundation::{CloseHandle, S_OK},
        Media::Audio::{IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eMultimedia, eRender},
        System::{
            Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree},
            Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        },
    },
    core::{Interface, PWSTR},
};

use crate::App;

/// Cuánto queda la música: un 30 % de lo que tenía.
const KEY: &str = "ducked";

#[derive(Serialize, Deserialize, Clone)]
struct Saved {
    /// El identificador de la sesión de audio en Windows, que no cambia mientras la app siga abierta.
    id: String,
    volume: f32,
}

#[derive(Default)]
pub struct Duck {
    state: Mutex<Option<(Instant, Vec<Saved>)>>,
    watching: std::sync::atomic::AtomicBool,
}

/// Las sesiones de audio del altavoz, con su identificador y su volumen. Sin las de K-Fitness ni las del sistema.
fn sessions() -> Result<Vec<(String, ISimpleAudioVolume)>> {
    let me = std::process::id();
    // SAFETY: llamadas COM normales sobre interfaces válidas; las cadenas que devuelve Windows se liberan con CoTaskMemFree.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let manager: IAudioSessionManager2 = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let mut out = Vec::new();
        for i in 0..list.GetCount()? {
            let Ok(c) = list.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            if c.IsSystemSoundsSession() == S_OK {
                continue;
            }
            let pid = c.GetProcessId().unwrap_or(0);
            if pid == 0 || pid == me || name(pid).is_some_and(|n| n.eq_ignore_ascii_case("msedgewebview2.exe")) {
                continue;
            }
            let Ok(p) = c.GetSessionInstanceIdentifier() else { continue };
            let id = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            if let Ok(v) = c.cast::<ISimpleAudioVolume>() {
                out.push((id, v));
            }
        }
        Ok(out)
    }
}

/// El nombre del programa de un proceso («Spotify.exe»).
fn name(pid: u32) -> Option<String> {
    // SAFETY: el proceso se abre solo para leer su nombre y se cierra al terminar.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]).rsplit('\\').next().unwrap_or_default().to_string())
    }
}

fn lower(level: f32) -> Result<Vec<Saved>> {
    let mut saved = Vec::new();
    for (id, v) in sessions()? {
        // Una aplicación que se cierra justo ahora da error: las demás siguen, que si no se quedarían bajadas sin apuntar.
        // SAFETY: `v` es una interfaz válida y el nivel está entre 0 y 1.
        unsafe {
            let Ok(volume) = v.GetMasterVolume() else { continue };
            if v.SetMasterVolume(volume * level, std::ptr::null()).is_ok() {
                saved.push(Saved { id, volume });
            }
        }
    }
    Ok(saved)
}

fn restore(saved: &[Saved]) -> Result<()> {
    let mut res = Ok(());
    for (id, v) in sessions()? {
        if let Some(s) = saved.iter().find(|s| s.id == id) {
            // SAFETY: como en `lower`.
            res = res.and(unsafe { v.SetMasterVolume(s.volume.clamp(0.0, 1.0), std::ptr::null()) });
        }
    }
    Ok(res?)
}

fn remember(db: &Connection, saved: &[Saved]) {
    let text = if saved.is_empty() { String::new() } else { serde_json::to_string(saved).unwrap_or_default() };
    if let Err(e) = settings::set_text(db, KEY, &text) {
        log!("no se pudo apuntar el volumen de la música: {e:#}");
    }
}

/// Al arrancar: si quedó algo bajado, se devuelve.
pub fn recover(app: &App) {
    let db = app.db.lock();
    let Some(saved) = settings::text(&db, KEY).and_then(|t| serde_json::from_str::<Vec<Saved>>(&t).ok()) else { return };
    if let Err(e) = restore(&saved) {
        log!("no se pudo devolver el volumen de la música: {e:#}");
    }
    remember(&db, &[]);
}

/// La música baja durante `seconds`; con 0, vuelve enseguida (tras una pausa corta, por si viene otra frase).
pub fn set(handle: &AppHandle, seconds: f64) -> Result<()> {
    let app = handle.state::<App>();
    let until = Instant::now() + Duration::from_secs_f64(seconds.clamp(0.6, 120.0));
    {
        let mut st = app.duck.state.lock();
        match st.as_mut() {
            Some((u, _)) => *u = until,
            None if seconds > 0.0 => {
                // Ajustes → Voz: si bajar lo demás, y a cuánto.
                let v = crate::voice::load(&app);
                if !v.bajar {
                    return Ok(());
                }
                let saved = lower(f32::from(v.bajada) / 100.0)?;
                remember(&app.db.lock(), &saved);
                *st = Some((until, saved));
            }
            None => return Ok(()),
        }
    }
    if !app.duck.watching.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let handle = handle.clone();
        std::thread::spawn(move || watch(handle));
    }
    Ok(())
}

/// Devuelve el volumen cuando se acaba el plazo.
fn watch(handle: AppHandle) {
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let app = handle.state::<App>();
        let mut st = app.duck.state.lock();
        if st.as_ref().is_some_and(|(u, _)| Instant::now() >= *u) {
            let (_, saved) = st.take().expect("comprobado");
            if let Err(e) = restore(&saved) {
                log!("no se pudo devolver el volumen de la música: {e:#}");
            }
            remember(&app.db.lock(), &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Esto sí cambia el volumen medio segundo. `cargo test -p kfitness lowers -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn lowers_and_restores() {
        let before: Vec<(String, f32)> = sessions().unwrap().into_iter().map(|(id, v)| (id, unsafe { v.GetMasterVolume().unwrap() })).collect();
        let saved = lower(0.3).unwrap();
        let low: Vec<f32> = sessions().unwrap().into_iter().map(|(_, v)| unsafe { v.GetMasterVolume().unwrap() }).collect();
        std::thread::sleep(std::time::Duration::from_millis(400));
        restore(&saved).unwrap();
        let after: Vec<(String, f32)> = sessions().unwrap().into_iter().map(|(id, v)| (id, unsafe { v.GetMasterVolume().unwrap() })).collect();
        println!("antes {before:?}\nbajado {low:?}\ndespués {after:?}");
        for (id, v) in &before {
            let a = after.iter().find(|x| &x.0 == id).map(|x| x.1).unwrap();
            assert!((a - v).abs() < 0.001, "{id}: {v} → {a}");
        }
    }

    /// Solo lee: qué apps tienen sonido ahora y su volumen. `cargo test -p kfitness lists -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn lists_sessions() {
        for (id, v) in sessions().unwrap() {
            // SAFETY: interfaz válida.
            println!("{:.2}  {id}", unsafe { v.GetMasterVolume().unwrap() });
        }
    }
}
