//! Los mapas de las rutas, para verlos sin internet: satélite, topográfico y calles. Los baja `scripts/mapas.py` y van
//! junto al ejecutable, en `mapas/<vista>.mbtiles`. Si no están, esas vistas no salen.

use std::path::PathBuf;

use rusqlite::{Connection, OpenFlags, params};

const VIEWS: [&str; 3] = ["satelite", "topografico", "calles"];

fn file(view: &str) -> Option<PathBuf> {
    let name = VIEWS.iter().find(|v| **v == view)?;
    Some(std::env::current_exe().ok()?.parent()?.join("mapas").join(format!("{name}.mbtiles"))).filter(|f| f.exists())
}

pub fn views() -> Vec<&'static str> {
    VIEWS.into_iter().filter(|v| file(v).is_some()).collect()
}

/// «satelite/15/16075/12744»: un cuadro del mapa, en JPEG. Fuera de la franja de la ruta no hay.
pub fn tile(path: &str) -> Option<Vec<u8>> {
    let mut p = path.trim_matches('/').split('/');
    let db = file(p.next()?)?;
    let [z, x, y] = [p.next()?, p.next()?, p.next()?].map(|n| n.parse::<u32>().ok());
    let (z, x, y) = (z.filter(|z| *z < 25)?, x?, y?);
    // En estos archivos, las filas se cuentan desde abajo.
    let row = (1u32 << z).checked_sub(1)?.checked_sub(y)?;
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
    c.query_row("SELECT tile_data FROM tiles WHERE zoom_level = ?1 AND tile_column = ?2 AND tile_row = ?3", params![z, x, row], |r| r.get(0)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_views() {
        assert!(file("../kfitness").is_none() && tile("satelite/99/1/1").is_none() && tile("satelite/3/1/900").is_none() && tile("").is_none());
    }
}
