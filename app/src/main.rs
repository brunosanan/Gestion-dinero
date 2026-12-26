// En la versión final no se abre la consola negra de fondo; al desarrollar, sí (sirve para ver errores).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod calendario;
mod cambios_ui;
mod config_ui;
mod detalle_ui;
mod dibujo;
mod estado;
mod form_ui;
mod gastos_ui;
mod importar_ui;
mod inversiones;
mod md;
mod mejoras_ui;
mod restaurar_ui;
mod rutas;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use dibujo::Dibujo;
use gestion_core::db::{self, Base};
use slint::{ComponentHandle, Timer, TimerMode};

// Trae el código que build.rs generó a partir de ui/main.slint (por ejemplo, `VentanaPrincipal`).
slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    // La base se abre antes que la ventana porque dice cómo dibujarla.
    let carpeta = rutas::carpeta_datos();
    let abierta = Base::abrir(&carpeta);
    let preferida = Dibujo::leer(abierta.as_ref().ok());
    dibujo::activar(preferida);

    let ventana = VentanaPrincipal::new()?;
    ventana.set_version(env!("CARGO_PKG_VERSION").into());
    ventana.set_dibujo(preferida.nombre().into());

    // Si la base no se pudo abrir, la ventana lo muestra; si está dañada, ofrece restaurar un backup.
    let base = match abierta {
        Ok(base) => {
            ventana.set_base_ok(true);
            ventana.set_estado_base(
                format!("Datos en {}", carpeta.join(db::ARCHIVO).display()).into(),
            );
            Some(base)
        }
        Err(error) => {
            ventana.set_base_ok(false);
            ventana.set_base_danada(error.es_base_danada());
            ventana.set_estado_base(
                format!("No se pudo abrir la base en {}: {error}", carpeta.display()).into(),
            );
            None
        }
    };

    // Siempre abre en Gastos → Resumen (lo pone main.slint); "Ocultar montos" se recuerda.
    let app = Rc::new(RefCell::new(estado::App::nueva(base, carpeta)));
    estado::refrescar(&ventana, &mut app.borrow_mut());
    // Los precios vencidos se piden en segundo plano; la ventana ya muestra los últimos guardados.
    inversiones::actualizar_precios(&ventana, &mut app.borrow_mut(), false);
    estado::conectar(&ventana, app.clone());

    // Una vez por minuto se fija si cambió el día (decisión F3-8).
    let reloj = Timer::default();
    let v = ventana.as_weak();
    reloj.start(TimerMode::Repeated, Duration::from_secs(60), move || {
        if let (Some(ventana), Ok(mut app)) = (v.upgrade(), app.try_borrow_mut()) {
            estado::revisar_fecha(&ventana, &mut app);
        }
    });

    // Muestra la ventana y espera hasta que se cierre.
    ventana.run()
}
