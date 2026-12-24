//! Rutas nuevas: busca los sitios y el camino a pie para el editor, y después prepara lo que necesita cada una (alturas,
//! pueblos, relieve y mapas) en segundo plano. Las cuentas están en `core/src/terrain.rs`.
//!
//! De dónde sale: sitios, Nominatim, y caminos, el servicio de FOSSGIS, © OpenStreetMap. Alturas y mapas, Instituto
//! Geográfico Nacional, CC BY 4.0. Fuera de España, alturas de Copernicus DEM; mapas, OpenFreeMap © OpenMapTiles, datos de
//! OpenStreetMap, y satélite EOxCloudless. Pueblos, GeoNames, CC BY 4.0.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read, Seek, SeekFrom},
    sync::{Arc, OnceLock},
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use kfitness_core::{
    db,
    made::{self, Made, Point},
    share,
    terrain::{self, Bounds, Patch},
    vector,
};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tokio::{
    sync::{Notify, OnceCell, Semaphore},
    task::JoinSet,
    time::Instant,
};

use crate::{App, Cmd, arg, err, ground, maps, out};

const AGENT: &str = "rutas-a-pie/1.0";
const DEM: &str = "https://servicios.idee.es/wcs-inspire/mdt?service=WCS&request=GetCoverage&version=2.0.1&format=image/tiff";
/// Lo que ocupa un sitio en las tres vistas, de media.
const KB_PER_PLACE: f64 = 45.0;
/// Y fuera de España, entre los datos y el satélite.
const KB_ABROAD: f64 = 35.0;
/// Tras un fallo, cuánto se espera para volver a probar.
const RETRY: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct Routes {
    wake: Notify,
    jobs: Mutex<BTreeMap<String, Job>>,
    /// De las alturas para el 3D (`ground.rs`), cuánto hay de cada ruta: lo que está y lo que hace falta.
    pub ground: Mutex<BTreeMap<String, (usize, usize)>>,
    /// Cuadros de satélite de muy lejos que el servidor no tiene.
    pub nothing: Mutex<BTreeSet<maps::Tile>>,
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

pub(crate) fn http() -> &'static reqwest::Client {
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
            let line = m.legs.concat();
            // Sin saberlo, como si fuera aquí.
            let spain = wait(in_spain(&[line[line.len() / 2]])).unwrap_or(true);
            let n = terrain::tiles(&line, m.len()).into_iter().filter(|t| spain || t.0 <= vector::DEEPEST).count() as f64;
            out(json!({ "mb": (n * if spain { KB_PER_PLACE } else { KB_ABROAD } / 1000.0).ceil() }))
        }
        "route_get" => {
            let id: String = arg(v, "id")?;
            out(made::all(&app.db.lock()).into_iter().find(|m| m.id == id).ok_or("esa ruta ya no está")?)
        }
        "route_save" => save(app, v),
        "route_accept" => accept(app, v),
        "route_refuse" => out(made::refuse(&app.db.lock(), &arg::<String>(v, "id")?, arg(v, "rev")?).map_err(err)?),
        "route_delete" => {
            let id: String = arg(v, "id")?;
            made::remove(&app.db.lock(), &id).map_err(err)?;
            // Los cuadros de los mapas se quedan: pueden servir a otra ruta.
            app.routes.jobs.lock().remove(&id);
            app.together.changed();
            out(())
        }
        "route_set" => {
            let (id, share, maps): (String, Option<bool>, Option<bool>) = (arg(v, "id")?, arg(v, "share")?, arg(v, "maps")?);
            let set = |m: &mut Made| (m.share, m.maps) = (share.unwrap_or(m.share), maps.unwrap_or(m.maps));
            made::change(&app.db.lock(), &id, None, set).map_err(err)?;
            app.routes.wake.notify_one();
            app.together.changed();
            out(())
        }
        "route_alias" => {
            let (id, name): (String, String) = (arg(v, "id")?, arg(v, "name")?);
            let name: String = name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
            // Con el suyo de siempre, ninguno.
            out(made::change(&app.db.lock(), &id, None, |m| m.alias = if name == m.name { String::new() } else { name }).map_err(err)?)
        }
        _ => Err(String::new()),
    };
    cmd.starts_with("route_").then(answer)
}

