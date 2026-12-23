//! Los precios traídos de las APIs (la caché) y los escritos a mano, y de ahí el valor de hoy de cada
//! cosa y el valor en una fecha. Es `App.market.cache` y `web-legacy/js/data/quotes.js` de la web.
//!
//! La caché tiene el mismo formato JSON que guardaba la web, así se puede comparar con ella en los
//! tests. `at` es la hora en que se trajo cada dato, en milisegundos desde 1970 (`Date.now()`).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::cartera::{OpCripto, RefCripto};
use crate::fechas::NaiveDate;

/// Serie diaria ordenada por fecha: `[[fecha, valor], ...]`.
pub type Serie = Vec<(NaiveDate, f64)>;

/// Una serie con la hora en que se trajo (CCL y dólar cripto históricos).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConSerie {
    pub at: i64,
    pub s: Serie,
}

/// Una serie que se pidió desde una fecha (BTC y oro).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SerieDesde {
    pub at: i64,
    pub from: NaiveDate,
    pub s: Serie,
}

/// Un valor de hoy (CCL o dólar cripto), con la fecha que informa la API (puede venir vacía).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValorHoy {
    pub at: i64,
    pub v: f64,
    #[serde(default)]
    pub date: String,
}

/// El precio de BTC ahora y de qué API salió.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BtcHoy {
    pub at: i64,
    pub v: f64,
    pub from: String,
}

/// Precios en vivo de los CEDEARs (data912): precio y variación del día en %.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct EnVivo {
    pub at: i64,
    #[serde(default)]
    pub map: HashMap<String, f64>,
    #[serde(default)]
    pub pct: HashMap<String, f64>,
}

/// Cierres diarios de un CEDEAR. `none`: data912 no tiene su histórico (no es una falla).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Historico {
    pub at: i64,
    pub s: Serie,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub none: bool,
}

/// Variación de BTC en las últimas 24 h, en %.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variacion {
    pub at: i64,
    pub pct: f64,
}

/// Todo lo traído de las APIs. Cada parte puede faltar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Cache {
    #[serde(default)]
    pub ccl: Option<ConSerie>,
    #[serde(default)]
    pub ccl_now: Option<ValorHoy>,
    #[serde(default)]
    pub live: Option<EnVivo>,
    #[serde(default)]
    pub hist: BTreeMap<String, Historico>,
    #[serde(default)]
    pub btc_now: Option<BtcHoy>,
    #[serde(default)]
    pub btc: Option<SerieDesde>,
    #[serde(default)]
    pub cripto: Option<ConSerie>,
    #[serde(default)]
    pub cripto_now: Option<ValorHoy>,
    #[serde(default)]
    pub btc24: Option<Variacion>,
    #[serde(default)]
    pub gold: Option<SerieDesde>,
}

/// Valores escritos a mano cuando una API no responde.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Manual {
    /// Precio de hoy de un CEDEAR, en pesos.
    #[serde(default)]
    pub px: BTreeMap<String, f64>,
    #[serde(default)]
    pub ccl: Option<f64>,
    #[serde(default)]
    pub btc: Option<f64>,
    #[serde(default)]
    pub cripto: Option<f64>,
    /// Cuándo se escribió cada uno ("px:SPY", "ccl", "btc", "cripto"), en ms: un valor escrito a mano
    /// vence cuando la API trae uno de hoy más nuevo (decisión P13).
    #[serde(skip)]
    pub hora: BTreeMap<String, i64>,
}

/// Qué valor de hoy se escribe a mano.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaveManual {
    /// El precio de un CEDEAR.
    Precio(String),
    Ccl,
    Btc,
    Cripto,
}

impl ClaveManual {
    /// Cómo se guarda en la base: "px:SPY", "ccl", "btc", "cripto".
    pub fn texto(&self) -> String {
        match self {
            ClaveManual::Precio(t) => format!("px:{t}"),
            ClaveManual::Ccl => "ccl".into(),
            ClaveManual::Btc => "btc".into(),
            ClaveManual::Cripto => "cripto".into(),
        }
    }

    pub fn leer(s: &str) -> Option<ClaveManual> {
        Some(match s {
            "ccl" => ClaveManual::Ccl,
            "btc" => ClaveManual::Btc,
            "cripto" => ClaveManual::Cripto,
            _ => ClaveManual::Precio(s.strip_prefix("px:")?.to_string()),
        })
    }
}

