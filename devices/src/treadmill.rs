//! Cinta MERACH T12 por Bluetooth: lo que va haciendo y, en una sesión guiada, cambiar la velocidad y la inclinación.
//!
//! Anuncia FTMS, el protocolo estándar, pero por ahí rechaza las órdenes y en pausa manda todo a cero, igual que parada.
//! Por FitShow hace caso y distingue la pausa. Tramas: `02 <carga> <xor> 03`. Órdenes sacadas de qdomyos-zwift.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use anyhow::{Context, Result, anyhow};
use btleplug::api::{Central, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use uuid::Uuid;

const NAME: &str = "MRK-T12";
/// Los datos de FTMS no se usan, pero sin escucharlos la cinta no manda el estado.
const FTMS: Uuid = Uuid::from_u128(0x00002acd_0000_1000_8000_00805f9b34fb);
const STATUS: Uuid = Uuid::from_u128(0x0000fff1_0000_1000_8000_00805f9b34fb);
const ORDERS: Uuid = Uuid::from_u128(0x0000fff2_0000_1000_8000_00805f9b34fb);
/// Canal propio de MERACH: hay que saludar antes de dar órdenes.
const HELLO: Uuid = Uuid::from_u128(0x59554c55_0000_6666_8888_4d4552414348);
/// Manda dos datos por segundo: si calla este tiempo, se ha apagado o está lejos.
const SILENCE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    /// Cuenta atrás antes de moverse.
    Countdown,
    Running,
    /// Frenando.
    Stopping,
    Paused,
    /// Avería o llave de seguridad quitada.
    Fault,
}

/// Lo que marca la cinta. Los totales son desde que arrancó y siguen tras una pausa; parada, están a cero.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Data {
    pub phase: Phase,
    /// km/h
    pub speed: f64,
    /// %
    pub incline: f64,
    pub meters: f64,
    pub seconds: i64,
    /// De los agarres; 0 si no los está tocando nadie. Tarda más de un minuto en acercarse al de verdad.
    pub pulse: i64,
}

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Connected,
    Data(Data),
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    /// Ponerla en marcha, o seguir tras una pausa. Siempre hace su cuenta atrás (unos 3 segundos) y sale a 0,8 km/h.
    Start,
    Set { speed: f64, incline: f64 },
    Stop,
}

fn frame(load: &[u8]) -> Vec<u8> {
    let mut f = vec![0x02];
    f.extend(load);
    f.extend([load.iter().fold(0, |x, b| x ^ b), 0x03]);
    f
}

impl Order {
    fn bytes(self) -> Vec<u8> {
        match self {
            Order::Start => frame(&[0x53, 0x09]),
            // Fuera de lo que da la cinta, nunca.
            Order::Set { speed, incline } => frame(&[0x53, 0x02, (speed.clamp(0.8, 12.0) * 10.0).round() as u8, incline.clamp(0.0, 15.0).round() as u8]),
            Order::Stop => frame(&[0x53, 0x03]),
        }
    }
}

/// Trama de estado. `None` si es otra cosa o ha llegado mal.
pub fn parse(b: &[u8]) -> Option<Data> {
    let load = b.strip_prefix(&[0x02])?.strip_suffix(&[0x03])?;
    let (sum, load) = load.split_last()?;
    if load.len() < 2 || load[0] != 0x51 || load.iter().fold(0, |x, b| x ^ b) != *sum {
        return None;
    }
    let phase = match load[1] {
        2 => Phase::Countdown,
        3 => Phase::Running,
        4 => Phase::Stopping,
        5 | 6 => Phase::Fault,
        10 => Phase::Paused,
        _ => Phase::Idle,
    };
    if load.len() < 14 {
        // En marcha, sin la cuenta no vale: parecería que ha vuelto a cero.
        if matches!(phase, Phase::Running | Phase::Stopping) {
            return None;
        }
        return Some(Data { phase, ..Data::default() });
    }
    let word = |i: usize| u16::from_le_bytes([load[i], load[i + 1]]) as i64;
    Some(Data { phase, speed: load[2] as f64 / 10.0, incline: load[3] as i8 as f64, seconds: word(4), meters: word(6) as f64, pulse: load[12] as i64 })
}

