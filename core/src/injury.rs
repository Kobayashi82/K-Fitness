//! «Me he hecho daño»: qué no conviene mientras dura, y qué se puede hacer en su lugar.
//!
//! Cada lesión son tramos de días con lo que duele: si cambia, se cierra uno y se abre otro, para que los días ya pasados
//! sigan contando como eran. Lo que no se puede hacer por ella sale del plan, así que ni rompe la racha ni quita puntos; lo que
//! sí se puede sigue contando. Al curarse, unos días más suaves.
//! Nada de esto sustituye a un médico: si duele mucho o no mejora, se dice.

use std::collections::BTreeSet;

use anyhow::{Result, anyhow};
use chrono::NaiveDate;
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{settings, stretch::Sore};

pub(crate) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS injuries (
        id INTEGER PRIMARY KEY,
        user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        part TEXT NOT NULL,
        pain INTEGER NOT NULL,
        start TEXT NOT NULL,
        until TEXT,
        checked TEXT NOT NULL
    );";

struct Part {
    id: &'static str,
    name: &'static str,
    /// Ejercicios que lo cargan: fuera en cuanto molesta.
    hard: &'static [&'static str],
    /// Los que lo tocan un poco: más suaves si molesta, y fuera si duele mucho.
    light: &'static [&'static str],
    /// Formas de hacer el cardio (la que más conviene, primero) y qué parte de los minutos: si molesta y si duele mucho.
    cardio: [(&'static [&'static str], f64); 2],
    /// Zonas que no se estiran si duele mucho (o sin forzar, si molesta), y la molestia equivalente del asistente.
    stretch: Option<&'static str>,
    avoid: Option<&'static str>,
}

const PARTS: [Part; 7] = [
    Part {
        id: "ampolla", name: "Ampolla en el pie",
        hard: &["talones", "marcha", "escalon", "zancada", "paso_atras", "escalador"],
        light: &["boxeo", "sentadilla", "plancha", "plancha_alta", "flexion", "pierna_atras"],
        cardio: [(&["bike"], 1.0), (&["bike"], 0.8)], stretch: None, avoid: None,
    },
    Part {
        id: "pie", name: "Pie o tobillo",
        hard: &["talones", "marcha", "escalon", "zancada", "paso_atras", "escalador", "boxeo", "sentadilla", "pared"],
        light: &["sentarse", "plancha", "plancha_alta", "flexion", "pierna_atras", "puente", "puente_una"],
        cardio: [(&["bike"], 0.8), (&[], 0.0)], stretch: Some("piernas"), avoid: None,
    },
    Part {
        id: "pierna", name: "Muslo, gemelo o cadera",
        hard: &["zancada", "paso_atras", "sentadilla", "escalon", "escalador", "marcha", "talones", "pared", "puente_una"],
        light: &["sentarse", "puente", "pierna_atras", "patada", "piernas", "bici_suelo", "boxeo", "cuadrupedia"],
        cardio: [(&["walk", "bike"], 0.7), (&[], 0.0)], stretch: Some("piernas"), avoid: None,
    },
    Part {
        id: "rodilla", name: "Rodilla",
        hard: &["sentadilla", "zancada", "pared", "escalon", "paso_atras", "escalador", "cuadrupedia", "patada", "flexion_rodillas", "plancha_rodillas", "marcha"],
        light: &["sentarse", "puente", "puente_una", "bici_suelo", "boxeo"],
        cardio: [(&["bike", "walk"], 0.7), (&[], 0.0)], stretch: Some("piernas"), avoid: Some("rodillas"),
    },
    Part {
        id: "mano", name: "Muñeca o mano",
        hard: &["flexion_mesa", "flexion_pared", "flexion_rodillas", "flexion", "fondos", "plancha_alta", "cuadrupedia", "patada", "escalador"],
        light: &["boxeo"],
        cardio: [(&["walk", "run", "bike"], 1.0), (&["walk", "run"], 1.0)], stretch: None, avoid: Some("hombros"),
    },
    Part {
        id: "hombro", name: "Hombro o brazo",
        hard: &["flexion_mesa", "flexion_rodillas", "flexion", "fondos", "cuadrupedia", "patada", "superman", "plancha", "plancha_rodillas", "plancha_alta", "boxeo", "escalador"],
        light: &["flexion_pared", "bicho"],
        cardio: [(&["walk", "bike"], 1.0), (&["walk"], 0.8)], stretch: Some("brazos"), avoid: Some("hombros"),
    },
    Part {
        id: "espalda", name: "Espalda",
        hard: &["piernas", "superman", "abdominal", "bici_suelo", "plancha_alta", "escalador", "fondos"],
        light: &["zancada", "sentadilla", "patada", "plancha", "puente_una", "paso_atras", "flexion", "pared", "escalon"],
        cardio: [(&["walk", "bike"], 0.8), (&["walk"], 0.5)], stretch: Some("espalda"), avoid: Some("espalda"),
    },
];

