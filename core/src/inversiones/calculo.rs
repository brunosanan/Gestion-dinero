//! Cuentas puras de la cartera: no saben de la base ni de la red (`web-legacy/js/lib/calc.js`).

use super::cartera::{OpCedear, OpCripto, Split};
use super::precios::cercano;
use crate::fechas::{NaiveDate, entre};

/// Una operación o un split, en orden de fecha (`mergeEvents()`).
#[derive(Debug, Clone, Copy)]
pub enum Evento<'a> {
    Op(&'a OpCedear),
    Split(&'a Split),
}

impl Evento<'_> {
    fn fecha(&self) -> NaiveDate {
        match self {
            Evento::Op(o) => o.fecha,
            Evento::Split(s) => s.fecha,
        }
    }
}

/// Operaciones y splits en orden de fecha; en una misma fecha el split va primero, y si no, el orden
/// de carga.
pub fn eventos<'a>(
    ops: impl IntoIterator<Item = &'a OpCedear>,
    splits: impl IntoIterator<Item = &'a Split>,
) -> Vec<Evento<'a>> {
    let mut ev: Vec<Evento<'a>> = ops.into_iter().map(Evento::Op).collect();
    ev.extend(splits.into_iter().map(Evento::Split));
    // sort_by es estable: a igual fecha y tipo queda el orden de carga.
    ev.sort_by(|a, b| {
        a.fecha().cmp(&b.fecha()).then_with(|| {
            let k = |e: &Evento| matches!(e, Evento::Op(_)) as u8;
            k(a).cmp(&k(b))
        })
    });
    ev
}

