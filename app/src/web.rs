//! La misma interfaz en el navegador, servida desde el PC.
//!
//! Abierta a la red de casa, sin contraseña (decisión del usuario: está detrás de CG-NAT). Desde fuera se entra por
//! el VPS, con Authelia delante y WireGuard.

use std::net::{IpAddr, Ipv4Addr};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Request, State},
    http::{HeaderMap, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::Value;
use tauri::AppHandle;

pub const PORT: u16 = 7110;
const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'self'";

/// Evita que otra web abierta en el navegador se haga pasar por esta (DNS rebinding): se entra por IP, por el nombre
/// del equipo en la red o con el dominio que pone Authelia, que añade el usuario.
fn allowed(headers: &HeaderMap) -> bool {
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("");
    let host = text("host").rsplit_once(':').map_or(text("host"), |(h, _)| h);
    !text("remote-user").is_empty() || (!host.is_empty() && (!host.contains('.') || host.parse::<IpAddr>().is_ok()))
}

async fn guard(req: Request, next: Next) -> Response {
    if allowed(req.headers()) { next.run(req).await } else { StatusCode::FORBIDDEN.into_response() }
}

/// Las órdenes van siempre por POST y en JSON: otra página no puede enviarlas sin permiso del navegador.
async fn api(State(app): State<AppHandle>, Path(cmd): Path<String>, Json(args): Json<Value>) -> Response {
    let res = tokio::task::spawn_blocking(move || crate::run(&app, &cmd, &args)).await;
    match res {
        Ok(Ok(v)) => ([(header::CACHE_CONTROL, "no-store")], Json(v)).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, e).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn voice(State(app): State<AppHandle>, Path((voice, file)): Path<(String, String)>) -> Response {
    use tauri::Manager;
    let Some(name) = file.strip_suffix(".mp3").map(str::to_string) else { return StatusCode::NOT_FOUND.into_response() };
    let res = tokio::task::spawn_blocking(move || crate::voice::clip(&app.state::<crate::App>(), &voice, &name)).await;
    match res {
        Ok(Ok(data)) => ([(header::CONTENT_TYPE, "audio/mpeg"), (header::CACHE_CONTROL, "no-cache")], data).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn asset(State(app): State<AppHandle>, uri: Uri) -> Response {
    let path = if uri.path() == "/" { "/index.html" } else { uri.path() };
    // Los nombres de `assets` cambian con cada versión; lo demás se comprueba siempre.
    let cache = if path.starts_with("/assets/") { "max-age=31536000, immutable" } else { "no-cache" };
    match app.asset_resolver().get(path.to_string()) {
        // Tauri devuelve `index.html` para lo que no existe.
        Some(a) if path == "/index.html" || a.mime_type != "text/html" => Response::builder()
            .header(header::CONTENT_TYPE, a.mime_type)
            .header(header::CACHE_CONTROL, cache)
            .header(header::CONTENT_SECURITY_POLICY, CSP)
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .body(Body::from(a.bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

pub async fn serve(app: AppHandle) {
    let router = Router::new().route("/api/{cmd}", post(api)).route("/voz/{voice}/{file}", get(voice)).fallback(asset).layer(middleware::from_fn(guard)).with_state(app);
    let res = match tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).await {
        Ok(l) => axum::serve(l, router).await,
        Err(e) => Err(e),
    };
    if let Err(e) = res {
        eprintln!("la web no está disponible: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(headers: &[(&'static str, &str)]) -> bool {
        allowed(&headers.iter().map(|(k, v)| (k.parse().unwrap(), v.parse().unwrap())).collect())
    }

    #[test]
    fn no_rebinding() {
        assert!(check(&[("host", "localhost:7110")]));
        assert!(check(&[("host", "192.168.1.150:7110")]));
        assert!(check(&[("host", "padre:7110")]));
        assert!(check(&[("host", "fitness.example"), ("remote-user", "a")]));
        assert!(!check(&[("host", "malo.example:7110")]));
        assert!(!check(&[]));
    }
}
