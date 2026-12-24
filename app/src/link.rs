//! Enlace con otros programas del mismo PC, como BodyLink: K-Fitness tiene la única conexión con la cinta (y, cuando
//! los haya, con la bici y las cámaras) y les pasa lo que ve. Así lo andado jugando también cuenta aquí.
//!
//! Solo en 127.0.0.1, nunca en la red de casa: desde aquí se puede mover la cinta. Una línea de JSON por mensaje, en
//! los dos sentidos; el protocolo está en `docs/enlace.md`.
//!
//! Seguridad: se puede arrancar (decisión del usuario: quien lo pide es quien está encima, con su mando), pero solo parada
//! o en pausa, con la llave puesta y sin una sesión guiada de K-Fitness. La velocidad y la inclinación, solo en marcha y
//! sin sesión guiada. Parar siempre se puede. Las sesiones de K-Fitness siguen sin arrancarla nunca.
//! Los límites los pone cada programa (decisión del usuario): aquí solo se recorta a lo que da la cinta.

use std::{net::Ipv4Addr, sync::atomic::{AtomicUsize, Ordering}};

use kfitness_devices::treadmill::{Data, Order, Phase};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
    sync::broadcast,
};

use crate::{App, belt};

pub const PORT: u16 = 7111;
pub const VERSION: u32 = 1;
/// Lo que da la MERACH T12: de 0,8 a 12 km/h y del 0 al 15 %.
const SPEED: (f64, f64) = (0.8, 12.0);
const INCLINE: (f64, f64) = (0.0, 15.0);

/// Lo que se reparte a todos los programas conectados.
pub struct Link {
    tx: broadcast::Sender<String>,
    /// Cuántos programas dicen que se está jugando.
    playing: AtomicUsize,
}

/// Lo que ha dicho un programa, mientras siga conectado: si se cierra, ya no juega.
struct Playing<'a>(&'a Link, bool);

impl Playing<'_> {
    fn set(&mut self, on: bool) {
        if on != self.1 {
            self.1 = on;
            if on { self.0.playing.fetch_add(1, Ordering::Relaxed) } else { self.0.playing.fetch_sub(1, Ordering::Relaxed) };
        }
    }
}

impl Drop for Playing<'_> {
    fn drop(&mut self) {
        self.set(false);
    }
}

impl Default for Link {
    fn default() -> Self {
        Self { tx: broadcast::channel(64).0, playing: AtomicUsize::new(0) }
    }
}

impl Link {
    fn send(&self, v: Value) {
        // Sin nadie conectado no pasa nada.
        let _ = self.tx.send(v.to_string());
    }

    pub fn playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed) > 0
    }

    pub fn treadmill(&self, d: &Data) {
        self.send(treadmill_msg(d));
    }

    /// Lo que ve la cámara de la cinta mientras se mueve: si alguien anda en ella (`None`: no hay cámara o aún no lo sabe).
    pub fn steps(&self, walking: Option<bool>) {
        self.send(json!({ "type": "steps", "t": chrono::Local::now().timestamp_millis(), "walking": walking }));
    }

    pub fn connected(&self, on: bool) {
        self.send(json!({ "type": "treadmill", "connected": on }));
    }
}

fn phase(p: Phase) -> &'static str {
    match p {
        Phase::Idle => "idle",
        Phase::Countdown => "countdown",
        Phase::Running => "running",
        Phase::Stopping => "stopping",
        Phase::Paused => "paused",
        Phase::Fault => "fault",
    }
}

fn treadmill_msg(d: &Data) -> Value {
    json!({
        "type": "treadmill", "connected": true, "t": chrono::Local::now().timestamp_millis(), "phase": phase(d.phase),
        "speed": d.speed, "incline": d.incline, "meters": d.meters, "seconds": d.seconds,
    })
}

fn hello(app: &App) -> Value {
    let (connected, last, guided) = belt::link_state(app);
    json!({
        "type": "hello", "app": "K-Fitness", "version": VERSION,
        "devices": { "treadmill": connected, "bike": false, "cameras": 0 },
        "range": { "speed": [SPEED.0, SPEED.1], "incline": [INCLINE.0, INCLINE.1] },
        "guided": guided,
        "treadmill": last.map(|d| treadmill_msg(&d)),
    })
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
enum Cmd {
    Status,
    Start,
    Set { speed: Option<f64>, incline: Option<f64> },
    Stop,
    Playing { on: bool },
}

#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    id: Value,
    #[serde(flatten)]
    cmd: Cmd,
}

