//! Lo escrito en las ventanas de Inversiones: validarlo con los mensajes de la web
//! (`views/cedears.js`, `views/bitcoin.js`, `views/splits.js` y `views/aportes.js`) y los valores
//! de una fecha que completan el formulario solos (`priceOn()`, `cclOn()`, `btcOn()` y `criptoOn()`
//! de `data/quotes.js`), con el texto de dónde salió cada uno (decisión F4c-3).

use super::cartera::{Cartera, OpCedear, OpCripto, Split};
use super::historia::Historia;
use super::precios::{Mercado, Serie, cercano};
use crate::dinero::{leer_numero, numero};
use crate::fechas::{NaiveDate, fecha_ar};

/// Como `TICKER_RE` de la web: mayúsculas, números, punto y guion, hasta 10.
pub fn ticker_valido(t: &str) -> bool {
    (1..=10).contains(&t.len())
        && t.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
}

/// El ticker como se guarda: sin espacios y en mayúsculas.
pub fn ticker(texto: &str) -> String {
    texto.trim().to_uppercase()
}

/// Una cantidad de BTC (`parseBtc()`): "0,0015" o "0.0015", sin separador de miles.
pub fn leer_btc(texto: &str) -> Option<f64> {
    let s: String = texto
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .replacen(',', ".", 1);
    let (entera, dec) = s.split_once('.').unwrap_or(("", &s));
    let ok = !dec.is_empty()
        && dec.bytes().all(|b| b.is_ascii_digit())
        && entera.bytes().all(|b| b.is_ascii_digit());
    if !ok {
        return None;
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn positivo(texto: &str) -> Option<f64> {
    leer_numero(texto).filter(|n| *n > 0.0)
}

fn fecha_valida(fecha: Option<NaiveDate>, hoy: NaiveDate) -> Result<NaiveDate, String> {
    fecha
        .filter(|d| *d <= hoy)
        .ok_or_else(|| "Elegir una fecha que no sea futura.".to_string())
}

/// Lo escrito para una operación de CEDEARs.
pub struct BorradorCedear<'a> {
    pub compra: bool,
    pub fecha: Option<NaiveDate>,
    pub ticker: &'a str,
    pub qty: &'a str,
    pub precio: &'a str,
    pub ccl: &'a str,
}

pub fn validar_cedear(b: &BorradorCedear, hoy: NaiveDate, id: String) -> Result<OpCedear, String> {
    let fecha = fecha_valida(b.fecha, hoy)?;
    let t = ticker(b.ticker);
    if !ticker_valido(&t) {
        return Err("Ingresar el ticker, por ejemplo AAPL.".into());
    }
    let qty = leer_numero(b.qty)
        .filter(|q| *q > 0.0 && q.fract() == 0.0)
        .ok_or("La cantidad tiene que ser un entero mayor a cero.")?;
    let precio_ars = positivo(b.precio).ok_or("Falta el precio en pesos.")?;
    let ccl = positivo(b.ccl).ok_or("Falta el CCL de esa fecha.")?;
    Ok(OpCedear {
        id,
        fecha,
        compra: b.compra,
        ticker: t,
        qty,
        precio_ars,
        ccl,
    })
}

/// Lo escrito para una operación de BTC directo.
pub struct BorradorCripto<'a> {
    pub compra: bool,
    pub fecha: Option<NaiveDate>,
    pub qty: &'a str,
    pub ars: &'a str,
    pub cripto: &'a str,
    pub ccl: &'a str,
}

pub fn validar_cripto(b: &BorradorCripto, hoy: NaiveDate, id: String) -> Result<OpCripto, String> {
    let fecha = fecha_valida(b.fecha, hoy)?;
    let qty = leer_btc(b.qty)
        .filter(|q| *q > 0.0)
        .ok_or("Ingresar la cantidad de BTC, por ejemplo 0,0015.")?;
    let ars = positivo(b.ars).ok_or(if b.compra {
        "Faltan los pesos pagados."
    } else {
        "Faltan los pesos cobrados."
    })?;
    let cripto = positivo(b.cripto).ok_or("Falta el dólar cripto de esa fecha.")?;
    Ok(OpCripto {
        id,
        fecha,
        compra: b.compra,
        qty,
        ars,
        cripto,
        ccl: positivo(b.ccl),
    })
}

