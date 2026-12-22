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
        "Estos datos son de una versión más nueva de la app (esquema {base}; esta versión entiende hasta el {app}). \
         Actualizá la app para abrirlos."
    )]
    BaseMasNueva { base: i64, app: i64 },

    #[error("{0}")]
    Formato(String),
}

/// Atajo: `Resultado<T>` es lo mismo que `Result<T, Error>`.
pub type Resultado<T> = std::result::Result<T, Error>;
