//! Módulo Gastos: tipos de movimiento, balances, meses de sueldo a sueldo, Mejoras y "Este mes".
//! Portado de `web-legacy/js/data/gastos.js`, `model/gastos.js`, `model/mejoras.js` y las cuentas
//! de `views/gastos.js`.
//!
//! Cómo se usa:
//! ```ignore
//! let movs = Movimientos::cargar(&base, hoy)?;      // una vez, y de nuevo después de cada cambio
//! let b = balances(&movs);
//! let resumen = Resumen::calcular(&movs, hoy);      // meses, detalle y gráfico
//! let mejoras = analizar(&resumen);
//! let este = este_mes(&resumen, &b, hoy);
//! ```
//! `hoy` se pasa siempre de afuera (la app usa la fecha del día; los tests, una fija).

mod balances;
mod este_mes;
mod mejoras;
mod meses;
mod movimientos;
mod periodos;

pub use balances::{Balances, TotalPorTipo, balances};
pub use este_mes::{DiaADia, EsteMes, PAGOS, PREVIOS, Pago, este_mes};
pub use mejoras::{Analisis, CatAnalisis, Consejo, Mejora, Mejoras, RECIENTES, VENTANA, analizar};
pub use meses::{CatDelMes, DetalleMes, FilaMes, Grafico, MESES_PROMEDIO, Resumen};
pub use movimientos::{Descripcion, Movimiento, Movimientos, Origen};
pub use periodos::{InfoMes, Inicio, Mes, Periodos};

/// Ingreso o egreso.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Ingreso,
    Egreso,
}

impl Kind {
    /// Cómo se guarda en la base.
    pub fn clave(self) -> &'static str {
        match self {
            Kind::Ingreso => "ingreso",
            Kind::Egreso => "egreso",
        }
    }

    pub fn desde_clave(k: &str) -> Option<Kind> {
        match k {
            "ingreso" => Some(Kind::Ingreso),
            "egreso" => Some(Kind::Egreso),
            _ => None,
        }
    }

    pub fn tipos(self) -> &'static [Tipo] {
        match self {
            Kind::Ingreso => TIPOS_INGRESO,
            Kind::Egreso => TIPOS_EGRESO,
        }
    }
}

/// A qué balance va cada tipo: la plata disponible o la apartada para impuestos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pozo {
    Liquido,
    Reservado,
}

/// Un tipo de movimiento (Sueldo, Gasto, Impuesto...).
#[derive(Debug)]
pub struct Tipo {
    /// Clave que se guarda en la base: no cambiarla.
    pub k: &'static str,
    pub label: &'static str,
    pub pozo: Pozo,
    /// Los cobros de este tipo empiezan un mes nuevo en el resumen (solo Sueldo).
    pub abre_mes: bool,
}

const fn tipo(k: &'static str, label: &'static str, pozo: Pozo, abre_mes: bool) -> Tipo {
    Tipo {
        k,
        label,
        pozo,
        abre_mes,
    }
}

pub const TIPOS_INGRESO: &[Tipo] = &[
    tipo("sueldo", "Sueldo", Pozo::Liquido, true),
    tipo("ganancia", "Ganancia de fondos", Pozo::Liquido, false),
    tipo("otros", "Otros ingresos", Pozo::Liquido, false),
    tipo("rescate", "Rescate", Pozo::Liquido, false),
    tipo("impuesto", "Impuesto", Pozo::Reservado, false),
];

pub const TIPOS_EGRESO: &[Tipo] = &[
    tipo("gasto", "Gasto", Pozo::Liquido, false),
    tipo("inversion", "Inversión", Pozo::Liquido, false),
    tipo("impuesto", "Impuesto", Pozo::Reservado, false),
];

/// El tipo con esa clave, o None si no existe para ese kind.
pub fn tipo_de(kind: Kind, k: &str) -> Option<&'static Tipo> {
    kind.tipos().iter().find(|t| t.k == k)
}
