//! Errores de `core`. Todos tienen un mensaje en castellano que se puede mostrar al usuario.

/// Lo que puede salir mal en `core`.
///
/// `#[from]` permite usar `?` sobre un error de SQLite, de archivo o de JSON: se convierte solo.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Error de la base de datos: {0}")]
    Base(#[from] rusqlite::Error),

    #[error("No se pudo leer o escribir un archivo: {0}")]
    Archivo(#[from] std::io::Error),

    #[error("El archivo no es un JSON válido: {0}")]
    Json(#[from] serde_json::Error),

    #[error(
        "Estos datos son de una versión más nueva de la app (esquema {base}; esta versión \
         entiende hasta el {app}). Hay que actualizar la app para abrirlos."
    )]
    BaseMasNueva { base: i64, app: i64 },

    #[error("El archivo de la base de datos está dañado.")]
    BaseDanada,

    #[error("{0}")]
    Formato(String),
}

impl Error {
    /// Si la base está dañada: en ese caso la app ofrece restaurar un backup (decisión F5-4).
    pub fn es_base_danada(&self) -> bool {
        matches!(self, Error::BaseDanada)
    }
}

/// Atajo: `Resultado<T>` es lo mismo que `Result<T, Error>`.
pub type Resultado<T> = std::result::Result<T, Error>;
