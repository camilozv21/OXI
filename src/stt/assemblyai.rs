//! AssemblyAI 3.7: US$0,21/h + US$0,02/h por separar hablantes.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use serde_json::json;

use super::{Intervencion, Opciones, Transcripcion, cliente_http, requiere};

const BASE: &str = "https://api.assemblyai.com/v2";
const MODELO: &str = "assemblyai-stt-3-7";

#[derive(Debug, Deserialize)]
struct Respuesta {
    id: String,
    status: String,
    #[serde(default)]
    utterances: Option<Vec<Utterance>>,
    #[serde(default)]
    language_code: Option<String>,
    #[serde(default)]
    audio_duration: Option<f64>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Utterance {
    speaker: String,
    start: u64,
    end: u64,
    text: String,
}

pub async fn transcribir(audio: &Path, op: &Opciones) -> Result<Transcripcion> {
    let clave = requiere("ASSEMBLYAI_API_KEY")?;
    let http = cliente_http()?;
    crate::registro::linea("Subiendo audio a AssemblyAI...");
    let bytes = tokio::fs::read(audio).await.with_context(|| format!("no pude leer {}", audio.display()))?;
    let subida: serde_json::Value = http
        .post(format!("{BASE}/upload"))
        .header("authorization", &clave)
        .header("content-type", "application/octet-stream")
        .body(bytes)
        .send()
        .await?
        .error_for_status()
        .context("falló la subida del audio")?
        .json()
        .await?;
    let audio_url = subida["upload_url"].as_str().ok_or_else(|| anyhow!("AssemblyAI no devolvió upload_url"))?;

    let mut cuerpo = json!({
        "audio_url": audio_url,
        "speech_models": [MODELO],
        "speaker_labels": true,
        "punctuate": true,
        "format_text": true,
    });
    match &op.idioma {
        Some(l) => cuerpo["language_code"] = json!(l),
        None => cuerpo["language_detection"] = json!(true),
    }
    if let Some(n) = op.hablantes {
        cuerpo["speakers_expected"] = json!(n);
    }
    let creada: Respuesta = http
        .post(format!("{BASE}/transcript"))
        .header("authorization", &clave)
        .json(&cuerpo)
        .send()
        .await?
        .error_for_status()
        .context("no pude crear la transcripción")?
        .json()
        .await?;
    crate::registro::linea(format!("Transcribiendo con AssemblyAI (id {})...", creada.id));

    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let r: Respuesta = http
            .get(format!("{BASE}/transcript/{}", creada.id))
            .header("authorization", &clave)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        match r.status.as_str() {
            "completed" => return Ok(convertir(r)),
            "error" => bail!("AssemblyAI devolvió error: {}", r.error.unwrap_or_default()),
            _ => {}
        }
    }
}

fn convertir(r: Respuesta) -> Transcripcion {
    Transcripcion {
        proveedor: "assemblyai".into(),
        modelo: MODELO.into(),
        idioma: r.language_code,
        duracion_s: r.audio_duration,
        intervenciones: r
            .utterances
            .unwrap_or_default()
            .into_iter()
            .map(|u| Intervencion { hablante: u.speaker, inicio_ms: u.start, fin_ms: u.end, texto: u.text.trim().to_string() })
            .collect(),
        nombres: Default::default(),
    }
}
