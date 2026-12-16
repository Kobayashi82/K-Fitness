//! Rutas nuevas: busca los sitios y el camino a pie para el editor, y después prepara lo que necesita cada una (alturas,
//! pueblos, relieve y mapas) en segundo plano. Las cuentas están en `core/src/terrain.rs`.
//!
//! De dónde sale: sitios, Nominatim, y caminos, el servicio de FOSSGIS, © OpenStreetMap. Alturas y mapas, Instituto
//! Geográfico Nacional, CC BY 4.0. Fuera de España, alturas de Copernicus DEM GLO-90. Pueblos, GeoNames, CC BY 4.0.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read},
    sync::{Mutex, OnceLock},
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use kfitness_core::{
    db,
    made::{self, Made, Point},
    share,
    terrain::{self, Bounds, Patch},
};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tokio::{sync::Notify, task::JoinSet, time::Instant};

use crate::{App, Cmd, arg, err, maps, out};

const AGENT: &str = "rutas-a-pie/1.0";
const DEM: &str = "https://servicios.idee.es/wcs-inspire/mdt?service=WCS&request=GetCoverage&version=2.0.1&coverageId=Elevacion4258_25&format=image/tiff";
/// Lo que ocupa un sitio en las tres vistas, de media.
const KB_PER_PLACE: f64 = 45.0;
/// Tras un fallo, cuánto se espera para volver a probar.
const RETRY: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct Routes {
    wake: Notify,
    jobs: Mutex<BTreeMap<String, Job>>,
    /// Nominatim pide no más de una consulta por segundo.
    asked: tokio::sync::Mutex<Option<Instant>>,
}

/// Por dónde va la preparación de una ruta.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Job {
    step: &'static str,
    done: usize,
    total: usize,
    error: String,
}

fn http() -> &'static reqwest::Client {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    HTTP.get_or_init(|| reqwest::Client::builder().user_agent(AGENT).timeout(Duration::from_secs(90)).build().expect("cliente HTTP"))
}

/// Las órdenes llegan en un hilo aparte (`spawn_blocking`): ahí se puede esperar.
fn wait<T>(f: impl Future<Output = Result<T>>) -> Cmd<T> {
    tauri::async_runtime::block_on(f).map_err(err)
}

/// Las órdenes de las rutas propias; `None` si es otra.
pub fn run(app: &App, cmd: &str, v: &Value) -> Option<Cmd<Value>> {
    let answer = || match cmd {
        "route_find" => out(wait(find(app, &arg::<String>(v, "q")?))?),
        "route_name" => out(wait(name_at(app, arg(v, "at")?))?),
        "route_path" => out(wait(path(arg(v, "from")?, arg(v, "to")?))?),
        "route_size" => {
            let m = made::clean(&arg::<Value>(v, "route")?).map_err(err)?;
            out(json!({ "mb": (terrain::tiles(&m.legs.concat(), m.len()).len() as f64 * KB_PER_PLACE / 1000.0).ceil() }))
        }
        "route_get" => {
            let id: String = arg(v, "id")?;
            out(made::all(&app.db.lock().unwrap()).into_iter().find(|m| m.id == id).ok_or("esa ruta ya no está")?)
        }
        "route_save" => save(app, v),
        "route_accept" => accept(app, v),
        "route_refuse" => out(made::refuse(&app.db.lock().unwrap(), &arg::<String>(v, "id")?, arg(v, "rev")?).map_err(err)?),
        "route_delete" => {
            let id: String = arg(v, "id")?;
            made::remove(&app.db.lock().unwrap(), &id).map_err(err)?;
            // Los cuadros de los mapas se quedan: pueden servir a otra ruta.
            app.routes.jobs.lock().unwrap().remove(&id);
            app.together.changed();
            out(())
        }
        "route_set" => {
            let (id, share, maps): (String, Option<bool>, Option<bool>) = (arg(v, "id")?, arg(v, "share")?, arg(v, "maps")?);
            let set = |m: &mut Made| (m.share, m.maps) = (share.unwrap_or(m.share), maps.unwrap_or(m.maps));
            made::change(&app.db.lock().unwrap(), &id, None, set).map_err(err)?;
            app.routes.wake.notify_one();
            app.together.changed();
            out(())
        }
        _ => Err(String::new()),
    };
    cmd.starts_with("route_").then(answer)
}

