//! Series históricas: precios diarios de cada CEDEAR (reales o estimados), ajuste por splits y la
//! evolución diaria de la cartera que dibujan los gráficos (`web-legacy/js/data/history.js` y los
//! gráficos de `views/total.js` y `views/bitcoin.js`).

use std::collections::HashMap;

use super::calculo::{Evento, eventos, por_fecha, serie_sin_ajustar};
use super::cartera::{Cartera, IBIT, RefCripto};
use super::precios::{Mercado, Serie, cercano};
use crate::fechas::{NaiveDate, entre, fecha_ar};

/// La serie de precios de un CEDEAR para los gráficos.
#[derive(Debug, Clone, PartialEq)]
pub struct SerieHist {
    pub s: Serie,
    /// Estimada (data912 no tiene su histórico).
    pub est: bool,
}

/// Un día de un gráfico de evolución, en dólares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Punto {
    pub fecha: NaiveDate,
    /// Valor de la cartera.
    pub v: f64,
    /// Aportado neto (compras menos ventas).
    pub n: f64,
}

/// Por qué no se puede dibujar una evolución.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaltaEvolucion {
    /// No hay operaciones.
    SinOperaciones,
    /// No hay operaciones de BTC ni de IBIT (pestaña Bitcoin).
    SinOperacionesBtc,
    /// Falta el histórico de precios o del CCL.
    SinHistorico,
    /// Falta el histórico de BTC, del dólar cripto o del CCL.
    SinHistoricoBtc,
    /// Falta el histórico del precio de BTC (pestaña Bitcoin).
    SinPrecioBtc,
    /// Falta el histórico del dólar cripto (y del CCL, si se mide en CCL).
    SinDolar { ccl: bool },
    /// Hay un solo día de datos.
    PocosDatos,
}

impl FaltaEvolucion {
    /// El texto de la web.
    pub fn texto(self) -> &'static str {
        match self {
            FaltaEvolucion::SinOperaciones => "Cargar operaciones para ver la evolución.",
            FaltaEvolucion::SinOperacionesBtc => {
                "Cargar operaciones de BTC o IBIT para ver la evolución."
            }
            FaltaEvolucion::SinHistorico => {
                "Todavía no hay histórico de precios y CCL. Presionar Actualizar precios."
            }
            FaltaEvolucion::SinHistoricoBtc => {
                "Falta el histórico de BTC, del dólar cripto o del CCL."
            }
            FaltaEvolucion::SinPrecioBtc => {
                "Todavía no hay histórico del precio de BTC. Presionar Actualizar precios."
            }
            FaltaEvolucion::SinDolar { ccl: false } => {
                "Falta el histórico del dólar cripto. Presionar Actualizar precios."
            }
            FaltaEvolucion::SinDolar { ccl: true } => {
                "Falta el histórico del dólar cripto o del CCL. Presionar Actualizar precios."
            }
            FaltaEvolucion::PocosDatos => {
                "Hace falta más de un día de datos para dibujar la evolución."
            }
        }
    }
}

/// Evolución de los CEDEARs en dólares CCL (`cedearPts()`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EvolucionCedears {
    pub pts: Vec<Punto>,
    /// Tickers sin histórico: se valúan al último precio operado.
    pub sin_hist: Vec<String>,
    /// Tickers con el histórico estimado.
    pub est: Vec<String>,
    pub falta: Option<FaltaEvolucion>,
}

/// Evolución de toda la cartera (pestaña Total): CEDEARs + BTC directo, en dólares CCL.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EvolucionTotal {
    pub pts: Vec<Punto>,
    pub sin_hist: Vec<String>,
    pub est: Vec<String>,
    /// Si falta, de qué serie (la web agrega "Apretá Actualizar precios.").
    pub falta: Option<FaltaEvolucion>,
    /// La falta viene de una de las dos partes (y no de que no haya operaciones o pocos datos).
    pub falta_parte: bool,
}

/// Cómo entra IBIT en la evolución de la pestaña Bitcoin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IbitEnGrafico {
    /// Con el precio del CEDEAR de cada día (estimado o no).
    ConHistorico { est: bool },
    /// Sin histórico: al último precio operado.
    SinHistorico,
}

