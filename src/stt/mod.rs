//! Transcripción con varios proveedores y un formato común.

pub mod assemblyai;
pub mod elevenlabs;
pub mod soniox;
pub mod whisper;

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

/// Una intervención: un hablante diciendo algo entre dos instantes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Intervencion {
    pub hablante: String,
    pub inicio_ms: u64,
    pub fin_ms: u64,
    pub texto: String,
}

/// Transcripción en el formato propio del asistente (igual para todos los proveedores).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Transcripcion {
    pub proveedor: String,
    pub modelo: String,
    pub idioma: Option<String>,
    pub duracion_s: Option<f64>,
    pub intervenciones: Vec<Intervencion>,
    /// Etiqueta del proveedor -> nombre legible ("A" -> "Yo", "speaker_1" -> "Laura").
    #[serde(default)]
    pub nombres: BTreeMap<String, String>,
}

impl Transcripcion {
    pub fn nombre(&self, etiqueta: &str) -> String {
        self.nombres.get(etiqueta).cloned().unwrap_or_else(|| {
            let limpio = etiqueta.trim_start_matches("speaker_").trim_start_matches("speaker");
            format!("Hablante {}", limpio.to_uppercase())
        })
    }

    pub fn texto_plano(&self) -> String {
        self.intervenciones.iter().map(|i| i.texto.trim()).collect::<Vec<_>>().join(" ")
    }

    pub fn a_markdown(&self) -> String {
        let mut md = String::new();
        for i in &self.intervenciones {
            md.push_str(&format!("**[{}] {}:** {}\n\n", reloj(i.inicio_ms), self.nombre(&i.hablante), i.texto.trim()));
        }
        md
    }
}

pub fn reloj(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Une piezas (palabras/tokens con hablante) consecutivas del mismo hablante en intervenciones.
pub fn agrupar(piezas: impl IntoIterator<Item = (String, u64, u64, String)>) -> Vec<Intervencion> {
    let mut out: Vec<Intervencion> = Vec::new();
    for (hablante, ini, fin, texto) in piezas {
        match out.last_mut() {
            Some(u) if u.hablante == hablante => {
                u.texto.push_str(&texto);
                u.fin_ms = u.fin_ms.max(fin);
            }
            _ => {
                if texto.trim().is_empty() {
                    continue;
                }
                out.push(Intervencion { hablante, inicio_ms: ini, fin_ms: fin, texto });
            }
        }
    }
    out.iter_mut().for_each(|u| u.texto = u.texto.split_whitespace().collect::<Vec<_>>().join(" "));
    out
}

/// Opciones comunes a todos los proveedores.
#[derive(Debug, Clone, Default)]
pub struct Opciones {
    pub hablantes: Option<u32>,
    pub idioma: Option<String>,
}

/// Transcribe un archivo de audio (mezcla) con el proveedor configurado.
/// Para `whisper` se usan las pistas separadas, que se pasan en `pistas`.
pub async fn transcribir(
    proveedor: &str,
    audio: &Path,
    pistas: Option<(&Path, &Path)>,
    op: &Opciones,
) -> Result<Transcripcion> {
    match proveedor {
        "elevenlabs" | "scribe" => elevenlabs::transcribir(audio, op).await,
        "soniox" => soniox::transcribir(audio, op).await,
        "assemblyai" => assemblyai::transcribir(audio, op).await,
        "whisper" => whisper::transcribir(audio, pistas, op).await,
        otro => bail!("{}", crate::tf!("Proveedor de transcripción desconocido: \"{otro}\". Usa elevenlabs, soniox, assemblyai o whisper.", "Unknown transcription provider: \"{otro}\". Use elevenlabs, soniox, assemblyai or whisper.")),
    }
}

pub(crate) fn cliente_http() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder().timeout(std::time::Duration::from_secs(3600)).build()?)
}

pub(crate) fn requiere(nombre: &str) -> Result<String> {
    crate::config::clave(nombre).ok_or_else(|| anyhow::anyhow!("{}", crate::tf!("Falta {nombre} en el archivo .env (ver README)", "{nombre} is missing (set it in Settings)")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrupa_por_hablante() {
        let p = vec![
            ("A".to_string(), 0, 400, "Hola".to_string()),
            ("A".to_string(), 400, 420, " ".to_string()),
            ("A".to_string(), 420, 900, "equipo.".to_string()),
            ("B".to_string(), 1000, 1500, " Buenas".to_string()),
        ];
        let u = agrupar(p);
        assert_eq!(u.len(), 2);
        assert_eq!(u[0].texto, "Hola equipo.");
        assert_eq!(u[0].fin_ms, 900);
        assert_eq!(u[1].texto, "Buenas");
    }

    #[test]
    fn markdown_y_nombres() {
        let mut t = Transcripcion::default();
        t.intervenciones.push(Intervencion { hablante: "speaker_1".into(), inicio_ms: 65_000, fin_ms: 70_000, texto: "Hola".into() });
        assert_eq!(t.a_markdown(), "**[01:05] Hablante 1:** Hola\n\n");
        t.nombres.insert("speaker_1".into(), "Laura".into());
        assert_eq!(t.a_markdown(), "**[01:05] Laura:** Hola\n\n");
    }
}
