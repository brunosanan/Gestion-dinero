//! Aportes: solo compras, en dólares al CCL del día de cada una, agrupadas por mes
//! (`web-legacy/js/model/aportes.js`). Los meses son los mismos de Gastos (`Periodos`): lo que se
//! compra el día del cobro ya cuenta para el mes nuevo. La web usaba siempre los del calendario.

use super::cartera::{Cartera, IBIT, Meta, RefCripto};
use super::precios::Mercado;
use crate::fechas::NaiveDate;
use crate::gastos::{Mes, Periodos};

/// Meta mensual vigente en un mes `AAAA-MM`: la última cargada desde ese mes o antes (`goalFor()`).
pub fn meta_de(metas: &[Meta], mes: &str) -> Option<f64> {
    metas
        .iter()
        .rfind(|g| g.desde.as_str() <= mes)
        .map(|g| g.usd)
}

/// Lo aportado en un mes.
#[derive(Debug, Clone, PartialEq)]
pub struct MesAportes {
    pub mes: Mes,
    /// Por activo, en el orden en que aparecen.
    pub por: Vec<(String, f64)>,
    pub total: f64,
    pub meta: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Aportes {
    /// Todos los meses desde la primera compra hasta hoy, aunque no hayas comprado. No están los que
    /// no abrió ningún cobro (decisión M-2).
    pub meses: Vec<MesAportes>,
    /// Ordenados por total aportado, con BTC e IBIT juntos.
    pub activos: Vec<String>,
    pub totales: Vec<(String, f64)>,
}

fn sumar(v: &mut Vec<(String, f64)>, k: &str, x: f64) {
    match v.iter_mut().find(|p| p.0 == k) {
        Some(p) => p.1 += x,
        None => v.push((k.to_string(), x)),
    }
}

fn valor(v: &[(String, f64)], k: &str) -> f64 {
    v.iter().find(|p| p.0 == k).map_or(0.0, |p| p.1)
}

/// Aportes por mes y activo (`aportesData()`).
pub fn aportes(c: &Cartera, m: &Mercado, periodos: &Periodos, hoy: NaiveDate) -> Aportes {
    // Mes → por activo (cada uno en el orden en que aparece), y el orden en que aparecen los activos.
    let mut por: Vec<(Mes, Vec<(String, f64)>)> = Vec::new();
    let mut claves: Vec<String> = Vec::new();
    let mut agregar = |me: Mes, k: &str, usd: f64| {
        let i = match por.iter().position(|p| p.0 == me) {
            Some(i) => i,
            None => {
                por.push((me, Vec::new()));
                por.len() - 1
            }
        };
        sumar(&mut por[i].1, k, usd);
        if !claves.iter().any(|x| x == k) {
            claves.push(k.to_string());
        }
    };
    for t in c.ops.iter().filter(|t| t.compra) {
        agregar(
            periodos.mes_de(t.fecha),
            &t.ticker,
            t.qty * t.precio_ars / t.ccl,
        );
    }
    for o in c.cripto.iter().filter(|o| o.compra) {
        if let Some(r) = m.tasa_op(o, RefCripto::Ccl).filter(|r| *r > 0.0) {
            agregar(periodos.mes_de(o.fecha), "BTC", o.ars / r);
        }
    }
    let cargados = || por.iter().map(|p| p.0);
    let (Some(primero), Some(ultimo_cargado)) = (cargados().min(), cargados().max()) else {
        return Aportes::default();
    };
    let ultimo = ultimo_cargado.max(periodos.mes_de(hoy));
    let mut meses = Vec::new();
    let mut cur = primero;
    while cur <= ultimo {
        if !periodos.existe(cur) {
            cur = cur.siguiente();
            continue;
        }
        let fila = por
            .iter()
            .find(|p| p.0 == cur)
            .map(|p| p.1.clone())
            .unwrap_or_default();
        let total = fila.iter().fold(0.0, |a, p| a + p.1);
        let meta = meta_de(&c.metas, &cur.to_string());
        meses.push(MesAportes {
            mes: cur,
            por: fila,
            total,
            meta,
        });
        cur = cur.siguiente();
    }
    let mut totales: Vec<(String, f64)> = Vec::new();
    for r in &meses {
        for (k, v) in &r.por {
            sumar(&mut totales, k, *v);
        }
    }
    let es_b = |k: &str| k == "BTC" || k == IBIT;
    let grupo_b = valor(&totales, "BTC") + valor(&totales, IBIT);
    let mut activos = claves;
    activos.sort_by(|a, b| {
        let (ga, gb) = (es_b(a), es_b(b));
        if ga && gb {
            return if a == "BTC" {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        let va = if ga { grupo_b } else { valor(&totales, a) };
        let vb = if gb { grupo_b } else { valor(&totales, b) };
        vb.total_cmp(&va)
    });
    Aportes {
        meses,
        activos,
        totales,
    }
}
