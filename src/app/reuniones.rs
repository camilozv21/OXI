//! Biblioteca de reuniones: lista, buscador, notas, transcripción y archivos.

use std::path::{Path, PathBuf};

use asistente_reuniones::controlador::{Controlador, Estado, Fase, Orden};
use asistente_reuniones::indice::{self, Indice};
use asistente_reuniones::stt::{Transcripcion, reloj};
use asistente_reuniones::{config, sistema};
use eframe::egui::{self, RichText};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::tema::{self, ic};

#[derive(PartialEq, Clone, Copy, Default)]
enum Pestana {
    #[default]
    Notas,
    Transcripcion,
    Archivos,
}

struct Detalle {
    carpeta: PathBuf,
    titulo: String,
    fecha: String,
    notas: Option<String>,
    transcripcion: Option<Transcripcion>,
    meta: serde_json::Value,
    archivos: Vec<(String, u64)>,
    pendiente: bool,
}

#[derive(Default)]
pub struct Vista {
    lista: Vec<indice::Reunion>,
    pendientes: Vec<PathBuf>,
    busqueda: String,
    busqueda_hecha: String,
    resultados: Vec<indice::Resultado>,
    detalle: Option<Detalle>,
    pestana: Pestana,
    cache: CommonMarkCache,
    version: Option<u64>,
    resaltar: String,
    scroll_pendiente: bool,
    cerrar: bool,
}

impl Vista {
    /// Recarga la lista cuando el asistente termina una reunión.
    pub fn sincronizar(&mut self, version: u64) {
        if self.version != Some(version) {
            self.version = Some(version);
            self.recargar();
        }
    }

    fn recargar(&mut self) {
        if let Ok(idx) = Indice::abrir() {
            let mut l = idx.listar(1000).unwrap_or_default();
            if l.is_empty() && idx.reindexar_todo().unwrap_or(0) > 0 {
                l = idx.listar(1000).unwrap_or_default();
            }
            self.lista = l;
        }
        self.pendientes = Indice::pendientes();
        if let Some(d) = &self.detalle {
            let c = d.carpeta.clone();
            self.abrir_carpeta(&c);
        }
        self.busqueda_hecha.clear();
    }