/// Evolución de BTC directo + IBIT, en el dólar elegido (pestaña Bitcoin).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EvolucionBitcoin {
    pub pts: Vec<Punto>,
    pub falta: Option<FaltaEvolucion>,
    /// El histórico de BTC empieza después de la primera compra.
    pub empieza: Option<NaiveDate>,
    pub ibit: Option<IbitEnGrafico>,
}

impl EvolucionCedears {
    /// La nota debajo del gráfico de la pestaña CEDEARs (`paintChart()` de `views/cedears.js`).
    pub fn nota(&self) -> String {
        if let Some(f) = self.falta {
            return f.texto().into();
        }
        let mut nota = nota_estimadas(&self.est);
        if !self.sin_hist.is_empty() {
            nota += &format!(
                "Sin histórico de {}: en el gráfico se valúan al último precio operado.",
                self.sin_hist.join(", ")
            );
        }
        nota
    }
}

impl EvolucionTotal {
    /// La nota debajo del gráfico de la pestaña Total (`paintChart()` de `views/total.js`).
    pub fn nota(&self) -> String {
        match self.falta {
            Some(f) if self.falta_parte => format!("{} Presionar Actualizar precios.", f.texto()),
            Some(f) => f.texto().into(),
            None => {
                let mut nota = format!(
                    "CEDEARs e IBIT al CCL de cada día; BTC pasado a pesos con el dólar cripto y a dólares al CCL. {}",
                    nota_estimadas(&self.est)
                );
                if !self.sin_hist.is_empty() {
                    nota += &format!(
                        "Sin histórico de {}: se valúan al último precio operado.",
                        self.sin_hist.join(", ")
                    );
                }
                nota
            }
        }
    }
}

impl EvolucionBitcoin {
    /// La nota debajo del gráfico de la pestaña Bitcoin (`paintChart()` de `views/bitcoin.js`).
    pub fn nota(&self) -> String {
        if let Some(f) = self.falta {
            return f.texto().into();
        }
        let mut nota = String::new();
        if let Some(f) = self.empieza {
            nota += &format!("El histórico de BTC empieza el {}. ", fecha_ar(f));
        }
        match self.ibit {
            Some(IbitEnGrafico::ConHistorico { est }) => {
                nota += "Incluye IBIT, valuado al precio del CEDEAR de cada día";
                nota += if est {
                    " (estimado con el precio de BTC y ajustado a las compras)."
                } else {
                    "."
                };
            }
            Some(IbitEnGrafico::SinHistorico) => {
                nota += "Incluye IBIT; sin su histórico se valúa al último precio operado.";
            }
            None => {}
        }
        nota
    }
}

/// Con qué se estima el histórico de los CEDEARs que data912 no tiene.
#[derive(Clone, Copy)]
enum Base {
    Oro,
    Btc,
    Nada,
}

fn base_estimada(t: &str) -> Option<Base> {
    match t {
        "GLD" => Some(Base::Oro),
        "IBIT" => Some(Base::Btc),
        "SLV" => Some(Base::Nada),
        _ => None,
    }
}

/// Las series de la cartera ya calculadas, para no rehacerlas en cada día de un gráfico.
pub struct Historia<'a> {
    cartera: &'a Cartera,
    mercado: &'a Mercado,
    series: HashMap<String, Option<SerieHist>>,
    /// Splits cuya serie viene ajustada (no muestra el salto): id → sí/no.
    ajustados: HashMap<String, bool>,
}

