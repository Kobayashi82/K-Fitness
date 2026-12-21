//! El cuerpo en 3D, con RF-DETR (quién hay) e InstantHMR (cómo está), por ONNX Runtime. En la gráfica, con DirectML: unos
//! 35 ms por imagen y 500 MB. En la CPU, solo la postura, con el recuadro de `People`: para mirar la silla de vez en cuando.
//!
//! Lo que no ve bien se lo inventa: con las piernas fuera de la imagen, las pone donde le parece.

use std::path::Path;
use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result, anyhow, bail};
use ort::{ep, environment::Environment, session::Session, value::Tensor};

use crate::{Image, POINTS, Point};

/// Los puntos que da, los de MHR: 5-6 hombros, 9-10 caderas, 11-12 rodillas, 13-14 tobillos. Primero, el lado izquierdo.
pub const JOINTS: usize = 70;
const SEE: usize = 576;
const SIDE: usize = 288;
/// Los dos recortes de cada persona, sobre su recuadro agrandado: el detector los da más justos que los del entrenamiento.
const SCALES: [f32; 2] = [0.9, 0.7];
const LOOSE: f32 = 1.0 / 0.866;
const MARGIN: f32 = 1.2;
/// Una persona de verdad pasa de 0,85; una mano o una tela delante de la cámara llegan a 0,66.
const SURE: f32 = 0.7;
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const DEV: [f32; 3] = [0.229, 0.224, 0.225];

/// Qué punto de los 70 es cada uno de los 33 de siempre. Los de la cara que no se usan van a la nariz.
const SAME: [usize; POINTS] = [0, 1, 1, 1, 2, 2, 2, 3, 4, 0, 0, 5, 6, 7, 8, 62, 41, 58, 37, 46, 25, 42, 21, 9, 10, 11, 12, 13, 14, 17, 20, 15, 18];

pub struct Solid {
    /// Los 33 de siempre, sobre la imagen.
    pub points: [Point; POINTS],
    /// En metros, desde el centro del cuerpo: x a la derecha de la imagen, y hacia abajo, z hacia el fondo.
    pub joints: [[f32; 3]; JOINTS],
}

pub struct Solids {
    people: Option<Mutex<Session>>,
    net: Mutex<Session>,
    body: Mutex<Session>,
}

fn bad(e: impl std::fmt::Display) -> anyhow::Error {
    anyhow!("{e}")
}

fn environment(dir: &Path) -> Result<&'static Environment> {
    static ENV: OnceLock<std::result::Result<Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| {
        // El DirectML de Windows es más viejo que el que necesita: se carga antes el suyo.
        ort::util::preload_dylib(dir.join("DirectML.dll")).map_err(|e| e.to_string())?;
        ort::init_from(dir.join("onnxruntime.dll")).map_err(|e| e.to_string())?.with_name("kfitness").with_telemetry(false).build().map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| anyhow!("{e}"))
}

fn open(dir: &Path, name: &str, gpu: bool) -> Result<Session> {
    let mut b = Session::builder(environment(dir)?).map_err(bad)?.with_intra_threads(4).map_err(bad)?;
    if gpu {
        b = b.with_execution_providers([ep::DirectML::default().build().error_on_failure()]).map_err(bad)?;
        b = b.with_memory_pattern(false).map_err(bad)?.with_parallel_execution(false).map_err(bad)?;
    }
    b.commit_from_file(dir.join(name)).map_err(bad).with_context(|| name.to_string())
}

/// Un punto de la imagen entre sus cuatro vecinos. Fuera, negro.
fn pixel(img: &Image, x: f32, y: f32, k: usize) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let at = |x: f32, y: f32| if x < 0.0 || y < 0.0 || x >= img.w as f32 || y >= img.h as f32 { 0.0 } else { img.data[(y as usize * img.w + x as usize) * 3 + k] as f32 };
    let (fx, fy) = (x - x0, y - y0);
    (at(x0, y0) * (1.0 - fx) + at(x0 + 1.0, y0) * fx) * (1.0 - fy) + (at(x0, y0 + 1.0) * (1.0 - fx) + at(x0 + 1.0, y0 + 1.0) * fx) * fy
}

impl Solids {
    /// Tarda un par de segundos. `dir`: la carpeta con los modelos y las bibliotecas.
    pub fn new(dir: &Path, gpu: bool) -> Result<Self> {
        let people = gpu.then(|| open(dir, "rfdetr-medium.onnx", true)).transpose()?.map(Mutex::new);
        let s = Self { people, net: Mutex::new(open(dir, "instanthmr-medium-fit2.onnx", gpu)?), body: Mutex::new(open(dir, "mhr-body.onnx", false)?) };
        // La primera vez prepara la gráfica: que no le toque a una repetición.
        let img = Image { w: 64, h: 48, data: vec![90; 64 * 48 * 3] };
        if gpu {
            s.look(&img)?;
        }
        s.pose(&img, [32.0, 24.0, 20.0, 40.0])?;
        Ok(s)
    }

