//! Conexión Bluetooth con la báscula.
//!
//! `watch` se queda buscando la báscula. Cuando alguien se sube, la báscula se despierta y se anuncia;
//! entonces se conecta, hace la conversación (ver `docs/PROTOCOLO.md`) y va enviando `Event`s. Al
//! apagarse la báscula se desconecta y vuelve a buscar.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow};
use btleplug::api::{Central, CentralEvent, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt;
use serde::Serialize;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

use crate::protocol::{self, Frame, LiveState};

pub const SCALE_NAME: &str = "SEB-Scale";
const NOTIFY: Uuid = Uuid::from_u128(0x0000fff1_0000_1000_8000_00805f9b34fb);
const WRITE: Uuid = Uuid::from_u128(0x0000fff2_0000_1000_8000_00805f9b34fb);
/// Si la báscula no envía nada en este tiempo, se da la sesión por terminada.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    /// Buscando la báscula (está dormida hasta que alguien se sube).
    Searching,
    Connected { address: String },
    /// Peso en directo mientras se estabiliza.
    Live { weight: f64, stable: bool, impedance: bool },
    /// Medida terminada. `r50`/`r500` a 0 si no se midió la impedancia.
    Measured { timestamp: i64, weight: f64, r50: i32, r500: i32 },
    /// Pesada guardada en la báscula (hecha sin conexión).
    Stored { timestamp: i64, weight: f64, r50: i32, r500: i32 },
    Disconnected,
    Error { message: String },
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

async fn adapter() -> Result<Adapter> {
    let manager = Manager::new().await.context("no se pudo iniciar Bluetooth")?;
    manager.adapters().await?.into_iter().next().ok_or_else(|| anyhow!("no hay adaptador Bluetooth"))
}

async fn is_scale(p: &Peripheral) -> bool {
    matches!(p.properties().await, Ok(Some(props)) if props.local_name.as_deref() == Some(SCALE_NAME))
}

/// Espera a que la báscula se anuncie.
async fn find_scale(central: &Adapter) -> Result<Peripheral> {
    let mut events = central.events().await?;
    central.start_scan(ScanFilter::default()).await?;
    for p in central.peripherals().await? {
        if is_scale(&p).await {
            central.stop_scan().await.ok();
            return Ok(p);
        }
    }
    while let Some(ev) = events.next().await {
        let id = match ev {
            CentralEvent::DeviceDiscovered(id) | CentralEvent::DeviceUpdated(id) => id,
            _ => continue,
        };
        if let Ok(p) = central.peripheral(&id).await
            && is_scale(&p).await
        {
            central.stop_scan().await.ok();
            return Ok(p);
        }
    }
    Err(anyhow!("la búsqueda Bluetooth terminó"))
}

/// Busca la báscula y atiende cada sesión, para siempre.
pub async fn watch(tx: UnboundedSender<Event>) {
    loop {
        if let Err(e) = watch_once(&tx).await {
            let _ = tx.send(Event::Error { message: format!("{e:#}") });
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
        if tx.is_closed() {
            return;
        }
    }
}

async fn watch_once(tx: &UnboundedSender<Event>) -> Result<()> {
    let central = adapter().await?;
    let _ = tx.send(Event::Searching);
    let Ok(found) = tokio::time::timeout(crate::AGAIN, find_scale(&central)).await else {
        central.stop_scan().await.ok();
        return Ok(());
    };
    let p = found?;
    let result = session(&p, tx).await;
    p.disconnect().await.ok();
    let _ = tx.send(Event::Disconnected);
    result
}

struct Link {
    p: Peripheral,
    write: Characteristic,
}

impl Link {
    async fn send(&self, data: &[u8]) -> Result<()> {
        // Con confirmación: sin ella la báscula ignora la configuración.
        self.p.write(&self.write, data, WriteType::WithResponse).await.context("error al escribir en la báscula")
    }
}

/// Una sesión: desde que se conecta hasta que la báscula se apaga.
async fn session(p: &Peripheral, tx: &UnboundedSender<Event>) -> Result<()> {
    // Recién despierta, el primer intento a veces falla en Windows («Not connected»).
    let mut attempt = 0;
    loop {
        attempt += 1;
        match async {
            p.connect().await?;
            p.discover_services().await
        }
        .await
        {
            Ok(()) => break,
            Err(_) if attempt < 3 => tokio::time::sleep(Duration::from_millis(500)).await,
            Err(e) => return Err(e).context("no se pudo conectar con la báscula"),
        }
    }
    let chars = p.characteristics();
    let find = |u: Uuid| chars.iter().find(|c| c.uuid == u).cloned();
    let notify = find(NOTIFY).ok_or_else(|| anyhow!("la báscula no tiene FFF1"))?;
    let write = find(WRITE).ok_or_else(|| anyhow!("la báscula no tiene FFF2"))?;
    let _ = tx.send(Event::Connected { address: p.address().to_string() });

    let mut notes = p.notifications().await?;
    p.subscribe(&notify).await?;
    let link = Link { p: p.clone(), write };

    let mut protocol = 0xFF;
    let mut last_config: Option<Instant> = None;
    let mut stable_weight: Option<f64> = None;
    let mut done = false;

    loop {
        let note = match tokio::time::timeout(IDLE_TIMEOUT, notes.next()).await {
            Ok(Some(n)) => n,
            Ok(None) | Err(_) => break, // desconectada o callada
        };
        if note.uuid != NOTIFY {
            continue;
        }
        match protocol::parse(&note.value) {
            Some(Frame::Info { protocol: pr }) => {
                protocol = pr;
                // Se repite hasta que la configuración entra; reintentar cada 2 s.
                if last_config.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                    last_config = Some(Instant::now());
                    link.send(&protocol::cmd_config(protocol)).await?;
                    link.send(&protocol::cmd_time()).await?;
                }
            }
            Some(Frame::TimeRequest) => link.send(&protocol::cmd_time_reply(protocol)).await?,
            Some(Frame::Handshake) => {
                for cmd in protocol::cmd_handshake(protocol) {
                    link.send(&cmd).await?;
                }
            }
            Some(Frame::Live(l)) => {
                let stable = l.state == LiveState::Stable;
                let _ = tx.send(Event::Live {
                    weight: l.weight_kg,
                    stable,
                    impedance: l.state == LiveState::Impedance,
                });
                if stable {
                    stable_weight = Some(l.weight_kg);
                }
                if stable && l.r50 > 0 && !done {
                    done = true;
                    let _ = tx.send(Event::Measured { timestamp: now(), weight: l.weight_kg, r50: l.r50, r500: l.r500 });
                    link.send(&protocol::cmd_ack(protocol)).await.ok();
                }
            }
            Some(Frame::Stored(s)) => {
                if s.weight_kg > 0.0 {
                    let _ = tx.send(Event::Stored { timestamp: s.timestamp, weight: s.weight_kg, r50: s.r50, r500: s.r500 });
                }
            }
            Some(Frame::Other(_)) | None => {}
        }
    }

    // Peso estable pero sin impedancia (con calcetines, mal apoyado…): solo peso.
    if !done && let Some(w) = stable_weight {
        let _ = tx.send(Event::Measured { timestamp: now(), weight: w, r50: 0, r500: 0 });
    }
    Ok(())
}