/// Cada cuántos días se pregunta cómo va, si molesta y si duele mucho.
const ASK: [i64; 2] = [3, 2];
/// Días sin curarse a partir de los que se aconseja consultarlo.
const LONG: i64 = 10;

fn part(id: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.id == id)
}

/// Un tramo: desde `start` hasta el día anterior a `until`.
#[derive(Debug, Clone, PartialEq)]
pub struct Injury {
    id: i64,
    part: String,
    pain: u8,
    start: NaiveDate,
    until: Option<NaiveDate>,
    checked: NaiveDate,
}

impl Injury {
    fn on(&self, day: NaiveDate) -> bool {
        day >= self.start && self.until.is_none_or(|u| day < u)
    }
}

pub fn all(db: &Connection, user: i64) -> Result<Vec<Injury>> {
    let mut st = db.prepare("SELECT id, part, pain, start, until, checked FROM injuries WHERE user_id=?1 ORDER BY start, id")?;
    let rows = st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, String>(5)?)))?;
    rows.map(|r| {
        let (id, part, pain, start, until, checked) = r?;
        Ok(Injury { id, part, pain, start: start.parse()?, until: until.map(|u| u.parse()).transpose()?, checked: checked.parse()? })
    })
    .collect()
}

/// El primer día de la lesión a la que pertenece un tramo: los seguidos son la misma.
fn since(list: &[Injury], of: &Injury) -> NaiveDate {
    let mut start = of.start;
    while let Some(p) = list.iter().find(|i| i.part == of.part && i.until == Some(start) && i.start < start) {
        start = p.start;
    }
    start
}

/// Cuánto hay que cuidarse en la cinta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Ease {
    None,
    /// Recién curada: cuestas suaves.
    Mild,
    /// Duele: en llano y a su ritmo.
    Flat,
}

/// ¿Se hace bici? En Ajustes → Cinta y bici se quita, y entonces no sale en ningún plan.
pub fn bike(db: &Connection) -> bool {
    settings::number(db, "no_bike") != Some(1)
}

pub fn set_bike(db: &Connection, on: bool) -> Result<()> {
    settings::set(db, "no_bike", !on as i64)
}

/// Cómo está un día, para adaptar lo que toca.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hurt {
    /// (parte, 1 molesta, 2 duele mucho).
    now: Vec<(&'static str, u8)>,
    /// Curadas hace poco: unos días con cuidado.
    back: Vec<&'static str>,
    /// No hace bici: no es una forma de hacer el cardio, ni cuando es la única que no carga lo que duele.
    no_bike: bool,
}

