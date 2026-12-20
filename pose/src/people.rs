//! ¿Hay alguien? Para cuando no se ve el cuerpo entero: sentado a la mesa, de perfil y a oscuras. El detector de los puntos
//! ahí no ve a nadie; YOLOX (Megvii, Apache 2.0), sí. Aclarar la imagen antes lo empeora.

use anyhow::{Result, anyhow};
use tract_onnx::prelude::*;

use crate::{Image, Model, load};

static PEOPLE: &[u8] = include_bytes!("../modelos/alguien.onnx");
const SIDE: usize = 416;
const SURE: f32 = 0.5;
/// Alto de una persona, sobre el de la imagen: un cojín en primer plano también le parece alguien, pero muy bajito.
const TALL: f32 = 0.3;

#[derive(Clone)]
pub struct People(Model);

impl People {
    pub fn new() -> Result<Self> {
        Ok(Self(load(PEOPLE, [1, 3, SIDE, SIDE], 1)?))
    }

    /// La persona más clara: lo segura que está, de 0 a 1, y su recuadro en puntos de la imagen (centro, ancho y alto).
    /// `tall`, el alto mínimo sobre el de la imagen.
    pub fn find(&self, img: &Image, tall: f32) -> Result<(f32, [f32; 4])> {
        let k = img.w.max(img.h) as f32 / SIDE as f32;
        // Arriba a la izquierda, con lo que sobre en gris y los colores al revés (BGR): así se entrenó.
        let mut data = vec![114.0f32; 3 * SIDE * SIDE];
        for y in 0..SIDE.min((img.h as f32 / k) as usize) {
            for x in 0..SIDE.min((img.w as f32 / k) as usize) {
                let (u, v) = (((x as f32 + 0.5) * k - 0.5).max(0.0), ((y as f32 + 0.5) * k - 0.5).max(0.0));
                let (x0, y0) = (u as usize, v as usize);
                let (x1, y1, fx, fy) = ((x0 + 1).min(img.w - 1), (y0 + 1).min(img.h - 1), u - x0 as f32, v - y0 as f32);
                for c in 0..3 {
                    let at = |x: usize, y: usize| img.data[(y * img.w + x) * 3 + 2 - c] as f32;
                    data[(c * SIDE + y) * SIDE + x] = (at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx) * (1.0 - fy) + (at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx) * fy;
                }
            }
        }
        let input: Tensor = tract_ndarray::Array4::from_shape_vec((1, 3, SIDE, SIDE), data)?.into();
        let out = self.0.run(tvec!(input.into()))?;
        let view = out[0].to_plain_array_view::<f32>()?;
        let rows = view.as_slice().ok_or_else(|| anyhow!("salida rara"))?;
        let cells = [8usize, 16, 32].into_iter().flat_map(|s| (0..(SIDE / s) * (SIDE / s)).map(move |i| ((i % (SIDE / s)) as f32, (i / (SIDE / s)) as f32, s as f32)));
        // Cada fila: centro, tamaño (en logaritmo), si hay algo, y de qué es; la primera clase, persona.
        let best = rows.as_chunks::<85>().0.iter().zip(cells).filter(|(r, c)| r[3].exp() * c.2 * k >= tall * img.h as f32).max_by(|a, b| (a.0[4] * a.0[5]).total_cmp(&(b.0[4] * b.0[5])));
        Ok(best.map_or((0.0, [0.0; 4]), |(r, (x, y, s))| (r[4] * r[5], [(r[0] + x) * s * k, (r[1] + y) * s * k, r[2].exp() * s * k, r[3].exp() * s * k])))
    }

    /// Su recuadro, si hay alguien.
    pub fn person(&self, img: &Image) -> Result<Option<[f32; 4]>> {
        let (sure, at) = self.find(img, TALL)?;
        Ok((sure >= SURE).then_some(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_in_an_empty_image() {
        let p = People::new().unwrap();
        assert_eq!(p.person(&Image { w: 64, h: 48, data: vec![90; 64 * 48 * 3] }).unwrap(), None);
    }
}
