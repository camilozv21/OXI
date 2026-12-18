//! Pantalla principal: grabar, estado en vivo, última reunión y actividad.

use asistente_reuniones::idioma::t as tx;
use asistente_reuniones::tf;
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
                tema::encabezado(ui, tx("Grabar reunión", "Record meeting"), tx("Tu micrófono y el audio de Zoom, Teams, Meet o cualquier app. Sin bots dentro de la llamada.", "Your microphone plus the audio from Zoom, Teams, Meet or any app. No bots in the call."));

                let faltan = config::faltantes();
                if !faltan.is_empty() {
                    tema::aviso(ui, tema::AMBAR, ic::AVISO, |ui| {
                        ui.label(RichText::new(tx("Falta terminar la configuración", "Finish setting up")).font(tema::f_semi(14.0)));
                        ui.label(RichText::new(tf!("Para transcribir y tomar notas necesitas: {}.", "To transcribe and take notes you need: {}.", faltan.join(", "))).color(tema::TEXTO_MEDIO).size(13.0));
                        ui.add_space(4.0);
                        if tema::boton(ui, ic::LLAVE, tx("Configurar claves", "Set up keys")).clicked() {
                            ir = Some((Pagina::Ajustes, None));
                        }
                    });
                    ui.add_space(16.0);
                }

                self.tarjeta_principal(ui, ctl, e);
                ui.add_space(16.0);

                if let Some(err) = &e.ultimo_error {
                    tema::aviso(ui, tema::ROJO, ic::ERROR, |ui| {
                        ui.label(RichText::new(tx("La última reunión no se pudo procesar", "The last meeting couldn't be processed")).font(tema::f_semi(14.0)));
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
                    ui.label(RichText::new(tx("Nueva grabación", "New recording")).font(tema::f_semi(18.0)));
                    ui.label(RichText::new(tx("Ponle un nombre y contexto si quieres; las notas salen mejor.", "Add a name and context if you like; the notes come out better.")).color(tema::TEXTO_SUAVE).size(13.0));
                    ui.add_space(10.0);
                    ui.label(RichText::new(tx("Título", "Title")).color(tema::TEXTO_MEDIO).size(13.0));
                    ui.add(egui::TextEdit::singleline(titulo).hint_text(tx("Ej. Seguimiento con Acme", "E.g. Follow-up with Acme")).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
                    ui.add_space(4.0);
                    ui.label(RichText::new(tx("Contexto para las notas", "Context for the notes")).color(tema::TEXTO_MEDIO).size(13.0));
                    ui.add(
                        egui::TextEdit::multiline(contexto)
                            .hint_text(tx("Participantes, proyecto, objetivo de la reunión…", "Participants, project, goal of the meeting…"))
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
                                ui.label(RichText::new(tx("Empezar a grabar", "Start recording")).font(tema::f_semi(14.0)));
                                ui.label(RichText::new(tx("Clic para iniciar", "Click to start")).color(tema::TEXTO_SUAVE).size(12.0));
                            });
                        });
                        ui.add_space(20.0);
                        ui.vertical(|ui| formulario(ui, &mut self.titulo, &mut self.contexto));
                    });
                } else {
                    formulario(ui, &mut self.titulo, &mut self.contexto);
                    ui.add_space(12.0);
                    if tema::boton_primario(ui, ic::GRABAR, tx("Empezar a grabar", "Start recording")).clicked() {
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
                                if tema::boton_grabar(ui, true, 104.0).on_hover_text(tx("Detener y procesar", "Stop and process")).clicked() {
                                    detener = true;
                                }
                                ui.label(RichText::new(tx("Detener", "Stop")).font(tema::f_semi(14.0)));
                            });
                        });
                        ui.add_space(20.0);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            tema::chip(ui, tx("EN VIVO", "LIVE"), tema::ROJO);
                            if let Some(a) = app {
                                tema::chip(ui, &tf!("Llamada de {a}", "{a} call"), tema::TEXTO_MEDIO);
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
                        tema::medidor(ui, ic::MICROFONO, tx("Tu micrófono", "Your microphone"), mic);
                        tema::medidor(ui, ic::AUDIO, tx("Audio de la llamada", "Call audio"), sis);
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if !amplio && tema::boton_primario(ui, ic::DETENER, tx("Detener y procesar", "Stop and process")).clicked() {
                                detener = true;
                            }
                            if tema::boton(ui, ic::CARPETA, tx("Abrir carpeta", "Open folder")).clicked() {
                                asistente_reuniones::sistema::abrir(carpeta);
                            }
                        });
                        if app.is_some() {
                            ui.label(
                                RichText::new(tf!("Se detiene sola {} s después de que termine la llamada.", "Stops on its own {} s after the call ends.", config::segundos_fin_llamada()))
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
                        ui.label(RichText::new(tx("Procesando la reunión", "Processing the meeting")).font(tema::f_semi(18.0)));
                        ui.label(RichText::new(tx("Puedes seguir trabajando; te aviso cuando las notas estén listas.", "Keep working; you'll be notified when the notes are ready.")).color(tema::TEXTO_SUAVE).size(13.0));
                    });
                });
                ui.add_space(14.0);
                paso(ui, ic::AUDIO, tx("Transcripción", "Transcription"), nombre_proveedor(&config::proveedor_stt()));
                paso(ui, ic::DOCUMENTO, tx("Notas", "Notes"), &config::modelo_claude());
            }
        });
    }

    fn tarjeta_ultima(&self, ui: &mut egui::Ui, e: &Estado) -> Option<(Pagina, Option<PathBuf>)> {
        let mut ir = None;
        tema::tarjeta(ui, |ui| {
            tema::titulo_seccion(ui, ic::DOCUMENTO, tx("Última reunión", "Last meeting"), "");
            match &e.ultimo {
                Some((carpeta, titulo)) => {
                    ui.add(egui::Label::new(RichText::new(titulo).font(tema::f_semi(16.0))).truncate());
                    ui.label(RichText::new(tx("Notas y transcripción listas", "Notes and transcript ready")).color(tema::VERDE).size(12.5));
                    ui.add_space(10.0);
                    if tema::boton_primario(ui, ic::VER, tx("Ver notas", "View notes")).clicked() {
                        ir = Some((Pagina::Reuniones, Some(carpeta.clone())));
                    }
                }
                None => {
                    ui.label(RichText::new(tx("Todavía no has grabado en esta sesión.", "You haven't recorded anything in this session yet.")).color(tema::TEXTO_SUAVE).size(13.5));
                    ui.add_space(10.0);
                    if tema::boton(ui, ic::BIBLIOTECA, tx("Ver todas las reuniones", "View all meetings")).clicked() {
                        ir = Some((Pagina::Reuniones, None));
                    }
                }
            }
        });
        ir
    }

    fn tarjeta_auto(&self, ui: &mut egui::Ui, ctl: &Controlador, e: &Estado) {
        tema::tarjeta(ui, |ui| {
            tema::titulo_seccion(ui, ic::RAYO, tx("Grabación automática", "Automatic recording"), "");
            let mut auto = e.automatico;
            if tema::opcion(ui, &mut auto, tx("Grabar cuando entre a una llamada", "Record when I join a call"), &tf!("Vigila: {}", "Watching: {}", config::apps_detectadas().join(", "))) {
                ctl.ordenar(Orden::Automatico(auto));
                tema::toast(if auto { tx("Grabación automática activada", "Automatic recording on") } else { tx("Grabación automática en pausa", "Automatic recording paused") });
            }
        });
    }

    fn tarjeta_actividad(&mut self, ui: &mut egui::Ui) {
        tema::tarjeta(ui, |ui| {
            let r = ui
                .horizontal(|ui| {
                    ui.label(RichText::new(ic::RELOJ).color(tema::TEXTO_SUAVE));
                    ui.label(RichText::new(tx("Actividad reciente", "Recent activity")).font(tema::f_semi(14.0)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(if self.ver_actividad { tx("Ocultar", "Hide") } else { tx("Mostrar", "Show") }).color(tema::ACENTO_CLARO).size(12.5));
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
                    ui.label(RichText::new(tx("Sin actividad todavía.", "No activity yet.")).color(tema::TEXTO_SUAVE));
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
