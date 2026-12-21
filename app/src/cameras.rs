//! Los móviles que hacen de cámara (carpeta `camara`): encontrarlos en la red, encenderlos cuando hacen falta y sacar de
//! sus imágenes los puntos del cuerpo. El vídeo no se guarda nunca.
//!
//! Cada cámara tiene un sitio y una vista: para una tarea se encienden solo las de su sitio. El móvil enciende la cámara
//! al conectarse K-Fitness y la apaga al irse, o a los 10 segundos si la conexión se pierde.

use std::{
    collections::HashMap,
    io::{BufReader, Read, Write},
    path::PathBuf,
    net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream, UdpSocket},
    sync::{Arc, Condvar, Mutex, OnceLock, atomic::{AtomicBool, Ordering::Relaxed}},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine, prelude::BASE64_STANDARD};
use kfitness_core::{sitting, coach::{self, Coach}, moves::{self, Floor, Legs, Steps}, settings};
use kfitness_pose::{Finder, Image, POINTS, People, Point, Smooth, Solids};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::{App, Cmd, err};

const PORT: u16 = 7120;
/// La versión más vieja de K-Cámara que sirve sin echar nada en falta. Solo por debajo de esta se ofrece actualizar: en el
/// móvil hay que aceptarlo a mano, y no se pide si no hace falta. Subirla solo cuando K-Fitness necesite algo nuevo.
const ENOUGH: i64 = 6;
/// Desde esta, la app sabe actualizarse sola en cualquier móvil.
const ABLE: i64 = 6;
/// Imágenes por segundo: para contar repeticiones y ver cómo se está sobran, y gastan la mitad que 30.
const FPS: u32 = 15;
/// Lo que sigue encendida desde la última vez que alguien la pidió. La silla se mira de 5 en 5 segundos.
const HOLD: Duration = Duration::from_secs(7);
/// Con `+`, la misma cámara ve los dos sitios.
const PLACES: [&str; 5] = ["ejercicio", "cinta", "ejercicio+cinta", "escritorio", "otro"];
const VIEWS: [&str; 3] = ["lateral", "frontal", "otra"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    /// El que se da a sí mismo el móvil: no cambia aunque cambie su dirección.
    pub id: String,
    pub name: String,
    pub place: String,
    pub view: String,
    pub addr: Ipv4Addr,
}

impl Camera {
    fn covers(&self, place: &str) -> bool {
        self.place.split('+').any(|p| p == place)
    }
}

/// Lo que se lleva de una serie. Cada serie tiene su clave: al cambiar, se empieza de cero.
#[derive(Default)]
struct Count {
    key: String,
    exercise: String,
    run: bool,
    coach: Option<Coach>,
    /// Última vez que se preguntó por ella.
    asked: Option<Instant>,
    /// Se guardan los puntos de cada imagen en este archivo, para afinar las reglas. La imagen, nunca.
    record: Option<PathBuf>,
}

/// Sin usarlos este tiempo, los modelos dejan libre la gráfica.
const SPARE: Duration = Duration::from_secs(60);
/// Si no se pueden usar (gráfica llena, sin los archivos), cuánto se espera para volver a probar.
const RETRY: Duration = Duration::from_secs(120);
/// Con más que esto por imagen, varias seguidas, la gráfica está ocupada con otra cosa.
const SLOW: Duration = Duration::from_millis(250);

/// Los modelos del cuerpo en 3D, cargados solo mientras hacen falta. Mientras no están, vale la postura de siempre.
#[derive(Default)]
enum Load {
    #[default]
    None,
    Loading,
    Ready(Arc<Solids>, Instant),
    Failed(Instant),
}

#[derive(Default)]
struct Deep(Arc<Mutex<Load>>);

impl Deep {
    /// Los da si están; si no, empieza a cargarlos y mientras tanto, nada.
    fn get(&self, gpu: bool) -> Option<Arc<Solids>> {
        let mut l = self.0.lock().unwrap();
        match &mut *l {
            Load::Ready(s, used) => {
                *used = Instant::now();
                return Some(s.clone());
            }
            Load::Loading => return None,
            Load::Failed(t) if t.elapsed() < RETRY => return None,
            _ => {}
        }
        *l = Load::Loading;
        let slot = self.0.clone();
        std::thread::spawn(move || {
            let dir = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("modelos"))).unwrap_or_default();
            // Si la biblioteca se cae al cargar, que no se quede esperando para siempre.
            let got = std::panic::catch_unwind(|| Solids::new(&dir, gpu)).unwrap_or_else(|_| Err(anyhow!("no carga")));
            *slot.lock().unwrap() = match got {
                Ok(s) => Load::Ready(Arc::new(s), Instant::now()),
                Err(e) => {
                    eprintln!("cuerpo en 3D: {e:#}");
                    Load::Failed(Instant::now())
                }
            };
        });
        None
    }

    fn fail(&self, why: &str) {
        eprintln!("cuerpo en 3D: {why}");
        *self.0.lock().unwrap() = Load::Failed(Instant::now());
    }

    /// Suelta los modelos si hace rato que nadie los usa.
    fn tidy(&self) {
        let mut l = self.0.lock().unwrap();
        if matches!(&*l, Load::Ready(_, used) if used.elapsed() > SPARE) {
            *l = Load::None;
        }
    }
}

