//! Las alturas de las rutas por cuadros, para verlas en 3D sin internet: `mapas/alturas.mbtiles`. Se bajan solas, en segundo
//! plano, para las rutas que ya tienen sus mapas. Las cuentas están en `core/src/terrain.rs`, y el dibujo, en
//! `ui/src/mapa3d/`.
//!
//! Del modelo del terreno del Instituto Geográfico Nacional, CC BY 4.0; donde no llega, de Copernicus DEM.

use std::{collections::BTreeSet, io::Write, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use kfitness_core::{
    made::{self, Point},
    terrain::{self, Bounds, Patch, Tile},
    walk::{self, Route},
};
use tokio::task::JoinSet;

use crate::{
    App, maps,
    newroute::{copernicus, dem, get},
};

/// Los cuadros que se piden de una vez antes de guardarlos.
const BATCH: usize = 45;
/// Desde este nivel basta el modelo de 200 m.
const COARSE: u32 = 10;
/// Lo más que se pide de lado: el servicio reduce quitando filas, así que se pide el doble y se promedia aquí.
const SIDE: usize = 270;
/// Más lejos que esto del camino no hace falta rellenar lo que el IGN no tiene (grados, unos 30 km).
const NEAR: f64 = 0.3;

/// Una ruta y lo que le falta.
struct Need {
    route: &'static Route,
    abroad: bool,
    heights: Vec<Tile>,
    /// El satélite de lo que queda muy lejos: el mapa plano no lo usa.
    far: Vec<Tile>,
    total: usize,
}

fn view(abroad: bool) -> &'static str {
    if abroad { "sentinel" } else { "satelite" }
}

/// Las rutas con sus mapas ya bajados.
fn routes(app: &App) -> Vec<(&'static Route, bool)> {
    let made = made::all(&app.db.lock());
    let maps = maps::views().contains(&"satelite");
    walk::routes()
        .into_iter()
        .filter(|r| !r.hidden)
        .filter_map(|r| {
            if !r.custom {
                return maps.then_some((r, false));
            }
            let m = made.iter().find(|m| m.id == r.id)?;
            (m.maps && m.maps_done).then_some((r, m.spain == Some(false)))
        })
        .collect()
}

fn need(route: &'static Route, abroad: bool, have: &BTreeSet<Tile>, seen: &BTreeSet<Tile>) -> Need {
    let line = route.legs.concat();
    let (all, far) = (terrain::ground_tiles(&line), terrain::far_tiles(&line));
    let total = all.len() + far.len();
    let miss = |l: BTreeSet<Tile>, have: &BTreeSet<Tile>| l.into_iter().filter(|t| !have.contains(t)).collect::<Vec<_>>();
    Need { route, abroad, heights: miss(all, have), far: miss(far, seen), total }
}

/// Baja lo de una ruta a la que le falte algo. `false`: ya está todo.
pub async fn next(app: &App) -> Result<bool> {
    let all = routes(app);
    if all.is_empty() {
        return Ok(false);
    }
    let have = tokio::task::spawn_blocking(|| maps::have(maps::HEIGHTS)).await??;
    let mut first = None;
    for (r, abroad) in all {
        let seen = tokio::task::spawn_blocking(move || maps::have(view(abroad))).await??;
        // Lo de lejos que el servidor ha dicho que no tiene no se vuelve a pedir hasta que se abra otra vez.
        let seen = seen.union(&app.routes.nothing.lock()).copied().collect();
        let n = need(r, abroad, &have, &seen);
        let left = n.heights.len() + n.far.len();
        app.routes.ground.lock().insert(r.id.clone(), (n.total - left, n.total));
        if left > 0 && first.is_none() {
            first = Some(n);
        }
    }
    let Some(n) = first else { return Ok(false) };
    fill(app, &n).await.with_context(|| format!("las alturas de {}", n.route.id))?;
    Ok(true)
}

