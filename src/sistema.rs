//! Utilidades del sistema operativo: abrir archivos/carpetas e iniciar con Windows.

use std::path::Path;

/// Abre un archivo o carpeta con la app predeterminada de Windows.
pub fn abrir(ruta: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(ruta).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(ruta).spawn();
}

#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const NOMBRE: &str = "Oxi";
#[cfg(windows)]
const NOMBRE_VIEJO: &str = "AsistenteReuniones";

/// ¿La app arranca sola al iniciar sesión en Windows?
pub fn inicio_windows() -> bool {
    #[cfg(windows)]
    {
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(RUN)
            .and_then(|k| k.get_value::<String, _>(NOMBRE))
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn fijar_inicio_windows(activar: bool) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN)?;
        let _ = k.delete_value(NOMBRE_VIEJO);
        if activar {
            let exe = std::env::current_exe()?;
            k.set_value(NOMBRE, &format!("\"{}\" --minimizada", exe.display()))
        } else {
            k.delete_value(NOMBRE).or(Ok(()))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = activar;
        Ok(())
    }
}