fn store(app: &App, m: Made) -> Cmd<Value> {
    let id = m.id.clone();
    made::save(&app.db.lock().unwrap(), m).map_err(err)?;
    app.routes.jobs.lock().unwrap().remove(&id);
    app.routes.wake.notify_one();
    app.together.changed();
    out(id)
}

fn save(app: &App, v: &Value) -> Cmd<Value> {
    let mut m = made::clean(&arg::<Value>(v, "route")?).map_err(err)?;
    (m.share, m.maps) = (arg(v, "share")?, arg(v, "maps")?);
    m.legs = m.legs.iter().map(|l| made::simplify(l, 5.0)).collect();
    // Solo valen las que se sacan aquí del trazado.
    (m.heights, m.places) = (vec![], vec![]);
    let old = made::all(&app.db.lock().unwrap()).into_iter().find(|o| o.id == m.id);
    match old {
        Some(o) if !o.by.is_empty() => return Err("esa ruta la ha hecho otra persona".into()),
        Some(o) => {
            // Cambiar un nombre no obliga a sacarlo todo otra vez.
            if o.legs == m.legs && o.stops.iter().map(|s| s.1).eq(m.stops.iter().map(|s| s.1)) {
                (m.heights, m.places, m.relief, m.maps_done, m.spain) = (o.heights, o.places, o.relief, o.maps_done, o.spain);
            }
            m.rev = o.rev + 1;
        }
        None => {
            m.id = format!("c-{}", db::random_hex(&app.db.lock().unwrap(), 6).map_err(err)?);
            m.rev = 1;
        }
    }
    store(app, m)
}

pub fn offers(app: &App, user: i64) -> Vec<made::Offer> {
    let cards = app.together.view().cards;
    let db = app.db.lock().unwrap();
    made::offers(&db, &cards, &share::state(&db, user).member)
}

fn accept(app: &App, v: &Value) -> Cmd<Value> {
    let (user, id, maps): (i64, String, bool) = (arg(v, "userId")?, arg(v, "id")?, arg(v, "maps")?);
    let o = offers(app, user).into_iter().find(|o| o.id == id).ok_or("esa ruta ya no se comparte")?;
    store(app, Made { maps, ..o.route })
}

/// Las propias, con lo que les falta.
pub fn info(app: &App) -> Vec<Value> {
    let jobs = app.routes.jobs.lock().unwrap().clone();
    let job = |m: &Made| m.pending().then(|| jobs.get(&m.id).cloned().unwrap_or_default());
    made::all(&app.db.lock().unwrap())
        .iter()
        .filter(|m| !m.hidden)
        .map(|m| json!({ "id": m.id, "rev": m.rev, "by": m.by, "share": m.share, "maps": m.maps, "ready": m.maps_done, "spain": m.spain, "relief": m.relief, "job": job(m) }))
        .collect()
}

// ---- Para el editor ----

async fn nominatim(app: &App, what: &str, query: &[(&str, String)]) -> Result<Value> {
    let mut url = reqwest::Url::parse("https://nominatim.openstreetmap.org/")?.join(what)?;
    url.query_pairs_mut().extend_pairs([("format", "jsonv2"), ("accept-language", "es")]).extend_pairs(query);
    let mut last = app.routes.asked.lock().await;
    if let Some(t) = *last {
        tokio::time::sleep_until(t + Duration::from_millis(1100)).await;
    }
    *last = Some(Instant::now());
    let r = http().get(url).send().await.map_err(|_| anyhow!("no se pudo buscar: ¿hay internet?"))?;
    ensure!(r.status().is_success(), "el buscador no contesta ahora mismo ({})", r.status().as_u16());
    Ok(r.json().await?)
}

#[derive(Debug, Serialize)]
struct Place {
    name: String,
    detail: String,
    at: Point,
    /// El término de un municipio, no el pueblo.
    #[serde(skip)]
    area: bool,
}

fn place(x: &Value) -> Option<Place> {
    let name = x["name"].as_str().filter(|n| !n.is_empty())?;
    let detail: Vec<_> = x["display_name"].as_str()?.split(", ").skip(1).filter(|p| *p != name && !p.bytes().all(|c| c.is_ascii_digit())).collect();
    let detail = if detail.len() > 3 { [&detail[..1], &detail[detail.len() - 2..]].concat() } else { detail };
    Some(Place { name: name.into(), detail: detail.join(", "), at: (x["lat"].as_str()?.parse().ok()?, x["lon"].as_str()?.parse().ok()?), area: x["category"] == "boundary" })
}

