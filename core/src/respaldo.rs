//! Backups. Por ahora solo los "previos": los que se hacen antes de migrar la base o de importar.
//! Los diarios, la exportación y la restauración llegan en F5 (docs/PLAN.md §5).

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::error::Resultado;

/// Cuántos backups previos se guardan; los más viejos se borran.
pub const PREVIOS_A_CONSERVAR: usize = 5;

const PREFIJO_PREVIO: &str = "previo-";

/// La carpeta de backups dentro de la carpeta de datos.
pub fn carpeta_backups(carpeta_datos: &Path) -> PathBuf {
    carpeta_datos.join("backups")
}

/// Copia la base a `carpeta/previo-AAAA-MM-DD-hhmmss-motivo.db` y deja solo los últimos
/// `PREVIOS_A_CONSERVAR`. Usa la API de backup de SQLite, que es segura aunque la base esté abierta.
pub fn backup_previo(conn: &Connection, carpeta: &Path, motivo: &str) -> Resultado<PathBuf> {
    std::fs::create_dir_all(carpeta)?;
    let sello = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
    let ruta = carpeta.join(format!("{PREFIJO_PREVIO}{sello}-{motivo}.db"));
    conn.backup(
        rusqlite::MAIN_DB,
        &ruta,
        None::<fn(rusqlite::backup::Progress)>,
    )?;
    limpiar_previos(carpeta)?;
    Ok(ruta)
}

/// Borra los backups previos más viejos. Los nombres empiezan con la fecha y hora, así que
/// ordenarlos por nombre es ordenarlos por antigüedad.
fn limpiar_previos(carpeta: &Path) -> Resultado<()> {
    let mut previos: Vec<PathBuf> = std::fs::read_dir(carpeta)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(PREFIJO_PREVIO) && n.ends_with(".db"))
        })
        .collect();
    previos.sort();
    let sobran = previos.len().saturating_sub(PREVIOS_A_CONSERVAR);
    for viejo in &previos[..sobran] {
        std::fs::remove_file(viejo)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deja_solo_los_ultimos_cinco() {
        let carpeta =
            std::env::temp_dir().join(format!("gestion-test-backups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&carpeta);
        std::fs::create_dir_all(&carpeta).unwrap();
        for i in 0..7 {
            std::fs::write(carpeta.join(format!("previo-2026-01-0{i}-000000-x.db")), "").unwrap();
        }
        std::fs::write(carpeta.join("diario-2026-01-01.db"), "").unwrap();

        limpiar_previos(&carpeta).unwrap();

        let mut quedan: Vec<String> = std::fs::read_dir(&carpeta)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        quedan.sort();
        assert_eq!(quedan.len(), 6, "5 previos + el diario, que no se toca");
        assert_eq!(quedan[0], "diario-2026-01-01.db");
        assert_eq!(quedan[1], "previo-2026-01-02-000000-x.db");
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn el_backup_tiene_los_datos() {
        let base = crate::db::Base::en_memoria().unwrap();
        base.guardar_config("clave", "valor").unwrap();
        let carpeta =
            std::env::temp_dir().join(format!("gestion-test-backup-datos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&carpeta);

        let ruta = backup_previo(base.conexion(), &carpeta, "prueba").unwrap();

        let copia = Connection::open(&ruta).unwrap();
        let valor: String = copia
            .query_row("SELECT valor FROM config WHERE clave = 'clave'", [], |f| {
                f.get(0)
            })
            .unwrap();
        assert_eq!(valor, "valor");
        drop(copia);
        std::fs::remove_dir_all(&carpeta).unwrap();
    }
}
