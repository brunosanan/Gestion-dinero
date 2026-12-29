//! Backups de `gestion.db` y cómo volver a uno (docs/PLAN.md §5).
//!
//! Hay tres tipos, y el nombre del archivo dice cuál es:
//! - `diario-AAAA-MM-DD.db`: cómo estaba la base antes del primer cambio de ese día.
//! - `previo-AAAA-MM-DD-hhmmss-motivo.db`: antes de migrar, importar o restaurar.
//! - `manual-AAAA-MM-DD-hhmmss.db`: con "Hacer copia de seguridad ahora". No se borran solos.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use rusqlite::{Connection, OpenFlags, params};

use crate::db::{ARCHIVO, Base, migraciones};
use crate::error::{Error, Resultado};
use crate::fechas::{self, Datelike, NaiveDate};
use crate::gastos::Movimientos;
use crate::inversiones::Cartera;

/// Cuántos backups previos se guardan; los más viejos se borran.
pub const PREVIOS_A_CONSERVAR: usize = 5;
/// Cuántos diarios se guardan. De los más viejos queda el último de cada mes.
pub const DIARIOS_A_CONSERVAR: usize = 7;
/// Durante cuántos meses se guarda uno por mes.
pub const MESES_A_CONSERVAR: i32 = 12;

const PREFIJO_DIARIO: &str = "diario-";
const PREFIJO_PREVIO: &str = "previo-";
const PREFIJO_MANUAL: &str = "manual-";

/// Lo de la tabla `config` que es de esta PC y no de los datos: al restaurar no cambia (F5-3).
const PREFERENCIAS: &[&str] = &[
    "ocultarMontos",
    "pendientesAbiertos",
    "dibujo",
    crate::gastos::CLAVE_MODO,
    "actualizacionBuscada",
    "versionSalteada",
];

/// La copia ya revisada que se usa para restaurar; se borra al terminar.
const PREPARADA: &str = "restaurando.db";

/// La carpeta de backups dentro de la carpeta de datos.
pub fn carpeta_backups(carpeta_datos: &Path) -> PathBuf {
    carpeta_datos.join("backups")
}

/* ---------- Hacer ---------- */

/// Copia la base a `ruta` con la API de backup de SQLite, que es segura aunque esté abierta.
/// Primero escribe un `.tmp`: si algo falla por la mitad, no queda un backup incompleto.
fn copiar(conn: &Connection, ruta: &Path) -> Resultado<()> {
    if let Some(carpeta) = ruta.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    let tmp = ruta.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let hecho = conn
        .backup(
            rusqlite::MAIN_DB,
            &tmp,
            None::<fn(rusqlite::backup::Progress)>,
        )
        .map_err(Error::from)
        .and_then(|_| Ok(std::fs::rename(&tmp, ruta)?));
    if hecho.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    hecho
}

fn sello() -> String {
    chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string()
}

/// Copia la base a `carpeta/previo-AAAA-MM-DD-hhmmss-motivo.db` y deja solo los últimos
/// `PREVIOS_A_CONSERVAR`.
pub fn backup_previo(conn: &Connection, carpeta: &Path, motivo: &str) -> Resultado<PathBuf> {
    let ruta = carpeta.join(format!("{PREFIJO_PREVIO}{}-{motivo}.db", sello()));
    copiar(conn, &ruta)?;
    limpiar_previos(carpeta);
    Ok(ruta)
}

/// "Hacer copia de seguridad ahora".
pub fn backup_manual(base: &Base) -> Resultado<PathBuf> {
    let carpeta = base
        .carpeta()
        .ok_or_else(|| Error::Formato("Esta base no tiene una carpeta de datos.".into()))?;
    let ruta = carpeta_backups(carpeta).join(format!("{PREFIJO_MANUAL}{}.db", sello()));
    copiar(base.conexion(), &ruta)?;
    Ok(ruta)
}

/// El backup del día, si todavía no está. Devuelve la ruta solo si lo hizo ahora.
fn backup_diario(base: &Base, hoy: NaiveDate) -> Resultado<Option<PathBuf>> {
    let Some(carpeta) = base.carpeta() else {
        return Ok(None); // en memoria (tests)
    };
    let ruta = carpeta_backups(carpeta).join(format!("{PREFIJO_DIARIO}{hoy}.db"));
    if ruta.exists() {
        return Ok(None);
    }
    copiar(base.conexion(), &ruta)?;
    Ok(Some(ruta))
}