async fn find(app: &App, q: &str) -> Result<Vec<Place>> {
    let q: String = q.trim().chars().take(100).collect();
    ensure!(!q.is_empty(), "escribe un sitio");
    let found = nominatim(app, "search", &[("limit", "10".into()), ("q", q)]).await?;
    // Un municipio sale dos veces, como término y como pueblo: vale el pueblo, que es adonde se va.
    let mut out: Vec<Place> = Vec::new();
    for p in found.as_array().into_iter().flatten().filter_map(place) {
        match out.iter_mut().find(|o| o.name == p.name && made::meters(o.at, p.at) < 15_000.0) {
            Some(o) if o.area && !p.area => *o = p,
            Some(_) => {}
            None => out.push(p),
        }
    }
    Ok(out)
}

/// Cómo se llama un punto del mapa.
async fn name_at(app: &App, (la, lo): Point) -> Result<String> {
    let v = nominatim(app, "reverse", &[("zoom", "16".into()), ("lat", format!("{la:.5}")), ("lon", format!("{lo:.5}"))]).await?;
    let a = &v["address"];
    let town = ["village", "town", "city", "hamlet", "suburb", "neighbourhood", "locality", "peak"].iter().find_map(|k| a[*k].as_str());
    Ok(town.or(v["name"].as_str().filter(|n| !n.is_empty())).or(a["road"].as_str()).unwrap_or("Parada").chars().take(60).collect())
}

#[derive(Debug, Serialize)]
struct Path {
    km: f64,
    line: Vec<Point>,
    /// No hay camino conocido: en línea recta.
    straight: bool,
}

/// El camino a pie entre dos puntos. Donde solo los une una carretera grande, el de bici es más corto.
async fn path(from: Point, to: Point) -> Result<Path> {
    let crow = made::meters(from, to) / 1000.0;
    ensure!(crow < 200.0, "está demasiado lejos: pon alguna parada en medio");
    let mut best: Option<Path> = None;
    for (server, profile) in [("routed-foot", "foot"), ("routed-bike", "driving")] {
        let url = format!("https://routing.openstreetmap.de/{server}/route/v1/{profile}/{:.5},{:.5};{:.5},{:.5}?overview=full&geometries=polyline", from.1, from.0, to.1, to.0);
        let r = http().get(url).send().await.map_err(|_| anyhow!("no se pudo buscar el camino: ¿hay internet?"))?;
        let Ok(v) = r.json::<Value>().await else { continue };
        let r = &v["routes"][0];
        let Some(line) = r["geometry"].as_str().and_then(made::decode).filter(|l| l.len() >= 2) else { continue };
        let km = r["distance"].as_f64().unwrap_or(f64::MAX) / 1000.0;
        if best.as_ref().is_none_or(|b| km < b.km) {
            best = Some(Path { km, line, straight: false });
        }
        if km < 2.2 * crow + 0.3 {
            break;
        }
    }
    Ok(best.unwrap_or(Path { km: crow * 1.25, line: vec![from, to], straight: true }))
}

/// Un cuadro suelto, para el mapa del editor.
pub async fn live(view: &str, t: maps::Tile) -> Option<Vec<u8>> {
    let r = http().get(maps::source(view, t)).timeout(Duration::from_secs(15)).send().await.ok()?;
    if r.status() == 200 { r.bytes().await.ok().map(|b| b.to_vec()) } else { None }
}

// ---- En segundo plano ----

/// Prepara lo que falte, al arrancar y cada vez que haya una nueva.
pub async fn prepare(handle: AppHandle) {
    let app = handle.state::<App>();
    loop {
        let failed: Vec<String> = app.routes.jobs.lock().unwrap().iter().filter(|(_, j)| !j.error.is_empty()).map(|(id, _)| id.clone()).collect();
        let next = made::all(&app.db.lock().unwrap()).into_iter().find(|m| m.pending() && !failed.contains(&m.id));
        if let Some(m) = next {
            if let Err(e) = one(&app, &m).await {
                eprintln!("ruta {}: {e:#}", m.id);
                app.routes.jobs.lock().unwrap().entry(m.id.clone()).or_default().error = format!("{e:#}");
            }
            continue;
        }
        tokio::select! {
            _ = app.routes.wake.notified() => {}
            _ = tokio::time::sleep(RETRY), if !failed.is_empty() => {}
        }
        app.routes.jobs.lock().unwrap().retain(|_, j| j.error.is_empty());
    }
}

