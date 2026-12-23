//! Aportes: solo compras, en dólares al CCL del día de cada una, agrupadas por mes
//! (`web-legacy/js/model/aportes.js`).

use chrono::Datelike;

use super::cartera::{Cartera, IBIT, Meta, RefCripto};
use super::precios::Mercado;
use crate::fechas::NaiveDate;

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
    /// `AAAA-MM`.
    pub mes: String,
    /// Por activo, en el orden en que aparecen.
    pub por: Vec<(String, f64)>,
    pub total: f64,
    pub meta: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Aportes {
    /// Todos los meses desde la primera compra hasta hoy, aunque no hayas comprado.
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

fn mes(d: NaiveDate) -> String {
    d.format("%Y-%m").to_string()
}

fn mes_siguiente(m: &str) -> String {
    let y: i32 = m[..4].parse().unwrap_or(0);
    let mo: u32 = m[5..].parse().unwrap_or(1);
    if mo >= 12 {
        format!("{}-01", y + 1)
    } else {
        format!("{y}-{:02}", mo + 1)
    }
}

/// Aportes por mes y activo (`aportesData()`).
pub fn aportes(c: &Cartera, m: &Mercado, hoy: NaiveDate) -> Aportes {
    // Mes → por activo (cada uno en el orden en que aparece), y el orden en que aparecen los activos.
    let mut por: Vec<(String, Vec<(String, f64)>)> = Vec::new();
    let mut claves: Vec<String> = Vec::new();
    let mut agregar = |me: String, k: &str, usd: f64| {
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
        agregar(mes(t.fecha), &t.ticker, t.qty * t.precio_ars / t.ccl);
    }
    for o in c.cripto.iter().filter(|o| o.compra) {
        if let Some(r) = m.tasa_op(o, RefCripto::Ccl).filter(|r| *r > 0.0) {
            agregar(mes(o.fecha), "BTC", o.ars / r);
        }
    }
    let mut ms: Vec<&String> = por.iter().map(|p| &p.0).collect();
    ms.sort();
    let (Some(primero), Some(ultimo_cargado)) = (ms.first(), ms.last()) else {
        return Aportes::default();
    };
    let mut ultimo = format!("{}-{:02}", hoy.year(), hoy.month());
    if ultimo_cargado.as_str() > ultimo.as_str() {
        ultimo = ultimo_cargado.to_string();
    }
    let mut meses = Vec::new();
    let mut cur = primero.to_string();
    while cur <= ultimo {
        let fila = por
            .iter()
            .find(|p| p.0 == cur)
            .map(|p| p.1.clone())
            .unwrap_or_default();
        let total = fila.iter().fold(0.0, |a, p| a + p.1);
        let meta = meta_de(&c.metas, &cur);
        let sig = mes_siguiente(&cur);
        meses.push(MesAportes {
            mes: cur,
            por: fila,
            total,
            meta,
        });
        cur = sig;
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
