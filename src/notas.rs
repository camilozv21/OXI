//! Genera las notas de la reunión con Claude a partir de la transcripción.

use anyhow::{Result, bail};
use anthropic::Client;
use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, BetaStopReason,
    MessageCreateParams,
};

const INSTRUCCIONES: &str = "Eres Oxi, el asistente que toma notas de las reuniones del usuario. \
Recibes la transcripción completa de una reunión (con marcas de tiempo y hablantes) y escribes \
notas claras en español, en Markdown, con exactamente estas secciones:\n\n\
# <Título corto y descriptivo de la reunión>\n\
## Resumen\n(3 a 6 frases: de qué se habló y a qué se llegó)\n\
## Temas tratados\n(lista, con la marca de tiempo [mm:ss] donde empieza cada tema)\n\
## Decisiones\n(lista; si no hubo, escribe \"Ninguna registrada\")\n\
## Tareas y compromisos\n(tabla Markdown con columnas: Tarea | Responsable | Fecha límite; \
usa \"Sin definir\" cuando no se diga)\n\
## Preguntas abiertas y pendientes\n\
## Datos clave\n(cifras, fechas, nombres, enlaces o herramientas mencionadas)\n\n\
Reglas: no inventes nada que no esté en la transcripción. Si un hablante no tiene nombre, \
deduce su nombre solo si se menciona claramente en la conversación; si no, usa la etiqueta \
que trae (\"Hablante B\"). \"Yo\" es el usuario que grabó la reunión. Escribe en español aunque partes de la \
reunión estén en otro idioma.";

pub async fn generar(transcripcion_md: &str, contexto: Option<&str>, modelo: &str) -> Result<String> {
    let cliente = match crate::config::clave("ANTHROPIC_API_KEY") {
        Some(k) => Client::new(k)?,
        None => Client::from_env()?, // también sirve `ant auth login`
    };

    let mut pedido = String::new();
    if let Some(c) = contexto {
        pedido.push_str(&format!("Contexto de la reunión: {c}\n\n"));
    }
    pedido.push_str("<transcripcion>\n");
    pedido.push_str(transcripcion_md);
    pedido.push_str("\n</transcripcion>");

    let params = MessageCreateParams::new(modelo, [BetaMessageParam::user(pedido)], 16000)
        .system(INSTRUCCIONES)
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        // Si el modelo rechaza la petición por un falso positivo, la API reintenta sola con otro modelo.
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);

    let mensaje = cliente.beta().messages().create(params).await?;
    match mensaje.stop_reason {
        Some(BetaStopReason::Refusal) => bail!("Claude no pudo generar las notas: {:?}", mensaje.stop_details),
        Some(BetaStopReason::MaxTokens) => eprintln!("Aviso: las notas quedaron cortadas (límite de tokens)."),
        _ => {}
    }
    Ok(mensaje.text())
}
