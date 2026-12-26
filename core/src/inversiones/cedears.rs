//! CEDEARs: posiciones abiertas valuadas a precios de hoy, en dólares CCL, y su TIR
//! (`web-legacy/js/model/cedears.js` y `model/returns.js`).

use super::calculo::{Flujo, Posicion, Posiciones, posiciones, tir};
use super::cartera::Cartera;
use super::precios::{Cotizacion, Mercado};
use crate::fechas::{NaiveDate, entre};

/// Una posición con su valor de hoy (si hay precio y CCL de hoy).
#[derive(Debug, Clone, PartialEq)]
pub struct FilaCedear {
    pub pos: Posicion,
    pub px: Option<Cotizacion>,
    pub valor_usd: Option<f64>,
    pub valor_ars: Option<f64>,
    /// Resultado en dólares.
    pub resultado: Option<f64>,
    /// Resultado sobre el costo.
    pub pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResumenCedears {
    pub pos: Posiciones,
    pub ccl: Option<Cotizacion>,
    pub filas: Vec<FilaCedear>,
    /// Suma de las filas con precio.
    pub valor: f64,
    pub valor_ars: f64,
    /// Costo de todas las posiciones.
    pub costo_todo: f64,
    /// Costo de las que tienen precio.
    pub costo_con_precio: f64,
}

impl ResumenCedears {
    /// Las filas con precio (las únicas que suman al valor).
    pub fn con_precio(&self) -> impl Iterator<Item = &FilaCedear> {
        self.filas.iter().filter(|f| f.valor_usd.is_some())
    }
    /// ¿Todas las posiciones tienen precio?
    pub fn todas_con_precio(&self) -> bool {
        self.filas.iter().all(|f| f.valor_usd.is_some())
    }
}

/// Posiciones valuadas a hoy (`summary()`).
pub fn resumen(c: &Cartera, m: &Mercado) -> ResumenCedears {
    let pos = posiciones(&c.ops, &c.splits);
    let ccl = m.ccl_hoy();
    let filas: Vec<FilaCedear> = pos
        .abiertas
        .iter()
        .map(|p| {
            let px = m.precio_hoy(&p.ticker);
            let mut f = FilaCedear {
                pos: p.clone(),
                px: px.clone(),
                valor_usd: None,
                valor_ars: None,
                resultado: None,
                pct: None,
            };
            if let (Some(px), Some(ccl)) = (&px, &ccl) {
                let usd = p.qty * px.v / ccl.v;
                let res = usd - p.costo_usd;
                f.valor_usd = Some(usd);
                f.valor_ars = Some(p.qty * px.v);
                f.resultado = Some(res);
                f.pct = (p.costo_usd > 0.0).then_some(res / p.costo_usd);
            }
            f
        })
        .collect();
    let suma = |it: &mut dyn Iterator<Item = f64>| it.fold(0.0, |a, x| a + x);
    let valor = suma(&mut filas.iter().filter_map(|f| f.valor_usd));
    let valor_ars = suma(&mut filas.iter().filter_map(|f| f.valor_ars));
    let costo_todo = suma(&mut filas.iter().map(|f| f.pos.costo_usd));
    let costo_con_precio = suma(
        &mut filas
            .iter()
            .filter(|f| f.valor_usd.is_some())
            .map(|f| f.pos.costo_usd),
    );
    ResumenCedears {
        pos,
        ccl,
        filas,
        valor,
        valor_ars,
        costo_todo,
        costo_con_precio,
    }
}

/// Flujos de los CEDEARs (de un ticker, o de todos): compras negativas y ventas positivas, al CCL de
/// cada día (`cedearFlows()`).
pub fn flujos(c: &Cartera, ticker: Option<&str>) -> Vec<Flujo> {
    c.ops
        .iter()
        .filter(|o| ticker.is_none_or(|t| o.ticker == t))
        .map(|o| {
            let u = o.qty * o.precio_ars / o.ccl;
            Flujo {
                fecha: o.fecha,
                v: if o.compra { -u } else { u },
            }
        })
        .collect()
}

/// Rendimiento anual en dólares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tir {
    /// Menos de 3 meses desde la primera compra: no se anualiza (da números engañosos).
    Corta {
        dias: i64,
    },
    Anual {
        r: f64,
        desde: NaiveDate,
    },
}

/// Con menos de estos días no se anualiza.
pub const DIAS_MINIMOS_TIR: i64 = 90;

/// TIR con el valor de hoy como último flujo (`irrOf()`).
pub fn tir_de(flujos: &[Flujo], valor_hoy: f64, hoy: NaiveDate) -> Option<Tir> {
    // !(valueNow >= 0): también descarta NaN.
    if flujos.is_empty() || valor_hoy.is_nan() || valor_hoy < 0.0 {
        return None;
    }
    let desde = flujos.iter().map(|f| f.fecha).min()?;
    let dias = entre(desde, hoy);
    if dias < DIAS_MINIMOS_TIR {
        return Some(Tir::Corta { dias });
    }
    let mut todos = flujos.to_vec();
    todos.push(Flujo {
        fecha: hoy,
        v: valor_hoy,
    });
    tir(&todos).map(|r| Tir::Anual { r, desde })
}
