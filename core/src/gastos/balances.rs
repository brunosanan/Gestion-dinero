//! Balances del módulo Gastos, como `balances()` de `web-legacy/js/model/gastos.js`:
//! - Balance líquido = ingresos líquidos (sueldo, ganancias, otros, rescates) − egresos líquidos (gasto, inversión).
//! - Reservado para impuestos = ingresos de impuesto − impuestos pagados.
//! - Balance total = todos los ingresos − todos los egresos.
//!
//! Además de los movimientos cargados, cuentan las compras (egreso Inversión) y ventas (ingreso Rescate)
//! de Inversiones con fecha desde `autoFrom`. Los pendientes (fecha futura) cuentan como ya gastados.

use rusqlite::params;

use super::{Kind, Pozo, tipo_de};
use crate::db::Base;
use crate::dinero::Pesos;
use crate::error::Resultado;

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
    fn sumar(&mut self, kind: Kind, tipo: &str, monto: Pesos) {
        let Some(t) = tipo_de(kind, tipo) else {
            return;
        };
        self.cantidad += 1;
        let pozo = match t.pozo {
            Pozo::Liquido => &mut self.liquido,
            Pozo::Reservado => &mut self.reservado,
        };
        match kind {
            Kind::Ingreso => {
                self.ingresos = self.ingresos + monto;
                *pozo = *pozo + monto;
            }
            Kind::Egreso => {
                self.egresos = self.egresos + monto;
                *pozo = *pozo - monto;
            }
        }
        if let Some(fila) = self
            .por_tipo
            .iter_mut()
            .find(|f| f.kind == kind && f.tipo == t.k)
        {
            fila.total = fila.total + monto;
            fila.cantidad += 1;
        }
    }
}

/// Calcula los balances con lo que hay en la base.
pub fn balances(base: &Base) -> Resultado<Balances> {
    let conn = base.conexion();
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

    let mut stmt = conn.prepare("SELECT kind, type, monto_cent FROM movimiento")?;
    let filas = stmt.query_map([], |f| {
        Ok((
            f.get::<_, String>(0)?,
            f.get::<_, String>(1)?,
            f.get::<_, i64>(2)?,
        ))
    })?;
    for fila in filas {
        let (kind, tipo, cent) = fila?;
        if let Some(kind) = Kind::desde_clave(&kind) {
            b.sumar(kind, &tipo, Pesos::desde_centavos(cent));
        }
    }

    // Operaciones de Inversiones desde autoFrom (si no hay, desde hoy, como en la web).
    let desde = base
        .config("autoFrom")?
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
    let mut stmt = conn.prepare(
        "SELECT type, qty, precio_ars_cent FROM cedear_op WHERE date >= ?1 ORDER BY orden",
    )?;
    let ops = stmt.query_map(params![desde], |f| {
        Ok((
            f.get::<_, String>(0)?,
            f.get::<_, f64>(1)?,
            f.get::<_, i64>(2)?,
        ))
    })?;
    for op in ops {
        let (tipo, qty, precio_cent) = op?;
        // Igual que la web: Math.round(qty * priceArs * 100) / 100.
        let precio_ars = precio_cent as f64 / 100.0;
        let monto = Pesos::desde_centavos((qty * precio_ars * 100.0).round() as i64);
        sumar_operacion(&mut b, &tipo, monto);
    }
    let mut stmt =
        conn.prepare("SELECT type, ars_cent FROM cripto_op WHERE date >= ?1 ORDER BY orden")?;
    let ops = stmt.query_map(params![desde], |f| {
        Ok((f.get::<_, String>(0)?, f.get::<_, i64>(1)?))
    })?;
    for op in ops {
        let (tipo, ars_cent) = op?;
        sumar_operacion(&mut b, &tipo, Pesos::desde_centavos(ars_cent));
    }

    b.total = b.ingresos - b.egresos;
    Ok(b)
}

/// Una compra es un egreso de tipo Inversión; una venta, un ingreso de tipo Rescate.
fn sumar_operacion(b: &mut Balances, tipo_op: &str, monto: Pesos) {
    b.desde_inversiones += 1;
    if tipo_op == "buy" {
        b.sumar(Kind::Egreso, "inversion", monto);
    } else {
        b.sumar(Kind::Ingreso, "rescate", monto);
    }
}
