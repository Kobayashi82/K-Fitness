//! Pasa por el entrenador una grabación en 3D: solidas <puntos.json de nuevos.py> <ejercicio> <desde> <hasta> <por segundo>
//! El suelo se aprende de toda la grabación hasta `desde`, como en K-Fitness.
use kfitness_core::{coach::Coach, moves::{self, Legs}};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let all: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&a[0])?)?;
    let (from, to, fps): (usize, usize, f64) = (a[2].parse()?, a[3].parse()?, a[4].parse()?);
    let mut c = Coach::new(&a[1]).expect("ese ejercicio no se sabe mirar");
    let (mut last, mut held, mut run) = ((u32::MAX, 0, false, false), 0, 0);
    for (i, r) in all.iter().enumerate().take(to) {
        let t = i as f64 / fps;
        let body = serde_json::from_value::<Vec<[f32; 3]>>(r["p3"].clone()).ok().filter(|_| r["personas"][0][0].as_f64() >= Some(0.7)).map(|p| moves::solid(&p));
        if i < from {
            if let Some(s) = body {
                c.floor.learn(&Legs::of(&s));
            }
            continue;
        }
        match body {
            Some(s) => _ = c.feed_solid(t, &s, true),
            None => c.feed(t, None, 1.0, true),
        }
        (run, held) = (run + 1, held + c.hold as u32);
        let now = (c.n, c.faults, c.ready, c.hold);
        if now != last {
            println!("{t:6.1} s: {} hechas, {} fallos ({}), listo {}, postura {}", c.n, c.faults, c.fault, c.ready, c.hold);
            last = now;
        }
    }
    println!("postura el {:.0} %", held as f32 * 100.0 / run.max(1) as f32);
    Ok(())
}