fn store(app: &App, m: Made) -> Cmd<Value> {
    let id = m.id.clone();
    made::save(&app.db.lock(), m).map_err(err)?;
    app.routes.jobs.lock().remove(&id);
    app.routes.wake.notify_one();
    app.voices.notify_one();
    app.together.changed();
    out(id)
}

fn save(app: &App, v: &Value) -> Cmd<Value> {
    let mut m = made::clean(&arg::<Value>(v, "route")?).map_err(err)?;
    (m.share, m.maps) = (arg(v, "share")?, arg(v, "maps")?);
    m.legs = m.legs.iter().map(|l| made::simplify(l, 5.0)).collect();
    // Solo valen las que se sacan aquí del trazado.
    (m.heights, m.places) = (vec![], vec![]);
    let old = made::all(&app.db.lock()).into_iter().find(|o| o.id == m.id);
    match old {
        Some(o) if !o.by.is_empty() => return Err("esa ruta la ha hecho otra persona".into()),
        Some(o) => {
            // Cambiar un nombre no obliga a sacarlo todo otra vez.
            if o.legs == m.legs && o.stops.iter().map(|s| s.1).eq(m.stops.iter().map(|s| s.1)) {
                (m.heights, m.places, m.relief, m.maps_done, m.spain) = (o.heights, o.places, o.relief, o.maps_done, o.spain);
            }
            m.rev = o.rev + 1;
            m.alias = o.alias;
        }
        None => {
            m.id = format!("c-{}", db::random_hex(&app.db.lock(), 6).map_err(err)?);
            m.rev = 1;
        }
    }
    store(app, m)
}

pub fn offers(app: &App, user: i64) -> Vec<made::Offer> {
    let cards = app.together.view().cards;
    let db = app.db.lock();
    made::offers(&db, &cards, &share::state(&db, user).member)
}

fn accept(app: &App, v: &Value) -> Cmd<Value> {
    let (user, id, maps): (i64, String, bool) = (arg(v, "userId")?, arg(v, "id")?, arg(v, "maps")?);
    let o = offers(app, user).into_iter().find(|o| o.id == id).ok_or("esa ruta ya no se comparte")?;
    // Al actualizarla, sigue con el nombre que yo le haya puesto.
    let alias = made::all(&app.db.lock()).into_iter().find(|m| m.id == id).map(|m| m.alias).unwrap_or_default();
    store(app, Made { maps, alias, ..o.route })
}

/// Las propias, con lo que les falta.
pub fn info(app: &App) -> Vec<Value> {
    let jobs = app.routes.jobs.lock().clone();
    let job = |m: &Made| m.pending().then(|| jobs.get(&m.id).cloned().unwrap_or_default());
    made::all(&app.db.lock())
        .iter()
        .filter(|m| !m.hidden)
        .map(|m| json!({ "id": m.id, "name": m.name, "rev": m.rev, "by": m.by, "share": m.share, "maps": m.maps, "ready": m.maps_done, "spain": m.spain, "relief": m.relief, "job": job(m) }))
        .collect()
}

// ---- Para el editor ----

