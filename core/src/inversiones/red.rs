//! Precios desde internet: las APIs, qué hay que pedir según lo que ya está fresco en la caché, y el
//! pedido en paralelo (`web-legacy/js/data/market.js`).
//!
//! Los pedidos van en hilos comunes (decisión P5), uno por dato, como `Promise.allSettled` en la
//! web. Lo que llega se guarda en la caché de a uno, en el hilo que llamó.

use std::time::Duration;

use chrono::DateTime;
use serde_json::Value;

use super::cartera::Cartera;
use super::precios::{
    BtcHoy, Cache, ConSerie, EnVivo, Historico, Mercado, Serie, SerieDesde, ValorHoy, Variacion,
};
use crate::fechas::{NaiveDate, dias};

/// Pide un JSON por GET. Se puede reemplazar en los tests.
pub trait Http: Sync {
    fn json(&self, url: &str) -> Result<Value, String>;
}

/// Internet de verdad, con `ureq` y el cifrado de Windows.
pub struct Red {
    agente: ureq::Agent,
}

impl Red {
    pub fn nueva() -> Red {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::NativeTls)
                    // Los certificados de Windows (los que usa el navegador), no la lista que
                    // trae ureq: con esa, native-tls rechaza sitios que Windows acepta.
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .user_agent(concat!("GestionDinero/", env!("CARGO_PKG_VERSION")))
            .build();
        Red {
            agente: config.into(),
        }
    }
}

impl Default for Red {
    fn default() -> Self {
        Red::nueva()
    }
}

impl Http for Red {
    fn json(&self, url: &str) -> Result<Value, String> {
        let mut r = self.agente.get(url).call().map_err(|e| e.to_string())?;
        let texto = r
            .body_mut()
            .with_config()
            .limit(32 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&texto).map_err(|e| e.to_string())
    }
}

/* ---------- Fuentes ---------- */

const VIVO: &str = "https://data912.com/live/arg_cedears";
const HIST: &str = "https://data912.com/historical/cedears/";
const CCL_SERIE: &str = "https://api.argentinadatos.com/v1/cotizaciones/dolares/contadoconliqui";
const CCL_HOY: &str = "https://dolarapi.com/v1/ambito/dolares/contadoconliqui";
/// Bitcoin: Binance (BTC/USDT) con su espejo público, y CoinGecko de respaldo.
const BINANCE: [&str; 2] = ["https://api.binance.com", "https://data-api.binance.vision"];
const BTC_HOY_CG: &str =
    "https://api.coingecko.com/api/v3/simple/price?ids=bitcoin&vs_currencies=usd";
const BTC_HIST_CG: &str = "https://api.coingecko.com/api/v3/coins/bitcoin/market_chart?vs_currency=usd&days=365&interval=daily";
const CRIPTO_SERIE: &str = "https://api.argentinadatos.com/v1/cotizaciones/dolares/cripto";
const CRIPTO_HOY: &str = "https://dolarapi.com/v1/dolares/cripto";

/// Cuánto dura fresco cada dato, en milisegundos.
pub const HORAS_12: i64 = 12 * 3600 * 1000;
pub const MIN_10: i64 = 10 * 60 * 1000;
pub const MIN_1: i64 = 60 * 1000;
const DIA_MS: i64 = 86_400_000;

fn fresco(at: Option<i64>, ms: i64, ahora: i64) -> bool {
    at.is_some_and(|a| ahora - a < ms)
}

/// Un dato que hay que pedir.
#[derive(Debug, Clone, PartialEq)]
pub enum Pedido {
    Vivo,
    CclHoy,
    Ccl,
    Hist(String),
    BtcHoy,
    Btc24,
    CriptoHoy,
    /// Histórico de BTC desde la primera compra de BTC o IBIT.
    Btc(NaiveDate),
    Cripto,
    /// Histórico del oro desde la primera compra de GLD.
    Oro(NaiveDate),
}

impl Pedido {
    /// Cómo lo nombra el aviso de lo que no se pudo traer.
    pub fn nombre(&self) -> String {
        match self {
            Pedido::Vivo => "precios en vivo".into(),
            Pedido::CclHoy => "CCL de hoy".into(),
            Pedido::Ccl => "CCL histórico".into(),
            Pedido::Hist(t) => format!("histórico de {t}"),
            Pedido::BtcHoy => "precio de BTC".into(),
            Pedido::Btc24 => "variación de BTC".into(),
            Pedido::CriptoHoy => "dólar cripto de hoy".into(),
            Pedido::Btc(_) => "histórico de BTC".into(),
            Pedido::Cripto => "dólar cripto histórico".into(),
            Pedido::Oro(_) => "histórico del oro".into(),
        }
    }
}