/// Busca la cinta y atiende cada conexión, para siempre. Con `on` a falso la suelta: solo admite un programa a la vez.
pub async fn watch(tx: UnboundedSender<Event>, mut orders: UnboundedReceiver<Order>, on: &AtomicBool) {
    while !tx.is_closed() {
        if on.load(Ordering::Relaxed)
            && let Err(e) = session(&tx, &mut orders, on).await
        {
            crate::log(&format!("cinta: {e:#}"));
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

async fn find(central: &Adapter, on: &AtomicBool) -> Result<Option<Peripheral>> {
    let start = std::time::Instant::now();
    while on.load(Ordering::Relaxed) && start.elapsed() < crate::AGAIN {
        for p in central.peripherals().await? {
            if p.properties().await?.and_then(|d| d.local_name).is_some_and(|n| n.starts_with(NAME)) {
                return Ok(Some(p));
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Ok(None)
}

async fn session(tx: &UnboundedSender<Event>, orders: &mut UnboundedReceiver<Order>, on: &AtomicBool) -> Result<()> {
    let central = Manager::new().await?.adapters().await?.into_iter().next().ok_or_else(|| anyhow!("no hay adaptador Bluetooth"))?;
    central.start_scan(ScanFilter::default()).await?;
    let found = find(&central, on).await;
    central.stop_scan().await.ok();
    let Some(p) = found? else { return Ok(()) };
    let result = attend(&p, tx, orders, on).await;
    p.disconnect().await.ok();
    let _ = tx.send(Event::Disconnected);
    result
}

async fn attend(p: &Peripheral, tx: &UnboundedSender<Event>, orders: &mut UnboundedReceiver<Order>, on: &AtomicBool) -> Result<()> {
    p.connect().await.context("no se pudo conectar")?;
    p.discover_services().await?;
    let all = p.characteristics();
    let get = |u: Uuid| all.iter().find(|c| c.uuid == u).cloned().ok_or_else(|| anyhow!("a la cinta le falta {u}"));
    let (status, write, hello): (Characteristic, _, _) = (get(STATUS)?, get(ORDERS)?, get(HELLO)?);
    let mut notes = p.notifications().await?;
    p.subscribe(&get(FTMS)?).await?;
    p.subscribe(&status).await?;
    let _ = tx.send(Event::Connected);
    // Una orden dada sin conexión ya no vale: la cinta se movería cuando nadie lo espera.
    while orders.try_recv().is_ok() {}
    let mut greeted = false;
    while on.load(Ordering::Relaxed) {
        tokio::select! {
            n = tokio::time::timeout(SILENCE, notes.next()) => {
                let Ok(Some(n)) = n else { break };
                if n.uuid == STATUS
                    && let Some(d) = parse(&n.value)
                {
                    let _ = tx.send(Event::Data(d));
                }
            }
            Some(mut o) = orders.recv() => {
                // Mientras recibe órdenes no manda datos (calla 1,5 s tras cada una): de las que esperan, solo la última.
                while let Ok(n) = orders.try_recv() {
                    if !(o == Order::Stop && matches!(n, Order::Set { .. })) {
                        o = n;
                    }
                }
                if !greeted {
                    p.write(&hello, &[0xaa, 0x01, 0x00, 0x01, 0x55], WriteType::WithResponse).await.context("no responde al saludo")?;
                    greeted = true;
                }
                p.write(&write, &o.bytes(), WriteType::WithResponse).await.context("no ha llegado una orden")?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn reads_a_real_recording() {
        // Arrancar, subir velocidad e inclinación, pausa de 11 segundos, seguir y parar.
        let all: Vec<Data> = include_str!("../../core/tests/cinta-pausa.txt").lines().map(|l| parse(&hex(l.split_once(' ').unwrap().1)).expect(l)).collect();
        let mut phases: Vec<_> = all.iter().map(|d| d.phase).collect();
        phases.dedup();
        use Phase::*;
        assert_eq!(phases, [Countdown, Running, Stopping, Paused, Countdown, Running, Stopping, Paused, Idle]);
        let paused = all.iter().find(|d| d.phase == Paused).unwrap();
        assert_eq!((paused.seconds, paused.meters), (27, 20.0), "en pausa conserva la cuenta");
        assert!(all.iter().any(|d| d.speed == 5.0 && d.incline == 6.0));
    }

    #[test]
    fn broken_frames() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&[0x02, 0x51, 0x00, 0x50, 0x03]), None, "la suma no cuadra");
        assert_eq!(parse(&[0x02, 0x53, 0x03, 0x50, 0x03]), None, "respuesta a una orden");
        assert_eq!(parse(&[0x02, 0x51, 0x03, 0x52, 0x03]), None, "en marcha y sin cuenta");
    }

    #[test]
    fn orders_that_were_tried_on_the_belt() {
        assert_eq!(Order::Set { speed: 2.0, incline: 15.0 }.bytes(), hex("025302140f4a03"));
        assert_eq!(Order::Start.bytes(), hex("0253095a03"));
        assert_eq!(Order::Stop.bytes(), hex("0253035003"));
        assert_eq!(Order::Set { speed: 40.0, incline: 90.0 }.bytes(), Order::Set { speed: 12.0, incline: 15.0 }.bytes());
    }
}