async fn fill(app: &App, n: &Need) -> Result<()> {
    let mut done = n.total - n.heights.len() - n.far.len();
    let mut step = |more: usize| {
        done += more;
        app.routes.ground.lock().insert(n.route.id.clone(), (done, n.total));
    };
    let name = view(n.abroad);
    for part in n.far.chunks(BATCH) {
        let got = together(part, move |t| async move {
            match get(&maps::source(name, t)).await? {
                (200, d) if d.starts_with(b"\xff\xd8") && d.ends_with(b"\xff\xd9") => Ok(Some(d)),
                (200 | 204 | 400 | 404, _) => Ok(None),
                (c, _) => bail!("el servidor de los mapas ha contestado con un error ({c})"),
            }
        })
        .await?;
        app.routes.nothing.lock().extend(got.iter().filter(|x| x.1.is_none()).map(|x| x.0));
        let got: Vec<_> = got.into_iter().filter_map(|(t, d)| Some((t, d?))).collect();
        tokio::task::spawn_blocking(move || maps::keep(name, &got)).await??;
        step(part.len());
    }
    if n.heights.is_empty() {
        return Ok(());
    }
    let other = Arc::new(other(n).await?);
    let abroad = n.abroad;
    for part in n.heights.chunks(BATCH) {
        let got = together(part, |t| {
            let other = other.clone();
            async move {
                let b = terrain::tile_bounds(t);
                let ign = if abroad && !around_spain(b) { None } else { ask(t, b).await? };
                tokio::task::spawn_blocking(move || {
                    let ign: Vec<Patch> = ign.into_iter().collect();
                    let raw = terrain::pack(&terrain::ground(t, |p| terrain::height(&ign, &other, p)));
                    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
                    z.write_all(&raw)?;
                    Ok(Some(z.finish()?))
                })
                .await?
            }
        })
        .await?;
        let got: Vec<_> = got.into_iter().filter_map(|(t, d)| Some((t, d?))).collect();
        ensure!(got.len() == part.len(), "faltan trozos");
        tokio::task::spawn_blocking(move || maps::keep(maps::HEIGHTS, &got)).await??;
        step(part.len());
    }
    Ok(())
}

/// Lo de varios cuadros a la vez, de tres en tres: los servidores son públicos.
async fn together<F>(l: &[Tile], ask: impl Fn(Tile) -> F) -> Result<Vec<(Tile, Option<Vec<u8>>)>>
where
    F: Future<Output = Result<Option<Vec<u8>>>> + Send + 'static,
{
    let (mut set, mut out, mut left) = (JoinSet::new(), Vec::new(), l.iter().copied());
    loop {
        while set.len() < 3
            && let Some(t) = left.next()
        {
            let f = ask(t);
            set.spawn(async move { (t, f.await) });
        }
        let Some(r) = set.join_next().await else { break };
        let (t, d) = r?;
        out.push((t, d?));
    }
    Ok(out)
}

fn around_spain(b: Bounds) -> bool {
    b[0] < 44.0 && b[2] > 27.0 && b[1] < 5.0 && b[3] > -19.0
}

/// El trozo del IGN de un cuadro, y un poco más por los bordes.
async fn ask((z, ..): Tile, b: Bounds) -> Result<Option<Patch>> {
    let (coverage, cell) = if z <= COARSE { (200, 200.0 / 111_200.0) } else { (25, 25.0 / 111_200.0) };
    let edge = ((b[2] - b[0]) / 60.0).max(cell * 3.0);
    let b = [b[0] - edge, b[1] - edge * 1.3, b[2] + edge, b[3] + edge * 1.3];
    // Tiene tantos grados por casilla a lo ancho como a lo alto.
    let whole = (b[3] - b[1]) / cell <= SIDE as f64 * 1.1;
    dem(coverage, b, (!whole).then_some(SIDE)).await
}

/// Lo que el IGN no tiene cerca del camino: el mar u otro país.
async fn other(n: &Need) -> Result<Vec<Patch>> {
    let line = n.route.legs.concat();
    let near = |p: &Point| line.iter().step_by(4).any(|q| (p.0 - q.0).abs() < NEAR && (p.1 - q.1).abs() < NEAR * 1.3);
    let grid = |t: &Tile| {
        let b = terrain::tile_bounds(*t);
        (0..9).map(move |i| (b[0] + (b[2] - b[0]) * (0.02 + 0.48 * f64::from(i / 3)), b[1] + (b[3] - b[1]) * (0.02 + 0.48 * f64::from(i % 3)))).collect::<Vec<Point>>()
    };
    if n.abroad {
        // Con detalle lo de cerca; lo demás, a 90 m.
        let fine: Vec<Point> = n.heights.iter().filter(|t| t.0 >= 12).flat_map(grid).collect();
        let mut l = copernicus(&fine, true).await?;
        l.extend(copernicus(&n.heights.iter().filter(|t| t.0 == 11).flat_map(grid).filter(near).collect::<Vec<_>>(), false).await?);
        return Ok(l);
    }
    // Un vistazo a la zona con el modelo de 200 m: donde no hay nada, se mira en el otro.
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in &line {
        b = [b[0].min(p.0 - NEAR), b[1].min(p.1 - NEAR * 1.3), b[2].max(p.0 + NEAR), b[3].max(p.1 + NEAR * 1.3)];
    }
    let look: Vec<Patch> = dem(200, b, Some(SIDE)).await?.into_iter().collect();
    let empty: Vec<Point> = (0..60 * 60)
        .map(|i| (b[0] + (b[2] - b[0]) * (f64::from(i / 60) + 0.5) / 60.0, b[1] + (b[3] - b[1]) * (f64::from(i % 60) + 0.5) / 60.0))
        .filter(|p| near(p) && terrain::height(&look, &[], *p) <= 0.3)
        .collect();
    copernicus(&empty, false).await
}
