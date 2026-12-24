//! Los mapas de las rutas, para verlos sin internet: satélite, topográfico y calles. Los baja `scripts/mapas.py`, y
//! `newroute.rs` los de las rutas nuevas. Van junto al ejecutable, en `mapas/<vista>.mbtiles`. Si no están, esas vistas no
//! salen.
//!
//! Fuera de España, calles y topográfico se dibujan aquí (`core/src/vector.rs`) con datos de OpenStreetMap, en
//! `mundo.mbtiles`, y el satélite es Sentinel-2, en `sentinel.mbtiles`.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use kfitness_core::{made, terrain::Patch, vector};
use parking_lot::Mutex;
use rusqlite::{Connection, OpenFlags, params};

pub const VIEWS: [&str; 3] = ["satelite", "topografico", "calles"];
/// Los de fuera de España: los datos con que se dibujan las calles, y el satélite.
pub const WORLD: [&str; 2] = ["mundo", "sentinel"];
/// Las alturas, para el 3D (`ground.rs`).
pub const HEIGHTS: &str = "alturas";
pub use kfitness_core::terrain::Tile;

/// Donde están los mapas: para las copias.
pub fn folder() -> Option<PathBuf> {
    dir().filter(|d| d.is_dir())
}

fn dir() -> Option<PathBuf> {
    match std::env::var_os("KFITNESS_DATA") {
        // Una copia de pruebas, en su carpeta.
        Some(d) => Some(PathBuf::from(d).join("mapas")),
        None => Some(std::env::current_exe().ok()?.parent()?.join("mapas")),
    }
}

fn path(view: &str) -> Option<PathBuf> {
    let name = VIEWS.iter().chain(&WORLD).chain([&HEIGHTS]).find(|v| **v == view)?;
    Some(dir()?.join(format!("{name}.mbtiles")))
}

fn file(view: &str) -> Option<PathBuf> {
    path(view).filter(|f| f.exists())
}

pub fn views() -> Vec<&'static str> {
    VIEWS.into_iter().filter(|v| file(v).is_some()).collect()
}

/// El relieve de una ruta hecha en el programa.
fn relief(id: &str) -> Option<PathBuf> {
    if made::is_id(id) { Some(dir()?.join("relieve").join(format!("{id}.jpg"))) } else { None }
}

pub fn keep_relief(id: &str, jpeg: &[u8]) -> Result<()> {
    let f = relief(id).context("no hay dónde guardar el relieve")?;
    std::fs::create_dir_all(f.with_file_name(""))?;
    Ok(std::fs::write(f, jpeg)?)
}

/// El terreno de una ruta de fuera, para sus curvas de nivel: sus límites, el tamaño y las alturas en cuartos de metro.
fn dem_file(id: &str) -> Option<PathBuf> {
    Some(relief(id)?.with_extension("alt"))
}

pub fn keep_dem(id: &str, p: &Patch) -> Result<()> {
    let mut b: Vec<u8> = p.at.iter().flat_map(|v| v.to_le_bytes()).collect();
    b.extend([p.w as u32, p.h as u32].iter().flat_map(|v| v.to_le_bytes()));
    b.extend(p.data.iter().flat_map(|v| ((v * 4.0).round() as i16).to_le_bytes()));
    let f = dem_file(id).context("no hay dónde guardar el terreno")?;
    std::fs::create_dir_all(f.with_file_name(""))?;
    Ok(std::fs::write(f, b)?)
}

fn read_dem(id: &str) -> Option<Patch> {
    let b = std::fs::read(dem_file(id)?).ok()?;
    let at: Vec<f64> = b.get(..32)?.as_chunks::<8>().0.iter().map(|c| f64::from_le_bytes(*c)).collect();
    let size: Vec<usize> = b.get(32..40)?.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c) as usize).collect();
    let data: Vec<f32> = b[40..].as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 4.0).collect();
    (data.len() == size[0].checked_mul(size[1])? && !data.is_empty()).then(|| Patch { at: [at[0], at[1], at[2], at[3]], w: size[0], h: size[1], data })
}

