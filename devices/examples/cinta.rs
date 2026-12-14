//! Busca la cinta (`MRK-…`), enseña sus servicios y escucha sus datos. Solo lee: no le manda órdenes.
//! `cargo run -p kfitness-devices --example cinta`

use std::time::Duration;

use btleplug::api::{Central, CharPropFlags, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::Manager;
use futures::StreamExt;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let central = Manager::new().await?.adapters().await?.into_iter().next().expect("no hay adaptador Bluetooth");
    central.start_scan(ScanFilter::default()).await?;
    tokio::time::sleep(Duration::from_secs(20)).await;
    let mut cinta = None;
    for p in central.peripherals().await? {
        let Some(d) = p.properties().await? else { continue };
        let Some(nombre) = d.local_name else { continue };
        println!("{nombre}  {:?} dBm  {:?}", d.rssi, d.services);
        if nombre.to_uppercase().starts_with("MRK") {
            cinta = Some(p);
        }
    }
    central.stop_scan().await?;
    let Some(p) = cinta else {
        println!("La cinta no aparece.");
        return Ok(());
    };
    p.connect().await?;
    p.discover_services().await?;
    let mut datos = p.notifications().await?;
    for c in p.characteristics() {
        println!("{} / {}  {:?}", c.service_uuid, c.uuid, c.properties);
        if c.properties.contains(CharPropFlags::READ) {
            println!("    = {:02x?}", p.read(&c).await);
        }
        if c.properties.contains(CharPropFlags::NOTIFY) {
            println!("    escuchando: {:?}", p.subscribe(&c).await);
        }
    }
    let _ = tokio::time::timeout(Duration::from_secs(20), async {
        while let Some(n) = datos.next().await {
            println!("{}  {:02x?}", n.uuid, n.value);
        }
    })
    .await;
    p.disconnect().await?;
    Ok(())
}