/// Lo que hace falta pedir para la cartera (`refreshPrices()`): lo vencido, o todo con `forzar`.
pub fn pendientes(c: &Cartera, cache: &Cache, ahora: i64, forzar: bool) -> Vec<Pedido> {
    let f = |at: Option<i64>, ms| !forzar && fresco(at, ms, ahora);
    let mut out = Vec::new();
    if !f(cache.live.as_ref().map(|x| x.at), MIN_10) {
        out.push(Pedido::Vivo);
    }
    if !f(cache.ccl_now.as_ref().map(|x| x.at), MIN_10) {
        out.push(Pedido::CclHoy);
    }
    let ccl_ok = cache.ccl.as_ref().is_some_and(|x| !x.s.is_empty());
    if !(f(cache.ccl.as_ref().map(|x| x.at), HORAS_12) && ccl_ok) {
        out.push(Pedido::Ccl);
    }
    for t in c.tickers() {
        if !f(cache.hist.get(t).map(|h| h.at), HORAS_12) {
            out.push(Pedido::Hist(t.to_string()));
        }
    }
    if !f(cache.btc_now.as_ref().map(|x| x.at), MIN_1) {
        out.push(Pedido::BtcHoy);
    }
    if !f(cache.btc24.as_ref().map(|x| x.at), MIN_10) {
        out.push(Pedido::Btc24);
    }
    if !f(cache.cripto_now.as_ref().map(|x| x.at), MIN_10) {
        out.push(Pedido::CriptoHoy);
    }
    if let Some(desde) = c.btc_desde() {
        let btc_ok = cache.btc.as_ref().is_some_and(|b| b.from <= desde);
        if !(btc_ok && f(cache.btc.as_ref().map(|x| x.at), HORAS_12)) {
            out.push(Pedido::Btc(desde));
        }
        let cripto_ok = cache.cripto.as_ref().is_some_and(|x| !x.s.is_empty());
        if !(cripto_ok && f(cache.cripto.as_ref().map(|x| x.at), HORAS_12)) {
            out.push(Pedido::Cripto);
        }
    }
    if let Some(desde) = c.primera_de("GLD") {
        let oro_ok = cache.gold.as_ref().is_some_and(|g| g.from <= desde);
        if !(oro_ok && f(cache.gold.as_ref().map(|x| x.at), HORAS_12)) {
            out.push(Pedido::Oro(desde));
        }
    }
    out
}

/// Lo que trajo un pedido.
#[derive(Debug, Clone, PartialEq)]
pub enum Dato {
    Vivo(EnVivo),
    CclHoy(ValorHoy),
    Ccl(ConSerie),
    Hist(String, Historico),
    BtcHoy(BtcHoy),
    Btc24(Variacion),
    CriptoHoy(ValorHoy),
    Btc(SerieDesde),
    Cripto(ConSerie),
    Oro(SerieDesde),
}

/* ---------- Lectura de las respuestas ---------- */

/// Como `Number(v)` en la web: números y textos con números ("123.45"). Nulo o vacío, 0.
fn num(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => Some(0.0),
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if s.trim().is_empty() => Some(0.0),
        Some(Value::String(s)) => s.trim().parse().ok(),
        Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

fn positivo(v: Option<&Value>) -> Result<f64, String> {
    num(v).filter(|x| *x > 0.0).ok_or_else(|| "sin dato".into())
}

/// Los primeros 10 caracteres como fecha (`String(x).slice(0, 10)`).
fn fecha10(v: Option<&Value>) -> Option<NaiveDate> {
    let s = match v? {
        Value::String(s) => s.as_str(),
        _ => return None,
    };
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}

fn fecha_ms(ms: i64) -> Option<NaiveDate> {
    DateTime::from_timestamp_millis(ms).map(|d| d.date_naive())
}

fn ordenar(mut s: Serie) -> Serie {
    s.sort_by_key(|x| x.0);
    s
}

/// Precios en vivo de data912: el último operado, o el promedio de compra y venta.
pub fn leer_vivo(v: &Value, ahora: i64) -> EnVivo {
    let mut out = EnVivo {
        at: ahora,
        ..Default::default()
    };
    for r in v.as_array().into_iter().flatten() {
        let Some(sym) = r
            .get("symbol")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let sym = sym.to_uppercase();
        let c = num(r.get("c")).unwrap_or(0.0);
        let p = if c > 0.0 {
            c
        } else {
            let (b, a) = (
                num(r.get("px_bid")).unwrap_or(0.0),
                num(r.get("px_ask")).unwrap_or(0.0),
            );
            if b > 0.0 && a > 0.0 {
                (b + a) / 2.0
            } else {
                0.0
            }
        };
        if p > 0.0 {
            out.map.insert(sym.clone(), p);
        }
        let pct = r.get("pct_change");
        let vacio = matches!(pct, None | Some(Value::Null))
            || matches!(pct, Some(Value::String(s)) if s.is_empty());
        if let Some(x) = num(pct).filter(|x| x.is_finite() && !vacio) {
            out.pct.insert(sym, x);
        }
    }
    out
}

/// Cierres diarios de data912. Para los CEDEARs que no tiene contesta `{"Error": ...}`: no es una
/// falla, queda marcado como sin histórico.
pub fn leer_hist(v: &Value, ahora: i64) -> Result<Historico, String> {
    if v.get("Error").is_some() && !v.is_array() {
        return Ok(Historico {
            at: ahora,
            s: Vec::new(),
            none: true,
        });
    }
    let s: Serie = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let d = fecha10(r.get("date"))?;
            let c = r.get("c").and_then(Value::as_f64).filter(|c| *c > 0.0)?;
            Some((d, c))
        })
        .collect();
    if s.is_empty() {
        return Err("sin datos".into());
    }
    Ok(Historico {
        at: ahora,
        s: ordenar(s),
        none: false,
    })
}

