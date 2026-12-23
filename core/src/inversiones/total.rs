//! Toda la cartera junta (CEDEARs + BTC directo) en dólares CCL, los colores de cada activo, la
//! torta y la variación del día (`web-legacy/js/model/total.js`).

use super::calculo::{cripto, posiciones};
use super::cartera::{Cartera, IBIT, RefCripto};
use super::cedears::resumen;
use super::precios::{Cotizacion, Mercado};
use crate::fechas::{NaiveDate, fecha_ar};

/// Un activo con precio.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub key: String,
    pub nombre: String,
    pub usd: f64,
    pub ars: f64,
    /// Costo en dólares; `None` si falta el CCL de alguna compra de BTC.
    pub costo: Option<f64>,
    /// Cantidad de BTC.
    pub qty: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Total {
    /// Solo lo que tiene precio.
    pub items: Vec<Item>,
    /// Lo que no tiene precio de hoy.
    pub faltan: Vec<String>,
    pub valor: f64,
    pub ars: f64,
    pub costo: f64,
    pub costo_todo: f64,
    pub costo_ok: bool,
    /// El BTC no tiene el CCL de alguna compra.
    pub btc_sin_costo: bool,
    pub realizado: f64,
    /// Cuántos activos hay abiertos.
    pub abiertas: usize,
    pub ccl: Option<Cotizacion>,
}

/// Toda la cartera en dólares CCL; el BTC se pasa a pesos con el dólar cripto y de ahí a CCL
/// (`totalData()`).
pub fn total(c: &Cartera, m: &Mercado) -> Total {
    let s = resumen(c, m);
    let ccl = s.ccl.clone();
    let mut items: Vec<Item> = s
        .con_precio()
        .map(|f| Item {
            key: f.pos.ticker.clone(),
            nombre: f.pos.ticker.clone(),
            usd: f.valor_usd.unwrap_or(0.0),
            ars: f.valor_ars.unwrap_or(0.0),
            costo: Some(f.pos.costo_usd),
            qty: None,
        })
        .collect();
    let mut faltan: Vec<String> = s
        .filas
        .iter()
        .filter(|f| f.valor_usd.is_none())
        .map(|f| f.pos.ticker.clone())
        .collect();
    let b = cripto(&c.cripto, |o| m.tasa_op(o, RefCripto::Ccl));
    let mut btc_sin_costo = false;
    if b.qty > 0.0 {
        match (m.btc_hoy(), m.cripto_hoy(), &ccl) {
            (Some(btc), Some(cr), Some(l)) => items.push(Item {
                key: "BTC".into(),
                nombre: "Bitcoin".into(),
                usd: b.qty * btc.v * cr.v / l.v,
                ars: b.qty * btc.v * cr.v,
                costo: (b.faltan == 0).then_some(b.costo_usd),
                qty: Some(b.qty),
            }),
            _ => faltan.push("BTC".into()),
        }
        btc_sin_costo = b.faltan > 0;
    }
    let (mut valor, mut ars, mut costo, mut costo_ok) = (0.0, 0.0, 0.0, true);
    for it in &items {
        valor += it.usd;
        ars += it.ars;
        match it.costo {
            Some(x) => costo += x,
            None => costo_ok = false,
        }
    }
    let costo_todo = s.costo_todo
        + if b.qty > 0.0 && b.faltan == 0 {
            b.costo_usd
        } else {
            0.0
        };
    Total {
        items,
        faltan,
        valor,
        ars,
        costo,
        costo_todo,
        costo_ok,
        btc_sin_costo,
        realizado: s.pos.realizado_usd + if b.faltan > 0 { 0.0 } else { b.realizado_usd },
        abiertas: s.filas.len() + usize::from(b.qty > 0.0),
        ccl,
    }
}

/// Los colores de la serie de gráficos que usa cada CEDEAR (`--s1`, `--s3`...).
const LUGARES: [&str; 7] = ["s1", "s3", "s4", "s5", "s6", "s7", "s8"];
/// Color de BTC e IBIT.
pub const COLOR_BTC: &str = "s2";
/// Color de lo que no tiene lugar ("Otros", lo que ya no tenés).
pub const COLOR_OTRO: &str = "s-other";

/// Color fijo por activo, compartido por la torta y los aportes: BTC e IBIT naranja; los CEDEARs que
/// tenés, en orden alfabético con los otros 7 colores; los demás, gris (`assetColors()`).
pub struct Colores {
    tenidos: Vec<String>,
}

impl Colores {
    pub fn de(c: &Cartera) -> Colores {
        let mut tenidos: Vec<String> = posiciones(&c.ops, &c.splits)
            .abiertas
            .into_iter()
            .map(|p| p.ticker)
            .filter(|t| t != IBIT)
            .collect();
        tenidos.sort();
        Colores { tenidos }
    }

    pub fn de_activo(&self, k: &str) -> &'static str {
        if k == "BTC" || k == IBIT {
            return COLOR_BTC;
        }
        match self.tenidos.iter().position(|t| t == k) {
            Some(i) if i < LUGARES.len() => LUGARES[i],
            _ => COLOR_OTRO,
        }
    }
}