impl<'a> Historia<'a> {
    pub fn nueva(cartera: &'a Cartera, mercado: &'a Mercado, hoy: NaiveDate) -> Historia<'a> {
        let mut series = HashMap::new();
        for t in cartera.tickers() {
            series.insert(t.to_string(), serie_de(cartera, mercado, hoy, t));
        }
        let mut ajustados = HashMap::new();
        for s in &cartera.splits {
            if let Some(Some(h)) = series.get(&s.ticker) {
                ajustados.insert(s.id.clone(), serie_sin_ajustar(&h.s, s) == Some(false));
            }
        }
        Historia {
            cartera,
            mercado,
            series,
            ajustados,
        }
    }

    /// La serie de precios de un CEDEAR: la de data912 o, si no la tiene, la estimada (`histSeries()`).
    pub fn serie(&self, t: &str) -> Option<&SerieHist> {
        self.series.get(t).and_then(Option::as_ref)
    }

    /// Si los precios históricos ya vienen ajustados por un split posterior a `d`, cuánto hay que
    /// multiplicarlos para llevarlos a las unidades de ese día (`adjMult()`).
    pub fn ajuste(&self, t: &str, d: NaiveDate) -> f64 {
        if self.serie(t).is_none() {
            return 1.0;
        }
        self.cartera
            .splits
            .iter()
            .filter(|s| s.ticker == t && s.fecha > d)
            .filter(|s| self.ajustados.get(&s.id).copied().unwrap_or(false))
            .fold(1.0, |m, s| m * s.factor)
    }

    /// Evolución diaria de los CEDEARs en dólares CCL (`cedearPts()`).
    pub fn cedears(&self) -> EvolucionCedears {
        let c = self.cartera;
        let mut r = EvolucionCedears::default();
        if c.ops.is_empty() {
            r.falta = Some(FaltaEvolucion::SinOperaciones);
            return r;
        }
        let tickers = c.tickers();
        let mut series: HashMap<&str, &Serie> = HashMap::new();
        for &t in &tickers {
            match self.serie(t) {
                Some(h) => {
                    series.insert(t, &h.s);
                    if h.est {
                        r.est.push(t.to_string());
                    }
                }
                None => r.sin_hist.push(t.to_string()),
            }
        }
        let ccl = match self.mercado.serie_ccl() {
            Some(s) if !series.is_empty() => s,
            _ => {
                r.est.clear();
                r.falta = Some(FaltaEvolucion::SinHistorico);
                return r;
            }
        };
        let ordenados = eventos(&c.ops, &c.splits);
        let primera = c
            .ops
            .iter()
            .map(|o| o.fecha)
            .min()
            .expect("hay operaciones");
        let mut fechas: Vec<NaiveDate> = series
            .values()
            .flat_map(|s| s.iter().map(|x| x.0))
            .filter(|d| *d >= primera)
            .collect();
        fechas.sort();
        fechas.dedup();

        let mut ti = 0;
        let mut qty: HashMap<&str, f64> = HashMap::new();
        let mut ultimo_px: HashMap<&str, f64> = HashMap::new();
        let mut ptr: HashMap<&str, usize> = HashMap::new();
        let mut neto = 0.0;
        let mut ci: Option<usize> = None;
        for d in fechas {
            while ti < ordenados.len() && fecha_evento(&ordenados[ti]) <= d {
                match ordenados[ti] {
                    Evento::Split(s) => {
                        if let Some(q) = qty.get_mut(s.ticker.as_str())
                            && *q != 0.0
                        {
                            *q *= s.factor;
                        }
                    }
                    Evento::Op(x) => {
                        let sg = if x.compra { 1.0 } else { -1.0 };
                        *qty.entry(x.ticker.as_str()).or_insert(0.0) += sg * x.qty;
                        neto += sg * x.qty * x.precio_ars / x.ccl;
                        ultimo_px.insert(x.ticker.as_str(), x.precio_ars);
                    }
                }
                ti += 1;
            }
            avanzar(&mut ci, ccl, d);
            let Some(ci) = ci else { continue };
            let cv = ccl[ci].1;
            let mut v = 0.0;
            for &t in &tickers {
                let q = qty.get(t).copied().unwrap_or(0.0);
                if q == 0.0 {
                    continue;
                }
                let (px, ajuste) = match series.get(t) {
                    Some(s) => {
                        let p = ptr.entry(t).or_insert(usize::MAX);
                        let mut sig = p.wrapping_add(1);
                        while sig < s.len() && s[sig].0 <= d {
                            *p = sig;
                            sig += 1;
                        }
                        let px = if *p == usize::MAX {
                            ultimo_px.get(t).copied().unwrap_or(f64::NAN)
                        } else {
                            s[*p].1
                        };
                        (px, self.ajuste(t, d))
                    }
                    None => (ultimo_px.get(t).copied().unwrap_or(f64::NAN), 1.0),
                };
                v += q * px * ajuste / cv;
            }
            r.pts.push(Punto {
                fecha: d,
                v,
                n: neto,
            });
        }
        if r.pts.len() < 2 {
            r.falta = Some(FaltaEvolucion::PocosDatos);
        }
        r
    }

    /// BTC directo en dólares CCL: BTC × precio × dólar cripto ÷ CCL de cada día (`btcCclPts()`).
    pub fn btc_ccl(&self) -> (Vec<Punto>, Option<FaltaEvolucion>) {
        let c = self.cartera;
        let m = self.mercado;
        if c.cripto.is_empty() {
            return (Vec::new(), None);
        }
        let (Some(btc), Some(cr), Some(ccl)) = (m.serie_btc(), m.serie_cripto(), m.serie_ccl())
        else {
            return (Vec::new(), Some(FaltaEvolucion::SinHistoricoBtc));
        };
        let ops = por_fecha(&c.cripto, |o| o.fecha);
        let primera = ops[0].fecha;
        let (mut i, mut q, mut neto) = (0, 0.0, 0.0);
        let mut pts = Vec::new();
        for &(d, px) in btc {
            if d < primera {
                continue;
            }
            while i < ops.len() && ops[i].fecha <= d {
                let o = ops[i];
                i += 1;
                let sg = if o.compra { 1.0 } else { -1.0 };
                q += sg * o.qty;
                if q < 1e-10 {
                    q = 0.0;
                }
                if let Some(r) = m.tasa_op(o, RefCripto::Ccl).filter(|r| *r > 0.0) {
                    neto += sg * o.ars / r;
                }
            }
            let (Some(a), Some(b)) = (cercano(cr, d), cercano(ccl, d)) else {
                continue;
            };
            pts.push(Punto {
                fecha: d,
                v: q * px * a.1 / b.1,
                n: neto,
            });
        }
        (pts, None)
    }

    /// Evolución de toda la cartera (gráfico de la pestaña Total): une los CEDEARs y el BTC por
    /// fecha; un día sin dato de una de las dos usa su último valor conocido.
    pub fn total(&self) -> EvolucionTotal {
        let c = self.cartera;
        let mut r = EvolucionTotal::default();
        if c.ops.is_empty() && c.cripto.is_empty() {
            r.falta = Some(FaltaEvolucion::SinOperaciones);
            return r;
        }
        let a = if c.ops.is_empty() {
            EvolucionCedears::default()
        } else {
            self.cedears()
        };
        let (b, falta_b) = self.btc_ccl();
        r.sin_hist = a.sin_hist.clone();
        r.est = a.est.clone();
        let falta_a = a.falta.filter(|_| !c.ops.is_empty() && a.pts.is_empty());
        let falta_b = falta_b.filter(|_| !c.cripto.is_empty());
        if falta_a.is_some() || falta_b.is_some() {
            // Como `A.err || B.err`: el de los CEDEARs, aunque tenga puntos.
            r.falta = a.falta.or(falta_b);
            r.falta_parte = true;
            return r;
        }
        let mut fechas: Vec<NaiveDate> = a.pts.iter().chain(&b).map(|p| p.fecha).collect();
        fechas.sort();
        fechas.dedup();
        let (mut ia, mut ib): (Option<usize>, Option<usize>) = (None, None);
        for d in fechas {
            avanzar_pts(&mut ia, &a.pts, d);
            avanzar_pts(&mut ib, &b, d);
            let pa = ia.map(|i| a.pts[i]);
            let pb = ib.map(|i| b[i]);
            r.pts.push(Punto {
                fecha: d,
                v: pa.map_or(0.0, |p| p.v) + pb.map_or(0.0, |p| p.v),
                n: pa.map_or(0.0, |p| p.n) + pb.map_or(0.0, |p| p.n),
            });
        }
        if r.pts.len() < 2 {
            r.falta = Some(FaltaEvolucion::PocosDatos);
        }
        r
    }

    /// Evolución de BTC directo + IBIT en el dólar elegido (gráfico de la pestaña Bitcoin).
    pub fn bitcoin(&self, rf: RefCripto) -> EvolucionBitcoin {
        let c = self.cartera;
        let m = self.mercado;
        let mut r = EvolucionBitcoin::default();
        let Some(primera) = c.btc_desde() else {
            r.falta = Some(FaltaEvolucion::SinOperacionesBtc);
            return r;
        };
        let ccl_ref = rf == RefCripto::Ccl;
        let ibit_ops = c.ops_ibit();
        let ev = eventos(ibit_ops.iter().copied(), c.splits_de(IBIT));
        let ih = self.serie(IBIT);
        let btc = match m.serie_btc() {
            Some(s) if !s.is_empty() => s,
            _ => {
                r.falta = Some(FaltaEvolucion::SinPrecioBtc);
                return r;
            }
        };
        let cr = m.serie_cripto();
        let ref_s = if ccl_ref { m.serie_ccl() } else { cr };
        if (ccl_ref || !ev.is_empty()) && (cr.is_none() || ref_s.is_none()) {
            r.falta = Some(FaltaEvolucion::SinDolar { ccl: ccl_ref });
            return r;
        }
        let d_ops = por_fecha(&c.cripto, |o| o.fecha);
        let (mut di, mut ii) = (0, 0);
        let (mut dq, mut iq, mut neto) = (0.0, 0.0, 0.0);
        let mut ultimo_i: Option<f64> = None;
        for &(d, px) in btc {
            if d < primera {
                continue;
            }
            while di < d_ops.len() && d_ops[di].fecha <= d {
                let o = d_ops[di];
                di += 1;
                let sg = if o.compra { 1.0 } else { -1.0 };
                dq += sg * o.qty;
                if dq < 1e-10 {
                    dq = 0.0;
                }
                if let Some(t) = m.tasa_op(o, rf).filter(|t| *t > 0.0) {
                    neto += sg * o.ars / t;
                }
            }
            while ii < ev.len() && fecha_evento(&ev[ii]) <= d {
                match ev[ii] {
                    Evento::Split(s) => iq *= s.factor,
                    Evento::Op(t) => {
                        let s2 = if t.compra { 1.0 } else { -1.0 };
                        iq += s2 * t.qty;
                        neto += s2 * t.qty * t.precio_ars / super::bitcoin::tasa_ibit(m, t, rf);
                        ultimo_i = Some(t.precio_ars);
                    }
                }
                ii += 1;
            }
            let mut unidad = px;
            let mut rd = f64::NAN;
            if ccl_ref || iq > 0.0 {
                let a = cr.and_then(|s| cercano(s, d));
                let rr = ref_s.and_then(|s| cercano(s, d));
                let (Some(a), Some(rr)) = (a, rr) else {
                    continue;
                };
                rd = rr.1;
                if ccl_ref {
                    unidad = px * a.1 / rd;
                }
            }
            let mut iv = 0.0;
            if iq > 0.0 {
                let ipx = match ih.and_then(|h| cercano(&h.s, d)) {
                    Some(hp) => hp.1 * self.ajuste(IBIT, d),
                    None => ultimo_i.unwrap_or(f64::NAN),
                };
                iv = iq * ipx / rd;
            }
            r.pts.push(Punto {
                fecha: d,
                v: dq * unidad + iv,
                n: neto,
            });
        }
        if r.pts.len() < 2 {
            r.falta = Some(FaltaEvolucion::PocosDatos);
            return r;
        }
        if btc[0].0 > primera {
            r.empieza = Some(btc[0].0);
        }
        if !ev.is_empty() {
            r.ibit = Some(match ih {
                Some(h) if !h.s.is_empty() => IbitEnGrafico::ConHistorico { est: h.est },
                _ => IbitEnGrafico::SinHistorico,
            });
        }
        r
    }
}

