// En la versión final no se abre la consola negra de fondo; al desarrollar, sí (sirve para ver errores).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gestion_core::dinero::Pesos;

// Trae el código que build.rs generó a partir de ui/main.slint (por ejemplo, `VentanaPrincipal`).
slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let ventana = VentanaPrincipal::new()?;

    ventana.set_version(env!("CARGO_PKG_VERSION").into());
    ventana.set_ejemplo_monto(Pesos::desde_centavos(123_456_789).fmt_con_centavos().into());

    // Muestra la ventana y espera hasta que se cierre.
    ventana.run()
}
