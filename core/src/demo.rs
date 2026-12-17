//! Un historial inventado, para ver cómo quedan las estadísticas con meses de datos. No se guarda en ningún sitio:
//! se hace al vuelo, siempre igual, y acaba ayer.

use chrono::{Datelike, Days, Local, NaiveDate, TimeZone};

use crate::activity::Activity;

/// Días de historial.
const LONG: u64 = 280;

/// Números al azar, siempre los mismos.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % 10_000) as f64 / 10_000.0
    }

    fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }

    /// Entre `a` y `b`.
    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

fn at(d: NaiveDate, hour: f64) -> i64 {
    let t = d.and_hms_opt(hour as u32, ((hour.fract()) * 60.0) as u32, 0).expect("hora");
    Local.from_local_datetime(&t).earliest().expect("hora local").timestamp()
}

/// Ejercicios de la tabla: id, si va por segundos, con cuánto se empieza y a cuánto se llega.
const MOVES: [(&str, bool, f64, f64); 8] = [
    ("sentadilla", false, 8.0, 16.0),
    ("flexion_pared", false, 6.0, 15.0),
    ("plancha_rodillas", true, 15.0, 45.0),
    ("puente", false, 10.0, 18.0),
    ("zancada", false, 5.0, 12.0),
    ("abdominal", false, 8.0, 15.0),
    ("superman", false, 6.0, 12.0),
    ("flexion_rodillas", false, 3.0, 9.0),
];

/// Las actividades (por orden de fecha) y los ratos en la silla, hasta `today` sin contarlo.
pub fn history(today: NaiveDate) -> (Vec<Activity>, Vec<(i64, i64)>) {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let start = today - Days::new(LONG);
    let (mut all, mut sits) = (Vec::new(), Vec::new());
    let mut turn = 0;
    for (i, d) in start.iter_days().take_while(|d| *d < today).enumerate() {
        let p = i as f64 / LONG as f64;
        let weekend = d.weekday().num_days_from_monday() >= 5;
        // Dos semanas malo, a mitad, y unas vacaciones flojas en verano.
        let ill = (150..164).contains(&i);
        let lazy = (95..105).contains(&i);
        if !ill && dice.chance(if lazy { 0.15 } else { (2.0 + 2.6 * p) / 7.0 }) {
            let hour = if weekend { dice.between(9.5, 12.0) } else { dice.between(18.0, 21.5) };
            if dice.chance(0.8) {
                let km = (1.4 + 3.6 * p) * dice.between(0.75, 1.2);
                let speed = 4.0 + 1.3 * p + dice.between(-0.3, 0.3);
                let run = p > 0.7 && dice.chance(0.15);
                let meters = (km * 1000.0).round();
                all.push(Activity {
                    kind: if run { "run" } else { "walk" }.into(),
                    ts: at(d, hour),
                    seconds: (km / if run { speed + 3.0 } else { speed } * 3600.0) as i64,
                    meters: Some(meters),
                    incline: None,
                    resistance: None,
                    sets: vec![],
                    planned: true,
                    source: "treadmill".into(),
                    route: Some("alpujarra".into()),
                    played: 0.0,
                });
            }
            if dice.chance(0.45 + 0.25 * p) {
                // Tres ejercicios cada vez, rotando por la tabla.
                for n in 0..3 {
                    let (id, secs, from, to) = MOVES[(turn + n * 3) % MOVES.len()];
                    let best = (from + (to - from) * p * dice.between(0.85, 1.1)).round().max(1.0);
                    let sets: Vec<i32> = (0..3).map(|s| (best - s as f64 * dice.between(0.0, best / 8.0)).round().max(1.0) as i32).collect();
                    let work: i32 = if secs { sets.iter().sum() } else { sets.iter().sum::<i32>() * 3 };
                    all.push(Activity {
                        kind: id.into(),
                        ts: at(d, hour + 0.75 + n as f64 * 0.1),
                        seconds: i64::from(work) + 120,
                        meters: None,
                        incline: None,
                        resistance: None,
                        sets,
                        planned: true,
                        source: "camera".into(),
                        route: None,
                        played: 0.0,
                    });
                }
                turn += 1;
            }
        }
        // La silla, solo los días de diario de los últimos tres meses: cada vez se levanta más.
        if i as u64 >= LONG - 90 && !weekend {
            let mut t = at(d, dice.between(8.5, 9.5));
            let stop = t + (dice.between(6.0, 9.0) * 3600.0) as i64;
            let q = (i as u64 - (LONG - 90)) as f64 / 90.0;
            while t < stop {
                let long = (dice.between(25.0, 95.0) * (1.0 - 0.45 * q) * 60.0) as i64;
                sits.push((t, t + long));
                t += long + (dice.between(3.0, 12.0) * 60.0) as i64;
            }
        }
    }
    all.sort_by_key(|a| a.ts);
    (all, sits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_of_history_ending_yesterday() {
        let today = NaiveDate::from_ymd_opt(2027, 3, 1).unwrap();
        let (all, sits) = history(today);
        assert_eq!(history(today).0, all, "siempre el mismo");
        assert!(all.len() > 200 && !sits.is_empty());
        assert!(all.iter().all(|a| crate::walk::day(a.ts) < today));
        assert!(all.iter().all(|a| a.kind == "walk" || a.kind == "run" || crate::train::exercise(&a.kind).is_some()));
        let s = crate::progress::stats_of(&sits, &all, today, 30);
        assert!(s.totals.days > 8 && s.chair.is_some() && s.before.is_some());
    }
}
