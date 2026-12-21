//! Caminar juntos: envía la tarjeta cuando cambia algo y se queda esperando las de los demás.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::{Result, anyhow};
use chrono::Utc;
use kfitness_core::{
    db,
    progress,
    share::{self, Friend, Group, Share},
    walk,
};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use crate::App;

/// Aunque no cambie nada, para que se vea que sigo por aquí.
const EVERY: Duration = Duration::from_secs(15 * 60);
const MAX_REPLY: usize = 5_000_000;

pub struct Together {
    /// Algo ha cambiado: hay que volver a enviar la tarjeta a todos los grupos. Cuenta las veces.
    changed: watch::Sender<u64>,
    /// Lo de cada grupo, por su id.
    groups: Mutex<BTreeMap<String, View>>,
    /// Me han animado y aún no ha salido el aviso.
    cheered: AtomicBool,
    /// Ha llegado algo de alguien: cuenta las veces.
    received: watch::Sender<u64>,
}

impl Default for Together {
    fn default() -> Self {
        Self { changed: watch::channel(0).0, groups: Mutex::default(), cheered: AtomicBool::default(), received: watch::channel(0).0 }
    }
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct View {
    pub friends: Vec<Friend>,
    /// Las tarjetas como llegaron: lo demás se saca al pedirlo.
    #[serde(skip)]
    pub cards: Vec<Value>,
    /// Vacío si todo va bien.
    pub error: String,
    pub connected: bool,
    /// Cuándo contestó el servidor por última vez (milisegundos). Con varios grupos, el que va más atrasado.
    pub synced: i64,
}

impl Together {
    pub fn changed(&self) {
        self.changed.send_modify(|n| *n += 1);
    }

