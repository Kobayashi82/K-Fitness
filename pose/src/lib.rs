//! Los puntos del cuerpo en una imagen, calculados en la CPU con los modelos de MediaPipe Pose (Apache 2.0).
//!
//! El primero busca a la persona en toda la imagen; el segundo saca los puntos de un recorte girado para que el cuerpo
//! quede derecho. Mientras no se pierda, el recorte sale de los puntos de la imagen anterior y el primero no hace falta.

mod smooth;

use anyhow::{Result, anyhow};
use tract_onnx::prelude::*;
use zune_jpeg::{JpegDecoder, zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions}};

pub use smooth::Smooth;

static PERSON: &[u8] = include_bytes!("../modelos/persona.onnx");
static MARKS: &[u8] = include_bytes!("../modelos/puntos.onnx");

/// Los puntos que se dan, los de MediaPipe: 0 nariz, 11-12 hombros, 13-14 codos, 15-16 muñecas, 23-24 caderas,
/// 25-26 rodillas, 27-28 tobillos, 29-30 talones y 31-32 puntas. Impares, lado izquierdo del cuerpo.
pub const POINTS: usize = 33;
const PERSON_SIDE: usize = 224;
const MARKS_SIDE: usize = 256;
const SURE: f32 = 0.5;
/// Lo que mide como poco el tronco de una persona, sobre el alto de la imagen. Una botella encima de la consola de la cinta
/// le parece una persona, con toda seguridad, pero de la mitad de tamaño.
const SMALL: f32 = 0.13;
/// Siguiendo a alguien, imágenes seguidas que puede parecer así de pequeño: al inclinarse hacia la cámara, se acorta.
const PATIENCE: u32 = 10;
/// Imágenes seguidas viéndolo bien para darlo por una persona.
const CERTAIN: u32 = 4;
/// Candidatos que se prueban en cada búsqueda.
const TRIES: usize = 3;

type Model = Arc<TypedRunnableModel>;

/// De 0 a 1 sobre el ancho y el alto de la imagen; `seen`, si se ve o está tapado.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub seen: f32,
}

pub struct Image {
    pub w: usize,
    pub h: usize,
    /// RGB, tres bytes por punto.
    pub data: Vec<u8>,
}

impl Image {
    pub fn jpeg(bytes: &[u8]) -> Result<Self> {
        let mut d = JpegDecoder::new_with_options(ZCursor::new(bytes), DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB));
        let data = d.decode().map_err(|e| anyhow!("{e:?}"))?;
        let (w, h) = d.dimensions().ok_or_else(|| anyhow!("imagen sin tamaño"))?;
        Ok(Self { w, h, data })
    }
}

/// Recorte cuadrado y girado, en puntos de la imagen.
#[derive(Debug, Clone, Copy)]
struct Crop {
    x: f32,
    y: f32,
    side: f32,
    angle: f32,
}

impl Crop {
    /// Centrado en la cadera y con el cuerpo hacia arriba: `top` es un punto del círculo que lo contiene.
    fn body(hip: (f32, f32), top: (f32, f32)) -> Self {
        let (dx, dy) = (top.0 - hip.0, top.1 - hip.1);
        Self { x: hip.0, y: hip.1, side: 2.0 * dx.hypot(dy) * 1.25, angle: dx.atan2(-dy) }
    }

    fn place(&self, u: f32, v: f32) -> (f32, f32) {
        let (s, c) = self.angle.sin_cos();
        let (u, v) = ((u - 0.5) * self.side, (v - 0.5) * self.side);
        (self.x + u * c - v * s, self.y + u * s + v * c)
    }

