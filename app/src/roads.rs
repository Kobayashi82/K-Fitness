//! Caminos de dos: busca dónde vive cada uno y el camino a pie entre las dos casas, y lleva la cuenta (las cuentas están en
//! `core/src/roads.rs`). Sitios: Nominatim; caminos: el servicio de FOSSGIS, © OpenStreetMap.

use std::time::Duration;

use anyhow::Result;
use kfitness_core::{
    roads::{self, Home, Road, Said},
    share::{self, Friend, Share, State},
    walk,
};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::App;

/// Aunque no cambie nada, se repasa de vez en cuando (alguien puede haber andado).
const EVERY: Duration = Duration::from_secs(5 * 60);
/// Más lejos que esto, el servicio de caminos no contesta: en línea recta.
const TOO_FAR: f64 = 2500.0;
/// Puntos de un camino para dibujarlo.
const POINTS: usize = 300;

/// Dónde vive alguien, o por qué no se sabe.
#[derive(Debug, Clone, PartialEq)]
pub enum Where {
    At(Home),
    /// No ha dicho nada, pero es la otra punta del camino de Londres a Lanjarón.
    London,
    /// No ha dicho dónde vive.
    Unknown,
    /// Manda un nombre que aún no se ha buscado.
    Looking(String),
    /// Manda un nombre que no se encuentra.
    NotFound(String),
    /// Manda un nombre que hay en varios sitios lejos unos de otros.
    Doubt(String, Vec<Home>),
    /// Manda algo sin sentido.
    Bad(String),
}

/// Lo km que llevo andados en total: de aquí sale lo mío en cada camino.
fn my_total(all: &[kfitness_core::activity::Activity]) -> f64 {
    all.iter().filter(|a| walk::is_walk(a)).map(|a| a.meters.unwrap_or(0.0) / 1000.0).sum()
}

/// Dónde vive alguien, según lo elegido aquí, su tarjeta y lo buscado.
pub fn where_is(f: &Friend, card: Option<&Value>, state: &State, family: bool) -> Where {
    if let Some(h) = state.fix.get(&f.id) {
        return Where::At(h.clone());
    }
    match roads::said(card.map_or(&Value::Null, |c| &c["home"])) {
        Said::At(h) => Where::At(h),
        Said::Name(n) => match state.found.get(&n.to_lowercase()) {
            None => Where::Looking(n),
            Some(found) if found.is_empty() => Where::NotFound(n),
            Some(found) => match roads::clear(found) {
                Some(h) => Where::At(Home { name: n, detail: String::new(), ..h.clone() }),
                None => Where::Doubt(n, found.clone()),
            },
        },
        Said::Bad(n) => Where::Bad(n),
        Said::Nothing if family && !f.from_lanjaron => Where::London,
        Said::Nothing => Where::Unknown,
    }
}

/// El camino a pie entre dos casas; si no lo hay (o es demasiado largo para el servicio), en línea recta.
async fn path(from: &Home, to: &Home) -> (f64, Vec<(f64, f64)>, bool) {
    let crow = roads::km(from.at(), to.at());
    if crow < TOO_FAR {
        let url = format!("https://routing.openstreetmap.de/routed-foot/route/v1/foot/{:.4},{:.4};{:.4},{:.4}?overview=simplified&geometries=polyline", from.lon, from.lat, to.lon, to.lat);
        if let Ok(r) = crate::newroute::http().get(url).timeout(Duration::from_secs(120)).send().await
            && let Ok(v) = r.json::<Value>().await
            && let Some(line) = v["routes"][0]["geometry"].as_str().and_then(kfitness_core::made::decode).filter(|l| l.len() >= 2)
            && let Some(m) = v["routes"][0]["distance"].as_f64()
        {
            let step = line.len().div_ceil(POINTS).max(1);
            let mut few: Vec<_> = line.iter().step_by(step).copied().collect();
            if few.last() != line.last() {
                few.push(*line.last().unwrap());
            }
            return ((m / 100.0).round() / 10.0, few, false);
        }
    }
    ((crow * 10.0).round() / 10.0, roads::straight(from.at(), to.at()), true)
}

/// El listado de ciudades de más de 15.000 habitantes de GeoNames (CC BY 4.0), unos 3 MB: se baja una vez.
async fn cities(app: &App) -> Result<String> {
    let file = app.dir.join("lugares").join("cities15000.zip");
    if !file.exists() {
        const MAX: usize = 20_000_000;
        let mut r = crate::newroute::http().get("https://download.geonames.org/export/dump/cities15000.zip").send().await?.error_for_status()?;
        let mut data = Vec::new();
        while let Some(c) = r.chunk().await? {
            data.extend_from_slice(&c);
            anyhow::ensure!(data.len() < MAX, "el listado de ciudades ocupa demasiado");
        }
        std::fs::create_dir_all(app.dir.join("lugares"))?;
        std::fs::write(&file, data)?;
    }
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let mut z = zip::ZipArchive::new(std::fs::File::open(&file)?)?;
        let mut text = String::new();
        z.by_name("cities15000.txt")?.take(200_000_000).read_to_string(&mut text)?;
        Ok(text)
    })
    .await?
}