impl Hurt {
    /// `bike`: si hace bici ([`bike`]).
    pub fn on(list: &[Injury], day: NaiveDate, bike: bool) -> Hurt {
        let mut h = Hurt { no_bike: !bike, ..Hurt::default() };
        for i in list {
            let Some(p) = part(&i.part) else { continue };
            if i.on(day) {
                h.now.push((p.id, i.pain));
            } else if let Some(u) = i.until.filter(|u| *u <= day) {
                // Tras una semana o más de lesión, una semana suave; si no, tres días.
                let tail = if (u - since(list, i)).num_days() >= 7 { 7 } else { 3 };
                if (day - u).num_days() < tail && !list.iter().any(|x| x.part == i.part && x.start >= u && x.start <= day) {
                    h.back.push(p.id);
                }
            }
        }
        h
    }

    pub fn none(&self) -> bool {
        self.now.is_empty() && self.back.is_empty()
    }

    /// 0, como siempre; 1, más suave; 2, no.
    pub fn level(&self, exercise: &str) -> u8 {
        let hits = |p: &Part, hard: u8, light: u8| if p.hard.contains(&exercise) { hard } else if p.light.contains(&exercise) { light } else { 0 };
        let now = self.now.iter().filter_map(|(id, pain)| Some(hits(part(id)?, 2, *pain)));
        let back = self.back.iter().filter_map(|id| Some(hits(part(id)?, 1, 1)));
        now.chain(back).max().unwrap_or(0)
    }

    /// Las formas de hacer el cardio que le van, la mejor primero, y qué parte de los minutos. Ninguna: hoy no.
    pub fn cardio(&self) -> (Vec<&'static str>, f64) {
        let mut ways = if self.no_bike { vec!["walk", "run"] } else { vec!["walk", "run", "bike"] };
        let mut share = 1.0f64;
        for (id, pain) in &self.now {
            let Some(p) = part(id) else { continue };
            let (ok, s) = p.cardio[(*pain as usize - 1).min(1)];
            let kept: Vec<_> = ok.iter().copied().filter(|w| ways.contains(w)).collect();
            (ways, share) = (kept, share.min(s));
        }
        for p in self.back.iter().filter_map(|id| part(id)) {
            // Correr es lo último que vuelve.
            if !p.cardio[0].0.contains(&"run") {
                ways.retain(|w| *w != "run");
                share = share.min(0.8);
            }
        }
        (ways, share)
    }

    /// En la cinta: lo que se carga al andar (todo menos el brazo), en llano; recién curado, con cuestas suaves.
    pub fn belt(&self) -> Ease {
        let legs = |id: &&'static str| !matches!(*id, "mano" | "hombro");
        if self.now.iter().any(|(id, _)| legs(id)) {
            Ease::Flat
        } else if self.back.iter().any(legs) {
            Ease::Mild
        } else {
            Ease::None
        }
    }

    /// Para los estiramientos: las molestias que hay que evitar y las zonas tocadas.
    pub fn stretching(&self) -> (Vec<String>, Sore) {
        let parts: Vec<(&Part, u8)> = self.now.iter().filter_map(|(id, n)| Some((part(id)?, *n))).chain(self.back.iter().filter_map(|id| Some((part(id)?, 1)))).collect();
        let mut sore = Sore::new();
        for (p, n) in &parts {
            if let Some(a) = p.stretch {
                let s = sore.entry(a.to_string()).or_default();
                *s = (*s).max(*n);
            }
        }
        (parts.iter().filter_map(|(p, _)| p.avoid).map(String::from).collect(), sore)
    }
}