#[derive(Debug, Clone, Serialize)]
struct Found {
    id: String,
    model: String,
    addr: Ipv4Addr,
    battery: i64,
    version: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Stage {
    #[default]
    Off,
    Opening,
    On,
    Lost,
}

#[derive(Default)]
struct View {
    stage: Stage,
    /// Cuenta las imágenes: con el mismo número, no hay nada nuevo.
    n: u64,
    jpeg: Arc<Vec<u8>>,
    pose: Option<[Point; POINTS]>,
    mirror: bool,
    /// El giro está puesto a mano.
    turned: bool,
    fps: f32,
    /// Desde que el móvil capta la imagen hasta tener los puntos, sin contar la wifi, en milisegundos.
    delay: f32,
    battery: i64,
    heat: f64,
    /// En el escritorio: si hay alguien en la silla, ahora y en las miradas que aún no se han tenido en cuenta.
    chair: Option<bool>,
    looks: Vec<bool>,
    /// ¿Se ve a alguien andando? `None`, aún no se sabe.
    walking: Option<bool>,
}

#[derive(Default)]
struct Live {
    view: Mutex<View>,
    count: Mutex<Count>,
    /// Hasta cuándo se quiere encendida. Con `None`, no hay nadie ocupándose de ella.
    until: Mutex<Option<Instant>>,
    /// Última vez que alguien la miraba en una pantalla.
    shown: Mutex<Option<Instant>>,
    /// Dónde está el suelo para ella, y cuándo se supo: pueden moverla de sitio.
    floor: Mutex<Option<(Floor, Instant)>>,
}

/// Sin verle de pie este tiempo, hay que volver a aprender dónde está el suelo.
const MOVED: Duration = Duration::from_secs(30 * 60);

impl Live {
    fn wanted(&self) -> bool {
        self.until.lock().unwrap().is_some_and(|t| t > Instant::now())
    }
}

#[derive(Default)]
pub struct Cameras {
    list: Mutex<Vec<Camera>>,
    live: Mutex<HashMap<String, Arc<Live>>>,
    found: Mutex<Vec<Found>>,
    searching: AtomicBool,
    finder: OnceLock<Option<Finder>>,
    people: OnceLock<Option<People>>,
    /// En la gráfica, para contar ejercicios; en la CPU, para saber si en la silla se está sentado o de pie.
    solid: Deep,
    seated: Deep,
    watch: Mutex<Watch>,
    /// La versión de la app de cada móvil, de la última vez que se supo de él.
    versions: Mutex<HashMap<String, i64>>,
}

impl Cameras {
    pub fn load(db: &Connection) -> Self {
        let list = settings::text(db, "cameras").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Self { list: Mutex::new(list), ..Self::default() }
    }

    fn get(&self, id: &str) -> Option<Camera> {
        self.list.lock().unwrap().iter().find(|c| c.id == id).cloned()
    }

    fn people(&self) -> Option<People> {
        self.people.get_or_init(|| People::new().inspect_err(|e| eprintln!("personas: {e:#}")).ok()).clone()
    }

    /// Los modelos se cargan la primera vez que hacen falta.
    fn finder(&self) -> Result<Finder> {
        self.finder.get_or_init(|| Finder::new().inspect_err(|e| eprintln!("postura: {e:#}")).ok()).as_ref().map(Finder::another).context("no se pudo cargar el detector")
    }
}

/// Miradas seguidas sin ver a nadie para dar la silla por vacía: a una por segundo, reacciona enseguida.
const LOOKS: u32 = 4;
/// Y con la silla vacía, miradas seguidas viéndole para darla por ocupada: una sola puede ser una sombra o una luz.
const SEEN: u32 = 3;
/// Sin tocar el PC estos segundos, puede estar levantándose: se enciende la cámara de la silla y se queda mirando.
const RESTLESS: i64 = 4;
/// Tocándolo sin parar, basta con mirar cada tanto: puede ser desde la cama.
const EVERY: i64 = 30;
/// Con la silla vacía, cuánto se sigue mirando por si vuelve. Después, hasta que se toque algo.
const PATIENT: i64 = 600;
/// Sin noticias de la cámara este tiempo, como si no la hubiera.
const SILENT: i64 = 90;

/// La silla: cuándo hay que mirarla y qué se ha visto.
#[derive(Default)]
struct Watch {
    /// Última vez que se vio a alguien, y última que contestó la cámara.
    taken: Option<i64>,
    heard: Option<i64>,
    misses: u32,
    hits: u32,
    /// Desde cuándo está vacía.
    empty: Option<i64>,
}

impl Watch {
    fn saw(&mut self, now: i64, someone: bool) {
        self.heard = Some(now);
        if someone {
            self.misses = 0;
            self.hits += 1;
            if self.empty.is_none() || self.hits >= SEEN {
                (self.taken, self.empty) = (Some(now), None);
            }
            return;
        }
        self.hits = 0;
        self.misses += 1;
        if self.misses >= LOOKS {
            // Se fue en algún momento desde la última vez que se le vio.
            self.empty.get_or_insert(self.taken.filter(|t| now - t < SILENT).unwrap_or(now));
        }
    }

