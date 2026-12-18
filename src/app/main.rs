//! Oxi: app de escritorio (ventana + ícono en la bandeja).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(any(windows, feature = "vista")))]
fn main() {
    eprintln!("La app de escritorio solo está disponible en Windows. Usa `reuniones` en la terminal.");
}

#[cfg(any(windows, feature = "vista"))]
mod ajustes;
#[cfg(windows)]
mod bandeja;
#[cfg(all(not(windows), feature = "vista"))]
mod bandeja {
    use asistente_reuniones::controlador::Controlador;
    pub enum Accion {
        Abrir,
        Salir,
        VerUltima,
    }
    pub struct Bandeja;
    impl Bandeja {
        pub fn crear(_: &eframe::egui::Context) -> anyhow::Result<Self> {
            anyhow::bail!("sin bandeja en la vista previa")
        }
        pub fn atender(&self, _: &Controlador) -> Vec<Accion> {
            Vec::new()
        }
    }
}
#[cfg(any(windows, feature = "vista"))]
mod grabar;
#[cfg(any(windows, feature = "vista"))]
mod reuniones;
#[cfg(any(windows, feature = "vista"))]
mod tema;

#[cfg(any(windows, feature = "vista"))]
fn tam_inicial() -> [f32; 2] {
    std::env::var("OXI_TAM")
        .ok()
        .and_then(|t| t.split_once('x').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?])))
        .unwrap_or([1240.0, 800.0])
}

#[cfg(any(windows, feature = "vista"))]
fn main() -> eframe::Result {
    asistente_reuniones::config::cargar_env();
    asistente_reuniones::idioma::iniciar();
    let minimizada = std::env::args().any(|a| a == "--minimizada");
    let opciones = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(app::TITULO)
            .with_inner_size(tam_inicial())
            .with_min_inner_size([720.0, 520.0])
            .with_icon(tema::icono_ventana())
            .with_visible(!minimizada),
        ..Default::default()
    };
    eframe::run_native(app::TITULO, opciones, Box::new(move |cc| Ok(Box::new(app::App::nueva(cc, minimizada)))))
}

#[cfg(any(windows, feature = "vista"))]
mod app {
    use std::time::Duration;

    use asistente_reuniones::controlador::{Controlador, Fase};
    use asistente_reuniones::config;
    use eframe::egui;

    use crate::{ajustes, bandeja, grabar, reuniones, tema};

    pub const TITULO: &str = "Oxi";

    #[derive(PartialEq, Clone, Copy)]
    pub enum Pagina {
        Grabar,
        Reuniones,
        Ajustes,
    }

    pub struct App {
        pub ctl: Controlador,
        pub pagina: Pagina,
        pub grabar: grabar::Vista,
        pub reuniones: reuniones::Vista,
        pub ajustes: ajustes::Vista,
        bandeja: Option<bandeja::Bandeja>,
        visible: bool,
        salir: bool,
    }

