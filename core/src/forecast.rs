//! Hacia dónde va el peso: el ritmo de las últimas semanas, dónde estará en 4 y cuándo llegaría al objetivo, si lo hay.
//! Avisa si se ha parado (3 semanas casi sin moverse) o si baja demasiado deprisa (más del 1 % del peso a la semana).
//!
//! El ritmo es la recta que mejor encaja con la media de cada día con pesada de los últimos 28 días: un dato suelto
//! apenas la mueve. Hace falta un mínimo de datos para decir algo.

use chrono::NaiveDate;
use serde::Serialize;

/// Días que se miran, y lo mínimo para hablar.
const SPAN: i64 = 28;
const MIN_SPAN: i64 = 14;
const MIN_DAYS: usize = 6;
/// Menos de esto a la semana, en 3 semanas, es estar parado.
const FLAT: f64 = 0.1;
/// Las primeras semanas desde la primera pesada: lo que se pierde es sobre todo agua, y el ritmo sale más rápido de lo que
/// será. Mientras la recta las tenga dentro (28 días más 14), no se avisa de que baja demasiado deprisa.
const EARLY: i64 = 42;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trend {
    /// Kilos a la semana: negativo, bajando.
    pub per_week: f64,
    /// Dónde estaría dentro de 4 semanas a este ritmo.
    pub in_four: f64,
    /// Lo de ahora según la recta (no la última pesada).
    pub now: f64,
    /// 3 semanas o más casi sin moverse.
    pub stalled: bool,
    /// Bajando más del 1 % del peso a la semana, pasadas las primeras semanas.
    pub fast: bool,
    /// Aún en las primeras semanas: si baja deprisa, es sobre todo agua.
    pub early: bool,
    /// Cuándo llegaría al objetivo a este ritmo, si va hacia él y no es dentro de más de 2 años.
    pub eta: Option<NaiveDate>,
}

/// Recta de mínimos cuadrados: (pendiente por día, valor en x = 0).
fn line(p: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = p.len() as f64;
    let (mx, my) = (p.iter().map(|x| x.0).sum::<f64>() / n, p.iter().map(|x| x.1).sum::<f64>() / n);
    let sxx: f64 = p.iter().map(|x| (x.0 - mx).powi(2)).sum();
    (sxx > 0.0).then(|| {
        let b = p.iter().map(|x| (x.0 - mx) * (x.1 - my)).sum::<f64>() / sxx;
        (b, my - b * mx)
    })
}

/// `daily`: el peso medio de cada día con pesada, por orden. `goal`: el peso objetivo, si lo hay.
pub fn trend(daily: &[(NaiveDate, f64)], today: NaiveDate, goal: Option<f64>) -> Option<Trend> {
    let recent: Vec<_> = daily.iter().filter(|(d, _)| (today - *d).num_days() < SPAN).collect();
    let first = recent.first()?.0;
    if recent.len() < MIN_DAYS || (today - first).num_days() < MIN_SPAN {
        return None;
    }
    let x = |d: NaiveDate| (d - today).num_days() as f64;
    let (b, now) = line(&recent.iter().map(|(d, w)| (x(*d), *w)).collect::<Vec<_>>())?;
    let per_week = b * 7.0;
    // Parado: lo mismo, pero solo con las 3 últimas semanas.
    let last3: Vec<_> = recent.iter().filter(|(d, _)| (today - *d).num_days() < 21).map(|(d, w)| (x(*d), *w)).collect();
    let stalled = last3.len() >= MIN_DAYS && (today - first).num_days() >= 20 && line(&last3).is_some_and(|(b3, _)| (b3 * 7.0).abs() < FLAT);
    let eta = goal.filter(|g| (*g - now) * b > 0.0).and_then(|g| {
        let days = ((g - now) / b).round() as i64;
        (days <= 730).then(|| today + chrono::Days::new(days as u64))
    });
    let early = daily.first().is_some_and(|(d, _)| (today - *d).num_days() < EARLY);
    let fast = -per_week > now * 0.01 && !early;
    Some(Trend { per_week: (per_week * 100.0).round() / 100.0, in_four: ((now + b * 28.0) * 10.0).round() / 10.0, now: (now * 10.0).round() / 10.0, stalled, fast, early, eta })
}

/// La media de cada día con pesada.
pub fn daily(scale: &[(i64, f64)]) -> Vec<(NaiveDate, f64)> {
    let mut by_day: std::collections::BTreeMap<NaiveDate, Vec<f64>> = Default::default();
    for (ts, w) in scale.iter().filter(|s| s.1 > 0.0) {
        by_day.entry(crate::walk::day(*ts)).or_default().push(*w);
    }
    by_day.into_iter().map(|(d, v)| (d, v.iter().sum::<f64>() / v.len() as f64)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(n: i64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap() + chrono::Days::new(n as u64)
    }

    #[test]
    fn needs_enough_data() {
        let few: Vec<_> = (0..5).map(|i| (day(i * 3), 80.0)).collect();
        assert_eq!(trend(&few, day(14), None), None, "5 días");
        let short: Vec<_> = (0..8).map(|i| (day(i), 80.0)).collect();
        assert_eq!(trend(&short, day(8), None), None, "una semana");
    }

    #[test]
    fn half_a_kilo_a_week() {
        // De 80 a 78 en 4 semanas, con ruido de agua de un día a otro.
        let v: Vec<_> = (0..28).step_by(2).map(|i| (day(i), 80.0 - i as f64 / 14.0 + if i % 4 == 0 { 0.4 } else { -0.4 })).collect();
        let t = trend(&v, day(27), Some(75.0)).unwrap();
        assert!((t.per_week + 0.5).abs() < 0.1, "{t:?}");
        assert!(!t.stalled && !t.fast);
        let eta = t.eta.unwrap();
        assert!((day(27 + 35)..day(27 + 55)).contains(&eta), "{eta}");
        assert_eq!(trend(&v, day(27), Some(85.0)).unwrap().eta, None, "va hacia el otro lado");
    }

    #[test]
    fn stalled_and_too_fast() {
        let flat: Vec<_> = (0..28).step_by(2).map(|i| (day(i), 78.0 + if i % 4 == 0 { 0.3 } else { -0.3 })).collect();
        assert!(trend(&flat, day(27), None).unwrap().stalled);
        // Las primeras semanas lo que baja es agua: aún no se avisa.
        let start: Vec<_> = (0..28).step_by(2).map(|i| (day(i), 90.0 - i as f64 * 0.2)).collect();
        let t = trend(&start, day(27), None).unwrap();
        assert!(t.early && !t.fast, "{t:?}");
        let fast: Vec<_> = (0..56).step_by(2).map(|i| (day(i), 90.0 - i as f64 * 0.2)).collect();
        let t = trend(&fast, day(55), None).unwrap();
        assert!(t.fast && !t.early, "1,4 kg a la semana con 80 kg, pasado el mes y medio");
    }
}
