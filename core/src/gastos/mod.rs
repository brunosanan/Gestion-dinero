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
mod busqueda;
mod cambios;
mod este_mes;
mod formulario;
mod mejoras;
mod meses;
mod movimientos;
mod periodos;

pub use balances::{Balances, TotalPorTipo, balances};
pub use busqueda::{Busqueda, MARGEN_APROXIMADO, plegar};
pub use cambios::{Cambio, Fila, Historial, nuevo_id};
pub use este_mes::{DiaADia, EsteMes, PAGOS, PREVIOS, Pago, este_mes};
pub use formulario::{Borrador, LARGO_DESCRIPCION, Valido, pide_categoria, validar, vista_previa};
pub use mejoras::{Analisis, CatAnalisis, Consejo, Mejora, Mejoras, RECIENTES, VENTANA, analizar};
pub use meses::{CatDelMes, DetalleMes, FilaMes, Grafico, MESES_PROMEDIO, Resumen};
pub use movimientos::{Descripcion, Movimiento, Movimientos, Origen};
pub(crate) use periodos::CLAVE_MODO;
pub use periodos::{InfoMes, Inicio, MESES, Mes, ModoMes, Periodos};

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
    /// La ayuda que se muestra en el formulario al elegirlo.
    pub ayuda: &'static str,
}

const fn tipo(
    k: &'static str,
    label: &'static str,
    pozo: Pozo,
    abre_mes: bool,
    ayuda: &'static str,
) -> Tipo {
    Tipo {
        k,
        label,
        pozo,
        abre_mes,
        ayuda,
    }
}

pub const TIPOS_INGRESO: &[Tipo] = &[
    tipo(
        "sueldo",
        "Sueldo",
        Pozo::Liquido,
        true,
        "Solo el sueldo del mes. Cada cobro empieza un mes nuevo en el resumen: el Sueldo Octubre \
         cobrado el 3/11 abre noviembre. Suma al balance líquido.",
    ),
    tipo(
        "ganancia",
        "Ganancia de fondos",
        Pozo::Liquido,
        false,
        "La ganancia que dieron los fondos. Suma al balance líquido.",
    ),
    tipo(
        "otros",
        "Otros ingresos",
        Pozo::Liquido,
        false,
        "Aumentos, aguinaldo, regalos, cashback, préstamos... Suma al balance líquido, pero no \
         empieza un mes nuevo.",
    ),
    tipo(
        "rescate",
        "Rescate",
        Pozo::Liquido,
        false,
        "Dinero que sale de una inversión: suma al balance líquido. Las ventas cargadas en \
         Inversiones aparecen solas; usar este tipo para lo que no está ahí, como fondos comunes.",
    ),
    tipo(
        "impuesto",
        "Impuesto",
        Pozo::Reservado,
        false,
        "Dinero apartado para pagar impuestos: suma al balance reservado, no al líquido.",
    ),
];

pub const TIPOS_EGRESO: &[Tipo] = &[
    tipo(
        "gasto",
        "Gasto",
        Pozo::Liquido,
        false,
        "Resta del balance líquido y cuenta en los gastos del mes.",
    ),
    tipo(
        "inversion",
        "Inversión",
        Pozo::Liquido,
        false,
        "Dinero que va a una inversión: resta del balance líquido. Las compras cargadas en \
         Inversiones aparecen solas; usar este tipo para lo que no está ahí, como fondos comunes \
         o dólares.",
    ),
    tipo(
        "impuesto",
        "Impuesto",
        Pozo::Reservado,
        false,
        "Pago de impuestos (monotributo, IIBB...): resta del balance reservado.",
    ),
];

/// Una categoría de los gastos.
#[derive(Debug)]
pub struct Categoria {
    /// Clave que se guarda en la base: no cambiarla.
    pub k: &'static str,
    pub label: &'static str,
}

/// Las categorías de los gastos, en el orden de la web (y de la migración inicial).
pub const CATEGORIAS: &[Categoria] = &[
    Categoria {
        k: "supermercado",
        label: "Supermercado",
    },
    Categoria {
        k: "comida",
        label: "Comida y delivery",
    },
    Categoria {
        k: "ocio",
        label: "Ocio y salidas",
    },
    Categoria {
        k: "futbol",
        label: "Fútbol",
    },
    Categoria {
        k: "deporte",
        label: "Deporte y gimnasio",
    },
    Categoria {
        k: "auto",
        label: "Auto",
    },
    Categoria {
        k: "transporte",
        label: "Transporte",
    },
    Categoria {
        k: "casa",
        label: "Alquiler y casa",
    },
    Categoria {
        k: "tarjetas",
        label: "Tarjetas de crédito",
    },
    Categoria {
        k: "salud",
        label: "Salud y cuidado personal",
    },
    Categoria {
        k: "tecnologia",
        label: "Tecnología",
    },
    Categoria {
        k: "ropa",
        label: "Ropa",
    },
    Categoria {
        k: "regalos",
        label: "Regalos",
    },
    Categoria {
        k: "viajes",
        label: "Viajes",
    },
    Categoria {
        k: "deudas",
        label: "Deudas",
    },
    Categoria {
        k: "varios",
        label: "Varios y efectivo",
    },
];

/// La categoría con esa clave, o None si no existe.
pub fn categoria(k: &str) -> Option<&'static Categoria> {
    CATEGORIAS.iter().find(|c| c.k == k)
}

/// El nombre de una categoría para mostrar ("Sin categoría" si no tiene o no existe), como `catLabel()`.
pub fn etiqueta_categoria(k: &str) -> &'static str {
    categoria(k).map_or("Sin categoría", |c| c.label)
}

/// El tipo con esa clave, o None si no existe para ese kind.
pub fn tipo_de(kind: Kind, k: &str) -> Option<&'static Tipo> {
    kind.tipos().iter().find(|t| t.k == k)
}