fn step(app: &App, id: &str, step: &'static str, done: usize, total: usize) {
    app.routes.jobs.lock().unwrap().insert(id.into(), Job { step, done, total, error: String::new() });
}

/// Un paso de una ruta, y vuelve: así siempre se sigue con lo último que se haya guardado.
async fn one(app: &App, m: &Made) -> Result<()> {
    let set = |f: &dyn Fn(&mut Made)| made::change(&app.db.lock().unwrap(), &m.id, Some(m.rev), f);
    if m.heights.is_empty() {
        let (heights, spain) = heights(app, m).await?;
        step(app, &m.id, "Buscando los pueblos", 0, 0);
        // Sin pueblos la ruta vale igual.
        let places = if m.places.is_empty() { towns(app, m, spain).await.inspect_err(|e| eprintln!("pueblos de {}: {e:#}", m.id)).unwrap_or_default() } else { m.places.clone() };
        set(&|m| (m.heights, m.places, m.spain) = (heights.clone(), places.clone(), Some(spain)))?;
        app.together.changed();
    } else if m.relief.is_none() {
        let b = terrain::frame(&m.legs.concat());
        let (ign, other) = around(app, &m.id, b).await?;
        let picture = tokio::task::spawn_blocking(move || {
            let (w, h, px) = terrain::picture(b);
            let grid = terrain::grid(b, w, h, |p| terrain::height(&ign, &other, p));
            let mut jpeg = Vec::new();
            jpeg_encoder::Encoder::new(&mut jpeg, 72).encode(&terrain::shade(&grid, w, px), w as u16, h as u16, jpeg_encoder::ColorType::Luma)?;
            anyhow::Ok(jpeg)
        });
        maps::keep_relief(&m.id, &picture.await??)?;
        set(&|m| m.relief = Some(b))?;
    } else if let Some(spain) = m.spain {
        if spain {
            tiles(app, m).await?;
        }
        set(&|m| m.maps_done = true)?;
    } else {
        // Vino de otro con sus alturas: falta saber si hay mapas.
        let line = m.with_km();
        let some: Vec<Point> = line.iter().step_by((line.len() / 4).max(1)).map(|p| p.1).collect();
        let mut inside = 0;
        for p in &some {
            let here = dem([p.0 - 0.004, p.1 - 0.004, p.0 + 0.004, p.1 + 0.004], None).await?;
            inside += usize::from(here.is_some_and(|q| q.height(*p) > 0.3));
        }
        set(&|m| m.spain = Some(inside * 2 >= some.len()))?;
    }
    app.routes.jobs.lock().unwrap().remove(&m.id);
    Ok(())
}

/// Con algún intento más: van lentos y a veces cortan.
async fn get(url: &str) -> Result<(u16, Vec<u8>)> {
    let mut last = anyhow!("sin respuesta");
    for n in 0..4 {
        if n > 0 {
            tokio::time::sleep(Duration::from_secs(3 * n)).await;
        }
        match http().get(url).send().await {
            Ok(r) if [502, 503, 504].contains(&r.status().as_u16()) => last = anyhow!("error {}", r.status().as_u16()),
            Ok(r) => {
                let code = r.status().as_u16();
                match r.bytes().await {
                    Ok(b) => return Ok((code, b.to_vec())),
                    Err(e) => last = e.into(),
                }
            }
            Err(e) => last = e.into(),
        }
    }
    Err(last)
}

/// Un trozo del modelo del terreno del IGN; `None` donde no tiene nada.
async fn dem(b: Bounds, size: Option<usize>) -> Result<Option<Patch>> {
    let scale = size.map_or(String::new(), |n| format!("&SCALESIZE=Long({n}),Lat({n})"));
    let url = format!("{DEM}&subset=Lat({:.6},{:.6})&subset=Long({:.6},{:.6}){scale}", b[0], b[2], b[1], b[3]);
    let (code, data) = get(&url).await.context("las alturas del IGN no contestan")?;
    match code {
        200 if data.starts_with(b"II") || data.starts_with(b"MM") => Ok(Some(tiff(&data, b)?)),
        // Fuera de lo que cubre contesta con un mensaje suyo.
        200 | 400 | 404 => Ok(None),
        c => bail!("las alturas del IGN han contestado con un error ({c})"),
    }
}