impl Manual {
    /// Escribe (o borra, con `None` o un valor que no es positivo) un valor a mano.
    pub fn poner(&mut self, clave: &ClaveManual, valor: Option<f64>, ahora: i64) {
        let valor = valor.filter(|v| *v > 0.0);
        match clave {
            ClaveManual::Precio(t) => match valor {
                Some(v) => {
                    self.px.insert(t.clone(), v);
                }
                None => {
                    self.px.remove(t);
                }
            },
            ClaveManual::Ccl => self.ccl = valor,
            ClaveManual::Btc => self.btc = valor,
            ClaveManual::Cripto => self.cripto = valor,
        }
        match valor {
            Some(_) => self.hora.insert(clave.texto(), ahora),
            None => self.hora.remove(&clave.texto()),
        };
    }

    /// Todos los valores escritos a mano: (clave, valor, hora).
    pub fn todos(&self) -> Vec<(ClaveManual, f64, i64)> {
        let hora = |c: &ClaveManual| self.hora.get(&c.texto()).copied().unwrap_or(0);
        let mut out: Vec<(ClaveManual, f64, i64)> = self
            .px
            .iter()
            .map(|(t, v)| {
                let c = ClaveManual::Precio(t.clone());
                let h = hora(&c);
                (c, *v, h)
            })
            .collect();
        for (c, v) in [
            (ClaveManual::Ccl, self.ccl),
            (ClaveManual::Btc, self.btc),
            (ClaveManual::Cripto, self.cripto),
        ] {
            if let Some(v) = v {
                let h = hora(&c);
                out.push((c, v, h));
            }
        }
        out
    }
}

/// De dónde salió un valor de hoy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fuente {
    /// De la API, en vivo.
    Vivo,
    /// El último cierre del histórico de un CEDEAR o de BTC.
    Historico,
    /// El último valor de la serie del CCL o del dólar cripto.
    Serie,
    /// Escrito a mano.
    Manual,
}

impl Fuente {
    /// Como `src` en la web.
    pub fn clave(self) -> &'static str {
        match self {
            Fuente::Vivo => "live",
            Fuente::Historico => "hist",
            Fuente::Serie => "series",
            Fuente::Manual => "manual",
        }
    }
}

/// Un valor de hoy y de dónde salió.
#[derive(Debug, Clone, PartialEq)]
pub struct Cotizacion {
    pub v: f64,
    pub fuente: Fuente,
    /// La fecha del dato, si no es de hoy (o la que informa la API).
    pub fecha: Option<String>,
    /// De qué API salió el precio de BTC en vivo.
    pub de: Option<String>,
}

impl Cotizacion {
    fn nueva(v: f64, fuente: Fuente) -> Cotizacion {
        Cotizacion {
            v,
            fuente,
            fecha: None,
            de: None,
        }
    }
    fn con_fecha(mut self, f: impl Into<String>) -> Cotizacion {
        self.fecha = Some(f.into());
        self
    }
}

/// Última entrada con fecha `<= d` de una serie ordenada (`nearest()`). `None` si `d` es anterior al inicio.
pub fn cercano(serie: &[(NaiveDate, f64)], d: NaiveDate) -> Option<&(NaiveDate, f64)> {
    let i = serie.partition_point(|x| x.0 <= d);
    if i == 0 { None } else { serie.get(i - 1) }
}

fn ultimo(s: &[(NaiveDate, f64)]) -> Option<&(NaiveDate, f64)> {
    s.last()
}

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn positivo(v: Option<f64>) -> Option<f64> {
    v.filter(|x| *x > 0.0)
}

/// La caché y los valores a mano juntos: de acá salen todas las cotizaciones.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mercado {
    pub cache: Cache,
    pub manual: Manual,
}

impl Mercado {
    /// El precio en vivo de un CEDEAR, si figura.
    pub fn vivo(&self, t: &str) -> Option<f64> {
        positivo(self.cache.live.as_ref().and_then(|l| l.map.get(t).copied()))
    }

    /// Precio de hoy de un CEDEAR (`priceNow()`): en vivo, el último cierre o el escrito a mano.
    pub fn precio_hoy(&self, t: &str) -> Option<Cotizacion> {
        if let Some(v) = self.vivo(t) {
            return Some(Cotizacion::nueva(v, Fuente::Vivo));
        }
        if let Some(&(d, v)) = self.cache.hist.get(t).and_then(|h| ultimo(&h.s)) {
            return Some(Cotizacion::nueva(v, Fuente::Historico).con_fecha(iso(d)));
        }
        positivo(self.manual.px.get(t).copied()).map(|v| Cotizacion::nueva(v, Fuente::Manual))
    }

