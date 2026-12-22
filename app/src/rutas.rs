//! Dónde van los datos (decisión P6).

use std::path::PathBuf;

/// Carpeta de datos: `%APPDATA%\GestionDinero`.
///
/// Mientras se programa (compilación de desarrollo) se usa `%APPDATA%\GestionDinero-dev`, así las
/// pruebas nunca tocan los datos reales.
pub fn carpeta_datos() -> PathBuf {
    let nombre = if cfg!(debug_assertions) {
        "GestionDinero-dev"
    } else {
        "GestionDinero"
    };
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(nombre)
}
