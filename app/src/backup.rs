//! Exportar e importar todos los datos: la base de datos entera, tal cual, en un archivo `.db`.
//!
//! Exportar se puede desde la ventana (con el diálogo de Windows, para elegir dónde) y desde la web (se descarga). Importar, solo desde la ventana
//! del PC: en la red de casa la web entra sin contraseña, y cualquiera podría cambiar los datos subiendo un archivo.
//! Antes de importar se guarda una copia de lo que había, y después el programa se reinicia para leerlo todo de nuevo.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::Local;
use kfitness_core::db;
use rusqlite::{Connection, OpenFlags};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::App;

const FILE: &str = "kfitness.db";

/// «K-Fitness-2026-12-16.db».
pub fn name() -> String {
    format!("K-Fitness-{}.db", Local::now().format("%Y-%m-%d"))
}

/// Una copia completa y coherente de los datos, aunque el programa los esté usando.
pub fn bytes(app: &App) -> Result<Vec<u8>> {
    let tmp = app.dir.join(format!("exportar-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    // Con la base de datos bloqueada, nadie escribe a medias mientras se copia.
    let res = {
        let _db = app.db.lock().unwrap();
        db::copy(&app.dir.join(FILE), &tmp)
    };
    let out = res.and_then(|()| Ok(std::fs::read(&tmp)?));
    let _ = std::fs::remove_file(&tmp);
    out
}

fn downloads() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|h| Path::new(&h).join("Downloads")).filter(|d| d.is_dir())
}

/// Desde la ventana: el diálogo de Windows para elegir dónde. `None` si se cancela.
pub fn save_as(handle: &AppHandle) -> Result<Option<PathBuf>> {
    let mut d = handle.dialog().file().set_title("Guardar una copia de K-Fitness").set_file_name(name()).add_filter("Copia de K-Fitness", &["db"]);
    if let Some(dir) = downloads() {
        d = d.set_directory(dir);
    }
    if let Some(w) = handle.get_webview_window("main") {
        d = d.set_parent(&w);
    }
    let Some(path) = d.blocking_save_file() else { return Ok(None) };
    let path = path.into_path()?;
    std::fs::write(&path, bytes(&handle.state::<App>())?)?;
    Ok(Some(path))
}

#[derive(serde::Serialize)]
pub struct Picked {
    pub path: String,
    pub name: String,
}

/// Elegir una copia para cargarla. Se comprueba ya, para avisar antes de pedir la confirmación.
pub fn pick(handle: &AppHandle) -> Result<Option<Picked>> {
    let mut d = handle.dialog().file().set_title("Cargar una copia de K-Fitness").add_filter("Copia de K-Fitness", &["db"]);
    if let Some(dir) = downloads() {
        d = d.set_directory(dir);
    }
    if let Some(w) = handle.get_webview_window("main") {
        d = d.set_parent(&w);
    }
    let Some(path) = d.blocking_pick_file() else { return Ok(None) };
    let path = path.into_path()?;
    check(&path)?;
    Ok(Some(Picked { name: path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()), path: path.display().to_string() }))
}

/// ¿Es una copia de K-Fitness y está entera?
fn check(path: &Path) -> Result<()> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).context("ese archivo no es una copia de K-Fitness")?;
    let ok: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0)).context("ese archivo no es una copia de K-Fitness")?;
    if ok != "ok" {
        bail!("esa copia está dañada");
    }
    let has = |t: &str| c.prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1").and_then(|mut s| s.exists([t])).unwrap_or(false);
    if !["users", "measurements", "activities", "settings"].iter().all(|t| has(t)) {
        bail!("ese archivo no es una copia de K-Fitness");
    }
    Ok(())
}

/// Cambia los datos por los del archivo y reinicia el programa. Devuelve dónde ha guardado los de antes.
pub fn import(handle: &AppHandle, from: &Path) -> Result<PathBuf> {
    let data = std::fs::read(from).context("no he podido leer esa copia")?;
    if !data.starts_with(b"SQLite format 3\0") {
        bail!("ese archivo no es una copia de K-Fitness");
    }
    let app = handle.state::<App>();
    let tmp = app.dir.join("importar.db");
    std::fs::write(&tmp, &data)?;
    if let Err(e) = check(&tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    // El rato sentado en curso, a los datos de antes: es lo que hace «Salir».
    let ended = app.tracker.lock().unwrap().close(crate::now());
    crate::save_sitting(&app, ended);
    let live = app.dir.join(FILE);
    let saved = app.dir.join(format!("kfitness-antes-importar-{}.db", Local::now().format("%Y-%m-%d-%H%M%S")));
    db::copy(&live, &saved).context("no he podido guardar una copia de los datos de ahora: no cambio nada")?;
    {
        let mut db = app.db.lock().unwrap();
        // Se cierra la de ahora para poder cambiar el archivo.
        drop(std::mem::replace(&mut *db, Connection::open_in_memory()?));
        let moved = std::fs::copy(&tmp, &live).map(|_| ());
        let _ = std::fs::remove_file(&tmp);
        if let Err(e) = moved {
            std::fs::copy(&saved, &live)?;
            *db = db::open(&live)?;
            bail!("no he podido cambiar los datos ({e}); siguen los de antes");
        }
        // Una copia de una versión anterior se pone al día aquí mismo.
        *db = db::open(&live)?;
    }
    restart(handle)?;
    Ok(saved)
}

/// Se cierra y vuelve a abrirse con la ventana, para leer todo de nuevo. Espera a que se haya cerrado del todo: si no,
/// el nuevo creería que ya hay uno abierto.
fn restart(handle: &AppHandle) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe()?;
    std::process::Command::new("cmd.exe")
        .raw_arg(format!("/c ping -n 4 127.0.0.1 >nul & start \"\" \"{}\"", exe.display()))
        .creation_flags(0x0800_0000) // sin ventana
        .spawn()?;
    let handle = handle.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(600));
        handle.exit(0);
    });
    Ok(())
}
