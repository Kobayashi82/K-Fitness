//! Cuenta con las piernas en 3D de una grabación: solidas <puntos.json de nuevos.py> <ejercicio> <desde> <hasta> <por segundo>
use kfitness_core::{coach::Coach, moves::Legs};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let all: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&a[0])?)?;
    let (from, to, fps): (usize, usize, f64) = (a[2].parse()?, a[3].parse()?, a[4].parse()?);
    let mut c = Coach::new(&a[1]).expect("ese ejercicio no se sabe mirar");
    let mut last = (u32::MAX, 0, false);
    for (i, r) in all.iter().enumerate().take(to).skip(from) {
        let t = i as f64 / fps;
        let Ok(p) = serde_json::from_value::<Vec<[f32; 3]>>(r["p3"].clone()) else { continue };
        if r["personas"][0][0].as_f64() < Some(0.7) {
            continue;
        }
        let flat: Vec<[f32; 2]> = serde_json::from_value(r["p2"].clone())?;
        let mut b = [[0.5, 0.5, 0.1]; 33];
        for (to, from) in [(11, 5), (12, 6), (23, 9), (24, 10), (25, 11), (26, 12), (27, 13), (28, 14)] {
            b[to] = [flat[from][0] / 640.0, flat[from][1] / 480.0, 0.9];
        }
        c.legs(t, Legs::from_joints(&p));
        c.feed(t, Some(&b), 1.333, true);
        let now = (c.n, c.faults, c.ready);
        if now != last {
            println!("{t:6.1} s: {} hechas, {} fallos ({}), listo {}", c.n, c.faults, c.fault, c.ready);
            last = now;
        }
    }
    Ok(())
}
