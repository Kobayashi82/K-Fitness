//! Rutas hechas aquí o que ha hecho otro de la familia. Viajan en la tarjeta, en `myRoutes` (docs/CAMINAR-JUNTOS.md), con
//! el formato de Weight Tracker y el trazado en polilíneas.

use anyhow::{Result, anyhow, ensure};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{settings, share::{emoji, list, text}, walk::{self, Route}};

pub type Point = (f64, f64);

pub const GROUP: &str = "Rutas propias";
/// Cuántas viajan en la tarjeta y lo que puede ocupar cada una.
const IN_CARD: usize = 10;
const MAX_BYTES: usize = 60_000;
/// Todas juntas: la tarjeta admite 300 KB.
const MAX_ALL: usize = 200_000;
const MAX_MADE: usize = 100;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Made {
    pub id: String,
    /// Sube cada vez que se cambia.
    pub rev: i64,
    pub name: String,
    /// Cómo la llamo yo: no sale de aquí. Vacío, por su nombre.
    pub alias: String,
    pub end: String,
    pub stops: Vec<(String, f64)>,
    pub legs: Vec<Vec<Point>>,
    pub heights: Vec<(f64, f64)>,
    pub places: Vec<(String, f64)>,
    /// Quién la hizo: vacío si soy yo.
    pub by: String,
    /// Se manda a la familia.
    pub share: bool,
    /// Quitada de la lista. Se guarda si hay kilómetros andados en ella.
    pub hidden: bool,
    /// Bajar el satélite, el topográfico y las calles.
    pub maps: bool,
    /// Lo que ya está preparado en este PC: el relieve del fondo (sur, oeste, norte y este), y los mapas.
    pub relief: Option<[f64; 4]>,
    pub maps_done: bool,
    /// Fuera de España los mapas salen de otro sitio.
    pub spain: Option<bool>,
}

impl Made {
    pub fn len(&self) -> f64 {
        self.stops.last().map_or(0.0, |s| s.1)
    }

    pub fn is_empty(&self) -> bool {
        self.stops.is_empty()
    }

    /// ¿Queda algo por preparar?
    pub fn pending(&self) -> bool {
        !self.hidden && (self.heights.is_empty() || self.relief.is_none() || (self.maps && !self.maps_done))
    }

    /// Cada punto del trazado con su kilómetro, repartido entre paradas como en el mapa.
    pub fn with_km(&self) -> Vec<(f64, Point)> {
        with_km(&self.stops, &self.legs)
    }

    fn route(&self) -> Route {
        Route {
            id: self.id.clone(), name: if self.alias.is_empty() { self.name.clone() } else { self.alias.clone() }, wt: self.name.clone(), group: GROUP.into(), end: self.end.clone(), stops: self.stops.clone(), legs: self.legs.clone(),
            custom: true, hidden: self.hidden, heights: self.heights.clone(), places: self.places.clone(),
        }
    }
}

pub fn with_km(stops: &[(String, f64)], legs: &[Vec<Point>]) -> Vec<(f64, Point)> {
    let mut out = Vec::new();
    for (i, leg) in legs.iter().enumerate() {
        let (from, to) = (stops[i].1, stops[i + 1].1);
        let mut d = vec![0.0];
        for w in leg.windows(2) {
            d.push(d[d.len() - 1] + meters(w[0], w[1]));
        }
        let all = d[d.len() - 1].max(1e-9);
        out.extend(leg.iter().zip(&d).skip(usize::from(i > 0)).map(|(p, x)| (from + (to - from) * x / all, *p)));
    }
    out
}

pub fn meters(a: Point, b: Point) -> f64 {
    ((b.0 - a.0) * 111_200.0).hypot((b.1 - a.1) * 111_200.0 * a.0.to_radians().cos())
}

