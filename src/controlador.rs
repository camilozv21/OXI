//! Controlador en segundo plano: vigila llamadas, graba y procesa. La app (ventana
//! y bandeja) solo le manda órdenes y lee su estado.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::{config, deteccion, grabar, pipeline, registro};

#[derive(Clone, Debug, PartialEq)]
pub enum Fase {
    Esperando,
    Grabando { desde: Instant, app: Option<String>, carpeta: PathBuf },
    Procesando { carpeta: PathBuf },
}

#[derive(Clone, Debug)]
pub struct Estado {
    pub fase: Fase,
    pub automatico: bool,
    /// Última reunión terminada (carpeta, título).
    pub ultimo: Option<(PathBuf, String)>,
    pub ultimo_error: Option<String>,
    /// Sube cada vez que termina una reunión (para que la app refresque la lista).
    pub version: u64,
}

pub enum Orden {
    Grabar { titulo: Option<String>, contexto: Option<String> },
    Detener,
    Automatico(bool),
    Procesar { carpeta: PathBuf, solo_notas: bool },
    ProcesarArchivo(PathBuf),
}

#[derive(Clone)]
pub struct Controlador {
    pub estado: Arc<Mutex<Estado>>,
    tx: Sender<Orden>,
}

impl Controlador {
    pub fn iniciar(al_cambiar: impl Fn() + Send + 'static) -> Self {
        let estado = Arc::new(Mutex::new(Estado {
            fase: Fase::Esperando,
            automatico: config::grabar_automatico(),
            ultimo: None,
            ultimo_error: None,
            version: 0,
        }));
        let (tx, rx) = mpsc::channel();
        let e = estado.clone();
        let tx2 = tx.clone();
        std::thread::spawn(move || bucle(e, rx, tx2, Box::new(al_cambiar)));
        Self { estado, tx }
    }

    pub fn ordenar(&self, o: Orden) {
        let _ = self.tx.send(o);
    }

    pub fn estado(&self) -> Estado {
        self.estado.lock().unwrap().clone()
    }
}

/// Mensajes internos de los hilos de trabajo.
enum Hecho {
    Grabado { carpeta: PathBuf, duracion: Duration },
    Procesado(anyhow::Result<pipeline::Resultado>),
    ErrorGrabacion(String),
}

