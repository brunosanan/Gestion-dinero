//! La cartera tal como está en la base: operaciones de CEDEARs y de BTC, splits, metas, objetivos y
//! mínimos. Es lo mismo que `App.state.data` de la web (`web-legacy/js/data/state.js`).

use rusqlite::Connection;

use crate::db::Base;
use crate::error::{Error, Resultado};
use crate::fechas::NaiveDate;

/// El CEDEAR del ETF de Bitcoin: en la pestaña Bitcoin cuenta como BTC.
pub const IBIT: &str = "IBIT";

/// Compra o venta de un CEDEAR.
#[derive(Debug, Clone, PartialEq)]
pub struct OpCedear {
    pub id: String,
    pub fecha: NaiveDate,
    pub compra: bool,
    pub ticker: String,
    pub qty: f64,
    /// Precio de un CEDEAR, en pesos.
    pub precio_ars: f64,
    /// Dólar CCL del día de la operación.
    pub ccl: f64,
}

/// Cambio de ratio: desde `fecha`, cada CEDEAR de `ticker` pasa a ser `factor`.
#[derive(Debug, Clone, PartialEq)]
pub struct Split {
    pub id: String,
    pub ticker: String,
    pub fecha: NaiveDate,
    pub factor: f64,
}

/// Compra o venta de BTC directo.
#[derive(Debug, Clone, PartialEq)]
pub struct OpCripto {
    pub id: String,
    pub fecha: NaiveDate,
    pub compra: bool,
    pub qty: f64,
    /// Pesos pagados o cobrados en total.
    pub ars: f64,
    /// Dólar cripto del día.
    pub cripto: f64,
    /// Dólar CCL del día, si se cargó.
    pub ccl: Option<f64>,
}

/// Con qué dólar se mide el BTC (`cryptoRef` en la web).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefCripto {
    /// Dólar cripto (USDT): el precio real de BTC.
    Cripto,
    /// Dólar CCL, como los CEDEARs.
    Ccl,
}

/// Cómo se compra la parte de Bitcoin en el plan (`btcVia`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViaBtc {
    /// Como IBIT (el CEDEAR): se compra en unidades enteras.
    Ibit,
    /// BTC directo: se compra cualquier monto en pesos.
    Btc,
}

/// Meta mensual de aportes en dólares, vigente desde un mes.
#[derive(Debug, Clone, PartialEq)]
pub struct Meta {
    /// `AAAA-MM`.
    pub desde: String,
    pub usd: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cartera {
    /// En el orden de carga (desempata las del mismo día).
    pub ops: Vec<OpCedear>,
    pub splits: Vec<Split>,
    /// Sugerencias de split descartadas: (ticker, fecha).
    pub descartes: Vec<(String, NaiveDate)>,
    pub cripto: Vec<OpCripto>,
    pub ref_cripto: RefCripto,
    /// Ordenadas por mes.
    pub metas: Vec<Meta>,
    /// Objetivos en %, en el orden en que se cargaron. "BTC" es Bitcoin directo + IBIT.
    pub objetivos: Vec<(String, f64)>,
    pub via_btc: ViaBtc,
    /// Compra mínima por mes: nominales (de IBIT para "BTC"), o pesos si BTC se compra directo.
    pub minimos: Vec<(String, f64)>,
}

impl Default for Cartera {
    fn default() -> Self {
        Cartera {
            ops: Vec::new(),
            splits: Vec::new(),
            descartes: Vec::new(),
            cripto: Vec::new(),
            ref_cripto: RefCripto::Cripto,
            metas: Vec::new(),
            objetivos: Vec::new(),
            via_btc: ViaBtc::Ibit,
            minimos: Vec::new(),
        }
    }
}

fn fecha(s: &str) -> Resultado<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| Error::Formato(format!("Fecha inválida en la cartera: \"{s}\".")))
}

fn pares(conn: &Connection, sql: &str) -> Resultado<Vec<(String, f64)>> {
    let mut stmt = conn.prepare(sql)?;
    let filas = stmt.query_map([], |f| Ok((f.get(0)?, f.get(1)?)))?;
    Ok(filas.collect::<Result<_, _>>()?)
}

