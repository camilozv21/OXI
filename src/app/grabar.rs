//! Pantalla principal: grabar, estado en vivo, última reunión y actividad.

use std::path::PathBuf;

use asistente_reuniones::controlador::{Controlador, Estado, Fase, Orden};
use asistente_reuniones::{config, grabar, registro};
use eframe::egui::{self, RichText, vec2};

use crate::app::Pagina;
use crate::tema::{self, ic};

#[derive(Default)]
pub struct Vista {
    titulo: String,
    contexto: String,
    ver_actividad: bool,
}

impl Vista {
    /// Devuelve a qué página ir (y qué reunión abrir) si el usuario lo pide.
    pub fn ui(&mut self, ui: &mut egui::Ui, ctl: &Controlador, e: &Estado) -> Option<(Pagina, Option<PathBuf>)> {
        let mut ir = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            tema::centrado(ui, 1100.0, |ui| {
                tema::encabezado(ui, "Grabar reunión", "Tu micrófono y el audio de Zoom, Teams, Meet o cualquier app. Sin bots dentro de la llamada.");

                let faltan = config::faltantes();
                if !faltan.is_empty() {
                    tema::aviso(ui, tema::AMBAR, ic::AVISO, |ui| {
                        ui.label(RichText::new("Falta terminar la configuración").font(tema::f_semi(14.0)));
                        ui.label(RichText::new(format!("Para transcribir y tomar notas necesitas: {}.", faltan.join(", "))).color(tema::TEXTO_MEDIO).size(13.0));
                        ui.add_space(4.0);
                        if tema::boton(ui, ic::LLAVE, "Configurar claves").clicked() {
                            ir = Some((Pagina::Ajustes, None));
                        }
                    });
                    ui.add_space(16.0);
                }

                self.tarjeta_principal(ui, ctl, e);
                ui.add_space(16.0);

                if let Some(err) = &e.ultimo_error {
                    tema::aviso(ui, tema::ROJO, ic::ERROR, |ui| {
                        ui.label(RichText::new("La última reunión no se pudo procesar").font(tema::f_semi(14.0)));
                        ui.add(egui::Label::new(RichText::new(err).color(tema::TEXTO_MEDIO).size(13.0)).wrap());
                    });
                    ui.add_space(16.0);
                }

                let amplio = ui.available_width() >= tema::ANCHO_AMPLIO;
                if amplio {
                    ui.columns(2, |c| {
                        if let Some(d) = self.tarjeta_ultima(&mut c[0], e) {
                            ir = Some(d);
                        }
                        self.tarjeta_auto(&mut c[1], ctl, e);
                    });
                } else {
                    if let Some(d) = self.tarjeta_ultima(ui, e) {
                        ir = Some(d);
                    }
                    ui.add_space(16.0);
                    self.tarjeta_auto(ui, ctl, e);
                }
                ui.add_space(16.0);
                self.tarjeta_actividad(ui);
                ui.add_space(12.0);
            });
        });
        ir
    }

    fn tarjeta_principal(&mut self, ui: &mut egui::Ui, ctl: &Controlador, e: &Estado) {
        tema::tarjeta(ui, |ui| match &e.fase {
            Fase::Esperando => {
                let amplio = ui.available_width() >= 640.0;
                let mut empezar = false;
                let formulario = |ui: &mut egui::Ui, titulo: &mut String, contexto: &mut String| {
                    ui.label(RichText::new("Nueva grabación").font(tema::f_semi(18.0)));
                    ui.label(RichText::new("Ponle un nombre y contexto si quieres; las notas salen mejor.").color(tema::TEXTO_SUAVE).size(13.0));
                    ui.add_space(10.0);
                    ui.label(RichText::new("Título").color(tema::TEXTO_MEDIO).size(13.0));
                    ui.add(egui::TextEdit::singleline(titulo).hint_text("Ej. Seguimiento con Acme").desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Contexto para las notas").color(tema::TEXTO_MEDIO).size(13.0));
                    ui.add(
                        egui::TextEdit::multiline(contexto)
                            .hint_text("Participantes, proyecto, objetivo de la reunión…")
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .margin(vec2(10.0, 8.0)),
                    );
                };
                if amplio {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(170.0);
                            ui.vertical_centered(|ui| {
                                ui.add_space(6.0);
                                if tema::boton_grabar(ui, false, 104.0).clicked() {
                                    empezar = true;
                                }
                                ui.label(RichText::new("Empezar a grabar").font(tema::f_semi(14.0)));
                                ui.label(RichText::new("Clic para iniciar").color(tema::TEXTO_SUAVE).size(12.0));
                            });
                        });
                        ui.add_space(20.0);
                        ui.vertical(|ui| formulario(ui, &mut self.titulo, &mut self.contexto));
                    });
                } else {
                    formulario(ui, &mut self.titulo, &mut self.contexto);
                    ui.add_space(12.0);
                    if tema::boton_primario(ui, ic::GRABAR, "Empezar a grabar").clicked() {
                        empezar = true;
                    }
                }
                if empezar {
                    let t = Some(self.titulo.trim().to_string()).filter(|s| !s.is_empty());
                    let c = Some(self.contexto.trim().to_string()).filter(|s| !s.is_empty());
                    ctl.ordenar(Orden::Grabar { titulo: t, contexto: c });
                    self.titulo.clear();
                    self.contexto.clear();
                }
            }
            Fase::Grabando { desde, app, carpeta } => {
                let s = desde.elapsed().as_secs();
                let amplio = ui.available_width() >= 640.0;
                let mut detener = false;
                ui.horizontal_top(|ui| {
                    if amplio {
                        ui.vertical(|ui| {
                            ui.set_width(170.0);
                            ui.vertical_centered(|ui| {
                                ui.add_space(6.0);
                                if tema::boton_grabar(ui, true, 104.0).on_hover_text("Detener y procesar").clicked() {
                                    detener = true;
                                }
                                ui.label(RichText::new("Detener").font(tema::f_semi(14.0)));
                            });
                        });
                        ui.add_space(20.0);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            tema::chip(ui, "EN VIVO", tema::ROJO);
                            if let Some(a) = app {
                                tema::chip(ui, &format!("Llamada de {a}"), tema::TEXTO_MEDIO);
                            }
                        });
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60))
                                .font(egui::FontId::new(44.0, tema::semi()))
                                .color(tema::TEXTO),
                        );
                        ui.add_space(6.0);
                        let (mic, sis) = grabar::niveles();
                        tema::medidor(ui, ic::MICROFONO, "Tu micrófono", mic);
                        tema::medidor(ui, ic::AUDIO, "Audio de la llamada", sis);
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if !amplio && tema::boton_primario(ui, ic::DETENER, "Detener y procesar").clicked() {
                                detener = true;
                            }
                            if tema::boton(ui, ic::CARPETA, "Abrir carpeta").clicked() {
                                asistente_reuniones::sistema::abrir(carpeta);
                            }
                        });
                        if app.is_some() {
                            ui.label(
                                RichText::new(format!("Se detiene sola {} s después de que termine la llamada.", config::segundos_fin_llamada()))
                                    .color(tema::TEXTO_SUAVE)
                                    .size(12.0),
                            );
                        }
                    });
                });
                if detener {
                    ctl.ordenar(Orden::Detener);
                }
            }
            Fase::Procesando { .. } => {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.add(egui::Spinner::new().size(36.0).color(tema::ACENTO));
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Procesando la reunión").font(tema::f_semi(18.0)));
                        ui.label(RichText::new("Puedes seguir trabajando; te aviso cuando las notas estén listas.").color(tema::TEXTO_SUAVE).size(13.0));
                    });
                });
                ui.add_space(14.0);
                paso(ui, ic::AUDIO, "Transcripción", nombre_proveedor(&config::proveedor_stt()));
                paso(ui, ic::DOCUMENTO, "Notas", &config::modelo_claude());
            }
        });
    }

    fn tarjeta_ultima(&self, ui: &mut egui::Ui, e: &Estado) -> Option<(Pagina, Option<PathBuf>)> {
        let mut ir = None;
        tema::tarjeta(ui, |ui| {
            tema::titulo_seccion(ui, ic::DOCUMENTO, "Última reunión", "");
            match &e.ultimo {
                Some((carpeta, titulo)) => {
                    ui.add(egui::Label::new(RichText::new(titulo).font(tema::f_semi(16.0))).truncate());
                    ui.label(RichText::new("Notas y transcripción listas").color(tema::VERDE).size(12.5));
                    ui.add_space(10.0);
                    if tema::boton_primario(ui, ic::VER, "Ver notas").clicked() {
                        ir = Some((Pagina::Reuniones, Some(carpeta.clone())));
                    }
                }
                None => {
                    ui.label(RichText::new("Todavía no has grabado en esta sesión.").color(tema::TEXTO_SUAVE).size(13.5));
                    ui.add_space(10.0);
                    if tema::boton(ui, ic::BIBLIOTECA, "Ver todas las reuniones").clicked() {
                        ir = Some((Pagina::Reuniones, None));
                    }
                }
            }
        });
        ir
    }

    fn tarjeta_auto(&self, ui: &mut egui::Ui, ctl: &Controlador, e: &Estado) {
        tema::tarjeta(ui, |ui| {
            tema::titulo_seccion(ui, ic::RAYO, "Grabación automática", "");
            let mut auto = e.automatico;
            if tema::opcion(ui, &mut auto, "Grabar cuando entre a una llamada", &format!("Vigila: {}", config::apps_detectadas().join(", "))) {
                ctl.ordenar(Orden::Automatico(auto));
                tema::toast(if auto { "Grabación automática activada" } else { "Grabación automática en pausa" });
            }
        });
    }

    fn tarjeta_actividad(&mut self, ui: &mut egui::Ui) {
        tema::tarjeta(ui, |ui| {
            let r = ui
                .horizontal(|ui| {
                    ui.label(RichText::new(ic::RELOJ).color(tema::TEXTO_SUAVE));
                    ui.label(RichText::new("Actividad reciente").font(tema::f_semi(14.0)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(if self.ver_actividad { "Ocultar" } else { "Mostrar" }).color(tema::ACENTO_CLARO).size(12.5));
                    });
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() {
                self.ver_actividad = !self.ver_actividad;
            }
            if self.ver_actividad {
                ui.add_space(8.0);
                let lineas = registro::recientes(16);
                if lineas.is_empty() {
                    ui.label(RichText::new("Sin actividad todavía.").color(tema::TEXTO_SUAVE));
                }
                egui::Frame::new().fill(tema::CAMPO).corner_radius(8).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for l in lineas {
                        ui.add(egui::Label::new(RichText::new(l).monospace().size(12.0).color(tema::TEXTO_SUAVE)).wrap());
                    }
                });
            }
        });
    }
}

fn paso(ui: &mut egui::Ui, icono: &str, titulo: &str, detalle: &str) {
    ui.horizontal(|ui| {
        tema::icono_en_caja(ui, icono, tema::ACENTO, 28.0);
        ui.label(RichText::new(titulo).font(tema::f_semi(13.5)));
        ui.label(RichText::new(detalle).color(tema::TEXTO_SUAVE).size(13.0));
    });
}

pub fn nombre_proveedor(p: &str) -> &'static str {
    match p {
        "soniox" => "Soniox",
        "assemblyai" => "AssemblyAI",
        "whisper" => "Whisper local",
        _ => "ElevenLabs Scribe v3",
    }
}
