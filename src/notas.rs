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

const INSTRUCTIONS_EN: &str = "You are Oxi, the assistant that takes notes of the user's meetings. \
You receive the full transcript of a meeting (with timestamps and speakers) and write clear \
notes in English, in Markdown, with exactly these sections:\n\n\
# <Short, descriptive meeting title>\n\
## Summary\n(3 to 6 sentences: what was discussed and what was agreed)\n\
## Topics\n(list, with the [mm:ss] timestamp where each topic starts)\n\
## Decisions\n(list; if there were none, write \"None recorded\")\n\
## Tasks and commitments\n(Markdown table with columns: Task | Owner | Due date; \
use \"Not set\" when it isn't said)\n\
## Open questions and follow-ups\n\
## Key facts\n(figures, dates, names, links or tools mentioned)\n\n\
Rules: don't make anything up that isn't in the transcript. If a speaker has no name, \
infer it only if it's clearly mentioned in the conversation; otherwise keep the label \
it has (for example \"Hablante B\" becomes \"Speaker B\"). \"Yo\" is the user who recorded the meeting; \
call them \"Me\". Write in English even if parts of the meeting are in another language.";

pub async fn generar(transcripcion_md: &str, contexto: Option<&str>, modelo: &str) -> Result<String> {
    let cliente = match crate::config::clave("ANTHROPIC_API_KEY") {
        Some(k) => Client::new(k)?,
        None => Client::from_env()?, // también sirve `ant auth login`
    };

    let mut pedido = String::new();
    if let Some(c) = contexto {
        pedido.push_str(&crate::tf!("Contexto de la reunión: {c}\n\n", "Meeting context: {c}\n\n"));
    }
    pedido.push_str("<transcripcion>\n");
    pedido.push_str(transcripcion_md);
    pedido.push_str("\n</transcripcion>");

    let params = MessageCreateParams::new(modelo, [BetaMessageParam::user(pedido)], 16000)
        .system(if crate::idioma::ingles() { INSTRUCTIONS_EN } else { INSTRUCCIONES })
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        // Si el modelo rechaza la petición por un falso positivo, la API reintenta sola con otro modelo.
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);

    let mensaje = cliente.beta().messages().create(params).await?;
    match mensaje.stop_reason {
        Some(BetaStopReason::Refusal) => bail!("{}", crate::tf!("Claude no pudo generar las notas: {:?}", "Claude couldn't generate the notes: {:?}", mensaje.stop_details)),
        Some(BetaStopReason::MaxTokens) => eprintln!("{}", crate::idioma::t("Aviso: las notas quedaron cortadas (límite de tokens).", "Warning: the notes were cut off (token limit).")),
        _ => {}
    }
    Ok(mensaje.text())
}
