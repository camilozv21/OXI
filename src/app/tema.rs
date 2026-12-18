//! Sistema visual: tema oscuro neutro con acento naranja, tipografía Segoe UI
//! e íconos Segoe Fluent / MDL2 (los nativos de Windows), y componentes reutilizables.

use asistente_reuniones::idioma::t as tx;
use asistente_reuniones::tf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use asistente_reuniones::controlador::{Estado, Fase};
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};

// ---------- Paleta ----------
pub const FONDO: Color32 = Color32::from_rgb(19, 19, 21);
pub const FONDO_LATERAL: Color32 = Color32::from_rgb(13, 13, 15);
pub const TARJETA: Color32 = Color32::from_rgb(27, 27, 30);
pub const TARJETA_ALTA: Color32 = Color32::from_rgb(33, 33, 37);
pub const BORDE: Color32 = Color32::from_rgb(44, 44, 49);
pub const CAMPO: Color32 = Color32::from_rgb(15, 15, 17);
pub const ACENTO: Color32 = Color32::from_rgb(240, 114, 41);
pub const ACENTO_CLARO: Color32 = Color32::from_rgb(255, 150, 84);
pub const ACENTO_SUAVE: Color32 = Color32::from_rgb(62, 36, 22);
pub const ROJO: Color32 = Color32::from_rgb(232, 72, 72);
pub const AMBAR: Color32 = Color32::from_rgb(242, 170, 50);
pub const VERDE: Color32 = Color32::from_rgb(52, 190, 120);
pub const TEXTO: Color32 = Color32::from_rgb(237, 237, 240);
pub const TEXTO_MEDIO: Color32 = Color32::from_rgb(190, 190, 197);
pub const TEXTO_SUAVE: Color32 = Color32::from_rgb(138, 138, 148);

// ---------- Íconos (Segoe Fluent Icons / Segoe MDL2 Assets) ----------
pub mod ic {
    pub const MICROFONO: &str = "\u{E720}";
    pub const GRABAR: &str = "\u{E7C8}";
    pub const DETENER: &str = "\u{E71A}";
    pub const BIBLIOTECA: &str = "\u{E8F1}";
    pub const AJUSTES: &str = "\u{E713}";
    pub const BUSCAR: &str = "\u{E721}";
    pub const CARPETA: &str = "\u{E8B7}";
    pub const COPIAR: &str = "\u{E8C8}";
    pub const REPRODUCIR: &str = "\u{E768}";
    pub const ACTUALIZAR: &str = "\u{E72C}";
    pub const SUBIR: &str = "\u{E898}";
    pub const DOCUMENTO: &str = "\u{E8A5}";
    pub const PERSONAS: &str = "\u{E716}";
    pub const RELOJ: &str = "\u{E823}";
    pub const CALENDARIO: &str = "\u{E787}";
    pub const VER: &str = "\u{E890}";
    pub const OCULTAR: &str = "\u{ED1A}";
    pub const GUARDAR: &str = "\u{E74E}";
    pub const INFO: &str = "\u{E946}";
    pub const AVISO: &str = "\u{E7BA}";
    pub const ERROR: &str = "\u{E783}";
    pub const CHECK: &str = "\u{E73E}";
    pub const ATRAS: &str = "\u{E76B}";
    pub const MAS: &str = "\u{E712}";
    pub const RAYO: &str = "\u{E945}";
    pub const LLAVE: &str = "\u{E8D7}";
    pub const AUDIO: &str = "\u{E8D6}";
    pub const ABRIR: &str = "\u{E8A7}";
    pub const CHAT: &str = "\u{E8F2}";
    pub const IDIOMA: &str = "\u{E774}";
}

/// Familia semibold (títulos, botones).
pub fn semi() -> FontFamily {
    FontFamily::Name("semi".into())
}

pub fn f_semi(tam: f32) -> FontId {
    FontId::new(tam, semi())
}

pub fn f(tam: f32) -> FontId {
    FontId::proportional(tam)
}

fn leer(nombres: &[&str]) -> Option<Vec<u8>> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    nombres.iter().find_map(|n| std::fs::read(format!(r"{dir}\Fonts\{n}")).ok())
}

