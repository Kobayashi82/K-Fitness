//! El resumen de los lunes: la semana pasada (de lunes a domingo) al lado de la anterior, lo mejor y lo que más se
//! puede mejorar. Sale en Hoy desde el lunes hasta que se le da a «Entendido» (texto `weekly-seen:<perfil>`, el lunes de
//! la semana vista), en todos los aparatos. Solo lee.

use std::collections::BTreeSet;

use anyhow::Result;
use chrono::{Days, Local, NaiveDate, NaiveTime, TimeZone};
use kfitness_core::{agenda, db, menu, pressure, progress, settings, sitting, walk};
use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Week {
    pub monday: String,
    pub active_days: usize,
    pub minutes: i64,
    pub km: f64,
    /// Ratos con series (la tabla).
    pub strength: usize,
    pub route_km: f64,
    /// Media de las pesadas de la semana.
    pub weight: Option<f64>,
    pub pressure: Option<(i32, i32)>,
    /// Horas sentado de media en los días con datos, y el rato más largo, en minutos.
    pub sitting: Option<f64>,
    pub longest: i64,
    pub food_days: usize,
    pub kcal: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub last: Week,
    pub before: Week,
    /// Logros conseguidos la semana pasada.
    pub goals: Vec<progress::Achievement>,
    pub streak: i64,
    pub best: String,
    pub improve: String,
}

fn start(d: NaiveDate) -> i64 {
    Local.from_local_datetime(&d.and_time(NaiveTime::MIN)).earliest().map_or(0, |t| t.timestamp())
}

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0 + 0.0
}

fn week(db: &Connection, user: i64, monday: NaiveDate, all: &[kfitness_core::activity::Activity]) -> Result<Week> {
    let end = monday + Days::new(7);
    let inside = |ts: i64| (monday..end).contains(&walk::day(ts));
    let acts: Vec<_> = all.iter().filter(|a| inside(a.ts)).collect();
    let weights: Vec<f64> = db::measurements(db)?.into_iter().filter(|m| m.user_id == Some(user) && inside(m.timestamp)).map(|m| m.weight).collect();
    let readings: Vec<_> = pressure::all(db, user)?.into_iter().filter(|r| inside(r.ts)).collect();
    let (mut sat, mut longest) = (Vec::new(), 0);
    let (mut food_days, mut kcal) = (0, Vec::new());
    for i in 0..7 {
        let d = monday + Days::new(i);
        let (t, l) = sitting::summary(db, start(d), start(d + Days::new(1)))?;
        if t > 0 {
            sat.push(t as f64);
            longest = longest.max(l);
        }
        let e = agenda::eaten(db, user, d)?;
        if !e.is_empty() {
            food_days += 1;
            kcal.push(e.iter().filter_map(|x| x.kcal).sum::<i64>());
        }
    }
    Ok(Week {
        monday: monday.to_string(),
        active_days: acts.iter().map(|a| walk::day(a.ts)).collect::<BTreeSet<_>>().len(),
        minutes: acts.iter().map(|a| a.seconds).sum::<i64>() / 60,
        km: r1(acts.iter().map(|a| a.meters.unwrap_or(0.0)).sum::<f64>() / 1000.0),
        strength: acts.iter().filter(|a| !a.sets.is_empty()).map(|a| walk::day(a.ts)).collect::<BTreeSet<_>>().len(),
        route_km: r1(acts.iter().filter(|a| a.route.is_some()).map(|a| a.route_meters()).sum::<f64>() / 1000.0),
        weight: (!weights.is_empty()).then(|| r1(weights.iter().sum::<f64>() / weights.len() as f64)),
        pressure: pressure::mean(&readings),
        sitting: (!sat.is_empty()).then(|| r1(sat.iter().sum::<f64>() / sat.len() as f64 / 3600.0)),
        longest: longest / 60,
        food_days,
        kcal: (!kcal.is_empty()).then(|| kcal.iter().sum::<i64>() / kcal.len() as i64),
    })
}