impl Cartera {
    /// Lee toda la cartera de la base.
    pub fn cargar(base: &Base) -> Resultado<Cartera> {
        let conn = base.conexion();
        let mut c = Cartera::default();

        let mut stmt = conn.prepare(
            "SELECT id, date, type, ticker, qty, precio_ars_cent, ccl FROM cedear_op ORDER BY orden",
        )?;
        let mut filas = stmt.query([])?;
        while let Some(f) = filas.next()? {
            c.ops.push(OpCedear {
                id: f.get(0)?,
                fecha: fecha(&f.get::<_, String>(1)?)?,
                compra: f.get::<_, String>(2)? == "buy",
                ticker: f.get(3)?,
                qty: f.get(4)?,
                precio_ars: f.get::<_, i64>(5)? as f64 / 100.0,
                ccl: f.get(6)?,
            });
        }

        // Sin columna de orden: el de inserción (rowid), que es el del archivo.
        let mut stmt = conn.prepare("SELECT id, ticker, date, factor FROM split ORDER BY rowid")?;
        let mut filas = stmt.query([])?;
        while let Some(f) = filas.next()? {
            c.splits.push(Split {
                id: f.get(0)?,
                ticker: f.get(1)?,
                fecha: fecha(&f.get::<_, String>(2)?)?,
                factor: f.get(3)?,
            });
        }

        let mut stmt = conn.prepare("SELECT ticker, date FROM split_descartado ORDER BY rowid")?;
        let mut filas = stmt.query([])?;
        while let Some(f) = filas.next()? {
            c.descartes
                .push((f.get(0)?, fecha(&f.get::<_, String>(1)?)?));
        }

        let mut stmt = conn.prepare(
            "SELECT id, date, type, qty, ars_cent, cripto, ccl FROM cripto_op ORDER BY orden",
        )?;
        let mut filas = stmt.query([])?;
        while let Some(f) = filas.next()? {
            c.cripto.push(OpCripto {
                id: f.get(0)?,
                fecha: fecha(&f.get::<_, String>(1)?)?,
                compra: f.get::<_, String>(2)? == "buy",
                qty: f.get(3)?,
                ars: f.get::<_, i64>(4)? as f64 / 100.0,
                cripto: f.get(5)?,
                ccl: f.get(6)?,
            });
        }

        c.metas = pares(conn, "SELECT desde, usd FROM meta_aporte ORDER BY desde")?
            .into_iter()
            .map(|(desde, usd)| Meta { desde, usd })
            .collect();
        c.objetivos = pares(conn, "SELECT ticker, pct FROM objetivo ORDER BY rowid")?;
        c.minimos = pares(
            conn,
            "SELECT ticker, cantidad FROM compra_minima ORDER BY rowid",
        )?;
        if base.config("cryptoRef")?.as_deref() == Some("ccl") {
            c.ref_cripto = RefCripto::Ccl;
        }
        if base.config("btcVia")?.as_deref() == Some("BTC") {
            c.via_btc = ViaBtc::Btc;
        }
        Ok(c)
    }

    /// Los tickers con operaciones, en el orden en que aparecen por primera vez (`tickers()`).
    pub fn tickers(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for o in &self.ops {
            if !out.contains(&o.ticker.as_str()) {
                out.push(&o.ticker);
            }
        }
        out
    }

    /// La primera operación de un ticker (`firstOf()`).
    pub fn primera_de(&self, ticker: &str) -> Option<NaiveDate> {
        self.ops
            .iter()
            .filter(|o| o.ticker == ticker)
            .map(|o| o.fecha)
            .min()
    }

    /// Las operaciones de IBIT, en el orden de carga.
    pub fn ops_ibit(&self) -> Vec<&OpCedear> {
        self.ops.iter().filter(|o| o.ticker == IBIT).collect()
    }

    /// Los splits de un ticker, en el orden de carga.
    pub fn splits_de(&self, ticker: &str) -> Vec<&Split> {
        self.splits.iter().filter(|s| s.ticker == ticker).collect()
    }

    /// Desde qué fecha hace falta el histórico de BTC: la primera compra de BTC o de IBIT (`btcFrom()`).
    pub fn btc_desde(&self) -> Option<NaiveDate> {
        let cripto = self.cripto.iter().map(|o| o.fecha).min();
        let ibit = self.primera_de(IBIT);
        match (cripto, ibit) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// El objetivo de un grupo, si tiene.
    pub fn objetivo(&self, k: &str) -> Option<f64> {
        self.objetivos.iter().find(|(t, _)| t == k).map(|(_, v)| *v)
    }
}
