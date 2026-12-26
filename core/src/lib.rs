//! Núcleo de Gestión de dinero: datos, cálculos, base y APIs de precios.
//!
//! Este crate no sabe que existe una ventana: la interfaz (`app/`) lo usa, y los tests
//! lo prueban solo. Ver `docs/PLAN.md` §2 y §9.

pub mod db;
pub mod dinero;
pub mod error;
pub mod exportar;
pub mod fechas;
pub mod gastos;
pub mod historial;
pub mod importar;
pub mod inversiones;
pub mod respaldo;

pub use error::{Error, Resultado};