    /// ¿Hace falta mirar ahora? `idle`, segundos sin tocar el PC.
    fn wants(&self, now: i64, idle: i64) -> bool {
        match self.empty {
            Some(t) => now - t < PATIENT || idle < RESTLESS,
            None => (RESTLESS..PATIENT).contains(&idle) || self.taken.is_some_and(|t| idle >= PATIENT && now - t < SILENT) || self.heard.is_none_or(|t| now - t >= EVERY),
        }
    }

    fn says(&self, now: i64) -> sitting::Chair {
        // Vacía y sin que nadie toque nada, ya no se mira: sigue vacía.
        if let Some(t) = self.empty {
            return sitting::Chair::Empty(now - t);
        }
        match self.taken {
            Some(_) if self.heard.is_some_and(|t| now - t <= SILENT) => sitting::Chair::Taken,
            _ => sitting::Chair::Unknown,
        }
    }
}

/// Lo que se sabe de la silla. Sin cámara en el escritorio, nada.
pub fn chair(app: &App) -> sitting::Chair {
    app.cameras.watch.lock().unwrap().says(crate::now())
}

/// ¿Hay una cámara puesta para la silla?
pub fn on_chair(app: &App) -> bool {
    app.cameras.list.lock().unwrap().iter().any(|c| c.covers("escritorio"))
}

/// Segundos que lleva la silla vacía, si es que lo está.
pub fn chair_empty(app: &App) -> Option<i64> {
    match chair(app) {
        sitting::Chair::Empty(t) => Some(t),
        _ => None,
    }
}

/// Mira la silla mientras haga falta, y deja dormir la cámara cuando no.
pub fn watch_chair(handle: AppHandle) {
    // Cuándo se pidió sin que haya contestado.
    let mut asked = None::<i64>;
    loop {
        std::thread::sleep(Duration::from_millis(700));
        let app = handle.state::<App>();
        app.cameras.solid.tidy();
        let Some(c) = app.cameras.list.lock().unwrap().iter().find(|c| c.covers("escritorio")).cloned() else {
            *app.cameras.watch.lock().unwrap() = Watch::default();
            continue;
        };
        let (now, (idle, _)) = (crate::now(), crate::pc::seen());
        // Si está encendida por otra cosa (alguien la está viendo), se aprovecha.
        let live = app.cameras.live.lock().unwrap().get(&c.id).cloned();
        let looks = live.map(|l| std::mem::take(&mut l.view.lock().unwrap().looks)).unwrap_or_default();
        let wants = {
            let mut w = app.cameras.watch.lock().unwrap();
            if !looks.is_empty() {
                asked = None;
                looks.into_iter().for_each(|x| w.saw(now, x));
            } else if asked.is_some_and(|t| now - t > SILENT) {
                // Si el móvil no está, se olvida lo que se sabía: manda el teclado.
                *w = Watch { heard: Some(now), ..Watch::default() };
            }
            w.wants(now, idle)
        } || app.tracker.lock().unwrap().promised(); // ha dicho que se levanta: a ver si es verdad
        if wants {
            asked.get_or_insert(now);
            let _ = want(&handle, &app, &c.id);
        } else {
            asked = None;
        }
    }
}

/// Cambia la lista y la guarda.
fn change(app: &App, f: impl FnOnce(&mut Vec<Camera>)) -> Cmd<()> {
    let text = {
        let mut l = app.cameras.list.lock().unwrap();
        f(&mut l);
        serde_json::to_string(&*l).map_err(err)?
    };
    settings::set_text(&app.db.lock().unwrap(), "cameras", &text).map_err(err)
}

/// La app de los móviles, junto al ejecutable: la deja ahí `scripts/tauri.mjs`. Versión y archivo.
pub fn package() -> Option<(i64, String, std::path::PathBuf)> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let v: Value = serde_json::from_slice(&std::fs::read(dir.join("K-Camara.json")).ok()?).ok()?;
    let apk = dir.join("K-Camara.apk");
    apk.exists().then(|| Some((v["versionCode"].as_i64()?, v["versionName"].as_str()?.to_string(), apk)))?
}

/// De dónde se baja la app, en la red de casa, y su código QR.
pub fn install() -> Cmd<Value> {
    let (_, name, _) = package().ok_or("La app no está junto a K-Fitness.exe.")?;
    let url = format!("http://{}:{}/camara/K-Camara.apk", home_ip().map_err(err)?, crate::web::PORT);
    let qr = qrcode::QrCode::new(&url).map_err(err)?.render::<qrcode::render::svg::Color>().min_dimensions(220, 220).build();
    Ok(json!({ "url": url, "version": name, "qr": BASE64_STANDARD.encode(qr) }))
}

/// Le dice al móvil que se baje la versión nueva de este PC.
pub fn update(app: &App, id: &str) -> Cmd<()> {
    package().ok_or("La app no está junto a K-Fitness.exe.")?;
    post(app, id, "/actualiza")
}

