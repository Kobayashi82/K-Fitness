//! La misma interfaz en el navegador, servida desde el PC.
//!
//! Abierta a la red de casa, sin contraseña (decisión del usuario: está detrás de CG-NAT). Desde fuera se entra por
//! el VPS, con WireGuard y Authelia delante. Authelia es la única protección (decisión del usuario): si se quita, la web
//! queda abierta.

use std::net::Ipv4Addr;

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::Value;
use tauri::AppHandle;

pub const PORT: u16 = 7110;
const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'self'";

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

async fn map_tile(Path(path): Path<String>, uri: Uri) -> Response {
    match tokio::task::spawn_blocking(move || crate::maps::image(&path, uri.query().unwrap_or(""))).await {
        Ok(Some((b, kind))) => ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "max-age=604800")], b).into_response(),
        // Es lo normal fuera de la franja de la ruta: no es un error.
        _ => (StatusCode::NO_CONTENT, [(header::CACHE_CONTROL, "no-store")]).into_response(),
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

/// Todos los datos, para guardarlos. Importar no se puede desde la web.
async fn export(State(app): State<AppHandle>) -> Response {
    use tauri::Manager;
    match tokio::task::spawn_blocking(move || crate::backup::bytes(&app.state::<crate::App>())).await {
        Ok(Ok(b)) => (
            [(header::CONTENT_TYPE, "application/vnd.sqlite3".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}\"", crate::backup::name())), (header::CACHE_CONTROL, "no-store".to_string())],
            b,
        )
            .into_response(),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// El informe en PDF, para descargarlo: `?s=` lleva lo elegido (JSON).
async fn report(State(app): State<AppHandle>, uri: Uri) -> Response {
    let spec = uri.query().and_then(|q| q.strip_prefix("s=")).map(percent_decode).unwrap_or_default();
    match tokio::task::spawn_blocking(move || crate::pdf::make(&app, &spec)).await {
        Ok(Ok(b)) => ([(header::CONTENT_TYPE, "application/pdf".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}\"", crate::pdf::name())), (header::CACHE_CONTROL, "no-store".to_string())], b).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                out.push(std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(b'?'));
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Se queda con el puerto. Si está ocupado (al abrir una versión nueva, la de antes aún se está cerrando), insiste.
pub async fn listen(ip: Ipv4Addr, port: u16, what: &str) -> tokio::net::TcpListener {
    loop {
        match tokio::net::TcpListener::bind((ip, port)).await {
            Ok(l) => return l,
            Err(e) => log!("{what} no está disponible todavía: {e}"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
}

pub async fn serve(app: AppHandle) {
    let router = Router::new().route("/api/{cmd}", post(api)).route("/voz/{voice}/{file}", get(voice)).route("/mapa/{*path}", get(map_tile)).route("/camara/K-Camara.apk", get(camera_app)).route("/camara/K-Camara-ligera.apk", get(camera_app)).route("/datos/exportar", get(export)).route("/informe.pdf", get(report)).fallback(asset).with_state(app);
    // KFITNESS_PORT: para una copia de pruebas, con la de verdad abierta.
    let port = std::env::var("KFITNESS_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
    if let Err(e) = axum::serve(listen(Ipv4Addr::UNSPECIFIED, port, "la web").await, router).await {
        log!("la web se ha parado: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_what_comes_in_the_address() {
        assert_eq!(percent_decode("%7B%22a%22%3A1%7D+%C3%B1"), "{\"a\":1} ñ");
        assert_eq!(percent_decode("%1ñ %zz %4"), "?\u{fffd} ? %4", "lo que no se entiende no rompe nada");
    }

    #[test]
    fn old_phones_get_the_light_app() {
        assert!(old_android("Mozilla/5.0 (Linux; Android 6.0.1; Nexus 7 Build/MOB30X) AppleWebKit/537.36"));
        assert!(!old_android("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36") && !old_android("Mozilla/5.0 (Windows NT 10.0)"));
    }
}
