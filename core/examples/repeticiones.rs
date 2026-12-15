//! Pasa por el entrenador unos puntos grabados: repeticiones <puntos.json> <ejercicio> [ancho/alto de la imagen]
//! El archivo: [[segundos, _, [[x, y, se ve]; 33] o null], …]
use kfitness_core::{coach::Coach, moves::{Body, Steps}};

fn main() -> anyhow::Result<()> {
    let arg = |n| std::env::args().nth(n);
    let all: Vec<(f64, serde_json::Value, Option<Vec<[f32; 3]>>)> = serde_json::from_str(&std::fs::read_to_string(arg(1).unwrap())?)?;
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