/// ¿Se puede arrancar ahora?
fn can_start(phase: Phase, guided: bool) -> Result<(), String> {
    match phase {
        _ if guided => Err("hay una sesión guiada de K-Fitness en marcha".into()),
        Phase::Idle | Phase::Paused => Ok(()),
        Phase::Fault => Err("falta la llave de seguridad, o la cinta tiene una avería".into()),
        Phase::Stopping => Err("la cinta todavía está frenando".into()),
        Phase::Countdown | Phase::Running => Err("la cinta ya está en marcha".into()),
    }
}

/// Aplica una orden. `Err` con el motivo, para contestarlo.
fn apply(app: &App, cmd: Cmd) -> Result<Value, String> {
    match cmd {
        Cmd::Status => Ok(hello(app)),
        // Es de cada programa: lo lleva su conexión.
        Cmd::Playing { .. } => Ok(json!({})),
        Cmd::Stop => belt::order(app, Order::Stop).map(|()| json!({})),
        Cmd::Start => {
            let (connected, last, guided) = belt::link_state(app);
            let d = last.filter(|_| connected).ok_or("la cinta no está conectada")?;
            can_start(d.phase, guided)?;
            belt::order(app, Order::Start).map(|()| json!({}))
        }
        Cmd::Set { speed, incline } => {
            let (connected, last, guided) = belt::link_state(app);
            let d = last.filter(|_| connected).ok_or("la cinta no está conectada")?;
            if d.phase != Phase::Running {
                return Err("la cinta no está en marcha".into());
            }
            if guided {
                return Err("hay una sesión guiada de K-Fitness en marcha".into());
            }
            let speed = speed.unwrap_or(d.speed).clamp(SPEED.0, SPEED.1);
            let incline = incline.unwrap_or(d.incline).clamp(INCLINE.0, INCLINE.1);
            belt::order(app, Order::Set { speed, incline }).map(|()| json!({ "speed": speed, "incline": incline }))
        }
    }
}

async fn client(handle: AppHandle, stream: TcpStream) {
    let (read, mut write) = stream.into_split();
    let app = handle.state::<App>();
    let mut playing = Playing(&app.link, false);
    let mut rx = app.link.tx.subscribe();
    let first = hello(&handle.state::<App>());
    if write.write_all(format!("{first}\n").as_bytes()).await.is_err() {
        return;
    }
    let mut lines = BufReader::new(read).lines();
    loop {
        let out = tokio::select! {
            msg = rx.recv() => match msg {
                Ok(m) => m,
                // Si se queda atrás, se salta lo viejo: importa lo último.
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return,
            },
            line = lines.next_line() => match line {
                Ok(Some(l)) if l.trim().is_empty() => continue,
                Ok(Some(l)) => match serde_json::from_str::<Request>(&l) {
                    Ok(r) => {
                        if let Cmd::Playing { on } = r.cmd {
                            playing.set(on);
                        }
                        match apply(&handle.state::<App>(), r.cmd) {
                        Ok(v) => json!({ "type": "ok", "id": r.id, "result": v }).to_string(),
                        Err(e) => json!({ "type": "error", "id": r.id, "error": e }).to_string(),
                        }
                    }
                    Err(e) => json!({ "type": "error", "id": Value::Null, "error": format!("no se entiende la orden: {e}") }).to_string(),
                },
                _ => return,
            },
        };
        if write.write_all(format!("{out}\n").as_bytes()).await.is_err() {
            return;
        }
    }
}

pub async fn serve(handle: AppHandle) {
    let listener = crate::web::listen(Ipv4Addr::LOCALHOST, PORT, "el enlace con otros programas").await;
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let _ = stream.set_nodelay(true);
                tauri::async_runtime::spawn(client(handle.clone(), stream));
            }
            // Una conexión que se corta al entrar no puede dejar fuera a las siguientes.
            Err(e) => {
                log!("el enlace con otros programas: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_only_when_still_and_free() {
        assert!(can_start(Phase::Idle, false).is_ok() && can_start(Phase::Paused, false).is_ok());
        for p in [Phase::Fault, Phase::Stopping, Phase::Countdown, Phase::Running] {
            assert!(can_start(p, false).is_err(), "{p:?}");
        }
        assert!(can_start(Phase::Idle, true).is_err(), "con una sesión guiada, no");
        let r: Request = serde_json::from_str(r#"{"id":5,"cmd":"start"}"#).unwrap();
        assert!(matches!(r.cmd, Cmd::Start));
    }

    #[test]
    fn playing_lasts_as_long_as_the_connection() {
        let l = Link::default();
        {
            let (mut a, mut b) = (Playing(&l, false), Playing(&l, false));
            a.set(true);
            a.set(true);
            b.set(true);
            a.set(false);
            assert!(l.playing());
        }
        assert!(!l.playing(), "se ha cerrado sin avisar");
        let r: Request = serde_json::from_str(r#"{"cmd":"playing","on":true}"#).unwrap();
        assert!(matches!(r.cmd, Cmd::Playing { on: true }));
    }
}