/// Posición abierta de un CEDEAR, con el costo por precio promedio.
#[derive(Debug, Clone, PartialEq)]
pub struct Posicion {
    pub ticker: String,
    pub qty: f64,
    /// Costo en dólares, cada compra al CCL de su día.
    pub costo_usd: f64,
    pub costo_ars: f64,
    /// Costo promedio por CEDEAR, en dólares.
    pub prom_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Posiciones {
    /// Ordenadas por ticker.
    pub abiertas: Vec<Posicion>,
    /// Resultado de las ventas, en dólares.
    pub realizado_usd: f64,
    /// La primera venta de más de lo que había (se ignora): ticker y fecha.
    pub mala: Option<(String, NaiveDate)>,
}

/// Posiciones con costo promedio en dólares (`calcPositions()`).
pub fn posiciones(ops: &[OpCedear], splits: &[Split]) -> Posiciones {
    // Ticker → (qty, costo USD, costo ARS), en el orden en que aparecen.
    let mut m: Vec<(String, f64, f64, f64)> = Vec::new();
    let mut realizado = 0.0;
    let mut mala = None;
    for e in eventos(ops, splits) {
        match e {
            Evento::Split(s) => {
                if let Some(p) = m.iter_mut().find(|p| p.0 == s.ticker)
                    && p.1 > 0.0
                {
                    p.1 *= s.factor;
                }
            }
            Evento::Op(t) => {
                let i = match m.iter().position(|p| p.0 == t.ticker) {
                    Some(i) => i,
                    None => {
                        m.push((t.ticker.clone(), 0.0, 0.0, 0.0));
                        m.len() - 1
                    }
                };
                let p = &mut m[i];
                let usd = t.qty * t.precio_ars / t.ccl;
                if t.compra {
                    p.1 += t.qty;
                    p.2 += usd;
                    p.3 += t.qty * t.precio_ars;
                } else {
                    if t.qty > p.1 + 1e-9 {
                        if mala.is_none() {
                            mala = Some((t.ticker.clone(), t.fecha));
                        }
                        continue;
                    }
                    let prom_usd = p.2 / p.1;
                    let prom_ars = p.3 / p.1;
                    realizado += usd - prom_usd * t.qty;
                    p.2 -= prom_usd * t.qty;
                    p.3 -= prom_ars * t.qty;
                    p.1 -= t.qty;
                    if p.1 < 1e-9 {
                        p.1 = 0.0;
                        p.2 = 0.0;
                        p.3 = 0.0;
                    }
                }
            }
        }
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Posiciones {
        abiertas: m
            .into_iter()
            .filter(|p| p.1 > 0.0)
            .map(|(ticker, qty, costo_usd, costo_ars)| Posicion {
                ticker,
                qty,
                costo_usd,
                costo_ars,
                prom_usd: costo_usd / qty,
            })
            .collect(),
        realizado_usd: realizado,
        mala,
    }
}

/// Los factores de split que se buscan.
pub const FACTORES_SPLIT: [f64; 16] = [
    1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0,
];

/// Un salto de un día que parece un cambio de ratio.
#[derive(Debug, Clone, PartialEq)]
pub struct Salto {
    pub fecha: NaiveDate,
    /// Por cuánto se multiplica la cantidad.
    pub factor: f64,
    /// Cuánto cambió el precio en dólares de un día al otro.
    pub ratio: f64,
}

/// Saltos de un día en el precio en dólares (pesos ÷ CCL) que parecen un split (`detectSplits()`).
/// Se mide en dólares para que una devaluación no se confunda con un split.
pub fn detectar_splits(
    serie: &[(NaiveDate, f64)],
    ccl: &[(NaiveDate, f64)],
    desde: NaiveDate,
) -> Vec<Salto> {
    let mut out = Vec::new();
    for i in 1..serie.len() {
        let d = serie[i].0;
        if d < desde {
            continue;
        }
        let (Some(c1), Some(c0)) = (cercano(ccl, d), cercano(ccl, serie[i - 1].0)) else {
            continue;
        };
        let r = (serie[i].1 / c1.1) / (serie[i - 1].1 / c0.1);
        let k = if r < 1.0 { 1.0 / r } else { r };
        let mut mejor: Option<(f64, f64)> = None;
        for f in FACTORES_SPLIT {
            let e = (k - f).abs() / f;
            if e < 0.08 && mejor.is_none_or(|(_, me)| e < me) {
                mejor = Some((f, e));
            }
        }
        if let Some((f, _)) = mejor {
            out.push(Salto {
                fecha: d,
                factor: if r < 1.0 { f } else { 1.0 / f },
                ratio: r,
            });
        }
    }
    out
}

/// ¿La serie muestra el salto del split (precios sin ajustar)? `None` si no hay datos cerca de esa
/// fecha (`seriesIsRaw()`).
pub fn serie_sin_ajustar(serie: &[(NaiveDate, f64)], split: &Split) -> Option<bool> {
    let mut menor: Option<f64> = None;
    let mut n = 0;
    for i in 1..serie.len() {
        let dd = entre(split.fecha, serie[i].0);
        if !(-5..=5).contains(&dd) {
            continue;
        }
        n += 1;
        let desvio = (serie[i].1 / serie[i - 1].1 * split.factor - 1.0).abs();
        if menor.is_none_or(|m| desvio < m) {
            menor = Some(desvio);
        }
    }
    if n == 0 { None } else { menor.map(|m| m < 0.3) }
}

/// BTC directo por precio promedio.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cripto {
    pub qty: f64,
    pub costo_usd: f64,
    pub costo_ars: f64,
    pub realizado_usd: f64,
    /// La primera venta de más de lo que había (se ignora).
    pub mala: Option<NaiveDate>,
    /// Operaciones sin dólar para convertirlas.
    pub faltan: usize,
}

/// Ordena por fecha sin cambiar el orden de las del mismo día (`sortTx()`).
pub fn por_fecha<T>(v: &[T], fecha: impl Fn(&T) -> NaiveDate) -> Vec<&T> {
    let mut out: Vec<&T> = v.iter().collect();
    out.sort_by_key(|x| fecha(x));
    out
}

/// BTC por precio promedio (`calcCrypto()`). `tasa` da el dólar con que se convierte cada operación.
pub fn cripto(ops: &[OpCripto], tasa: impl Fn(&OpCripto) -> Option<f64>) -> Cripto {
    let mut c = Cripto::default();
    for o in por_fecha(ops, |o| o.fecha) {
        let usd = tasa(o).filter(|r| *r > 0.0).map(|r| o.ars / r);
        if usd.is_none() {
            c.faltan += 1;
        }
        if o.compra {
            c.qty += o.qty;
            c.costo_ars += o.ars;
            if let Some(u) = usd {
                c.costo_usd += u;
            }
            continue;
        }
        if o.qty > c.qty + 1e-10 {
            if c.mala.is_none() {
                c.mala = Some(o.fecha);
            }
            continue;
        }
        let f = o.qty / c.qty;
        let cu = c.costo_usd * f;
        if let Some(u) = usd {
            c.realizado_usd += u - cu;
        }
        c.costo_usd -= cu;
        c.costo_ars -= c.costo_ars * f;
        c.qty -= o.qty;
        if c.qty < 1e-10 {
            c.qty = 0.0;
            c.costo_usd = 0.0;
            c.costo_ars = 0.0;
        }
    }
    c
}

/// Un flujo de plata en dólares: compras negativas, ventas y valor final positivos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flujo {
    pub fecha: NaiveDate,
    pub v: f64,
}

/// TIR: la tasa anual con valor actual neto 0, por bisección (`xirr()`). `None` si no hay cambio de signo.
pub fn tir(flujos: &[Flujo]) -> Option<f64> {
    if flujos.len() < 2 {
        return None;
    }
    let t0 = flujos.iter().map(|f| f.fecha).min()?;
    let van = |r: f64| -> f64 {
        flujos.iter().fold(0.0, |x, f| {
            x + f.v / (1.0 + r).powf(entre(t0, f.fecha) as f64 / 365.0)
        })
    };
    let (mut lo, mut hi) = (-0.99f64, 10.0f64);
    let mut flo = van(lo);
    let fhi = van(hi);
    if !flo.is_finite() || !fhi.is_finite() || flo * fhi > 0.0 {
        return None;
    }
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        let fm = van(mid);
        if fm.abs() < 1e-7 {
            return Some(mid);
        }
        if flo * fm < 0.0 {
            hi = mid;
        } else {
            lo = mid;
            flo = fm;
        }
    }
    Some((lo + hi) / 2.0)
}
