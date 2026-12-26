//! Bitcoin = BTC directo + IBIT (el CEDEAR del ETF de Bitcoin). Cada compra de IBIT cuenta como el
//! BTC que comprabas con esos pesos ese día: pesos ÷ dólar cripto ÷ precio de BTC
//! (`web-legacy/js/model/bitcoin.js`).

use super::calculo::{Cripto, Evento, Flujo, cripto, eventos};
use super::cartera::{Cartera, IBIT, OpCedear, RefCripto};
use super::precios::{Cotizacion, Mercado};

/// Dólar con que se convierte una operación de IBIT: su CCL, o el dólar cripto de ese día (si
/// falta, el CCL) (`ibitRate()`).
pub fn tasa_ibit(m: &Mercado, t: &OpCedear, r: RefCripto) -> f64 {
    match r {
        RefCripto::Ccl => t.ccl,
        RefCripto::Cripto => m.cripto_en(t.fecha).filter(|v| *v != 0.0).unwrap_or(t.ccl),
    }
}

/// Una operación de IBIT medida como BTC.
#[derive(Debug, Clone, PartialEq)]
pub struct FilaIbit {
    pub id: String,
    /// Pesos.
    pub a: f64,
    /// Dólar con que se convierte.
    pub r: f64,
    pub usd: f64,
    /// Precio de BTC ese día.
    pub b: Option<f64>,
    /// BTC equivalente.
    pub be: Option<f64>,
}

/// La posición de IBIT medida como BTC equivalente.
#[derive(Debug, Clone, PartialEq)]
pub struct DatosIbit {
    pub filas: Vec<FilaIbit>,
    pub qty: f64,
    pub costo: f64,
    /// BTC equivalente de lo que queda.
    pub eq: f64,
    pub realizado: f64,
    /// Alguna compra no tiene el precio de BTC de su día.
    pub falta: bool,
    /// Alguna operación usa el CCL porque falta el dólar cripto de su día.
    pub aprox: bool,
}

/// IBIT medido como BTC (`ibitData()`). `None` si no hay operaciones de IBIT.
pub fn datos_ibit(c: &Cartera, m: &Mercado, r: RefCripto) -> Option<DatosIbit> {
    let ops = c.ops_ibit();
    if ops.is_empty() {
        return None;
    }
    let mut d = DatosIbit {
        filas: Vec::new(),
        qty: 0.0,
        costo: 0.0,
        eq: 0.0,
        realizado: 0.0,
        falta: false,
        aprox: false,
    };
    for e in eventos(ops.iter().copied(), c.splits_de(IBIT)) {
        let t = match e {
            Evento::Split(s) => {
                if d.qty > 0.0 {
                    d.qty *= s.factor;
                }
                continue;
            }
            Evento::Op(t) => t,
        };
        if m.cripto_en(t.fecha).is_none_or(|v| v == 0.0) {
            d.aprox = true;
        }
        let a = t.qty * t.precio_ars;
        let tasa = tasa_ibit(m, t, r);
        let usd = a / tasa;
        let b = m.btc_en(t.fecha).filter(|v| *v != 0.0);
        let be = b.map(|b| a / tasa_ibit(m, t, RefCripto::Cripto) / b);
        d.filas.push(FilaIbit {
            id: t.id.clone(),
            a,
            r: tasa,
            usd,
            b,
            be,
        });
        if t.compra {
            d.qty += t.qty;
            d.costo += usd;
            match be {
                Some(x) => d.eq += x,
                None => d.falta = true,
            }
        } else {
            let f = t.qty / d.qty;
            d.realizado += usd - d.costo * f;
            d.qty -= t.qty;
            d.costo -= d.costo * f;
            d.eq -= d.eq * f;
            if d.qty < 1e-9 {
                d.qty = 0.0;
                d.costo = 0.0;
                d.eq = 0.0;
            }
        }
    }
    Some(d)
}

/// Precio de BTC promedio al que compraste IBIT, siempre en dólar cripto (`ibitEntry()`).
pub fn entrada_ibit(c: &Cartera, m: &Mercado) -> Option<f64> {
    let d = datos_ibit(c, m, RefCripto::Cripto)?;
    (d.qty > 0.0 && !d.falta && d.eq > 0.0).then_some(d.costo / d.eq)
}