/// Hace un cambio en los datos, con el backup del día antes si es el primero (F5-1).
///
/// - Si el backup falla, el cambio se guarda igual y la falla queda anotada en la base para que la
///   app avise (F5-2). El próximo cambio lo vuelve a intentar.
/// - Si el que falla es el cambio, el backup recién hecho se borra: un día sin cambios no deja uno.
pub(crate) fn con_backup_diario<T>(
    base: &mut Base,
    hoy: NaiveDate,
    cambio: impl FnOnce(&mut Base) -> Resultado<T>,
) -> Resultado<T> {
    let backup = backup_diario(base, hoy);
    let hecho = cambio(base);
    match (backup, &hecho) {
        (Ok(Some(ruta)), Ok(_)) => {
            base.falla_backup = None;
            if let Some(carpeta) = ruta.parent() {
                limpiar_diarios(carpeta, hoy);
            }
        }
        (Ok(Some(ruta)), Err(_)) => {
            let _ = std::fs::remove_file(ruta);
        }
        (Ok(None), _) => base.falla_backup = None,
        (Err(e), Ok(_)) => base.falla_backup = Some(e.to_string()),
        (Err(_), Err(_)) => {}
    }
    hecho
}

/* ---------- Limpiar ---------- */

/// Los backups de la carpeta con ese prefijo, del más viejo al más nuevo: los nombres empiezan con
/// la fecha, así que ordenarlos por nombre es ordenarlos por antigüedad.
fn con_prefijo(carpeta: &Path, prefijo: &str) -> Vec<PathBuf> {
    let Ok(archivos) = std::fs::read_dir(carpeta) else {
        return Vec::new(); // todavía no hay carpeta
    };
    let mut v: Vec<PathBuf> = archivos
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| nombre(p).starts_with(prefijo) && nombre(p).ends_with(".db"))
        .collect();
    v.sort();
    v
}

fn nombre(ruta: &Path) -> &str {
    ruta.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

/// Borra los previos que sobran. Si uno no se puede borrar (por ejemplo, está abierto en otro
/// programa) no pasa nada: el backup nuevo ya está hecho, y se borra la próxima vez.
fn limpiar_previos(carpeta: &Path) {
    let previos = con_prefijo(carpeta, PREFIJO_PREVIO);
    let sobran = previos.len().saturating_sub(PREVIOS_A_CONSERVAR);
    for viejo in &previos[..sobran] {
        let _ = std::fs::remove_file(viejo);
    }
}

fn fecha_diario(ruta: &Path) -> Option<NaiveDate> {
    let dia = nombre(ruta)
        .strip_prefix(PREFIJO_DIARIO)?
        .strip_suffix(".db")?;
    NaiveDate::parse_from_str(dia, "%Y-%m-%d").ok()
}

/// Deja los últimos `DIARIOS_A_CONSERVAR` y, de los más viejos, el último de cada mes durante
/// `MESES_A_CONSERVAR` meses.
fn limpiar_diarios(carpeta: &Path, hoy: NaiveDate) {
    let mes = |f: NaiveDate| f.year() * 12 + f.month() as i32;
    let diarios: Vec<(PathBuf, NaiveDate)> = con_prefijo(carpeta, PREFIJO_DIARIO)
        .into_iter()
        .rev() // del más nuevo al más viejo
        .filter_map(|p| fecha_diario(&p).map(|f| (p, f)))
        .collect();
    let mut meses = HashSet::new();
    for (ruta, f) in diarios.iter().skip(DIARIOS_A_CONSERVAR) {
        let queda = mes(hoy) - mes(*f) <= MESES_A_CONSERVAR && meses.insert(mes(*f));
        if !queda {
            let _ = std::fs::remove_file(ruta);
        }
    }
}

/* ---------- Listar ---------- */

/// De qué tipo es un backup de la lista.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TipoBackup {
    Diario,
    /// Un diario viejo que quedó como el de su mes.
    Mensual,
    /// Con el motivo: "importar-gastos", "restaurar"...
    Previo(String),
    Manual,
}