    pub fn abrir_carpeta(&mut self, carpeta: &Path) {
        let id = carpeta.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let notas = std::fs::read_to_string(carpeta.join("notas.md")).ok();
        let transcripcion = std::fs::read_to_string(carpeta.join("transcripcion.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Transcripcion>(&s).ok());
        let meta = std::fs::read_to_string(carpeta.join("reunion.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(serde_json::Value::Null);
        let titulo = notas
            .as_deref()
            .and_then(asistente_reuniones::pipeline::titulo_de)
            .or_else(|| meta["titulo"].as_str().map(String::from))
            .unwrap_or_else(|| id.clone());
        let mut archivos: Vec<(String, u64)> = std::fs::read_dir(carpeta)
            .map(|it| {
                it.flatten()
                    .filter(|e| e.path().is_file())
                    .map(|e| (e.file_name().to_string_lossy().to_string(), e.metadata().map(|m| m.len()).unwrap_or(0)))
                    .collect()
            })
            .unwrap_or_default();
        archivos.sort();
        let pendiente = transcripcion.is_none();
        self.detalle = Some(Detalle {
            carpeta: carpeta.to_path_buf(),
            titulo,
            fecha: fecha_de(&id),
            notas,
            transcripcion,
            meta,
            archivos,
            pendiente,
        });
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, ctl: &Controlador, e: &Estado) {
        let ocupado = !matches!(e.fase, Fase::Esperando);
        let amplio = ui.available_width() >= tema::ANCHO_AMPLIO;

        // Encabezado: título, buscador y acciones.
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Reuniones").font(tema::f_semi(26.0)));
                ui.add_space(-2.0);
                let n = self.lista.len();
                ui.label(RichText::new(format!("{n} {}", if n == 1 { "reunión guardada" } else { "reuniones guardadas" })).color(tema::TEXTO_SUAVE).size(14.0));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if tema::boton_primario_habil(ui, !ocupado, ic::SUBIR, if amplio { "Importar audio o video" } else { "Importar" })
                    .on_hover_text("Transcribe una grabación que ya tengas (mp3, mp4, m4a, wav…)")
                    .clicked()
                {
                    if let Some(f) = rfd::FileDialog::new()
                        .add_filter("Audio o video", &["mp3", "mp4", "m4a", "wav", "webm", "ogg", "mov", "mkv", "flac", "aac"])
                        .pick_file()
                    {
                        ctl.ordenar(Orden::ProcesarArchivo(f));
                        tema::toast("Procesando el archivo; aparecerá en la lista al terminar");
                    }
                }
                if tema::boton_icono(ui, ic::ACTUALIZAR, "Actualizar lista").clicked() {
                    self.recargar();
                    tema::toast("Lista actualizada");
                }
            });
        });
        ui.add_space(14.0);
        buscador(ui, &mut self.busqueda);
        if self.busqueda.trim() != self.busqueda_hecha {
            self.busqueda_hecha = self.busqueda.trim().to_string();
            self.resultados = if self.busqueda_hecha.is_empty() {
                Vec::new()
            } else {
                Indice::abrir().and_then(|i| i.buscar(&self.busqueda_hecha, 80)).unwrap_or_default()
            };
        }
        ui.add_space(14.0);

        if amplio {
            egui::Panel::left("lista_reuniones")
                .default_size(340.0)
                .min_size(270.0)
                .max_size(520.0)
                .resizable(true)
                .frame(egui::Frame::new().inner_margin(egui::Margin { right: 14, ..Default::default() }))
                .show(ui, |ui| self.columna_lista(ui));
            egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: 10, ..Default::default() })).show(ui, |ui| {
                match self.detalle.take() {
                    None => {
                        tema::vacio(
                            ui,
                            ic::DOCUMENTO,
                            "Elige una reunión",
                            "Aquí verás sus notas, la transcripción completa y los archivos.",
                        );
                    }
                    Some(d) => {
                        self.ver_detalle(ui, &d, ctl, ocupado, false);
                        if self.detalle.is_none() && !self.cerrar {
                            self.detalle = Some(d);
                        }
                        self.cerrar = false;
                    }
                }
            });
        } else {
            match self.detalle.take() {
                None => self.columna_lista(ui),
                Some(d) => {
                    self.ver_detalle(ui, &d, ctl, ocupado, true);
                    if self.detalle.is_none() && !self.cerrar {
                        self.detalle = Some(d);
                    }
                    self.cerrar = false;
                }
            }
        }
    }

    fn columna_lista(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink(false).id_salt("lista_scroll").show(ui, |ui| {
            if !self.busqueda_hecha.is_empty() {
                self.lista_resultados(ui);
            } else {
                self.lista_reuniones(ui);
            }
        });
    }

    fn lista_reuniones(&mut self, ui: &mut egui::Ui) {
        if self.lista.is_empty() && self.pendientes.is_empty() {
            tema::vacio(
                ui,
                ic::MICROFONO,
                "Aún no hay reuniones",
                &format!("Graba tu primera reunión o importa un audio. Se guardan en {}", config::dir_reuniones().display()),
            );
            return;
        }
        let seleccion = self.detalle.as_ref().map(|d| d.carpeta.clone());
        let mut abrir: Option<PathBuf> = None;
        if !self.pendientes.is_empty() {
            grupo(ui, "SIN PROCESAR");
            for p in &self.pendientes {
                let id = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let titulo = id.splitn(3, '_').nth(2).unwrap_or(&id).replace('-', " ");
                if fila(ui, seleccion.as_deref() == Some(p.as_path()), &id, &titulo, &fecha_de(&id), Some(("Pendiente", tema::AMBAR))).clicked() {
                    abrir = Some(p.clone());
                }
            }
        }
        let mut mes_actual = String::new();
        for r in &self.lista {
            let ruta = PathBuf::from(&r.ruta);
            let id = ruta.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let mes = mes_de(&id);
            if mes != mes_actual {
                grupo(ui, &mes.to_uppercase());
                mes_actual = mes;
            }
            let hora = id.split('_').nth(1).map(|h| h.replace('-', ":")).unwrap_or_default();
            let sub = match r.duracion_min {
                Some(m) => format!("{hora}  ·  {} min", m.round()),
                None => hora,
            };
            if fila(ui, seleccion.as_deref() == Some(ruta.as_path()), &id, &r.titulo, &sub, None).clicked() {
                abrir = Some(ruta);
            }
        }
        if let Some(p) = abrir {
            self.resaltar.clear();
            self.pestana = Pestana::Notas;
            self.abrir_carpeta(&p);
        }
    }

    fn lista_resultados(&mut self, ui: &mut egui::Ui) {
        if self.resultados.is_empty() {
            tema::vacio(ui, ic::BUSCAR, "Sin resultados", "Prueba con otras palabras. Se busca en las transcripciones y en las notas.");
            return;
        }
        grupo(ui, &format!("{} RESULTADOS", self.resultados.len()));
        let mut abrir: Option<(PathBuf, bool)> = None;
        for r in &self.resultados {
            let marco = egui::Frame::new()
                .fill(tema::TARJETA)
                .stroke(egui::Stroke::new(1.0, tema::BORDE))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(14, 12));
            let resp = marco
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(&r.titulo).font(tema::f_semi(14.0))).truncate());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&r.fecha).color(tema::TEXTO_SUAVE).size(12.0));
                        if r.momento == "notas" {
                            tema::chip(ui, "Notas", tema::ACENTO_CLARO);
                        } else {
                            tema::chip(ui, &r.momento, tema::TEXTO_MEDIO);
                        }
                        if !r.hablante.is_empty() {
                            ui.label(RichText::new(&r.hablante).color(tema::color_hablante(&r.hablante)).size(12.0));
                        }
                    });
                    ui.add_space(2.0);
                    ui.label(resaltado(&r.fragmento));
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                ui.painter().rect_stroke(resp.rect, 10.0, egui::Stroke::new(1.0, tema::ACENTO.gamma_multiply(0.6)), egui::StrokeKind::Inside);
            }
            if resp.clicked() {
                abrir = Some((config::dir_reuniones().join(&r.reunion_id), r.momento != "notas"));
            }
            ui.add_space(8.0);
        }
        if let Some((p, en_transcripcion)) = abrir {
            self.resaltar = self.busqueda_hecha.clone();
            self.scroll_pendiente = true;
            self.pestana = if en_transcripcion { Pestana::Transcripcion } else { Pestana::Notas };
            self.abrir_carpeta(&p);
        }
    }

    fn ver_detalle(&mut self, ui: &mut egui::Ui, d: &Detalle, ctl: &Controlador, ocupado: bool, con_volver: bool) {
        if con_volver {
            if tema::boton(ui, ic::ATRAS, "Reuniones").clicked() {
                self.cerrar = true;
                return;
            }
            ui.add_space(8.0);
        }

        // Título y metadatos
        ui.add(egui::Label::new(RichText::new(&d.titulo).font(tema::f_semi(24.0))).wrap());
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            meta(ui, ic::CALENDARIO, &d.fecha);
            if let Some(t) = &d.transcripcion {
                if let Some(s) = t.duracion_s {
                    meta(ui, ic::RELOJ, &format!("{} min", (s / 60.0).round()));
                }
                let hablantes: std::collections::BTreeSet<String> = t.intervenciones.iter().map(|i| t.nombre(&i.hablante)).collect();
                meta(ui, ic::PERSONAS, &format!("{} {}", hablantes.len(), if hablantes.len() == 1 { "persona" } else { "personas" }));
                meta(ui, ic::AUDIO, crate::grabar::nombre_proveedor(&t.proveedor));
            }
            if d.meta["origen"].as_str() == Some("automatica") {
                tema::chip(ui, "Automática", tema::VERDE);
            }
        });
        ui.add_space(12.0);

        // Acciones
        ui.horizontal_wrapped(|ui| {
            if let Some(n) = &d.notas {
                if tema::boton_primario(ui, ic::COPIAR, "Copiar notas").clicked() {
                    ui.ctx().copy_text(n.clone());
                    tema::toast("Notas copiadas al portapapeles");
                }
            }
            if let Some(t) = &d.transcripcion {
                if tema::boton(ui, ic::COPIAR, "Copiar transcripción").clicked() {
                    ui.ctx().copy_text(t.a_markdown());
                    tema::toast("Transcripción copiada al portapapeles");
                }
            }
            let audio = ["mezcla.wav", "mic.wav"].iter().map(|f| d.carpeta.join(f)).find(|p| p.exists());
            if tema::boton_habil(ui, audio.is_some(), ic::REPRODUCIR, "Escuchar").clicked() {
                if let Some(a) = &audio {
                    sistema::abrir(a);
                }
            }
            let tiene_pistas = d.carpeta.join("mic.wav").exists() && d.carpeta.join("sistema.wav").exists();
            ui.menu_button(RichText::new(ic::MAS).size(15.0), |ui| {
                ui.set_min_width(220.0);
                if ui.button(format!("{}   Abrir carpeta", ic::CARPETA)).clicked() {
                    sistema::abrir(&d.carpeta);
                    ui.close();
                }
                if d.transcripcion.is_some() {
                    if ui.add_enabled(!ocupado, egui::Button::new(format!("{}   Regenerar notas", ic::RAYO))).clicked() {
                        ctl.ordenar(Orden::Procesar { carpeta: d.carpeta.clone(), solo_notas: true });
                        tema::toast("Regenerando notas con Claude…");
                        ui.close();
                    }
                }
                if tiene_pistas && !d.pendiente {
                    if ui.add_enabled(!ocupado, egui::Button::new(format!("{}   Volver a transcribir", ic::ACTUALIZAR))).clicked() {
                        ctl.ordenar(Orden::Procesar { carpeta: d.carpeta.clone(), solo_notas: false });
                        tema::toast("Transcribiendo de nuevo…");
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Más acciones");
        });
        ui.add_space(14.0);

        if d.pendiente {
            tema::tarjeta(ui, |ui| {
                tema::titulo_seccion(ui, ic::AVISO, "Esta grabación aún no se ha transcrito", "Puede pasar si faltaba una clave en Ajustes o hubo un error de conexión.");
                let falta = config::faltantes();
                if !falta.is_empty() {
                    ui.label(RichText::new(format!("Falta configurar: {}", falta.join(", "))).color(tema::AMBAR).size(13.0));
                    ui.add_space(6.0);
                }
                if tema::boton_primario_habil(ui, !ocupado && falta.is_empty(), ic::RAYO, "Procesar ahora").clicked() {
                    ctl.ordenar(Orden::Procesar { carpeta: d.carpeta.clone(), solo_notas: false });
                    tema::toast("Procesando la grabación…");
                }
            });
            return;
        }

        let idx = match self.pestana {
            Pestana::Notas => 0,
            Pestana::Transcripcion => 1,
            Pestana::Archivos => 2,
        };
        if let Some(n) = tema::pestanas(ui, idx, &[(ic::DOCUMENTO, "Notas"), (ic::CHAT, "Transcripción"), (ic::CARPETA, "Archivos")]) {
            self.pestana = [Pestana::Notas, Pestana::Transcripcion, Pestana::Archivos][n];
        }
        ui.add_space(6.0);

        egui::ScrollArea::vertical().auto_shrink(false).id_salt("detalle_scroll").show(ui, |ui| {
            ui.add_space(8.0);
            match self.pestana {
                Pestana::Notas => match &d.notas {
                    Some(n) => {
                        tema::centrado(ui, 820.0, |ui| {
                            ui.style_mut().text_styles.insert(egui::TextStyle::Body, tema::f(15.0));
                            ui.style_mut().spacing.item_spacing.y = 10.0;
                            // El título ya está arriba: no repetir el primer encabezado.
                            let cuerpo = match n.trim_start().strip_prefix("# ") {
                                Some(resto) => resto.split_once('\n').map(|(_, r)| r).unwrap_or(""),
                                None => n.as_str(),
                            };
                            CommonMarkViewer::new().show(ui, &mut self.cache, cuerpo);
                        });
                    }
                    None => tema::vacio(ui, ic::DOCUMENTO, "Sin notas todavía", "Usa “Regenerar notas” en el menú de más acciones."),
                },
                Pestana::Transcripcion => {
                    if let Some(t) = &d.transcripcion {
                        let q = self.resaltar.to_lowercase();
                        tema::centrado(ui, 900.0, |ui| {
                            for i in &t.intervenciones {
                                let nombre = t.nombre(&i.hablante);
                                let coincide = !q.is_empty() && q.split_whitespace().any(|w| i.texto.to_lowercase().contains(w));
                                let fondo = if coincide { tema::ACENTO_SUAVE } else { egui::Color32::TRANSPARENT };
                                let r = egui::Frame::new().fill(fondo).corner_radius(10).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal_top(|ui| {
                                        tema::avatar(ui, &nombre, 34.0);
                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(&nombre).font(tema::f_semi(13.5)).color(tema::color_hablante(&nombre)));
                                                ui.label(RichText::new(reloj(i.inicio_ms)).monospace().size(11.5).color(tema::TEXTO_SUAVE));
                                            });
                                            ui.add_space(-4.0);
                                            ui.add(egui::Label::new(RichText::new(&i.texto).size(14.5).color(tema::TEXTO)).wrap());
                                        });
                                    });
                                });
                                if coincide && self.scroll_pendiente {
                                    self.scroll_pendiente = false;
                                    r.response.scroll_to_me(Some(egui::Align::Center));
                                }
                            }
                        });
                    }
                }
                Pestana::Archivos => {
                    tema::tarjeta(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(RichText::new(d.carpeta.display().to_string()).monospace().size(12.0).color(tema::TEXTO_SUAVE)).truncate());
                        });
                        ui.add_space(8.0);
                        for (k, (nombre, bytes)) in d.archivos.iter().enumerate() {
                            if k > 0 {
                                tema::separador(ui);
                            }
                            ui.horizontal(|ui| {
                                ui.set_min_height(40.0);
                                let icono = if nombre.ends_with(".wav") { ic::AUDIO } else { ic::DOCUMENTO };
                                tema::icono_en_caja(ui, icono, tema::ACENTO, 28.0);
                                ui.vertical(|ui| {
                                    ui.add_space(2.0);
                                    ui.label(RichText::new(nombre).size(13.5));
                                    ui.add_space(-6.0);
                                    ui.label(RichText::new(format!("{}  ·  {}", descripcion(nombre), tamano(*bytes))).color(tema::TEXTO_SUAVE).size(11.5));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if tema::boton_icono(ui, ic::ABRIR, "Abrir").clicked() {
                                        sistema::abrir(&d.carpeta.join(nombre));
                                    }
                                });
                            });
                        }
                    });
                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("transcripcion.json tiene cada intervención con hablante y tiempos: úsalo para llevar la reunión a otras herramientas.")
                                .color(tema::TEXTO_SUAVE)
                                .size(12.0),
                        )
                        .wrap(),
                    );
                }
            }
            ui.add_space(16.0);
        });
    }
}