pub(crate) async fn nominatim(app: &App, what: &str, query: &[(&str, String)]) -> Result<Value> {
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
pub(crate) struct Place {
    pub name: String,
    pub detail: String,
    pub at: Point,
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

pub(crate) async fn find(app: &App, q: &str) -> Result<Vec<Place>> {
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

/// Un cuadro de datos suelto, para el mapa del editor. Se guarda: suele hacer falta otra vez. Varios dibujos piden el mismo a
/// la vez, y se baja una sola.
pub async fn live_data(t: maps::Tile) -> Option<Vec<u8>> {
    type Once = Arc<OnceCell<Option<Vec<u8>>>>;
    static FLYING: Mutex<BTreeMap<maps::Tile, Once>> = Mutex::new(BTreeMap::new());
    let cell = FLYING.lock().entry(t).or_default().clone();
    let got = cell.get_or_init(|| async {
        let d = world_data(t).await.ok().flatten()?;
        let keep = vec![(t, d.clone())];
        let _ = tokio::task::spawn_blocking(move || maps::keep("mundo", &keep)).await;
        Some(d)
    }).await.clone();
    FLYING.lock().remove(&t);
    got
}

/// Los datos de un cuadro de OpenFreeMap, comprimidos. Piden no hacer más de cuatro peticiones a la vez.
async fn world_data((z, x, y): maps::Tile) -> Result<Option<Vec<u8>>> {
    static AT_ONCE: Semaphore = Semaphore::const_new(4);
    static PLACE: OnceCell<String> = OnceCell::const_new();
    // La dirección lleva la fecha de los datos, que cambia cada semana.
    let place = PLACE.get_or_try_init(|| async {
        let v: Value = http().get("https://tiles.openfreemap.org/planet").send().await?.error_for_status()?.json().await?;
        v["tiles"][0].as_str().filter(|t| t.starts_with("https://tiles.openfreemap.org/")).map(String::from).context("OpenFreeMap no dice dónde están los datos")
    }).await?;
    let url = place.replace("{z}", &z.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string());
    let _turn = AT_ONCE.acquire().await?;
    let (code, d) = fetch(http().get(&url).header("accept-encoding", "gzip")).await?;
    match code {
        200 if d.starts_with(&[0x1f, 0x8b]) => {
            maps::check_data(&d)?;
            Ok(Some(d))
        }
        403 | 429 => bail!("OpenFreeMap pide parar un rato; se seguirá luego"),
        _ => Ok(None),
    }
}

// ---- En segundo plano ----

/// Prepara lo que falte, al arrancar y cada vez que haya una nueva.
pub async fn prepare(handle: AppHandle) {
    let app = handle.state::<App>();
    loop {
        let failed: Vec<String> = app.routes.jobs.lock().iter().filter(|(_, j)| !j.error.is_empty()).map(|(id, _)| id.clone()).collect();
        let next = made::all(&app.db.lock()).into_iter().find(|m| m.pending() && !failed.contains(&m.id));
        if let Some(m) = next {
            if let Err(e) = one(&app, &m).await {
                log!("ruta {}: {e:#}", m.id);
                app.routes.jobs.lock().entry(m.id.clone()).or_default().error = format!("{e:#}");
            }
            continue;
        }
        // Con las rutas ya listas, lo que falte para verlas en 3D.
        let ground = match ground::next(&app).await {
            Ok(true) => continue,
            Ok(false) => true,
            Err(e) => {
                log!("{e:#}");
                false
            }
        };
        tokio::select! {
            _ = app.routes.wake.notified() => {}
            _ = tokio::time::sleep(RETRY), if !failed.is_empty() || !ground => {}
        }
        app.routes.jobs.lock().retain(|_, j| j.error.is_empty());
    }
}

fn step(app: &App, id: &str, step: &'static str, done: usize, total: usize) {
    app.routes.jobs.lock().insert(id.into(), Job { step, done, total, error: String::new() });
}

/// Un paso de una ruta, y vuelve: así siempre se sigue con lo último que se haya guardado.
async fn one(app: &App, m: &Made) -> Result<()> {
    let set = |f: &dyn Fn(&mut Made)| made::change(&app.db.lock(), &m.id, Some(m.rev), f);
    if m.heights.is_empty() {
        let (heights, spain) = heights(app, m).await?;
        step(app, &m.id, "Buscando los pueblos", 0, 0);
        // Sin pueblos la ruta vale igual.
        let places = if m.places.is_empty() { towns(app, m, spain).await.inspect_err(|e| log!("pueblos de {}: {e:#}", m.id)).unwrap_or_default() } else { m.places.clone() };
        set(&|m| (m.heights, m.places, m.spain) = (heights.clone(), places.clone(), Some(spain)))?;
        app.voices.notify_one();
        app.together.changed();
    } else if m.spain.is_none() {
        // Vino de otro con sus alturas.
        let line = m.with_km();
        let some: Vec<Point> = line.iter().step_by((line.len() / 4).max(1)).map(|p| p.1).collect();
        let spain = in_spain(&some).await?;
        set(&|m| m.spain = Some(spain))?;
    } else if m.relief.is_none() {
        let b = terrain::frame(&m.legs.concat());
        let abroad = m.spain == Some(false);
        let (ign, other) = around(app, &m.id, b, abroad).await?;
        let id = m.id.clone();
        let picture = tokio::task::spawn_blocking(move || {
            if abroad {
                // Para las curvas de nivel, a 30 m o lo que dé el mapa entero.
                let k = ((b[0] + b[2]) / 2.0).to_radians().cos();
                let w = ((b[3] - b[1]) * k * 111_200.0 / 30.0).clamp(200.0, 2000.0);
                let h = (w * (b[2] - b[0]) / ((b[3] - b[1]) * k)).max(50.0);
                let data = terrain::grid(b, w as usize, h as usize, |p| terrain::height(&ign, &other, p)).into_iter().map(|v| v as f32).collect();
                maps::keep_dem(&id, &Patch { at: b, w: w as usize, h: h as usize, data })?;
                maps::forget(&id);
            }
            let (w, h, px) = terrain::picture(b);
            let grid = terrain::grid(b, w, h, |p| terrain::height(&ign, &other, p));
            let mut jpeg = Vec::new();
            jpeg_encoder::Encoder::new(&mut jpeg, 72).encode(&terrain::shade(&grid, w, px), w as u16, h as u16, jpeg_encoder::ColorType::Luma)?;
            anyhow::Ok(jpeg)
        });
        maps::keep_relief(&m.id, &picture.await??)?;
        set(&|m| m.relief = Some(b))?;
    } else if tiles(app, m).await? {
        set(&|m| m.maps_done = true)?;
    }
    app.routes.jobs.lock().remove(&m.id);
    Ok(())
}

/// ¿Está en España? Donde el IGN tiene alturas.
async fn in_spain(some: &[Point]) -> Result<bool> {
    let mut inside = 0;
    for p in some {
        let here = dem(25, [p.0 - 0.004, p.1 - 0.004, p.0 + 0.004, p.1 + 0.004], None).await?;
        inside += usize::from(here.is_some_and(|q| q.height(*p) > 0.3));
    }
    Ok(inside * 2 >= some.len())
}

pub(crate) async fn get(url: &str) -> Result<(u16, Vec<u8>)> {
    fetch(http().get(url)).await
}

/// Con algún intento más: van lentos y a veces cortan.
async fn fetch(ask: reqwest::RequestBuilder) -> Result<(u16, Vec<u8>)> {
    let mut last = anyhow!("sin respuesta");
    for n in 0..4 {
        if n > 0 {
            tokio::time::sleep(Duration::from_secs(3 * n)).await;
        }
        match ask.try_clone().context("no se puede repetir")?.send().await {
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

/// Un trozo del modelo del terreno del IGN; `None` donde no tiene nada. `cell`: el de 25 m o el de 200.
pub(crate) async fn dem(cell: u32, b: Bounds, size: Option<usize>) -> Result<Option<Patch>> {
    let scale = size.map_or(String::new(), |n| format!("&SCALESIZE=Long({n}),Lat({n})"));
    let url = format!("{DEM}&coverageId=Elevacion4258_{cell}&subset=Lat({:.6},{:.6})&subset=Long({:.6},{:.6}){scale}", b[0], b[2], b[1], b[3]);
    let (code, data) = get(&url).await.context("las alturas del IGN no contestan")?;
    match code {
        200 if data.starts_with(b"II") || data.starts_with(b"MM") => Ok(Some(tiff(&data, b)?)),
        // Fuera de lo que cubre contesta con un mensaje suyo.
        200 | 400 | 404 => Ok(None),
        c => bail!("las alturas del IGN han contestado con un error ({c})"),
    }
}

fn numbers(d: tiff::decoder::DecodingResult) -> Result<Vec<f32>> {
    use tiff::decoder::DecodingResult as R;
    let v: Vec<f32> = match d {
        R::I16(v) => v.into_iter().map(f32::from).collect(),
        R::U16(v) => v.into_iter().map(f32::from).collect(),
        R::I32(v) => v.into_iter().map(|x| x as f32).collect(),
        R::F32(v) => v,
        R::F64(v) => v.into_iter().map(|x| x as f32).collect(),
        _ => bail!("un formato de alturas que no conozco"),
    };
    // Sin dato viene un número imposible.
    Ok(v.into_iter().map(|x| if (-500.0..9000.0).contains(&x) { x } else { 0.0 }).collect())
}

fn tiff(data: &[u8], at: Bounds) -> Result<Patch> {
    let mut d = tiff::decoder::Decoder::new(Cursor::new(data))?;
    let (w, h) = d.dimensions()?;
    ensure!((1..=4000).contains(&w) && (1..=4000).contains(&h), "un trozo de terreno raro");
    let data = numbers(d.read_image()?)?;
    ensure!(data.len() == (w * h) as usize, "un trozo de terreno incompleto");
    Ok(Patch { at, w: w as usize, h: h as usize, data })
}

/// Un archivo de internet que se lee por trozos, sin bajarlo entero. Se usa en un hilo aparte.
struct Remote {
    url: String,
    size: u64,
    at: u64,
    blocks: BTreeMap<u64, Vec<u8>>,
}

impl Remote {
    const BLOCK: u64 = 1 << 20;

    /// `None` si no existe.
    fn open(url: String) -> Result<Option<Self>> {
        tauri::async_runtime::block_on(async {
            let r = http().head(&url).send().await.context("las alturas de Copernicus no contestan")?;
            match r.status().as_u16() {
                404 | 403 => Ok(None),
                200 => {
                    let size = r.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).context("un archivo de alturas sin tamaño")?;
                    Ok(Some(Self { url, size, at: 0, blocks: BTreeMap::new() }))
                }
                c => bail!("las alturas de Copernicus han contestado con un error ({c})"),
            }
        })
    }
}

impl Read for Remote {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.at >= self.size {
            return Ok(0);
        }
        let n = self.at / Self::BLOCK;
        if !self.blocks.contains_key(&n) {
            let (a, b) = (n * Self::BLOCK, ((n + 1) * Self::BLOCK).min(self.size) - 1);
            let (code, d) = tauri::async_runtime::block_on(fetch(http().get(&self.url).header("range", format!("bytes={a}-{b}")))).map_err(std::io::Error::other)?;
            if code != 206 || d.len() as u64 != b - a + 1 {
                return Err(std::io::Error::other("un trozo de alturas incompleto"));
            }
            self.blocks.insert(n, d);
        }
        let from = (self.at % Self::BLOCK) as usize;
        let part = &self.blocks[&n][from..];
        let len = part.len().min(buf.len());
        buf[..len].copy_from_slice(&part[..len]);
        self.at += len as u64;
        Ok(len)
    }
}

impl Seek for Remote {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
            SeekFrom::End(n) => self.size.checked_add_signed(n),
        };
        self.at = at.ok_or_else(|| std::io::Error::other("fuera del archivo"))?;
        Ok(self.at)
    }
}

/// La parte de una casilla de Copernicus de 30 m en la que caen estos puntos.
fn fine(la: i32, lo: i32, points: &[Point]) -> Result<Option<Patch>> {
    let Some(file) = Remote::open(copernicus_url(la, lo, 10))? else { return Ok(None) };
    let mut d = tiff::decoder::Decoder::new(file)?.with_limits(tiff::decoder::Limits::default());
    let (w, h) = d.dimensions()?;
    let (cw, ch) = d.chunk_dimensions();
    ensure!((100..=4000).contains(&w) && (100..=4000).contains(&h) && cw > 0 && ch > 0, "una casilla de alturas rara");
    let across = w.div_ceil(cw);
    let chunk = |p: &Point| ((((p.1 - f64::from(lo)) * f64::from(w)) as u32).min(w - 1) / cw, ((f64::from(la + 1) - p.0) * f64::from(h)).clamp(0.0, f64::from(h - 1)) as u32 / ch);
    let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0, u32::MAX, 0);
    for p in points {
        let (x, y) = chunk(p);
        (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
    }
    let (left, top) = (x0 * cw, y0 * ch);
    let (pw, ph) = ((((x1 + 1) * cw).min(w) - left) as usize, (((y1 + 1) * ch).min(h) - top) as usize);
    let mut data = vec![0.0; pw * ph];
    for cy in y0..=y1 {
        for cx in x0..=x1 {
            let n = cy * across + cx;
            let (dw, dh) = d.chunk_data_dimensions(n);
            let part = numbers(d.read_chunk(n)?)?;
            ensure!(part.len() >= (dw * dh) as usize, "un trozo de alturas incompleto");
            for r in 0..dh as usize {
                let to = ((cy * ch - top) as usize + r) * pw + (cx * cw - left) as usize;
                data[to..to + dw as usize].copy_from_slice(&part[r * dw as usize..(r + 1) * dw as usize]);
            }
        }
    }
    let (fx, fy) = (1.0 / f64::from(w), 1.0 / f64::from(h));
    let (n, o) = (f64::from(la + 1) - f64::from(top) * fy, f64::from(lo) + f64::from(left) * fx);
    Ok(Some(Patch { at: [n - ph as f64 * fy, o, n, o + pw as f64 * fx], w: pw, h: ph, data }))
}

/// Casilla de un grado, de 30 m (10) o de 90 (30): los números son segundos de arco por diez.
fn copernicus_url(la: i32, lo: i32, arc: u32) -> String {
    let name = format!("Copernicus_DSM_COG_{arc}_{}{:02}_00_{}{:03}_00_DEM", if la < 0 { 'S' } else { 'N' }, la.abs(), if lo < 0 { 'W' } else { 'E' }, lo.abs());
    format!("https://copernicus-dem-{}m.s3.amazonaws.com/{name}/{name}.tif", if arc == 10 { 30 } else { 90 })
}

/// El segundo modelo, por casillas de un grado, para estos sitios que el IGN no tiene. `detail`: el de 30 m.
pub(crate) async fn copernicus(empty: &[Point], detail: bool) -> Result<Vec<Patch>> {
    let mut cells: BTreeMap<(i32, i32), Vec<Point>> = BTreeMap::new();
    for p in empty {
        cells.entry((p.0.floor() as i32, p.1.floor() as i32)).or_default().push(*p);
    }
    let mut out = Vec::new();
    // Con una ruta enorme, no merece la pena bajar tanto por el fondo.
    for ((la, lo), points) in cells.into_iter().take(12) {
        if detail {
            out.extend(tokio::task::spawn_blocking(move || fine(la, lo, &points)).await??);
            continue;
        }
        let (code, data) = get(&copernicus_url(la, lo, 30)).await.context("las alturas de Copernicus no contestan")?;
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
        ign.extend(dem(25, *b, None).await?);
    }
    let empty: Vec<Point> = points.iter().filter(|(_, p)| terrain::height(&ign, &[], *p) <= 0.3).map(|p| p.1).collect();
    let other = if empty.len() * 50 > points.len() { copernicus(&empty, true).await? } else { vec![] };
    let h: Vec<_> = points.iter().map(|(k, p)| (*k, terrain::height(&ign, &other, *p))).collect();
    Ok((terrain::profile(&h), empty.len() * 2 < points.len()))
}

/// El terreno de todo lo que se ve en el mapa.
async fn around(app: &App, id: &str, b: Bounds, abroad: bool) -> Result<(Vec<Patch>, Vec<Patch>)> {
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
        // Lejos de España no hay nada que pedirle al IGN.
        if abroad && !(b[0] < 44.0 && b[2] > 27.0 && b[1] < 5.0 && b[3] > -19.0) {
            break;
        }
        step(app, id, "Dibujando el relieve", n, rows * cols);
        let (s, o) = (b[0] + dy * (n / cols) as f64, b[1] + dx * (n % cols) as f64);
        ign.extend(dem(25, [s - edge, o - edge / k, s + dy + edge, o + dx + edge / k], (!whole).then_some(SIDE as usize + 8)).await?);
    }
    // Huecos: el mar, u otro país.
    let (w, h) = (60, 40);
    let at = |i: usize| (b[0] + (b[2] - b[0]) * ((i / w) as f64 + 0.5) / h as f64, b[1] + (b[3] - b[1]) * ((i % w) as f64 + 0.5) / w as f64);
    let empty: Vec<Point> = (0..w * h).map(at).filter(|p| terrain::height(&ign, &[], *p) <= 0.3).collect();
    let other = if empty.len() > w * h / 100 { copernicus(&empty, abroad && fine * 111_200.0 < 60.0).await? } else { vec![] };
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

/// Baja los cuadros que falten, de tres en tres. Dice si ha terminado: si se quita o se cambia la ruta, lo deja.
async fn tiles(app: &App, m: &Made) -> Result<bool> {
    let mut all = terrain::tiles(&m.legs.concat(), m.len());
    let views: &[&'static str] = if m.spain == Some(false) { &maps::WORLD } else { &maps::VIEWS };
    if m.spain == Some(false) {
        all.retain(|t| t.0 <= vector::DEEPEST);
    }
    let total = all.len() * views.len();
    let (mut done, mut missing) = (0, 0);
    for &view in views {
        let have = tokio::task::spawn_blocking(move || maps::have(view)).await??;
        let want: Vec<_> = all.iter().filter(|t| !have.contains(t)).copied().collect();
        done += all.len() - want.len();
        for part in want.chunks(60) {
            step(app, &m.id, "Bajando los mapas", done, total);
            // Si se ha quitado o cambiado mientras tanto, se deja.
            if !made::all(&app.db.lock()).iter().any(|x| x.id == m.id && x.rev == m.rev && x.maps && !x.hidden) {
                return Ok(false);
            }
            let (mut set, mut got, mut left) = (JoinSet::new(), Vec::new(), part.iter().copied());
            loop {
                while set.len() < 3
                    && let Some(t) = left.next()
                {
                    set.spawn(async move {
                        let got = if view == "mundo" { world_data(t).await.map(|d| d.map_or((404, vec![]), |d| (200, d))) } else { get(&maps::source(view, t)).await };
                        (t, got)
                    });
                }
                let Some(r) = set.join_next().await else { break };
                match r? {
                    (_, Ok((403 | 429, _))) => bail!("el servidor de los mapas pide parar un rato; se seguirá luego"),
                    (t, Ok((200, d))) if view == "mundo" || d.starts_with(b"\xff\xd8") && d.ends_with(b"\xff\xd9") => got.push((t, d)),
                    // Ese sitio no tiene cuadro (el mar, lejos de todo): no falta nada.
                    (_, Ok((204 | 404, _))) => {}
                    // Un corte: se vuelve a pedir luego, para que no quede con menos detalle.
                    _ => missing += 1,
                }
            }
            // Si no llega ninguno, el servidor no está: se sigue luego.
            ensure!(!got.is_empty() || part.len() < 5, "el servidor de los mapas no contesta; se seguirá luego");
            done += part.len();
            tokio::task::spawn_blocking(move || maps::keep(view, &got)).await??;
        }
    }
    // Hasta que estén todos: lo que hay se ve ya, y los huecos se vuelven a pedir dentro de un rato.
    ensure!(missing == 0, "faltan {missing} trozos de los mapas; se vuelven a pedir dentro de un rato");
    Ok(true)
}
