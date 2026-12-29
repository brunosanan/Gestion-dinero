//! El estado de la app mientras está abierta, y los botones y menús que lo cambian.
//!
//! Los movimientos se leen de la base una vez y quedan en memoria (decisión F2-3); se vuelven a
//! leer solo después de un cambio (importar, cargar, editar, borrar, deshacer) o al cambiar el día.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gestion_core::db::Base;
use gestion_core::fechas::{self, NaiveDate};
use gestion_core::gastos::{Historial, Kind, Mes, Movimientos, Periodos};
use gestion_core::importar::Preparado;
use slint::{ComponentHandle, Timer, TimerMode};

use crate::actualizar::{self, Actualizador};
use crate::form_ui::{self, FormEstado};
use crate::gastos_ui::{self, Filtro};
use crate::inversiones::{self, Inversiones};
use crate::{VentanaPrincipal, cambios_ui, config_ui, detalle_ui, importar_ui, restaurar_ui};

/// Clave de la tabla `config` donde se recuerda "Ocultar importes" (decisión F3-6).
const CLAVE_OCULTAR: &str = "ocultarMontos";

/// Clave de `config` donde se recuerda si los pendientes están abiertos (decisión L-1).
const CLAVE_PENDIENTES: &str = "pendientesAbiertos";

/// Cuánto queda a la vista el cartel de abajo.
const DURACION_AVISO: Duration = Duration::from_secs(6);

/// Lo que espera la respuesta de la ventana emergente (Cancelar / confirmar).
pub enum Pregunta {
    /// Un archivo ya leído que reemplaza los datos si se confirma.
    Importar(Box<dyn Preparado>),
    /// Cerrar el formulario de carga perdiendo lo que estaba en "Para cargar".
    Descartar,
    /// Lo mismo en la ventana de operaciones de Inversiones.
    DescartarOp,
    /// Reemplazar todos los datos por los de este backup.
    Restaurar(PathBuf),
    /// Exportar pisando archivos que ya están: la ruta y el contenido de cada uno.
    Exportar(Vec<(PathBuf, String)>),
    /// Desinstalar y borrar también los datos.
    DesinstalarTodo,
}

pub struct App {
    pub base: Option<Base>,
    /// La carpeta de datos (también cuando la base no se pudo abrir).
    pub carpeta: PathBuf,
    /// La fecha con que se hicieron las cuentas (cambia sola a medianoche, decisión F3-8).
    pub hoy: NaiveDate,
    pub ocultar: bool,
    /// Los movimientos de Gastos, en memoria. `None` solo antes de la primera lectura.
    pub movs: Option<Movimientos>,
    /// Filtros y búsqueda de Ingresos (0) y Egresos (1).
    pub filtros: [Filtro; 2],
    /// El mes del Resumen con el detalle abierto (uno a la vez, como en la web).
    pub mes_abierto: Option<Mes>,
    pub pregunta: Option<Pregunta>,
    /// El formulario de cargar o editar, si está abierto.
    pub form: Option<FormEstado>,
    /// Deshacer y rehacer (Ctrl+Z / Ctrl+Y), sin límite mientras la app está abierta.
    pub historial: Historial,
    /// Inversiones: la cartera, los precios y su actualización.
    pub inv: Inversiones,
    /// Configuración: el mes del calendario y los backups de la lista.
    pub config: config_ui::EstadoConfig,
    /// El día en que ya se avisó que no se pudo hacer el backup (una vez por día alcanza).
    falla_avisada: Option<NaiveDate>,
    pub actualizador: Actualizador,
    reloj_aviso: Timer,
}

impl App {
    pub fn nueva(base: Option<Base>, carpeta: PathBuf) -> App {
        let ocultar = base
            .as_ref()
            .and_then(|b| b.config(CLAVE_OCULTAR).ok().flatten())
            .is_some_and(|v| v == "1");
        let inv = Inversiones::nueva(base.as_ref());
        App {
            inv,
            base,
            carpeta,
            hoy: fechas::hoy(),
            ocultar,
            movs: None,
            filtros: Default::default(),
            mes_abierto: None,
            pregunta: None,
            form: None,
            historial: Historial::default(),
            config: Default::default(),
            falla_avisada: None,
            actualizador: Default::default(),
            reloj_aviso: Timer::default(),
        }
    }

    /// Los meses de toda la app: de cobro a cobro o de calendario, según Configuración.
    pub fn periodos(&self) -> Periodos {
        self.movs
            .as_ref()
            .map_or_else(Periodos::default, Periodos::calcular)
    }