fn cargar_fuentes(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let mut agregar = |clave: &str, archivos: &[&str]| -> bool {
        match leer(archivos) {
            Some(b) => {
                defs.font_data.insert(clave.into(), Arc::new(egui::FontData::from_owned(b)));
                true
            }
            None => false,
        }
    };
    let normal = agregar("segoe", &["segoeui.ttf"]);
    let semibold = agregar("segoe-semi", &["seguisb.ttf", "segoeuib.ttf"]);
    let iconos = agregar("iconos", &["SegoeIcons.ttf", "segmdl2.ttf"]);
    let mono = agregar("consolas", &["consola.ttf"]);

    let base: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut prop = Vec::new();
    if normal {
        prop.push("segoe".to_string());
    }
    if iconos {
        prop.push("iconos".to_string());
    }
    prop.extend(base.iter().cloned());
    let mut semi_f = Vec::new();
    if semibold {
        semi_f.push("segoe-semi".to_string());
    } else if normal {
        semi_f.push("segoe".to_string());
    }
    if iconos {
        semi_f.push("iconos".to_string());
    }
    semi_f.extend(base.iter().cloned());
    defs.families.insert(FontFamily::Proportional, prop);
    defs.families.insert(semi(), semi_f);
    if mono {
        defs.families.entry(FontFamily::Monospace).or_default().insert(0, "consolas".into());
    }
    ctx.set_fonts(defs);
}

pub fn aplicar(ctx: &egui::Context) {
    cargar_fuentes(ctx);
    ctx.set_visuals(egui::Visuals::dark());
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(14.0, 7.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.combo_height = 320.0;
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = true;
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.panel_fill = FONDO;
        v.window_fill = TARJETA_ALTA;
        v.window_stroke = Stroke::new(1.0, BORDE);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(10);
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(120) };
        v.extreme_bg_color = CAMPO;
        v.faint_bg_color = TARJETA;
        v.override_text_color = Some(TEXTO);
        v.selection.bg_fill = ACENTO.gamma_multiply(0.45);
        v.selection.stroke = Stroke::new(1.5, ACENTO);
        v.hyperlink_color = ACENTO_CLARO;
        v.text_cursor.stroke = Stroke::new(2.0, ACENTO);
        v.slider_trailing_fill = true;
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(8);
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDE);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXTO_MEDIO);
        v.widgets.inactive.weak_bg_fill = TARJETA_ALTA;
        v.widgets.inactive.bg_fill = Color32::from_rgb(52, 52, 58);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDE);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXTO);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(42, 42, 47);
        v.widgets.hovered.bg_fill = Color32::from_rgb(64, 64, 72);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(66, 66, 74));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXTO);
        v.widgets.active.weak_bg_fill = Color32::from_rgb(50, 50, 56);
        v.widgets.active.bg_fill = ACENTO;
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACENTO);
        v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        v.widgets.open.weak_bg_fill = TARJETA_ALTA;
        v.widgets.open.bg_stroke = Stroke::new(1.0, ACENTO);
        s.text_styles.insert(egui::TextStyle::Heading, f_semi(26.0));
        s.text_styles.insert(egui::TextStyle::Body, f(14.5));
        s.text_styles.insert(egui::TextStyle::Button, f(14.0));
        s.text_styles.insert(egui::TextStyle::Small, f(12.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(13.0));
    });
}

// ---------- Responsive ----------

/// Ancho a partir del cual una vista usa dos columnas.
pub const ANCHO_AMPLIO: f32 = 900.0;

// ---------- Contenedores ----------

pub fn marco_tarjeta() -> egui::Frame {
    egui::Frame::new()
        .fill(TARJETA)
        .stroke(Stroke::new(1.0, BORDE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(20))
        .shadow(egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(50) })
}

/// Tarjeta con fondo, borde y sombra suave.
pub fn tarjeta<R>(ui: &mut egui::Ui, contenido: impl FnOnce(&mut egui::Ui) -> R) -> R {
    marco_tarjeta()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contenido(ui)
        })
        .inner
}

/// Contenido centrado con ancho máximo (para lectura cómoda en ventanas grandes).
pub fn centrado<R>(ui: &mut egui::Ui, max: f32, contenido: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let ancho = ui.available_width();
    let usar = ancho.min(max);
    let margen = ((ancho - usar) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.add_space(margen);
        ui.vertical(|ui| {
            ui.set_width(usar);
            contenido(ui)
        })
        .inner
    })
    .inner
}

