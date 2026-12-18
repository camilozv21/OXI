//! Detecta si una app de reuniones (Zoom, Teams...) está usando el micrófono.
//! Windows guarda, por cada app, cuándo empezó y terminó de usar el micrófono en
//! HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone.
//! Si LastUsedTimeStop es 0, la app lo está usando ahora mismo.

/// Nombres (en minúsculas) de las apps que están usando el micrófono ahora.
pub fn apps_usando_microfono() -> Vec<String> {
    imp::apps_usando_microfono()
}

/// ¿Alguna de las apps configuradas (DETECTAR_APPS) está en llamada?
pub fn llamada_activa(apps: &[String]) -> Option<String> {
    let en_uso = apps_usando_microfono();
    en_uso.into_iter().find(|nombre| apps.iter().any(|a| coincide(nombre, a)))
}

fn coincide(nombre_app: &str, patron: &str) -> bool {
    // No contar este mismo programa.
    if nombre_app.contains("reuniones") {
        return false;
    }
    nombre_app.contains(patron)
}

#[cfg(windows)]
mod imp {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const RAIZ: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

    pub fn apps_usando_microfono() -> Vec<String> {
        let mut out = Vec::new();
        let Ok(raiz) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(RAIZ) else { return out };
        // Apps empaquetadas (Teams nuevo: MSTeams_8wekyb3d8bbwe, etc.)
        revisar(&raiz, &mut out);
        // Apps de escritorio clásicas: NonPackaged\C:#Users#...#Zoom.exe
        if let Ok(np) = raiz.open_subkey("NonPackaged") {
            revisar(&np, &mut out);
        }
        out
    }

    fn revisar(clave: &RegKey, out: &mut Vec<String>) {
        for nombre in clave.enum_keys().flatten() {
            if nombre == "NonPackaged" {
                continue;
            }
            let Ok(sub) = clave.open_subkey(&nombre) else { continue };
            let inicio: u64 = sub.get_value("LastUsedTimeStart").unwrap_or(0);
            let fin: u64 = sub.get_value("LastUsedTimeStop").unwrap_or(1);
            if inicio > 0 && fin == 0 {
                let corto = nombre.rsplit('#').next().unwrap_or(&nombre).to_lowercase();
                out.push(corto);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn apps_usando_microfono() -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coincidencias() {
        assert!(coincide("zoom.exe", "zoom"));
        assert!(coincide("msteams_8wekyb3d8bbwe", "teams"));
        assert!(!coincide("reuniones-bandeja.exe", "reuniones"));
        assert!(!coincide("chrome.exe", "zoom"));
    }
}
