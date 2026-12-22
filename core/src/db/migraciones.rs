//! Migraciones del esquema: los archivos `migrations/NNN_*.sql`, dentro del exe.
//!
//! La versión del esquema de cada base se guarda en `PRAGMA user_version`: 0 en una base nueva,
//! y el número de la última migración aplicada después. Para cambiar el esquema se agrega un archivo
//! nuevo al final de `MIGRACIONES`; los que ya se publicaron no se tocan.

use rusqlite::Connection;

use crate::error::{Error, Resultado};

const MIGRACIONES: &[&str] = &[include_str!("../../migrations/001_inicial.sql")];

/// La versión de esquema que entiende esta versión de la app.
pub const VERSION_ESQUEMA: i64 = MIGRACIONES.len() as i64;

pub(crate) fn version(conn: &Connection) -> Resultado<i64> {
    Ok(conn.pragma_query_value(None, "user_version", |fila| fila.get(0))?)
}

/// Lleva la base a `VERSION_ESQUEMA`.
///
/// - Base nueva (versión 0): se crea todo.
/// - Base anterior: primero se llama a `antes_de_migrar` (para hacer un backup) y después se aplican
///   las migraciones que falten, todas en una sola transacción: si una falla, no queda nada a medias.
/// - Base más nueva que la app: error, y no se toca.
pub(crate) fn aplicar(
    conn: &mut Connection,
    antes_de_migrar: impl FnOnce(&Connection) -> Resultado<()>,
) -> Resultado<()> {
    let actual = version(conn)?;
    if actual > VERSION_ESQUEMA {
        return Err(Error::BaseMasNueva {
            base: actual,
            app: VERSION_ESQUEMA,
        });
    }
    if actual == VERSION_ESQUEMA {
        return Ok(());
    }
    if actual > 0 {
        antes_de_migrar(conn)?;
    }

    let tx = conn.transaction()?;
    for sql in &MIGRACIONES[actual as usize..] {
        tx.execute_batch(sql)?;
    }
    tx.pragma_update(None, "user_version", VERSION_ESQUEMA)?;
    tx.commit()?;
    Ok(())
}