    /// El recorte, a `n`×`n`, con cada color pasado por `f`. Fuera de la imagen, negro. Con `planes`, primero todo el
    /// rojo, luego el verde y luego el azul.
    fn cut(&self, img: &Image, n: usize, planes: bool, f: impl Fn(f32) -> f32) -> Result<Tensor> {
        let mut out = vec![f(0.0); n * n * 3];
        let (o, r, d) = (self.place(0.5 / n as f32, 0.5 / n as f32), self.place(1.5 / n as f32, 0.5 / n as f32), self.place(0.5 / n as f32, 1.5 / n as f32));
        let (rx, ry, dx, dy) = (r.0 - o.0, r.1 - o.1, d.0 - o.0, d.1 - o.1);
        for j in 0..n {
            for i in 0..n {
                let x = o.0 + rx * i as f32 + dx * j as f32 - 0.5;
                let y = o.1 + ry * i as f32 + dy * j as f32 - 0.5;
                if x < 0.0 || y < 0.0 || x >= (img.w - 1) as f32 || y >= (img.h - 1) as f32 {
                    continue;
                }
                let (x0, y0) = (x as usize, y as usize);
                let (fx, fy) = (x - x0 as f32, y - y0 as f32);
                let p = (y0 * img.w + x0) * 3;
                let q = p + img.w * 3;
                for k in 0..3 {
                    let at = |i: usize| img.data[i + k] as f32;
                    let a = at(p) * (1.0 - fx) + at(p + 3) * fx;
                    let b = at(q) * (1.0 - fx) + at(q + 3) * fx;
                    out[if planes { (k * n + j) * n + i } else { (j * n + i) * 3 + k }] = f(a * (1.0 - fy) + b * fy);
                }
            }
        }
        Ok(tract_ndarray::Array4::from_shape_vec(if planes { (1, 3, n, n) } else { (1, n, n, 3) }, out)?.into())
    }
}

/// Del hombro a la cadera, sobre el alto de la imagen.
fn trunk(p: &[Point; POINTS], img: &Image) -> f32 {
    let wide = img.w as f32 / img.h as f32;
    let mid = |a: usize, b: usize| ((p[a].x + p[b].x) / 2.0 * wide, (p[a].y + p[b].y) / 2.0);
    let (s, h) = (mid(11, 12), mid(23, 24));
    (s.0 - h.0).hypot(s.1 - h.1)
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x.clamp(-80.0, 80.0)).exp())
}

/// `outputs`: cuántas salidas, de las primeras, interesan. Lo que solo sirve para las demás no se calcula.
fn load(bytes: &[u8], shape: [usize; 4], outputs: usize) -> Result<Model> {
    let mut m = tract_onnx::onnx().model_for_read(&mut &bytes[..])?.with_input_fact(0, f32::fact(shape).into())?;
    let keep = m.output_outlets()?[..outputs].to_vec();
    m.select_output_outlets(&keep)?;
    m.into_optimized()?.into_runnable()
}

pub struct Finder {
    person: Model,
    marks: Model,
    anchors: Vec<(f32, f32)>,
    crop: Option<Crop>,
    small: u32,
    /// Imágenes seguidas que lleva viéndolo bien; mientras no llegue a `CERTAIN`, cualquier duda lo descarta.
    good: u32,
    /// Lo segura que estaba la última vez: de que hay alguien en la imagen, y de que los puntos son de una persona.
    pub sure: (f32, f32),
}

impl Finder {
    /// Tarda: conviene crearlo una vez y fuera de los hilos con prisa.
    pub fn new() -> Result<Self> {
        let mut anchors = vec![];
        for (cells, each) in [(28, 2), (14, 2), (7, 6)] {
            for y in 0..cells {
                for x in 0..cells {
                    anchors.extend([((x as f32 + 0.5) / cells as f32, (y as f32 + 0.5) / cells as f32)].repeat(each));
                }
            }
        }
        Ok(Self { person: load(PERSON, [1, 3, PERSON_SIDE, PERSON_SIDE], 2)?, marks: load(MARKS, [1, MARKS_SIDE, MARKS_SIDE, 3], 2)?, anchors, crop: None, small: 0, good: 0, sure: (0.0, 0.0) })
    }

    /// Otro que sigue a otra persona, con los mismos modelos.
    pub fn another(&self) -> Self {
        Self { person: self.person.clone(), marks: self.marks.clone(), anchors: self.anchors.clone(), crop: None, small: 0, good: 0, sure: (0.0, 0.0) }
    }

    /// Cree que ha visto a alguien: en las imágenes siguientes lo sabrá.
    pub fn unsure(&self) -> bool {
        self.crop.is_some() && self.good < CERTAIN
    }

