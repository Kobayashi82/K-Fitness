//! Cinta MERACH T12: lee por Bluetooth (FTMS) lo que va haciendo. Solo lee, nunca le manda órdenes.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use anyhow::{Context, Result, anyhow};
use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

const NAME: &str = "MRK-T12";
/// Treadmill Data.
const DATA: Uuid = Uuid::from_u128(0x00002acd_0000_1000_8000_00805f9b34fb);
/// Manda un dato por segundo: si calla este tiempo, se ha apagado o está lejos.
const SILENCE: Duration = Duration::from_secs(10);

/// Lo que marca la cinta. Los totales son desde que arrancó la banda; al pararla vuelven a cero.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Data {
    /// km/h
    pub speed: f64,
    /// %
    pub incline: f64,
    pub meters: f64,
    pub seconds: i64,
    pub kcal: i64,
    /// De los agarres; 0 si no los está tocando nadie. Tarda más de un minuto en acercarse al de verdad.
    pub pulse: i64,
}

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Connected,
    Data(Data),
    Disconnected,
}

/// Trama de FTMS: unas banderas y, detrás, solo los campos que anuncian. La cinta reparte los datos en dos; la que no trae
/// el tiempo no interesa.
pub fn parse(b: &[u8]) -> Option<Data> {
    let flags = u16::from_le_bytes([*b.first()?, *b.get(1)?]);
    let mut at = 2;
    let mut take = |n: usize| -> Option<i64> {
        let v = b.get(at..at + n)?.iter().rev().fold(0, |v, x| v << 8 | *x as i64);
        at += n;
        Some(v)
    };
    let has = |bit: u16| flags & (1 << bit) != 0;
    let mut d = Data::default();
    // Al revés que las demás: a 0, hay velocidad.
    if has(0) {
        return None;
    }
    d.speed = take(2)? as f64 / 100.0;
    if has(1) {
        take(2)?;
    }
    if has(2) {
        d.meters = take(3)? as f64;
    }
    if has(3) {
        d.incline = take(2)? as u16 as i16 as f64 / 10.0;
        take(2)?;
    }
    if has(4) {
        take(4)?;
    }
    if has(5) {
        take(1)?;
    }
    if has(6) {
        take(1)?;
    }
    if has(7) {
        d.kcal = take(2)?;
        take(3)?;
    }
    if has(8) {
        d.pulse = take(1)?;
    }
    if has(9) {
        take(1)?;
    }
    if !has(10) {
        return None;
    }
    d.seconds = take(2)?;
    Some(d)
}

/// Busca la cinta y atiende cada conexión, para siempre. Con `on` a falso la suelta: solo admite un programa a la vez.
pub async fn watch(tx: UnboundedSender<Event>, on: &AtomicBool) {
    while !tx.is_closed() {
        if on.load(Ordering::Relaxed)
            && let Err(e) = session(&tx, on).await
        {
            eprintln!("cinta: {e:#}");
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

async fn find(central: &Adapter, on: &AtomicBool) -> Result<Option<Peripheral>> {
    while on.load(Ordering::Relaxed) {
        for p in central.peripherals().await? {
            if p.properties().await?.and_then(|d| d.local_name).is_some_and(|n| n.starts_with(NAME)) {
                return Ok(Some(p));
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Ok(None)
}

async fn session(tx: &UnboundedSender<Event>, on: &AtomicBool) -> Result<()> {
    let central = Manager::new().await?.adapters().await?.into_iter().next().ok_or_else(|| anyhow!("no hay adaptador Bluetooth"))?;
    central.start_scan(ScanFilter::default()).await?;
    let found = find(&central, on).await;
    central.stop_scan().await.ok();
    let Some(p) = found? else { return Ok(()) };
    let result = read(&p, tx, on).await;
    p.disconnect().await.ok();
    let _ = tx.send(Event::Disconnected);
    result
}

async fn read(p: &Peripheral, tx: &UnboundedSender<Event>, on: &AtomicBool) -> Result<()> {
    p.connect().await.context("no se pudo conectar")?;
    p.discover_services().await?;
    let data = p.characteristics().into_iter().find(|c| c.uuid == DATA).ok_or_else(|| anyhow!("no da datos de cinta"))?;
    let mut notes = p.notifications().await?;
    p.subscribe(&data).await?;
    let _ = tx.send(Event::Connected);
    while on.load(Ordering::Relaxed) {
        let Ok(Some(n)) = tokio::time::timeout(SILENCE, notes.next()).await else { break };
        if n.uuid == DATA
            && let Some(d) = parse(&n.value)
        {
            let _ = tx.send(Event::Data(d));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_real_frames() {
        // Grabadas de la cinta: 2 km/h al 15 %, y la segunda parte del mismo dato.
        let a = [0x8c, 0x05, 0xc8, 0x00, 0x6e, 0x00, 0x00, 0x96, 0x00, 0x87, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x64, 0x00];
        assert_eq!(parse(&a), Some(Data { speed: 2.0, incline: 15.0, meters: 110.0, seconds: 100, kcal: 8, pulse: 0 }));
        assert_eq!(parse(&[0x10, 0x20, 0xc8, 0x00, 0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]), None);
        assert_eq!(parse(&a[..10]), None, "cortada");
        assert_eq!(parse(&[]), None);
    }
}