fn buscador(ui: &mut egui::Ui, texto: &mut String) {
    egui::Frame::new()
        .fill(tema::CAMPO)
        .stroke(egui::Stroke::new(1.0, tema::BORDE))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(ic::BUSCAR).color(tema::TEXTO_SUAVE).size(14.0));
                let ancho = ui.available_width() - if texto.is_empty() { 0.0 } else { 36.0 };
                ui.add(
                    egui::TextEdit::singleline(texto)
                        .hint_text("Buscar en todo lo que se dijo y en las notas…")
                        .frame(egui::Frame::NONE)
                        .desired_width(ancho)
                        .margin(egui::vec2(4.0, 8.0)),
                );
                if !texto.is_empty() && tema::boton_icono(ui, "\u{E711}", "Limpiar").clicked() {
                    texto.clear();
                }
            });
        });
}

fn grupo(ui: &mut egui::Ui, texto: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(texto).font(tema::f_semi(11.0)).color(tema::TEXTO_SUAVE));
    ui.add_space(2.0);
}

fn meta(ui: &mut egui::Ui, icono: &str, texto: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(icono).color(tema::TEXTO_SUAVE).size(13.0));
        ui.label(RichText::new(texto).color(tema::TEXTO_MEDIO).size(13.0));
    });
}

