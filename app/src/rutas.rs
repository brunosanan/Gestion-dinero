//! Dónde van los datos (decisión P6) y de dónde salen las actualizaciones (F6-1).

use std::path::{Path, PathBuf};

/// Solo para probar el instalador: si al compilar está definida la variable `GESTION_PRUEBA`, esa carpeta
/// se usa para los datos (`datos\`) y para buscar versiones nuevas (`versiones\`). La versión que se
/// publica se compila sin ella. Ver `tools/empaquetar.ps1`.
const PRUEBA: Option<&str> = option_env!("GESTION_PRUEBA");

/// El repo donde se publican las versiones.
pub const REPO: &str = "https://github.com/brunosanan/Gestion-dinero";

/// El nombre de la carpeta de datos. Mientras se programa es otro, así las pruebas nunca tocan los datos
/// reales y las dos apps pueden estar abiertas a la vez.
pub fn nombre_app() -> &'static str {
    if PRUEBA.is_some() {
        "GestionDinero-prueba"
    } else if cfg!(debug_assertions) {
        "GestionDinero-dev"
    } else {
        "GestionDinero"
    }
}

/// Carpeta de datos: `%APPDATA%\GestionDinero`.
pub fn carpeta_datos() -> PathBuf {
    if let Some(prueba) = PRUEBA {
        return Path::new(prueba).join("datos");
    }
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(nombre_app())
}

/// La carpeta de donde salen las versiones nuevas al probar el instalador.
pub fn versiones_de_prueba() -> Option<PathBuf> {
    PRUEBA.map(|p| Path::new(p).join("versiones"))
}
