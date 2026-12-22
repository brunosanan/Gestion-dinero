//! Importación de los JSON de la versión web: `gastos.json` y `cartera.json`, cada uno por separado.
//!
//! Va en dos pasos, para que la app pueda pedir confirmación entre medio:
//! 1. `preparar_gastos` / `preparar_cartera`: lee el archivo y valida cada fila **sin tocar la base**.
//!    Las filas que no pasan la validación (las mismas reglas que la web) quedan en `descartadas`.
//! 2. `Preparado::guardar`: hace un backup si ya había datos de ese módulo y **reemplaza** esos datos
//!    por los del archivo, en una sola transacción. El otro módulo no se toca.

mod cartera;
mod gastos;
mod valores;

use crate::db::Base;
use crate::error::Resultado;
use crate::respaldo;

pub use cartera::{CarteraPreparada, preparar_cartera};
pub use gastos::{GastosPreparados, preparar_gastos};

/// Qué parte de los datos se importa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modulo {
    Gastos,
    Inversiones,
}

impl Modulo {
    pub fn nombre(self) -> &'static str {
        match self {
            Modulo::Gastos => "Gastos",
            Modulo::Inversiones => "Inversiones",
        }
    }

    pub fn archivo(self) -> &'static str {
        match self {
            Modulo::Gastos => "gastos.json",
            Modulo::Inversiones => "cartera.json",
        }
    }

    fn motivo_backup(self) -> &'static str {
        match self {
            Modulo::Gastos => "importar-gastos",
            Modulo::Inversiones => "importar-inversiones",
        }
    }
}

/// Una fila del archivo que no se importó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descartada {
    /// La lista del JSON: "ingresos", "transactions", "targets"...
    pub lista: &'static str,
    /// Posición dentro de la lista, desde 1 (para las listas de pares clave-valor, la clave).
    pub posicion: String,
    /// Por qué no se importó.
    pub motivo: String,
    /// La fila tal como venía, recortada.
    pub contenido: String,
}

/// Cantidad de filas por lista, para mostrar.
pub type Conteo = Vec<(&'static str, usize)>;

/// Lo que pasó al importar.
#[derive(Clone, Debug)]
pub struct Informe {
    pub modulo: Modulo,
    pub importadas: Conteo,
    pub descartadas: Vec<Descartada>,
    /// Cosas que se importaron con algún arreglo (por ejemplo, una categoría desconocida).
    pub avisos: Vec<String>,
    /// El backup hecho antes de reemplazar, si había datos.
    pub backup: Option<std::path::PathBuf>,
}

impl Informe {
    pub fn exitosa(&self) -> bool {
        self.descartadas.is_empty() && self.avisos.is_empty()
    }
}

/// Un archivo leído y validado, listo para guardar.
pub trait Preparado {
    fn modulo(&self) -> Modulo;
    /// Cuántas filas se van a importar, por lista.
    fn a_importar(&self) -> Conteo;
    fn descartadas(&self) -> &[Descartada];
    fn avisos(&self) -> &[String];
    /// Borra los datos del módulo e inserta los del archivo (dentro de una transacción ya abierta).
    fn escribir(&self, tx: &rusqlite::Transaction) -> Resultado<()>;

    /// Guarda en la base: backup si ya había datos del módulo, y reemplazo en una sola transacción.
    fn guardar(&self, base: &mut Base) -> Resultado<Informe> {
        let modulo = self.modulo();
        let backup = match base.carpeta() {
            Some(carpeta) if datos_actuales(base, modulo)? > 0 => Some(respaldo::backup_previo(
                base.conexion(),
                &respaldo::carpeta_backups(carpeta),
                modulo.motivo_backup(),
            )?),
            _ => None,
        };
        let tx = base.conexion_mut().transaction()?;
        self.escribir(&tx)?;
        tx.commit()?;
        Ok(Informe {
            modulo,
            importadas: self.a_importar(),
            descartadas: self.descartadas().to_vec(),
            avisos: self.avisos().to_vec(),
            backup,
        })
    }
}

/// Cuántos registros tiene hoy la base en ese módulo (para avisar que se van a reemplazar).
pub fn datos_actuales(base: &Base, modulo: Modulo) -> Resultado<usize> {
    let sql = match modulo {
        Modulo::Gastos => "SELECT COUNT(*) FROM movimiento",
        Modulo::Inversiones => {
            "SELECT (SELECT COUNT(*) FROM cedear_op) + (SELECT COUNT(*) FROM cripto_op)
                  + (SELECT COUNT(*) FROM split) + (SELECT COUNT(*) FROM meta_aporte)
                  + (SELECT COUNT(*) FROM objetivo) + (SELECT COUNT(*) FROM compra_minima)"
        }
    };
    let n: i64 = base.conexion().query_row(sql, [], |f| f.get(0))?;
    Ok(n as usize)
}
