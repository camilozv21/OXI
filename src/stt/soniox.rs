//! Soniox v6 (el más barato de los buenos): US$0,10/h, con separación de hablantes.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use reqwest::multipart::{Form, Part};
use serde::Deserialize;
use serde_json::json;

use super::{Opciones, Transcripcion, agrupar, cliente_http, requiere};

const BASE: &str = "https://api.soniox.com/v1";
const MODELO: &str = "stt-async-v6";

#[derive(Deserialize)]
struct Estado {
    status: String,
    #[serde(default)]
    error_message: Option<String>,
    #[serde(default)]
    audio_duration_ms: Option<u64>,
}

#[derive(Deserialize)]
struct Texto {
    tokens: Vec<Token>,
}

#[derive(Deserialize)]
struct Token {
    text: String,
    #[serde(default)]
    start_ms: Option<u64>,
    #[serde(default)]
    end_ms: Option<u64>,
    #[serde(default)]
    speaker: Option<String>,
    #[serde(default)]
    language: Option<String>,
}

pub async fn transcribir(audio: &Path, op: &Opciones) -> Result<Transcripcion> {
    let clave = requiere("SONIOX_API_KEY")?;
    let http = cliente_http()?;
    crate::registro::linea(crate::idioma::t("Subiendo audio a Soniox...", "Uploading audio to Soniox..."));
    let bytes = tokio::fs::read(audio).await.with_context(|| crate::tf!("no pude leer {}", "couldn't read {}", audio.display()))?;
    let nombre = audio.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or("audio.wav".into());

    let archivo: serde_json::Value = http
        .post(format!("{BASE}/files"))
        .bearer_auth(&clave)
        .multipart(Form::new().part("file", Part::bytes(bytes).file_name(nombre)))
        .send()
        .await?
        .error_for_status()
        .context(crate::idioma::t("falló la subida a Soniox", "upload to Soniox failed"))?
        .json()
        .await?;
    let file_id = archivo["id"].as_str().ok_or_else(|| anyhow!("{}", crate::tf!("Soniox no devolvió id: {archivo}", "Soniox returned no id: {archivo}")))?.to_string();

    let idiomas = match &op.idioma {
        Some(l) => json!([l]),
        None => json!(["es", "en"]),
    };
    let creada: serde_json::Value = http
        .post(format!("{BASE}/transcriptions"))
        .bearer_auth(&clave)
        .json(&json!({
            "model": MODELO,
            "file_id": file_id,
            "language_hints": idiomas,
            "enable_speaker_diarization": true,
            "enable_language_identification": true,
        }))
        .send()
        .await?
        .error_for_status()
        .context(crate::idioma::t("no pude crear la transcripción en Soniox", "couldn't create the transcript in Soniox"))?
        .json()
        .await?;
    let id = creada["id"].as_str().ok_or_else(|| anyhow!("{}", crate::tf!("Soniox no devolvió id", "Soniox returned no id")))?.to_string();
    crate::registro::linea(crate::tf!("Transcribiendo con Soniox (id {id})...", "Transcribing with Soniox (id {id})..."));

    let estado = loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let e: Estado = http.get(format!("{BASE}/transcriptions/{id}")).bearer_auth(&clave).send().await?.error_for_status()?.json().await?;
        match e.status.as_str() {
            "completed" => break e,
            "error" => bail!("{}", crate::tf!("Soniox devolvió error: {}", "Soniox returned an error: {}", e.error_message.unwrap_or_default())),
            _ => {}
        }
    };
    let texto: Texto = http
        .get(format!("{BASE}/transcriptions/{id}/transcript"))
        .bearer_auth(&clave)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    // Limpieza: Soniox guarda archivo y transcripción hasta que se borran.
    let _ = http.delete(format!("{BASE}/transcriptions/{id}")).bearer_auth(&clave).send().await;
    let _ = http.delete(format!("{BASE}/files/{file_id}")).bearer_auth(&clave).send().await;

    Ok(convertir(texto, estado.audio_duration_ms))
}

fn convertir(t: Texto, duracion_ms: Option<u64>) -> Transcripcion {
    let idioma = t.tokens.iter().find_map(|k| k.language.clone());
    let piezas: Vec<_> = t
        .tokens
        .into_iter()
        .map(|k| (k.speaker.unwrap_or_else(|| "1".into()), k.start_ms.unwrap_or(0), k.end_ms.unwrap_or(0), k.text))
        .collect();
    Transcripcion {
        proveedor: "soniox".into(),
        modelo: MODELO.into(),
        idioma,
        duracion_s: duracion_ms.map(|d| d as f64 / 1000.0),
        intervenciones: agrupar(piezas),
        nombres: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convierte_tokens() {
        let json = r#"{"tokens":[
            {"text":"Hol","start_ms":0,"end_ms":100,"speaker":"1","language":"es"},
            {"text":"a","start_ms":100,"end_ms":200,"speaker":"1"},
            {"text":" qué","start_ms":900,"end_ms":1000,"speaker":"2"},
            {"text":" tal","start_ms":1000,"end_ms":1200,"speaker":"2"}]}"#;
        let t = convertir(serde_json::from_str(json).unwrap(), Some(1200));
        assert_eq!(t.intervenciones.len(), 2);
        assert_eq!(t.intervenciones[0].texto, "Hola");
        assert_eq!(t.intervenciones[1].texto, "qué tal");
        assert_eq!(t.idioma.as_deref(), Some("es"));
    }
}
