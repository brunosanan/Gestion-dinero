//! `cache.db`: los precios bajados y los valores escritos a mano. Va aparte de `gestion.db` y sin
//! backup (decisión P8): si se borra no se pierde nada, se vuelve a bajar.
//!
//! Cada parte de la caché es una fila con el mismo JSON que guardaba la web ("live", "cclNow",
//! "hist:SPY"...). Si una fila no se puede leer (por ejemplo, de una versión vieja), se ignora y se
//! vuelve a pedir.

use std::path::Path;

use rusqlite::{Connection, params};

use super::precios::{ClaveManual, Mercado};
use super::red::Dato;
use crate::error::Resultado;

pub const ARCHIVO: &str = "cache.db";

const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS cache_mercado (
    clave      TEXT PRIMARY KEY,
    fetched_at INTEGER NOT NULL,
    json       TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS precio_manual (
    clave      TEXT PRIMARY KEY,
    valor      REAL NOT NULL,
    cargado_at INTEGER NOT NULL
) STRICT;
";

pub struct CacheDb {
    conn: Connection,
}

fn json<T: serde::Serialize>(x: &T) -> String {
    serde_json::to_string(x).expect("la caché se puede pasar a JSON")
}

impl CacheDb {
    /// Abre (o crea) `cache.db` en la carpeta de datos.
    pub fn abrir(carpeta: &Path) -> Resultado<CacheDb> {
        Self::con(Connection::open(carpeta.join(ARCHIVO))?)
    }

    /// Una caché en memoria, para los tests.
    pub fn en_memoria() -> Resultado<CacheDb> {
        Self::con(Connection::open_in_memory()?)
    }

    fn con(conn: Connection) -> Resultado<CacheDb> {
        conn.execute_batch(ESQUEMA)?;
        Ok(CacheDb { conn })
    }

    /// Lee la caché y los valores a mano.
    pub fn leer(&self) -> Resultado<Mercado> {
        let mut m = Mercado::default();
        let c = &mut m.cache;
        let mut stmt = self.conn.prepare("SELECT clave, json FROM cache_mercado")?;
        let mut filas = stmt.query([])?;
        while let Some(f) = filas.next()? {
            let clave: String = f.get(0)?;
            let texto: String = f.get(1)?;
            let ok = match clave.as_str() {
                "live" => serde_json::from_str(&texto).map(|x| c.live = Some(x)),
                "cclNow" => serde_json::from_str(&texto).map(|x| c.ccl_now = Some(x)),
                "ccl" => serde_json::from_str(&texto).map(|x| c.ccl = Some(x)),
                "btcNow" => serde_json::from_str(&texto).map(|x| c.btc_now = Some(x)),
                "btc24" => serde_json::from_str(&texto).map(|x| c.btc24 = Some(x)),
                "criptoNow" => serde_json::from_str(&texto).map(|x| c.cripto_now = Some(x)),
                "btc" => serde_json::from_str(&texto).map(|x| c.btc = Some(x)),
                "cripto" => serde_json::from_str(&texto).map(|x| c.cripto = Some(x)),
                "gold" => serde_json::from_str(&texto).map(|x| c.gold = Some(x)),
                k => match k.strip_prefix("hist:") {
                    Some(t) => serde_json::from_str(&texto).map(|x| {
                        c.hist.insert(t.to_string(), x);
                    }),
                    None => Ok(()),
                },
            };
            // Una fila que no se puede leer se ignora: se vuelve a pedir.
            let _ = ok;
        }
        let mut stmt = self
            .conn
            .prepare("SELECT clave, valor, cargado_at FROM precio_manual")?;
        let mut filas = stmt.query([])?;
        while let Some(f) = filas.next()? {
            let clave: String = f.get(0)?;
            if let Some(k) = ClaveManual::leer(&clave) {
                m.manual.poner(&k, Some(f.get(1)?), f.get(2)?);
            }
        }
        Ok(m)
    }

    /// Guarda lo que llegó de las APIs.
    pub fn guardar(&mut self, datos: &[Dato]) -> Resultado<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO cache_mercado (clave, fetched_at, json) VALUES (?1, ?2, ?3)
                 ON CONFLICT (clave) DO UPDATE SET fetched_at = ?2, json = ?3",
            )?;
            for d in datos {
                let (clave, at, texto) = match d {
                    Dato::Vivo(x) => ("live".to_string(), x.at, json(x)),
                    Dato::CclHoy(x) => ("cclNow".into(), x.at, json(x)),
                    Dato::Ccl(x) => ("ccl".into(), x.at, json(x)),
                    Dato::Hist(t, x) => (format!("hist:{t}"), x.at, json(x)),
                    Dato::BtcHoy(x) => ("btcNow".into(), x.at, json(x)),
                    Dato::Btc24(x) => ("btc24".into(), x.at, json(x)),
                    Dato::CriptoHoy(x) => ("criptoNow".into(), x.at, json(x)),
                    Dato::Btc(x) => ("btc".into(), x.at, json(x)),
                    Dato::Cripto(x) => ("cripto".into(), x.at, json(x)),
                    Dato::Oro(x) => ("gold".into(), x.at, json(x)),
                };
                stmt.execute(params![clave, at, texto])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Deja en la base los valores a mano tal como están en `m` (los vencidos se borran).
    pub fn guardar_manual(&mut self, m: &Mercado) -> Resultado<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM precio_manual", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO precio_manual (clave, valor, cargado_at) VALUES (?1, ?2, ?3)",
            )?;
            for (k, v, h) in m.manual.todos() {
                stmt.execute(params![k.texto(), v, h])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}