/// Un cambio de ratio escrito a mano.
pub fn validar_split(
    t: &str,
    fecha: Option<NaiveDate>,
    factor: &str,
    hoy: NaiveDate,
    id: String,
) -> Result<Split, String> {
    let t = ticker(t);
    if !ticker_valido(&t) {
        return Err("Ingresar el ticker.".into());
    }
    let fecha = fecha
        .filter(|d| *d <= hoy)
        .ok_or("Elegir la fecha del cambio (no puede ser futura).")?;
    let factor = positivo(factor)
        .filter(|f| *f != 1.0)
        .ok_or("Ingresar cuántos CEDEARs nuevos se reciben por cada uno, por ejemplo 2.")?;
    Ok(Split {
        id,
        ticker: t,
        fecha,
        factor,
    })
}

/// Un mes escrito como "02/2026" (o "2/2026") → "2026-02".
pub fn leer_mes(texto: &str) -> Option<String> {
    let (m, a) = texto.trim().split_once('/')?;
    let m: u32 = m.trim().parse().ok().filter(|m| (1..=12).contains(m))?;
    let a: i32 = a
        .trim()
        .parse()
        .ok()
        .filter(|a| (2000..=2100).contains(a))?;
    Some(format!("{a}-{m:02}"))
}

/// "2026-02" → "02/2026", como se escribe.
pub fn mes_escrito(desde: &str) -> String {
    match desde.split_once('-') {
        Some((a, m)) => format!("{m}/{a}"),
        None => desde.to_string(),
    }
}

/// La meta mensual: dólares (puede ser 0) y desde qué mes.
pub fn validar_meta(usd: &str, mes: &str) -> Result<(String, f64), String> {
    let v = leer_numero(usd)
        .filter(|v| *v >= 0.0)
        .ok_or("Ingresar la meta en dólares, por ejemplo 600.")?;
    let desde = leer_mes(mes).ok_or("Elegir desde qué mes rige (mm/aaaa).")?;
    Ok((desde, v))
}

/* ---------- Valores de una fecha ---------- */

/// Un valor que completa el formulario y de dónde salió.
#[derive(Debug, Clone, PartialEq)]
pub struct EnFecha {
    pub v: f64,
    /// "cierre del 20/12/2026 (data912)", "venta de hoy (DolarApi)"...
    pub fuente: String,
}

fn en(v: f64, fuente: String) -> EnFecha {
    EnFecha { v, fuente }
}

/// Precio de un CEDEAR en una fecha (`priceOn()`): el último en vivo si es hoy; si no, el cierre de
/// ese día (o del último anterior), llevado al precio previo a un split posterior si la serie ya
/// viene ajustada.
pub fn precio_en(
    c: &Cartera,
    m: &Mercado,
    t: &str,
    d: NaiveDate,
    hoy: NaiveDate,
) -> Result<EnFecha, String> {
    if d >= hoy {
        return m
            .vivo(t)
            .map(|v| en(v, "último precio (data912)".into()))
            .ok_or_else(|| format!("no figura {t} en los precios en vivo"));
    }
    let h = m
        .cache
        .hist
        .get(t)
        .filter(|h| !h.s.is_empty())
        .ok_or_else(|| format!("sin histórico de {t}"))?;
    let &(dia, v) = cercano(&h.s, d).ok_or_else(|| format!("no hay precios de {t} tan atrás"))?;
    let ajuste = Historia::nueva(c, m, hoy).ajuste(t, d);
    Ok(en(
        v * ajuste,
        format!(
            "cierre del {} (data912{})",
            fecha_ar(dia),
            if ajuste != 1.0 {
                ", llevado al precio previo al split"
            } else {
                ""
            }
        ),
    ))
}