    /// CCL de hoy (`cclNowInfo()`): el escrito a mano, el de hoy de la API o el último de la serie.
    pub fn ccl_hoy(&self) -> Option<Cotizacion> {
        hoy_de(
            self.manual.ccl,
            self.cache.ccl_now.as_ref(),
            self.cache.ccl.as_ref().map(|c| &c.s[..]),
        )
    }

    /// Dólar cripto de hoy (`criptoNowInfo()`).
    pub fn cripto_hoy(&self) -> Option<Cotizacion> {
        hoy_de(
            self.manual.cripto,
            self.cache.cripto_now.as_ref(),
            self.cache.cripto.as_ref().map(|c| &c.s[..]),
        )
    }

    /// Precio de BTC ahora, en dólares (`btcNowInfo()`).
    pub fn btc_hoy(&self) -> Option<Cotizacion> {
        if let Some(v) = positivo(self.manual.btc) {
            return Some(Cotizacion::nueva(v, Fuente::Manual));
        }
        if let Some(b) = self.cache.btc_now.as_ref().filter(|b| b.v > 0.0) {
            let mut c = Cotizacion::nueva(b.v, Fuente::Vivo);
            c.de = Some(b.from.clone());
            return Some(c);
        }
        let &(d, v) = self.cache.btc.as_ref().and_then(|b| ultimo(&b.s))?;
        Some(Cotizacion::nueva(v, Fuente::Historico).con_fecha(iso(d)))
    }

    /// Precio de BTC al cierre de un día (o del último anterior).
    pub fn btc_en(&self, d: NaiveDate) -> Option<f64> {
        self.cache
            .btc
            .as_ref()
            .and_then(|b| cercano(&b.s, d))
            .map(|x| x.1)
    }

    /// Dólar cripto de un día (o del último anterior).
    pub fn cripto_en(&self, d: NaiveDate) -> Option<f64> {
        self.cache
            .cripto
            .as_ref()
            .and_then(|c| cercano(&c.s, d))
            .map(|x| x.1)
    }

    /// CCL de un día (o del último anterior).
    pub fn ccl_en(&self, d: NaiveDate) -> Option<f64> {
        self.cache
            .ccl
            .as_ref()
            .and_then(|c| cercano(&c.s, d))
            .map(|x| x.1)
    }

    /// Dólar con que se convierte una operación de BTC directo (`opRate()`): el cripto de la
    /// operación, o su CCL (si no lo tiene, el CCL de ese día).
    pub fn tasa_op(&self, o: &OpCripto, r: RefCripto) -> Option<f64> {
        match r {
            RefCripto::Cripto => Some(o.cripto),
            RefCripto::Ccl => match o.ccl.filter(|c| *c > 0.0) {
                Some(c) => Some(c),
                None => self.ccl_en(o.fecha),
            },
        }
    }

    /// La serie del CCL, si está.
    pub fn serie_ccl(&self) -> Option<&[(NaiveDate, f64)]> {
        self.cache.ccl.as_ref().map(|c| &c.s[..])
    }

    /// La serie del dólar cripto, si está.
    pub fn serie_cripto(&self) -> Option<&[(NaiveDate, f64)]> {
        self.cache.cripto.as_ref().map(|c| &c.s[..])
    }

    /// La serie de BTC, si está.
    pub fn serie_btc(&self) -> Option<&[(NaiveDate, f64)]> {
        self.cache.btc.as_ref().map(|c| &c.s[..])
    }
}

fn hoy_de(
    manual: Option<f64>,
    api: Option<&ValorHoy>,
    serie: Option<&[(NaiveDate, f64)]>,
) -> Option<Cotizacion> {
    if let Some(v) = positivo(manual) {
        return Some(Cotizacion::nueva(v, Fuente::Manual));
    }
    if let Some(a) = api.filter(|a| a.v > 0.0) {
        return Some(Cotizacion::nueva(a.v, Fuente::Vivo).con_fecha(a.date.clone()));
    }
    let &(d, v) = serie.and_then(ultimo)?;
    Some(Cotizacion::nueva(v, Fuente::Serie).con_fecha(iso(d)))
}