/// Un backup de la carpeta.
#[derive(Clone, Debug)]
pub struct Backup {
    pub ruta: PathBuf,
    pub tipo: TipoBackup,
    pub fecha: NaiveDate,
    /// Con hora, salvo los diarios (que son uno por día).
    pub hora: Option<NaiveDateTime>,
    pub bytes: u64,
    /// Cuántos movimientos de Gastos y operaciones de Inversiones tiene. None si no se puede leer.
    pub registros: Option<(i64, i64)>,
}

/// Los backups de la carpeta de datos, del más nuevo al más viejo.
pub fn listar(carpeta_datos: &Path) -> Vec<Backup> {
    let carpeta = carpeta_backups(carpeta_datos);
    let mut v = Vec::new();
    let diarios = con_prefijo(&carpeta, PREFIJO_DIARIO);
    for (i, ruta) in diarios.into_iter().rev().enumerate() {
        if let Some(fecha) = fecha_diario(&ruta) {
            let tipo = if i < DIARIOS_A_CONSERVAR {
                TipoBackup::Diario
            } else {
                TipoBackup::Mensual
            };
            v.push(armar(ruta, tipo, fecha, None));
        }
    }
    for prefijo in [PREFIJO_PREVIO, PREFIJO_MANUAL] {
        for ruta in con_prefijo(&carpeta, prefijo) {
            // "2026-12-22-155750" y, en los previos, "-importar-gastos".
            let resto = nombre(&ruta)[prefijo.len()..].trim_end_matches(".db");
            let Some((sello, motivo)) = resto.split_at_checked(17) else {
                continue;
            };
            let Ok(hora) = NaiveDateTime::parse_from_str(sello, "%Y-%m-%d-%H%M%S") else {
                continue;
            };
            let tipo = if prefijo == PREFIJO_PREVIO {
                TipoBackup::Previo(motivo.trim_start_matches('-').to_string())
            } else {
                TipoBackup::Manual
            };
            v.push(armar(ruta, tipo, hora.date(), Some(hora)));
        }
    }
    // Un diario es de antes del primer cambio del día: va después de los que tienen hora.
    v.sort_by_key(|b| std::cmp::Reverse((b.fecha, b.hora)));
    v
}

fn armar(ruta: PathBuf, tipo: TipoBackup, fecha: NaiveDate, hora: Option<NaiveDateTime>) -> Backup {
    Backup {
        bytes: std::fs::metadata(&ruta).map_or(0, |m| m.len()),
        registros: contar(&ruta).ok(),
        ruta,
        tipo,
        fecha,
        hora,
    }
}