    /// La persona de la imagen, o `None` si no hay nadie. La primera vez tarda unas imágenes en estar segura.
    pub fn find(&mut self, img: &Image) -> Result<Option<[Point; POINTS]>> {
        if img.w < 2 || img.h < 2 {
            return Ok(None);
        }
        if let Some(crop) = self.crop.take() && let Some(found) = self.read(img, crop)? {
            if trunk(&found, img) < SMALL {
                self.small += 1;
            } else {
                (self.small, self.good) = (0, self.good + 1);
            }
            if self.small < if self.good < CERTAIN { 1 } else { PATIENCE } {
                return Ok((self.good >= CERTAIN).then_some(found));
            }
        }
        // Si se ha movido de golpe, puede seguir ahí: se busca en la misma imagen.
        (self.small, self.good) = (0, 0);
        for crop in self.look(img)? {
            if let Some(found) = self.read(img, crop)? && trunk(&found, img) >= SMALL {
                self.good = 1;
                return Ok(None);
            }
        }
        self.crop = None;
        Ok(None)
    }

    /// Dónde puede haber alguien, de más a menos seguro.
    fn look(&mut self, img: &Image) -> Result<Vec<Crop>> {
        let side = img.w.max(img.h) as f32;
        let all = Crop { x: img.w as f32 / 2.0, y: img.h as f32 / 2.0, side, angle: 0.0 };
        let out = self.person.run(tvec!(all.cut(img, PERSON_SIDE, true, |v| v / 127.5 - 1.0)?.into()))?;
        let (mut boxes, mut scores) = (&out[0], &out[1]);
        if boxes.len() < scores.len() {
            std::mem::swap(&mut boxes, &mut scores);
        }
        let (boxes, scores) = (boxes.to_plain_array_view::<f32>()?, scores.to_plain_array_view::<f32>()?);
        let (boxes, scores) = (boxes.as_slice().ok_or_else(|| anyhow!("salida rara"))?, scores.as_slice().ok_or_else(|| anyhow!("salida rara"))?);
        let mut order: Vec<usize> = (0..scores.len()).filter(|&i| sigmoid(scores[i]) >= SURE).collect();
        order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
        self.sure.0 = order.first().map_or(0.0, |&i| sigmoid(scores[i]));
        let mut out: Vec<Crop> = vec![];
        for i in order {
            let (ax, ay) = self.anchors[i];
            let at = |k: usize| all.place(boxes[i * 12 + k] / PERSON_SIDE as f32 + ax, boxes[i * 12 + k + 1] / PERSON_SIDE as f32 + ay);
            let c = Crop::body(at(4), at(6));
            // Varios apuntan a la misma persona: con uno basta.
            if out.iter().all(|o| (o.x - c.x).hypot(o.y - c.y) > 0.1 * side) {
                out.push(c);
            }
            if out.len() == TRIES {
                break;
            }
        }
        Ok(out)
    }

    fn read(&mut self, img: &Image, crop: Crop) -> Result<Option<[Point; POINTS]>> {
        let out = self.marks.run(tvec!(crop.cut(img, MARKS_SIDE, false, |v| v / 255.0)?.into()))?;
        let (marks, sure) = (out[0].to_plain_array_view::<f32>()?, out[1].to_plain_array_view::<f32>()?);
        self.sure.1 = sure.iter().next().copied().unwrap_or(0.0);
        if self.sure.1 < SURE {
            return Ok(None);
        }
        let m = marks.as_slice().ok_or_else(|| anyhow!("salida rara"))?;
        let at = |i: usize| crop.place(m[i * 5] / MARKS_SIDE as f32, m[i * 5 + 1] / MARKS_SIDE as f32);
        // Los dos que vienen detrás de los del cuerpo son para el recorte de la imagen siguiente.
        self.crop = Some(Crop::body(at(POINTS), at(POINTS + 1))).filter(|c| c.side > 16.0);
        Ok(Some(std::array::from_fn(|i| {
            let (x, y) = at(i);
            Point { x: x / img.w as f32, y: y / img.h as f32, seen: sigmoid(m[i * 5 + 3]) }
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_turn_with_the_body() {
        let up = Crop::body((100.0, 100.0), (100.0, 50.0));
        assert_eq!((up.angle, up.side), (0.0, 125.0));
        // Tumbado con la cabeza a la derecha: lo de arriba del recorte es la derecha de la imagen.
        let lying = Crop::body((100.0, 100.0), (150.0, 100.0));
        let (x, y) = lying.place(0.5, 0.0);
        assert!((x - 162.5).abs() < 0.01 && (y - 100.0).abs() < 0.01, "{x} {y}");
    }

    #[test]
    fn nobody_in_an_empty_image() {
        let mut f = Finder::new().unwrap();
        assert_eq!(f.find(&Image { w: 64, h: 48, data: vec![90; 64 * 48 * 3] }).unwrap(), None);
    }
}