/// De dónde sale un cuadro de los de España (IGN, CC BY 4.0) o del satélite de fuera (EOxCloudless de EOX, con datos de
/// Copernicus Sentinel 2025, CC BY-NC-SA 4.0).
pub fn source(view: &str, (z, x, y): Tile) -> String {
    if view == "sentinel" {
        return format!("https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless-2025_3857/default/g/{z}/{y}/{x}.jpg");
    }
    let (service, layer) = match view {
        "satelite" => ("pnoa-ma", "OI.OrthoimageCoverage"),
        "topografico" => ("mapa-raster", "MTN"),
        _ => ("ign-base", "IGNBaseTodo"),
    };
    format!("https://www.ign.es/wmts/{service}?layer={layer}&style=default&tilematrixset=GoogleMapsCompatible&Service=WMTS&Request=GetTile&Version=1.0.0&Format=image/jpeg&TileMatrix={z}&TileCol={x}&TileRow={y}")
}

fn open(view: &str) -> Result<Connection> {
    let p = path(view).context("no hay dónde guardar los mapas")?;
    std::fs::create_dir_all(p.with_file_name(""))?;
    let c = Connection::open(p)?;
    c.busy_timeout(Duration::from_secs(20))?;
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS metadata(name TEXT PRIMARY KEY, value TEXT);
        CREATE TABLE IF NOT EXISTS tiles(zoom_level INTEGER, tile_column INTEGER, tile_row INTEGER, tile_data BLOB, PRIMARY KEY(zoom_level, tile_column, tile_row));
        ",
    )?;
    c.execute("INSERT OR IGNORE INTO metadata VALUES('format', ?1)", [match view { "mundo" => "pbf", HEIGHTS => "gz", _ => "jpg" }])?;
    Ok(c)
}

/// En estos archivos, las filas se cuentan desde abajo.
fn flip(z: u32, y: u32) -> Option<u32> {
    (1u32 << z).checked_sub(1)?.checked_sub(y)
}

/// Los cuadros que ya están.
pub fn have(view: &str) -> Result<BTreeSet<Tile>> {
    let c = open(view)?;
    let mut st = c.prepare("SELECT zoom_level, tile_column, tile_row FROM tiles")?;
    let l: Vec<Tile> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(l.into_iter().filter_map(|(z, x, row)| Some((z, x, flip(z, row)?))).collect())
}

pub fn keep(view: &str, l: &[(Tile, Vec<u8>)]) -> Result<()> {
    let mut c = open(view)?;
    let t = c.transaction()?;
    for ((z, x, y), d) in l {
        t.execute("INSERT OR REPLACE INTO tiles VALUES(?1, ?2, ?3, ?4)", params![z, x, flip(*z, *y), d])?;
    }
    Ok(t.commit()?)
}

fn parse(path: &str) -> Option<(&'static str, Tile)> {
    let mut p = path.split('/');
    let name = p.next()?;
    let view = VIEWS.into_iter().chain([HEIGHTS]).find(|v| *v == name)?;
    let [z, x, y] = [p.next()?, p.next()?, p.next()?].map(|n| n.parse::<u32>().ok());
    let z = z.filter(|z| *z < 20)?;
    Some((view, (z, x.filter(|x| *x < 1 << z)?, y.filter(|y| *y < 1 << z)?)))
}

