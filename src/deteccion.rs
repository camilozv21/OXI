//! Detecta si una app de reuniones (Zoom, Teams...) está usando el micrófono.
//! Windows guarda, por cada app, cuándo empezó y terminó de usar el micrófono en
//! HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone.
//! Si LastUsedTimeStop es 0, la app lo está usando ahora mismo.

/// Nombres (en minúsculas) de las apps que están usando el micrófono ahora.
pub fn apps_usando_microfono() -> Vec<String> {
    imp::apps_usando_microfono()
}

/// Todas las apps que alguna vez usaron el micrófono en este PC (nombres cortos
/// en minúsculas, sin repetir y sin contar a Oxi).
pub fn apps_con_microfono() -> Vec<String> {
    let mut v: Vec<String> = imp::apps_con_microfono().into_iter().filter(|n| !es_oxi(n)).collect();
    v.sort();
    v.dedup();
    v
}

/// Patrón para vigilar una app detectada: el nombre sin ".exe".
pub fn patron_de(nombre: &str) -> String {
    nombre.trim_end_matches(".exe").to_string()
}

/// Nombre legible: "obs64.exe" -> "Obs64", "microsoft.windowscamera_8wekyb3d8bbwe" -> "Windowscamera".
pub fn nombre_legible(nombre: &str) -> String {
    let base = nombre.trim_end_matches(".exe");
    let base = base.split('_').next().unwrap_or(base);
    let base = base.rsplit('.').next().unwrap_or(base);
    let mut c = base.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => nombre.to_string(),
    }
}

fn es_oxi(nombre: &str) -> bool {
    nombre.contains("reuniones") || nombre == "oxi.exe" || nombre.starts_with("oxi-")
}

/// ¿Alguna de las apps configuradas (DETECTAR_APPS) está en llamada?
pub fn llamada_activa(apps: &[String]) -> Option<String> {
    let en_uso = apps_usando_microfono();
    en_uso.into_iter().find(|nombre| apps.iter().any(|a| coincide(nombre, a)))
}

fn coincide(nombre_app: &str, patron: &str) -> bool {
    // No contar este mismo programa.
    if es_oxi(nombre_app) || patron.is_empty() {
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
        recorrer(true)
    }

    pub fn apps_con_microfono() -> Vec<String> {
        recorrer(false)
    }

    fn recorrer(solo_en_uso: bool) -> Vec<String> {
        let mut out = Vec::new();
        let Ok(raiz) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(RAIZ) else { return out };
        // Apps empaquetadas (Teams nuevo: MSTeams_8wekyb3d8bbwe, etc.)
        revisar(&raiz, &mut out, solo_en_uso);
        // Apps de escritorio clásicas: NonPackaged\C:#Users#...#Zoom.exe
        if let Ok(np) = raiz.open_subkey("NonPackaged") {
            revisar(&np, &mut out, solo_en_uso);
        }
        out
    }

    fn revisar(clave: &RegKey, out: &mut Vec<String>, solo_en_uso: bool) {
        for nombre in clave.enum_keys().flatten() {
            if nombre == "NonPackaged" {
                continue;
            }
            let Ok(sub) = clave.open_subkey(&nombre) else { continue };
            let inicio: u64 = sub.get_value("LastUsedTimeStart").unwrap_or(0);
            let fin: u64 = sub.get_value("LastUsedTimeStop").unwrap_or(1);
            if !solo_en_uso || (inicio > 0 && fin == 0) {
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

    pub fn apps_con_microfono() -> Vec<String> {
        // Para la vista previa en Linux.
        std::env::var("OXI_APPS_DEMO").map(|s| s.split(',').map(String::from).collect()).unwrap_or_default()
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
        assert!(!coincide("oxi.exe", "oxi"));
        assert_eq!(nombre_legible("obs64.exe"), "Obs64");
        assert_eq!(nombre_legible("microsoft.windowscamera_8wekyb3d8bbwe"), "Windowscamera");
        assert_eq!(patron_de("obs64.exe"), "obs64");
    }
}
