//! La base de datos: abrirla, migrarla y leer o escribir la configuración.

mod migraciones;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Resultado;
use crate::respaldo;

pub use migraciones::VERSION_ESQUEMA;

/// Nombre del archivo de la base dentro de la carpeta de datos.
pub const ARCHIVO: &str = "gestion.db";

/// Una base abierta.
pub struct Base {
    conn: Connection,
    carpeta: Option<PathBuf>,
}

impl Base {
    /// Abre la base de la carpeta de datos (`carpeta/gestion.db`), y la crea si no existe.
    ///
    /// Si es de una versión anterior, primero hace un backup en `carpeta/backups/` y después la migra.
    /// Si es de una versión más nueva, devuelve `Error::BaseMasNueva` sin tocarla.
    pub fn abrir(carpeta: &Path) -> Resultado<Base> {
        std::fs::create_dir_all(carpeta)?;
        let mut conn = Connection::open(carpeta.join(ARCHIVO))?;
        preparar(&conn)?;
        let backups = respaldo::carpeta_backups(carpeta);
        migraciones::aplicar(&mut conn, |c| {
            respaldo::backup_previo(c, &backups, "migracion").map(|_| ())
        })?;
        Ok(Base {
            conn,
            carpeta: Some(carpeta.to_path_buf()),
        })
    }

    /// Una base vacía en memoria, para los tests.
    pub fn en_memoria() -> Resultado<Base> {
        let mut conn = Connection::open_in_memory()?;
        preparar(&conn)?;
        migraciones::aplicar(&mut conn, |_| Ok(()))?;
        Ok(Base {
            conn,
            carpeta: None,
        })
    }

    /// La carpeta de datos (None si la base está en memoria).
    pub fn carpeta(&self) -> Option<&Path> {
        self.carpeta.as_deref()
    }

    /// La versión del esquema de esta base.
    pub fn version(&self) -> Resultado<i64> {
        migraciones::version(&self.conn)
    }

    pub fn conexion(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conexion_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Un valor de la tabla `config`, o None si no está.
    pub fn config(&self, clave: &str) -> Resultado<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT valor FROM config WHERE clave = ?1", [clave], |f| {
                f.get(0)
            })
            .optional()?)
    }

    /// Guarda un valor en la tabla `config`.
    pub fn guardar_config(&self, clave: &str, valor: &str) -> Resultado<()> {
        guardar_config(&self.conn, clave, valor)
    }
}

/// Lo mismo que `Base::guardar_config`, para usar dentro de una transacción.
pub(crate) fn guardar_config(conn: &Connection, clave: &str, valor: &str) -> Resultado<()> {
    conn.execute(
        "INSERT INTO config (clave, valor) VALUES (?1, ?2)
         ON CONFLICT (clave) DO UPDATE SET valor = excluded.valor",
        params![clave, valor],
    )?;
    Ok(())
}

/// Ajustes de cada conexión.
fn preparar(conn: &Connection) -> Resultado<()> {
    // SQLite no controla las claves foráneas (por ejemplo, que la categoría exista) si no se le pide.
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("gestion-test-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        c
    }

    #[test]
    fn base_nueva_tiene_el_esquema_y_las_categorias() {
        let base = Base::en_memoria().unwrap();
        assert_eq!(base.version().unwrap(), VERSION_ESQUEMA);
        let cats: i64 = base
            .conexion()
            .query_row("SELECT COUNT(*) FROM categoria", [], |f| f.get(0))
            .unwrap();
        assert_eq!(cats, 16);
    }

    #[test]
    fn abrir_dos_veces_no_rompe_nada() {
        let carpeta = carpeta_temporal("reabrir");
        {
            let base = Base::abrir(&carpeta).unwrap();
            base.guardar_config("prueba", "1").unwrap();
        }
        let base = Base::abrir(&carpeta).unwrap();
        assert_eq!(base.config("prueba").unwrap().as_deref(), Some("1"));
        assert!(
            !respaldo::carpeta_backups(&carpeta).exists(),
            "sin migraciones pendientes no hace falta backup"
        );
        drop(base);
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn base_mas_nueva_no_se_abre() {
        let carpeta = carpeta_temporal("mas-nueva");
        {
            let base = Base::abrir(&carpeta).unwrap();
            base.conexion()
                .pragma_update(None, "user_version", VERSION_ESQUEMA + 1)
                .unwrap();
        }
        match Base::abrir(&carpeta) {
            Err(Error::BaseMasNueva { base, app }) => {
                assert_eq!(base, VERSION_ESQUEMA + 1);
                assert_eq!(app, VERSION_ESQUEMA);
            }
            otro => panic!("se esperaba BaseMasNueva, vino {:?}", otro.err()),
        }
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn config_se_reemplaza() {
        let base = Base::en_memoria().unwrap();
        assert_eq!(base.config("x").unwrap(), None);
        base.guardar_config("x", "a").unwrap();
        base.guardar_config("x", "b").unwrap();
        assert_eq!(base.config("x").unwrap().as_deref(), Some("b"));
    }
}
