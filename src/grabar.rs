//! Captura de audio en Windows (WASAPI):
//! - el micrófono (lo que dices tú)
//! - el audio del sistema en modo "loopback" (lo que dicen los demás en Zoom, Teams, Meet...)
//!
//! Cada fuente se guarda en su propio WAV. El loopback de WASAPI deja de entregar
//! datos cuando no suena nada, así que se rellenan esos silencios con ceros para que
//! las dos pistas queden alineadas en el tiempo.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat};

static NIVEL_MIC: AtomicU32 = AtomicU32::new(0);
static NIVEL_SIS: AtomicU32 = AtomicU32::new(0);

/// Nivel actual (0..1) del micrófono y del audio del sistema, para medidores en la app.
pub fn niveles() -> (f32, f32) {
    (f32::from_bits(NIVEL_MIC.load(Ordering::Relaxed)), f32::from_bits(NIVEL_SIS.load(Ordering::Relaxed)))
}

/// Si una pista va más de este tiempo por detrás del reloj, se rellena con silencio.
const MAX_HUECO: Duration = Duration::from_millis(200);

pub struct Pista {
    #[allow(dead_code)]
    pub ruta: PathBuf,
    pub nombre_dispositivo: String,
}

pub struct Grabacion {
    pub mic: Pista,
    pub sistema: Pista,
    pub duracion: Duration,
}

pub fn listar_dispositivos() -> Result<()> {
    let host = cpal::default_host();
    println!("{}", crate::tf!("Sistema de audio: {}", "Audio host: {}", host.id().name()));
    let def_in = host.default_input_device().and_then(|d| nombre(&d).ok());
    let def_out = host.default_output_device().and_then(|d| nombre(&d).ok());
    println!("{}", crate::idioma::t("\nMicrófonos (entrada):", "\nMicrophones (input):"));
    for d in host.input_devices()? {
        let n = nombre(&d).unwrap_or_default();
        let marca = if Some(&n) == def_in.as_ref() { "  <- predeterminado" } else { "" };
        println!("  - {n}{marca}");
    }
    println!("{}", crate::idioma::t("\nSalidas (se graban en modo loopback):", "\nOutputs (recorded in loopback mode):"));
    for d in host.output_devices()? {
        let n = nombre(&d).unwrap_or_default();
        let marca = if Some(&n) == def_out.as_ref() { "  <- predeterminado" } else { "" };
        println!("  - {n}{marca}");
    }
    Ok(())
}

/// Nombres de micrófonos y salidas disponibles (para elegir en la app).
pub fn nombres_dispositivos() -> (Vec<String>, Vec<String>) {
    let host = cpal::default_host();
    let ent = host.input_devices().map(|it| it.filter_map(|d| nombre(&d).ok()).collect()).unwrap_or_default();
    let sal = host.output_devices().map(|it| it.filter_map(|d| nombre(&d).ok()).collect()).unwrap_or_default();
    (ent, sal)
}

fn nombre(d: &cpal::Device) -> Result<String> {
    Ok(d.description()?.name().to_string())
}

fn buscar(lista: impl Iterator<Item = cpal::Device>, filtro: &str) -> Option<cpal::Device> {
    let f = filtro.to_lowercase();
    lista.into_iter().find(|d| nombre(d).map(|n| n.to_lowercase().contains(&f)).unwrap_or(false))
}

/// Graba micrófono + sistema hasta que `parar` se ponga en true.
pub fn grabar(
    carpeta: &Path,
    mic_filtro: Option<&str>,
    salida_filtro: Option<&str>,
    parar: Arc<AtomicBool>,
) -> Result<Grabacion> {
    let host = cpal::default_host();

    let mic = match mic_filtro {
        Some(f) => buscar(host.input_devices()?, f)
            .ok_or_else(|| anyhow!("{}", crate::tf!("No encontré un micrófono que contenga \"{f}\"", "No microphone matching \"{f}\" was found")))?,
        None => host
            .default_input_device()
            .ok_or_else(|| anyhow!("{}", crate::tf!("No hay micrófono predeterminado", "No default microphone")))?,
    };
    let salida = match salida_filtro {
        Some(f) => buscar(host.output_devices()?, f)
            .ok_or_else(|| anyhow!("{}", crate::tf!("No encontré una salida que contenga \"{f}\"", "No output matching \"{f}\" was found")))?,
        None => host
            .default_output_device()
            .ok_or_else(|| anyhow!("{}", crate::tf!("No hay salida de audio predeterminada", "No default audio output")))?,
    };

    let ruta_mic = carpeta.join("mic.wav");
    let ruta_sis = carpeta.join("sistema.wav");

    let mic_cfg = mic.default_input_config().context(crate::idioma::t("config del micrófono", "microphone config"))?;
    // Loopback: se abre un stream de ENTRADA sobre el dispositivo de SALIDA.
    let sis_cfg = salida.default_output_config().context(crate::idioma::t("config de la salida", "output config"))?;

    let inicio = Instant::now();
    let (s_mic, h_mic) = abrir(&mic, mic_cfg, &ruta_mic, inicio, &NIVEL_MIC)?;
    let (s_sis, h_sis) = abrir(&salida, sis_cfg, &ruta_sis, inicio, &NIVEL_SIS)?;
    s_mic.play()?;
    s_sis.play()?;

    let n_mic = nombre(&mic).unwrap_or_default();
    let n_sis = nombre(&salida).unwrap_or_default();
    crate::registro::linea(crate::tf!("Grabando micrófono: {n_mic}", "Recording microphone: {n_mic}"));
    crate::registro::linea(crate::tf!("Grabando sistema:   {n_sis}", "Recording system:     {n_sis}"));

    let mut ultimo = 0u64;
    while !parar.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(250));
        let s = inicio.elapsed().as_secs();
        if s != ultimo && s % 30 == 0 {
            crate::registro::linea(format!("  ... {:02}:{:02} grabados", s / 60, s % 60));
        }
        ultimo = s;
    }
    let duracion = inicio.elapsed();
    NIVEL_MIC.store(0, Ordering::Relaxed);
    NIVEL_SIS.store(0, Ordering::Relaxed);
    drop(s_mic);
    drop(s_sis);
    h_mic.join().map_err(|_| anyhow!("{}", crate::tf!("falló el hilo del micrófono", "microphone thread failed")))??;
    h_sis.join().map_err(|_| anyhow!("{}", crate::tf!("falló el hilo del sistema", "system audio thread failed")))??;

    Ok(Grabacion {
        mic: Pista { ruta: ruta_mic, nombre_dispositivo: n_mic },
        sistema: Pista { ruta: ruta_sis, nombre_dispositivo: n_sis },
        duracion,
    })
}

