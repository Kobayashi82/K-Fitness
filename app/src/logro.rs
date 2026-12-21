//! Logro conseguido: una notificación de Windows y unas campanitas (su petición, 2026-12-21: «lo hace más satisfactorio»).
//! Va aparte del aviso de dentro de la ventana, que sigue igual: esto sale también con la ventana cerrada.

use std::{f64::consts::TAU, sync::OnceLock, time::Duration};

use anyhow::Result;
use kfitness_core::{progress, settings, walk};
use rusqlite::Connection;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

use crate::App;

/// La ventana del aviso: aparte de la de levantarse, para no quitarla.
const LABEL: &str = "logro";

fn key(user: i64) -> String {
    format!("goals-notified:{user}")
}

fn shown_key(user: i64) -> String {
    format!("goals-alert:{user}")
}

/// Los conseguidos que aún no han salido. La primera vez, lo que ya había no sale.
fn fresh(db: &Connection, user: i64, goals: &[progress::Goal]) -> Result<Vec<progress::Achievement>> {
    let got = progress::earned(goals);
    let ids = || got.iter().map(|a| a.id.clone()).collect::<Vec<_>>().join(",");
    let Some(done) = settings::text(db, &key(user)) else {
        settings::set_text(db, &key(user), &ids())?;
        return Ok(vec![]);
    };
    let new: Vec<_> = got.iter().filter(|a| !done.split(',').any(|d| d == a.id)).cloned().collect();
    if !new.is_empty() {
        settings::set_text(db, &key(user), &ids())?;
    }
    Ok(new)
}

/// Mira cada minuto, y en cuanto se apunta algo o llega algo de los demás. Jugando o presentando, espera.
pub async fn run(app: AppHandle) {
    let st = app.state::<App>();
    let (mut mine, mut theirs) = (st.together.watch(), st.together.arrivals());
    loop {
        tokio::select! {
            _ = mine.changed() => {}
            _ = theirs.changed() => {}
            _ = tokio::time::sleep(Duration::from_secs(60)) => {}
        }
        // Que acabe de guardarse lo que lo ha despertado.
        tokio::time::sleep(Duration::from_secs(2)).await;
        // La hora de cada logro se apunta siempre, también jugando: es cuando se consiguió, no cuando se avisa.
        let goals = {
            let db = st.db.lock().unwrap();
            let Ok(Some(u)) = crate::active_user(&db) else { continue };
            let Ok(mut goals) = walk::all(&db, u.id).and_then(|all| progress::goals(&db, u.id, &all, walk::today())) else { continue };
            let _ = progress::stamp(&db, u.id, &mut goals, crate::now());
            goals
        };
        if crate::pc::seen().1 {
            continue;
        }
        let new = {
            let db = st.db.lock().unwrap();
            let Ok(Some(u)) = crate::active_user(&db) else { continue };
            let new = fresh(&db, u.id, &goals).unwrap_or_default();
            if !new.is_empty() {
                // Si aún se ve el aviso de otros, se juntan.
                let mut list: Vec<Value> = if app.get_webview_window(LABEL).is_some() { alert(&db, u.id) } else { vec![] };
                list.extend(new.iter().map(|a| json!({ "id": a.id, "icon": a.icon, "title": a.title, "desc": a.desc })));
                let _ = settings::set_text(&db, &shown_key(u.id), &Value::Array(list).to_string());
            }
            new
        };
        if !new.is_empty() {
            let _ = show(&app);
            chime();
        }
    }
}

/// Lo que enseña el aviso.
pub fn alert(db: &Connection, user: i64) -> Vec<Value> {
    settings::text(db, &shown_key(user)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Cierra el aviso; con `open`, abre la ventana en Logros.
pub fn close(app: &AppHandle, open: bool) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
    if open {
        crate::show_main_at(app, Some("logros"));
    }
}

/// Abajo a la derecha, como el aviso de levantarse, sin quitar el foco. Si ya está, se vuelve a cargar con los nuevos.
fn show(app: &AppHandle) -> Result<()> {
    if let Some(w) = app.get_webview_window(LABEL) {
        w.eval("location.reload()")?;
        return Ok(());
    }
    let (w, h) = (470.0, 190.0);
    let mut b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html#aviso-6".into()))
        .title("K-Fitness")
        .inner_size(w, h)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .additional_browser_args(crate::BROWSER_ARGS)
        .background_color(tauri::window::Color(16, 54, 57, 255));
    if let Some(m) = app.primary_monitor()? {
        let k = m.scale_factor();
        let area = m.work_area();
        let (x, y) = (area.position.x as f64 / k, area.position.y as f64 / k);
        let (aw, ah) = (area.size.width as f64 / k, area.size.height as f64 / k);
        b = b.position(x + aw - w - 20.0, y + ah - h - 20.0);
    }
    b.build()?;
    Ok(())
}

/// Tres notas que suben (do, mi, sol, y el do de arriba al final), como campanitas: menos de un segundo.
fn wav() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(|| {
        const RATE: u32 = 44_100;
        let notes = [(0.0, 1046.5), (0.11, 1318.5), (0.22, 1568.0), (0.33, 2093.0)];
        let len = (RATE as f64 * 1.1) as usize;
        let mut s = vec![0.0f64; len];
        for (start, f) in notes {
            let from = (start * RATE as f64) as usize;
            for (i, x) in s.iter_mut().enumerate().skip(from) {
                let t = (i - from) as f64 / RATE as f64;
                // Golpe rápido y cola que se apaga; un armónico suave para que suene a campana.
                let env = (t / 0.004).min(1.0) * (-t * 6.0).exp();
                *x += env * ((TAU * f * t).sin() + 0.3 * (TAU * 2.0 * f * t).sin() + 0.12 * (TAU * 3.0 * f * t).sin());
            }
        }
        let peak = s.iter().fold(0.0f64, |m, x| m.max(x.abs())).max(1e-9);
        let pcm: Vec<i16> = s.iter().enumerate().map(|(i, x)| {
            // Sin chasquido al final.
            let fade = ((len - i) as f64 / (RATE as f64 * 0.05)).min(1.0);
            (x / peak * 0.35 * fade * i16::MAX as f64) as i16
        }).collect();
        let data = (pcm.len() * 2) as u32;
        let mut b = Vec::with_capacity(44 + data as usize);
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&RATE.to_le_bytes());
        b.extend_from_slice(&(RATE * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data.to_le_bytes());
        for v in pcm {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    })
}

fn chime() {
    // SAFETY: el WAV es estático, así que sigue vivo mientras suena de fondo.
    unsafe { PlaySoundW(wav().as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_chime_is_a_short_wav() {
        let w = super::wav();
        assert_eq!(&w[..4], b"RIFF");
        assert!(w.len() > 44 + 44_100 && w.len() < 44 + 44_100 * 2 * 2);
    }

    /// A mano, para oírlo: `cargo test -p kfitness logro -- --ignored`.
    #[test]
    #[ignore]
    fn rings() {
        super::chime();
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}
