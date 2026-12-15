//! Si hay alguien en unas fotos: alguien <foto.jpg>…
use kfitness_pose::{Image, People};

fn main() -> anyhow::Result<()> {
    let p = People::new()?;
    for f in std::env::args().skip(1) {
        let img = Image::jpeg(&std::fs::read(&f)?)?;
        let t = std::time::Instant::now();
        let r = p.find(&img, 0.0)?;
        println!("{:.2} {:?} {:.0} ms {f}", r.0, r.1.map(|v| v.round()), t.elapsed().as_secs_f64() * 1e3);
    }
    Ok(())
}