/// Una serie de ArgentinaDatos: la venta de cada día (o la compra, si no hay venta).
pub fn leer_serie_dolar(v: &Value, ahora: i64) -> Result<ConSerie, String> {
    let s: Serie = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let d = fecha10(r.get("fecha"))?;
            let venta = r.get("venta").and_then(Value::as_f64).unwrap_or(0.0);
            let x = if venta > 0.0 {
                venta
            } else {
                r.get("compra").and_then(Value::as_f64)?
            };
            (x > 0.0).then_some((d, x))
        })
        .collect();
    if s.is_empty() {
        return Err("sin datos".into());
    }
    Ok(ConSerie {
        at: ahora,
        s: ordenar(s),
    })
}

/// Un dólar de hoy de DolarApi.
pub fn leer_dolar_hoy(v: &Value, ahora: i64) -> Result<ValorHoy, String> {
    let venta = num(v.get("venta")).unwrap_or(0.0);
    let x = if venta > 0.0 {
        venta
    } else {
        num(v.get("compra")).unwrap_or(0.0)
    };
    if x <= 0.0 {
        return Err("sin dato".into());
    }
    let date = v
        .get("fechaActualizacion")
        .and_then(Value::as_str)
        .map(|s| s.chars().take(10).collect())
        .unwrap_or_default();
    Ok(ValorHoy {
        at: ahora,
        v: x,
        date,
    })
}

/// Prueba cada fuente en orden hasta que una devuelva un dato válido (`tryEach()`).
fn probar<T>(fuentes: &[&dyn Fn() -> Result<T, String>]) -> Result<T, String> {
    let mut error = "sin fuentes".to_string();
    for f in fuentes {
        match f() {
            Ok(x) => return Ok(x),
            Err(e) => error = e,
        }
    }
    Err(error)
}

/// Velas diarias de Binance desde `inicio` (ms), de a 1000: (día, cierre).
fn velas(http: &dyn Http, base: &str, inicio: i64, simbolo: &str) -> Result<Serie, String> {
    let mut out = Vec::new();
    let mut desde = inicio;
    loop {
        let v = http.json(&format!(
            "{base}/api/v3/klines?symbol={simbolo}&interval=1d&limit=1000&startTime={desde}"
        ))?;
        let filas = v.as_array().ok_or("formato")?;
        for k in filas {
            let ms = k.get(0).and_then(Value::as_i64).ok_or("formato")?;
            let d = fecha_ms(ms).ok_or("formato")?;
            out.push((d, num(k.get(4)).unwrap_or(f64::NAN)));
        }
        if filas.len() < 1000 {
            return Ok(out);
        }
        let ultimo = filas[filas.len() - 1]
            .get(0)
            .and_then(Value::as_i64)
            .ok_or("formato")?;
        desde = ultimo + DIA_MS;
    }
}

/// Medianoche (UTC) de `d` menos 7 días, en ms: desde ahí se piden las velas.
fn inicio_velas(d: NaiveDate) -> i64 {
    dias(d, -7)
        .and_hms_opt(0, 0, 0)
        .expect("medianoche")
        .and_utc()
        .timestamp_millis()
}

