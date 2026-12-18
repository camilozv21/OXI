//! Ícono en la bandeja del sistema (junto al reloj) con menú rápido.

use asistente_reuniones::controlador::{Controlador, Fase, Orden};
use eframe::egui;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::tema;

pub enum Accion {
    Abrir,
    Salir,
    VerUltima,
}

pub struct Bandeja {
    icono: TrayIcon,
    estado: MenuItem,
    abrir: MenuItem,
    grabar: MenuItem,
    detener: MenuItem,
    auto: CheckMenuItem,
    ultima: MenuItem,
    salir: MenuItem,
    gris: Icon,
    rojo: Icon,
    ambar: Icon,
}

fn icono(color: [u8; 3]) -> Icon {
    let (rgba, n) = tema::icono_rgba(color);
    Icon::from_rgba(rgba, n, n).expect("ícono válido")
}

impl Bandeja {
    pub fn crear(ctx: &egui::Context) -> anyhow::Result<Self> {
        let estado = MenuItem::new("Vigilando llamadas", false, None);
        let abrir = MenuItem::new("Abrir Oxi", true, None);
        let grabar = MenuItem::new("Grabar ahora", true, None);
        let detener = MenuItem::new("Detener y procesar", false, None);
        let auto = CheckMenuItem::new("Grabar llamadas automáticamente", true, asistente_reuniones::config::grabar_automatico(), None);
        let ultima = MenuItem::new("Ver la última reunión", false, None);
        let salir = MenuItem::new("Salir", true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &estado,
            &PredefinedMenuItem::separator(),
            &abrir,
            &grabar,
            &detener,
            &auto,
            &ultima,
            &PredefinedMenuItem::separator(),
            &salir,
        ])?;
        let gris = icono([240, 114, 41]);
        let icono_bandeja = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Oxi")
            .with_icon(gris.clone())
            .with_menu_on_left_click(false)
            .build()?;

        // Despertar a la app cuando se usa el ícono o su menú (aunque la ventana esté oculta).
        let c = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            PENDIENTES_MENU.lock().unwrap().push(e);
            c.request_repaint();
        })));
        let c = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            PENDIENTES_ICONO.lock().unwrap().push(e);
            c.request_repaint();
        }));

        Ok(Self {
            icono: icono_bandeja,
            estado,
            abrir,
            grabar,
            detener,
            auto,
            ultima,
            salir,
            gris,
            rojo: icono([232, 60, 60]),
            ambar: icono([242, 170, 50]),
        })
    }

    /// Procesa clics y actualiza el ícono según el estado. Devuelve acciones para la ventana.
    pub fn atender(&self, ctl: &Controlador) -> Vec<Accion> {
        let mut acciones = Vec::new();
        for e in PENDIENTES_ICONO.lock().unwrap().drain(..) {
            if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } | TrayIconEvent::Click { button: MouseButton::Left, button_state: tray_icon::MouseButtonState::Up, .. } = e {
                acciones.push(Accion::Abrir);
            }
        }
        for e in PENDIENTES_MENU.lock().unwrap().drain(..) {
            if e.id == self.abrir.id() {
                acciones.push(Accion::Abrir);
            } else if e.id == self.grabar.id() {
                ctl.ordenar(Orden::Grabar { titulo: None, contexto: None });
            } else if e.id == self.detener.id() {
                ctl.ordenar(Orden::Detener);
            } else if e.id == self.auto.id() {
                ctl.ordenar(Orden::Automatico(self.auto.is_checked()));
            } else if e.id == self.ultima.id() {
                acciones.push(Accion::VerUltima);
            } else if e.id == self.salir.id() {
                acciones.push(Accion::Salir);
            }
        }

        let est = ctl.estado();
        let (texto, ic) = match &est.fase {
            Fase::Esperando if est.automatico => ("Vigilando llamadas".to_string(), &self.gris),
            Fase::Esperando => ("En pausa (no graba solo)".to_string(), &self.gris),
            Fase::Grabando { desde, app, .. } => {
                let s = desde.elapsed().as_secs();
                let d = app.as_deref().map(|a| format!(" · {a}")).unwrap_or_default();
                (format!("Grabando {:02}:{:02}{d}", s / 60, s % 60), &self.rojo)
            }
            Fase::Procesando { .. } => ("Transcribiendo y generando notas…".to_string(), &self.ambar),
        };
        let disc = std::mem::discriminant(&est.fase);
        if *FASE_PREVIA.lock().unwrap() != Some(disc) {
            let _ = self.icono.set_icon(Some(ic.clone()));
        }
        let _ = self.icono.set_tooltip(Some(format!("Oxi · {texto}")));
        self.estado.set_text(&texto);
        self.grabar.set_enabled(matches!(est.fase, Fase::Esperando));
        self.detener.set_enabled(matches!(est.fase, Fase::Grabando { .. }));
        self.ultima.set_enabled(est.ultimo.is_some());
        if self.auto.is_checked() != est.automatico {
            self.auto.set_checked(est.automatico);
        }
        FASE_PREVIA.lock().unwrap().replace(disc);
        acciones
    }
}

static PENDIENTES_MENU: std::sync::Mutex<Vec<MenuEvent>> = std::sync::Mutex::new(Vec::new());
static PENDIENTES_ICONO: std::sync::Mutex<Vec<TrayIconEvent>> = std::sync::Mutex::new(Vec::new());
static FASE_PREVIA: std::sync::Mutex<Option<std::mem::Discriminant<Fase>>> = std::sync::Mutex::new(None);