fn saved(view: &str, (z, x, y): Tile) -> Option<Vec<u8>> {
    let c = Connection::open_with_flags(file(view)?, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
    // Puede estar guardando otros.
    c.busy_timeout(Duration::from_secs(5)).ok()?;
    c.query_row("SELECT tile_data FROM tiles WHERE zoom_level = ?1 AND tile_column = ?2 AND tile_row = ?3", params![z, x, flip(z, y)], |r| r.get(0)).ok()
}

// ---- Los mapas dibujados aquí ----

type Data = Arc<vector::Tile>;

/// Los cuadros de datos ya leídos: para dibujar uno hacen falta también los de alrededor.
static READ: Mutex<BTreeMap<Tile, Data>> = Mutex::new(BTreeMap::new());
/// El terreno de la última ruta que se ha visto.
static GROUND: Mutex<Option<(String, Arc<Patch>)>> = Mutex::new(None);

fn unpack(gz: &[u8]) -> Result<Data> {
    let mut b = Vec::new();
    flate2::read::GzDecoder::new(gz).take(40_000_000).read_to_end(&mut b)?;
    Ok(Arc::new(vector::parse(&b).context("un cuadro de mapa que no se entiende")?))
}

/// Comprueba que un cuadro de datos se puede leer, antes de guardarlo.
pub fn check_data(gz: &[u8]) -> Result<()> {
    ensure!(gz.len() < 5_000_000, "un cuadro demasiado grande");
    unpack(gz).map(drop)
}

/// Los datos de un cuadro. `live`: si no está, se pide.
fn data(t: Tile, live: bool) -> Option<Data> {
    if let Some(d) = READ.lock().get(&t) {
        return Some(d.clone());
    }
    let gz = saved("mundo", t).or_else(|| live.then(|| tauri::async_runtime::block_on(crate::newroute::live_data(t))).flatten())?;
    let d = unpack(&gz).ok()?;
    let mut l = READ.lock();
    if l.len() > 250 {
        l.clear();
    }
    l.insert(t, d.clone());
    Some(d)
}

fn ground(id: &str) -> Option<Arc<Patch>> {
    let mut g = GROUND.lock();
    if g.as_ref().is_none_or(|g| g.0 != id) {
        *g = Some((id.into(), Arc::new(read_dem(id)?)));
    }
    g.as_ref().map(|g| g.1.clone())
}

/// Se ha vuelto a preparar una ruta.
pub fn forget(id: &str) {
    let mut g = GROUND.lock();
    if g.as_ref().is_some_and(|g| g.0 == id) {
        *g = None;
    }
}

/// «calles/15/16214/10618?t=claro&r=c-…»: un cuadro de fuera de España.
fn world(path: &str, query: &str, live: bool) -> Option<(Vec<u8>, &'static str)> {
    let (view, t) = parse(path).filter(|p| p.0 != HEIGHTS)?;
    if view == "satelite" {
        return saved("sentinel", t).map(|b| (b, JPEG));
    }
    let arg = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).unwrap_or("");
    let dem = if view == "topografico" { ground(arg("r").split('.').next().unwrap_or("")) } else { None };
    // Sin internet no se insiste con cada uno de los de alrededor.
    let online = std::cell::Cell::new(live);
    let get = |t: Tile| {
        let d = data(t, online.get());
        if d.is_none() {
            online.set(false);
        }
        d
    };
    let svg = vector::draw(t, view == "topografico", arg("t"), dem.as_deref(), &get)?;
    Some((svg.into_bytes(), "image/svg+xml"))
}

const JPEG: &str = "image/jpeg";

/// Una imagen para el mapa y de qué tipo es. «satelite/15/16075/12744»: un cuadro de los de España; fuera de la franja de la
/// ruta no hay. «alturas/13/4018/3186», las de un cuadro, comprimidas. «relieve/c-…», el relieve de una ruta propia. «mundo/…», los de fuera de España; con «vivo/» delante, para el
/// editor, lo que no esté se pide.
pub fn image(path: &str, query: &str) -> Option<(Vec<u8>, &'static str)> {
    let path = path.trim_matches('/');
    if let Some(id) = path.strip_prefix("relieve/") {
        return Some((std::fs::read(relief(id)?).ok()?, JPEG));
    }
    if let Some(rest) = path.strip_prefix("vivo/mundo/calles/") {
        return world(&format!("calles/{rest}"), query, true);
    }
    if let Some(rest) = path.strip_prefix("mundo/") {
        return world(rest, query, false);
    }
    let (view, t) = parse(path)?;
    Some((saved(view, t)?, if view == HEIGHTS { "application/octet-stream" } else { JPEG }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_views() {
        assert!(file("../kfitness").is_none());
        for bad in ["satelite/99/1/1", "satelite/3/1/900", "otra/3/1/1", "", "relieve/../x", "vivo/relieve/c-abcd", "mundo/otra/3/1/1", "mundo/calles/3/9/9"] {
            assert!(image(bad, "").is_none(), "{bad}");
        }
        assert_eq!(parse("calles/3/1/7"), Some(("calles", (3, 1, 7))));
        assert!(check_data(b"no es gzip").is_err());
    }
}
