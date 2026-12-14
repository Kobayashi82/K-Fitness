//! La cinta tal como la lee la app, sin darle órdenes: conexiones, cortes y cuántos datos llegan. Durante un minuto.
//! Antes, soltarla en Ajustes. `cargo run -p kfitness-devices --example cinta_app`

use std::{sync::atomic::AtomicBool, time::{Duration, Instant}};

use kfitness_devices::treadmill::{Event, watch};

#[tokio::main]
async fn main() {
    static ON: AtomicBool = AtomicBool::new(true);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let (_orders, orders) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(watch(tx, orders, &ON));
    let (start, mut n, mut last) = (Instant::now(), 0, None);
    while start.elapsed() < Duration::from_secs(60) {
        let Ok(Some(ev)) = tokio::time::timeout(Duration::from_secs(1), rx.recv()).await else { continue };
        let t = start.elapsed().as_secs_f32();
        match ev {
            Event::Data(d) => {
                n += 1;
                if last.replace(d.phase) != Some(d.phase) {
                    println!("{t:5.1}  {d:?}");
                }
            }
            e => println!("{t:5.1}  {e:?}"),
        }
    }
    println!("{n} datos");
}
