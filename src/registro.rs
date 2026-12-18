//! Mensajes de progreso: se muestran en la terminal (si hay) y se guardan en
//! `registro.log` dentro de la carpeta de reuniones (útil para la app de bandeja).

use std::collections::VecDeque;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

fn recientes_buf() -> &'static Mutex<VecDeque<String>> {
    static B: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();
    B.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// Últimos mensajes (para mostrarlos en la app).
pub fn recientes(n: usize) -> Vec<String> {
    let b = recientes_buf().lock().unwrap();
    b.iter().rev().take(n).rev().cloned().collect()
}

static SILENCIOSO: AtomicBool = AtomicBool::new(false);

/// En modo MCP la salida estándar es del protocolo: no se puede imprimir nada.
pub fn silenciar_consola() {
    SILENCIOSO.store(true, Ordering::SeqCst);
}

pub fn linea(msg: impl AsRef<str>) {
    let msg = msg.as_ref();
    if !SILENCIOSO.load(Ordering::SeqCst) {
        println!("{msg}");
    }
    {
        let hora = chrono::Local::now().format("%H:%M:%S");
        let mut b = recientes_buf().lock().unwrap();
        for l in msg.lines() {
            b.push_back(format!("{hora}  {l}"));
        }
        while b.len() > 200 {
            b.pop_front();
        }
    }
    let dir = crate::config::dir_reuniones();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("registro.log"))
    {
        let hora = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        for l in msg.lines() {
            let _ = writeln!(f, "[{hora}] {l}");
        }
    }
}