pub fn info(app: &App) -> Value {
    let c = &app.cameras;
    let latest = package().map(|p| p.0);
    let versions = c.versions.lock().unwrap().clone();
    let list = c.list.lock().unwrap().clone();
    let chair = match chair(app) {
        sitting::Chair::Unknown => Value::Null,
        sitting::Chair::Taken => true.into(),
        sitting::Chair::Empty(_) => false.into(),
    };
    let live = c.live.lock().unwrap();
    let cameras: Vec<Value> = list
        .iter()
        .map(|x| {
            let mut v = json!(x);
            let l = live.get(&x.id).map(|l| l.view.lock().unwrap());
            // Antes de la 6 no saben actualizarse en un Xiaomi.
            let old = versions.get(&x.id).is_some_and(|v| *v < ENOUGH && latest.is_some_and(|l| *v < l));
            v["update"] = json!(if !old { "no" } else if versions[&x.id] >= ABLE { "yes" } else { "hand" });
            if x.covers("escritorio") {
                v["chair"] = chair.clone();
            }
            v["stage"] = json!(l.as_ref().map(|l| l.stage).unwrap_or_default());
            v["battery"] = json!(l.as_ref().filter(|l| l.n > 0).map(|l| l.battery));
            v["heat"] = json!(l.as_ref().filter(|l| l.n > 0).map(|l| l.heat));
            v
        })
        .collect();
    let found: Vec<Found> = c.found.lock().unwrap().iter().filter(|f| !list.iter().any(|x| x.id == f.id)).cloned().collect();
    json!({ "cameras": cameras, "found": found, "searching": c.searching.load(Relaxed) })
}

/// Busca en segundo plano; lo encontrado sale en `info`. Con `addr`, solo en esa dirección.
pub fn find(handle: &AppHandle, app: &App, addr: Option<String>) -> Cmd<()> {
    let addr = addr.map(|a| a.trim().trim_start_matches("http://").split([':', '/']).next().unwrap_or("").parse::<Ipv4Addr>().map_err(|_| "Escribe la dirección que sale en el móvil, como 192.168.1.10.".to_string())).transpose()?;
    if app.cameras.searching.swap(true, Relaxed) {
        return Ok(());
    }
    let handle = handle.clone();
    std::thread::spawn(move || {
        let app = handle.state::<App>();
        match search(addr) {
            Ok(l) => {
                moved(&app, &l);
                *app.cameras.found.lock().unwrap() = l;
            }
            Err(e) => eprintln!("buscar cámaras: {e:#}"),
        }
        app.cameras.searching.store(false, Relaxed);
    });
    Ok(())
}

/// Pone al día la dirección, que el router puede haberles cambiado, y la versión.
fn moved(app: &App, found: &[Found]) {
    app.cameras.versions.lock().unwrap().extend(found.iter().map(|f| (f.id.clone(), f.version)));
    let news = |c: &Camera| found.iter().find(|f| f.id == c.id && f.addr != c.addr).map(|f| f.addr);
    if app.cameras.list.lock().unwrap().iter().any(|c| news(c).is_some()) {
        let _ = change(app, |l| l.iter_mut().for_each(|c| c.addr = news(c).unwrap_or(c.addr)));
    }
}

/// La dirección de este PC en la red de casa.
fn home_ip() -> Result<Ipv4Addr> {
    // No manda nada: solo dice por qué tarjeta saldría.
    let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    probe.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
    match probe.local_addr()?.ip() {
        IpAddr::V4(me) if me.is_private() => Ok(me),
        _ => bail!("el PC no está en una red de casa"),
    }
}

/// Pregunta a todas las direcciones de la red de casa: el aviso general no siempre llega a un móvil con la pantalla apagada.
fn search(only: Option<Ipv4Addr>) -> Result<Vec<Found>> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    s.set_read_timeout(Some(Duration::from_millis(50)))?;
    let to: Vec<Ipv4Addr> = match only {
        Some(a) => vec![a],
        None => {
            let [a, b, c, d] = home_ip()?.octets();
            (1..255).filter(|x| *x != d).map(|x| Ipv4Addr::new(a, b, c, x)).collect()
        }
    };
    let mut found: Vec<Found> = vec![];
    let (start, mut asked) = (Instant::now(), 0);
    let mut buf = [0; 1024];
    while start.elapsed() < Duration::from_millis(2500) {
        if asked < 4 && start.elapsed() >= Duration::from_millis(500) * asked {
            asked += 1;
            for a in &to {
                let _ = s.send_to(br#"{"busca":1}"#, (*a, PORT));
            }
        }
        // Windows da error aquí cuando alguien contesta que no tiene ese puerto: se sigue.
        let Ok((n, SocketAddr::V4(from))) = s.recv_from(&mut buf) else { continue };
        let Ok(v) = serde_json::from_slice::<Value>(&buf[..n]) else { continue };
        let Some(id) = v["id"].as_str().filter(|i| v["soy"] == "K-Camara" && (8..=64).contains(&i.len())) else { continue };
        if !found.iter().any(|f| f.id == id) {
            found.push(Found { id: id.into(), model: v["modelo"].as_str().unwrap_or("Móvil").chars().take(40).collect(), addr: *from.ip(), battery: v["carga"].as_i64().unwrap_or(0), version: v["version"].as_i64().unwrap_or(0) });
        }
        if only.is_some() {
            break;
        }
    }
    Ok(found)
}

