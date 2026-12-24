//! Lo que falla, apuntado en `kfitness.log` (en la carpeta de los datos): el programa no tiene consola, y los avisos se
//! perdían.
//!
//! Lo mismo no se repite en una hora: una cámara apagada se intenta cada pocos segundos. Al pasar de 1 MB se empieza otro y
//! queda el anterior, `kfitness.log.1`.

use std::{
    collections::HashMap,
    io::Write,
    panic::AssertUnwindSafe,
    path::{Path, PathBuf},
    sync::{LazyLock, OnceLock},
    time::{Duration, Instant},
};

use parking_lot::Mutex;

const MAX: u64 = 1_000_000;
const AGAIN: Duration = Duration::from_secs(3600);

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// Lo dicho hace poco.
#[derive(Default)]
struct Said(HashMap<String, Instant>);

impl Said {
    /// ¿Es nuevo, o de hace más de una hora?
    fn is_new(&mut self, text: &str, now: Instant) -> bool {
        self.0.retain(|_, t| now.duration_since(*t) < AGAIN);
        if self.0.len() > 500 {
            self.0.clear();
        }
        if self.0.contains_key(text) {
            return false;
        }
        self.0.insert(text.into(), now);
        true
    }
}

/// `log!("no se pudo guardar: {e:#}")`
macro_rules! log {
    ($($t:tt)*) => { $crate::log::write(&format!($($t)*)) };
}

pub fn write(text: &str) {
    static SAID: LazyLock<Mutex<Said>> = LazyLock::new(Mutex::default);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    #[cfg(debug_assertions)]
    std::eprintln!("{text}");
    // El cerrojo, hasta el final: así no se mezclan dos líneas.
    let mut said = SAID.lock();
    if let Some(file) = FILE.get()
        && said.is_new(&text, Instant::now())
    {
        // Si no se puede apuntar, no hay a quién decírselo.
        let _ = append(file, &format!("{}  {text}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S")));
    }
}

fn append(file: &Path, line: &str) -> std::io::Result<()> {
    if std::fs::metadata(file).is_ok_and(|m| m.len() > MAX) {
        std::fs::rename(file, file.with_extension("log.1"))?;
    }
    std::fs::OpenOptions::new().create(true).append(true).open(file)?.write_all(line.as_bytes())
}

/// Desde aquí, todo queda apuntado: también lo de los aparatos y los fallos internos, con el sitio del código. Cada vez que se
/// abre, una línea: separa lo de una vez y lo de otra.
pub fn start(dir: &Path) {
    let _ = FILE.set(dir.join("kfitness.log"));
    let _ = kfitness_devices::LOG.set(write);
    std::panic::set_hook(Box::new(|p| write(&format!("fallo interno: {p}"))));
    write(concat!("abierto, versión ", env!("CARGO_PKG_VERSION")));
}

/// Hace `f`; si se rompe por dentro, queda apuntado y quien llama sigue. Para lo que está siempre en marcha: un fallo suelto
/// no puede dejar el programa sin avisos, sin despertador o sin cinta hasta que se vuelva a abrir.
pub fn guard(f: impl FnOnce()) {
    let _ = std::panic::catch_unwind(AssertUnwindSafe(f));
}

/// Lo mismo para algo que tarda, en su propia tarea: si se rompe, un error normal, y quien espera se entera.
pub async fn guarded<T: Send + 'static>(f: impl Future<Output = anyhow::Result<T>> + Send + 'static) -> anyhow::Result<T> {
    tauri::async_runtime::spawn(f).await.unwrap_or_else(|_| Err(anyhow::anyhow!("algo ha fallado por dentro; prueba otra vez")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_is_said_once_an_hour() {
        let (mut s, t) = (Said::default(), Instant::now());
        assert!(s.is_new("cámara", t) && !s.is_new("cámara", t + Duration::from_secs(60)));
        assert!(s.is_new("cinta", t + Duration::from_secs(60)));
        assert!(s.is_new("cámara", t + AGAIN));
    }

    #[test]
    fn a_big_one_is_put_aside() {
        let dir = std::env::temp_dir().join(format!("kfitness-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("kfitness.log");
        std::fs::write(&file, vec![b'x'; MAX as usize + 1]).unwrap();
        append(&file, "uno\n").unwrap();
        append(&file, "dos\n").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "uno\ndos\n");
        assert_eq!(std::fs::metadata(dir.join("kfitness.log.1")).unwrap().len(), MAX + 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failure_does_not_block_the_rest() {
        let m = Mutex::new(1);
        guard(|| {
            let _g = m.lock();
            panic!("a propósito, para la prueba");
        });
        assert_eq!(*m.lock(), 1, "el cerrojo sigue sirviendo");
    }
}