/// Bloque de muestras (ya en f32, intercaladas por canal) con el instante en que llegó.
struct Bloque {
    muestras: Vec<f32>,
    llegada: Instant,
}

fn abrir(
    dispositivo: &cpal::Device,
    cfg: cpal::SupportedStreamConfig,
    ruta: &Path,
    inicio: Instant,
    nivel: &'static AtomicU32,
) -> Result<(cpal::Stream, JoinHandle<Result<()>>)> {
    let canales = cfg.channels();
    let tasa = cfg.sample_rate() as u32;
    let formato = cfg.sample_format();
    let (tx, rx) = mpsc::channel::<Bloque>();

    let spec = hound::WavSpec {
        channels: canales,
        sample_rate: tasa,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let escritor = hound::WavWriter::create(ruta, spec)
        .with_context(|| crate::tf!("no pude crear {}", "couldn't create {}", ruta.display()))?;
    let hilo = std::thread::spawn(move || escribir(rx, escritor, canales, tasa, inicio));

    let err_fn = |e: cpal::Error| eprintln!("{}", crate::tf!("Error de audio: {e}", "Audio error: {e}"));
    let config: cpal::StreamConfig = cfg.into();
    let stream = match formato {
        SampleFormat::F32 => construir::<f32>(dispositivo, &config, tx, err_fn, nivel)?,
        SampleFormat::I16 => construir::<i16>(dispositivo, &config, tx, err_fn, nivel)?,
        SampleFormat::I32 => construir::<i32>(dispositivo, &config, tx, err_fn, nivel)?,
        SampleFormat::U16 => construir::<u16>(dispositivo, &config, tx, err_fn, nivel)?,
        otro => return Err(anyhow!("{}", crate::tf!("Formato de audio no soportado: {otro}", "Unsupported audio format: {otro}"))),
    };
    Ok((stream, hilo))
}

fn construir<T>(
    dispositivo: &cpal::Device,
    config: &cpal::StreamConfig,
    tx: Sender<Bloque>,
    err_fn: impl FnMut(cpal::Error) + Send + 'static,
    nivel: &'static AtomicU32,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let stream = dispositivo.build_input_stream(
        config.clone(),
        move |data: &[T], _: &_| {
            let muestras: Vec<f32> = data.iter().map(|s| s.to_sample::<f32>()).collect();
            let pico = muestras.iter().fold(0f32, |p, v| p.max(v.abs()));
            nivel.store(pico.to_bits(), Ordering::Relaxed);
            let _ = tx.send(Bloque { muestras, llegada: Instant::now() });
        },
        err_fn,
        None,
    )?;
    Ok(stream)
}

fn escribir(
    rx: Receiver<Bloque>,
    mut escritor: hound::WavWriter<BufWriter<File>>,
    canales: u16,
    tasa: u32,
    inicio: Instant,
) -> Result<()> {
    let canales = canales as u64;
    let mut cuadros_escritos: u64 = 0;
    let max_hueco = (MAX_HUECO.as_secs_f64() * tasa as f64) as u64;
    for bloque in rx {
        let cuadros_bloque = bloque.muestras.len() as u64 / canales;
        // Dónde debería empezar este bloque según el reloj.
        let fin_esperado = (bloque.llegada.duration_since(inicio).as_secs_f64() * tasa as f64) as u64;
        let inicio_esperado = fin_esperado.saturating_sub(cuadros_bloque);
        if inicio_esperado > cuadros_escritos + max_hueco {
            let faltan = inicio_esperado - cuadros_escritos;
            for _ in 0..faltan * canales {
                escritor.write_sample(0i16)?;
            }
            cuadros_escritos += faltan;
        }
        for s in bloque.muestras {
            escritor.write_sample(i16::from_sample(s.clamp(-1.0, 1.0)))?;
        }
        cuadros_escritos += cuadros_bloque;
    }
    escritor.finalize()?;
    Ok(())
}