pub fn save(app: &App, id: String, name: String, place: String, view: String) -> Cmd<()> {
    let name: String = name.trim().chars().take(30).collect();
    if name.is_empty() {
        return Err("Ponle un nombre.".into());
    }
    if !PLACES.contains(&place.as_str()) || !VIEWS.contains(&view.as_str()) {
        return Err("ese sitio o esa vista no existen".into());
    }
    let addr = app.cameras.get(&id).map(|c| c.addr).or_else(|| app.cameras.found.lock().unwrap().iter().find(|f| f.id == id).map(|f| f.addr)).ok_or("Esa cámara ya no está: vuelve a buscarla.")?;
    let new = Camera { id, name, place, view, addr };
    change(app, |l| match l.iter_mut().find(|c| c.id == new.id) {
        Some(c) => *c = new,
        None => l.push(new),
    })
}

pub fn remove(app: &App, id: &str) -> Cmd<()> {
    if let Some(l) = app.cameras.live.lock().unwrap().remove(id) {
        // Quien se ocupa de ella ve que ya no la quiere nadie y lo deja.
        if let Some(t) = l.until.lock().unwrap().as_mut() { *t = Instant::now() }
    }
    change(app, |l| l.retain(|c| c.id != id))
}

/// La pide: si está apagada, la enciende. Hay que repetirlo, o se apaga sola.
fn want(handle: &AppHandle, app: &App, id: &str) -> Cmd<Arc<Live>> {
    app.cameras.get(id).ok_or("esa cámara no existe")?;
    let live = app.cameras.live.lock().unwrap().entry(id.into()).or_default().clone();
    let idle = live.until.lock().unwrap().replace(Instant::now() + HOLD).is_none();
    if idle {
        let (handle, live, id) = (handle.clone(), live.clone(), id.to_string());
        std::thread::spawn(move || work(&handle, &live, &id));
    }
    Ok(live)
}

/// Lo último que ve, encendiéndola si hace falta. Sin `photo`, solo el esqueleto: gasta muchos menos datos.
pub fn look(handle: &AppHandle, app: &App, id: &str, after: u64, photo: bool) -> Cmd<Value> {
    let live = want(handle, app, id)?;
    *live.shown.lock().unwrap() = Some(Instant::now());
    let v = live.view.lock().unwrap();
    let new = v.n != after && v.stage == Stage::On;
    Ok(json!({
        "stage": v.stage, "n": v.n, "mirror": v.mirror, "turned": v.turned, "fps": v.fps, "delay": v.delay, "battery": v.battery, "heat": v.heat, "walking": v.walking, "chair": v.chair,
        "pose": v.pose.filter(|_| new).map(|p| p.map(|p| [p.x, p.y, p.seen]).to_vec()),
        "jpeg": (new && photo).then(|| BASE64_STANDARD.encode(&*v.jpeg)),
    }))
}

/// Enciende las de un sitio y devuelve las que ya están viendo.
fn at(handle: &AppHandle, app: &App, place: &str) -> Vec<(Camera, Arc<Live>)> {
    let l: Vec<Camera> = app.cameras.list.lock().unwrap().iter().filter(|c| c.covers(place)).cloned().collect();
    l.into_iter().filter_map(|c| Some((want(handle, app, &c.id).ok()?, c))).map(|(l, c)| (c, l)).collect()
}

/// ¿Anda alguien en la cinta? Enciende su cámara. `None`: no hay cámara que la vea, o aún no lo sabe.
pub fn walking(handle: &AppHandle, app: &App) -> Option<bool> {
    let seen: Vec<bool> = at(handle, app, "cinta").iter().filter_map(|(_, l)| {
        let v = l.view.lock().unwrap();
        v.walking.filter(|_| v.stage == Stage::On)
    }).collect();
    // Con que una lo vea, basta.
    (!seen.is_empty()).then(|| seen.contains(&true))
}

/// Lo que lleva la serie `key`: repeticiones (`n`), si se aguanta la postura (`hold`) y el último fallo. Hay que pedirlo a
/// menudo: mantiene encendidas las cámaras. Sin `run`, solo mira cómo se está colocado. `state`: `none` sin cámara o con un
/// ejercicio que no se sabe mirar, `opening`, `unseen` o `on`.
pub fn count(handle: &AppHandle, app: &App, exercise: &str, key: &str, run: bool, record: bool) -> Cmd<Value> {
    let mut l = at(handle, app, "ejercicio");
    if l.is_empty() || !coach::knows(exercise) {
        return Ok(json!({ "state": "none", "n": 0 }));
    }
    // De lado se ve mejor cuánto se baja.
    l.sort_by_key(|(c, _)| c.view != "lateral");
    let (mut best, mut on) = (None, false);
    for (camera, live) in &l {
        let on_now = live.view.lock().unwrap().stage == Stage::On;
        let mut c = live.count.lock().unwrap();
        if c.key != key {
            c.key = key.into();
            // Lo que ya se sabe de la persona vale para otra serie del mismo.
            if c.exercise == exercise && let Some(x) = &mut c.coach {
                x.restart();
            } else {
                (c.exercise, c.coach) = (exercise.into(), Coach::new(exercise));
            }
        }
        c.run = run;
        c.asked = Some(Instant::now());
        c.record = record.then(|| app.dir.join("grabaciones").join(format!("{}-{}.jsonl", chrono::Local::now().format("%Y-%m-%d"), camera.id.chars().filter(char::is_ascii_alphanumeric).take(8).collect::<String>())));
        on |= on_now;
        if on_now && best.is_none() && let Some(x) = c.coach.as_ref().filter(|x| x.seen.is_some_and(|t| clock() - t < 2.0)) {
            best = Some(json!({ "state": "on", "n": x.n, "hold": x.hold, "ready": x.ready, "fault": x.fault, "faults": x.faults }));
        }
    }
    Ok(best.unwrap_or_else(|| json!({ "state": if on { "unseen" } else { "opening" }, "n": 0 })))
}

