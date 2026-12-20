//! El cuerpo en 3D de unas fotos: cuerpo <carpeta de los modelos> <gpu|cpu> <foto.jpg>…  Los 70 puntos, en JSON, o null.
use kfitness_pose::{Image, People, Solids};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (t, gpu) = (Instant::now(), a[1] == "gpu");
    let (s, p) = (Solids::new(a[0].as_ref(), gpu)?, People::new()?);
    eprintln!("cargar: {} ms", t.elapsed().as_millis());
    for f in &a[2..] {
        let img = Image::jpeg(&std::fs::read(f)?)?;
        let t = Instant::now();
        let r = if gpu { s.find(&img)? } else { Some(s.pose(&img, p.find(&img, 0.3)?.1)?) };
        eprintln!("{:.1} ms {f}", t.elapsed().as_secs_f64() * 1e3);
        println!("{}", r.map_or("null".into(), |r| format!("{:?}", r.joints)));
    }
    Ok(())
}
