//! El informe para el médico: lo de un periodo, con las cuentas hechas. La página lo pinta y se imprime o se guarda
//! como PDF desde el navegador. Solo lee.

use anyhow::{Result, anyhow};
use chrono::{Days, Local, NaiveDate};
use kfitness_core::{agenda, db, pressure, waist, walk};
use rusqlite::Connection;
use serde_json::{Value, json};

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn mean(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

pub fn build(db: &Connection, user: i64, days: u64) -> Result<Value> {
    let u = db::users(db)?.into_iter().find(|u| u.id == user).ok_or_else(|| anyhow!("ese perfil no existe"))?;
    let today = kfitness_core::walk::today();
    let from = today - Days::new(days.clamp(7, 365) - 1);
    let inside = |ts: i64| walk::day(ts) >= from;
    let h = u.height_cm / 100.0;

    // Tensión: cada vez (tomas seguidas juntas), y las medias de mañana y noche.
    let readings: Vec<_> = pressure::all(db, user)?.into_iter().filter(|r| inside(r.ts)).collect();
    let sessions = pressure::sessions(&readings);
    let by = |m: pressure::Moment| {
        let l: Vec<_> = readings.iter().filter(|r| pressure::slot(r.ts).1 == m).copied().collect();
        pressure::mean(&l)
    };
    let all_mean = pressure::mean(&readings);
    let tension = json!({
        "sessions": sessions.iter().map(|s| json!({ "ts": s.ts, "sys": s.systolic, "dia": s.diastolic, "pulse": s.pulse, "n": s.readings.len() })).collect::<Vec<_>>(),
        "mean": all_mean, "morning": by(pressure::Moment::Morning), "evening": by(pressure::Moment::Evening),
        "level": all_mean.map(pressure::level), "readings": readings.len(),
        "pulse": mean(&readings.iter().filter_map(|r| r.pulse.map(f64::from)).collect::<Vec<_>>()).map(f64::round),
    });

    // Peso: la media de cada día, el principio, el final y el cambio.
    let scale: Vec<(i64, f64)> = db::measurements(db)?.into_iter().filter(|m| m.user_id == Some(user) && inside(m.timestamp)).map(|m| (m.timestamp, m.weight)).collect();
    let daily = kfitness_core::forecast::daily(&scale);
    let first = daily.first().map(|x| x.1);
    let last = daily.last().map(|x| x.1);
    let w = waist::all(db, user)?.into_iter().filter(|x| inside(x.ts)).collect::<Vec<_>>();
    let weight = json!({
        "days": daily.iter().map(|(d, v)| json!([d.to_string(), r1(*v)])).collect::<Vec<_>>(),
        "first": first.map(r1), "last": last.map(r1), "change": first.zip(last).map(|(a, b)| r1(b - a)),
        "bmi": last.map(|l| r1(l / (h * h))),
        "waist": w.iter().map(|x| json!([walk::day(x.ts).to_string(), x.cm])).collect::<Vec<_>>(),
        "waistRatio": w.last().map(|x| (x.cm / u.height_cm * 100.0).round() / 100.0),
    });

    // Ejercicio, por semanas: días activos, minutos, km y ratos de tabla.
    let acts: Vec<_> = walk::all(db, user)?.into_iter().filter(|a| inside(a.ts)).collect();
    let mut weeks: std::collections::BTreeMap<NaiveDate, (std::collections::BTreeSet<NaiveDate>, i64, f64, usize)> = Default::default();
    for a in &acts {
        let d = walk::day(a.ts);
        let e = weeks.entry(kfitness_core::menu::monday(d)).or_default();
        e.0.insert(d);
        e.1 += a.seconds;
        e.2 += a.meters.unwrap_or(0.0) / 1000.0;
        e.3 += usize::from(!a.sets.is_empty());
    }
    let exercise = json!({
        "weeks": weeks.iter().map(|(m, (d, s, km, sets))| json!({ "monday": m.to_string(), "days": d.len(), "minutes": s / 60, "km": r1(*km), "strength": sets })).collect::<Vec<_>>(),
        "activeDays": acts.iter().map(|a| walk::day(a.ts)).collect::<std::collections::BTreeSet<_>>().len(),
        "minutes": acts.iter().map(|a| a.seconds).sum::<i64>() / 60,
    });

    // Comida: lo apuntado, por días con algo apuntado.
    let mut kcal = Vec::new();
    let mut prot = Vec::new();
    let mut logged = 0;
    let mut d = from;
    while d <= today {
        let e = agenda::eaten(db, user, d)?;
        if !e.is_empty() && d < today {
            logged += 1;
            kcal.push(e.iter().filter_map(|x| x.kcal).sum::<i64>() as f64);
            if e.iter().all(|x| x.protein.is_some()) {
                prot.push(e.iter().filter_map(|x| x.protein).sum::<f64>());
            }
        }
        d = d + Days::new(1);
    }
    let (target_kcal, target_prot) = crate::day_target(db, user)?;
    let food = json!({ "logged": logged, "kcal": mean(&kcal).map(f64::round), "protein": mean(&prot).map(f64::round), "targetKcal": target_kcal.round(), "targetProtein": target_prot.round() });

    // Tiempo sentado al PC, de media en los días con datos.
    let mut sit = Vec::new();
    let mut longest: i64 = 0;
    let mut d = from;
    while d < today {
        let (a, b) = (start(d), start(d + Days::new(1)));
        let (t, l) = kfitness_core::sitting::summary(db, a, b)?;
        if t > 0 {
            sit.push(t as f64);
            longest = longest.max(l);
        }
        d = d + Days::new(1);
    }
    let sitting = json!({ "days": sit.len(), "hours": mean(&sit).map(|s| r1(s / 3600.0)), "longest": longest / 60 });

    Ok(json!({
        // El nombre de la hoja, si se ha puesto uno (el de verdad, con apellidos); si no, el del perfil.
        "name": kfitness_core::settings::text(db, "report-name").filter(|n| !n.trim().is_empty()).unwrap_or(u.name), "age": db::age_at(&u.birth_date, crate::now())?, "sex": u.sex, "height": u.height_cm,
        "from": from.to_string(), "to": today.to_string(), "made": crate::now(),
        "tension": tension, "weight": weight, "exercise": exercise, "food": food, "sitting": sitting,
    }))
}

fn start(d: NaiveDate) -> i64 {
    use chrono::TimeZone;
    Local.from_local_datetime(&d.and_time(chrono::NaiveTime::MIN)).earliest().map_or(0, |t| t.timestamp())
}