/// Encabezado de página: título grande y subtítulo.
pub fn encabezado(ui: &mut egui::Ui, titulo: &str, sub: &str) {
    ui.label(RichText::new(titulo).font(f_semi(26.0)).color(TEXTO));
    if !sub.is_empty() {
        ui.add_space(-2.0);
        ui.label(RichText::new(sub).color(TEXTO_SUAVE).size(14.0));
    }
    ui.add_space(18.0);
}

/// Título de sección dentro de una tarjeta, con ícono opcional.
pub fn titulo_seccion(ui: &mut egui::Ui, icono: &str, texto: &str, sub: &str) {
    ui.horizontal(|ui| {
        if !icono.is_empty() {
            icono_en_caja(ui, icono, ACENTO, 30.0);
            ui.add_space(4.0);
        }
        ui.vertical(|ui| {
            ui.label(RichText::new(texto).font(f_semi(16.0)));
            if !sub.is_empty() {
                ui.add_space(-4.0);
                ui.label(RichText::new(sub).color(TEXTO_SUAVE).size(12.5));
            }
        });
    });
    ui.add_space(12.0);
}

/// Ícono dentro de un cuadrado redondeado tintado.
pub fn icono_en_caja(ui: &mut egui::Ui, icono: &str, color: Color32, tam: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(tam, tam), Sense::hover());
    ui.painter().rect_filled(r, tam * 0.28, color.gamma_multiply(0.16));
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, icono, f(tam * 0.5), color);
}

pub fn separador(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, BORDE);
}

// ---------- Botones ----------

fn texto_boton(icono: &str, texto: &str) -> String {
    match (icono.is_empty(), texto.is_empty()) {
        (true, _) => texto.to_string(),
        (false, true) => icono.to_string(),
        (false, false) => format!("{icono}   {texto}"),
    }
}

