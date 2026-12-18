//! reuniones: línea de comandos del asistente de reuniones.

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};
use asistente_reuniones::indice::Indice;
use asistente_reuniones::{config, deteccion, grabar, mcp, pipeline, registro};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "reuniones", version, about = "Graba, transcribe y toma notas de tus reuniones")]
struct Cli {
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Graba micrófono + audio del sistema. Al terminar transcribe y genera notas.
    Grabar {
        /// Título de la reunión (se usa en el nombre de la carpeta)
        #[arg(short, long)]
        titulo: Option<String>,
        /// Contexto para las notas (participantes, proyecto, objetivo...)
        #[arg(short, long)]
        contexto: Option<String>,
        /// Parte del nombre del micrófono a usar (por defecto, el predeterminado)
        #[arg(long)]
        mic: Option<String>,
        /// Parte del nombre de la salida de audio a grabar (por defecto, la predeterminada)
        #[arg(long)]
        salida: Option<String>,
        /// Solo grabar; no transcribir ni generar notas
        #[arg(long)]
        solo_grabar: bool,
    },
    /// Transcribe y genera notas de una carpeta grabada o de cualquier archivo de audio/video.
    Procesar {
        ruta: PathBuf,
        #[arg(short, long)]
        contexto: Option<String>,
        /// Número de hablantes esperado (ayuda a separarlos mejor)
        #[arg(long)]
        hablantes: Option<u32>,
    },
    /// Vuelve a generar solo las notas a partir de transcripcion.md
    Notas {
        carpeta: PathBuf,
        #[arg(short, long)]
        contexto: Option<String>,
    },
    /// Busca en todo lo que se dijo en tus reuniones y en sus notas
    Buscar {
        consulta: Vec<String>,
        #[arg(short, long, default_value_t = 20)]
        limite: usize,
    },
    /// Lista las reuniones más recientes
    Lista {
        #[arg(short, long, default_value_t = 20)]
        limite: usize,
    },
    /// Reconstruye el índice de búsqueda desde las carpetas
    Indexar,
    /// Servidor MCP (stdio) para consultar tus reuniones desde Claude u otros agentes
    Mcp,
    /// Lista micrófonos y salidas de audio disponibles
    Dispositivos,
    /// Muestra qué apps están usando el micrófono ahora (para probar la detección)
    Detectar,
}

#[tokio::main]
async fn main() -> Result<()> {
    config::cargar_env();
    asistente_reuniones::idioma::iniciar();
    if std::env::args().len() == 1 {
        // Abierto con doble clic: mostrar la ayuda y esperar en vez de cerrarse.
        use clap::CommandFactory;
        let _ = Cli::command().print_help();
        println!("\n\nEste programa se usa desde PowerShell, por ejemplo:\n  .\\reuniones.exe grabar --titulo \"Cliente X\"\n\nPara grabar automáticamente tus llamadas abre reuniones-bandeja.exe.\n\nPresiona ENTER para cerrar.");
        let mut l = String::new();
        let _ = std::io::stdin().lock().read_line(&mut l);
        return Ok(());
    }
    let cli = Cli::parse();
    match cli.comando {
        Comando::Mcp => mcp::servir(),
        Comando::Dispositivos => grabar::listar_dispositivos(),
        Comando::Detectar => {
            let apps = deteccion::apps_usando_microfono();
            if apps.is_empty() {
                println!("Ninguna app está usando el micrófono ahora.");
            } else {
                println!("Apps usando el micrófono:");
                apps.iter().for_each(|a| println!("  - {a}"));
            }
            let vigiladas = config::apps_detectadas();
            match deteccion::llamada_activa(&vigiladas) {
                Some(a) => println!("\nLlamada detectada: {a} (se grabaría automáticamente)."),
                None => println!("\nNinguna de las apps vigiladas ({}) está en llamada.", vigiladas.join(", ")),
            }
            Ok(())
        }
        Comando::Grabar { titulo, contexto, mic, salida, solo_grabar } => {
            let carpeta = pipeline::carpeta_nueva(titulo.as_deref())?;
            let parar = Arc::new(AtomicBool::new(false));
            {
                let p = parar.clone();
                ctrlc::set_handler(move || p.store(true, Ordering::SeqCst))?;
                let p = parar.clone();
                std::thread::spawn(move || {
                    let mut linea = String::new();
                    let _ = std::io::stdin().lock().read_line(&mut linea);
                    p.store(true, Ordering::SeqCst);
                });
            }
            println!("Presiona ENTER (o Ctrl+C) para terminar.\n");
            let c2 = carpeta.clone();
            let g = tokio::task::spawn_blocking(move || grabar::grabar(&c2, mic.as_deref(), salida.as_deref(), parar)).await??;
            registro::linea(format!("Grabación terminada ({:.1} min) en {}", g.duracion.as_secs_f64() / 60.0, carpeta.display()));
            pipeline::guardar_metadatos(&carpeta, &g, titulo.as_deref(), contexto.as_deref(), "manual")?;
            if solo_grabar {
                println!("Para procesarla luego: reuniones procesar \"{}\"", carpeta.display());
                return Ok(());
            }
            let r = pipeline::procesar_carpeta(&carpeta, contexto.as_deref(), None).await?;
            println!("\n{}", r.notas);
            Ok(())
        }
        Comando::Procesar { ruta, contexto, hablantes } => {
            let r = if ruta.is_dir() {
                pipeline::procesar_carpeta(&ruta, contexto.as_deref(), hablantes).await?
            } else if ruta.is_file() {
                pipeline::procesar_archivo(&ruta, contexto.as_deref(), hablantes).await?
            } else {
                bail!("No existe {}", ruta.display());
            };
            println!("\n{}", r.notas);
            Ok(())
        }
        Comando::Notas { carpeta, contexto } => {
            let r = pipeline::rehacer_notas(&carpeta, contexto.as_deref()).await?;
            println!("\n{}", r.notas);
            Ok(())
        }
        Comando::Buscar { consulta, limite } => {
            let q = consulta.join(" ");
            let idx = Indice::abrir()?;
            let mut r = idx.buscar(&q, limite)?;
            if r.is_empty() && idx.listar(1)?.is_empty() && idx.reindexar_todo()? > 0 {
                r = idx.buscar(&q, limite)?;
            }
            if r.is_empty() {
                println!("Sin resultados para \"{q}\".");
            }
            for x in r {
                let quien = if x.hablante.is_empty() { String::new() } else { format!(" {}:", x.hablante) };
                println!("{} | {} [{}]{} {}", x.fecha, x.titulo, x.momento, quien, x.fragmento);
                println!("    id: {}", x.reunion_id);
            }
            Ok(())
        }
        Comando::Lista { limite } => {
            let idx = Indice::abrir()?;
            let mut l = idx.listar(limite)?;
            if l.is_empty() && idx.reindexar_todo()? > 0 {
                l = idx.listar(limite)?;
            }
            if l.is_empty() {
                println!("Aún no hay reuniones procesadas en {}", config::dir_reuniones().display());
            }
            for r in l {
                let d = r.duracion_min.map(|m| format!("{m} min")).unwrap_or_default();
                println!("{} | {} ({d})\n    {}", r.fecha, r.titulo, r.ruta);
            }
            Ok(())
        }
        Comando::Indexar => {
            let n = Indice::abrir()?.reindexar_todo()?;
            println!("Índice reconstruido: {n} reuniones.");
            Ok(())
        }
    }
}