/// Hace un pedido.
pub fn pedir(p: &Pedido, http: &dyn Http, ahora: i64) -> Result<Dato, String> {
    match p {
        Pedido::Vivo => Ok(Dato::Vivo(leer_vivo(&http.json(VIVO)?, ahora))),
        Pedido::CclHoy => leer_dolar_hoy(&http.json(CCL_HOY)?, ahora).map(Dato::CclHoy),
        Pedido::Ccl => leer_serie_dolar(&http.json(CCL_SERIE)?, ahora).map(Dato::Ccl),
        Pedido::Hist(t) => {
            let url = format!("{HIST}{}", codificar(t));
            leer_hist(&http.json(&url)?, ahora).map(|h| Dato::Hist(t.clone(), h))
        }
        Pedido::CriptoHoy => leer_dolar_hoy(&http.json(CRIPTO_HOY)?, ahora).map(Dato::CriptoHoy),
        Pedido::Cripto => leer_serie_dolar(&http.json(CRIPTO_SERIE)?, ahora).map(Dato::Cripto),
        Pedido::BtcHoy => {
            let binance = |b: &'static str| {
                move || -> Result<(f64, &'static str), String> {
                    let v = http.json(&format!("{b}/api/v3/ticker/price?symbol=BTCUSDT"))?;
                    Ok((positivo(v.get("price"))?, "Binance"))
                }
            };
            let (b0, b1) = (binance(BINANCE[0]), binance(BINANCE[1]));
            let cg = || -> Result<(f64, &'static str), String> {
                let v = http.json(BTC_HOY_CG)?;
                Ok((
                    positivo(v.get("bitcoin").and_then(|b| b.get("usd")))?,
                    "CoinGecko",
                ))
            };
            let (v, de) = probar(&[&b0, &b1, &cg])?;
            Ok(Dato::BtcHoy(BtcHoy {
                at: ahora,
                v,
                from: de.into(),
            }))
        }
        Pedido::Btc24 => {
            let finito = |x: Option<f64>| x.filter(|x| x.is_finite()).ok_or("sin dato".to_string());
            let binance = |b: &'static str| {
                move || -> Result<f64, String> {
                    let v = http.json(&format!("{b}/api/v3/ticker/24hr?symbol=BTCUSDT"))?;
                    finito(num(v.get("priceChangePercent")))
                }
            };
            let (b0, b1) = (binance(BINANCE[0]), binance(BINANCE[1]));
            let cg = || -> Result<f64, String> {
                let v = http.json(&format!("{BTC_HOY_CG}&include_24hr_change=true"))?;
                finito(num(v.get("bitcoin").and_then(|b| b.get("usd_24h_change"))))
            };
            let pct = probar(&[&b0, &b1, &cg])?;
            Ok(Dato::Btc24(Variacion { at: ahora, pct }))
        }
        Pedido::Btc(desde) => {
            let inicio = inicio_velas(*desde);
            let b0 = || velas(http, BINANCE[0], inicio, "BTCUSDT");
            let b1 = || velas(http, BINANCE[1], inicio, "BTCUSDT");
            let cg = || -> Result<Serie, String> {
                let v = http.json(BTC_HIST_CG)?;
                Ok(v.get("prices")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|x| {
                        let d = fecha_ms(x.get(0)?.as_f64()? as i64)?;
                        Some((d, num(x.get(1)).unwrap_or(f64::NAN)))
                    })
                    .collect())
            };
            let filas = probar(&[&b0, &b1, &cg])?;
            // Un valor por día (el último que vino), ordenados.
            let mut por_dia: std::collections::BTreeMap<NaiveDate, f64> = Default::default();
            for (d, x) in filas {
                if x > 0.0 {
                    por_dia.insert(d, x);
                }
            }
            if por_dia.is_empty() {
                return Err("sin datos".into());
            }
            Ok(Dato::Btc(SerieDesde {
                at: ahora,
                from: *desde,
                s: por_dia.into_iter().collect(),
            }))
        }
        Pedido::Oro(desde) => {
            // Oro: PAXG/USDT en Binance (1 PAXG = 1 onza troy).
            let inicio = inicio_velas(*desde);
            let b0 = || velas(http, BINANCE[0], inicio, "PAXGUSDT");
            let b1 = || velas(http, BINANCE[1], inicio, "PAXGUSDT");
            let s: Serie = probar(&[&b0, &b1])?
                .into_iter()
                .filter(|x| x.1 > 0.0)
                .collect();
            if s.is_empty() {
                return Err("sin datos".into());
            }
            Ok(Dato::Oro(SerieDesde {
                at: ahora,
                from: *desde,
                s,
            }))
        }
    }
}