pub fn boton_primario(ui: &mut egui::Ui, icono: &str, texto: &str) -> egui::Response {
    let b = egui::Button::new(RichText::new(texto_boton(icono, texto)).font(f_semi(14.0)).color(Color32::WHITE))
        .fill(ACENTO)
        .stroke(Stroke::NONE)
        .corner_radius(8)
        .min_size(vec2(0.0, 36.0));
    let r = ui.add(b);
    if r.hovered() {
        ui.painter().rect_stroke(r.rect, 8.0, Stroke::new(1.0, ACENTO_CLARO), egui::StrokeKind::Inside);
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn boton_primario_habil(ui: &mut egui::Ui, habil: bool, icono: &str, texto: &str) -> egui::Response {
    if habil {
        boton_primario(ui, icono, texto)
    } else {
        ui.add_enabled(false, egui::Button::new(RichText::new(texto_boton(icono, texto)).font(f_semi(14.0))).corner_radius(8).min_size(vec2(0.0, 36.0)))
    }
}

pub fn boton(ui: &mut egui::Ui, icono: &str, texto: &str) -> egui::Response {
    boton_habil(ui, true, icono, texto)
}

pub fn boton_habil(ui: &mut egui::Ui, habil: bool, icono: &str, texto: &str) -> egui::Response {
    ui.add_enabled(
        habil,
        egui::Button::new(RichText::new(texto_boton(icono, texto)).size(13.5)).corner_radius(8).min_size(vec2(0.0, 34.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Botón solo-ícono, transparente, con tooltip.
pub fn boton_icono(ui: &mut egui::Ui, icono: &str, ayuda: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(icono).size(15.0).color(TEXTO_MEDIO)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).min_size(vec2(34.0, 34.0)))
        .on_hover_text(ayuda)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Elemento de navegación lateral con indicador naranja; compacto = solo ícono.
pub fn boton_nav(ui: &mut egui::Ui, activo: bool, icono: &str, texto: &str, compacto: bool) -> egui::Response {
    let alto = 42.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || activo, 0.12);
    let p = ui.painter();
    if activo {
        p.rect_filled(rect, 9.0, ACENTO_SUAVE);
        let barra = Rect::from_min_size(pos2(rect.left(), rect.center().y - 10.0), vec2(3.0, 20.0));
        p.rect_filled(barra, 2.0, ACENTO);
    } else if hover > 0.0 {
        p.rect_filled(rect, 9.0, Color32::from_white_alpha((10.0 * hover) as u8));
    }
    let color_ic = if activo { ACENTO_CLARO } else { TEXTO_SUAVE.lerp_to_gamma(TEXTO, hover * 0.6) };
    let color_tx = if activo { TEXTO } else { TEXTO_SUAVE.lerp_to_gamma(TEXTO, hover * 0.7) };
    if compacto {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, icono, f(18.0), color_ic);
    } else {
        p.text(pos2(rect.left() + 18.0, rect.center().y), egui::Align2::LEFT_CENTER, icono, f(17.0), color_ic);
        p.text(pos2(rect.left() + 48.0, rect.center().y), egui::Align2::LEFT_CENTER, texto, if activo { f_semi(14.5) } else { f(14.5) }, color_tx);
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if compacto { resp.on_hover_text(texto) } else { resp }
}

/// Botón de opción segmentada (activo en naranja).
pub fn segmento(ui: &mut egui::Ui, activo: bool, texto: &str) -> egui::Response {
    let b = egui::Button::new(RichText::new(texto).font(if activo { f_semi(14.0) } else { f(14.0) }).color(if activo { Color32::WHITE } else { TEXTO_MEDIO }))
        .fill(if activo { ACENTO } else { TARJETA_ALTA })
        .stroke(Stroke::new(1.0, if activo { ACENTO } else { BORDE }))
        .corner_radius(8)
        .min_size(vec2(120.0, 36.0));
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Pestañas con subrayado naranja. Devuelve el índice elegido si cambió.
pub fn pestanas(ui: &mut egui::Ui, actual: usize, opciones: &[(&str, &str)]) -> Option<usize> {
    let mut elegido = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, (icono, texto)) in opciones.iter().enumerate() {
            let activo = i == actual;
            let galley = ui.painter().layout_no_wrap(texto_boton(icono, texto), if activo { f_semi(14.0) } else { f(14.0) }, TEXTO);
            let tam = vec2(galley.size().x + 28.0, 38.0);
            let (rect, resp) = ui.allocate_exact_size(tam, Sense::click());
            let color = if activo { TEXTO } else if resp.hovered() { TEXTO_MEDIO } else { TEXTO_SUAVE };
            if resp.hovered() && !activo {
                ui.painter().rect_filled(rect.shrink2(vec2(0.0, 3.0)), 8.0, Color32::from_white_alpha(8));
            }
            ui.painter().galley_with_override_text_color(pos2(rect.left() + 14.0, rect.center().y - galley.size().y / 2.0), galley, color);
            if activo {
                let r = Rect::from_min_size(pos2(rect.left() + 10.0, rect.bottom() - 3.0), vec2(rect.width() - 20.0, 3.0));
                ui.painter().rect_filled(r, 2.0, ACENTO);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                elegido = Some(i);
            }
        }
    });
    separador(ui);
    elegido
}

// ---------- Etiquetas y estados ----------

pub fn chip(ui: &mut egui::Ui, texto: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.14))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(texto).color(color).size(12.0).font(f_semi(12.0)));
        });
}

pub fn chip_estado(ui: &mut egui::Ui, e: &Estado, compacto: bool) {
    let (color, texto) = match &e.fase {
        Fase::Esperando if e.automatico => (VERDE, tx("Vigilando llamadas", "Watching for calls").to_string()),
        Fase::Esperando => (TEXTO_SUAVE, tx("Grabación automática en pausa", "Automatic recording paused").to_string()),
        Fase::Grabando { desde, .. } => {
            let s = desde.elapsed().as_secs();
            (ROJO, tf!("Grabando  {:02}:{:02}", "Recording  {:02}:{:02}", s / 60, s % 60))
        }
        Fase::Procesando { .. } => (AMBAR, tx("Procesando reunión…", "Processing meeting…").to_string()),
    };
    let pulso = matches!(e.fase, Fase::Grabando { .. } | Fase::Procesando { .. });
    let t = ui.input(|i| i.time) as f32;
    let alfa = if pulso { 0.55 + 0.45 * (t * 3.5).sin().abs() } else { 1.0 };
    if compacto {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 5.0, color.gamma_multiply(alfa));
        resp.on_hover_text(texto);
        return;
    }
    egui::Frame::new()
        .fill(TARJETA)
        .stroke(Stroke::new(1.0, BORDE))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 4.5, color.gamma_multiply(alfa));
                ui.label(RichText::new(texto).size(12.5).color(TEXTO_MEDIO));
            });
        });
}

