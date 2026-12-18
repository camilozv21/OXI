//! Índice de búsqueda de todas tus reuniones (SQLite con búsqueda de texto completo).
//! Vive en `<dir_reuniones>/indice.sqlite` y se puede reconstruir en cualquier momento
//! desde las carpetas (los archivos son la fuente de verdad).

use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::config;
use crate::stt::{Transcripcion, reloj};

pub struct Indice {
    db: Connection,
}

#[derive(Debug, Serialize)]
pub struct Reunion {
    pub id: String,
    pub titulo: String,
    pub fecha: String,
    pub duracion_min: Option<f64>,
    pub ruta: String,
}

#[derive(Debug, Serialize)]
pub struct Resultado {
    pub reunion_id: String,
    pub titulo: String,
    pub fecha: String,
    pub momento: String,
    pub hablante: String,
    pub fragmento: String,
}

impl Indice {
    pub fn abrir() -> Result<Self> {
        let dir = config::dir_reuniones();
        std::fs::create_dir_all(&dir)?;
        Self::abrir_en(&dir.join("indice.sqlite"))
    }

    pub fn abrir_en(ruta: &Path) -> Result<Self> {
        let db = Connection::open(ruta).with_context(|| crate::tf!("no pude abrir {}", "couldn't open {}", ruta.display()))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS reuniones (
                id TEXT PRIMARY KEY, titulo TEXT, fecha TEXT, duracion_s REAL, ruta TEXT, notas TEXT);
             CREATE VIRTUAL TABLE IF NOT EXISTS intervenciones USING fts5(
                reunion_id UNINDEXED, inicio_ms UNINDEXED, hablante, texto, tokenize = 'unicode61 remove_diacritics 2');
             CREATE VIRTUAL TABLE IF NOT EXISTS notas_fts USING fts5(
                reunion_id UNINDEXED, contenido, tokenize = 'unicode61 remove_diacritics 2');",
        )?;
        Ok(Self { db })
    }

    /// Indexa (o reindexa) la carpeta de una reunión.
    pub fn indexar_carpeta(&self, carpeta: &Path) -> Result<()> {
        let id = carpeta.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let t: Transcripcion = match std::fs::read_to_string(carpeta.join("transcripcion.json")) {
            Ok(s) => serde_json::from_str(&s).with_context(|| crate::tf!("transcripcion.json inválido en {id}", "invalid transcripcion.json in {id}"))?,
            Err(_) => return Ok(()), // aún no procesada
        };
        let notas = std::fs::read_to_string(carpeta.join("notas.md")).unwrap_or_default();
        let titulo = crate::pipeline::titulo_de(&notas).unwrap_or_else(|| id.clone());
        let fecha = id.get(..16).unwrap_or(&id).replacen('_', " ", 1).replace('-', ":").replacen(':', "-", 2);

        let tx = self.db.unchecked_transaction()?;
        tx.execute("DELETE FROM reuniones WHERE id = ?1", params![id])?;
        tx.execute("DELETE FROM intervenciones WHERE reunion_id = ?1", params![id])?;
        tx.execute("DELETE FROM notas_fts WHERE reunion_id = ?1", params![id])?;
        tx.execute(
            "INSERT INTO reuniones (id, titulo, fecha, duracion_s, ruta, notas) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, titulo, fecha, t.duracion_s, carpeta.display().to_string(), notas],
        )?;
        {
            let mut st = tx.prepare("INSERT INTO intervenciones (reunion_id, inicio_ms, hablante, texto) VALUES (?1, ?2, ?3, ?4)")?;
            for i in &t.intervenciones {
                st.execute(params![id, i.inicio_ms as i64, t.nombre(&i.hablante), i.texto])?;
            }
        }
        tx.execute("INSERT INTO notas_fts (reunion_id, contenido) VALUES (?1, ?2)", params![id, notas])?;
        tx.commit()?;
        Ok(())
    }

    /// Recorre todas las carpetas y reconstruye el índice.
    pub fn reindexar_todo(&self) -> Result<usize> {
        let mut n = 0;
        for e in std::fs::read_dir(config::dir_reuniones())? {
            let p = e?.path();
            if p.is_dir() && p.join("transcripcion.json").exists() {
                self.indexar_carpeta(&p)?;
                n += 1;
            }
        }
        Ok(n)
    }

    /// Carpetas grabadas que aún no se han transcrito (más recientes primero).
    pub fn pendientes() -> Vec<std::path::PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir(config::dir_reuniones())
            .map(|it| {
                it.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir() && p.join("mic.wav").exists() && !p.join("transcripcion.json").exists())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v.reverse();
        v
    }

    pub fn listar(&self, limite: usize) -> Result<Vec<Reunion>> {
        let mut st = self.db.prepare("SELECT id, titulo, fecha, duracion_s, ruta FROM reuniones ORDER BY id DESC LIMIT ?1")?;
        let filas = st.query_map(params![limite as i64], |r| {
            Ok(Reunion {
                id: r.get(0)?,
                titulo: r.get(1)?,
                fecha: r.get(2)?,
                duracion_min: r.get::<_, Option<f64>>(3)?.map(|s| (s / 60.0 * 10.0).round() / 10.0),
                ruta: r.get(4)?,
            })
        })?;
        Ok(filas.collect::<Result<_, _>>()?)
    }

    /// Busca en lo que se dijo y en las notas. Admite la sintaxis de FTS5
    /// ("frase exacta", palabra*, OR, NOT).
    pub fn buscar(&self, consulta: &str, limite: usize) -> Result<Vec<Resultado>> {
        let q = preparar_consulta(consulta);
        let mut out = Vec::new();
        let mut st = self.db.prepare(
            "SELECT i.reunion_id, r.titulo, r.fecha, i.inicio_ms, i.hablante,
                    snippet(intervenciones, 3, '«', '»', ' … ', 24)
             FROM intervenciones i JOIN reuniones r ON r.id = i.reunion_id
             WHERE intervenciones MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let filas = st.query_map(params![q, limite as i64], |r| {
            Ok(Resultado {
                reunion_id: r.get(0)?,
                titulo: r.get(1)?,
                fecha: r.get(2)?,
                momento: reloj(r.get::<_, i64>(3)? as u64),
                hablante: r.get(4)?,
                fragmento: r.get(5)?,
            })
        })?;
        for f in filas {
            out.push(f?);
        }
        if out.len() < limite {
            let mut st = self.db.prepare(
                "SELECT n.reunion_id, r.titulo, r.fecha, snippet(notas_fts, 1, '«', '»', ' … ', 24)
                 FROM notas_fts n JOIN reuniones r ON r.id = n.reunion_id
                 WHERE notas_fts MATCH ?1 ORDER BY rank LIMIT ?2",
            )?;
            let filas = st.query_map(params![q, (limite - out.len()) as i64], |r| {
                Ok(Resultado {
                    reunion_id: r.get(0)?,
                    titulo: r.get(1)?,
                    fecha: r.get(2)?,
                    momento: "notas".into(),
                    hablante: String::new(),
                    fragmento: r.get(3)?,
                })
            })?;
            for f in filas {
                out.push(f?);
            }
        }
        Ok(out)
    }
}