/// Un ticker en una URL (`encodeURIComponent`): letras, números, `.` y `-` quedan igual.
fn codificar(t: &str) -> String {
    t.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'!' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Guarda lo que llegó en la caché. Un valor escrito a mano vence cuando la API trae el de hoy
/// (decisión P13): el CCL o el dólar cripto de hoy, el precio de BTC ahora, o el precio en vivo de
/// un CEDEAR. Una serie histórica no lo vence (su último valor es de otro día).
pub fn guardar(m: &mut Mercado, d: Dato) {
    let manual_viejo = |hora: Option<&i64>, at: i64| hora.is_none_or(|h| *h < at);
    match d {
        Dato::Vivo(x) => {
            m.manual.px.retain(|t, _| {
                !(x.map.contains_key(t)
                    && manual_viejo(m.manual.hora.get(&format!("px:{t}")), x.at))
            });
            m.cache.live = Some(x);
        }
        Dato::CclHoy(x) => {
            if manual_viejo(m.manual.hora.get("ccl"), x.at) {
                m.manual.ccl = None;
            }
            m.cache.ccl_now = Some(x);
        }
        Dato::Ccl(x) => m.cache.ccl = Some(x),
        Dato::Hist(t, x) => {
            m.cache.hist.insert(t, x);
        }
        Dato::BtcHoy(x) => {
            if manual_viejo(m.manual.hora.get("btc"), x.at) {
                m.manual.btc = None;
            }
            m.cache.btc_now = Some(x);
        }
        Dato::Btc24(x) => m.cache.btc24 = Some(x),
        Dato::CriptoHoy(x) => {
            if manual_viejo(m.manual.hora.get("cripto"), x.at) {
                m.manual.cripto = None;
            }
            m.cache.cripto_now = Some(x);
        }
        Dato::Btc(x) => m.cache.btc = Some(x),
        Dato::Cripto(x) => m.cache.cripto = Some(x),
        Dato::Oro(x) => m.cache.gold = Some(x),
    }
    m.manual.hora.retain(|k, _| match k.as_str() {
        "ccl" => m.manual.ccl.is_some(),
        "btc" => m.manual.btc.is_some(),
        "cripto" => m.manual.cripto.is_some(),
        _ => k
            .strip_prefix("px:")
            .is_some_and(|t| m.manual.px.contains_key(t)),
    });
}

/// Lo que hace falta para completar el precio y el CCL de una operación de CEDEARs en una fecha
/// (`priceOn()` y `cclOn()` de la web): lo que falta o está vencido.
pub fn para_cedear(
    cache: &Cache,
    t: &str,
    d: NaiveDate,
    hoy: NaiveDate,
    ahora: i64,
) -> Vec<Pedido> {
    let mut out = Vec::new();
    if d >= hoy {
        if !fresco(cache.live.as_ref().map(|x| x.at), MIN_10, ahora) {
            out.push(Pedido::Vivo);
        }
    } else if !fresco(cache.hist.get(t).map(|h| h.at), HORAS_12, ahora) {
        out.push(Pedido::Hist(t.to_string()));
    }
    out.extend(para_ccl(cache, d, hoy, ahora));
    out
}

/// Lo que hace falta para completar una operación de BTC en una fecha (`btcOn()`, `criptoOn()` y
/// `cclOn()`). `desde`: desde cuándo hace falta el histórico de BTC para la cartera.
pub fn para_cripto(
    cache: &Cache,
    desde: Option<NaiveDate>,
    d: NaiveDate,
    hoy: NaiveDate,
    ahora: i64,
) -> Vec<Pedido> {
    let mut out = Vec::new();
    if d >= hoy {
        if !fresco(cache.btc_now.as_ref().map(|x| x.at), MIN_1, ahora) {
            out.push(Pedido::BtcHoy);
        }
    } else {
        let desde = desde.map_or(d, |x| x.min(d));
        let cubre = cache.btc.as_ref().is_some_and(|b| b.from <= desde);
        if !(cubre && fresco(cache.btc.as_ref().map(|x| x.at), HORAS_12, ahora)) {
            out.push(Pedido::Btc(desde));
        }
    }
    let cripto_ok = cache.cripto.as_ref().is_some_and(|x| !x.s.is_empty());
    if !(cripto_ok && fresco(cache.cripto.as_ref().map(|x| x.at), HORAS_12, ahora)) {
        out.push(Pedido::Cripto);
    }
    if d >= hoy && !fresco(cache.cripto_now.as_ref().map(|x| x.at), MIN_10, ahora) {
        out.push(Pedido::CriptoHoy);
    }
    out.extend(para_ccl(cache, d, hoy, ahora));
    out
}

/// El CCL de una fecha: la serie, y el de hoy si la fecha es hoy.
fn para_ccl(cache: &Cache, d: NaiveDate, hoy: NaiveDate, ahora: i64) -> Vec<Pedido> {
    let mut out = Vec::new();
    let ccl_ok = cache.ccl.as_ref().is_some_and(|x| !x.s.is_empty());
    if !(ccl_ok && fresco(cache.ccl.as_ref().map(|x| x.at), HORAS_12, ahora)) {
        out.push(Pedido::Ccl);
    }
    if d >= hoy && !fresco(cache.ccl_now.as_ref().map(|x| x.at), MIN_10, ahora) {
        out.push(Pedido::CclHoy);
    }
    out
}

/// Pide todo lo pendiente en paralelo y lo guarda. Devuelve lo que llegó (para guardarlo en la base)
/// y los nombres de lo que no se pudo traer.
pub fn actualizar(
    m: &mut Mercado,
    c: &Cartera,
    http: &dyn Http,
    ahora: i64,
    forzar: bool,
) -> (Vec<Dato>, Vec<String>) {
    let pedidos = pendientes(c, &m.cache, ahora, forzar);
    let (llegaron, fallaron) = pedir_todos(&pedidos, http, ahora);
    for d in &llegaron {
        guardar(m, d.clone());
    }
    (llegaron, fallaron)
}

/// Pide estos datos en paralelo, sin guardarlos. Devuelve lo que llegó y los nombres de lo que no
/// se pudo traer.
pub fn pedir_todos(pedidos: &[Pedido], http: &dyn Http, ahora: i64) -> (Vec<Dato>, Vec<String>) {
    let resultados: Vec<Result<Dato, String>> = std::thread::scope(|s| {
        let hilos: Vec<_> = pedidos
            .iter()
            .map(|p| s.spawn(move || pedir(p, http, ahora)))
            .collect();
        hilos
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err("falló el pedido".into())))
            .collect()
    });
    let mut llegaron = Vec::new();
    let mut fallaron = Vec::new();
    for (p, r) in pedidos.iter().zip(resultados) {
        match r {
            Ok(d) => llegaron.push(d),
            Err(_) => fallaron.push(p.nombre()),
        }
    }
    (llegaron, fallaron)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use serde_json::json;

    use super::*;
    use crate::inversiones::cache_db::CacheDb;
    use crate::inversiones::cartera::{OpCedear, OpCripto};
    use crate::inversiones::precios::ClaveManual;

    /// Internet de mentira: respuestas por URL (las que no están fallan) y registro de lo pedido.
    #[derive(Default)]
    struct Falsa {
        respuestas: HashMap<String, Value>,
        pedidas: Mutex<Vec<String>>,
    }

    impl Falsa {
        fn con(mut self, url: &str, v: Value) -> Falsa {
            self.respuestas.insert(url.to_string(), v);
            self
        }
    }

    impl Http for Falsa {
        fn json(&self, url: &str) -> Result<Value, String> {
            self.pedidas.lock().unwrap().push(url.to_string());
            self.respuestas
                .get(url)
                .cloned()
                .ok_or_else(|| "HTTP 500".to_string())
        }
    }

    fn f(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn cartera() -> Cartera {
        let op = |t: &str, d: &str| OpCedear {
            id: t.into(),
            fecha: f(d),
            compra: true,
            ticker: t.into(),
            qty: 1.0,
            precio_ars: 1000.0,
            ccl: 1000.0,
        };
        Cartera {
            ops: vec![op("SPY", "2025-01-06"), op("GLD", "2025-02-10")],
            cripto: vec![OpCripto {
                id: "c1".into(),
                fecha: f("2025-03-10"),
                compra: true,
                qty: 0.001,
                ars: 100000.0,
                cripto: 1200.0,
                ccl: None,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn pide_solo_lo_vencido() {
        let c = cartera();
        let ahora = 1_000_000_000_000;
        let todo = pendientes(&c, &Cache::default(), ahora, false);
        assert_eq!(
            todo,
            vec![
                Pedido::Vivo,
                Pedido::CclHoy,
                Pedido::Ccl,
                Pedido::Hist("SPY".into()),
                Pedido::Hist("GLD".into()),
                Pedido::BtcHoy,
                Pedido::Btc24,
                Pedido::CriptoHoy,
                // Desde la primera compra de BTC; el oro, desde la de GLD.
                Pedido::Btc(f("2025-03-10")),
                Pedido::Cripto,
                Pedido::Oro(f("2025-02-10")),
            ]
        );

        // Todo recién traído: no se pide nada, salvo con "forzar".
        let mut m = Mercado::default();
        let s = vec![(f("2025-03-10"), 1.0)];
        for d in [
            Dato::Vivo(EnVivo {
                at: ahora,
                ..Default::default()
            }),
            Dato::CclHoy(ValorHoy {
                at: ahora,
                v: 1.0,
                date: String::new(),
            }),
            Dato::Ccl(ConSerie {
                at: ahora,
                s: s.clone(),
            }),
            Dato::Hist(
                "SPY".into(),
                Historico {
                    at: ahora,
                    s: s.clone(),
                    none: false,
                },
            ),
            Dato::Hist(
                "GLD".into(),
                Historico {
                    at: ahora,
                    s: Vec::new(),
                    none: true,
                },
            ),
            Dato::BtcHoy(BtcHoy {
                at: ahora,
                v: 1.0,
                from: "Binance".into(),
            }),
            Dato::Btc24(Variacion {
                at: ahora,
                pct: 1.0,
            }),
            Dato::CriptoHoy(ValorHoy {
                at: ahora,
                v: 1.0,
                date: String::new(),
            }),
            Dato::Btc(SerieDesde {
                at: ahora,
                from: f("2025-03-10"),
                s: s.clone(),
            }),
            Dato::Cripto(ConSerie {
                at: ahora,
                s: s.clone(),
            }),
            Dato::Oro(SerieDesde {
                at: ahora,
                from: f("2025-02-10"),
                s: s.clone(),
            }),
        ] {
            guardar(&mut m, d);
        }
        assert!(pendientes(&c, &m.cache, ahora + 30_000, false).is_empty());
        assert_eq!(pendientes(&c, &m.cache, ahora, true).len(), todo.len());

        // Al minuto vence el precio de BTC; a los 10, los valores de hoy; a las 12 h, los históricos.
        assert_eq!(
            pendientes(&c, &m.cache, ahora + MIN_1, false),
            vec![Pedido::BtcHoy]
        );
        assert_eq!(pendientes(&c, &m.cache, ahora + MIN_10, false).len(), 5);
        assert_eq!(
            pendientes(&c, &m.cache, ahora + HORAS_12, false).len(),
            todo.len()
        );

        // Una serie de BTC que empieza después de la primera compra se vuelve a pedir.
        m.cache.btc.as_mut().unwrap().from = f("2025-04-01");
        assert_eq!(
            pendientes(&c, &m.cache, ahora + 30_000, false),
            vec![Pedido::Btc(f("2025-03-10"))]
        );
    }

    #[test]
    fn lee_las_respuestas_como_la_web() {
        let v = leer_vivo(
            &json!([
                { "symbol": "spy", "c": 50000, "pct_change": "1.5" },
                { "symbol": "QQQ", "c": 0, "px_bid": 100, "px_ask": 110, "pct_change": null },
                { "symbol": "KO", "c": 0, "px_bid": 0, "px_ask": 10, "pct_change": "" },
                { "c": 5 }
            ]),
            7,
        );
        assert_eq!(v.map.get("SPY"), Some(&50000.0));
        assert_eq!(v.map.get("QQQ"), Some(&105.0));
        assert!(!v.map.contains_key("KO"));
        assert_eq!(v.pct.get("SPY"), Some(&1.5));
        assert!(!v.pct.contains_key("QQQ") && !v.pct.contains_key("KO"));

        // data912 sin histórico de un CEDEAR: no es una falla.
        let h = leer_hist(&json!({ "Error": "no data" }), 7).unwrap();
        assert!(h.none && h.s.is_empty());
        let h = leer_hist(
            &json!([{ "date": "2025-01-03T00:00:00", "c": 2 }, { "date": "2025-01-02", "c": 1 }, { "date": "x", "c": 3 }]),
            7,
        )
        .unwrap();
        assert_eq!(h.s, vec![(f("2025-01-02"), 1.0), (f("2025-01-03"), 2.0)]);
        assert!(leer_hist(&json!([]), 7).is_err());

        let s = leer_serie_dolar(
            &json!([{ "fecha": "2025-01-03", "compra": 1100, "venta": 0 }, { "fecha": "2025-01-02", "compra": 1, "venta": 1150 }]),
            7,
        )
        .unwrap();
        assert_eq!(
            s.s,
            vec![(f("2025-01-02"), 1150.0), (f("2025-01-03"), 1100.0)]
        );

        let h = leer_dolar_hoy(
            &json!({ "compra": 1200, "venta": 1250, "fechaActualizacion": "2026-03-18T15:00:00.000Z" }),
            7,
        )
        .unwrap();
        assert_eq!((h.v, h.date.as_str()), (1250.0, "2026-03-18"));
        assert!(leer_dolar_hoy(&json!({ "compra": 0, "venta": null }), 7).is_err());
    }

    #[test]
    fn btc_prueba_binance_su_espejo_y_coingecko() {
        let url = |b: &str| format!("{b}/api/v3/ticker/price?symbol=BTCUSDT");
        // Binance no responde: se usa el espejo.
        let http = Falsa::default().con(&url(BINANCE[1]), json!({ "price": "95000.5" }));
        let Ok(Dato::BtcHoy(b)) = pedir(&Pedido::BtcHoy, &http, 7) else {
            panic!()
        };
        assert_eq!((b.v, b.from.as_str()), (95000.5, "Binance"));
        // Ninguno de los dos: CoinGecko.
        let http = Falsa::default().con(BTC_HOY_CG, json!({ "bitcoin": { "usd": 94000 } }));
        let Ok(Dato::BtcHoy(b)) = pedir(&Pedido::BtcHoy, &http, 7) else {
            panic!()
        };
        assert_eq!((b.v, b.from.as_str()), (94000.0, "CoinGecko"));
        assert!(pedir(&Pedido::BtcHoy, &Falsa::default(), 7).is_err());
    }

    #[test]
    fn las_velas_se_piden_de_a_1000() {
        let desde = f("2023-01-08");
        let inicio = inicio_velas(desde);
        let vela = |ms: i64, c: &str| json!([ms, "0", "0", "0", c]);
        let primera: Vec<Value> = (0..1000)
            .map(|i| vela(inicio + i * DIA_MS, "100"))
            .collect();
        let siguiente = inicio + 1000 * DIA_MS;
        let url = |st: i64| {
            format!(
                "{}/api/v3/klines?symbol=BTCUSDT&interval=1d&limit=1000&startTime={st}",
                BINANCE[0]
            )
        };
        let http = Falsa::default()
            .con(&url(inicio), Value::Array(primera))
            .con(
                &url(siguiente),
                json!([vela(siguiente, "200"), vela(siguiente, "0")]),
            );
        let Ok(Dato::Btc(b)) = pedir(&Pedido::Btc(desde), &http, 7) else {
            panic!()
        };
        // 7 días antes de la primera compra, y sin los cierres en 0.
        assert_eq!(b.s[0].0, f("2023-01-01"));
        assert_eq!(b.s.len(), 1001);
        assert_eq!(
            b.s[1000],
            (f("2023-01-01") + chrono::Days::new(1000), 200.0)
        );
        assert_eq!(b.from, desde);
    }

    #[test]
    fn lo_escrito_a_mano_vence_con_el_valor_de_hoy_de_la_api() {
        let mut m = Mercado::default();
        m.manual.poner(&ClaveManual::Ccl, Some(1500.0), 100);
        m.manual
            .poner(&ClaveManual::Precio("SLV".into()), Some(27000.0), 100);
        m.manual.poner(&ClaveManual::Btc, Some(90000.0), 100);

        // Lo que se pidió antes de escribirlo no lo pisa.
        guardar(
            &mut m,
            Dato::CclHoy(ValorHoy {
                at: 50,
                v: 1400.0,
                date: String::new(),
            }),
        );
        assert_eq!(m.manual.ccl, Some(1500.0));
        // Una serie histórica tampoco (su último valor es de otro día).
        guardar(
            &mut m,
            Dato::Ccl(ConSerie {
                at: 200,
                s: vec![(f("2025-01-02"), 1.0)],
            }),
        );
        assert_eq!(m.ccl_hoy().unwrap().v, 1500.0);
        // El CCL de hoy, traído después, sí.
        guardar(
            &mut m,
            Dato::CclHoy(ValorHoy {
                at: 200,
                v: 1400.0,
                date: String::new(),
            }),
        );
        assert_eq!(m.manual.ccl, None);
        assert_eq!(m.ccl_hoy().unwrap().v, 1400.0);

        // Un precio en vivo que no trae SLV no lo vence; uno que lo trae, sí.
        let mut vivo = EnVivo {
            at: 200,
            ..Default::default()
        };
        vivo.map.insert("SPY".into(), 50000.0);
        guardar(&mut m, Dato::Vivo(vivo.clone()));
        assert_eq!(m.manual.px.get("SLV"), Some(&27000.0));
        vivo.map.insert("SLV".into(), 28000.0);
        guardar(&mut m, Dato::Vivo(vivo));
        assert!(m.manual.px.is_empty());
        assert_eq!(m.manual.btc, Some(90000.0));
        assert_eq!(m.manual.hora.keys().collect::<Vec<_>>(), vec!["btc"]);
    }

    #[test]
    fn actualizar_dice_que_no_se_pudo_traer_y_cache_db_lo_guarda() {
        let c = Cartera {
            ops: vec![OpCedear {
                id: "x".into(),
                fecha: f("2025-01-06"),
                compra: true,
                ticker: "SPY".into(),
                qty: 1.0,
                precio_ars: 1.0,
                ccl: 1.0,
            }],
            ..Default::default()
        };
        let http = Falsa::default()
            .con(VIVO, json!([{ "symbol": "SPY", "c": 50000 }]))
            .con(
                &format!("{HIST}SPY"),
                json!([{ "date": "2026-03-17", "c": 49000 }]),
            )
            .con(CCL_HOY, json!({ "venta": 1450 }));
        let mut m = Mercado::default();
        m.manual.poner(&ClaveManual::Cripto, Some(1480.0), 1);
        let (llegaron, fallaron) = actualizar(&mut m, &c, &http, 1000, false);
        assert_eq!(llegaron.len(), 3);
        assert_eq!(
            fallaron,
            vec![
                "CCL histórico",
                "precio de BTC",
                "variación de BTC",
                "dólar cripto de hoy"
            ]
        );
        assert_eq!(m.precio_hoy("SPY").unwrap().v, 50000.0);

        let mut db = CacheDb::en_memoria().unwrap();
        db.guardar(&llegaron).unwrap();
        db.guardar_manual(&m).unwrap();
        let leido = db.leer().unwrap();
        assert_eq!(leido, m);
        // Lo que se guarda pisa lo anterior.
        let (llegaron, _) = actualizar(&mut m, &c, &http, 1000 + HORAS_12, true);
        db.guardar(&llegaron).unwrap();
        assert_eq!(db.leer().unwrap().cache, m.cache);
    }
}
