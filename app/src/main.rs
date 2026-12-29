// En la versión final no se abre la consola negra de fondo; al desarrollar, sí (sirve para ver errores).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualizar;
mod calendario;
mod cambios_ui;
mod config_ui;
mod detalle_ui;
mod dibujo;
mod estado;
mod form_ui;
mod gastos_ui;
mod importar_ui;
mod instancia;
mod inversiones;
mod md;
mod mejoras_ui;
mod restaurar_ui;
mod rutas;
mod ventana;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use dibujo::Dibujo;
use gestion_core::db::{self, Base};
use slint::{ComponentHandle, Timer, TimerMode};

// Trae el código que build.rs generó a partir de ui/main.slint (por ejemplo, `VentanaPrincipal`).
slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    // En este orden: los avisos de Velopack van aunque haya una ventana abierta, y una actualización
    // pendiente solo se instala si no la hay.
    actualizar::atender_avisos();
    let Some(instancia) = instancia::tomar() else {
        return Ok(()); // la otra ventana ya viene al frente
    };
    actualizar::iniciar();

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

    // Siempre abre en Gastos → Resumen (lo pone main.slint); "Ocultar importes" se recuerda.
    let app = Rc::new(RefCell::new(estado::App::nueva(base, carpeta)));
    estado::refrescar(&ventana, &mut app.borrow_mut());
    // Los precios vencidos se piden en segundo plano; la ventana ya muestra los últimos guardados.
    inversiones::actualizar_precios(&ventana, &mut app.borrow_mut(), false);
    estado::conectar(&ventana, app.clone());
    actualizar::buscar_si_toca(&ventana, &mut app.borrow_mut());
    instancia.escuchar(&ventana);

    // Una vez por minuto se fija si cambió el día (decisión F3-8).
    let reloj = Timer::default();
    let (v, a) = (ventana.as_weak(), app.clone());
    reloj.start(TimerMode::Repeated, Duration::from_secs(60), move || {
        if let (Some(ventana), Ok(mut app)) = (v.upgrade(), a.try_borrow_mut()) {
            estado::revisar_fecha(&ventana, &mut app);
        }
    });

    ventana::encajar_al_abrir(ventana.as_weak(), 200);

    // Muestra la ventana y espera hasta que se cierre.
    ventana.run()?;
    actualizar::terminar(&mut app.borrow_mut());
    Ok(())
}
