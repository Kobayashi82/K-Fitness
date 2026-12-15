//! Pasa por los contadores unos puntos grabados: [[segundos, _, [[x, y, se ve]; 33] o null], …]
use kfitness_core::moves::{Body, Squats, Steps};

fn main() -> anyhow::Result<()> {
    let all: Vec<(f64, serde_json::Value, Option<Vec<[f32; 3]>>)> = serde_json::from_str(&std::fs::read_to_string(std::env::args().nth(1).unwrap())?)?;
    let wide: f32 = std::env::args().nth(2).map_or(1.333, |w| w.parse().unwrap());
    let (mut s, mut p) = (Squats::default(), Steps::default());
    let mut last = (0, 0, false, None);
    for (t, _, b) in all {
        let b: Option<Body> = b.and_then(|b| b.try_into().ok());
        s.feed(t, b.as_ref(), wide, true);
        p.feed(t, b.as_ref(), wide);
        let now = (s.n, s.short, s.ready(), p.walking());
        if now != last {
            println!("{t:6.1} s: {} sentadillas, {} cortas, {}, andando {:?}", now.0, now.1, if now.2 { "listo" } else { "buscando" }, now.3);
            last = now;
        }
    }
    Ok(())
}
