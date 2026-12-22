//! El estado de la app mientras está abierta, y los botones y menús que lo cambian.
//!
//! Los movimientos se leen de la base una vez y quedan en memoria (decisión F2-3); se vuelven a
//! leer solo después de un cambio (importar, y en F3b cargar, editar o borrar) o al cambiar el día.

use std::cell::RefCell;
use std::rc::Rc;

use gestion_core::db::Base;
use gestion_core::fechas::{self, NaiveDate};
use gestion_core::gastos::{Kind, Movimientos};
use gestion_core::importar::Preparado;
use slint::ComponentHandle;

use crate::gastos_ui::{self, Filtro};
use crate::{VentanaPrincipal, importar_ui, inversiones_ui};

/// Clave de la tabla `config` donde se recuerda "Ocultar montos" (decisión F3-6).
const CLAVE_OCULTAR: &str = "ocultarMontos";

pub struct App {
    pub base: Option<Base>,
    /// La fecha con que se hicieron las cuentas (cambia sola a medianoche, decisión F3-8).
    pub hoy: NaiveDate,
    pub ocultar: bool,
    /// Los movimientos de Gastos, en memoria. `None` si no hay base.
    pub movs: Option<Movimientos>,
    /// Filtros y búsqueda de Ingresos (0) y Egresos (1).
    pub filtros: [Filtro; 2],
    /// Un archivo ya leído que espera la confirmación del usuario para reemplazar los datos.
    pub pendiente: Option<Box<dyn Preparado>>,
}

impl App {
    pub fn nueva(base: Option<Base>) -> App {
        let ocultar = base
            .as_ref()
            .and_then(|b| b.config(CLAVE_OCULTAR).ok().flatten())
            .is_some_and(|v| v == "1");
        App {
            base,
            hoy: fechas::hoy(),
            ocultar,
            movs: None,
            filtros: Default::default(),
            pendiente: None,
        }
    }

    /// Vuelve a leer los movimientos de la base.
    pub fn recargar(&mut self) -> gestion_core::Resultado<()> {
        // Sin base (no se pudo abrir), las pantallas se muestran vacías.
        self.movs = Some(match &self.base {
            Some(base) => Movimientos::cargar(base, self.hoy)?,
            None => Movimientos::cargar(&Base::en_memoria()?, self.hoy)?,
        });
        Ok(())
    }
}

/// Lee todo de nuevo y redibuja todas las pantallas.
pub fn refrescar(ventana: &VentanaPrincipal, app: &mut App) {
    if let Err(error) = app.recargar() {
        importar_ui::aviso(
            ventana,
            "No se pudieron leer los datos",
            &error.to_string(),
            vec![],
        );
    }
    pintar(ventana, app);
}

/// Redibuja todo con lo que ya está en memoria.
pub fn pintar(ventana: &VentanaPrincipal, app: &mut App) {
    ventana.set_ocultar(app.ocultar);
    gastos_ui::pintar_resumen(ventana, app);
    gastos_ui::pintar_lista(ventana, app, Kind::Ingreso);
    gastos_ui::pintar_lista(ventana, app, Kind::Egreso);
    gastos_ui::pintar_pendientes(ventana, app);
    inversiones_ui::pintar(ventana, app);
}

/// Conecta los menús y botones de la ventana.
pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    importar_ui::conectar(ventana, app.clone());

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_cambiar_ocultar(move || {
        let ventana = v.unwrap();
        let mut app = a.borrow_mut();
        app.ocultar = !app.ocultar;
        if let Some(base) = &app.base {
            // Si no se puede guardar, igual se oculta: solo no se recuerda para la próxima vez.
            let _ = base.guardar_config(CLAVE_OCULTAR, if app.ocultar { "1" } else { "0" });
        }
        pintar(&ventana, &mut app);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_filtrar(move |lista| {
        let kind = if lista == 0 {
            Kind::Ingreso
        } else {
            Kind::Egreso
        };
        let ventana = v.unwrap();
        let mut app = a.borrow_mut();
        gastos_ui::leer_filtro(&ventana, &mut app, kind);
        gastos_ui::pintar_lista(&ventana, &mut app, kind);
    });

    let a = app.clone();
    ventana.on_abrir_carpeta(move || {
        if let Some(carpeta) = a.borrow().base.as_ref().and_then(|b| b.carpeta()) {
            // El Explorador de Windows; si no abre, no hay nada que hacer.
            let _ = std::process::Command::new("explorer").arg(carpeta).spawn();
        }
    });

    ventana.on_salir(|| {
        let _ = slint::quit_event_loop();
    });
}

/// Si cambió el día con la app abierta, rehace las cuentas: los pendientes de hoy pasan a la lista,
/// "Este mes" avanza, etc. Se llama una vez por minuto.
pub fn revisar_fecha(ventana: &VentanaPrincipal, app: &mut App) {
    let hoy = fechas::hoy();
    if hoy != app.hoy {
        app.hoy = hoy;
        refrescar(ventana, app);
    }
}
