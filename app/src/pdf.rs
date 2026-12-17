//! El informe en PDF, sin pasar por el diálogo de imprimir: una ventana oculta pinta solo la hoja y WebView2 la guarda
//! como PDF (sin cabecera ni pie del navegador, con los colores). Sirve a la ventana (se elige dónde guardarlo) y a la
//! web (se descarga).

use std::{
    sync::{Mutex, mpsc},
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{ICoreWebView2_7, ICoreWebView2Environment6},
    PrintToPdfCompletedHandler,
};
use windows_core::{HSTRING, Interface};

use crate::{App, BROWSER_ARGS};

const LABEL: &str = "informe-pdf";

/// Uno cada vez; y el aviso de la página de que ya está pintada.
static BUSY: Mutex<()> = Mutex::new(());
static READY: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);

/// La página oculta avisa de que ya ha pintado el informe.
pub fn ready() {
    if let Some(tx) = READY.lock().unwrap().take() {
        let _ = tx.send(());
    }
}

/// Lo que va en la dirección: todo menos letras y números, en %XX.
fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `spec`: JSON con `days`, `parts` y `notes`, como lo manda la página.
pub fn make(handle: &AppHandle, spec: &str) -> Result<Vec<u8>> {
    let _one = BUSY.lock().unwrap();
    if spec.len() > 8000 {
        bail!("las notas son demasiado largas");
    }
    if let Some(w) = handle.get_webview_window(LABEL) {
        let _ = w.destroy();
        std::thread::sleep(Duration::from_millis(200));
    }
    let (tx, rx) = mpsc::channel();
    *READY.lock().unwrap() = Some(tx);
    let w = WebviewWindowBuilder::new(handle, LABEL, WebviewUrl::App(format!("index.html#informe-pdf={}", encode(spec)).into()))
        .title("Informe")
        .inner_size(900.0, 1200.0)
        .visible(false)
        .skip_taskbar(true)
        .additional_browser_args(BROWSER_ARGS)
        // Blanco: es lo que sale en los márgenes del PDF.
        .background_color(tauri::window::Color(255, 255, 255, 255))
        .build()?;
    let res = (|| {
        rx.recv_timeout(Duration::from_secs(30)).map_err(|_| anyhow!("el informe no ha terminado de prepararse"))?;
        let path = handle.state::<App>().dir.join(format!("informe-{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let (done_tx, done_rx) = mpsc::channel::<Result<()>>();
        let file = HSTRING::from(path.as_os_str());
        w.with_webview(move |pw| {
            // SAFETY: llamadas COM a WebView2 en su propio hilo, que es donde Tauri ejecuta esto.
            let started = unsafe {
                (|| -> windows_core::Result<()> {
                    let wv: ICoreWebView2_7 = pw.controller().CoreWebView2()?.cast()?;
                    let env: ICoreWebView2Environment6 = pw.environment().cast()?;
                    let s = env.CreatePrintSettings()?;
                    s.SetShouldPrintBackgrounds(true)?;
                    s.SetShouldPrintHeaderAndFooter(false)?;
                    // A4, en pulgadas.
                    s.SetPageWidth(8.27)?;
                    s.SetPageHeight(11.69)?;
                    // En pulgadas: unos 15 mm.
                    for set in [ICoreWebView2PrintSettingsExt::top, ICoreWebView2PrintSettingsExt::bottom, ICoreWebView2PrintSettingsExt::left, ICoreWebView2PrintSettingsExt::right] {
                        set(&s, 0.6)?;
                    }
                    let tx = done_tx.clone();
                    let handler = PrintToPdfCompletedHandler::create(Box::new(move |r, ok| {
                        let _ = tx.send(if r.is_ok() && ok { Ok(()) } else { Err(anyhow!("WebView2 no ha podido hacer el PDF")) });
                        Ok(())
                    }));
                    wv.PrintToPdf(&file, &s, &handler)
                })()
            };
            if let Err(e) = started {
                let _ = done_tx.send(Err(anyhow!("WebView2 no ha podido hacer el PDF: {e}")));
            }
        })?;
        done_rx.recv_timeout(Duration::from_secs(60)).map_err(|_| anyhow!("el PDF tarda demasiado"))??;
        let bytes = std::fs::read(&path).context("no encuentro el PDF")?;
        let _ = std::fs::remove_file(&path);
        Ok(bytes)
    })();
    let _ = w.destroy();
    *READY.lock().unwrap() = None;
    res
}

/// Los márgenes, uno por uno.
trait ICoreWebView2PrintSettingsExt {
    fn top(&self, v: f64) -> windows_core::Result<()>;
    fn bottom(&self, v: f64) -> windows_core::Result<()>;
    fn left(&self, v: f64) -> windows_core::Result<()>;
    fn right(&self, v: f64) -> windows_core::Result<()>;
}

impl ICoreWebView2PrintSettingsExt for webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PrintSettings {
    fn top(&self, v: f64) -> windows_core::Result<()> {
        // SAFETY: interfaz válida.
        unsafe { self.SetMarginTop(v) }
    }
    fn bottom(&self, v: f64) -> windows_core::Result<()> {
        // SAFETY: interfaz válida.
        unsafe { self.SetMarginBottom(v) }
    }
    fn left(&self, v: f64) -> windows_core::Result<()> {
        // SAFETY: interfaz válida.
        unsafe { self.SetMarginLeft(v) }
    }
    fn right(&self, v: f64) -> windows_core::Result<()> {
        // SAFETY: interfaz válida.
        unsafe { self.SetMarginRight(v) }
    }
}

/// «Informe-K-Fitness-2026-12-16.pdf».
pub fn name() -> String {
    format!("Informe-K-Fitness-{}.pdf", chrono::Local::now().format("%Y-%m-%d"))
}

/// Imprimir desde la ventana: el `print()` de WebView2 solo sacaba la primera hoja. Se hace el mismo PDF que al guardar
/// (ese sale entero) en la carpeta temporal y se abre con el programa de PDF de Windows, para imprimirlo desde ahí.
pub fn print(handle: &AppHandle, spec: &str) -> Result<()> {
    let bytes = make(handle, spec)?;
    let path = std::env::temp_dir().join(name());
    std::fs::write(&path, bytes)?;
    use std::os::windows::process::CommandExt;
    // Sin que asome la consola.
    std::process::Command::new("cmd").args(["/C", "start", ""]).arg(&path).creation_flags(0x0800_0000).spawn()?;
    Ok(())
}

/// Desde la ventana: hacerlo y guardarlo donde se elija. `None` si se cancela.
pub fn save_as(handle: &AppHandle, spec: &str) -> Result<Option<String>> {
    let bytes = make(handle, spec)?;
    let mut d = handle.dialog().file().set_title("Guardar el informe").set_file_name(name()).add_filter("PDF", &["pdf"]);
    if let Some(dir) = std::env::var_os("USERPROFILE").map(|h| std::path::Path::new(&h).join("Downloads")).filter(|d| d.is_dir()) {
        d = d.set_directory(dir);
    }
    if let Some(w) = handle.get_webview_window("main") {
        d = d.set_parent(&w);
    }
    let Some(path) = d.blocking_save_file() else { return Ok(None) };
    let path = path.into_path()?;
    std::fs::write(&path, bytes)?;
    Ok(Some(path.display().to_string()))
}
