//! Los mapas de las rutas, para verlos sin internet: satélite, topográfico y calles. Los baja `scripts/mapas.py`, y
//! `newroute.rs` los de las rutas nuevas. Van junto al ejecutable, en `mapas/<vista>.mbtiles`. Si no están, esas vistas no
//! salen.

use std::{collections::BTreeSet, path::PathBuf, time::Duration};

use anyhow::{Context, Result};
use kfitness_core::made;
use rusqlite::{Connection, OpenFlags, params};

pub const VIEWS: [&str; 3] = ["satelite", "topografico", "calles"];
/// Nivel, columna y fila.
pub type Tile = (u32, u32, u32);

fn dir() -> Option<PathBuf> {
    match std::env::var_os("KFITNESS_DATA") {
        // Una copia de pruebas, en su carpeta.
        Some(d) => Some(PathBuf::from(d).join("mapas")),
        None => Some(std::env::current_exe().ok()?.parent()?.join("mapas")),
    }
}

fn path(view: &str) -> Option<PathBuf> {
    let name = VIEWS.iter().find(|v| **v == view)?;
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

/// De dónde sale un cuadro: Instituto Geográfico Nacional, CC BY 4.0.
pub fn source(view: &str, (z, x, y): Tile) -> String {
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
        INSERT OR IGNORE INTO metadata VALUES('format', 'jpg');",
    )?;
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
    let view = VIEWS.into_iter().find(|v| *v == name)?;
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

/// «satelite/15/16075/12744»: un cuadro del mapa, en JPEG. Fuera de la franja de la ruta no hay. «relieve/c-…», el relieve de
/// una ruta propia. Con «vivo/» delante, para el editor, el que no esté se pide al IGN.
pub fn tile(path: &str) -> Option<Vec<u8>> {
    let path = path.trim_matches('/');
    if let Some(id) = path.strip_prefix("relieve/") {
        return std::fs::read(relief(id)?).ok();
    }
    if let Some(rest) = path.strip_prefix("vivo/") {
        let (view, t) = parse(rest)?;
        return saved(view, t).or_else(|| tauri::async_runtime::block_on(crate::newroute::live(view, t)));
    }
    let (view, t) = parse(path)?;
    saved(view, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_views() {
        assert!(file("../kfitness").is_none());
        for bad in ["satelite/99/1/1", "satelite/3/1/900", "otra/3/1/1", "", "relieve/../x", "vivo/relieve/c-abcd"] {
            assert!(tile(bad).is_none(), "{bad}");
        }
        assert_eq!(parse("calles/3/1/7"), Some(("calles", (3, 1, 7))));
    }
}