fn tiff(data: &[u8], at: Bounds) -> Result<Patch> {
    use tiff::decoder::{Decoder, DecodingResult as R};
    let mut d = Decoder::new(Cursor::new(data))?;
    let (w, h) = d.dimensions()?;
    ensure!((1..=4000).contains(&w) && (1..=4000).contains(&h), "un trozo de terreno raro");
    let data: Vec<f32> = match d.read_image()? {
        R::I16(v) => v.into_iter().map(f32::from).collect(),
        R::U16(v) => v.into_iter().map(f32::from).collect(),
        R::I32(v) => v.into_iter().map(|x| x as f32).collect(),
        R::F32(v) => v,
        R::F64(v) => v.into_iter().map(|x| x as f32).collect(),
        _ => bail!("un formato de alturas que no conozco"),
    };
    ensure!(data.len() == (w * h) as usize, "un trozo de terreno incompleto");
    // Sin dato viene un número imposible.
    let data = data.into_iter().map(|x| if (-500.0..9000.0).contains(&x) { x } else { 0.0 }).collect();
    Ok(Patch { at, w: w as usize, h: h as usize, data })
}

/// El segundo modelo, por casillas de un grado, para estos sitios que el IGN no tiene.
async fn copernicus(empty: &[Point]) -> Result<Vec<Patch>> {
    let cells: BTreeSet<_> = empty.iter().map(|p| (p.0.floor() as i32, p.1.floor() as i32)).collect();
    let mut out = Vec::new();
    // Con una ruta enorme, no merece la pena bajar tanto por el fondo.
    for (la, lo) in cells.into_iter().take(12) {
        let name = format!("Copernicus_DSM_COG_30_{}{:02}_00_{}{:03}_00_DEM", if la < 0 { 'S' } else { 'N' }, la.abs(), if lo < 0 { 'W' } else { 'E' }, lo.abs());
        let (code, data) = get(&format!("https://copernicus-dem-90m.s3.amazonaws.com/{name}/{name}.tif")).await.context("las alturas de Copernicus no contestan")?;
        // Donde solo hay mar, no hay casilla.
        if code == 200 {
            let at = [f64::from(la), f64::from(lo), f64::from(la + 1), f64::from(lo + 1)];
            out.push(tokio::task::spawn_blocking(move || tiff(&data, at)).await??);
        }
    }
    Ok(out)
}

/// La altura a lo largo de la ruta, y si está en España.
async fn heights(app: &App, m: &Made) -> Result<(Vec<(f64, f64)>, bool)> {
    let points = terrain::samples(&m.with_km());
    let parts = terrain::along(&points);
    let mut ign = Vec::new();
    for (i, b) in parts.iter().enumerate() {
        step(app, &m.id, "Midiendo las alturas", i, parts.len());
        ign.extend(dem(*b, None).await?);
    }
    let empty: Vec<Point> = points.iter().filter(|(_, p)| terrain::height(&ign, &[], *p) <= 0.3).map(|p| p.1).collect();
    let other = if empty.len() * 50 > points.len() { copernicus(&empty).await? } else { vec![] };
    let h: Vec<_> = points.iter().map(|(k, p)| (*k, terrain::height(&ign, &other, *p))).collect();
    Ok((terrain::profile(&h), empty.len() * 2 < points.len()))
}

/// El terreno de todo lo que se ve en el mapa.
async fn around(app: &App, id: &str, b: Bounds) -> Result<(Vec<Patch>, Vec<Patch>)> {
    const SIDE: f64 = 500.0;
    let k = ((b[0] + b[2]) / 2.0).to_radians().cos();
    let native: f64 = 25.0 / 111_200.0;
    // El servicio reduce quitando filas, sin suavizar: si hace falta menos detalle, se pide al doble y se promedia.
    let fine = (b[3] - b[1]) * k / 2400.0;
    let whole = fine * 111_200.0 < 20.0;
    let cell = if whole { native } else { native.max(fine / 2.0) };
    let (rows, cols) = (((b[2] - b[0]) / cell / SIDE).ceil() as usize, ((b[3] - b[1]) * k / cell / SIDE).ceil() as usize);
    let (dy, dx) = ((b[2] - b[0]) / rows as f64, (b[3] - b[1]) / cols as f64);
    // Se pisan un poco, para que no se note la junta.
    let edge = cell * 4.0;
    let mut ign = Vec::new();
    for n in 0..rows * cols {
        step(app, id, "Dibujando el relieve", n, rows * cols);
        let (s, o) = (b[0] + dy * (n / cols) as f64, b[1] + dx * (n % cols) as f64);
        ign.extend(dem([s - edge, o - edge / k, s + dy + edge, o + dx + edge / k], (!whole).then_some(SIDE as usize + 8)).await?);
    }
    // Huecos: el mar, u otro país.
    let (w, h) = (60, 40);
    let at = |i: usize| (b[0] + (b[2] - b[0]) * ((i / w) as f64 + 0.5) / h as f64, b[1] + (b[3] - b[1]) * ((i % w) as f64 + 0.5) / w as f64);
    let empty: Vec<Point> = (0..w * h).map(at).filter(|p| terrain::height(&ign, &[], *p) <= 0.3).collect();
    let other = if empty.len() > w * h / 100 { copernicus(&empty).await? } else { vec![] };
    Ok((ign, other))
}

