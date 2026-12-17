//! Composición corporal a partir de peso e impedancia.
//!
//! Reimplementa el algoritmo que usa la app Goodvibes con la báscula Goodvibes Life + ("method 4" de la
//! librería de Yolanda): grasa por bioimpedancia a doble frecuencia y, a partir de ella, el resto de
//! indicadores. Las operaciones siguen el mismo orden que el original para dar exactamente los mismos
//! resultados; se valida contra casos generados con la librería original (`tests/vectors_method4.json`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sex {
    Female,
    Male,
}

/// Datos de la persona que se pesa.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Profile {
    pub height_cm: f64,
    pub age: i32,
    pub sex: Sex,
}

/// Lo que mide la báscula.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Measurement {
    pub weight_kg: f64,
    /// Impedancia a 50 kHz (Ω). 0 si no se midió.
    pub r50: i32,
    /// Impedancia a 500 kHz (Ω). 0 si no se midió.
    pub r500: i32,
}

/// Resultado, con el mismo redondeo que la app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Composition {
    pub weight: f64,
    pub bmi: f64,
    /// Grasa corporal (%).
    pub fat: f64,
    /// Masa libre de grasa (kg).
    pub lbm: f64,
    /// Grasa subcutánea (%).
    pub subfat: f64,
    /// Grasa visceral (índice). Sin redondear: la app la muestra truncada.
    pub visfat: f64,
    /// Agua corporal (%).
    pub water: f64,
    /// Metabolismo basal (kcal).
    pub bmr: i32,
    /// Músculo esquelético (%).
    pub muscle: f64,
    /// Masa muscular (kg).
    pub muscle_mass: f64,
    /// Masa ósea (kg).
    pub bone: f64,
    /// Proteína (%).
    pub protein: f64,
    /// Puntuación (0-100).
    pub score: f64,
    /// Edad corporal (años).
    pub body_age: i32,
}

impl Composition {
    /// ¿Se calculó la composición? (sin impedancia válida solo hay peso e IMC)
    pub fn has_body_data(&self) -> bool {
        self.fat > 0.0
    }
}

/// Redondeo de la librería: `floor((x + 0,5/escala) · escala ± 1e-7) / escala`.
fn round_to(x: f64, scale: f64) -> f64 {
    let eps = if x < 0.0 { -1e-7 } else { 1e-7 };
    ((x + 0.5 / scale) * scale + eps).floor() / scale
}

fn round1(x: f64) -> f64 {
    round_to(x, 10.0)
}

fn round2(x: f64) -> f64 {
    round_to(x, 100.0)
}