fn abrir_solo_lectura(ruta: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(
        ruta,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
}

fn contar(ruta: &Path) -> rusqlite::Result<(i64, i64)> {
    abrir_solo_lectura(ruta)?.query_row(
        "SELECT (SELECT COUNT(*) FROM movimiento),
                (SELECT COUNT(*) FROM cedear_op) + (SELECT COUNT(*) FROM cripto_op)",
        [],
        |f| Ok((f.get(0)?, f.get(1)?)),
    )
}

/* ---------- Restaurar ---------- */

/// Reemplaza todos los datos por los de `archivo` (F5-3) y devuelve el backup previo.
///
/// Antes de tocar nada, el archivo se copia, se revisa y se lleva al esquema actual: si no sirve,
/// los datos quedan como estaban. Si el backup previo falla, tampoco se restaura.
pub fn restaurar(base: &mut Base, archivo: &Path) -> Resultado<PathBuf> {
    let carpeta = base
        .carpeta()
        .ok_or_else(|| Error::Formato("Esta base no tiene una carpeta de datos.".into()))?
        .to_path_buf();
    let mut preferencias = Vec::new();
    for clave in PREFERENCIAS {
        preferencias.push((*clave, base.config(clave)?));
    }
    // La copia se hace antes que el backup previo: al limpiar los previos viejos se puede borrar
    // justo el que se está restaurando.
    let preparada = preparar(&carpeta, archivo, &preferencias)?;
    let hecho = backup_previo(base.conexion(), &carpeta_backups(&carpeta), "restaurar").and_then(
        |previo| {
            base.conexion_mut().restore(
                rusqlite::MAIN_DB,
                &preparada,
                None::<fn(rusqlite::backup::Progress)>,
            )?;
            Ok(previo)
        },
    );
    let _ = std::fs::remove_file(&preparada);
    hecho
}

/// Restaura cuando la base está dañada y no se puede abrir. La dañada no se borra: queda al lado
/// como `gestion-danada-AAAA-MM-DD-hhmmss.db`.
pub fn recuperar(carpeta: &Path, archivo: &Path) -> Resultado<Base> {
    let preparada = preparar(carpeta, archivo, &[])?;
    let actual = carpeta.join(ARCHIVO);
    let danada = carpeta.join(format!("gestion-danada-{}.db", sello()));
    if actual.exists() {
        std::fs::rename(&actual, &danada)?;
    }
    // El diario de SQLite de la base dañada no puede quedar: se aplicaría sobre la restaurada.
    let journal = |p: &Path| PathBuf::from(format!("{}-journal", p.display()));
    if journal(&actual).exists() {
        std::fs::rename(journal(&actual), journal(&danada))?;
    }
    std::fs::rename(&preparada, &actual)?;
    Base::abrir(carpeta)
}

/// Copia `archivo` a la carpeta de datos, revisa que sea una base sana de esta app y la deja lista
/// para usar. `archivo` no se modifica.
fn preparar(
    carpeta: &Path,
    archivo: &Path,
    preferencias: &[(&str, Option<String>)],
) -> Resultado<PathBuf> {
    let ruta = carpeta.join(PREPARADA);
    let _ = std::fs::remove_file(&ruta);
    let hecho = revisar(archivo, &ruta, preferencias);
    if hecho.is_err() {
        let _ = std::fs::remove_file(&ruta);
    }
    hecho.map(|_| ruta)
}

fn revisar(archivo: &Path, copia: &Path, preferencias: &[(&str, Option<String>)]) -> Resultado<()> {
    let no_sirve = |_| {
        Error::Formato("El archivo no es una copia de seguridad de esta app, o está dañado.".into())
    };
    let original = abrir_solo_lectura(archivo).map_err(no_sirve)?;
    contar(archivo).map_err(no_sirve)?;
    if !crate::db::esta_sana(&original) {
        return Err(Error::Formato("La copia de seguridad está dañada.".into()));
    }
    copiar(&original, copia)?;

    let mut conn = Connection::open(copia)?;
    // Un backup de una versión anterior se lleva al esquema de hoy; uno más nuevo da error.
    migraciones::aplicar(&mut conn, |_| Ok(()))?;
    for (clave, valor) in preferencias {
        match valor {
            Some(v) => crate::db::guardar_config(&conn, clave, v)?,
            None => {
                conn.execute("DELETE FROM config WHERE clave = ?1", params![clave])?;
            }
        }
    }
    let base = Base::de_conexion(conn)?;
    // Que además se pueda leer todo: si un dato no se entiende, es mejor saberlo antes.
    Movimientos::cargar(&base, fechas::hoy())?;
    Cartera::cargar(&base)?;
    Ok(())
}

/* ---------- Borrar todo (al desinstalar) ---------- */

/// Borra los datos y los backups. Solo los archivos de la app: si en la carpeta hay otra cosa (por
/// ejemplo, algo que exportaste ahí), queda, y la carpeta también.
pub fn borrar_datos(carpeta: &Path) -> std::io::Result<()> {
    let es_de_la_app = |n: &str| {
        [ARCHIVO, "cache.db", PREPARADA]
            .iter()
            .any(|a| n == *a || n.strip_prefix(a).is_some_and(|r| r.starts_with('-')))
            || n.starts_with("gestion-danada-")
    };
    let es_backup = |n: &str| {
        [PREFIJO_DIARIO, PREFIJO_PREVIO, PREFIJO_MANUAL]
            .iter()
            .any(|p| n.starts_with(p))
            && (n.ends_with(".db") || n.ends_with(".tmp"))
    };
    borrar_archivos(&carpeta_backups(carpeta), es_backup)?;
    borrar_archivos(carpeta, es_de_la_app)
}

/// Borra los archivos que cumplen y, si quedó vacía, la carpeta.
fn borrar_archivos(carpeta: &Path, cual: impl Fn(&str) -> bool) -> std::io::Result<()> {
    if !carpeta.is_dir() {
        return Ok(());
    }
    for archivo in std::fs::read_dir(carpeta)? {
        let ruta = archivo?.path();
        if ruta.is_file() && cual(nombre(&ruta)) {
            std::fs::remove_file(ruta)?;
        }
    }
    if std::fs::read_dir(carpeta)?.next().is_none() {
        std::fs::remove_dir(carpeta)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gastos::{Cambio, Historial, Kind, ModoMes};
    use crate::importar::{Preparado, preparar_gastos};

    fn carpeta(nombre: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("gestion-test-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        c
    }

    fn dia(a: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, d).unwrap()
    }

    fn nombres(carpeta: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(carpeta)
            .map(|d| {
                d.map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    fn con_ingreso(base: &mut Base, id: &str) {
        preparar_gastos(
            &format!(
                r#"{{"autoFrom":"2026-01-15","egresos":[],"ingresos":[
                    {{"id":"{id}","date":"2026-01-01","type":"sueldo","desc":"{id}","amount":1000}}]}}"#
            ),
            fechas::hoy(),
        )
        .unwrap()
        .guardar(base)
        .unwrap();
    }

    fn ids(base: &Base) -> Vec<String> {
        Movimientos::cargar(base, fechas::hoy())
            .unwrap()
            .todos(Kind::Ingreso)
            .iter()
            .map(|m| m.id.clone())
            .collect()
    }

    #[test]
    fn deja_solo_los_ultimos_cinco_previos() {
        let c = carpeta("previos");
        std::fs::create_dir_all(&c).unwrap();
        for i in 0..7 {
            std::fs::write(c.join(format!("previo-2026-01-0{i}-000000-x.db")), "").unwrap();
        }
        std::fs::write(c.join("diario-2026-01-01.db"), "").unwrap();
        std::fs::write(c.join("manual-2020-01-01-000000.db"), "").unwrap();

        limpiar_previos(&c);

        let quedan = nombres(&c);
        assert_eq!(quedan.len(), 7, "5 previos + el diario y el manual");
        assert_eq!(quedan[2], "previo-2026-01-02-000000-x.db");
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn siete_diarios_y_uno_por_mes() {
        let c = carpeta("diarios");
        std::fs::create_dir_all(&c).unwrap();
        let hoy = dia(2026, 12, 25);
        // Uno por día durante más de un año.
        for i in 0..430 {
            let f = fechas::dias(hoy, -i);
            std::fs::write(c.join(format!("diario-{f}.db")), "").unwrap();
        }
        limpiar_diarios(&c, hoy);
        let quedan = nombres(&c);
        // 19 al 25 de diciembre, el 18 (el de diciembre) y el último de cada uno de los 12 anteriores.
        assert_eq!(quedan.len(), 7 + 1 + 12, "{quedan:?}");
        assert_eq!(quedan[0], "diario-2025-12-31.db");
        assert_eq!(quedan[11], "diario-2026-11-30.db");
        assert_eq!(quedan[12], "diario-2026-12-18.db");
        assert_eq!(quedan[13], "diario-2026-12-19.db");
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn el_diario_es_de_antes_del_primer_cambio() {
        let c = carpeta("primer-cambio");
        let mut base = Base::abrir(&c).unwrap();
        let hoy = dia(2026, 12, 25);
        let backups = carpeta_backups(&c);

        base.guardar_config("ocultarMontos", "1").unwrap();
        assert!(!backups.exists(), "una preferencia no es un cambio (F5-1)");

        // Un cambio que falla no deja backup.
        let r: Resultado<()> =
            con_backup_diario(&mut base, hoy, |_| Err(Error::Formato("no".into())));
        assert!(r.is_err());
        assert!(nombres(&backups).is_empty());

        for valor in ["primero", "segundo"] {
            con_backup_diario(&mut base, hoy, |b| b.guardar_config("x", valor)).unwrap();
        }
        assert_eq!(nombres(&backups), ["diario-2026-12-25.db"]);
        let copia =
            Base::de_conexion(Connection::open(backups.join("diario-2026-12-25.db")).unwrap())
                .unwrap();
        assert_eq!(copia.config("x").unwrap(), None, "de antes del primero");
        assert_eq!(base.config("x").unwrap().as_deref(), Some("segundo"));
        drop((copia, base));
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn borrar_y_deshacer_pasan_por_el_backup() {
        let c = carpeta("historial");
        let mut base = Base::abrir(&c).unwrap();
        con_ingreso(&mut base, "a");
        let backups = carpeta_backups(&c);
        let diario = backups.join(format!("diario-{}.db", fechas::hoy()));
        assert!(!diario.exists());
        let fila = crate::gastos::Fila::leer(&base, "a").unwrap().unwrap();
        let mut h = Historial::default();
        h.hacer(&mut base, Cambio::Baja(fila)).unwrap();
        assert_eq!(contar(&diario).unwrap(), (1, 0));
        std::fs::remove_file(&diario).unwrap();
        h.deshacer(&mut base).unwrap();
        assert_eq!(contar(&diario).unwrap(), (0, 0));
        drop(base);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn si_el_backup_falla_guarda_igual_y_avisa() {
        let c = carpeta("falla");
        let mut base = Base::abrir(&c).unwrap();
        // Un archivo con el nombre de la carpeta: no se puede crear.
        std::fs::write(carpeta_backups(&c), "").unwrap();
        let hoy = dia(2026, 12, 25);
        con_backup_diario(&mut base, hoy, |b| b.guardar_config("x", "1")).unwrap();
        assert_eq!(base.config("x").unwrap().as_deref(), Some("1"));
        assert!(base.falla_backup().is_some());

        // El próximo cambio lo intenta de nuevo.
        std::fs::remove_file(carpeta_backups(&c)).unwrap();
        con_backup_diario(&mut base, hoy, |b| b.guardar_config("x", "2")).unwrap();
        assert!(base.falla_backup().is_none());
        assert_eq!(nombres(&carpeta_backups(&c)).len(), 1);
        drop(base);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn restaurar_vuelve_los_datos_y_deja_las_preferencias() {
        let c = carpeta("restaurar");
        let mut base = Base::abrir(&c).unwrap();
        con_ingreso(&mut base, "viejo");
        base.guardar_config("ocultarMontos", "0").unwrap();
        let backup = backup_manual(&base).unwrap();
        con_ingreso(&mut base, "nuevo");
        base.guardar_config("ocultarMontos", "1").unwrap();
        base.guardar_config("dibujo", "placa").unwrap();
        ModoMes::Calendario.guardar(&base).unwrap();

        let previo = restaurar(&mut base, &backup).unwrap();

        assert_eq!(ids(&base), ["viejo"]);
        assert_eq!(base.config("ocultarMontos").unwrap().as_deref(), Some("1"));
        assert_eq!(base.config("dibujo").unwrap().as_deref(), Some("placa"));
        assert_eq!(ModoMes::leer(&base).unwrap(), ModoMes::Calendario);
        assert!(!c.join(PREPARADA).exists());

        // Y se puede volver a como estaba, y seguir usando la base al reabrirla.
        restaurar(&mut base, &previo).unwrap();
        assert_eq!(ids(&base), ["nuevo"]);
        drop(base);
        assert_eq!(ids(&Base::abrir(&c).unwrap()), ["nuevo"]);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn restaurar_el_previo_mas_viejo_aunque_la_limpieza_lo_borre() {
        let c = carpeta("mas-viejo");
        let mut base = Base::abrir(&c).unwrap();
        con_ingreso(&mut base, "viejo");
        let manual = backup_manual(&base).unwrap();
        let backups = carpeta_backups(&c);
        for i in 1..=PREVIOS_A_CONSERVAR {
            std::fs::copy(
                &manual,
                backups.join(format!("previo-2020-01-0{i}-000000-x.db")),
            )
            .unwrap();
        }
        con_ingreso_sin_backup(&mut base);
        let elegido = backups.join("previo-2020-01-01-000000-x.db");
        restaurar(&mut base, &elegido).unwrap();
        assert!(!elegido.exists());
        assert_eq!(ids(&base), ["viejo"]);
        drop(base);
        std::fs::remove_dir_all(&c).unwrap();
    }

    fn con_ingreso_sin_backup(base: &mut Base) {
        base.conexion()
            .execute("UPDATE movimiento SET id = 'nuevo'", [])
            .unwrap();
    }

    #[test]
    fn un_archivo_que_no_sirve_no_toca_nada() {
        let c = carpeta("no-sirve");
        let mut base = Base::abrir(&c).unwrap();
        con_ingreso(&mut base, "a");
        let texto = c.join("texto.db");
        std::fs::write(
            &texto,
            "esto no es una base de datos, es un texto cualquiera",
        )
        .unwrap();
        let otra = c.join("otra.db");
        Connection::open(&otra)
            .unwrap()
            .execute_batch("CREATE TABLE t (x)")
            .unwrap();
        let nueva = backup_manual(&base).unwrap();
        Connection::open(&nueva)
            .unwrap()
            .pragma_update(None, "user_version", crate::db::VERSION_ESQUEMA + 1)
            .unwrap();
        for malo in [&texto, &otra, &c.join("no-existe.db")] {
            assert!(restaurar(&mut base, malo).is_err());
        }
        assert!(matches!(
            restaurar(&mut base, &nueva),
            Err(Error::BaseMasNueva { .. })
        ));
        assert_eq!(ids(&base), ["a"]);
        assert!(!c.join(PREPARADA).exists());
        assert!(!c.join("no-existe.db").exists());
        assert!(
            con_prefijo(&carpeta_backups(&c), PREFIJO_PREVIO).is_empty(),
            "ni siquiera hizo el previo"
        );
        drop(base);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn recupera_una_base_danada() {
        let c = carpeta("danada");
        let mut base = Base::abrir(&c).unwrap();
        con_ingreso(&mut base, "a");
        let backup = backup_manual(&base).unwrap();
        drop(base);
        // Se pisan los datos pero no el principio del archivo: abre, pero no está sana.
        let ruta = c.join(ARCHIVO);
        let mut bytes = std::fs::read(&ruta).unwrap();
        bytes[4096..].fill(0x5A);
        std::fs::write(&ruta, bytes).unwrap();
        let error = Base::abrir(&c).err().expect("dañada");
        assert!(error.es_base_danada(), "{error}");
        std::fs::write(&ruta, "basura ".repeat(500)).unwrap();
        let error = Base::abrir(&c).err().expect("dañada");
        assert!(error.es_base_danada(), "{error}");

        let base = recuperar(&c, &backup).unwrap();
        assert_eq!(ids(&base), ["a"]);
        assert!(nombres(&c).iter().any(|n| n.starts_with("gestion-danada-")));
        drop(base);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn borrar_todo_deja_lo_que_no_es_de_la_app() {
        let c = carpeta("borrar");
        let base = Base::abrir(&c).unwrap();
        backup_manual(&base).unwrap();
        drop(base);
        for n in ["cache.db", "gestion.db-journal", "gestion-danada-x.db"] {
            std::fs::write(c.join(n), "").unwrap();
        }
        std::fs::write(c.join("gastos.json"), "exportado").unwrap();
        borrar_datos(&c).unwrap();
        assert_eq!(nombres(&c), ["gastos.json"]);

        std::fs::remove_file(c.join("gastos.json")).unwrap();
        drop(Base::abrir(&c).unwrap());
        borrar_datos(&c).unwrap();
        assert!(!c.exists());
        borrar_datos(&c).unwrap();
    }

    #[test]
    fn la_lista_va_del_mas_nuevo_al_mas_viejo() {
        let c = carpeta("listar");
        let mut base = Base::abrir(&c).unwrap();
        assert!(listar(&c).is_empty());
        con_ingreso(&mut base, "a");
        let manual = backup_manual(&base).unwrap();
        let b = carpeta_backups(&c);
        for n in [
            "previo-2026-01-05-101500-importar-gastos.db",
            "diario-2026-01-05.db",
            "diario-2026-01-04.db",
        ] {
            std::fs::copy(&manual, b.join(n)).unwrap();
        }
        std::fs::write(b.join("diario-2026-01-03.db"), "roto").unwrap();
        std::fs::write(b.join("previo-cualquiera.db"), "").unwrap();
        std::fs::write(b.join("notas.txt"), "").unwrap();

        let v = listar(&c);
        let tipos: Vec<_> = v.iter().map(|x| x.tipo.clone()).collect();
        assert_eq!(
            tipos,
            [
                TipoBackup::Manual,
                TipoBackup::Previo("importar-gastos".into()),
                TipoBackup::Diario,
                TipoBackup::Diario,
                TipoBackup::Diario
            ]
        );
        assert_eq!(v[0].registros, Some((1, 0)));
        assert!(v[0].bytes > 0);
        assert_eq!(v[4].registros, None);
        drop(base);
        std::fs::remove_dir_all(&c).unwrap();
    }
}