/// Repasa los caminos: busca lo que falte, traza los nuevos o los que han cambiado, y apunta lo andado.
async fn update(app: &App) -> Result<()> {
    let (user, share, state, total, fam) = {
        let db = app.db.lock().unwrap();
        let Some(user) = crate::active_user(&db)? else { return Ok(()) };
        let (share, state) = (share::load(&db, user.id), share::state(&db, user.id));
        let all = walk::all(&db, user.id)?;
        let fam = share::mine(&all, user.height_cm, &state, kfitness_core::walk::today()).fam_km;
        (user.id, share, state, my_total(&all), fam)
    };
    let view = app.together.view();
    let family: Vec<String> = state.family_group(&share.groups).map(|g| app.together.group(&g.id).friends.iter().map(|f| f.id.clone()).collect()).unwrap_or_default();
    // Los nombres que hay que buscar, uno a uno (Nominatim pide calma).
    let mut found = Vec::new();
    for f in &view.friends {
        let card = view.cards.iter().find(|c| c["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(&f.id)));
        if let Where::Looking(n) = where_is(f, card, &state, family.contains(&f.id)) {
            let list = crate::newroute::find(app, &n).await.map(|l| l.into_iter().map(|p| Home { name: p.name, lat: p.at.0, lon: p.at.1, detail: p.detail }).collect::<Vec<_>>());
            if let Ok(list) = list {
                found.push((n.to_lowercase(), list));
            }
        }
    }
    let mut state = state;
    state.found.extend(found.iter().cloned());
    // Los caminos nuevos o que han cambiado de casa.
    let mut traced = Vec::new();
    if share.home.valid() {
        for f in &view.friends {
            let card = view.cards.iter().find(|c| c["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(&f.id)));
            let to = match where_is(f, card, &state, family.contains(&f.id)) {
                Where::At(h) => h,
                Where::London => roads::london(),
                _ => continue,
            };
            if share.home.same(&to) || roads::km(share.home.at(), to.at()) < 3.0 {
                continue;
            }
            let old = state.roads.get(&f.id);
            if old.is_some_and(|r| r.from.same(&share.home) && r.to.same(&to)) {
                continue;
            }
            // El camino de Londres a Lanjarón de antes sigue con lo que llevabais (lo mío, desde que empezó).
            // Desde cerca de Lanjarón, con su largo de siempre; desde otro sitio, con el camino de verdad.
            let legacy = old.is_none() && family.contains(&f.id) && !f.from_lanjaron && to.same(&roads::london());
            let road = if legacy {
                let (km, line, straight) = if roads::km(share.home.at(), roads::lanjaron().at()) < 50.0 {
                    (roads::LONDON_KM, roads::london_line(), false)
                } else {
                    path(&share.home, &to).await
                };
                let near = roads::km(share.home.at(), roads::lanjaron().at()) < 50.0;
                let mut r = Road::new(share.home.clone(), to, km, line, straight, total - fam, 0.0);
                if near {
                    r.stops = roads::london_stops();
                }
                if let Some((day, from_london)) = &state.met {
                    (r.met, r.met_mine, r.met_theirs) = (Some(day.clone()), roads::LONDON_KM - from_london, *from_london);
                }
                r
            } else {
                let (km, line, straight) = path(&share.home, &to).await;
                match old {
                    Some(r) => {
                        let mut r = r.clone();
                        r.reshape(share.home.clone(), to, km, line, straight);
                        r
                    }
                    None => Road::new(share.home.clone(), to, km, line, straight, total, f.fam_km),
                }
            };
            traced.push((f.id.clone(), road));
        }
        // Las ciudades de los caminos que aún no las tienen (los nuevos y los de antes de que las hubiera).
        let new: Vec<String> = traced.iter().map(|(id, _)| id.clone()).collect();
        let london = |r: &Road| r.km == roads::LONDON_KM && r.to.same(&roads::london());
        let old: Vec<(String, Road)> = state.roads.iter().filter(|(id, r)| !new.contains(id) && (r.stops.is_empty() || (london(r) && r.stops != roads::london_stops()))).map(|(id, r)| (id.clone(), r.clone())).collect();
        traced.extend(old);
        // El de Londres a Lanjarón, con sus ciudades de siempre.
        for (_, r) in traced.iter_mut().filter(|(_, r)| london(r)) {
            r.stops = roads::london_stops();
        }
        if traced.iter().any(|(_, r)| r.stops.is_empty() && !r.line.is_empty()) {
            match cities(app).await {
                Ok(text) => {
                    for (_, r) in traced.iter_mut().filter(|(_, r)| r.stops.is_empty() && !r.line.is_empty()) {
                        r.stops = roads::big_cities(&text, r);
                        if r.stops.is_empty() {
                            // En el mar, o sin ninguna grande cerca: que no se busque cada vez.
                            r.stops.push((String::new(), -1.0));
                        }
                    }
                }
                Err(e) => eprintln!("caminos, ciudades: {e:#}"),
            }
        }
    }
    // Se guarda sobre lo último (mientras se buscaba, puede haber cambiado algo).
    let db = app.db.lock().unwrap();
    let mut now = share::state(&db, user);
    now.found.extend(found);
    now.roads.extend(traced);
    let today = kfitness_core::walk::today().to_string();
    for f in &view.friends {
        if let Some(r) = now.roads.get_mut(&f.id) {
            // Si su `id` es menor, el largo lo pone él (mensaje 59 de Weight Tracker): nos quedamos con nuestro dibujo.
            let card = view.cards.iter().find(|c| c["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(&f.id)));
            let theirs = card.and_then(|c| c["pairs"].as_array()).and_then(|l| l.iter().find(|p| p["with"].as_str().is_some_and(|w| w.eq_ignore_ascii_case(&now.member))))
                .and_then(|p| p["km"].as_f64()).filter(|k| k.is_finite() && *k > 1.0 && *k < 40_000.0);
            if let Some(km) = theirs.filter(|_| f.id.as_str() < now.member.as_str())
                && (km - r.km).abs() > 0.5
            {
                r.km = (km * 10.0).round() / 10.0;
            }
            r.step(total, f.fam_km, &today);
        }
    }
    now.record_roads(kfitness_core::walk::today());
    share::save_state(&db, user, &now)
}

pub async fn run(app: AppHandle) {
    let st = app.state::<App>();
    let (mut mine, mut theirs) = (st.together.watch(), st.together.arrivals());
    loop {
        if let Err(e) = update(&st).await {
            eprintln!("caminos: {e:#}");
        }
        tokio::select! { _ = tokio::time::sleep(EVERY) => {}, _ = mine.changed() => {}, _ = theirs.changed() => {} }
        // Que se junten los cambios seguidos (cada tarjeta que llega es uno).
        tokio::time::sleep(Duration::from_secs(5)).await;
        mine.borrow_and_update();
        theirs.borrow_and_update();
    }
}

/// Mis caminos con la gente que veo, para enseñarlos: cada uno con cómo va, o por qué aún no hay.
pub fn view(share: &Share, state: &State, friends: &[Friend], cards: &[Value], family: &[String], total: f64) -> Value {
    let list: Vec<Value> = friends.iter().map(|f| {
        let card = cards.iter().find(|c| c["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(&f.id)));
        let w = where_is(f, card, state, family.contains(&f.id));
        let (status, said, options) = match &w {
            _ if !share.home.valid() => ("sinMiCasa", String::new(), vec![]),
            Where::At(h) if roads::km(share.home.at(), h.at()) < 3.0 => ("mismoSitio", h.name.clone(), vec![]),
            Where::At(_) | Where::London => ("ok", String::new(), vec![]),
            Where::Unknown => ("sinCasa", String::new(), vec![]),
            Where::Looking(n) => ("buscando", n.clone(), vec![]),
            Where::NotFound(n) => ("noEncontrado", n.clone(), vec![]),
            Where::Doubt(n, l) => ("duda", n.clone(), l.clone()),
            Where::Bad(n) => ("malo", n.clone(), vec![]),
        };
        let road = state.roads.get(&f.id).filter(|_| status == "ok").map(|r| json!({
            "from": r.from.name, "to": r.to.name, "km": r.km, "straight": r.straight, "line": r.line,
            "met": r.met, "back": r.back, "legs": r.legs(), "progress": r.progress(total),
            "stops": r.stops.iter().filter(|(n, k)| !n.is_empty() && *k > 0.0 && *k < r.km).collect::<Vec<_>>(),
            "assumed": matches!(w, Where::London),
        }));
        json!({ "id": f.id, "status": if status == "ok" && road.is_none() { "trazando" } else { status }, "said": said, "options": options, "fixed": state.fix.contains_key(&f.id), "road": road })
    }).collect();
    json!({ "home": share.home, "list": list })
}

/// Mis km en total, para `view`.
pub fn total(db: &rusqlite::Connection, user: i64) -> f64 {
    walk::all(db, user).map(|a| my_total(&a)).unwrap_or(0.0)
}