pub fn hurt(db: &Connection, user: i64, day: NaiveDate) -> Result<Hurt> {
    Ok(Hurt::on(&all(db, user)?, day, bike(db)))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Now {
    pub part: &'static str,
    pub name: &'static str,
    pub pain: u8,
    pub since: NaiveDate,
    /// Toca preguntar cómo va.
    pub ask: bool,
    /// Conviene consultarlo: duele mucho desde hace días, o lleva demasiado.
    pub doctor: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub now: Vec<Now>,
    /// Curadas hace poco: aún va más suave.
    pub back: Vec<&'static str>,
    /// Cómo llevará la app la cinta, y las formas de hacer el cardio que le van.
    pub belt: Ease,
    pub ways: Vec<&'static str>,
    /// Las que se pueden elegir: (id, nombre).
    pub parts: Vec<(&'static str, &'static str)>,
}

pub fn view(db: &Connection, user: i64, today: NaiveDate) -> Result<View> {
    let list = all(db, user)?;
    let now = list
        .iter()
        .filter(|i| i.on(today))
        .filter_map(|i| {
            let p = part(&i.part)?;
            let since = since(&list, i);
            let days = (today - since).num_days();
            let ask = (today - i.checked).num_days() >= ASK[(i.pain as usize - 1).min(1)];
            Some(Now { part: p.id, name: p.name, pain: i.pain, since, ask, doctor: days >= LONG || (i.pain == 2 && days >= ASK[1]) })
        })
        .collect();
    let hurt = Hurt::on(&list, today, bike(db));
    let back: BTreeSet<_> = hurt.back.iter().filter_map(|id| Some(part(id)?.name)).collect();
    Ok(View { now, back: back.into_iter().collect(), belt: hurt.belt(), ways: hurt.cardio().0, parts: PARTS.iter().map(|p| (p.id, p.name)).collect() })
}

/// Se ha hecho daño, o ha cambiado lo que duele, o sigue igual (vale como respuesta a «¿cómo va?»).
pub fn set(db: &Connection, user: i64, today: NaiveDate, id: &str, pain: u8) -> Result<()> {
    if part(id).is_none() || !(1..=2).contains(&pain) {
        return Err(anyhow!("eso no se conoce"));
    }
    let day = today.to_string();
    match all(db, user)?.into_iter().find(|i| i.part == id && i.on(today)) {
        // Lo de hoy se corrige; lo de días pasados se queda como fue.
        Some(i) if i.pain == pain || i.start == today => {
            db.execute("UPDATE injuries SET pain=?2, checked=?3 WHERE id=?1", params![i.id, pain, day])?;
        }
        old => {
            let tx = db.unchecked_transaction()?;
            if let Some(i) = old {
                tx.execute("UPDATE injuries SET until=?2 WHERE id=?1", params![i.id, day])?;
            }
            tx.execute("INSERT INTO injuries (user_id, part, pain, start, checked) VALUES (?1, ?2, ?3, ?4, ?4)", params![user, id, pain, day])?;
            tx.commit()?;
        }
    }
    Ok(())
}

/// «Ya estoy bien». Lo puesto hoy mismo se quita sin dejar rastro: fue un error.
pub fn stop(db: &Connection, user: i64, today: NaiveDate, id: &str) -> Result<()> {
    let list = all(db, user)?;
    for i in list.iter().filter(|i| i.part == id && i.on(today)) {
        if i.start < today {
            db.execute("UPDATE injuries SET until=?2 WHERE id=?1", params![i.id, today.to_string()])?;
        } else {
            db.execute("DELETE FROM injuries WHERE id=?1", [i.id])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::Days;

    use super::*;
    use crate::{db::test_db, train};

    fn d(n: u64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap() + Days::new(n)
    }

    #[test]
    fn parts_name_real_exercises() {
        for p in &PARTS {
            assert!(p.hard.iter().chain(p.light).all(|e| train::exercise(e).is_some()), "{}", p.id);
            assert!(p.hard.iter().all(|e| !p.light.contains(e)), "{}", p.id);
        }
    }

    #[test]
    fn the_belt_goes_easy() {
        let db = test_db();
        let belt = |n| hurt(&db, 1, d(n)).unwrap().belt();
        assert_eq!(belt(0), Ease::None);
        set(&db, 1, d(0), "mano", 2).unwrap();
        assert_eq!(belt(0), Ease::None, "con la mano se anda igual");
        set(&db, 1, d(0), "rodilla", 1).unwrap();
        assert_eq!(belt(0), Ease::Flat);
        stop(&db, 1, d(2), "rodilla").unwrap();
        assert_eq!((belt(2), belt(5)), (Ease::Mild, Ease::None));
        let (l, c) = (crate::guide::Level { speed: 4.7, incline: 3.0, done: 0, run: 7.0, runs: 0, ground: 0.0 }, crate::guide::Caps::default());
        let goal = crate::guide::Goal { km: false, amount: 30.0, run: false };
        let (l1, c1) = crate::guide::careful(l, c, Ease::Flat);
        // También con las cuestas de la ruta, y aunque suba un 15 %.
        for g in [crate::guide::build(&l1, c1, goal, 0).unwrap(), crate::guide::build_on(&l1, c1, goal, 0, "Ruta", |_| 15.0).unwrap()] {
            assert!(g.parts.iter().all(|p| p.incline == 0.0 && p.speed <= 4.7), "{:?}", g.parts);
        }
        let (l2, c2) = crate::guide::careful(l, c, Ease::Mild);
        assert!(crate::guide::build_on(&l2, c2, goal, 0, "Ruta", |_| 15.0).unwrap().parts.iter().all(|p| p.incline <= 4.0));
    }

    #[test]
    fn from_the_first_day_to_the_last() {
        let db = test_db();
        set(&db, 1, d(0), "ampolla", 1).unwrap();
        let h = hurt(&db, 1, d(0)).unwrap();
        assert_eq!((h.level("zancada"), h.level("sentadilla"), h.level("puente")), (2, 1, 0));
        assert_eq!(h.cardio(), (vec!["bike"], 1.0));
        assert!(hurt(&db, 1, d(5)).unwrap().level("zancada") == 2, "dura hasta que se diga");
        assert!(!view(&db, 1, d(2)).unwrap().now[0].ask && view(&db, 1, d(3)).unwrap().now[0].ask);
        set(&db, 1, d(3), "ampolla", 1).unwrap();
        assert!(!view(&db, 1, d(4)).unwrap().now[0].ask, "sigue igual: ya contestado");
        // Empeora: lo de antes se queda como fue, y es la misma lesión.
        set(&db, 1, d(4), "ampolla", 2).unwrap();
        assert_eq!((hurt(&db, 1, d(3)).unwrap().level("sentadilla"), hurt(&db, 1, d(4)).unwrap().level("sentadilla")), (1, 2));
        let v = view(&db, 1, d(4)).unwrap();
        assert_eq!((v.now.len(), v.now[0].since, v.now[0].doctor), (1, d(0), true));
        // Curada a los 8 días: una semana con cuidado, sin correr.
        stop(&db, 1, d(8), "ampolla").unwrap();
        let h = hurt(&db, 1, d(8)).unwrap();
        assert_eq!((h.level("zancada"), h.cardio().0), (1, vec!["walk", "bike"]));
        assert_eq!(view(&db, 1, d(8)).unwrap().back, ["Ampolla en el pie"]);
        assert!(!hurt(&db, 1, d(14)).unwrap().none() && hurt(&db, 1, d(15)).unwrap().none());
        // Puesto y quitado el mismo día: no ha pasado nada.
        set(&db, 1, d(30), "mano", 2).unwrap();
        stop(&db, 1, d(30), "mano").unwrap();
        assert!(hurt(&db, 1, d(30)).unwrap().none());
        assert!(set(&db, 1, d(30), "pelo", 1).is_err() && set(&db, 1, d(30), "mano", 3).is_err());
    }

    #[test]
    fn several_at_once() {
        let db = test_db();
        set(&db, 1, d(0), "ampolla", 1).unwrap();
        set(&db, 1, d(0), "hombro", 2).unwrap();
        let h = hurt(&db, 1, d(0)).unwrap();
        assert!(h.cardio().0.is_empty(), "ni andar por la ampolla, ni bici por el hombro");
        assert_eq!(h.stretching(), (vec!["hombros".to_string()], [("brazos".to_string(), 2)].into()));
    }
}