/// Fila de la lista: fecha en un cuadro, título y subtítulo.
fn fila(ui: &mut egui::Ui, activa: bool, id: &str, titulo: &str, sub: &str, chip: Option<(&str, egui::Color32)>) -> egui::Response {
    let alto = 62.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), alto), egui::Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let p = ui.painter();
    if activa {
        p.rect_filled(rect, 10.0, tema::ACENTO_SUAVE);
        p.rect_stroke(rect, 10.0, egui::Stroke::new(1.0, tema::ACENTO.gamma_multiply(0.55)), egui::StrokeKind::Inside);
    } else if hover > 0.0 {
        p.rect_filled(rect, 10.0, egui::Color32::from_white_alpha((9.0 * hover) as u8));
    }
    // cuadro de fecha
    let (dia, mes) = dia_mes(id);
    let caja = egui::Rect::from_min_size(rect.left_top() + egui::vec2(10.0, 10.0), egui::vec2(42.0, 42.0));
    p.rect_filled(caja, 9.0, if activa { tema::ACENTO.gamma_multiply(0.25) } else { tema::TARJETA_ALTA });
    p.text(caja.center() - egui::vec2(0.0, 7.0), egui::Align2::CENTER_CENTER, &dia, tema::f_semi(16.0), if activa { tema::ACENTO_CLARO } else { tema::TEXTO });
    p.text(caja.center() + egui::vec2(0.0, 10.0), egui::Align2::CENTER_CENTER, &mes, tema::f(10.5), tema::TEXTO_SUAVE);
    // textos
    let x = caja.right() + 12.0;
    let ancho_txt = (rect.right() - x - 10.0).max(20.0);
    let galley = ui.painter().layout(titulo.to_string(), tema::f_semi(14.0), tema::TEXTO, ancho_txt);
    let galley = if galley.rows.len() > 1 {
        // truncar a una línea
        let mut job = egui::text::LayoutJob::simple_singleline(titulo.to_string(), tema::f_semi(14.0), tema::TEXTO);
        job.wrap = egui::text::TextWrapping::truncate_at_width(ancho_txt);
        ui.painter().layout_job(job)
    } else {
        galley
    };
    p.galley(egui::pos2(x, rect.top() + 12.0), galley, tema::TEXTO);
    let sub_pos = egui::pos2(x, rect.top() + 36.0);
    let r_sub = p.text(sub_pos, egui::Align2::LEFT_TOP, sub, tema::f(12.0), tema::TEXTO_SUAVE);
    if let Some((t, c)) = chip {
        let chip_rect = egui::Rect::from_min_size(egui::pos2(r_sub.right() + 8.0, sub_pos.y - 1.0), egui::vec2(t.len() as f32 * 6.5 + 14.0, 18.0));
        p.rect_filled(chip_rect, 9.0, c.gamma_multiply(0.16));
        p.text(chip_rect.center(), egui::Align2::CENTER_CENTER, t, tema::f_semi(10.5), c);
    }
    ui.add_space(4.0);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