/// Quita los puntos que no mueven el dibujo más de `tol` metros.
pub fn simplify(line: &[Point], tol: f64) -> Vec<Point> {
    if line.len() < 3 {
        return line.to_vec();
    }
    let k = line[0].0.to_radians().cos();
    let xy = |p: Point| (p.1 * 111_200.0 * k, p.0 * 111_200.0);
    let mut keep = vec![false; line.len()];
    (keep[0], keep[line.len() - 1]) = (true, true);
    let mut todo = vec![(0, line.len() - 1)];
    while let Some((a, b)) = todo.pop() {
        let ((ax, ay), (bx, by)) = (xy(line[a]), xy(line[b]));
        let (dx, dy) = (bx - ax, by - ay);
        let l = dx * dx + dy * dy;
        let far = |p: Point| {
            let (x, y) = xy(p);
            let t = if l > 0.0 { (((x - ax) * dx + (y - ay) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
            (x - ax - t * dx).hypot(y - ay - t * dy)
        };
        if let Some((n, d)) = (a + 1..b).map(|n| (n, far(line[n]))).max_by(|x, y| x.1.total_cmp(&y.1))
            && d > tol
        {
            keep[n] = true;
            todo.extend([(a, n), (n, b)]);
        }
    }
    line.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// Polilínea de Google, con 5 decimales.
fn encode(line: &[Point]) -> String {
    let mut out = String::new();
    let (mut la, mut lo) = (0i64, 0i64);
    for p in line {
        let (a, o) = ((p.0 * 1e5).round() as i64, (p.1 * 1e5).round() as i64);
        for d in [a - la, o - lo] {
            let mut v = if d < 0 { !(d << 1) } else { d << 1 };
            while v >= 0x20 {
                out.push((((v & 0x1f) | 0x20) as u8 + 63) as char);
                v >>= 5;
            }
            out.push((v as u8 + 63) as char);
        }
        (la, lo) = (a, o);
    }
    out
}

pub fn decode(s: &str) -> Option<Vec<Point>> {
    let (mut out, mut at, mut it) = (Vec::new(), [0i64; 2], s.bytes().peekable());
    while it.peek().is_some() {
        for v in &mut at {
            let (mut n, mut shift) = (0i64, 0);
            loop {
                let b = i64::from(it.next()?.checked_sub(63)?);
                n |= (b & 0x1f) << shift;
                shift += 5;
                if b < 0x20 {
                    break;
                }
                if shift > 35 {
                    return None;
                }
            }
            *v += if n & 1 == 1 { !(n >> 1) } else { n >> 1 };
        }
        out.push((at[0] as f64 / 1e5, at[1] as f64 / 1e5));
    }
    Some(out)
}

fn pairs(v: &Value, max: usize, top: f64) -> Vec<(String, f64)> {
    list(v, max).map(|x| (text(&x[0], 60).trim().to_string(), x[1].as_f64().unwrap_or(-1.0))).filter(|(n, k)| !n.is_empty() && (0.0..=top).contains(k)).collect()
}

/// Comprueba una ruta que llega del editor o de otra persona. Los tramos, en polilíneas o en puntos.
pub fn clean(v: &Value) -> Result<Made> {
    let bad = || anyhow!("la ruta no es válida");
    let stops: Vec<(String, f64)> = list(&v["stops"], 30)
        .map(|x| Some((Some(text(&x[0], 60).trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Parada".into()), x[1].as_f64().filter(|k| (0.0..=5000.0).contains(k))?)))
        .collect::<Option<_>>().ok_or_else(bad)?;
    ensure!(stops.len() >= 2, "hacen falta al menos dos paradas");
    ensure!(stops[0].1 == 0.0 && stops.windows(2).all(|w| w[1].1 > w[0].1), "las paradas no van en orden");
    let legs: Vec<Vec<Point>> = list(&v["legs"], 30)
        .map(|l| match l.as_str() {
            Some(s) if s.len() <= 200_000 => decode(s),
            Some(_) => None,
            None => list(l, 20_000).map(|p| Some((p[0].as_f64()?, p[1].as_f64()?))).collect(),
        })
        .collect::<Option<_>>().ok_or_else(bad)?;
    ensure!(legs.len() + 1 == stops.len() && legs.iter().all(|l| l.len() >= 2), "falta el trazado entre dos paradas");
    ensure!(legs.iter().flatten().all(|p| p.0.abs() <= 85.0 && p.1.abs() <= 180.0), "hay un punto fuera del mapa");
    let len = stops[stops.len() - 1].1;
    let heights: Vec<(f64, f64)> = list(&v["heights"], 5000).filter_map(|x| Some((x[0].as_f64()?, x[1].as_f64()?))).filter(|(k, h)| (0.0..=len + 0.05).contains(k) && (-500.0..=9000.0).contains(h)).collect();
    // Con un hueco o desordenadas no valen: se vuelven a sacar aquí.
    let whole = heights.len() >= 2 && heights[0].0 == 0.0 && heights[heights.len() - 1].0 >= len - 0.05 && heights.windows(2).all(|w| w[0].0 <= w[1].0);
    Ok(Made {
        id: v["id"].as_str().filter(|i| is_id(i)).unwrap_or_default().into(),
        rev: v["rev"].as_i64().unwrap_or(1).clamp(1, 1_000_000),
        name: Some(text(&v["name"], 60).trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("{} → {}", stops[0].0, stops[stops.len() - 1].0)),
        end: emoji(v["end"].as_str().unwrap_or("")).unwrap_or("🏁").into(),
        places: pairs(&v["places"], 200, len),
        heights: if whole { heights } else { vec![] },
        stops, legs,
        ..Made::default()
    })
}

/// Los de Weight Tracker: `c-` y de 4 a 20 letras o números.
pub fn is_id(id: &str) -> bool {
    id.strip_prefix("c-").is_some_and(|r| (4..=20).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

pub fn all(db: &Connection) -> Vec<Made> {
    settings::text(db, "made-routes").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn store(db: &Connection, l: &[Made]) -> Result<()> {
    settings::set_text(db, "made-routes", &serde_json::to_string(l)?)?;
    walk::set_made(l.iter().map(Made::route).collect());
    Ok(())
}

/// Al arrancar.
pub fn load(db: &Connection) {
    walk::set_made(all(db).iter().map(Made::route).collect());
}

/// Guarda una nueva o cambia la que tenga el mismo identificador.
pub fn save(db: &Connection, m: Made) -> Result<()> {
    let mut l = all(db);
    match l.iter_mut().find(|x| x.id == m.id) {
        Some(old) => *old = m,
        None => {
            ensure!(l.len() < MAX_MADE, "ya hay demasiadas rutas");
            l.push(m);
        }
    }
    store(db, &l)
}

/// Cambia una si sigue ahí, y si no la han cambiado mientras tanto.
pub fn change(db: &Connection, id: &str, rev: Option<i64>, f: impl FnOnce(&mut Made)) -> Result<bool> {
    let mut l = all(db);
    let Some(m) = l.iter_mut().find(|m| m.id == id && rev.is_none_or(|r| r == m.rev)) else { return Ok(false) };
    f(m);
    store(db, &l)?;
    Ok(true)
}

/// La quita de la lista. Si se ha andado por ella se guarda, para que esos kilómetros y su logro sigan ahí.
pub fn remove(db: &Connection, id: &str) -> Result<()> {
    let walked: i64 = db.query_row("SELECT count(*) FROM activities WHERE route=?1", [id], |r| r.get(0))?;
    let mut l = all(db);
    if walked > 0 {
        l.iter_mut().filter(|m| m.id == id).for_each(|m| m.hidden = true);
    } else {
        l.retain(|m| m.id != id);
    }
    store(db, &l)
}

/// Las mías que se comparten, para la tarjeta.
pub fn for_card(db: &Connection) -> Vec<Value> {
    // Sin las alturas aún no: quien la recibe las usa tal cual.
    let mut left = MAX_ALL;
    all(db).iter().filter(|m| m.by.is_empty() && m.share && !m.hidden && !m.heights.is_empty()).rev().take(IN_CARD).filter_map(|m| {
        [8.0, 15.0, 30.0, 60.0].into_iter().map(|tol| {
            let legs: Vec<_> = m.legs.iter().map(|l| encode(&simplify(l, tol))).collect();
            let at: Vec<_> = m.legs.iter().map(|l| l[0]).chain(m.legs.last().map(|l| l[l.len() - 1])).collect();
            json!({ "id": m.id, "rev": m.rev, "name": m.name, "end": m.end, "stops": m.stops, "at": at, "legs": legs, "heights": m.heights, "places": m.places })
        }).find(|v| v.to_string().len() <= MAX_BYTES)
    }).take_while(|v| {
        let n = v.to_string().len();
        n <= left && { left -= n; true }
    }).collect()
}

/// Una ruta de otro que aún no tengo, o que ha cambiado.
#[derive(Debug, Clone, Serialize)]
pub struct Offer {
    pub by: String,
    pub icon: String,
    pub id: String,
    pub rev: i64,
    pub name: String,
    pub len: f64,
    pub stops: Vec<(String, f64)>,
    pub update: bool,
    #[serde(skip)]
    pub route: Made,
}

fn refused(db: &Connection) -> Vec<(String, i64)> {
    settings::text(db, "refused-routes").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn refuse(db: &Connection, id: &str, rev: i64) -> Result<()> {
    let mut l = refused(db);
    l.retain(|r| r.0 != id);
    l.push((id.into(), rev));
    let extra = l.len().saturating_sub(200);
    l.drain(..extra);
    settings::set_text(db, "refused-routes", &serde_json::to_string(&l)?)
}

/// Lo que ofrecen las tarjetas de los demás. `own`, mi identificador.
pub fn offers(db: &Connection, cards: &[Value], own: &str) -> Vec<Offer> {
    let (have, no) = (all(db), refused(db));
    let mut out: Vec<Offer> = Vec::new();
    for c in cards.iter().filter(|c| c["id"].as_str().is_some_and(|i| !i.eq_ignore_ascii_case(own))) {
        for m in list(&c["myRoutes"], IN_CARD).filter_map(|v| clean(v).ok()).filter(|m| !m.id.is_empty()) {
            let old = have.iter().find(|x| x.id == m.id);
            // La mía, o la que ya tengo así, no se ofrece; ni la que ya he dicho que no.
            if old.is_some_and(|o| o.by.is_empty() || (o.rev >= m.rev && !o.hidden)) || no.iter().any(|(i, r)| *i == m.id && *r >= m.rev) || out.iter().any(|o| o.id == m.id) {
                continue;
            }
            let by = Some(text(&c["name"], 40)).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Alguien".into());
            out.push(Offer { icon: emoji(c["icon"].as_str().unwrap_or("")).unwrap_or("🚶").into(), id: m.id.clone(), rev: m.rev, name: m.name.clone(), len: m.len(), stops: m.stops.clone(), update: old.is_some_and(|o| !o.hidden), route: Made { by: by.clone(), ..m }, by });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn sample() -> Value {
        json!({ "id": "c-ab12cd", "rev": 2, "name": "Vuelta", "end": "🏰", "stops": [["A", 0], ["B", 1.5], ["C", 4.0]],
            "legs": [encode(&[(36.9, -3.4), (36.905, -3.41), (36.91, -3.4)]), encode(&[(36.91, -3.4), (36.93, -3.39)])], "heights": [[0, 700], [4.0, 900]], "places": [["Ermita", 2.0], ["", 3], ["Lejos", 9]] })
    }

    #[test]
    fn polylines_like_google() {
        assert_eq!(encode(&[(38.5, -120.2), (40.7, -120.95), (43.252, -126.453)]), "_p~iF~ps|U_ulLnnqC_mqNvxq`@");
        assert_eq!(decode("_p~iF~ps|U_ulLnnqC_mqNvxq`@").unwrap(), [(38.5, -120.2), (40.7, -120.95), (43.252, -126.453)]);
        assert!(decode("_p~iF~ps|U_").is_none() && decode("\u{1}").is_none());
    }

    #[test]
    fn what_comes_from_others_is_checked() {
        let m = clean(&sample()).unwrap();
        assert_eq!((m.id.as_str(), m.rev, m.len(), m.places.len(), m.heights.len()), ("c-ab12cd", 2, 4.0, 1, 2));
        for (key, v) in [("stops", json!([["A", 0]])), ("stops", json!([["A", 0], ["B", 3], ["C", 2]])), ("legs", json!(["x"])), ("legs", json!([[[99, 0], [1, 1]], [[1, 1], [2, 2]]]))] {
            let mut bad = sample();
            bad[key] = v;
            assert!(clean(&bad).is_err(), "{key}");
        }
        let mut s = sample();
        s["id"] = json!("../x");
        s["heights"] = json!([[0, 700]]);
        let m = clean(&s).unwrap();
        assert!(m.id.is_empty() && m.heights.is_empty());
    }

    #[test]
    fn km_and_fewer_points() {
        let m = clean(&sample()).unwrap();
        let k = m.with_km();
        assert_eq!((k.len(), k[0].0, k[2].0, k[3].0), (4, 0.0, 1.5, 4.0));
        let line: Vec<_> = (0..100).map(|i| (36.9 + i as f64 * 1e-4, -3.4)).collect();
        assert_eq!(simplify(&line, 8.0).len(), 2);
    }

    #[test]
    fn offered_until_taken_or_refused() {
        let c = db::test_db();
        let cards = [json!({ "id": "aaaaaaaaaaaa", "name": "B", "icon": "🦄", "myRoutes": [sample()] }), json!({ "id": "0123456789ab", "myRoutes": [sample()] })];
        let get = || offers(&c, &cards, "0123456789AB");
        let o = get().remove(0);
        assert_eq!((get().len(), o.by.as_str(), o.update), (1, "B", false));
        refuse(&c, &o.id, 2).unwrap();
        assert!(get().is_empty());
        refuse(&c, &o.id, 1).unwrap();
        assert_eq!(get().len(), 1, "ha cambiado desde que se dijo que no");
        save(&c, Made { rev: 1, ..o.route.clone() }).unwrap();
        assert!(get()[0].update);
        save(&c, o.route.clone()).unwrap();
        assert!(get().is_empty() && for_card(&c).is_empty(), "la de otro no se reenvía");
        change(&c, &o.id, None, |m| (m.by, m.share, m.alias) = (String::new(), true, "La mía".into())).unwrap();
        let sent = for_card(&c);
        let r = all(&c)[0].route();
        assert_eq!((r.name.as_str(), r.wt.as_str(), sent[0]["name"].as_str()), ("La mía", "Vuelta", Some("Vuelta")), "mi nombre no sale de aquí");
        assert_eq!(clean(&sent[0]).unwrap().legs, o.route.legs);
        remove(&c, &o.id).unwrap();
        assert!(all(&c).is_empty());
    }
}