/// Aviso en línea (info / advertencia / error) con ícono.
pub fn aviso(ui: &mut egui::Ui, color: Color32, icono: &str, contenido: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.09))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.35)))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(icono).color(color).size(16.0));
                ui.vertical(|ui| contenido(ui));
            });
        });
}

/// Estado vacío: ícono grande, título y texto de ayuda, centrados.
pub fn vacio(ui: &mut egui::Ui, icono: &str, titulo: &str, texto: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(40.0);
        let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 36.0, ACENTO.gamma_multiply(0.12));
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, icono, f(28.0), ACENTO_CLARO);
        ui.add_space(12.0);
        ui.label(RichText::new(titulo).font(f_semi(17.0)));
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(texto).color(TEXTO_SUAVE).size(13.5)).wrap());
    });
}

/// Fila de formulario: etiqueta a la izquierda en pantallas anchas, arriba en las angostas.
pub fn fila_form<R>(ui: &mut egui::Ui, etiqueta: &str, ayuda: &str, contenido: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let amplio = ui.available_width() > 620.0;
    let r = if amplio {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(210.0);
                ui.add_space(6.0);
                ui.label(RichText::new(etiqueta).color(TEXTO_MEDIO).size(13.5));
                if !ayuda.is_empty() {
                    ui.add(egui::Label::new(RichText::new(ayuda).color(TEXTO_SUAVE).size(11.5)).wrap());
                }
            });
            ui.vertical(|ui| contenido(ui)).inner
        })
        .inner
    } else {
        ui.label(RichText::new(etiqueta).color(TEXTO_MEDIO).size(13.5));
        if !ayuda.is_empty() {
            ui.add(egui::Label::new(RichText::new(ayuda).color(TEXTO_SUAVE).size(11.5)).wrap());
        }
        contenido(ui)
    };
    ui.add_space(10.0);
    r
}

/// Interruptor tipo switch con animación.
pub fn interruptor(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let tam = vec2(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(tam, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let fondo = Color32::from_rgb(60, 60, 68).lerp_to_gamma(ACENTO, t);
    ui.painter().rect_filled(rect, 11.0, fondo);
    let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    ui.painter().circle_filled(pos2(x, rect.center().y), 8.0, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Interruptor con texto a la derecha.
pub fn opcion(ui: &mut egui::Ui, on: &mut bool, texto: &str, sub: &str) -> bool {
    let mut cambio = false;
    ui.horizontal_top(|ui| {
        if interruptor(ui, on).changed() {
            cambio = true;
        }
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(1.0);
            ui.label(RichText::new(texto).size(14.0));
            if !sub.is_empty() {
                ui.add_space(-4.0);
                ui.add(egui::Label::new(RichText::new(sub).color(TEXTO_SUAVE).size(12.0)).wrap());
            }
        });
    });
    cambio
}

/// Avatar circular con iniciales.
pub fn avatar(ui: &mut egui::Ui, nombre: &str, tam: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(tam, tam), Sense::hover());
    let c = color_hablante(nombre);
    ui.painter().circle_filled(r.center(), tam / 2.0, c.gamma_multiply(0.22));
    let ini: String = if nombre == "Yo" {
        tx("YO", "ME").into()
    } else {
        nombre.split_whitespace().filter_map(|p| p.chars().next()).take(2).collect::<String>().to_uppercase()
    };
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, ini, f_semi(tam * 0.36), c);
}

/// Color estable para cada hablante.
pub fn color_hablante(nombre: &str) -> Color32 {
    if nombre == "Yo" {
        return ACENTO_CLARO;
    }
    const PALETA: [Color32; 6] = [
        Color32::from_rgb(94, 196, 160),
        Color32::from_rgb(110, 168, 254),
        Color32::from_rgb(232, 121, 170),
        Color32::from_rgb(178, 140, 250),
        Color32::from_rgb(240, 196, 80),
        Color32::from_rgb(96, 200, 220),
    ];
    let h = nombre.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    PALETA[(h as usize) % PALETA.len()]
}

