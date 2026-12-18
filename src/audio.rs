//! Utilidades de audio: cargar un WAV como mono 16 kHz (en streaming, para no
//! llenar la memoria en reuniones largas), mezclar pistas y medir energía.

use std::path::Path;

use anyhow::{Context, Result};

pub const TASA: u32 = 16_000;

/// Pista mono a 16 kHz en enteros de 16 bits (115 MB por hora).
pub type Pista = Vec<i16>;

/// Lee un WAV (cualquier tasa y número de canales) y lo devuelve mono a 16 kHz.
pub fn cargar_mono_16k(ruta: &Path) -> Result<Pista> {
    let mut lector =
        hound::WavReader::open(ruta).with_context(|| format!("no pude abrir {}", ruta.display()))?;
    let spec = lector.spec();
    let canales = spec.channels.max(1) as usize;
    let mut conv = Remuestreador::new(spec.sample_rate, TASA);

    let mut cuadro = 0f32;
    let mut n = 0usize;
    let mut empujar = |v: f32, conv: &mut Remuestreador| {
        cuadro += v;
        n += 1;
        if n == canales {
            conv.empujar(cuadro / canales as f32);
            cuadro = 0.0;
            n = 0;
        }
    };
    match spec.sample_format {
        hound::SampleFormat::Float => {
            for s in lector.samples::<f32>() {
                empujar(s?, &mut conv);
            }
        }
        hound::SampleFormat::Int => {
            let escala = (1i64 << (spec.bits_per_sample - 1)) as f32;
            for s in lector.samples::<i32>() {
                empujar(s? as f32 / escala, &mut conv);
            }
        }
    }
    Ok(conv.terminar())
}

/// Remuestreo en streaming: promedio por ventana al bajar de tasa (antialiasing
/// básico) e interpolación lineal al subir. Suficiente para voz.
pub struct Remuestreador {
    razon: f64,
    pos: u64,
    acumulado: f32,
    cuenta: u32,
    salida: Pista,
    anterior: Option<f32>,
}

impl Remuestreador {
    pub fn new(de: u32, a: u32) -> Self {
        Self { razon: de as f64 / a as f64, pos: 0, acumulado: 0.0, cuenta: 0, salida: Vec::new(), anterior: None }
    }

    fn a_i16(v: f32) -> i16 {
        (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
    }

    pub fn empujar(&mut self, v: f32) {
        if self.razon >= 1.0 {
            // Bajar de tasa: cada muestra de entrada pertenece a la salida floor(pos / razón).
            let destino = (self.pos as f64 / self.razon) as usize;
            if destino > self.salida.len() && self.cuenta > 0 {
                self.salida.push(Self::a_i16(self.acumulado / self.cuenta as f32));
                self.acumulado = 0.0;
                self.cuenta = 0;
            }
            self.acumulado += v;
            self.cuenta += 1;
        } else {
            // Subir de tasa: interpola entre la muestra anterior y esta.
            let previa = self.anterior.unwrap_or(v);
            let t_fin = (self.pos + 1) as f64;
            loop {
                let t = self.salida.len() as f64 * self.razon;
                if t >= t_fin {
                    break;
                }
                let frac = (t - self.pos as f64).clamp(0.0, 1.0) as f32;
                self.salida.push(Self::a_i16(previa + (v - previa) * frac));
            }
            self.anterior = Some(v);
        }
        self.pos += 1;
    }

    pub fn terminar(mut self) -> Pista {
        if self.razon >= 1.0 && self.cuenta > 0 {
            self.salida.push(Self::a_i16(self.acumulado / self.cuenta as f32));
        }
        self.salida
    }
}

/// Mezcla dos pistas y la guarda como WAV mono 16 kHz, normalizando para que no sature.
pub fn guardar_mezcla(ruta: &Path, a: &[i16], b: &[i16]) -> Result<()> {
    let n = a.len().max(b.len());
    let suma = |i: usize| a.get(i).copied().unwrap_or(0) as i32 + b.get(i).copied().unwrap_or(0) as i32;
    let pico = (0..n).map(|i| suma(i).abs()).max().unwrap_or(0);
    let limite = (i16::MAX as f32 * 0.98) as i32;
    let g = if pico > limite { limite as f32 / pico as f32 } else { 1.0 };
    let mut w = hound::WavWriter::create(ruta, spec_16k())?;
    for i in 0..n {
        w.write_sample((suma(i) as f32 * g) as i16)?;
    }
    w.finalize()?;
    Ok(())
}

pub fn guardar(ruta: &Path, pista: &[i16]) -> Result<()> {
    let mut w = hound::WavWriter::create(ruta, spec_16k())?;
    for &s in pista {
        w.write_sample(s)?;
    }
    w.finalize()?;
    Ok(())
}

fn spec_16k() -> hound::WavSpec {
    hound::WavSpec { channels: 1, sample_rate: TASA, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }
}

/// Energía RMS (0..1) del tramo [desde_ms, hasta_ms) de una pista.
pub fn rms(pista: &[i16], desde_ms: u64, hasta_ms: u64) -> f32 {
    let i = ((desde_ms * TASA as u64) / 1000) as usize;
    let j = (((hasta_ms * TASA as u64) / 1000) as usize).min(pista.len());
    if i >= j {
        return 0.0;
    }
    let s: f64 = pista[i..j].iter().map(|&v| (v as f64 / i16::MAX as f64).powi(2)).sum();
    (s / (j - i) as f64).sqrt() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remuestrear(x: &[f32], de: u32, a: u32) -> Pista {
        let mut r = Remuestreador::new(de, a);
        x.iter().for_each(|&v| r.empujar(v));
        r.terminar()
    }

    #[test]
    fn baja_de_48k_a_16k() {
        let y = remuestrear(&vec![0.5f32; 48_000], 48_000, 16_000);
        assert_eq!(y.len(), 16_000);
        assert!((y[100] as f32 / i16::MAX as f32 - 0.5).abs() < 1e-3);
    }

    #[test]
    fn baja_de_44k1_a_16k() {
        let y = remuestrear(&vec![0.25f32; 44_100], 44_100, 16_000);
        assert!((y.len() as i64 - 16_000).abs() <= 1, "largo {}", y.len());
    }

    #[test]
    fn sube_de_8k_a_16k() {
        let y = remuestrear(&vec![0.5f32; 8_000], 8_000, 16_000);
        assert!((y.len() as i64 - 16_000).abs() <= 2, "largo {}", y.len());
    }

    #[test]
    fn rms_tramo() {
        let p = vec![i16::MAX; 16_000];
        assert!((rms(&p, 0, 500) - 1.0).abs() < 1e-4);
        assert_eq!(rms(&p, 2000, 3000), 0.0);
    }

    #[test]
    fn mezcla_wav() {
        let dir = std::env::temp_dir().join("mezcla_test.wav");
        guardar_mezcla(&dir, &[30_000, 30_000], &[30_000]).unwrap();
        let r: Vec<i16> = hound::WavReader::open(&dir).unwrap().samples::<i16>().map(|s| s.unwrap()).collect();
        assert_eq!(r.len(), 2);
        assert!(r.iter().all(|&v| v <= (i16::MAX as f32 * 0.98) as i16 + 1));
    }
}