    /// Para enterarse de cada cambio mío.
    pub fn watch(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    /// Para enterarse de lo que llega de los demás.
    pub fn arrivals(&self) -> watch::Receiver<u64> {
        self.received.subscribe()
    }

    /// Todos los grupos juntos: cada persona una vez, con los grupos en que está.
    pub fn view(&self) -> View {
        let groups = self.groups.lock().unwrap();
        let mut out = View { connected: !groups.is_empty() && groups.values().all(|v| v.connected), synced: groups.values().map(|v| v.synced).min().unwrap_or(0), ..View::default() };
        for (id, v) in groups.iter() {
            for f in &v.friends {
                match out.friends.iter_mut().find(|x| x.id == f.id) {
                    Some(x) => x.groups.push(id.clone()),
                    None => out.friends.push(Friend { groups: vec![id.clone()], ..f.clone() }),
                }
            }
            for c in &v.cards {
                if !out.cards.iter().any(|x| x["id"] == c["id"]) {
                    out.cards.push(c.clone());
                }
            }
            if out.error.is_empty() {
                out.error.clone_from(&v.error);
            }
        }
        out.friends.sort_by_key(|f| f.name.to_lowercase());
        out
    }

    /// Lo de un grupo.
    pub fn group(&self, id: &str) -> View {
        self.groups.lock().unwrap().get(id).cloned().unwrap_or_default()
    }

    /// ¿Hay que avisar de un ánimo? Solo lo dice una vez.
    pub fn take_cheer(&self) -> bool {
        self.cheered.swap(false, Ordering::Relaxed)
    }

    fn fail(&self, group: &str, e: &anyhow::Error) {
        let mut g = self.groups.lock().unwrap();
        let v = g.entry(group.into()).or_default();
        v.connected = false;
        v.error = format!("{e:#}");
    }
}

/// Quién usa este PC: su id, su altura y lo que comparte con este grupo, con su tarjeta ya hecha.
struct Mine {
    user: i64,
    height_cm: f64,
    share: Share,
    group: Group,
    member: String,
    card: Value,
}

/// Lo mío para un grupo; `None` si el grupo ya no está (o no hay perfil).
fn mine(app: &App, group: &str) -> Result<Option<Mine>> {
    let db = app.db.lock().unwrap();
    let Some(user) = crate::active_user(&db)? else { return Ok(None) };
    let share = share::load(&db, user.id);
    let Some(g) = share.groups.iter().find(|g| g.id == group).cloned() else { return Ok(None) };
    let mut state = share::state(&db, user.id);
    let joined = state.join_groups(&share.groups);
    if joined || state.member.is_empty() {
        if state.member.is_empty() {
            state.member = db::random_hex(&db, 6)?;
        }
        share::save_state(&db, user.id, &state)?;
    }
    let card = share::card(&db, user.id, user.height_cm, &share, &g.what, &state)?;
    Ok(Some(Mine { user: user.id, height_cm: user.height_cm, share, group: g, member: state.member, card }))
}

/// Los grupos que hay ahora.
fn group_ids(app: &App) -> BTreeSet<String> {
    let db = app.db.lock().unwrap();
    let Ok(Some(user)) = crate::active_user(&db) else { return BTreeSet::new() };
    share::load(&db, user.id).groups.into_iter().map(|g| g.id).collect()
}

async fn call(http: &reqwest::Client, req: reqwest::RequestBuilder) -> Result<Value> {
    let mut r = http.execute(req.build()?).await.map_err(|e| anyhow!(if e.is_timeout() { "el servidor no contesta" } else { "no hay conexión con el servidor" }))?;
    let status = r.status();
    let mut data = Vec::new();
    while let Some(c) = r.chunk().await? {
        data.extend_from_slice(&c);
        if data.len() > MAX_REPLY {
            return Err(anyhow!("la respuesta es demasiado grande"));
        }
    }
    match status.as_u16() {
        200 => Ok(serde_json::from_slice(&data)?),
        404 => Err(anyhow!("ese código de grupo no existe")),
        429 => Err(anyhow!("demasiados intentos: se volverá a probar dentro de un rato")),
        s => Err(anyhow!("el servidor ha contestado con un error ({s})")),
    }
}

/// Guarda lo que ha llegado a un grupo y devuelve la versión, si el servidor las numera.
fn receive(app: &App, m: &Mine, reply: &Value) -> Result<Option<i64>> {
    let db = app.db.lock().unwrap();
    // Se relee: un ánimo enviado mientras tanto no se puede perder.
    let mut state = share::state(&db, m.user);
    let before = state.cheers;
    let friends = share::receive(&reply["members"], &mut state);
    let cards = reply["members"].as_object().into_iter().flat_map(|m| m.values().cloned()).take(50).collect();
    app.together.groups.lock().unwrap().insert(m.group.id.clone(), View { friends, cards, error: String::new(), connected: true, synced: Utc::now().timestamp_millis() });
    // Los ánimos y los logros, con todos los grupos; el camino de Londres a Lanjarón, con el suyo.
    let all_friends = app.together.view().friends;
    if state.cheers > before && share::cheered(&state, &all_friends, Utc::now()).iter().any(|c| c.show) {
        app.together.cheered.store(true, Ordering::Relaxed);
    }
    let family = state.family_group(&m.share.groups).map(|g| app.together.group(&g.id).friends).unwrap_or_default();
    let today = kfitness_core::walk::today();
    let all = walk::all(&db, m.user)?;
    let mine = share::mine(&all, m.height_cm, &state, today);
    share::meet(&mut state, mine.fam_km, &family, today);
    share::record(&mut state, &mine, &walk::progress(&all), &share::active_days(&all, today), &all_friends, today);
    share::save_state(&db, m.user, &state)?;
    app.together.received.send_modify(|n| *n += 1);
    Ok(reply["rev"].as_i64())
}

/// Una tarea por grupo: cuando se añade uno, empieza la suya; cuando se quita, la suya borra mi tarjeta y acaba.
pub async fn run(app: AppHandle) {
    let st = app.state::<App>();
    let mut rx = st.together.changed.subscribe();
    let mut tasks: BTreeMap<String, tauri::async_runtime::JoinHandle<()>> = BTreeMap::new();
    loop {
        let ids = group_ids(&st);
        tasks.retain(|id, t| ids.contains(id) || !t.inner().is_finished());
        st.together.groups.lock().unwrap().retain(|id, _| ids.contains(id));
        for id in ids {
            if tasks.get(&id).is_none_or(|t| t.inner().is_finished()) {
                tasks.insert(id.clone(), tauri::async_runtime::spawn(group_task(app.clone(), id)));
            }
        }
        if rx.changed().await.is_err() {
            return;
        }
    }
}

async fn group_task(app: AppHandle, id: String) {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(70)).redirect(reqwest::redirect::Policy::none()).build().expect("cliente HTTP");
    let st = app.state::<App>();
    let mut rx = st.together.changed.subscribe();
    let mut left: Option<(String, String)> = None;
    let mut wait = 5;
    loop {
        match round(&http, &st, &id, &mut rx, &mut left).await {
            Ok(true) => wait = 5,
            // Ya no está: mi tarjeta se borra de ese grupo.
            Ok(false) => {
                if let Some((url, member)) = left.take() {
                    let _ = call(&http, http.delete(format!("{url}/{member}"))).await;
                }
                st.together.groups.lock().unwrap().remove(&id);
                return;
            }
            Err(e) => {
                st.together.fail(&id, &e);
                // Cada vez más espaciado, hasta 5 minutos: un código que no vale no se prueba sin parar.
                wait = (wait * 3).min(300);
                tokio::select! { _ = tokio::time::sleep(Duration::from_secs(wait)) => {}, _ = rx.changed() => {} }
            }
        }
    }
}

/// Envía la tarjeta al grupo y espera novedades hasta que haya que volver a enviarla. `false`: el grupo ya no está.
async fn round(http: &reqwest::Client, st: &App, id: &str, rx: &mut watch::Receiver<u64>, left: &mut Option<(String, String)>) -> Result<bool> {
    rx.borrow_and_update();
    let Some(m) = mine(st, id)? else { return Ok(false) };
    let (url, member) = (share::address(&m.group.code)?, m.member.clone());
    // He cambiado el código del grupo: mi tarjeta se borra del anterior.
    if let Some((old, who)) = left.take()
        && old != url
    {
        let _ = call(http, http.delete(format!("{old}/{who}"))).await;
    }
    let reply = call(http, http.put(format!("{url}/{member}")).json(&m.card)).await?;
    *left = Some((url.clone(), member));
    let mut rev = receive(st, &m, &reply)?;
    let until = tokio::time::Instant::now() + EVERY;
    loop {
        let news = async {
            match rev {
                Some(r) => call(http, http.get(format!("{url}?since={r}&wait=50"))).await,
                // Un servidor que no numera: se pregunta cada minuto.
                None => {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    call(http, http.get(&url)).await
                }
            }
        };
        tokio::select! {
            r = news => rev = receive(st, &m, &r?)?,
            _ = rx.changed() => return Ok(true),
            _ = tokio::time::sleep_until(until) => return Ok(true),
        }
    }
}

pub fn cheer(app: &App, to: &str) -> Result<()> {
    let db = app.db.lock().unwrap();
    let user = crate::active_user(&db)?.ok_or_else(|| anyhow!("no hay ningún perfil"))?;
    let mut state = share::state(&db, user.id);
    share::cheer(&mut state, to);
    share::save_state(&db, user.id, &state)?;
    drop(db);
    app.together.changed();
    Ok(())
}

pub fn close_cheers(app: &App) -> Result<()> {
    let db = app.db.lock().unwrap();
    let user = crate::active_user(&db)?.ok_or_else(|| anyhow!("no hay ningún perfil"))?;
    let mut state = share::state(&db, user.id);
    share::close_cheers(&mut state);
    share::save_state(&db, user.id, &state)
}

/// Todo lo que comparte una persona, al lado de lo mío.
pub fn friend(app: &App, user: i64, id: &str) -> Result<Value> {
    let card = app.together.view().cards.iter().find(|c| c["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(id))).cloned().ok_or_else(|| anyhow!("esa persona ya no está"))?;
    let db = app.db.lock().unwrap();
    let height = db::users(&db)?.into_iter().find(|u| u.id == user).ok_or_else(|| anyhow!("no hay ningún perfil"))?.height_cm;
    let (all, today) = (walk::all(&db, user)?, kfitness_core::walk::today());
    let state = share::state(&db, user);
    Ok(share::detail(&card, &share::weeks(&all, height, today), &share::last_days(&all, height, today, 84), &state.days_of(id), &progress::goals(&db, user, &all, today)?, state.start(), today))
}

/// Lo que se ve: las personas que no he ocultado, cada una con sus grupos visibles; y, para Ajustes, cada grupo con su
/// estado y toda su gente, también la oculta.
pub fn info(app: &App, user: i64) -> Value {
    let db = app.db.lock().unwrap();
    let (share, state) = (share::load(&db, user), share::state(&db, user));
    let height = db::users(&db).ok().and_then(|u| u.into_iter().find(|u| u.id == user)).map(|u| u.height_cm);
    let mine = height.and_then(|h| Some(share::mine(&walk::all(&db, user).ok()?, h, &state, kfitness_core::walk::today())));
    drop(db);
    let v = app.together.view();
    let friends: Vec<Friend> = v.friends.iter().filter(|f| share.shows(f)).map(|f| {
        let groups = f.groups.iter().filter(|g| share.groups.iter().any(|x| x.id == **g && x.shows(&f.id))).cloned().collect();
        Friend { groups, ..f.clone() }
    }).collect();
    let groups: Vec<Value> = share.groups.iter().map(|g| {
        let gv = app.together.group(&g.id);
        let people: Vec<Value> = gv.friends.iter().map(|f| json!({ "id": f.id, "name": f.name, "icon": f.icon, "photo": f.photo, "shown": g.shows(&f.id) })).collect();
        json!({ "id": g.id, "name": g.name, "hidden": g.hidden, "connected": gv.connected, "error": gv.error, "people": people })
    }).collect();
    let road = state.family_group(&share.groups).map(|g| g.id.clone());
    let family: Vec<String> = state.family_group(&share.groups).map(|g| app.together.group(&g.id).friends.iter().map(|f| f.id.clone()).collect()).unwrap_or_default();
    let total = crate::roads::total(&app.db.lock().unwrap(), user);
    let roads = crate::roads::view(&share, &state, &friends, &v.cards, &family, total);
    json!({ "offers": crate::newroute::offers(app, user), "mine": mine, "met": state.met, "road": road, "roads": roads, "icon": share.avatar(), "photo": share.photo(), "share": share, "groups": groups, "cheers": state.cheers, "cheered": share::cheered(&state, &friends, Utc::now()), "friends": friends, "error": v.error, "connected": v.connected, "synced": v.synced })
}

/// «Vuestra semana», el lunes: el duelo de la semana pasada, los km entre todos, cuánto os acercasteis en cada camino y los
/// logros de cada uno. Solo con la gente que veo. Sale de lo que ya llega en las tarjetas.
pub fn week(app: &App, user: i64) -> Result<Value> {
    let db = app.db.lock().unwrap();
    let (share, state) = (share::load(&db, user), share::state(&db, user));
    let height = db::users(&db)?.into_iter().find(|u| u.id == user).ok_or_else(|| anyhow!("no hay ningún perfil"))?.height_cm;
    let today = kfitness_core::walk::today();
    let all = walk::all(&db, user)?;
    let goals = progress::goals(&db, user, &all, today)?;
    let total = crate::roads::total(&db, user);
    drop(db);
    let monday = kfitness_core::menu::monday(today) - chrono::Days::new(7);
    let next = monday + chrono::Days::new(7);
    let in_week = |d: &Option<String>| d.as_ref().is_some_and(|d| *d >= monday.to_string() && *d < next.to_string());
    let mine = share::mine(&all, height, &state, today);
    let v = app.together.view();
    // La semana pasada empezó antes de empezar de cero: no hubo semana juntos, y no sale.
    let fresh = state.start().is_some_and(|s| monday < s);
    let people: Vec<Value> = v.friends.iter().filter(|f| !fresh && share.shows(f)).map(|f| {
        let card = v.cards.iter().find(|c| c["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(&f.id))).cloned().unwrap_or_default();
        let groups: Vec<&String> = f.groups.iter().filter(|g| share.groups.iter().any(|x| x.id == **g && x.shows(&f.id))).collect();
        let road = state.roads.get(&f.id).map(|r| {
            let p = r.progress(total);
            json!({ "to": r.to.name, "closer": mine.last_week_km + f.last_week_km.unwrap_or(0.0), "left": p.left, "phase": p.phase, "met": in_week(&r.met), "back": in_week(&r.back) })
        });
        json!({ "id": f.id, "name": f.name, "icon": f.icon, "photo": f.photo, "groups": groups, "km": f.last_week_km, "goals": share::their_goals_between(&card, &goals, monday, next), "road": road })
    }).collect();
    let my_goals: Vec<Value> = goals.iter().filter(|g| in_week(&g.date)).map(|g| json!({ "icon": g.icon, "title": g.title })).collect();
    let groups: Vec<Value> = share.groups.iter().filter(|g| !g.hidden).map(|g| json!({ "id": g.id, "name": g.name })).collect();
    Ok(json!({ "monday": monday.to_string(), "me": { "km": mine.last_week_km, "goals": my_goals, "icon": share.avatar(), "photo": share.photo() }, "people": people, "groups": groups }))
}