/// `a > b ? b : a` con la semántica de las comparaciones SSE.
fn clamp_lo_hi(x: f64, lo: f64, hi: f64) -> f64 {
    if lo > x {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn clamp_resistance(r: i32) -> i32 {
    if r <= 0 {
        r
    } else if r < 100 {
        100
    } else if r < 1500 {
        r
    } else {
        1500
    }
}

/// Grasa corporal (%) por impedancia a doble frecuencia (calBodyfatDoubleFrequencyV2).
// Las comparaciones negadas son las del original: con NaN dan otro resultado que su contraria, y así se queda.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn body_fat(h: f64, w: f64, age: i32, male: bool, r50: i32, r500: i32) -> f64 {
    if r50 == 0 {
        return 0.0;
    }
    let (age, r50f, r500f) = (age as f64, r50 as f64, r500 as f64);
    let (f1, mut f2) = if male {
        let f1 = 0.668 * w + (0.05 * r50f + (0.067 * age + (-0.528 * h + 37.088)));
        let f2 = w * 0.51 + (r500f * 0.19 + (r50f * -0.12 + (age * -0.01 + (h * -0.58 + 64.22))));
        (f1, f2)
    } else {
        let f1 = 0.831 * w + (0.042 * r50f + (0.058 * age + (-0.623 * h + 55.478)));
        let f2 = w * 0.53 + (r500f * -0.02 + (r50f * 0.05 + (age * 0.19 + (h * -0.37 + 36.23))));
        (f1, f2)
    };
    if male && f1 - f2 > 5.0 {
        f2 = -5.0 + f1;
    }
    let fat = if r500 != 0 && !(f1 <= f2) { f2 } else { f1 };
    if !(5.0 < fat) && r50 > 0 {
        return 5.1;
    }
    if fat >= 75.0 { 75.0 } else { fat }
}

/// Puntuación global (calcScore): media de las de peso, grasa e IMC.
// Las comparaciones negadas son las del original: con NaN dan otro resultado que su contraria, y así se queda.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn score(male: bool, w: f64, fat: f64, bmi: f64, h: f64) -> f64 {
    let sw = if male { (h + -80.0) * 0.7 } else { (h * 1.37 + -110.0) * 0.45 };
    let linear = |lim: f64| (-50.0 / (sw - lim).abs()) * (sw - w).abs() + 100.0;

    let ws = if sw == w {
        100.0
    } else if w > sw {
        let lim = 1.3 * sw;
        if w > lim { 50.0 } else { linear(lim) }
    } else {
        let lim = 0.7 * sw;
        if w > lim {
            linear(lim)
        } else if w >= 0.6 * sw {
            50.0
        } else if w >= 0.5 * sw {
            40.0
        } else if w >= 0.4 * sw {
            30.0
        } else if w >= 0.3 * sw {
            20.0
        } else if 0.0 > w {
            0.0
        } else {
            10.0
        }
    };

    let std = if male { 16.0 } else { 26.0 };
    let fs = if std == fat {
        100.0
    } else if fat > std {
        if fat > 45.0 { 50.0 } else { (-50.0 / (std + -45.0_f64).abs()) * (std - fat).abs() + 100.0 }
    } else if !(5.0 < fat) {
        if 0.0 < fat { 10.0 } else { 0.0 }
    } else {
        (-50.0 / (std + -5.0_f64).abs()) * (std - fat).abs() + 100.0
    };

    const K: f64 = -3.8461538461538463;
    let bs = if bmi == 22.0 {
        100.0
    } else if bmi > 22.0 {
        if bmi >= 35.0 { 50.0 } else { (22.0 - bmi).abs() * K + 100.0 }
    } else if bmi > 15.0 {
        (22.0 - bmi).abs() * K + 100.0
    } else if bmi >= 10.0 {
        40.0
    } else if bmi >= 5.0 {
        30.0
    } else if 0.0 > bmi {
        0.0
    } else {
        20.0
    };

    (ws + fs + bs) / 3.0
}

/// Edad corporal a partir de la puntuación.
fn body_age(age: i32, score: f64) -> i32 {
    const STEPS: [f64; 17] = [
        50.0, 60.0, 65.0, 67.5, 70.0, 72.5, 75.0, 80.0, 85.0, 87.5, 90.0, 92.5, 95.0, 96.5, 98.0, 99.0, 101.0,
    ];
    let mut a = age;
    if let Some(i) = STEPS.iter().position(|&t| t > score) {
        a = age - i as i32 + 8;
    }
    if a >= 19 { a } else { 18 }
}