/// Todo lo que muestra la pestaña Bitcoin, medido en el dólar elegido (`btcBook()`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibroBtc {
    pub r: RefCripto,
    /// BTC directo.
    pub c: Cripto,
    pub ibit: Option<DatosIbit>,
    pub btc: Option<Cotizacion>,
    pub cripto: Option<Cotizacion>,
    pub ccl: Option<Cotizacion>,
    /// Precio de un BTC en pesos.
    pub precio_ars: Option<f64>,
    /// Precio de un BTC en el dólar elegido.
    pub unidad_usd: Option<f64>,
    /// Valor del BTC directo (0 si no hay; `None` si falta algún precio).
    pub d_valor: Option<f64>,
    pub d_ars: Option<f64>,
    /// Valor de IBIT.
    pub i_ars: Option<f64>,
    pub i_valor: Option<f64>,
    /// BTC equivalente de IBIT hoy.
    pub i_eq_hoy: Option<f64>,
    /// Hay operaciones (de BTC o de IBIT).
    pub hay: bool,
    /// Hay algo sin vender.
    pub abierta: bool,
    pub valor: Option<f64>,
    pub valor_ars: Option<f64>,
    /// BTC directo + IBIT como BTC.
    pub qty_hoy: Option<f64>,
    /// El costo se pudo medir (en CCL hace falta el CCL de cada compra).
    pub costo_ok: bool,
    pub costo: f64,
    /// BTC (directo + equivalente) sobre el que se calcula el precio promedio.
    pub base_eq: f64,
    /// Precio promedio de entrada.
    pub entrada: Option<f64>,
    pub realizado: f64,
}

pub fn libro_btc(c: &Cartera, m: &Mercado, r: RefCripto) -> LibroBtc {
    let cr_d = cripto(&c.cripto, |o| m.tasa_op(o, r));
    let i = datos_ibit(c, m, r);
    let btc = m.btc_hoy();
    let cr = m.cripto_hoy();
    let ccl = m.ccl_hoy();
    let px = m.precio_hoy(IBIT);
    let ref_hoy = if r == RefCripto::Ccl { &ccl } else { &cr };
    let precio_ars = match (&btc, &cr) {
        (Some(b), Some(c)) => Some(b.v * c.v),
        _ => None,
    };
    let unidad_usd = btc.as_ref().and_then(|b| match r {
        RefCripto::Ccl => match (&cr, &ccl) {
            (Some(c), Some(l)) => Some(b.v * c.v / l.v),
            _ => None,
        },
        RefCripto::Cripto => Some(b.v),
    });
    let q = cr_d.qty;
    let d_valor = if q > 0.0 {
        unidad_usd.map(|u| q * u)
    } else {
        Some(0.0)
    };
    let d_ars = if q > 0.0 {
        precio_ars.map(|p| q * p)
    } else {
        Some(0.0)
    };
    let iq = i.as_ref().map_or(0.0, |i| i.qty);
    let i_ars = if iq > 0.0 {
        px.as_ref().map(|p| iq * p.v)
    } else {
        Some(0.0)
    };
    let i_valor = if iq > 0.0 {
        match (i_ars, ref_hoy) {
            (Some(a), Some(rh)) => Some(a / rh.v),
            _ => None,
        }
    } else {
        Some(0.0)
    };
    let i_eq_hoy = if iq > 0.0 {
        match (i_ars, &cr, &btc) {
            (Some(a), Some(c), Some(b)) => Some(a / c.v / b.v),
            _ => None,
        }
    } else {
        Some(0.0)
    };
    let suma = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| a + b);
    let costo = cr_d.costo_usd + i.as_ref().map_or(0.0, |i| i.costo);
    let base_eq = q + i.as_ref().map_or(0.0, |i| i.eq);
    let ibit_falta = i.as_ref().is_some_and(|i| iq > 0.0 && i.falta);
    LibroBtc {
        r,
        hay: !c.cripto.is_empty() || i.is_some(),
        abierta: q > 0.0 || iq > 0.0,
        valor: suma(d_valor, i_valor),
        valor_ars: suma(d_ars, i_ars),
        qty_hoy: i_eq_hoy.map(|e| q + e),
        costo_ok: !(r == RefCripto::Ccl && cr_d.faltan > 0),
        costo,
        base_eq,
        entrada: (base_eq > 0.0 && !ibit_falta).then_some(costo / base_eq),
        realizado: cr_d.realizado_usd + i.as_ref().map_or(0.0, |i| i.realizado),
        c: cr_d,
        ibit: i,
        btc,
        cripto: cr,
        ccl,
        precio_ars,
        unidad_usd,
        d_valor,
        d_ars,
        i_ars,
        i_valor,
        i_eq_hoy,
    }
}

/// Flujos de BTC directo al CCL, para la TIR total (`btcFlows()`).
pub fn flujos_btc(c: &Cartera, m: &Mercado) -> Vec<Flujo> {
    c.cripto
        .iter()
        .filter_map(|o| {
            let r = m.tasa_op(o, RefCripto::Ccl).filter(|r| *r > 0.0)?;
            Some(Flujo {
                fecha: o.fecha,
                v: if o.compra { -o.ars } else { o.ars } / r,
            })
        })
        .collect()
}