/// Lo mejor y lo que más se puede mejorar, comparando con la semana anterior.
fn verdict(l: &Week, b: &Week, goals: usize) -> (String, String) {
    let n = |x: usize, one: &str, many: &str| if x == 1 { format!("1 {one}") } else { format!("{x} {many}") };
    let best = if l.active_days >= 5 {
        format!("{} con ejercicio: una semana muy completa.", n(l.active_days, "día", "días"))
    } else if l.minutes > b.minutes && b.minutes > 0 {
        format!("Más ejercicio que la semana anterior: {} minutos, {} más.", l.minutes, l.minutes - b.minutes)
    } else if let (Some(a), Some(p)) = (l.weight, b.weight)
        && a < p
    {
        format!("Tu peso medio ha bajado {} kg.", format!("{:.1}", p - a).replace('.', ","))
    } else if goals > 0 {
        format!("{} conseguidos.", n(goals, "logro", "logros"))
    } else if l.active_days > 0 {
        format!("{} con ejercicio. Cada uno cuenta.", n(l.active_days, "día", "días"))
    } else {
        "Una semana nueva para empezar: con un paseo corto al día ya cambia.".into()
    };
    let improve = if l.active_days < 3 {
        format!("Llegar al menos a 3 días con ejercicio (la semana pasada, {}).", l.active_days)
    } else if l.longest > 90 {
        format!("El rato más largo sentado fue de {} minutos: levántate en cada aviso.", l.longest)
    } else if l.weight.is_none() {
        "Pesarte algún día: sin pesadas no se ve cómo vas.".into()
    } else if l.food_days < 4 {
        format!("Apuntar lo que comes más días (la semana pasada, {}).", l.food_days)
    } else if l.strength < 2 {
        "Hacer la tabla al menos dos días.".into()
    } else {
        "Seguir así: mantener esto ya es mucho.".into()
    };
    (best, improve)
}

/// El de la semana pasada, si aún no se ha dado por visto. `force`: aunque se haya visto (para el coach).
pub fn get(db: &Connection, user: i64, force: bool) -> Result<Option<Summary>> {
    let today = kfitness_core::walk::today();
    let monday = menu::monday(today) - Days::new(7);
    if !force && settings::text(db, &key(user)).is_some_and(|s| s == monday.to_string()) {
        return Ok(None);
    }
    let all = walk::all(db, user)?;
    // Sin nada de la semana pasada ni de la anterior (recién empezado), no hay resumen.
    let (last, before) = (week(db, user, monday, &all)?, week(db, user, monday - Days::new(7), &all)?);
    let empty = |w: &Week| w.active_days == 0 && w.weight.is_none() && w.sitting.is_none() && w.food_days == 0;
    if empty(&last) && empty(&before) {
        return Ok(None);
    }
    let goals: Vec<_> = progress::earned(&progress::goals(db, user, &all, today)?)
        .into_iter()
        .filter(|g| g.date.parse::<NaiveDate>().is_ok_and(|d| (monday..monday + Days::new(7)).contains(&d)))
        .collect();
    let streak = agenda::get(db, user, Local::now().naive_local())?.map_or(0, |a| a.streak);
    let (best, improve) = verdict(&last, &before, goals.len());
    Ok(Some(Summary { last, before, goals, streak, best, improve }))
}

fn key(user: i64) -> String {
    format!("weekly-seen:{user}")
}

pub fn seen(db: &Connection, user: i64, monday: &str) -> Result<()> {
    settings::set_text(db, &key(user), &monday.parse::<NaiveDate>()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_best_and_what_to_improve() {
        let w = |d, m, wt: Option<f64>, long| Week { active_days: d, minutes: m, weight: wt, longest: long, food_days: 5, strength: 2, ..Week::default() };
        let (b, i) = verdict(&w(5, 200, Some(73.0), 40), &w(3, 100, Some(73.5), 40), 0);
        assert!(b.contains("5 días") && i.contains("Seguir así"), "{b} | {i}");
        let (b, i) = verdict(&w(2, 60, Some(72.8), 40), &w(2, 90, Some(73.5), 40), 0);
        assert!(b.contains("bajado 0,7"), "{b}");
        assert!(i.contains("3 días"), "{i}");
        let (_, i) = verdict(&w(4, 60, None, 120), &w(2, 90, None, 40), 1);
        assert!(i.contains("120 minutos"), "{i}");
    }
}
