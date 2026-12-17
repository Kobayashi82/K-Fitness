//! Quita el temblor de los puntos sin añadir retraso al moverse deprisa (filtro One Euro).

use crate::{POINTS, Point};

const STILL: f32 = 1.2;
const FAST: f32 = 25.0;

/// Los últimos puntos y su velocidad.
type Last = ([Point; POINTS], [(f32, f32); POINTS]);

#[derive(Default)]
pub struct Smooth {
    last: Option<Last>,
}

fn weight(cutoff: f32, dt: f32) -> f32 {
    let t = 1.0 / (std::f32::consts::TAU * cutoff);
    dt / (dt + t)
}

impl Smooth {
    /// `dt`, segundos desde la imagen anterior.
    pub fn apply(&mut self, new: Option<[Point; POINTS]>, dt: f32) -> Option<[Point; POINTS]> {
        let Some(new) = new else {
            self.last = None;
            return None;
        };
        let Some((old, speed)) = self.last.as_mut().filter(|_| dt > 0.0 && dt < 0.5) else {
            self.last = Some((new, [(0.0, 0.0); POINTS]));
            return Some(new);
        };
        let k = weight(1.0, dt);
        for i in 0..POINTS {
            let (o, n, v) = (&mut old[i], new[i], &mut speed[i]);
            v.0 += ((n.x - o.x) / dt - v.0) * k;
            v.1 += ((n.y - o.y) / dt - v.1) * k;
            let w = weight(STILL + FAST * v.0.hypot(v.1), dt);
            *o = Point { x: o.x + (n.x - o.x) * w, y: o.y + (n.y - o.y) * w, seen: o.seen + (n.seen - o.seen) * 0.5 };
        }
        Some(*old)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_when_still_and_quick_when_moving() {
        let at = |x: f32| Some([Point { x, y: 0.5, seen: 1.0 }; POINTS]);
        let mut s = Smooth::default();
        let mut far = 0.0f32;
        for i in 0..60 {
            let p = s.apply(at(0.5 + if i % 2 == 0 { 0.003 } else { -0.003 }), 1.0 / 30.0).unwrap();
            if i > 10 { far = far.max((p[0].x - 0.5).abs()) }
        }
        assert!(far < 0.0015, "tiembla {far}");
        let mut p = 0.0;
        for i in 0..15 {
            p = s.apply(at(0.5 + 0.02 * i as f32), 1.0 / 30.0).unwrap()[0].x;
        }
        assert!(0.78 - p < 0.02, "se queda atrás: {p}");
        assert!(s.apply(None, 0.03).is_none());
    }
}
