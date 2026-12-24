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
        let _db = app.db.lock();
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
    let ended = app.tracker.lock().close(crate::now());
    crate::save_sitting(&app, ended);
    let live = app.dir.join(FILE);
    let saved = app.dir.join(format!("kfitness-antes-importar-{}.db", Local::now().format("%Y-%m-%d-%H%M%S")));
    db::copy(&live, &saved).context("no he podido guardar una copia de los datos de ahora: no cambio nada")?;
    {
        let mut db = app.db.lock();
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

// ======================= Copias automáticas =======================
//
// En la carpeta elegida, `K-Fitness\datos\kfitness-AAAA-MM-DD-HHMM.db` (se guardan las últimas `keep`) y, si se quiere,
// `K-Fitness\mapas`, `voz…` y `lugares` como espejo: solo se copia lo que ha cambiado (mapas y voces cuestan de volver a
// bajar o a grabar). Se configura en Ajustes → Tus datos (texto `backup`).

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Auto {
    pub on: bool,
    /// Cada cuántos días.
    pub every: i64,
    pub dir: String,
    /// Copias de los datos que se guardan.
    pub keep: usize,
    /// También mapas, voces y lugares.
    pub extras: bool,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Last {
    pub at: i64,
    pub ok: bool,
    pub text: String,
}

const AUTO: &str = "backup";
const LAST: &str = "backup-last";

fn default_dir() -> String {
    std::env::var_os("USERPROFILE").map(|h| Path::new(&h).join("Documents").display().to_string()).unwrap_or_default()
}

pub fn auto(db: &Connection) -> Auto {
    kfitness_core::settings::text(db, AUTO).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Auto { on: true, every: 1, dir: default_dir(), keep: 14, extras: false })
}

pub fn last(db: &Connection) -> Option<Last> {
    kfitness_core::settings::text(db, LAST).and_then(|t| serde_json::from_str(&t).ok())
}

pub fn set_auto(db: &Connection, a: &Auto) -> Result<()> {
    if ![1, 3, 7, 14, 30].contains(&a.every) || !(1..=365).contains(&a.keep) {
        bail!("esa frecuencia no vale");
    }
    if a.on && !Path::new(&a.dir).is_dir() {
        bail!("esa carpeta no existe");
    }
    kfitness_core::settings::set_text(db, AUTO, &serde_json::to_string(a)?)
}

/// Elegir la carpeta, con el diálogo de Windows.
pub fn pick_dir(handle: &AppHandle) -> Result<Option<String>> {
    let mut d = handle.dialog().file().set_title("Dónde guardar las copias de K-Fitness");
    if let Some(w) = handle.get_webview_window("main") {
        d = d.set_parent(&w);
    }
    Ok(match d.blocking_pick_folder() {
        Some(p) => Some(p.into_path()?.display().to_string()),
        None => None,
    })
}

/// Copia `from` en `to`, solo lo que no esté ya igual (mismo tamaño y fecha). Devuelve los bytes copiados.
fn mirror(from: &Path, to: &Path) -> Result<u64> {
    if !from.exists() {
        return Ok(0);
    }
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        let meta = e.metadata()?;
        if meta.is_dir() {
            n += mirror(&src, &dst)?;
            continue;
        }
        let same = std::fs::metadata(&dst).is_ok_and(|d| d.len() == meta.len() && d.modified().ok() >= meta.modified().ok());
        if !same {
            // Primero a un nombre provisional: un corte a medias no deja un archivo roto con el nombre bueno.
            let tmp = dst.with_extension("copiando");
            std::fs::copy(&src, &tmp)?;
            std::fs::rename(&tmp, &dst)?;
            n += meta.len();
        }
    }
    Ok(n)
}

/// Hace la copia ahora. Devuelve un resumen para enseñar.
pub fn run_now(app: &App) -> Result<String> {
    let a = auto(&app.db.lock());
    let root = Path::new(&a.dir).join("K-Fitness");
    let data = root.join("datos");
    std::fs::create_dir_all(&data).with_context(|| format!("no puedo escribir en {}", a.dir))?;
    let file = data.join(format!("kfitness-{}.db", Local::now().format("%Y-%m-%d-%H%M")));
    // Primero a un nombre provisional: con el disco lleno o desenchufado a medias, una copia rota contaría como buena y
    // echaría a las demás.
    let tmp = file.with_extension("copiando");
    std::fs::write(&tmp, bytes(app)?).and_then(|()| std::fs::rename(&tmp, &file)).inspect_err(|_| drop(std::fs::remove_file(&tmp)))?;
    // Las más antiguas fuera.
    let mut old: Vec<_> = std::fs::read_dir(&data)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("kfitness-") && n.to_string_lossy().ends_with(".db"))).collect();
    old.sort();
    for p in old.iter().take(old.len().saturating_sub(a.keep)) {
        let _ = std::fs::remove_file(p);
    }
    let mut extra = 0;
    if a.extras {
        for d in ["voz", "voz-obra", "voz-muestras", "lugares"] {
            extra += mirror(&app.dir.join(d), &root.join(d))?;
        }
        if let Some(maps) = crate::maps::folder() {
            extra += mirror(&maps, &root.join("mapas"))?;
        }
    }
    Ok(if extra > 0 { format!("Datos copiados; además, {} MB de mapas, voces o lugares", extra / 1_000_000) } else { "Datos copiados".into() })
}

fn record(app: &App, res: &Result<String>) {
    let l = match res {
        Ok(t) => Last { at: crate::now(), ok: true, text: t.clone() },
        Err(e) => Last { at: crate::now(), ok: false, text: format!("{e:#}") },
    };
    if let Err(e) = kfitness_core::settings::set_text(&app.db.lock(), LAST, &serde_json::to_string(&l).unwrap_or_default()) {
        log!("no se pudo apuntar la copia: {e:#}");
    }
}

/// Copiar ahora (botón) y apuntar cómo ha ido.
pub fn now_and_record(app: &App) -> Result<String> {
    let res = run_now(app);
    record(app, &res);
    res
}

/// Cada rato mira si toca. Si falla (un disco desenchufado), lo vuelve a intentar a la hora.
pub fn watch(handle: AppHandle) {
    std::thread::sleep(std::time::Duration::from_secs(120));
    loop {
        crate::log::guard(|| if_due(&handle.state::<App>()));
        std::thread::sleep(std::time::Duration::from_secs(600));
    }
}

fn if_due(app: &App) {
    let (a, l) = {
        let db = app.db.lock();
        (auto(&db), last(&db))
    };
    let wait = match &l {
        Some(l) if l.ok => a.every * 86400 - 1800,
        Some(_) => 3600,
        None => 0,
    };
    if a.on && crate::now() - l.as_ref().map_or(0, |l| l.at) >= wait {
        let res = run_now(app);
        if let Err(e) = &res {
            log!("copia automática: {e:#}");
        }
        record(app, &res);
    }
}