/// Medidor de nivel con barras segmentadas.
pub fn medidor(ui: &mut egui::Ui, icono: &str, etiqueta: &str, nivel: f32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(icono).color(TEXTO_SUAVE).size(14.0));
        ui.add_sized([150.0, 20.0], egui::Label::new(RichText::new(etiqueta).color(TEXTO_MEDIO).size(13.0)));
        let ancho = ui.available_width().min(420.0);
        let (r, _) = ui.allocate_exact_size(vec2(ancho, 14.0), Sense::hover());
        let n = nivel.sqrt().clamp(0.0, 1.0);
        let segmentos = ((ancho / 7.0) as usize).max(8);
        let w = ancho / segmentos as f32;
        for i in 0..segmentos {
            let x = r.left() + i as f32 * w;
            let seg = Rect::from_min_size(pos2(x, r.top()), vec2(w - 2.0, r.height()));
            let frac = (i as f32 + 0.5) / segmentos as f32;
            let color = if frac > n {
                Color32::from_rgb(44, 44, 50)
            } else if frac > 0.85 {
                ROJO
            } else if frac > 0.65 {
                AMBAR
            } else {
                ACENTO
            };
            ui.painter().rect_filled(seg, 2.0, color);
        }
    });
}

/// Gran botón circular de grabar/detener con anillo animado.
pub fn boton_grabar(ui: &mut egui::Ui, grabando: bool, tam: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tam + 24.0), Sense::click());
    let c = rect.center();
    let p = ui.painter();
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
    let t = ui.input(|i| i.time) as f32;
    let base = if grabando { ROJO } else { ACENTO };
    if grabando {
        let fase = (t * 0.9).fract();
        p.circle_stroke(c, tam / 2.0 + 4.0 + fase * 10.0, Stroke::new(2.0, base.gamma_multiply(0.6 * (1.0 - fase))));
    } else {
        p.circle_filled(c, tam / 2.0 + 8.0, base.gamma_multiply(0.10 + 0.08 * hover));
    }
    p.circle_filled(c, tam / 2.0 + hover * 2.0, base.lerp_to_gamma(ACENTO_CLARO, if grabando { 0.0 } else { hover * 0.3 }));
    if grabando {
        let s = tam * 0.28;
        p.rect_filled(Rect::from_center_size(c, Vec2::splat(s)), 4.0, Color32::WHITE);
    } else {
        p.text(c, egui::Align2::CENTER_CENTER, ic::MICROFONO, f(tam * 0.36), Color32::WHITE);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------- Notificaciones flotantes ----------

static TOAST: Mutex<Option<(String, Color32, Instant)>> = Mutex::new(None);

pub fn toast(texto: impl Into<String>) {
    *TOAST.lock().unwrap() = Some((texto.into(), VERDE, Instant::now()));
}

pub fn toast_color(texto: impl Into<String>, color: Color32) {
    *TOAST.lock().unwrap() = Some((texto.into(), color, Instant::now()));
}

/// Dibuja la notificación activa abajo a la derecha.
pub fn dibujar_toast(ctx: &egui::Context) {
    let actual = TOAST.lock().unwrap().clone();
    let Some((texto, color, desde)) = actual else { return };
    let edad = desde.elapsed().as_secs_f32();
    if edad > 3.5 {
        *TOAST.lock().unwrap() = None;
        return;
    }
    let alfa = (edad / 0.15).min(1.0) * ((3.5 - edad) / 0.3).min(1.0);
    let pantalla = ctx.content_rect();
    egui::Area::new(egui::Id::unique("toast"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(pantalla.right() - 24.0, pantalla.bottom() - 24.0))
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_opacity(alfa);
            egui::Frame::new()
                .fill(TARJETA_ALTA)
                .stroke(Stroke::new(1.0, BORDE))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(16, 12))
                .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(140) })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ic::CHECK).color(color).size(14.0));
                        ui.label(RichText::new(&texto).size(13.5));
                    });
                });
        });
    ctx.request_repaint();
}

// ---------- Logo de Oxi ----------
// Burbuja de conversación con ondas de voz, sobre un cuadrado redondeado naranja.