fn partes_fecha(id: &str) -> Option<(u32, usize, u32)> {
    let f = id.split('_').next()?;
    let p: Vec<&str> = f.split('-').collect();
    if p.len() != 3 {
        return None;
    }
    let anio: u32 = p[0].parse().ok()?;
    let mes: usize = p[1].parse().ok()?;
    let dia: u32 = p[2].parse().ok()?;
    (1..=12).contains(&mes).then_some((anio, mes, dia))
}

fn dia_mes(id: &str) -> (String, String) {
    match partes_fecha(id) {
        Some((_, m, d)) => (d.to_string(), MESES[m - 1][..3].to_uppercase()),
        None => ("–".into(), String::new()),
    }
}

fn mes_de(id: &str) -> String {
    match partes_fecha(id) {
        Some((a, m, _)) => format!("{} {a}", MESES[m - 1]),
        None => "otras".into(),
    }
}

fn descripcion(nombre: &str) -> &'static str {
    match nombre {
        "notas.md" => "Notas de la reunión",
        "transcripcion.md" => "Transcripción legible",
        "transcripcion.txt" => "Transcripción en texto plano",
        "transcripcion.json" => "Transcripción con tiempos y hablantes",
        "mezcla.wav" => "Audio completo",
        "mic.wav" => "Tu micrófono",
        "sistema.wav" => "Audio de la llamada",
        "reunion.json" => "Datos de la reunión",
        _ => "Archivo",
    }
}