    /// Vuelve a leer los movimientos de la base.
    pub fn recargar(&mut self) -> gestion_core::Resultado<()> {
        // Sin base (no se pudo abrir), las pantallas se muestran vacías.
        self.movs = Some(match &self.base {
            Some(base) => Movimientos::cargar(base, self.hoy)?,
            None => Movimientos::cargar(&Base::en_memoria()?, self.hoy)?,
        });
        match &self.base {
            Some(base) => self.inv.recargar(base)?,
            None => self.inv.recargar(&Base::en_memoria()?)?,
        }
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
    avisar_falla_backup(ventana, app);
}

/// El cambio se guardó, pero sin el backup del día (decisión F5-2). El cartel sale una vez por día;
/// en Configuración queda a la vista hasta que se pueda hacer.
fn avisar_falla_backup(ventana: &VentanaPrincipal, app: &mut App) {
    let Some(falla) = app.base.as_ref().and_then(Base::falla_backup) else {
        return;
    };
    if app.falla_avisada == Some(app.hoy) {
        return;
    }
    app.falla_avisada = Some(app.hoy);
    importar_ui::aviso(
        ventana,
        "No se pudo hacer la copia de seguridad de hoy",
        &format!(
            "El cambio se guardó igual. Con el próximo cambio se intenta de nuevo.\n\n{falla}"
        ),
        vec![],
    );
}

/// Redibuja todo con lo que ya está en memoria.
pub fn pintar(ventana: &VentanaPrincipal, app: &mut App) {
    ventana.set_ocultar(app.ocultar);
    gastos_ui::pintar_resumen(ventana, app);
    gastos_ui::pintar_lista(ventana, app, Kind::Ingreso);
    gastos_ui::pintar_lista(ventana, app, Kind::Egreso);
    gastos_ui::pintar_pendientes(ventana, app);
    inversiones::pintar(ventana, app);
}

/// Muestra el cartel de abajo por unos segundos.
pub fn avisar(ventana: &VentanaPrincipal, app: &App, texto: &str) {
    ventana.set_aviso(texto.into());
    let v = ventana.as_weak();
    app.reloj_aviso
        .start(TimerMode::SingleShot, DURACION_AVISO, move || {
            if let Some(ventana) = v.upgrade() {
                ventana.set_aviso("".into());
            }
        });
}

/// Una pregunta en la ventana emergente; la respuesta la maneja `conectar`.
pub fn preguntar(
    ventana: &VentanaPrincipal,
    app: &mut App,
    pregunta: Pregunta,
    titulo: &str,
    mensaje: &str,
    confirmar: &str,
) {
    app.pregunta = Some(pregunta);
    ventana.set_dialogo_titulo(titulo.into());
    ventana.set_dialogo_mensaje(mensaje.into());
    ventana.set_dialogo_lineas(importar_ui::modelo(vec![]));
    ventana.set_dialogo_pregunta(true);
    ventana.set_dialogo_confirmar(confirmar.into());
    ventana.set_dialogo_visible(true);
}

/// Conecta los menús y botones de la ventana.
pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    importar_ui::conectar(ventana, app.clone());
    form_ui::conectar(ventana, app.clone());
    cambios_ui::conectar(ventana, app.clone());
    detalle_ui::conectar(ventana, app.clone());
    inversiones::conectar(ventana, app.clone());
    config_ui::conectar(ventana, app.clone());
    restaurar_ui::conectar(ventana, app.clone());
    actualizar::conectar(ventana, app.clone());

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_tema_cambiado(move || {
        pintar(&v.unwrap(), &mut a.borrow_mut());
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_dialogo_confirmado(move || {
        let ventana = v.unwrap();
        ventana.set_dialogo_visible(false);
        let mut app = a.borrow_mut();
        match app.pregunta.take() {
            Some(Pregunta::Importar(preparado)) => {
                importar_ui::guardar(&ventana, &mut app, preparado)
            }
            Some(Pregunta::Descartar) => form_ui::cerrar(&ventana, &mut app),
            Some(Pregunta::DescartarOp) => inversiones::operacion::cerrar(&ventana, &mut app),
            Some(Pregunta::Restaurar(ruta)) => restaurar_ui::restaurar(&ventana, &mut app, &ruta),
            Some(Pregunta::DesinstalarTodo) => actualizar::confirmar_desinstalar(&mut app, true),
            Some(Pregunta::Exportar(archivos)) => config_ui::escribir(&ventana, &archivos),
            None => {}
        }
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_dialogo_cancelado(move || {
        v.unwrap().set_dialogo_visible(false);
        a.borrow_mut().pregunta = None;
    });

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

    // Cerrados mientras no se hayan abierto nunca.
    let abiertos = app
        .borrow()
        .base
        .as_ref()
        .and_then(|b| b.config(CLAVE_PENDIENTES).ok().flatten())
        .is_some_and(|v| v == "1");
    ventana.set_pendientes_abierto(abiertos);
    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_pendientes_abrir_cerrar(move || {
        let ventana = v.unwrap();
        let abiertos = !ventana.get_pendientes_abierto();
        ventana.set_pendientes_abierto(abiertos);
        if let Some(base) = &a.borrow().base {
            // Si no se puede guardar, solo no se recuerda para la próxima vez.
            let _ = base.guardar_config(CLAVE_PENDIENTES, if abiertos { "1" } else { "0" });
        }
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
        // El Explorador de Windows; si no abre, no hay nada que hacer.
        let _ = std::process::Command::new("explorer")
            .arg(&a.borrow().carpeta)
            .spawn();
    });

    ventana.on_salir(|| {
        let _ = slint::quit_event_loop();
    });
}

/// Si cambió el día con la app abierta, rehace las cuentas: los pendientes de hoy pasan a la lista,
/// "Este mes" avanza, etc. Se llama una vez por minuto.
pub fn revisar_fecha(ventana: &VentanaPrincipal, app: &mut App) {
    inversiones::reloj(ventana, app);
    let hoy = fechas::hoy();
    if hoy != app.hoy {
        app.hoy = hoy;
        refrescar(ventana, app);
        actualizar::buscar_si_toca(ventana, app);
    }
}
