//! Idioma de la interfaz (español / inglés). Se elige en Ajustes o se toma del sistema.

use std::sync::atomic::{AtomicBool, Ordering};

static INGLES: AtomicBool = AtomicBool::new(false);

/// Lee IDIOMA_APP (es | en) o, si no está, el idioma de Windows.
pub fn iniciar() {
    let valor = crate::config::var("IDIOMA_APP").unwrap_or_default().to_lowercase();
    let ingles = match valor.as_str() {
        "en" => true,
        "es" => false,
        _ => !sistema_en_espanol(),
    };
    fijar_ingles(ingles);
}

pub fn fijar_ingles(si: bool) {
    INGLES.store(si, Ordering::Relaxed);
}

pub fn ingles() -> bool {
    INGLES.load(Ordering::Relaxed)
}

pub fn es() -> bool {
    !ingles()
}

/// Código del idioma actual: "es" o "en".
pub fn codigo() -> &'static str {
    if ingles() { "en" } else { "es" }
}

/// Elige el texto según el idioma actual.
pub fn t(es: &'static str, en: &'static str) -> &'static str {
    if ingles() { en } else { es }
}

fn sistema_en_espanol() -> bool {
    #[cfg(windows)]
    {
        // LANG no existe en Windows; usamos el idioma de la interfaz del usuario.
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        // 0x0A = LANG_SPANISH (los 10 bits bajos del LANGID)
        (unsafe { GetUserDefaultUILanguage() } & 0x3ff) == 0x0a
    }
    #[cfg(not(windows))]
    {
        std::env::var("LANG").map(|l| l.starts_with("es")).unwrap_or(true)
    }
}

/// `tf!("texto {x}", "text {x}", args...)`: como `format!`, eligiendo el idioma.
#[macro_export]
macro_rules! tf {
    ($es:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::idioma::ingles() { format!($en $(, $a)*) } else { format!($es $(, $a)*) }
    };
}

/// Nombre de hablante para mostrar: los guardados ("Yo", "Hablante B"...) se traducen.
pub fn hablante(nombre: &str) -> String {
    if es() {
        return nombre.to_string();
    }
    match nombre {
        "Yo" => "Me".into(),
        "Otros participantes" => "Other participants".into(),
        n => match n.strip_prefix("Hablante ") {
            Some(x) => format!("Speaker {x}"),
            None => n.to_string(),
        },
    }
}
