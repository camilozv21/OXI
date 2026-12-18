//! ElevenLabs Scribe v3 (por defecto): US$0,20/h, de los más precisos según
//! Artificial Analysis, separa hablantes y deduce sus nombres de la conversación.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use reqwest::multipart::{Form, Part};
use serde::Deserialize;

use super::{Opciones, Transcripcion, agrupar, cliente_http, requiere};

const URL: &str = "https://api.elevenlabs.io/v1/speech-to-text";
const MODELO: &str = "scribe_v3";

#[derive(Deserialize)]
struct Respuesta {
    #[serde(default)]
    language_code: Option<String>,
    #[serde(default)]
    words: Vec<Palabra>,
    #[serde(default)]
    speaker_names: Option<HashMap<String, String>>,
}

#[derive(Deserialize)]
struct Palabra {
    text: String,
    #[serde(default)]
    start: Option<f64>,
    #[serde(default)]
    end: Option<f64>,
    #[serde(default, rename = "type")]
    tipo: Option<String>,
    #[serde(default)]
    speaker_id: Option<String>,
}

pub async fn transcribir(audio: &Path, op: &Opciones) -> Result<Transcripcion> {
    let clave = requiere("ELEVENLABS_API_KEY")?;
    crate::registro::linea(crate::idioma::t("Transcribiendo con ElevenLabs Scribe v3...", "Transcribing with ElevenLabs Scribe v3..."));
    let bytes = tokio::fs::read(audio).await.with_context(|| crate::tf!("no pude leer {}", "couldn't read {}", audio.display()))?;
    let nombre = audio.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or("audio.wav".into());

    let mut form = Form::new()
        .text("model_id", MODELO)
        .text("diarize", "true")
        .text("infer_speaker_names", "true")
        .text("timestamps_granularity", "word")
        .text("tag_audio_events", "false")
        .part("file", Part::bytes(bytes).file_name(nombre));
    if let Some(n) = op.hablantes {
        form = form.text("num_speakers", n.to_string());
    }
    if let Some(l) = &op.idioma {
        form = form.text("language_code", l.clone());
    }

    let r = cliente_http()?.post(URL).header("xi-api-key", clave).multipart(form).send().await?;
    let estado = r.status();
    let cuerpo = r.text().await?;
    if !estado.is_success() {
        anyhow::bail!("{}", crate::tf!("ElevenLabs respondió {estado}: {cuerpo}", "ElevenLabs replied {estado}: {cuerpo}"));
    }
    let resp: Respuesta = serde_json::from_str(&cuerpo).context(crate::idioma::t("respuesta de ElevenLabs inesperada", "unexpected ElevenLabs response"))?;
    Ok(convertir(resp))
}

fn convertir(resp: Respuesta) -> Transcripcion {
    let mut duracion: f64 = 0.0;
    let piezas = resp.words.into_iter().filter(|w| w.tipo.as_deref() != Some("audio_event")).map(|w| {
        let ini = w.start.unwrap_or(0.0);
        let fin = w.end.unwrap_or(ini);
        duracion = duracion.max(fin);
        (
            w.speaker_id.unwrap_or_else(|| "speaker_0".into()),
            (ini * 1000.0) as u64,
            (fin * 1000.0) as u64,
            w.text,
        )
    });
    let intervenciones = agrupar(piezas.collect::<Vec<_>>());
    let nombres: BTreeMap<String, String> = resp.speaker_names.unwrap_or_default().into_iter().collect();
    Transcripcion {
        proveedor: "elevenlabs".into(),
        modelo: MODELO.into(),
        idioma: resp.language_code,
        duracion_s: Some(duracion),
        intervenciones,
        nombres,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convierte_respuesta() {
        let json = r#"{"language_code":"spa","text":"Hola Laura. Hola.","words":[
            {"text":"Hola","start":0.1,"end":0.4,"type":"word","speaker_id":"speaker_0"},
            {"text":" ","start":0.4,"end":0.45,"type":"spacing","speaker_id":"speaker_0"},
            {"text":"Laura.","start":0.45,"end":0.9,"type":"word","speaker_id":"speaker_0"},
            {"text":"(risas)","start":0.9,"end":1.0,"type":"audio_event","speaker_id":"speaker_1"},
            {"text":"Hola.","start":1.2,"end":1.5,"type":"word","speaker_id":"speaker_1"}],
            "speaker_names":{"speaker_1":"Laura"}}"#;
        let t = convertir(serde_json::from_str(json).unwrap());
        assert_eq!(t.intervenciones.len(), 2);
        assert_eq!(t.intervenciones[0].texto, "Hola Laura.");
        assert_eq!(t.nombre("speaker_1"), "Laura");
        assert_eq!(t.intervenciones[1].inicio_ms, 1200);
    }
}
