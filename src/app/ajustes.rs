//! Ajustes: claves de API, proveedor de transcripción, modelo de notas,
//! dispositivos de audio, detección de llamadas e inicio con Windows.

use std::collections::HashMap;

use asistente_reuniones::controlador::{Controlador, Orden};
use asistente_reuniones::{config, grabar, sistema};
use eframe::egui::{self, RichText};

use crate::tema::{self, ic};

pub struct Vista {
    valores: HashMap<String, String>,
    mostrar: HashMap<String, bool>,
    dispositivos: Option<(Vec<String>, Vec<String>)>,
    inicio_windows: bool,
    original: HashMap<String, String>,
}

const PROVEEDORES: &[(&str, &str, &str)] = &[
    ("elevenlabs", "ElevenLabs Scribe v3", "US$0,20/h · De los más precisos y deduce los nombres de quienes hablan."),
    ("soniox", "Soniox v6", "US$0,10/h · El más barato, buena precisión y separa hablantes."),
    ("assemblyai", "AssemblyAI 3.7", "US$0,23/h · Separa hablantes y detecta el idioma."),
    ("whisper", "Whisper local", "Gratis y sin internet · Necesita whisper.cpp; separa solo “Yo” y “Otros”."),
];

const MODELOS: &[(&str, &str)] = &[
    ("claude-opus-5-5", "Claude Opus 5.5 · Las mejores notas (recomendado)"),
    ("claude-sonnet-5-5", "Claude Sonnet 5.5 · Equilibrado y más barato"),
    ("claude-haiku-5-5", "Claude Haiku 5.5 · El más económico"),
];

const IDIOMAS: &[(&str, &str)] = &[("", "Detectar automáticamente"), ("es", "Español"), ("en", "Inglés"), ("pt", "Portugués")];

impl Vista {
    pub fn nueva() -> Self {
        let mut valores = config::todos();
        if valores["STT_PROVEEDOR"].is_empty() {
            valores.insert("STT_PROVEEDOR".into(), "elevenlabs".into());
        }
        if valores["CLAUDE_MODELO"].is_empty() {
            valores.insert("CLAUDE_MODELO".into(), "claude-opus-5-5".into());
        }
        if valores["REUNIONES_DIR"].is_empty() {
            valores.insert("REUNIONES_DIR".into(), config::dir_reuniones().display().to_string());
        }
        if valores["DETECTAR_APPS"].is_empty() {
            valores.insert("DETECTAR_APPS".into(), config::apps_detectadas().join(","));
        }
        if valores["SEGUNDOS_FIN_LLAMADA"].is_empty() {
            valores.insert("SEGUNDOS_FIN_LLAMADA".into(), config::segundos_fin_llamada().to_string());
        }
        if valores["GRABAR_AUTOMATICO"].is_empty() {
            valores.insert("GRABAR_AUTOMATICO".into(), if config::grabar_automatico() { "si" } else { "no" }.into());
        }
        let original = valores.clone();
        Self { valores, original, mostrar: HashMap::new(), dispositivos: None, inicio_windows: sistema::inicio_windows() }
    }

    fn v(&mut self, k: &str) -> &mut String {
        self.valores.entry(k.to_string()).or_default()
    }

