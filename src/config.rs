//! Configuración: archivo `.env` junto al ejecutable (editable desde la app en
//! Ajustes) o variables de entorno. Los cambios guardados desde la app se
//! aplican al momento sin reiniciar.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use anyhow::Result;

/// Claves que se pueden editar desde la app, en el orden en que se guardan.
pub const CLAVES: &[&str] = &[
    "ELEVENLABS_API_KEY",
    "SONIOX_API_KEY",
    "ASSEMBLYAI_API_KEY",
    "ANTHROPIC_API_KEY",
    "STT_PROVEEDOR",
    "CLAUDE_MODELO",
    "IDIOMA",
    "REUNIONES_DIR",
    "MICROFONO",
    "SALIDA_AUDIO",
    "GRABAR_AUTOMATICO",
    "DETECTAR_APPS",
    "SEGUNDOS_FIN_LLAMADA",
    "WHISPER_CLI",
    "WHISPER_MODELO",
    "IDIOMA_APP",
];

fn valores() -> &'static RwLock<HashMap<String, String>> {
    static V: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();
    V.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Ruta del .env: junto al ejecutable (si hay uno en carpetas superiores cercanas, ese).
pub fn ruta_env() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for dir in exe.ancestors().skip(1).take(4) {
            let p = dir.join(".env");
            if p.exists() {
                return p;
            }
        }
        if let Some(dir) = exe.parent() {
            return dir.join(".env");
        }
    }
    PathBuf::from(".env")
}

pub fn cargar_env() {
    let ruta = ruta_env();
    let mut mapa = valores().write().unwrap();
    if let Ok(iter) = dotenvy::from_path_iter(&ruta) {
        for (k, v) in iter.flatten() {
            mapa.insert(k, v);
        }
    }
    if let Ok(iter) = dotenvy::dotenv_iter() {
        for (k, v) in iter.flatten() {
            mapa.entry(k).or_insert(v);
        }
    }
}

/// Valor de una variable: primero la configuración cargada/guardada, luego el entorno.
pub fn var(nombre: &str) -> Option<String> {
    let desde_mapa = valores().read().unwrap().get(nombre).cloned();
    desde_mapa
        .or_else(|| std::env::var(nombre).ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Todos los valores editables (vacío si no están definidos).
pub fn todos() -> HashMap<String, String> {
    CLAVES.iter().map(|k| (k.to_string(), var(k).unwrap_or_default())).collect()
}

/// Guarda los valores en el .env y los aplica de inmediato.
pub fn guardar(nuevos: &HashMap<String, String>) -> Result<PathBuf> {
    let ruta = ruta_env();
    let mut texto = String::from("# Configuración de Oxi (se edita desde la app: Ajustes)\n");
    {
        let mut mapa = valores().write().unwrap();
        for k in CLAVES {
            let v = nuevos.get(*k).map(|s| s.trim().to_string()).unwrap_or_default();
            if !v.is_empty() {
                texto.push_str(&format!("{k}={}\n", comillas(&v)));
            }
            mapa.insert(k.to_string(), v);
        }
    }
    std::fs::write(&ruta, texto)?;
    Ok(ruta)
}

fn comillas(v: &str) -> String {
    if v.contains(char::is_whitespace) || v.contains('#') || v.contains('"') {
        format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        v.to_string()
    }
}

pub fn dir_reuniones() -> PathBuf {
    // Por defecto: carpeta "reuniones" junto al archivo .env (o junto al ejecutable).
    var("REUNIONES_DIR").map(PathBuf::from).unwrap_or_else(|| {
        ruta_env().parent().map(|d| d.join("reuniones")).unwrap_or_else(|| PathBuf::from("reuniones"))
    })
}

pub fn modelo_claude() -> String {
    var("CLAUDE_MODELO").unwrap_or_else(|| "claude-opus-5-5".to_string())
}

/// Proveedor de transcripción: elevenlabs (por defecto), soniox, assemblyai o whisper.
pub fn proveedor_stt() -> String {
    var("STT_PROVEEDOR").unwrap_or_else(|| "elevenlabs".to_string()).to_lowercase()
}

pub fn clave(nombre: &str) -> Option<String> {
    var(nombre)
}

/// Apps cuya llamada activa dispara la grabación automática.
pub fn apps_detectadas() -> Vec<String> {
    var("DETECTAR_APPS")
        .unwrap_or_else(|| "zoom,teams,msteams,webex,slack".to_string())
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn grabar_automatico() -> bool {
    var("GRABAR_AUTOMATICO").map(|v| !matches!(v.to_lowercase().as_str(), "0" | "no" | "false")).unwrap_or(true)
}

/// Segundos sin que la app use el micrófono para dar la llamada por terminada.
pub fn segundos_fin_llamada() -> u64 {
    var("SEGUNDOS_FIN_LLAMADA").and_then(|v| v.parse().ok()).unwrap_or(45)
}

pub fn microfono() -> Option<String> {
    var("MICROFONO")
}

pub fn salida_audio() -> Option<String> {
    var("SALIDA_AUDIO")
}

pub fn whisper_cli() -> Option<String> {
    var("WHISPER_CLI")
}

pub fn whisper_modelo() -> Option<String> {
    var("WHISPER_MODELO")
}

pub fn idioma() -> Option<String> {
    var("IDIOMA")
}

/// Clave que necesita el proveedor de transcripción actual (None si no necesita).
pub fn clave_requerida_stt() -> Option<&'static str> {
    match proveedor_stt().as_str() {
        "soniox" => Some("SONIOX_API_KEY"),
        "assemblyai" => Some("ASSEMBLYAI_API_KEY"),
        "whisper" => None,
        _ => Some("ELEVENLABS_API_KEY"),
    }
}

/// Lista de cosas que faltan configurar para poder procesar reuniones.
pub fn faltantes() -> Vec<String> {
    let mut f = Vec::new();
    if let Some(k) = clave_requerida_stt() {
        if var(k).is_none() {
            f.push(k.to_string());
        }
    } else if whisper_cli().is_none() || whisper_modelo().is_none() {
        f.push("WHISPER_CLI / WHISPER_MODELO".to_string());
    }
    if var("ANTHROPIC_API_KEY").is_none() {
        f.push("ANTHROPIC_API_KEY".to_string());
    }
    f
}
