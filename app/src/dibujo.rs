//! Cómo se dibuja la ventana: por software (la CPU) o con la placa de video (OpenGL).
//!
//! Por defecto se dibuja **por software**: en una PC de prueba usó ~19 MB de RAM, contra ~80–108 MB con la
//! placa de video, porque el driver reserva mucha memoria. La placa de video se puede activar desde
//! Configuración. Ver docs/PLAN.md, decisiones P10 y P12.

use slint::BackendSelector;

/// La forma de dibujar que eligió el usuario.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dibujo {
    #[default]
    Software,
    #[expect(
        dead_code,
        reason = "se va a elegir desde Configuración, cuando exista"
    )]
    PlacaDeVideo,
}

impl Dibujo {
    /// Texto para mostrar en la interfaz.
    pub fn nombre(self) -> &'static str {
        match self {
            Dibujo::Software => "por software",
            Dibujo::PlacaDeVideo => "con la placa de video",
        }
    }
}

/// Activa la forma de dibujar elegida. Hay que llamarla antes de crear la primera ventana.
///
/// Si la placa de video no está disponible, Slint pasa solo a otra forma de dibujar en lugar de no abrir.
/// Si alguien define la variable de entorno `SLINT_BACKEND` (útil para probar), se respeta esa.
pub fn activar(preferida: Dibujo) {
    if std::env::var_os("SLINT_BACKEND").is_some() {
        return;
    }
    let renderer = match preferida {
        Dibujo::Software => "software",
        Dibujo::PlacaDeVideo => "femtovg",
    };
    let elegido = BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name(renderer.into())
        .select();
    if let Err(error) = elegido {
        // No se pudo: Slint usa la forma de dibujar que tenga por defecto.
        eprintln!("No se pudo dibujar {}: {error}", preferida.nombre());
    }
}
