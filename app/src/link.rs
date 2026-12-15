//! Enlace con otros programas del mismo PC, como BodyLink: K-Fitness tiene la única conexión con la cinta (y, cuando
//! los haya, con la bici y las cámaras) y les pasa lo que ve. Así lo andado jugando también cuenta aquí.
//!
//! Solo en 127.0.0.1, nunca en la red de casa: desde aquí se puede mover la cinta. Una línea de JSON por mensaje, en
//! los dos sentidos; el protocolo está en `docs/enlace.md`.
//!
//! Seguridad: la cinta no se arranca nunca desde aquí (la arranca quien está encima). Solo se cambia la velocidad o la
//! inclinación con la cinta ya en marcha y sin una sesión guiada de K-Fitness en curso. Parar siempre se puede.
//! Los límites los pone cada programa (decisión del usuario): aquí solo se recorta a lo que da la cinta.

use std::net::Ipv4Addr;

use kfitness_devices::treadmill::{Data, Order, Phase};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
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
}

impl Default for Link {
    fn default() -> Self {
        Self { tx: broadcast::channel(64).0 }
    }
}

impl Link {
    fn send(&self, v: Value) {
        // Sin nadie conectado no pasa nada.
        let _ = self.tx.send(v.to_string());
    }

    pub fn treadmill(&self, d: &Data) {
        self.send(treadmill_msg(d));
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
    Set { speed: Option<f64>, incline: Option<f64> },
    Stop,
}

#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    id: Value,
    #[serde(flatten)]
    cmd: Cmd,
}

/// Aplica una orden. `Err` con el motivo, para contestarlo.
fn apply(app: &App, cmd: Cmd) -> Result<Value, String> {
    match cmd {
        Cmd::Status => Ok(hello(app)),
        Cmd::Stop => belt::order(app, Order::Stop).map(|()| json!({})),
        Cmd::Set { speed, incline } => {
            let (connected, last, guided) = belt::link_state(app);
            let d = last.filter(|_| connected).ok_or("la cinta no está conectada")?;
            if d.phase != Phase::Running {
                return Err("la cinta no está en marcha: la arranca quien está encima".into());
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
    let mut rx = handle.state::<App>().link.tx.subscribe();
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
                    Ok(r) => match apply(&handle.state::<App>(), r.cmd) {
                        Ok(v) => json!({ "type": "ok", "id": r.id, "result": v }).to_string(),
                        Err(e) => json!({ "type": "error", "id": r.id, "error": e }).to_string(),
                    },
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
    let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)).await {
        Ok(l) => l,
        Err(e) => return eprintln!("el enlace con otros programas no está disponible: {e}"),
    };
    while let Ok((stream, _)) = listener.accept().await {
        let _ = stream.set_nodelay(true);
        tauri::async_runtime::spawn(client(handle.clone(), stream));
    }
}