/// Los pueblos por los que pasa, con los nombres de GeoNames de su país.
async fn towns(app: &App, m: &Made, spain: bool) -> Result<Vec<(String, f64)>> {
    let land = if spain {
        "ES".to_string()
    } else {
        let p = m.legs[0][0];
        let v = nominatim(app, "reverse", &[("zoom", "5".into()), ("lat", format!("{:.4}", p.0)), ("lon", format!("{:.4}", p.1))]).await?;
        v["address"]["country_code"].as_str().context("no se sabe en qué país está")?.to_uppercase()
    };
    ensure!(land.len() == 2 && land.bytes().all(|b| b.is_ascii_uppercase()), "un país raro");
    let file = app.dir.join("lugares").join(format!("{land}.zip"));
    if !file.exists() {
        const MAX: usize = 30_000_000;
        let mut r = http().get(format!("https://download.geonames.org/export/dump/{land}.zip")).send().await?.error_for_status()?;
        ensure!(r.content_length().is_none_or(|n| n < MAX as u64), "ese país ocupa demasiado");
        let mut data = Vec::new();
        while let Some(c) = r.chunk().await? {
            data.extend_from_slice(&c);
            ensure!(data.len() < MAX, "ese país ocupa demasiado");
        }
        std::fs::create_dir_all(app.dir.join("lugares"))?;
        std::fs::write(&file, data)?;
    }
    let (line, stops) = (m.with_km(), m.stops.clone());
    tokio::task::spawn_blocking(move || {
        let mut z = zip::ZipArchive::new(std::fs::File::open(&file)?)?;
        let mut text = String::new();
        z.by_name(&format!("{land}.txt"))?.take(300_000_000).read_to_string(&mut text)?;
        Ok(terrain::places(&text, &line, &stops))
    })
    .await?
}

/// Baja los cuadros que falten de las tres vistas, de tres en tres.
async fn tiles(app: &App, m: &Made) -> Result<()> {
    let all = terrain::tiles(&m.legs.concat(), m.len());
    let total = all.len() * maps::VIEWS.len();
    let mut done = 0;
    for view in maps::VIEWS {
        let have = tokio::task::spawn_blocking(move || maps::have(view)).await??;
        let want: Vec<_> = all.iter().filter(|t| !have.contains(t)).copied().collect();
        done += all.len() - want.len();
        let mut bad = 0;
        for part in want.chunks(60) {
            step(app, &m.id, "Bajando los mapas", done, total);
            // Si se ha quitado o cambiado mientras tanto, se deja.
            if !made::all(&app.db.lock().unwrap()).iter().any(|x| x.id == m.id && x.rev == m.rev && x.maps && !x.hidden) {
                return Ok(());
            }
            let (mut set, mut got, mut left) = (JoinSet::new(), Vec::new(), part.iter().copied());
            loop {
                while set.len() < 3
                    && let Some(t) = left.next()
                {
                    set.spawn(async move { (t, get(&maps::source(view, t)).await) });
                }
                let Some(r) = set.join_next().await else { break };
                match r? {
                    (_, Ok((403 | 429, _))) => bail!("el IGN pide parar un rato; se seguirá luego"),
                    (t, Ok((200, d))) if d.starts_with(b"\xff\xd8") && d.ends_with(b"\xff\xd9") => got.push((t, d)),
                    // Alguno suelto que falte no estropea nada: queda el de menos detalle.
                    _ => bad += 1,
                }
            }
            ensure!(bad < 60, "los mapas del IGN fallan mucho; se seguirá luego");
            done += part.len();
            tokio::task::spawn_blocking(move || maps::keep(view, &got)).await??;
        }
    }
    Ok(())
}
