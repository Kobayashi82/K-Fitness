pub mod hands;
pub mod protocol;
pub mod scale;
pub mod treadmill;

/// Cada cuánto se empieza de nuevo una búsqueda por Bluetooth. Si se apaga y se enciende, o el PC se suspende, Windows deja
/// de buscar sin decirlo, y no se encontraría nada hasta volver a abrir el programa.
const AGAIN: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// Dónde apunta el programa lo que falla. Sin ponerlo, a la consola.
pub static LOG: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

fn log(text: &str) {
    match LOG.get() {
        Some(write) => write(text),
        None => eprintln!("{text}"),
    }
}
