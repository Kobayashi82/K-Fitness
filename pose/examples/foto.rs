//! Los puntos de unas fotos, en JSON, y lo que se tarda: foto <foto.jpg>…
use kfitness_pose::{Finder, Image};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let t = Instant::now();
    let mut f = Finder::new()?;
    eprintln!("cargar: {} ms", t.elapsed().as_millis());
    for p in std::env::args().skip(1) {
        let bytes = std::fs::read(&p)?;
        let t = Instant::now();
        let img = Image::jpeg(&bytes)?;
        let jpeg = t.elapsed();
        let mut one = f.another();
        let t = Instant::now();
        one.find(&img)?;
        let first = t.elapsed();
        let t = Instant::now();
        let mut r = None;
        for _ in 0..50 { r = one.find(&img)?; }
        eprintln!("{p}: {}x{} jpeg {:.1} ms, buscar {:.1} ms, seguir {:.1} ms, segura {:.2} {:.2}", img.w, img.h, jpeg.as_secs_f64() * 1e3, first.as_secs_f64() * 1e3, t.elapsed().as_secs_f64() * 20.0, one.sure.0, one.sure.1);
        println!("{}", r.map_or("[]".into(), |r| format!("[{}]", r.map(|p| format!("[{:.4},{:.4},{:.2}]", p.x, p.y, p.seen)).join(","))));
    }
    f.find(&Image { w: 8, h: 8, data: vec![0; 192] })?;
    Ok(())
}