fn sd_caja(x: f32, y: f32, r: f32) -> f32 {
    let qx = (x - 0.5).abs() - (0.5 - r);
    let qy = (y - 0.5).abs() - (0.5 - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn sd_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay, bax, bay) = (px - ax, py - ay, bx - ax, by - ay);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

fn sd_tri(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    let d = sd_seg(px, py, a.0, a.1, b.0, b.1).min(sd_seg(px, py, b.0, b.1, c.0, c.1)).min(sd_seg(px, py, c.0, c.1, a.0, a.1));
    let s = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1);
    let p = (px, py);
    let (d1, d2, d3) = (s(p, a, b), s(p, b, c), s(p, c, a));
    let dentro = !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0));
    if dentro { -d } else { d }
}

fn sd_simbolo(u: f32, v: f32) -> f32 {
    let d = (u - 0.5).hypot(v - 0.48);
    let anillo = (d - 0.255).abs() - 0.045;
    let cola = sd_tri(u, v, (0.30, 0.60), (0.24, 0.80), (0.45, 0.70)).max(-(d - 0.21));
    let barras = (sd_seg(u, v, 0.415, 0.45, 0.415, 0.51) - 0.028)
        .min(sd_seg(u, v, 0.5, 0.40, 0.5, 0.56) - 0.028)
        .min(sd_seg(u, v, 0.585, 0.45, 0.585, 0.51) - 0.028);
    anillo.min(cola).min(barras)
}

/// Logo en RGBA (n×n), con degradado de `arriba` a `abajo`.
pub fn logo_rgba(n: u32, arriba: [u8; 3], abajo: [u8; 3]) -> Vec<u8> {
    let ss = if n <= 64 { 4 } else { 3 };
    let mut rgba = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..ss {
                for sx in 0..ss {
                    let u = (x as f32 + (sx as f32 + 0.5) / ss as f32) / n as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) / ss as f32) / n as f32;
                    if sd_caja(u, v, 0.23) > 0.0 {
                        continue;
                    }
                    let t = v * 0.8 + u * 0.2;
                    let mut c = [0u8; 3];
                    for k in 0..3 {
                        c[k] = (arriba[k] as f32 + (abajo[k] as f32 - arriba[k] as f32) * t) as u8;
                    }
                    if sd_simbolo(u, v) < 0.0 {
                        c = [255, 255, 255];
                    }
                    r += c[0] as u32;
                    g += c[1] as u32;
                    b += c[2] as u32;
                    a += 1;
                }
            }
            let k = (ss * ss) as u32;
            if a == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                rgba.extend_from_slice(&[(r / a) as u8, (g / a) as u8, (b / a) as u8, (a * 255 / k) as u8]);
            }
        }
    }
    rgba
}

pub const LOGO_ARRIBA: [u8; 3] = [255, 152, 84];
pub const LOGO_ABAJO: [u8; 3] = [196, 74, 22];

static LOGO_TEX: Mutex<Option<egui::TextureHandle>> = Mutex::new(None);

/// Logo de Oxi dentro de la interfaz.
pub fn logo(ui: &mut egui::Ui, tam: f32) {
    let tex = {
        let mut g = LOGO_TEX.lock().unwrap();
        g.get_or_insert_with(|| {
            let n = 128;
            let img = egui::ColorImage::from_rgba_unmultiplied([n, n], &logo_rgba(n as u32, LOGO_ARRIBA, LOGO_ABAJO));
            ui.ctx().load_texture("logo_oxi", img, egui::TextureOptions::LINEAR)
        })
        .clone()
    };
    ui.add(egui::Image::new((tex.id(), Vec2::splat(tam))));
}

/// Ícono de la bandeja: logo con el color del estado.
pub fn icono_rgba(estado: [u8; 3]) -> (Vec<u8>, u32) {
    let abajo = [(estado[0] as f32 * 0.72) as u8, (estado[1] as f32 * 0.55) as u8, (estado[2] as f32 * 0.5) as u8];
    let arriba = [estado[0].saturating_add(15), estado[1].saturating_add(30), estado[2].saturating_add(30)];
    (logo_rgba(32, arriba, abajo), 32)
}

pub fn icono_ventana() -> egui::IconData {
    egui::IconData { rgba: logo_rgba(256, LOGO_ARRIBA, LOGO_ABAJO), width: 256, height: 256 }
}