/// Convierte «palabra» del buscador en texto resaltado.
fn resaltado(fragmento: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let normal = egui::TextFormat { color: tema::TEXTO_SUAVE, font_id: egui::FontId::proportional(13.0), ..Default::default() };
    let fuerte = egui::TextFormat { color: tema::TEXTO, font_id: egui::FontId::proportional(13.0), background: tema::ACENTO.gamma_multiply(0.35), ..Default::default() };
    let mut dentro = false;
    let mut actual = String::new();
    for ch in fragmento.chars() {
        match ch {
            '«' | '»' => {
                job.append(&actual, 0.0, if dentro { fuerte.clone() } else { normal.clone() });
                actual.clear();
                dentro = ch == '«';
            }
            c => actual.push(c),
        }
    }
    job.append(&actual, 0.0, if dentro { fuerte } else { normal });
    job.wrap.max_width = f32::INFINITY;
    job
}

fn fecha_de(id: &str) -> String {
    // 2026-12-18_10-30_Titulo -> 18/12/2026 10:30
    let p: Vec<&str> = id.splitn(3, '_').collect();
    match (p.first(), p.get(1)) {
        (Some(f), Some(h)) if f.len() == 10 && h.len() == 5 => {
            let fp: Vec<&str> = f.split('-').collect();
            format!("{}/{}/{} {}", fp[2], fp[1], fp[0], h.replace('-', ":"))
        }
        _ => id.to_string(),
    }
}

fn tamano(b: u64) -> String {
    match b {
        b if b >= 1 << 30 => format!("{:.1} GB", b as f64 / (1u64 << 30) as f64),
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64),
        b if b >= 1 << 10 => format!("{:.0} KB", b as f64 / 1024.0),
        b => format!("{b} B"),
    }
}
