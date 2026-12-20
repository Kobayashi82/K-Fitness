//! Los puntos de una carpeta de fotos seguidas, como los saca K-Fitness: serie <fotos por segundo> <foto.jpg>…
//! Una línea por foto, en JSON: los 33 puntos, o null si no ve a nadie.
use kfitness_pose::{Finder, Image, Smooth};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let dt = 1.0 / args.next().and_then(|a| a.parse::<f32>().ok()).unwrap_or(10.0);
    let (mut f, mut smooth) = (Finder::new()?, Smooth::default());
    for p in args {
        let found = f.find(&Image::jpeg(&std::fs::read(&p)?)?)?;
        println!("{}", smooth.apply(found, dt).map_or("null".into(), |r| format!("[{}]", r.map(|p| format!("[{:.4},{:.4},{:.2}]", p.x, p.y, p.seen)).join(","))));
    }
    Ok(())
}
