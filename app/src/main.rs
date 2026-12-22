// En la versión final no se abre la consola negra de fondo; al desarrollar, sí (sirve para ver errores).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dibujo;
mod inicio;
mod rutas;

use std::cell::RefCell;
use std::rc::Rc;

use dibujo::Dibujo;
use gestion_core::db::{self, Base};

// Trae el código que build.rs generó a partir de ui/main.slint (por ejemplo, `VentanaPrincipal`).
slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    // Cuando exista la pantalla de Configuración, la preferencia se va a leer de la tabla `config`.
    let preferida = Dibujo::default();
    dibujo::activar(preferida);

    let ventana = VentanaPrincipal::new()?;
    ventana.set_version(env!("CARGO_PKG_VERSION").into());
    ventana.set_dibujo(preferida.nombre().into());

    // Abrir (o crear) la base. Si falla, la ventana lo muestra y los botones quedan desactivados.
    let carpeta = rutas::carpeta_datos();
    let base = match Base::abrir(&carpeta) {
        Ok(base) => {
            ventana.set_base_ok(true);
            ventana.set_estado_base(
                format!("Datos en {}", carpeta.join(db::ARCHIVO).display()).into(),
            );
            Some(base)
        }
        Err(error) => {
            ventana.set_base_ok(false);
            ventana.set_estado_base(
                format!("No se pudo abrir la base en {}: {error}", carpeta.display()).into(),
            );
            None
        }
    };

    let estado = Rc::new(RefCell::new(inicio::Estado::new(base)));
    inicio::refrescar(&ventana, &estado.borrow());
    inicio::conectar(&ventana, estado);

    // Muestra la ventana y espera hasta que se cierre.
    ventana.run()
}
