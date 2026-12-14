//! La ventana principal se abre como se dejó: tamaño, sitio, maximizada o a pantalla completa.

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use kfitness_core::settings;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::App;

const KEY: &str = "window";
/// La pantalla completa la ha puesto un ejercicio: al acabar se quita, y no se recuerda.
static EXERCISE: AtomicBool = AtomicBool::new(false);

/// En píxeles de la pantalla. El tamaño y el sitio son los de la ventana normal, aunque ahora esté maximizada.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Place {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    maximized: bool,
    fullscreen: bool,
}

fn load(db: &Connection) -> Option<Place> {
    serde_json::from_str(&settings::text(db, KEY)?).ok()
}

/// Se llama cada pocos segundos, y no al cerrar: así también se guarda si el programa termina de golpe.
pub fn remember(app: &AppHandle) -> Result<()> {
    let Some(w) = app.get_webview_window("main") else { return Ok(()) };
    if !w.is_visible()? || w.is_minimized()? || EXERCISE.load(Ordering::Relaxed) {
        return Ok(());
    }
    let st = app.state::<App>();
    let old = load(&st.db.lock().unwrap());
    let mut p = old.clone().unwrap_or_default();
    (p.maximized, p.fullscreen) = (w.is_maximized()?, w.is_fullscreen()?);
    if !p.maximized && !p.fullscreen {
        let (at, size) = (w.outer_position()?, w.inner_size()?);
        (p.x, p.y, p.w, p.h) = (at.x, at.y, size.width, size.height);
    }
    if old.as_ref() != Some(&p) {
        settings::set_text(&st.db.lock().unwrap(), KEY, &serde_json::to_string(&p)?)?;
    }
    Ok(())
}

/// Deja la ventana recién creada como estaba. Si ese monitor ya no está, se queda centrada.
pub fn restore(app: &AppHandle, w: &WebviewWindow) -> Result<()> {
    let Some(p) = load(&app.state::<App>().db.lock().unwrap()) else { return Ok(()) };
    // Que se vea un buen trozo de la barra de título.
    let seen = w.available_monitors()?.iter().any(|m| {
        let a = m.work_area();
        let (l, t) = (a.position.x, a.position.y);
        let (r, b) = (l + a.size.width as i32, t + a.size.height as i32);
        (p.x + p.w as i32).min(r) - p.x.max(l) >= 150 && p.y >= t - 10 && p.y + 40 <= b
    });
    if p.w > 0 && seen {
        // Dos veces el tamaño: al pasar a un monitor con otra escala, Windows lo cambia.
        w.set_size(PhysicalSize::new(p.w, p.h))?;
        w.set_position(PhysicalPosition::new(p.x, p.y))?;
        w.set_size(PhysicalSize::new(p.w, p.h))?;
    }
    if p.maximized {
        w.maximize()?;
    }
    if p.fullscreen {
        w.set_fullscreen(true)?;
    }
    Ok(())
}

pub fn wants_fullscreen(db: &Connection) -> bool {
    settings::number(db, "exercise_window") != Some(1)
}

/// Pantalla completa mientras dura un ejercicio. Si ya lo estaba, se queda como está.
pub fn exercise(app: &AppHandle, on: bool) {
    let Some(w) = app.get_webview_window("main") else { return };
    let full = w.is_fullscreen().unwrap_or(false);
    let res = if on && !full {
        EXERCISE.store(true, Ordering::Relaxed);
        w.set_fullscreen(true)
    } else if !on && EXERCISE.swap(false, Ordering::Relaxed) && full {
        w.set_fullscreen(false)
    } else {
        Ok(())
    };
    if let Err(e) = res {
        eprintln!("no se pudo cambiar la pantalla completa: {e}");
    }
}

/// Lo mismo, para las sesiones que lleva la ventana.
#[tauri::command]
pub async fn exercise_fullscreen(handle: AppHandle, on: bool) {
    if !on || wants_fullscreen(&handle.state::<App>().db.lock().unwrap()) {
        exercise(&handle, on);
    }
}

/// Entra o sale de la pantalla completa.
#[tauri::command]
pub async fn toggle_fullscreen(handle: AppHandle) -> Result<(), String> {
    let Some(w) = handle.get_webview_window("main") else { return Ok(()) };
    // A mano: manda la persona, también lo que quede de ejercicio.
    EXERCISE.store(false, Ordering::Relaxed);
    w.is_fullscreen().and_then(|on| w.set_fullscreen(!on)).map_err(|e| e.to_string())
}