/// Segundos desde que se abrió el programa.
fn clock() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Cambia entre la trasera y la delantera.
pub fn flip(app: &App, id: &str) -> Cmd<()> {
    post(app, id, "/lado")
}

/// `once`: un cuarto de vuelta, y se queda así. `auto`: manda el sensor del móvil. `keep`: deja de mandar, tal como está.
pub fn turn(app: &App, id: &str, how: &str) -> Cmd<()> {
    if app.cameras.versions.lock().unwrap().get(id).is_some_and(|v| *v < 5) {
        return Err("Actualiza antes K-Cámara en ese móvil.".into());
    }
    match how {
        "once" => post(app, id, "/gira"),
        "auto" => post(app, id, "/gira-solo"),
        // El móvil no tiene orden para esto: una vuelta entera lo deja fijo donde estaba.
        "keep" => (0..4).try_for_each(|_| post(app, id, "/gira")),
        _ => Err("ese giro no existe".into()),
    }
}

/// Una orden para el móvil.
fn post(app: &App, id: &str, path: &str) -> Cmd<()> {
    let c = app.cameras.get(id).ok_or("esa cámara no existe")?;
    let send = || -> Result<()> {
        let mut s = TcpStream::connect_timeout(&(c.addr, PORT).into(), Duration::from_secs(2))?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(s, "POST {path} HTTP/1.1\r\nHost: {}:{PORT}\r\nX-Camara: 1\r\n\r\n", c.addr)?;
        let mut b = [0; 12];
        s.read_exact(&mut b)?;
        if &b[9..12] == b"204" { Ok(()) } else { bail!("no ha querido") }
    };
    send().map_err(|_| "El móvil no responde.".into())
}

/// Se ocupa de una cámara mientras alguien la quiera.
fn work(handle: &AppHandle, live: &Live, id: &str) {
    let app = handle.state::<App>();
    loop {
        while live.wanted() {
            let Some(c) = app.cameras.get(id) else { break };
            {
                let mut v = live.view.lock().unwrap();
                if v.stage != Stage::Lost { v.stage = Stage::Opening }
            }
            if let Err(e) = app.cameras.finder().and_then(|f| session(live, c.addr, f, app.cameras.people().filter(|_| c.covers("escritorio")), &app.cameras, c.place == "escritorio")) {
                eprintln!("cámara {}: {e:#}", c.name);
                let mut v = live.view.lock().unwrap();
                v.stage = Stage::Lost;
                v.pose = None;
                v.walking = None;
                drop(v);
                if live.wanted() && let Ok(l) = search(None) {
                    moved(&app, &l);
                }
            }
        }
        // Puede haberla pedido alguien justo ahora: se mira y se suelta de una vez.
        let mut u = live.until.lock().unwrap();
        if u.is_none_or(|t| t <= Instant::now()) || app.cameras.get(id).is_none() {
            *u = None;
            let mut v = live.view.lock().unwrap();
            v.stage = Stage::Off;
            v.pose = None;
            v.walking = None;
            v.chair = None;
            v.looks.clear();
            *live.count.lock().unwrap() = Count::default();
            v.jpeg = Arc::default();
            return;
        }
    }
}

struct Shot {
    data: Value,
    jpeg: Vec<u8>,
}

fn read_shot(r: &mut impl Read) -> Result<Shot> {
    let mut part = |max: usize| -> Result<Vec<u8>> {
        let mut n = [0; 4];
        r.read_exact(&mut n)?;
        let n = u32::from_be_bytes(n) as usize;
        if n > max {
            bail!("tamaño raro: {n}");
        }
        let mut b = vec![0; n];
        r.read_exact(&mut b)?;
        Ok(b)
    };
    Ok(Shot { data: serde_json::from_slice(&part(64 << 10)?)?, jpeg: part(4 << 20)? })
}

/// Conectada: acaba bien cuando ya nadie la quiere, y con error si se corta.
fn session(live: &Live, addr: Ipv4Addr, mut finder: Finder, people: Option<People>, all: &Cameras, only: bool) -> Result<()> {
    let mut s = TcpStream::connect_timeout(&(addr, PORT).into(), Duration::from_secs(3))?;
    s.set_nodelay(true)?;
    // Encender la cámara del móvil tarda.
    s.set_read_timeout(Some(Duration::from_secs(9)))?;
    write!(s, "GET /crudo?fps={FPS} HTTP/1.1\r\nHost: {addr}:{PORT}\r\n\r\n")?;
    let mut r = BufReader::with_capacity(64 << 10, s.try_clone()?);
    let mut head = vec![];
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0];
        r.read_exact(&mut b)?;
        head.push(b[0]);
        if head.len() > 4096 {
            bail!("no es K-Cámara");
        }
    }
    if !head.starts_with(b"HTTP/1.1 200") {
        bail!("no deja verla");
    }
    // Uno lee sin parar y el otro calcula: si no da tiempo, se salta las viejas.
    let slot = (Mutex::new((None::<Shot>, None::<anyhow::Error>)), Condvar::new());
    std::thread::scope(|t| {
        t.spawn(|| loop {
            let got = read_shot(&mut r);
            let mut x = slot.0.lock().unwrap();
            let end = got.is_err();
            match got {
                Ok(v) => x.0 = Some(v),
                Err(e) => x.1 = Some(e),
            }
            slot.1.notify_one();
            if end {
                return;
            }
        });
        let res = watch(live, &slot, &mut finder, people.as_ref(), all, only);
        // Cerrar así le dice al móvil que hemos terminado, y despierta al que lee.
        let _ = s.shutdown(Shutdown::Both);
        res
    })
}

