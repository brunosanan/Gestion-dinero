//! Balances del módulo Gastos, como `balances()` de `web-legacy/js/model/gastos.js`:
//! - Balance líquido = ingresos líquidos (sueldo, ganancias, otros, rescates) − egresos líquidos (gasto, inversión).
//! - Reservado para impuestos = ingresos de impuesto − impuestos pagados.
//! - Balance total = todos los ingresos − todos los egresos.
//!
//! Además de los movimientos cargados, cuentan las compras (egreso Inversión) y ventas (ingreso Rescate)
//! de Inversiones con fecha desde `autoFrom`. Los pendientes (fecha futura) cuentan como ya gastados.

use super::{Kind, Movimiento, Movimientos, Pozo};
use crate::dinero::Pesos;

/// Total y cantidad de un tipo de movimiento.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TotalPorTipo {
    pub kind: Kind,
    pub tipo: &'static str,
    pub label: &'static str,
    pub total: Pesos,
    pub cantidad: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Balances {
    pub liquido: Pesos,
    pub reservado: Pesos,
    pub total: Pesos,
    pub ingresos: Pesos,
    pub egresos: Pesos,
    /// Movimientos que entran en la cuenta, incluidos los que vienen de Inversiones.
    pub cantidad: usize,
    /// Cuántos de esos vienen de Inversiones.
    pub desde_inversiones: usize,
    /// En el orden de los tipos (primero ingresos, después egresos).
    pub por_tipo: Vec<TotalPorTipo>,
}

impl Balances {
    fn sumar(&mut self, m: &Movimiento) {
        let (kind, t, monto) = (m.kind, m.tipo, m.monto);
        self.cantidad += 1;
        if m.origen.is_some() {
            self.desde_inversiones += 1;
        }
        let pozo = match t.pozo {
            Pozo::Liquido => &mut self.liquido,
            Pozo::Reservado => &mut self.reservado,
        };
        match kind {
            Kind::Ingreso => {
                self.ingresos += monto;
                *pozo += monto;
            }
            Kind::Egreso => {
                self.egresos += monto;
                *pozo -= monto;
            }
        }
        if let Some(fila) = self
            .por_tipo
            .iter_mut()
            .find(|f| f.kind == kind && f.tipo == t.k)
        {
            fila.total += monto;
            fila.cantidad += 1;
        }
    }
}

/// Calcula los balances con todos los movimientos (los pendientes cuentan como ya gastados).
pub fn balances(movs: &Movimientos) -> Balances {
    let mut b = Balances {
        por_tipo: [Kind::Ingreso, Kind::Egreso]
            .into_iter()
            .flat_map(|kind| {
                kind.tipos().iter().map(move |t| TotalPorTipo {
                    kind,
                    tipo: t.k,
                    label: t.label,
                    total: Pesos::CERO,
                    cantidad: 0,
                })
            })
            .collect(),
        ..Balances::default()
    };
    for kind in [Kind::Ingreso, Kind::Egreso] {
        for m in movs.todos(kind) {
            b.sumar(m);
        }
    }
    b.total = b.ingresos - b.egresos;
    b
}
