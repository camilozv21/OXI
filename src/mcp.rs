//! Servidor MCP (stdio) para que Claude u otro agente consulte tus reuniones:
//! listar, buscar y leer notas o transcripciones.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};

use crate::config;
use crate::indice::Indice;

pub fn servir() -> Result<()> {
    crate::registro::silenciar_consola();
    let entrada = std::io::stdin();
    let mut salida = std::io::stdout();
    for linea in entrada.lock().lines() {
        let linea = linea?;
        if linea.trim().is_empty() {
            continue;
        }
        let pedido: Value = match serde_json::from_str(&linea) {
            Ok(v) => v,
            Err(e) => {
                escribir(&mut salida, &json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":e.to_string()}}))?;
                continue;
            }
        };
        if let Some(respuesta) = atender(&pedido) {
            escribir(&mut salida, &respuesta)?;
        }
    }
    Ok(())
}

fn escribir(salida: &mut impl Write, v: &Value) -> Result<()> {
    writeln!(salida, "{}", serde_json::to_string(v)?)?;
    salida.flush()?;
    Ok(())
}

/// Devuelve la respuesta JSON-RPC, o None si era una notificación.
pub fn atender(pedido: &Value) -> Option<Value> {
    let id = pedido.get("id").cloned();
    let metodo = pedido["method"].as_str().unwrap_or("");
    let id = id?; // notificaciones (sin id) no llevan respuesta
    let resultado = match metodo {
        "initialize" => Ok(json!({
            "protocolVersion": pedido["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "reuniones", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Reuniones grabadas y transcritas por Oxi. Usa buscar_en_reuniones para encontrar \
                             qué se dijo y leer_reunion para ver las notas o la transcripción completa."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": herramientas() })),
        "tools/call" => Ok(llamar(&pedido["params"])),
        _ => Err(json!({"code": -32601, "message": format!("Método no soportado: {metodo}")})),
    };
    Some(match resultado {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    })
}

fn herramientas() -> Value {
    json!([
        {
            "name": "listar_reuniones",
            "description": "Lista las reuniones más recientes con su id, título, fecha y duración.",
            "inputSchema": {"type": "object", "properties": {
                "limite": {"type": "integer", "description": "Cuántas reuniones (por defecto 20)"}
            }}
        },
        {
            "name": "buscar_en_reuniones",
            "description": "Busca palabras o frases en todo lo que se dijo en las reuniones y en sus notas. \
                            Devuelve la reunión, el minuto, quién lo dijo y el fragmento. Admite \"frase exacta\", palabra*, OR, NOT.",
            "inputSchema": {"type": "object", "properties": {
                "consulta": {"type": "string"},
                "limite": {"type": "integer", "description": "Máximo de resultados (por defecto 20)"}
            }, "required": ["consulta"]}
        },
        {
            "name": "leer_reunion",
            "description": "Devuelve las notas de una reunión (resumen, decisiones, tareas) y, si se pide, la transcripción completa.",
            "inputSchema": {"type": "object", "properties": {
                "id": {"type": "string", "description": "id de la reunión (nombre de su carpeta)"},
                "incluir_transcripcion": {"type": "boolean", "description": "Incluir la transcripción completa (por defecto false)"}
            }, "required": ["id"]}
        }
    ])
}

fn llamar(params: &Value) -> Value {
    let nombre = params["name"].as_str().unwrap_or("");
    let args = &params["arguments"];
    let r = match nombre {
        "listar_reuniones" => listar(args),
        "buscar_en_reuniones" => buscar(args),
        "leer_reunion" => leer(args),
        otro => Err(anyhow!("Herramienta desconocida: {otro}")),
    };
    match r {
        Ok(texto) => json!({"content": [{"type": "text", "text": texto}]}),
        Err(e) => json!({"content": [{"type": "text", "text": format!("Error: {e:#}")}], "isError": true}),
    }
}

fn limite(args: &Value) -> usize {
    args["limite"].as_u64().unwrap_or(20).clamp(1, 200) as usize
}

fn listar(args: &Value) -> Result<String> {
    let idx = Indice::abrir()?;
    let mut l = idx.listar(limite(args))?;
    if l.is_empty() && idx.reindexar_todo()? > 0 {
        l = idx.listar(limite(args))?;
    }
    Ok(serde_json::to_string_pretty(&l)?)
}

fn buscar(args: &Value) -> Result<String> {
    let q = args["consulta"].as_str().ok_or_else(|| anyhow!("falta 'consulta'"))?;
    let r = Indice::abrir()?.buscar(q, limite(args))?;
    if r.is_empty() {
        return Ok(format!("Sin resultados para \"{q}\"."));
    }
    Ok(serde_json::to_string_pretty(&r)?)
}

fn leer(args: &Value) -> Result<String> {
    let id = args["id"].as_str().ok_or_else(|| anyhow!("falta 'id'"))?;
    if id.contains("..") || id.contains('/') || id.contains('\\') {
        bail!("id inválido");
    }
    let carpeta: PathBuf = config::dir_reuniones().join(id);
    if !carpeta.is_dir() {
        bail!("No existe la reunión {id}");
    }
    let mut texto = std::fs::read_to_string(carpeta.join("notas.md")).unwrap_or_else(|_| "(sin notas)".into());
    if args["incluir_transcripcion"].as_bool().unwrap_or(false) {
        let t = std::fs::read_to_string(carpeta.join("transcripcion.md")).unwrap_or_else(|_| "(sin transcripción)".into());
        texto.push_str("\n\n---\n\n");
        texto.push_str(&t);
    }
    Ok(texto)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_y_lista_de_herramientas() {
        let r = atender(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}})).unwrap();
        assert_eq!(r["result"]["serverInfo"]["name"], "reuniones");
        assert!(atender(&json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
        let r = atender(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).unwrap();
        assert_eq!(r["result"]["tools"].as_array().unwrap().len(), 3);
        let r = atender(&json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"leer_reunion","arguments":{"id":"../x"}}})).unwrap();
        assert_eq!(r["result"]["isError"], true);
    }
}
