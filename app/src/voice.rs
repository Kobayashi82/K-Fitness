//! La voz de las sesiones: frases ya grabadas con Libra (scripts/voz.py), cada voz en su carpeta.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use kfitness_core::settings;
use serde::{Deserialize, Serialize};

use crate::App;

/// En vez de una carpeta: cada sesión, una de las grabadas. Igual que `AL_AZAR` en ui/src/voz-logica.ts.
const RANDOM: &str = "*";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Voice {
    /// Carpeta elegida, o `RANDOM`; vacía, sin voz.
    pub voz: String,
    /// Las que hay grabadas.
    #[serde(default)]
    pub voces: Vec<String>,
    /// Cuánto anima: 0, lo justo; 1, normal; 2, mucho.
    pub nivel: u8,
    pub contar: bool,
    pub volumen: u8,
    /// Mientras habla, en el PC, lo demás que suena baja.
    #[serde(default = "yes")]
    pub bajar: bool,
    /// A cuánto se queda lo demás, en %.
    #[serde(default = "thirty")]
    pub bajada: u8,
}

fn yes() -> bool {
    true
}

fn thirty() -> u8 {
    30
}

pub fn load(app: &App) -> Voice {
    let saved = settings::text(&app.db.lock().unwrap(), "voice").and_then(|s| serde_json::from_str(&s).ok());
    let mut v = saved.unwrap_or(Voice { voz: String::new(), voces: vec![], nivel: 1, contar: true, volumen: 100, bajar: true, bajada: thirty() });
    v.voces = std::fs::read_dir(app.dir.join("voz")).into_iter().flatten().flatten().filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
    v.voces.sort();
    if !valid(&v.voz, &v.voces) {
        v.voz.clear();
    }
    v
}

fn valid(voice: &str, recorded: &[String]) -> bool {
    if voice == RANDOM { !recorded.is_empty() } else { recorded.iter().any(|r| r == voice) }
}

pub fn save(app: &App, mut v: Voice) -> Result<()> {
    if v.nivel > 2 || v.volumen > 100 || !(5..=80).contains(&v.bajada) || !(v.voz.is_empty() || valid(&v.voz, &load(app).voces)) {
        return Err(anyhow!("esos ajustes de voz no son válidos"));
    }
    v.voces.clear();
    settings::set_text(&app.db.lock().unwrap(), "voice", &serde_json::to_string(&v)?)
}

/// Ruta de una frase. Solo nombres simples: nada que salga de la carpeta de las voces.
fn path(app: &App, voice: &str, name: &str) -> Option<PathBuf> {
    let plain = |s: &str, extra: &str| !s.is_empty() && s.len() <= 60 && s.chars().all(|c| c.is_alphanumeric() || extra.contains(c));
    (plain(voice, " ") && plain(name, "_-")).then(|| app.dir.join("voz").join(voice).join(format!("{name}.mp3")))
}

pub fn clip(app: &App, voice: &str, name: &str) -> Result<Vec<u8>> {
    let p = path(app, voice, name).ok_or_else(|| anyhow!("esa frase no existe"))?;
    Ok(std::fs::read(p)?)
}