/// Un dólar de una fecha (`cclOn()` y `criptoOn()`): el de la serie; si es hoy y la serie todavía
/// no lo tiene, el de hoy.
fn dolar_en(
    serie: Option<&Serie>,
    hoy_api: Option<f64>,
    d: NaiveDate,
    hoy: NaiveDate,
    falta: &str,
) -> Result<EnFecha, String> {
    let e = serie.and_then(|s| cercano(s, d));
    let de_serie = |&(dia, v): &(NaiveDate, f64)| {
        en(v, format!("venta del {} (ArgentinaDatos)", fecha_ar(dia)))
    };
    if let Some(x) = e
        && (d < hoy || x.0 == d)
    {
        return Ok(de_serie(x));
    }
    if d >= hoy
        && let Some(v) = hoy_api.filter(|v| *v > 0.0)
    {
        return Ok(en(v, "venta de hoy (DolarApi)".into()));
    }
    e.map(de_serie).ok_or_else(|| falta.to_string())
}

pub fn ccl_en(m: &Mercado, d: NaiveDate, hoy: NaiveDate) -> Result<EnFecha, String> {
    dolar_en(
        m.cache.ccl.as_ref().map(|c| &c.s),
        m.cache.ccl_now.as_ref().map(|x| x.v),
        d,
        hoy,
        "sin CCL para esa fecha",
    )
}

pub fn cripto_en(m: &Mercado, d: NaiveDate, hoy: NaiveDate) -> Result<EnFecha, String> {
    dolar_en(
        m.cache.cripto.as_ref().map(|c| &c.s),
        m.cache.cripto_now.as_ref().map(|x| x.v),
        d,
        hoy,
        "sin dólar cripto para esa fecha",
    )
}