fn bucle(estado: Arc<Mutex<Estado>>, rx: Receiver<Orden>, _tx: Sender<Orden>, al_cambiar: Box<dyn Fn() + Send>) {
    let (htx, hrx) = mpsc::channel::<Hecho>();
    let mut parar: Option<(Arc<AtomicBool>, bool)> = None; // (bandera, automática)
    let mut sin_llamada: Option<Instant> = None;
    let mut contexto_actual: Option<String> = None;
    let mut ultima_revision = Instant::now() - Duration::from_secs(10);
    let mut cola: Vec<Orden> = Vec::new();

    let set = |f: &dyn Fn(&mut Estado)| {
        f(&mut estado.lock().unwrap());
        al_cambiar();
    };

    loop {
        while let Ok(o) = rx.try_recv() {
            cola.push(o);
        }
        let fase = estado.lock().unwrap().fase.clone();

        // Órdenes del usuario
        let pendientes = std::mem::take(&mut cola);
        for o in pendientes {
            match o {
                Orden::Automatico(v) => set(&|e| e.automatico = v),
                Orden::Detener => {
                    if let Some((p, _)) = &parar {
                        p.store(true, Ordering::SeqCst);
                    }
                }
                Orden::Grabar { titulo, contexto } => {
                    if matches!(fase, Fase::Esperando) && parar.is_none() {
                        contexto_actual = contexto.clone();
                        match empezar(titulo, contexto, None, htx.clone()) {
                            Ok((p, carpeta)) => {
                                parar = Some((p, false));
                                set(&|e| e.fase = Fase::Grabando { desde: Instant::now(), app: None, carpeta: carpeta.clone() });
                            }
                            Err(err) => set(&|e| e.ultimo_error = Some(format!("{err:#}"))),
                        }
                    }
                }
                Orden::Procesar { carpeta, solo_notas } => {
                    if matches!(fase, Fase::Esperando) {
                        set(&|e| e.fase = Fase::Procesando { carpeta: carpeta.clone() });
                        procesar(carpeta, None, solo_notas, htx.clone());
                    } else {
                        registro::linea(crate::idioma::t("Espera a que termine la reunión actual para reprocesar.", "Wait for the current meeting to finish before reprocessing."));
                    }
                }
                Orden::ProcesarArchivo(archivo) => {
                    if matches!(fase, Fase::Esperando) {
                        set(&|e| e.fase = Fase::Procesando { carpeta: archivo.clone() });
                        let h = htx.clone();
                        std::thread::spawn(move || {
                            let r = runtime().and_then(|rt| rt.block_on(pipeline::procesar_archivo(&archivo, None, None)));
                            let _ = h.send(Hecho::Procesado(r));
                        });
                    }
                }
            }
        }

        // Resultados de los hilos
        while let Ok(h) = hrx.try_recv() {
            match h {
                Hecho::Grabado { carpeta, duracion } => {
                    parar = None;
                    sin_llamada = None;
                    if duracion < Duration::from_secs(20) {
                        registro::linea(crate::idioma::t("Grabación de menos de 20 s: no se procesa.", "Recording shorter than 20 s: not processed."));
                        set(&|e| e.fase = Fase::Esperando);
                    } else if !config::faltantes().is_empty() {
                        let f = config::faltantes().join(", ");
                        registro::linea(crate::tf!("Grabación guardada. Para transcribirla falta configurar: {f}", "Recording saved. To transcribe it, set up: {f}"));
                        set(&|e| {
                            e.fase = Fase::Esperando;
                            e.ultimo_error = Some(crate::tf!("Falta configurar {f} en Ajustes. La grabación quedó guardada y puedes procesarla después.", "Set up {f} in Settings. The recording was saved and you can process it later."));
                            e.version += 1;
                        });
                    } else {
                        set(&|e| e.fase = Fase::Procesando { carpeta: carpeta.clone() });
                        procesar(carpeta, contexto_actual.take(), false, htx.clone());
                    }
                }
                Hecho::ErrorGrabacion(err) => {
                    parar = None;
                    registro::linea(crate::tf!("Error al grabar: {err}", "Recording error: {err}"));
                    set(&|e| {
                        e.fase = Fase::Esperando;
                        e.ultimo_error = Some(err.clone());
                    });
                }
                Hecho::Procesado(r) => match r {
                    Ok(res) => {
                        registro::linea(format!("Listo: {}", res.titulo));
                        notificar(crate::idioma::t("Notas listas", "Notes ready"), &res.titulo);
                        set(&|e| {
                            e.fase = Fase::Esperando;
                            e.ultimo = Some((res.carpeta.clone(), res.titulo.clone()));
                            e.ultimo_error = None;
                            e.version += 1;
                        });
                    }
                    Err(err) => {
                        registro::linea(crate::tf!("Error al procesar: {err:#}", "Processing error: {err:#}"));
                        notificar(crate::idioma::t("No pude procesar la reunión", "Couldn't process the meeting"), &format!("{err:#}"));
                        set(&|e| {
                            e.fase = Fase::Esperando;
                            e.ultimo_error = Some(format!("{err:#}"));
                            e.version += 1;
                        });
                    }
                },
            }
        }

        // Detección automática de llamadas
        if ultima_revision.elapsed() >= Duration::from_secs(3) {
            ultima_revision = Instant::now();
            let fase = estado.lock().unwrap().fase.clone();
            let auto = estado.lock().unwrap().automatico;
            let llamada = deteccion::llamada_activa(&config::apps_detectadas());
            match (&parar, llamada, &fase) {
                (None, Some(app), Fase::Esperando) if auto => {
                    let titulo = app.trim_end_matches(".exe").split('_').next().unwrap_or(&app).to_string();
                    registro::linea(crate::tf!("Llamada detectada en {app}. Grabando.", "Call detected in {app}. Recording."));
                    notificar(crate::idioma::t("Grabando reunión", "Recording meeting"), &crate::tf!("Llamada detectada en {titulo}", "Call detected in {titulo}"));
                    contexto_actual = None;
                    match empezar(Some(titulo), None, Some(app.clone()), htx.clone()) {
                        Ok((p, carpeta)) => {
                            parar = Some((p, true));
                            set(&|e| e.fase = Fase::Grabando { desde: Instant::now(), app: Some(app.clone()), carpeta: carpeta.clone() });
                        }
                        Err(err) => set(&|e| e.ultimo_error = Some(format!("{err:#}"))),
                    }
                }
                (Some((p, true)), None, _) => {
                    let desde = *sin_llamada.get_or_insert_with(Instant::now);
                    if desde.elapsed() >= Duration::from_secs(config::segundos_fin_llamada()) {
                        registro::linea(crate::idioma::t("La llamada terminó.", "The call ended."));
                        p.store(true, Ordering::SeqCst);
                    }
                }
                (Some(_), Some(_), _) => sin_llamada = None,
                _ => {}
            }
        }

        std::thread::sleep(Duration::from_millis(200));
    }
}

fn runtime() -> anyhow::Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread().enable_all().build()?)
}

fn empezar(
    titulo: Option<String>,
    contexto: Option<String>,
    app: Option<String>,
    htx: Sender<Hecho>,
) -> anyhow::Result<(Arc<AtomicBool>, PathBuf)> {
    let carpeta = pipeline::carpeta_nueva(titulo.as_deref())?;
    let parar = Arc::new(AtomicBool::new(false));
    let p = parar.clone();
    let c = carpeta.clone();
    std::thread::spawn(move || {
        match grabar::grabar(&c, config::microfono().as_deref(), config::salida_audio().as_deref(), p) {
            Ok(g) => {
                let origen = if app.is_some() { "automatica" } else { "manual" };
                let _ = pipeline::guardar_metadatos(&c, &g, titulo.as_deref(), contexto.as_deref(), origen);
                let _ = htx.send(Hecho::Grabado { carpeta: c, duracion: g.duracion });
            }
            Err(e) => {
                let _ = htx.send(Hecho::ErrorGrabacion(format!("{e:#}")));
            }
        }
    });
    Ok((parar, carpeta))
}

fn procesar(carpeta: PathBuf, contexto: Option<String>, solo_notas: bool, htx: Sender<Hecho>) {
    std::thread::spawn(move || {
        let r = runtime().and_then(|rt| {
            rt.block_on(async {
                if solo_notas {
                    pipeline::rehacer_notas(&carpeta, contexto.as_deref()).await
                } else {
                    pipeline::procesar_carpeta(&carpeta, contexto.as_deref(), None).await
                }
            })
        });
        let _ = htx.send(Hecho::Procesado(r));
    });
}

pub fn notificar(titulo: &str, cuerpo: &str) {
    #[cfg(windows)]
    {
        let _ = notify_rust::Notification::new().summary(titulo).body(cuerpo).show();
    }
    #[cfg(not(windows))]
    {
        let _ = (titulo, cuerpo);
    }
}
