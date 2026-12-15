//! La misma interfaz en el navegador, servida desde el PC.
//!
//! Abierta a la red de casa, sin contraseña (decisión del usuario: está detrás de CG-NAT). Desde fuera se entra por
//! el VPS, con WireGuard y Authelia delante. Authelia es la única protección (decisión del usuario): si se quita, la web
//! queda abierta.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::{
    Json, Router,
    body::Body,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::Value;
use tauri::AppHandle;

pub const PORT: u16 = 7110;
const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'self'";

/// ¿Desde este PC o desde la red de casa? Por WireGuard (10.x) se entra desde fuera: ahí no salen las imágenes de las cámaras.
fn at_home(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(a) if a.is_loopback() || (a.is_private() && a.octets()[0] != 10))
}

/// Las órdenes van siempre por POST y en JSON: otra página no puede enviarlas sin permiso del navegador.
async fn api(State(app): State<AppHandle>, Path(cmd): Path<String>, ConnectInfo(from): ConnectInfo<SocketAddr>, head: HeaderMap, Json(mut args): Json<Value>) -> Response {
    if let Some(a) = args.as_object_mut() {
        a.insert("outside".into(), (head.contains_key("x-forwarded-for") || !at_home(from.ip())).into());
    }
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

/// «… Android 6.0.1; Nexus 7 …»
fn old_android(agent: &str) -> bool {
    agent.split("Android ").nth(1).and_then(|v| v.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok()).is_some_and(|v| v < 10)
}

/// La app para los móviles que hacen de cámara. A los anteriores a Android 10 se les da la ligera, que es la que les vale.
async fn camera_app(uri: Uri, head: HeaderMap) -> Response {
    let agent = head.get(header::USER_AGENT).and_then(|a| a.to_str().ok()).unwrap_or("");
    let light = uri.path().contains("ligera") || old_android(agent);
    let read = tokio::task::spawn_blocking(move || crate::cameras::package().and_then(|p| std::fs::read(if light { p.2.with_file_name("K-Camara-ligera.apk") } else { p.2 }).ok())).await;
    match read {
        Ok(Some(b)) => ([(header::CONTENT_TYPE, "application/vnd.android.package-archive"), (header::CONTENT_DISPOSITION, "attachment; filename=\"K-Camara.apk\""), (header::CACHE_CONTROL, "no-cache")], b).into_response(),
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
    let router = Router::new().route("/api/{cmd}", post(api)).route("/voz/{voice}/{file}", get(voice)).route("/camara/K-Camara.apk", get(camera_app)).route("/camara/K-Camara-ligera.apk", get(camera_app)).fallback(asset).with_state(app);
    let res = match tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).await {
        Ok(l) => axum::serve(l, router.into_make_service_with_connect_info::<SocketAddr>()).await,
        Err(e) => Err(e),
    };
    if let Err(e) = res {
        eprintln!("la web no está disponible: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_phones_get_the_light_app() {
        assert!(old_android("Mozilla/5.0 (Linux; Android 6.0.1; Nexus 7 Build/MOB30X) AppleWebKit/537.36"));
        assert!(!old_android("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36") && !old_android("Mozilla/5.0 (Windows NT 10.0)"));
    }

    #[test]
    fn home_is_not_the_vpn() {
        assert!(at_home("127.0.0.1".parse().unwrap()) && at_home("192.168.1.72".parse().unwrap()));
        assert!(!at_home("10.0.0.1".parse().unwrap()) && !at_home("8.8.8.8".parse().unwrap()));
    }
}