/// Precio de BTC en dólares en una fecha (`btcOn()`): el de ahora si es hoy; si no, el cierre.
pub fn btc_en(m: &Mercado, d: NaiveDate, hoy: NaiveDate) -> Result<EnFecha, String> {
    if d >= hoy {
        let b = m
            .cache
            .btc_now
            .as_ref()
            .filter(|b| b.v > 0.0)
            .ok_or("sin precio de BTC")?;
        return Ok(en(
            b.v,
            format!("BTC US$ {} ahora ({})", numero(b.v, 2), b.from),
        ));
    }
    let &(dia, v) = m
        .cache
        .btc
        .as_ref()
        .and_then(|b| cercano(&b.s, d))
        .ok_or("sin precio de BTC para esa fecha")?;
    Ok(en(
        v,
        format!("BTC US$ {} al cierre del {}", numero(v, 2), fecha_ar(dia)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inversiones::precios::{ConSerie, Historico, ValorHoy};

    fn f(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn valida_como_la_web() {
        let hoy = f("2026-12-24");
        let b = |qty, precio| BorradorCedear {
            compra: true,
            fecha: Some(hoy),
            ticker: " spy ",
            qty,
            precio,
            ccl: "1.500,5",
        };
        let op = validar_cedear(&b("10", "21.500"), hoy, "t1".into()).unwrap();
        assert_eq!(
            (op.ticker.as_str(), op.qty, op.precio_ars, op.ccl),
            ("SPY", 10.0, 21500.0, 1500.5)
        );
        assert_eq!(
            validar_cedear(&b("1,5", "1"), hoy, "x".into()),
            Err("La cantidad tiene que ser un entero mayor a cero.".into())
        );
        assert_eq!(
            validar_cedear(&b("1", ""), hoy, "x".into()),
            Err("Falta el precio en pesos.".into())
        );
        let futura = BorradorCedear {
            fecha: Some(f("2026-12-25")),
            ..b("1", "1")
        };
        assert_eq!(
            validar_cedear(&futura, hoy, "x".into()),
            Err("Elegir una fecha que no sea futura.".into())
        );
        assert!(!ticker_valido("SP Y") && !ticker_valido("") && ticker_valido("BRK.B"));

        let c = |qty, compra| BorradorCripto {
            compra,
            fecha: Some(hoy),
            qty,
            ars: "100.000",
            cripto: "1.250",
            ccl: "",
        };
        let o = validar_cripto(&c("0,0015", true), hoy, "c1".into()).unwrap();
        assert_eq!(
            (o.qty, o.ars, o.cripto, o.ccl),
            (0.0015, 100_000.0, 1250.0, None)
        );
        assert_eq!(leer_btc("0.0015"), Some(0.0015));
        assert_eq!(leer_btc("1.234,5"), None);
        assert_eq!(
            validar_cripto(&c("abc", false), hoy, "x".into()),
            Err("Ingresar la cantidad de BTC, por ejemplo 0,0015.".into())
        );
        let sin_pesos = BorradorCripto {
            ars: "",
            ..c("1", false)
        };
        assert_eq!(
            validar_cripto(&sin_pesos, hoy, "x".into()),
            Err("Faltan los pesos cobrados.".into())
        );

        assert_eq!(
            validar_split("spy", Some(hoy), "1", hoy, "s".into()),
            Err("Ingresar cuántos CEDEARs nuevos se reciben por cada uno, por ejemplo 2.".into())
        );
        assert_eq!(
            validar_split("spy", Some(hoy), "2", hoy, "s".into())
                .unwrap()
                .factor,
            2.0
        );

        assert_eq!(validar_meta("600", "2/2026"), Ok(("2026-02".into(), 600.0)));
        assert_eq!(validar_meta("0", "12/2026"), Ok(("2026-12".into(), 0.0)));
        assert!(validar_meta("", "02/2026").is_err());
        assert!(validar_meta("600", "13/2026").is_err());
        assert_eq!(mes_escrito("2026-02"), "02/2026");
    }

    #[test]
    fn valores_de_una_fecha() {
        let hoy = f("2026-12-24");
        let mut m = Mercado::default();
        assert_eq!(ccl_en(&m, hoy, hoy), Err("sin CCL para esa fecha".into()));
        m.cache.ccl = Some(ConSerie {
            at: 0,
            s: vec![(f("2026-12-20"), 1500.0), (f("2026-12-23"), 1510.0)],
        });
        // Un día sin dato: el último anterior.
        assert_eq!(
            ccl_en(&m, f("2026-12-22"), hoy).unwrap(),
            en(1500.0, "venta del 20/12/2026 (ArgentinaDatos)".into())
        );
        // Hoy: la serie no lo tiene, va el de hoy; si tampoco está, el último de la serie.
        assert_eq!(
            ccl_en(&m, hoy, hoy).unwrap().fuente,
            "venta del 23/12/2026 (ArgentinaDatos)"
        );
        m.cache.ccl_now = Some(ValorHoy {
            at: 0,
            v: 1520.0,
            date: String::new(),
        });
        assert_eq!(
            ccl_en(&m, hoy, hoy).unwrap(),
            en(1520.0, "venta de hoy (DolarApi)".into())
        );

        let c = Cartera::default();
        assert_eq!(
            precio_en(&c, &m, "SPY", hoy, hoy),
            Err("no figura SPY en los precios en vivo".into())
        );
        m.cache.hist.insert(
            "SPY".into(),
            Historico {
                at: 0,
                s: vec![(f("2026-12-10"), 20_000.0)],
                none: false,
            },
        );
        assert_eq!(
            precio_en(&c, &m, "SPY", f("2026-12-15"), hoy).unwrap(),
            en(20_000.0, "cierre del 10/12/2026 (data912)".into())
        );
        assert_eq!(
            precio_en(&c, &m, "SPY", f("2026-12-01"), hoy),
            Err("no hay precios de SPY tan atrás".into())
        );
    }
}
