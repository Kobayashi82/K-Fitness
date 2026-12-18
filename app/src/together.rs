//! Caminar juntos: envía la tarjeta cuando cambia algo y se queda esperando las de los demás.

use std::{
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
    share::{self, Friend, Share},
    walk,
};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;

use crate::App;

/// Aunque no cambie nada, para que se vea que sigo por aquí.
const EVERY: Duration = Duration::from_secs(15 * 60);
const MAX_REPLY: usize = 5_000_000;

#[derive(Default)]
pub struct Together {
    /// Algo ha cambiado: hay que volver a enviar la tarjeta.
    changed: Notify,
    view: Mutex<View>,
    /// Me han animado y aún no ha salido el aviso.
    cheered: AtomicBool,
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
}

impl Together {
    pub fn changed(&self) {
        self.changed.notify_one();
    }

    pub fn view(&self) -> View {
        self.view.lock().unwrap().clone()
    }

    /// ¿Hay que avisar de un ánimo? Solo lo dice una vez.
    pub fn take_cheer(&self) -> bool {
        self.cheered.swap(false, Ordering::Relaxed)
    }

    fn fail(&self, e: &anyhow::Error) {
        let mut v = self.view.lock().unwrap();
        v.connected = false;
        v.error = format!("{e:#}");
    }
}

/// Quién usa este PC: su id, su altura y lo que comparte, con su tarjeta ya hecha.
struct Mine {
    user: i64,
    height_cm: f64,
    share: Share,
    member: String,
    card: Value,
}

fn mine(app: &App) -> Result<Option<Mine>> {
    let db = app.db.lock().unwrap();
    let Some(user) = crate::active_user(&db)? else { return Ok(None) };
    let share = share::load(&db, user.id);
    if !share.enabled {
        return Ok(None);
    }
    let mut state = share::state(&db, user.id);
    let joined = state.join(&share.code);
    if joined || state.member.is_empty() {
        if state.member.is_empty() {
            state.member = db::random_hex(&db, 6)?;
        }
        share::save_state(&db, user.id, &state)?;
    }
    let card = share::card(&db, user.id, user.height_cm, &share, &state)?;
    Ok(Some(Mine { user: user.id, height_cm: user.height_cm, share, member: state.member, card }))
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
        404 => Err(anyhow!("ese código de familia no existe")),
        429 => Err(anyhow!("demasiados intentos: se volverá a probar dentro de un rato")),
        s => Err(anyhow!("el servidor ha contestado con un error ({s})")),
    }
}

/// Guarda lo que ha llegado y devuelve la versión, si el servidor las numera.
fn receive(app: &App, m: &Mine, reply: &Value) -> Result<Option<i64>> {
    let db = app.db.lock().unwrap();
    // Se relee: un ánimo enviado mientras tanto no se puede perder.
    let mut state = share::state(&db, m.user);
    let before = state.cheers;
    let friends = share::receive(&reply["members"], &mut state);
    if state.cheers > before && share::cheered(&state, &friends, Utc::now()).iter().any(|c| c.show) {
        app.together.cheered.store(true, Ordering::Relaxed);
    }
    let today = kfitness_core::walk::today();
    let all = walk::all(&db, m.user)?;
    let mine = share::mine(&all, m.height_cm, &state, today);
    share::meet(&mut state, mine.fam_km, &friends, today);
    share::record(&mut state, &mine, &walk::progress(&all), &share::active_days(&all, today), &friends, today);
    share::save_state(&db, m.user, &state)?;
    drop(db);
    *app.together.view.lock().unwrap() = View { friends, cards: reply["members"].as_object().into_iter().flat_map(|m| m.values().cloned()).take(50).collect(), error: String::new(), connected: true };
    Ok(reply["rev"].as_i64())
}

pub async fn run(app: AppHandle) {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(70)).redirect(reqwest::redirect::Policy::none()).build().expect("cliente HTTP");
    let st = app.state::<App>();
    let mut left: Option<(String, String)> = None;
    let mut wait = 5;
    loop {
        match round(&http, &st, &mut left).await {
            Ok(()) => wait = 5,
            Err(e) => {
                st.together.fail(&e);
                // Cada vez más espaciado, hasta 5 minutos: un código que no vale no se prueba sin parar.
                wait = (wait * 3).min(300);
                tokio::select! { _ = tokio::time::sleep(Duration::from_secs(wait)) => {}, _ = st.together.changed.notified() => {} }
            }
        }
    }
}

/// Envía la tarjeta y espera novedades hasta que haya que volver a enviarla.
async fn round(http: &reqwest::Client, st: &App, left: &mut Option<(String, String)>) -> Result<()> {
    let m = mine(st)?;
    let here = m.as_ref().map(|m| Ok::<_, anyhow::Error>((share::address(&m.share.code)?, m.member.clone()))).transpose()?;
    // Lo he apagado o he cambiado de familia: mi tarjeta se borra de la anterior.
    if *left != here
        && let Some((url, member)) = left.take()
    {
        let _ = call(http, http.delete(format!("{url}/{member}"))).await;
    }
    let (Some(m), Some((url, member))) = (m, here) else {
        *st.together.view.lock().unwrap() = View::default();
        st.together.changed.notified().await;
        return Ok(());
    };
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
            _ = st.together.changed.notified() => return Ok(()),
            _ = tokio::time::sleep_until(until) => return Ok(()),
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
    let card = app.together.view.lock().unwrap().cards.iter().find(|c| c["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(id))).cloned().ok_or_else(|| anyhow!("esa persona ya no está"))?;
    let db = app.db.lock().unwrap();
    let height = db::users(&db)?.into_iter().find(|u| u.id == user).ok_or_else(|| anyhow!("no hay ningún perfil"))?.height_cm;
    let (all, today) = (walk::all(&db, user)?, kfitness_core::walk::today());
    let kept = share::state(&db, user).days_of(id);
    Ok(share::detail(&card, &share::weeks(&all, height, today), &share::last_days(&all, height, today, 84), &kept, &progress::goals(&db, user, &all, today)?, today))
}

pub fn info(app: &App, user: i64) -> Value {
    let db = app.db.lock().unwrap();
    let (share, state) = (share::load(&db, user), share::state(&db, user));
    let height = db::users(&db).ok().and_then(|u| u.into_iter().find(|u| u.id == user)).map(|u| u.height_cm);
    let mine = height.and_then(|h| Some(share::mine(&walk::all(&db, user).ok()?, h, &state, kfitness_core::walk::today())));
    drop(db);
    let v = app.together.view();
    json!({ "offers": crate::newroute::offers(app, user), "mine": mine, "met": state.met, "icon": share.avatar(), "photo": share.photo(), "share": share, "cheers": state.cheers, "cheered": share::cheered(&state, &v.friends, Utc::now()), "friends": v.friends, "error": v.error, "connected": v.connected })
}