/// La última foto de una cámara (o su error), con el aviso de que hay otra.
type Slot = (Mutex<(Option<Shot>, Option<anyhow::Error>)>, Condvar);

fn watch(live: &Live, slot: &Slot, finder: &mut Finder, people: Option<&People>, all: &Cameras, only: bool) -> Result<()> {
    let mut looked = None::<Instant>;
    let (mut smooth, mut steps) = (Smooth::default(), Steps::default());
    let (mut last, mut seen, mut from, mut turn) = (0, 0, Instant::now(), 0u32);
    let (mut deep, mut slow) = (false, 0);
    while live.wanted() {
        let shot = {
            let x = slot.0.lock().unwrap();
            let (mut x, _) = slot.1.wait_timeout_while(x, Duration::from_millis(200), |x| x.0.is_none() && x.1.is_none()).unwrap();
            match (x.0.take(), x.1.take()) {
                (_, Some(e)) => return Err(e),
                (Some(s), None) => s,
                (None, None) => continue,
            }
        };
        let t = Instant::now();
        let img = Image::jpeg(&shot.jpeg).map_err(|e| anyhow!("imagen: {e:#}"))?;
        let (taken, sent) = (shot.data["captura"].as_i64().unwrap_or(0), shot.data["salida"].as_i64().unwrap_or(0));
        // Sin nadie delante, buscar cuesta más que seguir: con mirar dos veces por segundo basta.
        let wide = img.w as f32 / img.h as f32;
        let empty = live.view.lock().unwrap().pose.is_none();
        // En la del escritorio el esqueleto solo se saca para enseñarlo.
        let idle = only && live.shown.lock().unwrap().is_none_or(|t| t.elapsed() > Duration::from_secs(3));
        // Los ejercicios que se cuentan en 3D, y la silla cuando alguien la está viendo (los de siempre, ahí, no ven el cuerpo),
        // con los modelos de la gráfica; lo demás, y mientras cargan, con los de siempre.
        let (solid, deep_count, record) = {
            let c = live.count.lock().unwrap();
            let asked = c.asked.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
            let (deep, record) = (asked && coach::solid(&c.exercise), c.record.clone().filter(|_| asked));
            (only && !idle || deep || record.is_some(), deep, record)
        };
        let mut joints = None;
        let mut body3 = None;
        if let Some(s) = solid.then(|| all.solid.get(true)).flatten() {
            let t = Instant::now();
            match s.find(&img) {
                Ok(x) => {
                    slow = if t.elapsed() > SLOW { slow + 1 } else { 0 };
                    joints = x.as_ref().map(|x| moves::solid(&x.joints));
                    body3 = Some(x.map(|x| x.points));
                    if slow >= 5 {
                        all.solid.fail("la gráfica va lenta");
                        slow = 0;
                    }
                }
                Err(e) => all.solid.fail(&format!("{e:#}")),
            }
        }
        if deep != body3.is_some() {
            // Los puntos de unos y otros no caen justo en el mismo sitio.
            (deep, smooth) = (body3.is_some(), Smooth::default());
        }
        let floor = live.floor.lock().unwrap().filter(|f| f.1.elapsed() < MOVED).map(|f| f.0).unwrap_or_default();
        // Sin haberle visto de pie no se sabe dónde está el suelo: mientras, los puntos de siempre.
        let plain = if record.is_some() || joints.is_some() && solid && (floor.down().is_none() || !deep_count) { finder.find(&img)? } else { None };
        let found = if let Some(p) = body3 { p } else if idle || empty && !finder.unsure() && turn % 8 != 0 { None } else { finder.find(&img)? };
        turn += 1;
        let pose = smooth.apply(found, (taken - last) as f32 / 1e9);
        last = taken;
        seen += 1;
        // En la silla no se ve el cuerpo entero: ahí se mira solo si hay alguien, y con una vez por segundo basta.
        if let Some(p) = people.filter(|_| looked.is_none_or(|t| t.elapsed() >= Duration::from_secs(1))) {
            looked = Some(Instant::now());
            let place = p.person(&img)?;
            // De pie junto a la mesa no es estar sentado. Sin los modelos, o si fallan, cuenta como que sí.
            let up = place.is_some_and(|b| all.seated.get(false).is_some_and(|s| match s.pose(&img, b) {
                Ok(x) => Legs::of(&moves::solid(&x.joints)).standing(),
                Err(e) => {
                    all.seated.fail(&format!("{e:#}"));
                    false
                }
            }));
            let someone = place.is_some() && !up;
            let mut v = live.view.lock().unwrap();
            v.chair = Some(someone);
            v.looks.push(someone);
            if v.looks.len() > 10 {
                v.looks.remove(0);
            }
        }
        let body = pose.map(|p| p.map(|p| [p.x, p.y, p.seen]));
        steps.feed(taken as f64 / 1e9, body.as_ref(), wide);
        {
            let mut c = live.count.lock().unwrap();
            let (run, now) = (c.run, clock());
            if let Some(x) = &mut c.coach {
                if let Some(s) = joints.as_ref().filter(|_| !deep_count) {
                    // Grabando uno que aún no se mira en 3D: cuenta como siempre, y de paso aprende dónde está el suelo.
                    x.floor = floor;
                    x.floor.learn(&Legs::of(s));
                    if x.floor != floor {
                        *live.floor.lock().unwrap() = Some((x.floor, Instant::now()));
                    }
                    x.feed(now, plain.map(|p| p.map(|p| [p.x, p.y, p.seen])).as_ref(), wide, run);
                } else if let Some(s) = &joints {
                    if x.floor.down().is_none() {
                        x.floor = floor;
                    }
                    if !x.feed_solid(now, s, run) {
                        x.feed(now, plain.map(|p| p.map(|p| [p.x, p.y, p.seen])).as_ref(), wide, run);
                    } else if x.floor != floor {
                        *live.floor.lock().unwrap() = Some((x.floor, Instant::now()));
                    }
                } else {
                    x.feed(now, body.as_ref(), wide, run);
                }
            }
        }
        if let Some(path) = record {
            let c = live.count.lock().unwrap();
            let line = json!({ "t": taken as f64 / 1e9, "exercise": c.exercise, "key": c.key, "run": c.run, "wide": wide, "solid": joints.map(|s| s.to_vec()), "image": plain.map(|p| p.map(|p| [p.x, p.y, p.seen]).to_vec()),
                "n": c.coach.as_ref().map(|x| x.n), "faults": c.coach.as_ref().map(|x| x.faults), "fault": c.coach.as_ref().map(|x| x.fault), "hold": c.coach.as_ref().map(|x| x.hold) });
            drop(c);
            let write = || -> std::io::Result<()> {
                std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
                writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&path)?, "{line}")
            };
            if let Err(e) = write() {
                eprintln!("grabar puntos: {e}");
            }
        }
        let mut v = live.view.lock().unwrap();
        if from.elapsed() >= Duration::from_secs(1) {
            v.fps = seen as f32 / from.elapsed().as_secs_f32();
            (seen, from) = (0, Instant::now());
        }
        v.n += 1;
        v.stage = Stage::On;
        v.pose = pose;
        v.walking = steps.walking();
        v.jpeg = Arc::new(shot.jpeg);
        v.mirror = shot.data["espejo"] == true;
        v.turned = shot.data["giroFijo"] == true;
        v.delay = (sent - taken) as f32 / 1e6 + t.elapsed().as_secs_f32() * 1e3;
        v.battery = shot.data["carga"].as_i64().unwrap_or(0);
        v.heat = shot.data["grados"].as_f64().unwrap_or(0.0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_phone_sends() {
        let mut b = vec![0, 0, 0, 13];
        b.extend(br#"{"captura":5}"#);
        b.extend([0, 0, 0, 2, 7, 8]);
        let s = read_shot(&mut &b[..]).unwrap();
        assert_eq!((s.data["captura"].as_i64(), s.jpeg), (Some(5), vec![7, 8]));
        assert!(read_shot(&mut &b[..10]).is_err(), "a medias");
        assert!(read_shot(&mut &[0xff; 8][..]).is_err(), "no reserva lo que le digan");
    }

    #[test]
    fn the_chair_is_seen_in_seconds() {
        use sitting::Chair::*;
        let mut w = Watch::default();
        assert!(w.says(1000) == Unknown && w.wants(1000, 0), "lo primero, mirar");
        w.saw(1000, true);
        assert_eq!(w.says(1001), Taken);
        assert!(!w.wants(1005, 0) && w.wants(1005, 5), "tocando el PC, descansa; si para, mira");
        assert!(w.wants(1031, 0), "aunque lo toque, de vez en cuando");
        (1006..1009).for_each(|t| w.saw(t, false));
        assert_eq!(w.says(1009), Taken, "tres fallos seguidos pueden ser casualidad");
        w.saw(1009, false);
        assert_eq!(w.says(1010), Empty(10), "desde la última vez que se le vio");
        assert!(w.wants(1200, 200) && !w.wants(2000, 1000) && w.wants(2000, 1), "espera a que vuelva, pero no toda la noche");
        assert_eq!(w.says(9000), Empty(8000));
        w.saw(9000, true);
        w.saw(9001, false);
        w.saw(9002, true);
        assert_eq!(w.says(9002), Empty(8002), "verle una vez suelta es una sombra o una luz");
        (9003..9005).for_each(|t| w.saw(t, true));
        assert_eq!(w.says(9005), Taken, "tres seguidas, sí");
        assert_eq!(w.says(9005 + SILENT), Unknown, "si la cámara se calla, no se inventa nada");
    }
}