    /// La persona más clara: lo segura que está y su recuadro en puntos de la imagen (centro, ancho y alto).
    fn look(&self, img: &Image) -> Result<(f32, [f32; 4])> {
        let Some(people) = &self.people else { bail!("sin detector") };
        let mut data = vec![0.0f32; 3 * SEE * SEE];
        let (kx, ky) = (img.w as f32 / SEE as f32, img.h as f32 / SEE as f32);
        for y in 0..SEE {
            for x in 0..SEE {
                let u = ((x as f32 + 0.5) * kx - 0.5).clamp(0.0, (img.w - 1) as f32);
                let v = ((y as f32 + 0.5) * ky - 0.5).clamp(0.0, (img.h - 1) as f32);
                for c in 0..3 {
                    data[(c * SEE + y) * SEE + x] = (pixel(img, u, v, c) / 255.0 - MEAN[c]) / DEV[c];
                }
            }
        }
        let mut s = people.lock().unwrap();
        let out = s.run(ort::inputs!["pixel_values" => Tensor::from_array(([1usize, 3, SEE, SEE], data)).map_err(bad)?]).map_err(bad)?;
        let (_, boxes) = out["pred_boxes"].try_extract_tensor::<f32>().map_err(bad)?;
        let (_, logits) = out["logits"].try_extract_tensor::<f32>().map_err(bad)?;
        // 91 clases; la 1, persona.
        let (i, l) = logits.as_chunks::<91>().0.iter().map(|r| r[1]).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).context("salida rara")?;
        let b = boxes.get(i * 4..i * 4 + 4).context("salida rara")?;
        let (w, h) = (img.w as f32, img.h as f32);
        Ok((crate::sigmoid(l), [b[0] * w, b[1] * h, b[2] * w, b[3] * h]))
    }

    /// La persona de la imagen y cómo está, si hay alguien.
    pub fn find(&self, img: &Image) -> Result<Option<Solid>> {
        let (sure, at) = self.look(img)?;
        if sure < SURE || at[3] < crate::LOW * img.h as f32 { Ok(None) } else { self.pose(img, at).map(Some) }
    }

    /// Cómo está quien hay en ese recuadro (centro, ancho y alto).
    pub fn pose(&self, img: &Image, [x, y, w, h]: [f32; 4]) -> Result<Solid> {
        let (iw, ih) = (img.w as f32, img.h as f32);
        // No se sabe la lente del móvil: la de siempre, como en su entrenamiento.
        let focal = 1.05 * iw.hypot(ih);
        let (mut crops, mut place, mut square) = (vec![0u8; 2 * SIDE * SIDE * 3], vec![], vec![]);
        for (n, scale) in SCALES.into_iter().enumerate() {
            let size = w.max(h) * LOOSE * scale;
            place.extend([((x - iw / 2.0) / focal).atan(), ((y - ih / 2.0) / focal).atan(), size / focal]);
            let half = size * MARGIN / 2.0;
            let (x0, y0, x1, y1) = ((x - half).floor(), (y - half).floor(), (x + half).ceil(), (y + half).ceil());
            square.extend([x0, y0, x1 - x0, y1 - y0]);
            let (sx, sy) = ((x1 - x0) / SIDE as f32, (y1 - y0) / SIDE as f32);
            for j in 0..SIDE {
                for i in 0..SIDE {
                    let (u, v) = (x0 + (i as f32 + 0.5) * sx - 0.5, y0 + (j as f32 + 0.5) * sy - 0.5);
                    for c in 0..3 {
                        crops[((n * SIDE + j) * SIDE + i) * 3 + c] = pixel(img, u, v, c).round() as u8;
                    }
                }
            }
        }
        let mut net = self.net.lock().unwrap();
        let out = net
            .run(ort::inputs![
                "image" => Tensor::from_array(([2usize, SIDE, SIDE, 3], crops)).map_err(bad)?,
                "cliff_cond" => Tensor::from_array(([2usize, 3], place)).map_err(bad)?,
                "crop_box" => Tensor::from_array(([2usize, 4], square)).map_err(bad)?,
                "cam" => Tensor::from_array(([1usize, 3], vec![focal, iw / 2.0, ih / 2.0])).map_err(bad)?,
            ])
            .map_err(bad)?;
        let get = |n: &str| out[n].try_extract_tensor::<f32>().map(|x| x.1.to_vec()).map_err(bad);
        let (flat, params, shape) = (get("joints_2d")?, get("mhr_params")?, get("shape_params")?);
        let mut body = self.body.lock().unwrap();
        let out = body.run(ort::inputs!["mhr_params" => Tensor::from_array(([1usize, 204], params)).map_err(bad)?, "shape_params" => Tensor::from_array(([1usize, 45], shape)).map_err(bad)?]).map_err(bad)?;
        let (_, deep) = out["joints_3d"].try_extract_tensor::<f32>().map_err(bad)?;
        if flat.len() != JOINTS * 2 || deep.len() != JOINTS * 3 || flat.iter().chain(deep).any(|v| !v.is_finite()) {
            bail!("salida rara");
        }
        let points = SAME.map(|i| {
            let (x, y) = (flat[i * 2] / iw, flat[i * 2 + 1] / ih);
            let inside = (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y);
            Point { x, y, seen: if inside { 0.9 } else { 0.1 } }
        });
        Ok(Solid { points, joints: std::array::from_fn(|i| [deep[i * 3], deep[i * 3 + 1], deep[i * 3 + 2]]) })
    }
}
