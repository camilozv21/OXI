//! Whisper local (gratis, sin internet) usando whisper.cpp (`whisper-cli.exe`).
//! No separa hablantes por sí mismo: se transcribe por aparte la pista del
//! micrófono ("Yo") y la del sistema ("Otros") y luego se intercalan por tiempo.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;

use super::{Intervencion, Opciones, Transcripcion};

#[derive(Deserialize)]
struct Salida {
    transcription: Vec<Segmento>,
}

#[derive(Deserialize)]
struct Segmento {
    offsets: Offsets,
    text: String,
}

#[derive(Deserialize)]
struct Offsets {
    from: u64,
    to: u64,
}

pub async fn transcribir(audio: &Path, pistas: Option<(&Path, &Path)>, op: &Opciones) -> Result<Transcripcion> {
    let cli = crate::config::whisper_cli().ok_or_else(|| anyhow!("{}", crate::tf!("Falta WHISPER_CLI en .env (ruta a whisper-cli.exe)", "WHISPER_CLI is missing (path to whisper-cli.exe)")))?;
    let modelo = crate::config::whisper_modelo().ok_or_else(|| anyhow!("{}", crate::tf!("Falta WHISPER_MODELO en .env (ruta al modelo .bin)", "WHISPER_MODELO is missing (path to the .bin model)")))?;
    let idioma = op.idioma.clone().unwrap_or_else(|| "auto".into());

    let mut intervenciones = Vec::new();
    match pistas {
        Some((mic, sistema)) => {
            crate::registro::linea(crate::idioma::t("Transcribiendo localmente con Whisper (tu micrófono)...", "Transcribing locally with Whisper (your microphone)..."));
            intervenciones.extend(correr(&cli, &modelo, &idioma, mic, "yo").await?);
            crate::registro::linea(crate::idioma::t("Transcribiendo localmente con Whisper (audio del sistema)...", "Transcribing locally with Whisper (system audio)..."));
            intervenciones.extend(correr(&cli, &modelo, &idioma, sistema, "otros").await?);
            intervenciones.sort_by_key(|i: &Intervencion| i.inicio_ms);
        }
        None => {
            if audio.extension().map(|e| e.to_ascii_lowercase() != "wav").unwrap_or(true) {
                bail!("{}", crate::tf!("Whisper local solo acepta .wav. Convierte el archivo o usa otro proveedor (STT_PROVEEDOR).", "Local Whisper only accepts .wav. Convert the file or use another provider."));
            }
            crate::registro::linea(crate::idioma::t("Transcribiendo localmente con Whisper...", "Transcribing locally with Whisper..."));
            intervenciones = correr(&cli, &modelo, &idioma, audio, "hablante").await?;
        }
    }
    let duracion = intervenciones.iter().map(|i| i.fin_ms).max().map(|ms| ms as f64 / 1000.0);
    let mut t = Transcripcion {
        proveedor: "whisper".into(),
        modelo: Path::new(&modelo).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        idioma: op.idioma.clone(),
        duracion_s: duracion,
        intervenciones,
        nombres: Default::default(),
    };
    t.nombres.insert("yo".into(), "Yo".into());
    t.nombres.insert("otros".into(), "Otros participantes".into());
    t.nombres.insert("hablante".into(), "Hablante".into());
    Ok(t)
}

async fn correr(cli: &str, modelo: &str, idioma: &str, wav: &Path, hablante: &str) -> Result<Vec<Intervencion>> {
    let base = wav.with_extension("");
    let salida = tokio::process::Command::new(cli)
        .arg("-m").arg(modelo)
        .arg("-f").arg(wav)
        .arg("-l").arg(idioma)
        .arg("-oj")
        .arg("-of").arg(&base)
        .arg("-np")
        .output()
        .await
        .with_context(|| crate::tf!("no pude ejecutar {cli}", "couldn't run {cli}"))?;
    if !salida.status.success() {
        bail!("{}", crate::tf!("whisper-cli falló: {}", "whisper-cli failed: {}", String::from_utf8_lossy(&salida.stderr)));
    }
    let ruta_json = base.with_extension("json");
    let texto = tokio::fs::read_to_string(&ruta_json).await.context(crate::idioma::t("whisper-cli no generó el JSON", "whisper-cli produced no JSON"))?;
    let _ = tokio::fs::remove_file(&ruta_json).await;
    Ok(convertir(&texto, hablante)?)
}

fn convertir(json: &str, hablante: &str) -> Result<Vec<Intervencion>> {
    let s: Salida = serde_json::from_str(json)?;
    Ok(s.transcription
        .into_iter()
        .filter(|g| !g.text.trim().is_empty() && !g.text.contains("[BLANK_AUDIO]"))
        .map(|g| Intervencion { hablante: hablante.into(), inicio_ms: g.offsets.from, fin_ms: g.offsets.to, texto: g.text.trim().to_string() })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convierte_json_de_whisper_cpp() {
        let json = r#"{"transcription":[
            {"timestamps":{"from":"00:00:00,000","to":"00:00:02,000"},"offsets":{"from":0,"to":2000},"text":" Hola a todos."},
            {"timestamps":{"from":"00:00:02,000","to":"00:00:03,000"},"offsets":{"from":2000,"to":3000},"text":" [BLANK_AUDIO]"}]}"#;
        let v = convertir(json, "yo").unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].texto, "Hola a todos.");
    }
}
