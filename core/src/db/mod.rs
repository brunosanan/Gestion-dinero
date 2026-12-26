//! La base de datos: abrirla, migrarla y leer o escribir la configuración.

pub(crate) mod migraciones;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::{Error, Resultado};
use crate::fechas;
use crate::respaldo;

pub use migraciones::VERSION_ESQUEMA;

/// Nombre del archivo de la base dentro de la carpeta de datos.
pub const ARCHIVO: &str = "gestion.db";

/// Clave de `config`: desde qué fecha entran a Gastos las operaciones de Inversiones.
const AUTO_DESDE: &str = "autoFrom";

/// Una base abierta.
pub struct Base {
    conn: Connection,
    carpeta: Option<PathBuf>,
    /// Por qué no se pudo hacer el backup del día, si el último intento falló (decisión F5-2).
    pub(crate) falla_backup: Option<String>,
}

impl Base {
    /// Abre la base de la carpeta de datos (`carpeta/gestion.db`), y la crea si no existe.
    ///
    /// Si es de una versión anterior, primero hace un backup en `carpeta/backups/` y después la migra.
    /// Si es de una versión más nueva, devuelve `Error::BaseMasNueva` sin tocarla; si está dañada,
    /// `Error::BaseDanada` (así no se usa ni se copia a los backups).
    pub fn abrir(carpeta: &Path) -> Resultado<Base> {
        std::fs::create_dir_all(carpeta)?;
        let mut conn = Connection::open(carpeta.join(ARCHIVO))?;
        if !esta_sana(&conn) {
            return Err(Error::BaseDanada);
        }
        preparar(&conn)?;
        let backups = respaldo::carpeta_backups(carpeta);
        migraciones::aplicar(&mut conn, |c| {
            respaldo::backup_previo(c, &backups, "migracion").map(|_| ())
        })?;
        let base = Base {
            conn,
            carpeta: Some(carpeta.to_path_buf()),
            falla_backup: None,
        };
        // La primera vez, las operaciones de Inversiones entran a Gastos desde hoy, y esa fecha queda
        // guardada, como en la web. Si no, "hoy" se correría cada día y dejarían de contar.
        if base.config(AUTO_DESDE)?.is_none() {
            base.guardar_auto_desde(fechas::hoy())?;
        }
        Ok(base)
    }

    /// Una base vacía en memoria, para los tests.
    pub fn en_memoria() -> Resultado<Base> {
        let mut conn = Connection::open_in_memory()?;
        preparar(&conn)?;
        migraciones::aplicar(&mut conn, |_| Ok(()))?;
        Base::de_conexion(conn)
    }

    /// Una conexión ya abierta, sin carpeta de datos (para revisar un backup antes de restaurarlo).
    pub(crate) fn de_conexion(conn: Connection) -> Resultado<Base> {
        Ok(Base {
            conn,
            carpeta: None,
            falla_backup: None,
        })
    }

    /// Por qué no se pudo hacer el backup del día, si el último intento falló.
    pub fn falla_backup(&self) -> Option<&str> {
        self.falla_backup.as_deref()
    }

    /// Cambia desde qué fecha entran a Gastos las operaciones de Inversiones.
    pub fn guardar_auto_desde(&self, desde: fechas::NaiveDate) -> Resultado<()> {
        self.guardar_config(AUTO_DESDE, &desde.format("%Y-%m-%d").to_string())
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

/// Si SQLite puede leer el archivo entero (`quick_check`: con estos tamaños tarda menos de 1 ms).
/// Una base en uso por otro programa no cuenta como dañada.
pub(crate) fn esta_sana(conn: &Connection) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    match conn.query_row("PRAGMA quick_check(1)", [], |f| f.get::<_, String>(0)) {
        Ok(r) => r == "ok",
        Err(e) => !matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)),
    }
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
    fn auto_from_queda_guardado_la_primera_vez() {
        let carpeta = carpeta_temporal("auto-from");
        let base = Base::abrir(&carpeta).unwrap();
        let hoy = fechas::hoy().format("%Y-%m-%d").to_string();
        assert_eq!(base.config(AUTO_DESDE).unwrap(), Some(hoy));
        let otra = fechas::NaiveDate::from_ymd_opt(2026, 1, 15).unwrap();
        base.guardar_auto_desde(otra).unwrap();
        drop(base);
        let base = Base::abrir(&carpeta).unwrap();
        assert_eq!(
            base.config(AUTO_DESDE).unwrap().as_deref(),
            Some("2026-01-15"),
            "al reabrir no se pisa"
        );
        drop(base);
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