/// Calcula la composición corporal igual que la app Goodvibes (method 4, sin modo atleta).
// Las comparaciones negadas son las del original: con NaN dan otro resultado que su contraria, y así se queda.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn compose(profile: &Profile, m: &Measurement) -> Composition {
    const METHOD: i32 = 4;

    let h = clamp_lo_hi(profile.height_cm, 40.0, 240.0);
    let age = profile.age.clamp(3, 80);
    let male = profile.sex == Sex::Male;
    let r50 = clamp_resistance(m.r50);
    let r500 = clamp_resistance(m.r500);
    let w_in = m.weight_kg;

    // algorithmWithSecAthlete → rama del method 4
    let fat_raw = body_fat(h, w_in, age, male, r50, r500);
    let lbm_raw = if fat_raw != 0.0 { (fat_raw / -100.0 + 1.0) * w_in } else { 0.0 };
    let w = round2(w_in);
    let fat = round1(fat_raw);
    let lbm = round1(lbm_raw);

    // setRestIndicator
    let hm = h / 100.0;
    let bmi = w / (hm * hm);

    let mut out = Composition { weight: w, bmi: round1(bmi), fat, lbm, ..Default::default() };
    if !(fat >= 5.1) {
        return out;
    }

    let sc = score(male, w, fat, bmi, h);
    let bage = body_age(age, sc);
    let bmi2 = w / (h * h) * 10000.0;

    let (vis, bone, mut muscle_base, water, protein_female_noadj);
    let sub;
    if male {
        vis = clamp_lo_hi((w - lbm) * 0.026 + (0.0082 * fat + bmi2 * 0.8666) + -14.2692, 1.0, 30.0);
        sub = 0.965 * fat + -0.22 * vis;
        bone = max_sse(1.0, 0.05 * lbm);
        muscle_base = lbm - bone;
        water = clamp_lo_hi(0.76 * muscle_base / w * 100.0, 10.0, 80.0);
        muscle_base *= if METHOD == 4 { 0.6 } else { 0.68 };
        protein_female_noadj = None;
    } else {
        vis = clamp_lo_hi((w - lbm) * -0.0534 + (0.0943 * fat + bmi2 * 0.8895) + -16.215, 1.0, 30.0);
        sub = 0.983 * fat + -0.303 * vis;
        bone = max_sse(1.0, 0.06 * lbm);
        muscle_base = lbm - bone;
        water = clamp_lo_hi(0.73 * muscle_base / w * 100.0, 10.0, 80.0);
        muscle_base *= 0.62;
        // Sin ajuste de proteína (lo que hace la app), la proteína de las mujeres se calcula así:
        protein_female_noadj = Some((-1.05 * fat + 100.0 - bone / w * 100.0) - water);
    }

    let lean_pct = 100.0 - fat;
    let protein = protein_female_noadj.unwrap_or_else(|| (lean_pct - bone / w * 100.0) - water);
    let muscle_pct = muscle_base / w * 100.0;
    let bmr = clamp_lo_hi(lean_pct * 21.6 / 100.0 * w + 370.0, 900.0, 2500.0);
    let muscle_mass = w * (fat / -100.0 + 1.0) - bone;
    let protein = if 5.0 > protein { 5.0 } else { protein };

    out.subfat = round1(sub);
    out.visfat = vis;
    out.water = round1(water);
    out.bmr = bmr as i32;
    out.muscle = round1(muscle_pct);
    out.muscle_mass = round1(muscle_mass);
    out.bone = round2(bone);
    out.protein = round1(protein);
    out.score = round1(sc);
    out.body_age = bage;
    out
}

/// `maxsd a, b`: devuelve `a` si `a > b`; si no (o si hay NaN), `b`.
fn max_sse(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct In {
        height: f64,
        age: i32,
        sex: i32,
        weight: f64,
        r50: i32,
        r500: i32,
    }

    #[derive(Deserialize)]
    struct Case {
        #[serde(rename = "in")]
        input: In,
        out: Composition,
    }

    #[test]
    fn matches_original_library() {
        let data = include_str!("../tests/vectors_method4.json");
        let cases: Vec<Case> = serde_json::from_str(data).unwrap();
        let mut failures = 0;
        for (i, c) in cases.iter().enumerate() {
            let p = Profile {
                height_cm: c.input.height,
                age: c.input.age,
                sex: if c.input.sex == 1 { Sex::Male } else { Sex::Female },
            };
            let m = Measurement { weight_kg: c.input.weight, r50: c.input.r50, r500: c.input.r500 };
            let got = compose(&p, &m);
            if got != c.out {
                failures += 1;
                if failures <= 10 {
                    eprintln!("caso {i}: {:?}\n  esperado {:?}\n  obtenido {:?}", (c.input.height, c.input.age, c.input.sex, c.input.weight, c.input.r50, c.input.r500), c.out, got);
                }
            }
        }
        assert_eq!(failures, 0, "{failures} de {} casos no coinciden", cases.len());
    }

    #[test]
    fn goodvibes_reference() {
        // Pesada real comparada con la app (1-12-2026): 63,40 kg, r50 = 551
        let p = Profile { height_cm: 167.0, age: 44, sex: Sex::Male };
        let c = compose(&p, &Measurement { weight_kg: 63.40, r50: 551, r500: 508 });
        assert_eq!((c.bmi, c.fat, c.subfat, c.visfat as i32, c.water, c.muscle_mass, c.bone), (22.7, 21.8, 19.7, 5, 56.5, 47.1, 2.48));
    }
}