/// Una porción de la torta.
#[derive(Debug, Clone, PartialEq)]
pub struct Porcion {
    pub key: String,
    pub nombre: String,
    pub usd: f64,
    pub ars: f64,
    pub color: &'static str,
    /// Los activos que entran en "Otros".
    pub miembros: Option<Vec<String>>,
}

/// La torta (`pieSlices()`): BTC e IBIT siempre juntos; con más de 8 porciones, los CEDEARs más
/// chicos van a "Otros".
pub fn torta(c: &Cartera, items: &[Item]) -> Vec<Porcion> {
    let es_b = |i: &&Item| i.key == "BTC" || i.key == IBIT;
    let mut grupo_b: Vec<&Item> = items.iter().filter(es_b).collect();
    grupo_b.sort_by_key(|i| i.key != "BTC");
    let mut ced: Vec<&Item> = items.iter().filter(|i| !es_b(i)).collect();
    ced.sort_by(|a, b| b.usd.total_cmp(&a.usd));
    let mut otros = None;
    if ced.len() + grupo_b.len() > 8 {
        let lugar = 7 - grupo_b.len();
        let resto = ced.split_off(lugar);
        otros = Some(Porcion {
            key: "_other".into(),
            nombre: format!("Otros ({})", resto.len()),
            usd: resto.iter().fold(0.0, |a, i| a + i.usd),
            ars: resto.iter().fold(0.0, |a, i| a + i.ars),
            color: COLOR_OTRO,
            miembros: Some(resto.iter().map(|i| i.nombre.clone()).collect()),
        });
    }
    let col = Colores::de(c);
    let porcion = |i: &Item| Porcion {
        key: i.key.clone(),
        nombre: i.nombre.clone(),
        usd: i.usd,
        ars: i.ars,
        color: col.de_activo(&i.key),
        miembros: None,
    };
    // Por tamaño, con BTC + IBIT como un solo bloque.
    let mut bloques: Vec<(f64, Vec<Porcion>)> =
        ced.iter().map(|i| (i.usd, vec![porcion(i)])).collect();
    if !grupo_b.is_empty() {
        bloques.push((
            grupo_b.iter().fold(0.0, |a, i| a + i.usd),
            grupo_b.iter().map(|i| porcion(i)).collect(),
        ));
    }
    bloques.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<Porcion> = bloques.into_iter().flat_map(|b| b.1).collect();
    out.extend(otros);
    out
}

/// A qué momento corresponde una variación del día.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cuando {
    /// La rueda de hoy (o la última) que informa data912 en vivo.
    Hoy,
    /// Las dos últimas ruedas del histórico.
    Rueda(NaiveDate),
    /// BTC en las últimas 24 h.
    Horas24,
    /// Los dos últimos cierres de BTC.
    Cierre(NaiveDate),
}

impl Cuando {
    /// El texto de la web.
    pub fn texto(self) -> String {
        match self {
            Cuando::Hoy => "hoy".into(),
            Cuando::Rueda(d) => format!("rueda del {}", fecha_ar(d)),
            Cuando::Horas24 => "24 h".into(),
            Cuando::Cierre(d) => format!("cierre del {}", fecha_ar(d)),
        }
    }
}

/// Variación del día de un activo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarDia {
    pub pct: f64,
    pub px: Option<f64>,
    pub cuando: Cuando,
}

/// CEDEAR: la variación que informa data912 en vivo o, si no viene, las dos últimas ruedas
/// (`dayChangeCedear()`).
pub fn var_cedear(m: &Mercado, t: &str) -> Option<VarDia> {
    let vivo = m.vivo(t);
    if let Some(v) = vivo
        && let Some(p) = m
            .cache
            .live
            .as_ref()
            .and_then(|l| l.pct.get(t))
            .filter(|p| p.is_finite())
    {
        return Some(VarDia {
            pct: p / 100.0,
            px: Some(v),
            cuando: Cuando::Hoy,
        });
    }
    let h = &m.cache.hist.get(t)?.s;
    if h.len() < 2 {
        return None;
    }
    let (a, b) = (h[h.len() - 1], h[h.len() - 2]);
    Some(VarDia {
        pct: a.1 / b.1 - 1.0,
        px: Some(vivo.unwrap_or(a.1)),
        cuando: Cuando::Rueda(a.0),
    })
}

/// BTC: últimas 24 h o, si no viene, los dos últimos cierres (`dayChangeBtc()`).
pub fn var_btc(m: &Mercado) -> Option<VarDia> {
    let btc = m.btc_hoy().map(|b| b.v);
    if let Some(v) = m.cache.btc24.as_ref().filter(|v| v.pct.is_finite()) {
        return Some(VarDia {
            pct: v.pct / 100.0,
            px: btc,
            cuando: Cuando::Horas24,
        });
    }
    let s = m.serie_btc()?;
    if s.len() < 2 {
        return None;
    }
    let (a, b) = (s[s.len() - 1], s[s.len() - 2]);
    Some(VarDia {
        pct: a.1 / b.1 - 1.0,
        px: Some(btc.unwrap_or(a.1)),
        cuando: Cuando::Cierre(a.0),
    })
}
