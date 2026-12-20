//! Pasa por el entrenador unos puntos grabados: repeticiones <puntos.json> <ejercicio> [ancho/alto de la imagen]
//! El archivo: [[segundos, contando, [[x, y, se ve]; 33] o null], …]
//! Con `-`, varias tomas por la entrada, una por línea ({"id", "ancho", "toma"}), y una línea de resultado para cada una.
use std::io::BufRead;

use kfitness_core::{coach::Coach, moves::{Body, Floor, Steps}};

type Take = Vec<(f64, serde_json::Value, Option<Vec<[f32; 3]>>)>;

#[derive(serde::Deserialize)]
struct Job {
    id: String,
    ancho: f32,
    toma: Take,
    /// Los mismos puntos en 3D: si vienen, se mira con ellos.
    #[serde(default)]
    solido: Vec<Vec<[f32; 3]>>,
    /// Hacia dónde cae el suelo para esa cámara.
    #[serde(default)]
    suelo: [f32; 3],
}

fn main() -> anyhow::Result<()> {
    let arg = |n| std::env::args().nth(n);
    if arg(1).as_deref() == Some("-") {
        for line in std::io::stdin().lock().lines() {
            let j: Job = serde_json::from_str(&line?)?;
            let Some(mut c) = Coach::new(&j.id) else {
                println!("null");
                continue;
            };
            let (mut said, mut held, mut run, mut last) = (vec![], 0, 0, 0);
            c.floor = Floor::known(j.suelo);
            let mut solid = j.solido.into_iter();
            for (t, on, b) in j.toma {
                let on = on.as_bool().unwrap_or(true);
                match solid.next().and_then(|s| s.try_into().ok()) {
                    Some(s) => _ = c.feed_solid(t, &s, on),
                    None => c.feed(t, b.and_then(|b| b.try_into().ok()).as_ref(), j.ancho, on),
                }
                (run, held) = (run + on as u32, held + (on && c.hold) as u32);
                if c.faults != last {
                    said.push(c.fault);
                    last = c.faults;
                }
            }
            println!("{}", serde_json::json!({ "n": c.n, "fallos": said, "aguanta": held as f32 / run.max(1) as f32 }));
        }
        return Ok(());
    }
    let all: Take = serde_json::from_str(&std::fs::read_to_string(arg(1).unwrap())?)?;
    let wide: f32 = arg(3).map_or(1.333, |w| w.parse().unwrap());
    let (mut c, mut p) = (Coach::new(&arg(2).unwrap()).expect("ese ejercicio no se sabe mirar"), Steps::default());
    let mut last = (u32::MAX, 0, false, None);
    for (t, _, b) in all {
        let b: Option<Body> = b.and_then(|b| b.try_into().ok());
        c.feed(t, b.as_ref(), wide, true);
        p.feed(t, b.as_ref(), wide);
        let now = (c.n, c.faults, c.hold, p.walking());
        if now != last {
            println!("{t:6.1} s: {} hechas, {} fallos ({}), postura {}, listo {}, andando {:?}", c.n, c.faults, c.fault, c.hold, c.ready, now.3);
            last = now;
        }
    }
    Ok(())
}