fn fecha_evento(e: &Evento) -> NaiveDate {
    match e {
        Evento::Op(o) => o.fecha,
        Evento::Split(s) => s.fecha,
    }
}

/// Mueve `i` al último punto de la serie con fecha `<= d`.
fn avanzar(i: &mut Option<usize>, s: &[(NaiveDate, f64)], d: NaiveDate) {
    let mut sig = i.map_or(0, |x| x + 1);
    while sig < s.len() && s[sig].0 <= d {
        *i = Some(sig);
        sig += 1;
    }
}

fn avanzar_pts(i: &mut Option<usize>, s: &[Punto], d: NaiveDate) {
    let mut sig = i.map_or(0, |x| x + 1);
    while sig < s.len() && s[sig].fecha <= d {
        *i = Some(sig);
        sig += 1;
    }
}

/// Histórico estimado para los CEDEARs que data912 no tiene (GLD, SLV, IBIT):
/// precio(d) = factor(d) × base(d) × CCL(d), con base el oro (GLD), BTC (IBIT) o 1 (SLV). El factor
/// sale de tus precios de compra y del precio de hoy, interpolado entre ellos (`synthHist()`).
fn estimada(c: &Cartera, m: &Mercado, hoy: NaiveDate, t: &str) -> Option<Serie> {
    let base = base_estimada(t)?;
    let ccl = m.serie_ccl()?;
    let serie_base = match base {
        Base::Oro => Some(&m.cache.gold.as_ref()?.s[..]),
        Base::Btc => Some(m.serie_btc()?),
        Base::Nada => None,
    };
    // Como `if (b)` en la web: sin dato o 0 no sirve.
    let b = |d: NaiveDate| -> Option<f64> {
        match serie_base {
            None => Some(1.0),
            Some(s) => cercano(s, d).map(|x| x.1),
        }
        .filter(|v| *v != 0.0)
    };
    let cc = |d: NaiveDate| cercano(ccl, d).map(|x| x.1);
    let splits = c.splits_de(t);
    // A unidades de hoy: los splits posteriores a d.
    let actual = |d: NaiveDate| {
        splits
            .iter()
            .filter(|s| s.fecha > d)
            .fold(1.0, |m, s| m * s.factor)
    };
    // (día, factor)
    let mut anclas: Vec<(NaiveDate, f64)> = Vec::new();
    for x in c.ops.iter().filter(|x| x.ticker == t) {
        let Some(bv) = b(x.fecha) else { continue };
        let cv = cc(x.fecha).filter(|v| *v != 0.0).unwrap_or(x.ccl);
        anclas.push((x.fecha, x.precio_ars / actual(x.fecha) / (bv * cv)));
    }
    if let (Some(vivo), Some(ct), Some(bt)) = (m.vivo(t), cc(hoy).filter(|v| *v != 0.0), b(hoy)) {
        anclas.push((hoy, vivo / (bt * ct)));
    }
    if anclas.is_empty() {
        return None;
    }
    anclas.sort_by_key(|a| a.0);
    let factor = |d: NaiveDate| -> f64 {
        if d <= anclas[0].0 {
            return anclas[0].1;
        }
        for w in anclas.windows(2) {
            let (a, b) = (w[0], w[1]);
            if d <= b.0 {
                let largo = entre(a.0, b.0);
                let largo = if largo == 0 { 1 } else { largo };
                return a.1 + (b.1 - a.1) * entre(a.0, d) as f64 / largo as f64;
            }
        }
        anclas[anclas.len() - 1].1
    };
    let primera = c.primera_de(t)?;
    let out: Serie = ccl
        .iter()
        .filter(|x| x.0 >= primera)
        .filter_map(|&(d, cv)| b(d).map(|bv| (d, factor(d) * bv * cv)))
        .collect();
    if out.is_empty() { None } else { Some(out) }
}

fn serie_de(c: &Cartera, m: &Mercado, hoy: NaiveDate, t: &str) -> Option<SerieHist> {
    if let Some(h) = m.cache.hist.get(t).filter(|h| !h.s.is_empty()) {
        return Some(SerieHist {
            s: h.s.clone(),
            est: false,
        });
    }
    estimada(c, m, hoy, t).map(|s| SerieHist { s, est: true })
}

/// Aclara qué series son estimadas (`estNote()`). Vacío si ninguna.
pub fn nota_estimadas(est: &[String]) -> String {
    if est.is_empty() {
        return String::new();
    }
    let como: Vec<String> = est
        .iter()
        .map(|t| match t.as_str() {
            "GLD" => "GLD con el precio del oro".to_string(),
            "IBIT" => "IBIT con el de BTC".to_string(),
            "SLV" => "SLV uniendo los precios de compra".to_string(),
            _ => t.clone(),
        })
        .collect();
    format!(
        "Histórico estimado (data912 no lo tiene): {}, ajustados a las compras y al precio de hoy. ",
        como.join(", ")
    )
}