/// Si la consulta no usa sintaxis FTS5, cada palabra se busca como prefijo.
fn preparar_consulta(c: &str) -> String {
    if c.contains('"') || c.contains(" OR ") || c.contains(" NOT ") || c.contains('*') {
        return c.to_string();
    }
    c.split_whitespace()
        .map(|p| p.chars().filter(|ch| ch.is_alphanumeric()).collect::<String>())
        .filter(|p| !p.is_empty())
        .map(|p| format!("\"{p}\"*"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stt::Intervencion;

    #[test]
    fn indexa_y_busca() {
        let tmp = std::env::temp_dir().join(format!("idx_{}", std::process::id()));
        let carpeta = tmp.join("2026-12-18_10-30_Acme");
        std::fs::create_dir_all(&carpeta).unwrap();
        let mut t = Transcripcion::default();
        t.duracion_s = Some(600.0);
        t.intervenciones = vec![
            Intervencion { hablante: "A".into(), inicio_ms: 61_000, fin_ms: 65_000, texto: "El presupuesto de marketing sube en enero".into() },
            Intervencion { hablante: "B".into(), inicio_ms: 70_000, fin_ms: 72_000, texto: "Perfecto, lo reviso".into() },
        ];
        t.nombres.insert("A".into(), "Laura".into());
        std::fs::write(carpeta.join("transcripcion.json"), serde_json::to_string(&t).unwrap()).unwrap();
        std::fs::write(carpeta.join("notas.md"), "# Plan con Acme\n## Decisiones\n- Aumentar inversión").unwrap();

        let idx = Indice::abrir_en(&tmp.join("indice.sqlite")).unwrap();
        idx.indexar_carpeta(&carpeta).unwrap();
        idx.indexar_carpeta(&carpeta).unwrap(); // reindexar no duplica

        let r = idx.buscar("presupuesto", 10).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].hablante, "Laura");
        assert_eq!(r[0].momento, "01:01");
        assert!(r[0].fragmento.contains("«presupuesto»"));

        let r = idx.buscar("inversion", 10).unwrap(); // sin tilde
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].momento, "notas");

        let l = idx.listar(10).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].titulo, "Plan con Acme");
        assert_eq!(l[0].fecha, "2026-12-18 10:30");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