    impl App {
        pub fn nueva(cc: &eframe::CreationContext<'_>, minimizada: bool) -> Self {
            tema::aplicar(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let ctl = Controlador::iniciar(move || ctx.request_repaint());
            let bandeja = bandeja::Bandeja::crear(&cc.egui_ctx).ok();
            let faltan = !config::faltantes().is_empty();
            let mut reuniones = reuniones::Vista::default();
            if let Ok(c) = std::env::var("OXI_ABRIR") {
                reuniones.abrir_carpeta(std::path::Path::new(&c));
            }
            Self {
                ctl,
                pagina: match std::env::var("OXI_PAGINA").as_deref() {
                    Ok("reuniones") => Pagina::Reuniones,
                    Ok("ajustes") => Pagina::Ajustes,
                    Ok("grabar") => Pagina::Grabar,
                    _ if faltan => Pagina::Ajustes,
                    _ => Pagina::Grabar,
                },
                grabar: grabar::Vista::default(),
                reuniones,
                ajustes: ajustes::Vista::nueva(),
                bandeja,
                visible: !minimizada,
                salir: false,
            }
        }

        pub fn mostrar_ventana(&mut self, ctx: &egui::Context) {
            self.visible = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        pub fn ocultar_ventana(&mut self, ctx: &egui::Context) {
            self.visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        pub fn salir(&mut self, ctx: &egui::Context) {
            let ocupado = !matches!(self.ctl.estado().fase, Fase::Esperando);
            if ocupado {
                asistente_reuniones::controlador::notificar(
                    TITULO,
                    asistente_reuniones::idioma::t("Estoy grabando o procesando una reunión. Detén la grabación y espera a que termine antes de salir.", "A meeting is being recorded or processed. Stop the recording and wait for it to finish before quitting."),
                );
                self.mostrar_ventana(ctx);
                return;
            }
            self.salir = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    impl eframe::App for App {
        fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            // La bandeja se atiende aquí: logic() corre aunque la ventana esté oculta.
            if let Some(b) = self.bandeja.take() {
                for accion in b.atender(&self.ctl) {
                    match accion {
                        bandeja::Accion::Abrir => self.mostrar_ventana(ctx),
                        bandeja::Accion::Salir => self.salir(ctx),
                        bandeja::Accion::VerUltima => {
                            if let Some((carpeta, _)) = self.ctl.estado().ultimo {
                                self.pagina = Pagina::Reuniones;
                                self.reuniones.abrir_carpeta(&carpeta);
                            }
                            self.mostrar_ventana(ctx);
                        }
                    }
                }
                self.bandeja = Some(b);
            }

            // Cerrar la ventana la oculta: el asistente sigue vigilando llamadas.
            if ctx.input(|i| i.viewport().close_requested()) && !self.salir {
                if self.bandeja.is_some() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.ocultar_ventana(ctx);
                }
            }

            let grabando = matches!(self.ctl.estado().fase, Fase::Grabando { .. });
            let espera = if grabando && self.visible { Duration::from_millis(80) } else { Duration::from_millis(700) };
            ctx.request_repaint_after(espera);
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let estado = self.ctl.estado();
            self.reuniones.sincronizar(estado.version);
            let compacto = ui.ctx().content_rect().width() < 1040.0;

            egui::Panel::left("navegacion")
                .exact_size(if compacto { 72.0 } else { 232.0 })
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(tema::FONDO_LATERAL)
                        .stroke(egui::Stroke::new(1.0, tema::BORDE))
                        .inner_margin(egui::Margin::symmetric(if compacto { 12 } else { 16 }, 20)),
                )
                .show(ui, |ui| {
                    if compacto {
                        ui.vertical_centered(|ui| tema::logo(ui, 36.0));
                    } else {
                        ui.horizontal(|ui| {
                            tema::logo(ui, 36.0);
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                ui.add_space(1.0);
                                ui.label(egui::RichText::new("Oxi").font(tema::f_semi(19.0)));
                                ui.add_space(-6.0);
                                ui.label(egui::RichText::new(asistente_reuniones::idioma::t("Notas de reuniones", "Meeting notes")).color(tema::TEXTO_SUAVE).size(12.5));
                            });
                        });
                    }
                    ui.add_space(28.0);
                    if !compacto {
                        ui.label(egui::RichText::new(asistente_reuniones::idioma::t("MENÚ", "MENU")).size(11.0).color(tema::TEXTO_SUAVE).font(tema::f_semi(11.0)));
                        ui.add_space(2.0);
                    }
                    for (p, icono, texto) in [
                        (Pagina::Grabar, tema::ic::MICROFONO, asistente_reuniones::idioma::t("Grabar", "Record")),
                        (Pagina::Reuniones, tema::ic::BIBLIOTECA, asistente_reuniones::idioma::t("Reuniones", "Meetings")),
                        (Pagina::Ajustes, tema::ic::AJUSTES, asistente_reuniones::idioma::t("Ajustes", "Settings")),
                    ] {
                        if tema::boton_nav(ui, self.pagina == p, icono, texto, compacto).clicked() {
                            self.pagina = p;
                        }
                        ui.add_space(2.0);
                    }

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        if !compacto {
                            let mut cambiar = None;
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                        .size(11.0)
                                        .color(tema::TEXTO_SUAVE.gamma_multiply(0.7)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let ingles = asistente_reuniones::idioma::ingles();
                                    for (en, cod) in [(true, "EN"), (false, "ES")] {
                                        let activo = ingles == en;
                                        let r = ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(cod)
                                                    .size(11.5)
                                                    .font(tema::f_semi(11.5))
                                                    .color(if activo { tema::ACENTO_CLARO } else { tema::TEXTO_SUAVE }),
                                            )
                                            .sense(egui::Sense::click()),
                                        );
                                        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !activo {
                                            cambiar = Some(en);
                                        }
                                    }
                                });
                            });
                            if let Some(en) = cambiar {
                                self.ajustes.fijar_idioma(en);
                            }
                            ui.add_space(4.0);
                        }
                        tema::chip_estado(ui, &estado, compacto);
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(tema::FONDO).inner_margin(egui::Margin::symmetric(if compacto { 20 } else { 36 }, 28)))
                .show(ui, |ui| match self.pagina {
                    Pagina::Grabar => {
                        if let Some(destino) = self.grabar.ui(ui, &self.ctl, &estado) {
                            self.pagina = destino.0;
                            if let Some(c) = destino.1 {
                                self.reuniones.abrir_carpeta(&c);
                            }
                        }
                    }
                    Pagina::Reuniones => self.reuniones.ui(ui, &self.ctl, &estado),
                    Pagina::Ajustes => self.ajustes.ui(ui, &self.ctl),
                });

            tema::dibujar_toast(ui.ctx());
            let animando = !matches!(estado.fase, Fase::Esperando);
            if animando && self.visible {
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        }
    }
}
