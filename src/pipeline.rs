//! Flujo completo después de grabar: preparar audio -> transcribir -> identificar
//! "Yo" -> guardar transcripción -> notas con Claude -> indexar.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::json;

use crate::stt::{self, Opciones, Transcripcion};
use crate::{audio, config, indice, notas, registro};

/// Resultado de procesar una reunión.
pub struct Resultado {
    pub carpeta: PathBuf,
    pub titulo: String,
    pub notas: String,
}

/// Crea la carpeta de una reunión nueva: `<dir_reuniones>/<fecha>_<titulo>`.
pub fn carpeta_nueva(titulo: Option<&str>) -> Result<PathBuf> {
    let fecha = chrono::Local::now().format("%Y-%m-%d_%H-%M").to_string();
    let nombre = match titulo {
        Some(t) if !t.trim().is_empty() => format!("{fecha}_{}", limpiar_nombre(t)),
        _ => fecha,
    };
    let carpeta = config::dir_reuniones().join(nombre);
    std::fs::create_dir_all(&carpeta).with_context(|| crate::tf!("no pude crear {}", "couldn't create {}", carpeta.display()))?;
    Ok(carpeta)
}

pub fn limpiar_nombre(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Guarda reunion.json con los metadatos de la grabación.
pub fn guardar_metadatos(carpeta: &Path, g: &crate::grabar::Grabacion, titulo: Option<&str>, contexto: Option<&str>, origen: &str) -> Result<()> {
    let meta = json!({
        "titulo": titulo,
        "contexto": contexto,
        "origen": origen,
        "fin": chrono::Local::now().to_rfc3339(),
        "duracion_segundos": g.duracion.as_secs(),
        "microfono": g.mic.nombre_dispositivo,
        "salida": g.sistema.nombre_dispositivo,
    });
    std::fs::write(carpeta.join("reunion.json"), serde_json::to_string_pretty(&meta)?)?;
    Ok(())
}

fn contexto_guardado(carpeta: &Path) -> Option<String> {
    let s = std::fs::read_to_string(carpeta.join("reunion.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&s).ok()?;
    v["contexto"].as_str().map(String::from)
}

/// Procesa una carpeta grabada por el asistente (mic.wav + sistema.wav).
pub async fn procesar_carpeta(carpeta: &Path, contexto: Option<&str>, hablantes: Option<u32>) -> Result<Resultado> {
    let ruta_mic = carpeta.join("mic.wav");
    let ruta_sis = carpeta.join("sistema.wav");
    if !ruta_mic.exists() || !ruta_sis.exists() {
        bail!("{}", crate::tf!("La carpeta {} no tiene mic.wav y sistema.wav", "The folder {} doesn't have mic.wav and sistema.wav", carpeta.display()));
    }
    let contexto = contexto.map(String::from).or_else(|| contexto_guardado(carpeta));

    registro::linea(crate::idioma::t("Preparando audio...", "Preparing audio..."));
    let (mic, sis) = {
        let (a, b) = (ruta_mic.clone(), ruta_sis.clone());
        tokio::task::spawn_blocking(move || -> Result<_> { Ok((audio::cargar_mono_16k(&a)?, audio::cargar_mono_16k(&b)?)) }).await??
    };
    let ruta_mezcla = carpeta.join("mezcla.wav");
    audio::guardar_mezcla(&ruta_mezcla, &mic, &sis)?;

    let proveedor = config::proveedor_stt();
    let op = Opciones { hablantes, idioma: config::idioma() };
    let mut t = if proveedor == "whisper" {
        let (pm, ps) = (carpeta.join("mic_16k.wav"), carpeta.join("sistema_16k.wav"));
        audio::guardar(&pm, &mic)?;
        audio::guardar(&ps, &sis)?;
        let r = stt::transcribir(&proveedor, &ruta_mezcla, Some((&pm, &ps)), &op).await;
        let _ = std::fs::remove_file(&pm);
        let _ = std::fs::remove_file(&ps);
        r?
    } else {
        stt::transcribir(&proveedor, &ruta_mezcla, None, &op).await?
    };
    if proveedor != "whisper" {
        identificar_yo(&mut t, &mic, &sis);
    }
    drop((mic, sis));
    terminar(carpeta, t, contexto.as_deref()).await
}

/// Procesa un archivo de audio o video cualquiera (grabación de Zoom, nota de voz...).
pub async fn procesar_archivo(archivo: &Path, contexto: Option<&str>, hablantes: Option<u32>) -> Result<Resultado> {
    let base = archivo.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let carpeta = carpeta_nueva(Some(&base))?;
    std::fs::write(
        carpeta.join("reunion.json"),
        serde_json::to_string_pretty(&json!({ "titulo": base, "contexto": contexto, "origen": archivo.display().to_string() }))?,
    )?;
    let op = Opciones { hablantes, idioma: config::idioma() };
    let t = stt::transcribir(&config::proveedor_stt(), archivo, None, &op).await?;
    terminar(&carpeta, t, contexto).await
}

async fn terminar(carpeta: &Path, t: Transcripcion, contexto: Option<&str>) -> Result<Resultado> {
    guardar_transcripcion(carpeta, &t)?;
    let md = t.a_markdown();
    let notas = escribir_notas(carpeta, &md, contexto).await?;
    let titulo = titulo_de(&notas).unwrap_or_else(|| carpeta.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    if let Err(e) = indice::Indice::abrir().and_then(|i| i.indexar_carpeta(carpeta)) {
        registro::linea(crate::tf!("Aviso: no pude actualizar el índice de búsqueda: {e:#}", "Warning: couldn't update the search index: {e:#}"));
    }
    Ok(Resultado { carpeta: carpeta.to_path_buf(), titulo, notas })
}

pub fn titulo_de(notas: &str) -> Option<String> {
    notas.lines().find_map(|l| l.strip_prefix("# ")).map(|t| t.trim().to_string())
}

/// Vuelve a generar notas.md a partir de transcripcion.md.
pub async fn rehacer_notas(carpeta: &Path, contexto: Option<&str>) -> Result<Resultado> {
    let md = std::fs::read_to_string(carpeta.join("transcripcion.md")).context(crate::idioma::t("no encontré transcripcion.md en esa carpeta", "transcripcion.md not found in that folder"))?;
    let contexto = contexto.map(String::from).or_else(|| contexto_guardado(carpeta));
    let notas = escribir_notas(carpeta, &md, contexto.as_deref()).await?;
    let _ = indice::Indice::abrir().and_then(|i| i.indexar_carpeta(carpeta));
    Ok(Resultado { carpeta: carpeta.to_path_buf(), titulo: titulo_de(&notas).unwrap_or_default(), notas })
}

/// El hablante cuyas intervenciones suenan más fuerte en el micrófono que en el
/// audio del sistema es quien está en este PC: "Yo".
pub fn identificar_yo(t: &mut Transcripcion, mic: &[i16], sis: &[i16]) {
    let mut votos: HashMap<String, (u32, u32)> = HashMap::new();
    for u in &t.intervenciones {
        let m = audio::rms(mic, u.inicio_ms, u.fin_ms);
        let s = audio::rms(sis, u.inicio_ms, u.fin_ms);
        let e = votos.entry(u.hablante.clone()).or_default();
        e.1 += 1;
        if m > s * 1.5 {
            e.0 += 1;
        }
    }
    let mejor = votos
        .iter()
        .map(|(k, (si, total))| (k.clone(), *si as f32 / (*total).max(1) as f32))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((k, frac)) = mejor {
        if frac >= 0.6 {
            t.nombres.insert(k, "Yo".to_string());
        }
    }
}

fn guardar_transcripcion(carpeta: &Path, t: &Transcripcion) -> Result<()> {
    std::fs::write(carpeta.join("transcripcion.json"), serde_json::to_string_pretty(t)?)?;
    let md = t.a_markdown();
    std::fs::write(carpeta.join("transcripcion.md"), format!("# Transcripción\n\n{md}"))?;
    std::fs::write(carpeta.join("transcripcion.txt"), t.texto_plano())?;
    registro::linea(crate::tf!("Transcripción guardada en {}", "Transcript saved to {}", carpeta.join("transcripcion.md").display()));
    Ok(())
}

async fn escribir_notas(carpeta: &Path, transcripcion_md: &str, contexto: Option<&str>) -> Result<String> {
    registro::linea(crate::idioma::t("Generando notas con Claude...", "Generating notes with Claude..."));
    let notas = notas::generar(transcripcion_md, contexto, &config::modelo_claude()).await?;
    std::fs::write(carpeta.join("notas.md"), &notas)?;
    registro::linea(crate::tf!("Notas guardadas en {}", "Notes saved to {}", carpeta.join("notas.md").display()));
    Ok(notas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stt::Intervencion;

    #[test]
    fn nombre_de_carpeta() {
        assert_eq!(limpiar_nombre("Reunión con Acme: plan Q1"), "Reunión-con-Acme-plan-Q1");
    }

    #[test]
    fn titulo_desde_notas() {
        assert_eq!(titulo_de("# Plan Q1 con Acme\n## Resumen").as_deref(), Some("Plan Q1 con Acme"));
    }

    #[test]
    fn identifica_yo_por_microfono() {
        let mut mic = vec![0i16; 32_000];
        let mut sis = vec![0i16; 32_000];
        mic[..16_000].iter_mut().for_each(|v| *v = 16_000);
        sis[16_000..].iter_mut().for_each(|v| *v = 16_000);
        let mut t = Transcripcion::default();
        t.intervenciones = vec![
            Intervencion { hablante: "A".into(), inicio_ms: 0, fin_ms: 1000, texto: "hola".into() },
            Intervencion { hablante: "B".into(), inicio_ms: 1000, fin_ms: 2000, texto: "qué tal".into() },
        ];
        identificar_yo(&mut t, &mic, &sis);
        assert_eq!(t.nombre("A"), "Yo");
        assert_eq!(t.nombre("B"), "Hablante B");
    }
}