    fn guardar(&mut self, ctl: &Controlador) {
        match config::guardar(&self.valores) {
            Ok(_) => {
                ctl.ordenar(Orden::Automatico(config::grabar_automatico()));
                self.original = self.valores.clone();
                tema::toast("Ajustes guardados");
            }
            Err(e) => tema::toast_color(format!("No pude guardar: {e}"), tema::ROJO),
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, ctl: &Controlador) {
        if self.dispositivos.is_none() {
            self.dispositivos = Some(grabar::nombres_dispositivos());
        }
        let sucio = self.valores != self.original;

        egui::Panel::bottom("barra_guardar")
            .frame(egui::Frame::new().fill(tema::FONDO).inner_margin(egui::Margin { top: 12, bottom: 0, left: 0, right: 0 }))
            .show(ui, |ui| {
                tema::centrado(ui, 860.0, |ui| {
                    egui::Frame::new()
                        .fill(tema::TARJETA_ALTA)
                        .stroke(egui::Stroke::new(1.0, if sucio { tema::ACENTO.gamma_multiply(0.6) } else { tema::BORDE }))
                        .corner_radius(12)
                        .inner_margin(egui::Margin::symmetric(16, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if sucio {
                                    ui.label(RichText::new(ic::INFO).color(tema::ACENTO_CLARO));
                                    ui.label(RichText::new("Tienes cambios sin guardar").color(tema::TEXTO_MEDIO).size(13.5));
                                } else {
                                    ui.label(RichText::new(ic::CHECK).color(tema::VERDE));
                                    ui.label(RichText::new("Todo guardado").color(tema::TEXTO_SUAVE).size(13.5));
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if tema::boton_primario_habil(ui, sucio, ic::GUARDAR, "Guardar cambios").clicked() {
                                        self.guardar(ctl);
                                    }
                                    if sucio && tema::boton(ui, "", "Descartar").clicked() {
                                        self.valores = self.original.clone();
                                    }
                                });
                            });
                        });
                });
            });

        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                tema::centrado(ui, 860.0, |ui| self.contenido(ui));
            });
        });
        if ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) && sucio {
            self.guardar(ctl);
        }
    }

    fn contenido(&mut self, ui: &mut egui::Ui) {
        tema::encabezado(ui, "Ajustes", "Todo se guarda en tu PC, en el archivo .env junto a la app.");

        if !config::faltantes().is_empty() {
            tema::aviso(ui, tema::ACENTO_CLARO, ic::INFO, |ui| {
                ui.label(RichText::new("Bienvenido. Solo faltan dos claves").font(tema::f_semi(14.0)));
                ui.add(
                    egui::Label::new(
                        RichText::new("Una para transcribir (ElevenLabs es la recomendada) y otra de Claude para las notas. Pégalas abajo y guarda.")
                            .color(tema::TEXTO_MEDIO)
                            .size(13.0),
                    )
                    .wrap(),
                );
            });
            ui.add_space(16.0);
        }

        // Transcripción
        tema::tarjeta(ui, |ui| {
            tema::titulo_seccion(ui, ic::AUDIO, "Transcripción", "Quién convierte el audio en texto.");
            let actual = self.v("STT_PROVEEDOR").clone();
            let amplio = ui.available_width() > 600.0;
            let mut elegido = None;
            if amplio {
                for par in PROVEEDORES.chunks(2) {
                    ui.columns(2, |c| {
                        for (k, (id, nombre, desc)) in par.iter().enumerate() {
                            if tarjeta_opcion(&mut c[k], actual == *id, nombre, desc, *id == "elevenlabs").clicked() {
                                elegido = Some(id.to_string());
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
            } else {
                for (id, nombre, desc) in PROVEEDORES {
                    if tarjeta_opcion(ui, actual == *id, nombre, desc, *id == "elevenlabs").clicked() {
                        elegido = Some(id.to_string());
                    }
                    ui.add_space(2.0);
                }
            }
            if let Some(id) = elegido {
                *self.v("STT_PROVEEDOR") = id;
            }
            ui.add_space(14.0);
            tema::separador(ui);
            ui.add_space(14.0);
            let prov = self.v("STT_PROVEEDOR").clone();
            match prov.as_str() {
                "soniox" => self.campo_clave(ui, "SONIOX_API_KEY", "Clave de Soniox", "https://console.soniox.com"),
                "assemblyai" => self.campo_clave(ui, "ASSEMBLYAI_API_KEY", "Clave de AssemblyAI", "https://www.assemblyai.com/dashboard"),
                "whisper" => {
                    self.campo_archivo(ui, "WHISPER_CLI", "whisper-cli.exe", "Programa de whisper.cpp", &["exe"]);
                    self.campo_archivo(ui, "WHISPER_MODELO", "Modelo", "Archivo .bin, ej. ggml-large-v3-turbo.bin", &["bin"]);
                    ui.hyperlink_to(format!("{}  Descargar whisper.cpp", ic::ABRIR), "https://github.com/ggml-org/whisper.cpp/releases");
                    ui.add_space(8.0);
                }
                _ => self.campo_clave(ui, "ELEVENLABS_API_KEY", "Clave de ElevenLabs", "https://elevenlabs.io/app/settings/api-keys"),
            }
            tema::fila_form(ui, "Idioma", "Ayuda a la precisión", |ui| {
                let actual = self.v("IDIOMA").clone();
                let texto = IDIOMAS.iter().find(|(c, _)| *c == actual).map(|(_, t)| *t).unwrap_or("Detectar automáticamente");
                egui::ComboBox::from_id_salt("idioma").selected_text(texto).width(ui.available_width().min(360.0)).show_ui(ui, |ui| {
                    for (c, t) in IDIOMAS {
                        ui.selectable_value(self.v("IDIOMA"), c.to_string(), *t);
                    }
                });
            });
        });
        ui.add_space(16.0);

        // Notas
        tema::tarjeta(ui, |ui| {
            tema::titulo_seccion(ui, ic::DOCUMENTO, "Notas con Claude", "Resumen, decisiones, tareas y pendientes de cada reunión.");
            self.campo_clave(ui, "ANTHROPIC_API_KEY", "Clave de Claude", "https://platform.claude.com/settings/keys");
            tema::fila_form(ui, "Modelo", "", |ui| {
                let actual = self.v("CLAUDE_MODELO").clone();
                let texto = MODELOS.iter().find(|(c, _)| *c == actual).map(|(_, t)| t.to_string()).unwrap_or(actual.clone());
                egui::ComboBox::from_id_salt("modelo").selected_text(texto).width(ui.available_width().min(420.0)).show_ui(ui, |ui| {
                    for (c, t) in MODELOS {
                        ui.selectable_value(self.v("CLAUDE_MODELO"), c.to_string(), *t);
                    }
                });
            });
        });
        ui.add_space(16.0);

        // Grabación
        tema::tarjeta(ui, |ui| {
            tema::titulo_seccion(ui, ic::MICROFONO, "Grabación", "Qué se graba y dónde se guarda.");
            let (entradas, salidas) = self.dispositivos.clone().unwrap_or_default();
            self.combo_dispositivo(ui, "MICROFONO", "Micrófono", &entradas);
            self.combo_dispositivo(ui, "SALIDA_AUDIO", "Audio de la llamada", &salidas);
            tema::fila_form(ui, "Carpeta de reuniones", "", |ui| {
                ui.horizontal(|ui| {
                    let ancho = (ui.available_width() - 110.0).max(120.0);
                    ui.add(egui::TextEdit::singleline(self.v("REUNIONES_DIR")).desired_width(ancho).margin(egui::vec2(10.0, 8.0)));
                    if tema::boton(ui, ic::CARPETA, "Elegir").clicked() {
                        if let Some(d) = rfd::FileDialog::new().pick_folder() {
                            *self.v("REUNIONES_DIR") = d.display().to_string();
                        }
                    }
                });
            });
        });
        ui.add_space(16.0);

        // Automático
        tema::tarjeta(ui, |ui| {
            tema::titulo_seccion(ui, ic::RAYO, "Automatización", "Que el asistente trabaje solo.");
            let mut auto = !matches!(self.v("GRABAR_AUTOMATICO").to_lowercase().as_str(), "no" | "0" | "false");
            if tema::opcion(ui, &mut auto, "Grabar llamadas automáticamente", "Empieza cuando una de las apps vigiladas usa el micrófono y para cuando la llamada termina.") {
                *self.v("GRABAR_AUTOMATICO") = if auto { "si" } else { "no" }.into();
            }
            ui.add_space(12.0);
            let mut inicio = self.inicio_windows;
            if tema::opcion(ui, &mut inicio, "Iniciar con Windows", "Arranca minimizada junto al reloj al encender el PC.") {
                match sistema::fijar_inicio_windows(inicio) {
                    Ok(_) => tema::toast(if inicio { "Se iniciará con Windows" } else { "Ya no se iniciará con Windows" }),
                    Err(e) => tema::toast_color(format!("No pude cambiarlo: {e}"), tema::ROJO),
                }
                self.inicio_windows = sistema::inicio_windows();
            }
            ui.add_space(14.0);
            tema::separador(ui);
            ui.add_space(14.0);
            tema::fila_form(ui, "Apps a vigilar", "Separadas por coma. Para Google Meet agrega chrome o msedge.", |ui| {
                ui.add(egui::TextEdit::singleline(self.v("DETECTAR_APPS")).desired_width(ui.available_width()).margin(egui::vec2(10.0, 8.0)));
            });
            tema::fila_form(ui, "Parar tras", "Segundos sin llamada antes de detener", |ui| {
                let mut seg: u32 = self.v("SEGUNDOS_FIN_LLAMADA").parse().unwrap_or(45);
                if ui.add(egui::Slider::new(&mut seg, 10..=300).suffix(" s")).changed() {
                    *self.v("SEGUNDOS_FIN_LLAMADA") = seg.to_string();
                }
            });
        });
        ui.add_space(24.0);
    }

    fn campo_clave(&mut self, ui: &mut egui::Ui, k: &str, etiqueta: &str, url: &str) {
        let visible = *self.mostrar.get(k).unwrap_or(&false);
        let vacio = self.valores.get(k).map(|s| s.trim().is_empty()).unwrap_or(true);
        let mut alternar = false;
        tema::fila_form(ui, etiqueta, "", |ui| {
            ui.horizontal(|ui| {
                let ancho = (ui.available_width() - 44.0).max(140.0);
                ui.add(
                    egui::TextEdit::singleline(self.v(k))
                        .password(!visible)
                        .desired_width(ancho)
                        .hint_text("Pega aquí tu clave")
                        .margin(egui::vec2(10.0, 8.0)),
                );
                if tema::boton_icono(ui, if visible { ic::OCULTAR } else { ic::VER }, if visible { "Ocultar" } else { "Mostrar" }).clicked() {
                    alternar = true;
                }
            });
            ui.horizontal(|ui| {
                if vacio {
                    ui.label(RichText::new(ic::LLAVE).color(tema::TEXTO_SUAVE).size(12.0));
                    ui.hyperlink_to(RichText::new("Obtener una clave").size(12.5), url);
                } else {
                    ui.label(RichText::new(ic::CHECK).color(tema::VERDE).size(12.0));
                    ui.label(RichText::new("Clave configurada").color(tema::VERDE).size(12.5));
                }
            });
        });
        if alternar {
            self.mostrar.insert(k.to_string(), !visible);
        }
    }

    fn combo_dispositivo(&mut self, ui: &mut egui::Ui, k: &str, etiqueta: &str, opciones: &[String]) {
        let mut refrescar = false;
        tema::fila_form(ui, etiqueta, "", |ui| {
            ui.horizontal(|ui| {
                let actual = self.v(k).clone();
                let texto = if actual.is_empty() { "Predeterminado de Windows".to_string() } else { actual.clone() };
                egui::ComboBox::from_id_salt(k).selected_text(texto).width((ui.available_width() - 44.0).max(140.0)).truncate().show_ui(ui, |ui| {
                    ui.selectable_value(self.v(k), String::new(), "Predeterminado de Windows");
                    for o in opciones {
                        ui.selectable_value(self.v(k), o.clone(), o);
                    }
                });
                if tema::boton_icono(ui, ic::ACTUALIZAR, "Actualizar dispositivos").clicked() {
                    refrescar = true;
                }
            });
        });
        if refrescar {
            self.dispositivos = Some(grabar::nombres_dispositivos());
            tema::toast("Dispositivos actualizados");
        }
    }

    fn campo_archivo(&mut self, ui: &mut egui::Ui, k: &str, etiqueta: &str, ayuda: &str, ext: &[&str]) {
        tema::fila_form(ui, etiqueta, ayuda, |ui| {
            ui.horizontal(|ui| {
                let ancho = (ui.available_width() - 110.0).max(120.0);
                ui.add(egui::TextEdit::singleline(self.v(k)).desired_width(ancho).margin(egui::vec2(10.0, 8.0)));
                if tema::boton(ui, ic::CARPETA, "Elegir").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter(etiqueta, ext).pick_file() {
                        *self.v(k) = f.display().to_string();
                    }
                }
            });
        });
    }
}

/// Opción seleccionable en forma de tarjeta (proveedor de transcripción).
fn tarjeta_opcion(ui: &mut egui::Ui, activa: bool, titulo: &str, desc: &str, recomendado: bool) -> egui::Response {
    let marco = egui::Frame::new()
        .fill(if activa { tema::ACENTO_SUAVE } else { tema::TARJETA_ALTA })
        .stroke(egui::Stroke::new(if activa { 1.5 } else { 1.0 }, if activa { tema::ACENTO } else { tema::BORDE }))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(14, 12));
    let r = marco
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(64.0);
            ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (rc, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                ui.painter().circle_stroke(rc.center(), 8.0, egui::Stroke::new(1.5, if activa { tema::ACENTO } else { tema::TEXTO_SUAVE }));
                if activa {
                    ui.painter().circle_filled(rc.center(), 4.5, tema::ACENTO);
                }
                ui.label(RichText::new(titulo).font(tema::f_semi(14.0)));
                if recomendado {
                    tema::chip(ui, "Recomendado", tema::ACENTO_CLARO);
                }
            });
            ui.add(egui::Label::new(RichText::new(desc).color(tema::TEXTO_SUAVE).size(12.5)).wrap());
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if r.hovered() && !activa {
        ui.painter().rect_stroke(r.rect, 10.0, egui::Stroke::new(1.0, tema::TEXTO_SUAVE.gamma_multiply(0.6)), egui::StrokeKind::Inside);
    }
    r
}
