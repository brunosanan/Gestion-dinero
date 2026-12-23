//! Sugerencias de split: saltos de precio que parecen un cambio de ratio y que todavía no
//! registraste ni descartaste (`suggestions()` de `web-legacy/js/views/splits.js`).

use super::calculo::detectar_splits;
use super::cartera::Cartera;
use super::precios::Mercado;
use crate::fechas::{NaiveDate, entre};

#[derive(Debug, Clone, PartialEq)]
pub struct Sugerencia {
    pub ticker: String,
    pub fecha: NaiveDate,
    /// Por cuánto se multiplicaría la cantidad.
    pub factor: f64,
    /// Cuánto cambió el precio en dólares de un día al otro.
    pub ratio: f64,
}

/// Un split registrado a 3 días o menos de un salto lo explica.
const DIAS_CERCA: i64 = 3;

pub fn sugerencias(c: &Cartera, m: &Mercado) -> Vec<Sugerencia> {
    let Some(ccl) = m.serie_ccl() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for t in c.tickers() {
        let Some(h) = m.cache.hist.get(t) else {
            continue;
        };
        let Some(desde) = c.primera_de(t) else {
            continue;
        };
        for s in detectar_splits(&h.s, ccl, desde) {
            let registrado = c
                .splits
                .iter()
                .any(|x| x.ticker == t && entre(x.fecha, s.fecha).abs() <= DIAS_CERCA);
            let descartado = c.descartes.iter().any(|(dt, dd)| dt == t && *dd == s.fecha);
            if !registrado && !descartado {
                out.push(Sugerencia {
                    ticker: t.to_string(),
                    fecha: s.fecha,
                    factor: s.factor,
                    ratio: s.ratio,
                });
            }
        }
    }
    out
}
