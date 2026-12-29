//! Importación de `cartera.json` (formato version 3 de la web, ver `web-legacy/js/data/state.js`).

use rusqlite::{Transaction, params};
use serde_json::Value;

use super::valores::{self, Ids};
use super::{Conteo, Descartada, Modulo, Preparado};
use crate::db;
use crate::error::{Error, Resultado};

#[derive(Debug)]
struct CedearOp {
    id: String,
    date: String,
    tipo: String,
    ticker: String,
    qty: f64,
    precio_ars_cent: i64,
    ccl: f64,
}

#[derive(Debug)]
struct Split {
    id: String,
    ticker: String,
    date: String,
    factor: f64,
}

#[derive(Debug)]
struct CriptoOp {
    id: String,
    date: String,
    tipo: String,
    qty: f64,
    ars_cent: i64,
    cripto: f64,
    ccl: Option<f64>,
}

/// `cartera.json` leído y validado.
#[derive(Debug, Default)]
pub struct CarteraPreparada {
    cedears: Vec<CedearOp>,
    splits: Vec<Split>,
    descartes_split: Vec<(String, String)>,
    cripto: Vec<CriptoOp>,
    metas: Vec<(String, f64)>,
    objetivos: Vec<(String, f64)>,
    minimos: Vec<(String, f64)>,
    crypto_ref: String,
    btc_via: String,
    descartadas: Vec<Descartada>,
    avisos: Vec<String>,
}

/// Lee y valida el contenido de un `cartera.json`. No toca la base.
pub fn preparar_cartera(contenido: &str) -> Resultado<CarteraPreparada> {
    let doc: Value = serde_json::from_str(contenido)?;
    let reconocible = ["transactions", "crypto", "splits", "targets", "goals"]
        .iter()
        .any(|k| doc.get(k).is_some());
    if !reconocible {
        let pista = if doc.get("ingresos").is_some() || doc.get("egresos").is_some() {
            " Parece un gastos.json: hay que importarlo en Gastos."
        } else {
            ""
        };
        return Err(Error::Formato(format!(
            "El archivo no tiene operaciones de inversiones.{pista}"
        )));
    }

    let mut p = CarteraPreparada::default();

    // Operaciones de CEDEARs: como cleanTx de la web.
    let mut ids = Ids::new('x');
    lista(&doc, "transactions", &mut p.descartadas, |fila| {
        let date = valores::fecha(fila.get("date"))?;
        let tipo = compra_o_venta(fila)?;
        let ticker = ticker(fila.get("ticker"))?;
        let qty = valores::positivo(fila.get("qty")).ok_or("la cantidad no es mayor que cero")?;
        let precio = valores::positivo(fila.get("priceArs"))
            .ok_or("el precio en pesos no es mayor que cero")?;
        let ccl = valores::positivo(fila.get("ccl")).ok_or("el CCL no es mayor que cero")?;
        let (id, repetido) = ids.asignar(fila.get("id"));
        avisar_id(&mut p.avisos, "transactions", repetido, &id);
        p.cedears.push(CedearOp {
            id,
            date,
            tipo,
            ticker,
            qty,
            precio_ars_cent: valores::a_centavos(precio),
            ccl,
        });
        Ok(())
    });

    // Splits: como cleanSplits.
    let mut ids = Ids::new('s');
    lista(&doc, "splits", &mut p.descartadas, |fila| {
        let date = valores::fecha(fila.get("date"))?;
        let ticker = ticker(fila.get("ticker"))?;
        let factor =
            valores::positivo(fila.get("factor")).ok_or("el factor no es mayor que cero")?;
        if factor == 1.0 {
            return Err("un factor de 1 no cambia nada".into());
        }
        let (id, repetido) = ids.asignar(fila.get("id"));
        avisar_id(&mut p.avisos, "splits", repetido, &id);
        p.splits.push(Split {
            id,
            ticker,
            date,
            factor,
        });
        Ok(())
    });

    // Sugerencias de split descartadas: como cleanDismissed.
    lista(&doc, "dismissed", &mut p.descartadas, |fila| {
        let t = valores::texto_recortado(fila.get("ticker"), 20);
        if t.is_empty() {
            return Err("falta el ticker".into());
        }
        let date = valores::fecha(fila.get("date"))?;
        if !p.descartes_split.contains(&(t.clone(), date.clone())) {
            p.descartes_split.push((t, date));
        }
        Ok(())
    });

    // Bitcoin directo: como cleanCrypto.
    let mut ids = Ids::new('c');
    lista(&doc, "crypto", &mut p.descartadas, |fila| {
        let date = valores::fecha(fila.get("date"))?;
        let tipo = compra_o_venta(fila)?;
        let qty = valores::positivo(fila.get("qty")).ok_or("la cantidad no es mayor que cero")?;
        let ars =
            valores::positivo(fila.get("ars")).ok_or("el importe en pesos no es mayor que cero")?;
        let cripto =
            valores::positivo(fila.get("cripto")).ok_or("el dólar cripto no es mayor que cero")?;
        let (id, repetido) = ids.asignar(fila.get("id"));
        avisar_id(&mut p.avisos, "crypto", repetido, &id);
        p.cripto.push(CriptoOp {
            id,
            date,
            tipo,
            qty,
            ars_cent: valores::a_centavos(ars),
            cripto,
            ccl: valores::positivo(fila.get("ccl")),
        });
        Ok(())
    });

    // Metas mensuales de aportes: como cleanGoals.
    lista(&doc, "goals", &mut p.descartadas, |fila| {
        let desde =
            valores::mes(fila.get("from")).ok_or("el mes \"from\" no tiene el formato AAAA-MM")?;
        let usd = valores::numero(fila.get("usd"))
            .filter(|u| *u >= 0.0)
            .ok_or("el importe en USD no es un número mayor o igual a cero")?;
        if let Some(previa) = p.metas.iter_mut().find(|(d, _)| *d == desde) {
            p.avisos.push(format!(
                "goals: el mes {desde} estaba dos veces; quedó el último valor (US$ {usd})."
            ));
            previa.1 = usd;
        } else {
            p.metas.push((desde, usd));
        }
        Ok(())
    });

    // Objetivos (%) y compras mínimas: como cleanTargets y cleanMins.
    mapa(&doc, "targets", &mut p.descartadas, |ticker, v| {
        let pct = valores::numero(Some(v))
            .filter(|n| *n > 0.0 && *n <= 100.0)
            .ok_or("el porcentaje no está entre 0 y 100")?;
        p.objetivos.push((ticker.to_string(), pct));
        Ok(())
    });
    mapa(&doc, "minBuy", &mut p.descartadas, |ticker, v| {
        let cantidad = valores::positivo(Some(v)).ok_or("la compra mínima no es mayor que cero")?;
        p.minimos.push((ticker.to_string(), cantidad));
        Ok(())
    });

    p.crypto_ref = if doc.get("cryptoRef").and_then(Value::as_str) == Some("ccl") {
        "ccl".into()
    } else {
        "cripto".into()
    };
    p.btc_via = if doc.get("btcVia").and_then(Value::as_str) == Some("BTC") {
        "BTC".into()
    } else {
        "IBIT".into()
    };
    Ok(p)
}

/// Recorre una lista del JSON y anota como descartadas las filas que `f` rechaza.
fn lista(
    doc: &Value,
    nombre: &'static str,
    descartadas: &mut Vec<Descartada>,
    mut f: impl FnMut(&Value) -> Result<(), String>,
) {
    let filas = doc.get(nombre).and_then(Value::as_array);
    for (i, fila) in filas.into_iter().flatten().enumerate() {
        let r = if fila.is_object() {
            f(fila)
        } else {
            Err("no es un registro".into())
        };
        if let Err(motivo) = r {
            descartadas.push(Descartada {
                lista: nombre,
                posicion: (i + 1).to_string(),
                motivo,
                contenido: valores::resumen(fila),
            });
        }
    }
}

/// Recorre un objeto `{ TICKER: valor }` y anota como descartados los pares que `f` rechaza.
fn mapa(
    doc: &Value,
    nombre: &'static str,
    descartadas: &mut Vec<Descartada>,
    mut f: impl FnMut(&str, &Value) -> Result<(), String>,
) {
    let Some(obj) = doc.get(nombre).and_then(Value::as_object) else {
        return;
    };
    for (ticker, v) in obj {
        let r = if valores::es_ticker(ticker) {
            f(ticker, v)
        } else {
            Err(format!("\"{ticker}\" no es un ticker válido"))
        };
        if let Err(motivo) = r {
            descartadas.push(Descartada {
                lista: nombre,
                posicion: ticker.clone(),
                motivo,
                contenido: valores::resumen(v),
            });
        }
    }
}

fn compra_o_venta(fila: &Value) -> Result<String, String> {
    match fila.get("type").and_then(Value::as_str) {
        Some(t @ ("buy" | "sell")) => Ok(t.to_string()),
        _ => Err("el tipo no es compra (buy) ni venta (sell)".into()),
    }
}

fn ticker(v: Option<&Value>) -> Result<String, String> {
    match v.and_then(Value::as_str) {
        Some(t) if valores::es_ticker(t) => Ok(t.to_string()),
        Some(t) => Err(format!("\"{t}\" no es un ticker válido")),
        None => Err("falta el ticker".into()),
    }
}

fn avisar_id(avisos: &mut Vec<String>, lista: &str, repetido: Option<String>, nuevo: &str) {
    if let Some(viejo) = repetido {
        avisos.push(format!(
            "{lista}: el id \"{viejo}\" estaba repetido; se le asignó \"{nuevo}\"."
        ));
    }
}

impl Preparado for CarteraPreparada {
    fn modulo(&self) -> Modulo {
        Modulo::Inversiones
    }

    fn a_importar(&self) -> Conteo {
        vec![
            ("Operaciones de CEDEARs", self.cedears.len()),
            ("Operaciones de Bitcoin", self.cripto.len()),
            ("Splits", self.splits.len()),
            ("Metas de aportes", self.metas.len()),
            ("Objetivos", self.objetivos.len()),
            ("Compras mínimas", self.minimos.len()),
        ]
    }

    fn descartadas(&self) -> &[Descartada] {
        &self.descartadas
    }

    fn avisos(&self) -> &[String] {
        &self.avisos
    }

    fn escribir(&self, tx: &Transaction) -> Resultado<()> {
        tx.execute_batch(
            "DELETE FROM cedear_op; DELETE FROM split; DELETE FROM split_descartado;
             DELETE FROM cripto_op; DELETE FROM meta_aporte; DELETE FROM objetivo;
             DELETE FROM compra_minima;",
        )?;

        let mut stmt = tx.prepare(
            "INSERT INTO cedear_op (id, date, type, ticker, qty, precio_ars_cent, ccl, orden)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for (i, o) in self.cedears.iter().enumerate() {
            stmt.execute(params![
                o.id,
                o.date,
                o.tipo,
                o.ticker,
                o.qty,
                o.precio_ars_cent,
                o.ccl,
                i as i64
            ])?;
        }

        let mut stmt =
            tx.prepare("INSERT INTO split (id, ticker, date, factor) VALUES (?1, ?2, ?3, ?4)")?;
        for s in &self.splits {
            stmt.execute(params![s.id, s.ticker, s.date, s.factor])?;
        }

        let mut stmt = tx.prepare("INSERT INTO split_descartado (ticker, date) VALUES (?1, ?2)")?;
        for (t, d) in &self.descartes_split {
            stmt.execute(params![t, d])?;
        }

        let mut stmt = tx.prepare(
            "INSERT INTO cripto_op (id, date, type, asset, qty, ars_cent, cripto, ccl, orden)
             VALUES (?1, ?2, ?3, 'BTC', ?4, ?5, ?6, ?7, ?8)",
        )?;
        for (i, o) in self.cripto.iter().enumerate() {
            stmt.execute(params![
                o.id, o.date, o.tipo, o.qty, o.ars_cent, o.cripto, o.ccl, i as i64
            ])?;
        }

        let mut stmt = tx.prepare("INSERT INTO meta_aporte (desde, usd) VALUES (?1, ?2)")?;
        for (desde, usd) in &self.metas {
            stmt.execute(params![desde, usd])?;
        }
        let mut stmt = tx.prepare("INSERT INTO objetivo (ticker, pct) VALUES (?1, ?2)")?;
        for (t, pct) in &self.objetivos {
            stmt.execute(params![t, pct])?;
        }
        let mut stmt =
            tx.prepare("INSERT INTO compra_minima (ticker, cantidad) VALUES (?1, ?2)")?;
        for (t, c) in &self.minimos {
            stmt.execute(params![t, c])?;
        }

        db::guardar_config(tx, "cryptoRef", &self.crypto_ref)?;
        db::guardar_config(tx, "btcVia", &self.btc_via)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Base;
    use crate::gastos::{Movimientos, balances};
    use crate::importar::{datos_actuales, preparar_gastos};

    const EJEMPLO: &str = r#"{
      "version": 3,
      "transactions": [
        { "id": "t1", "date": "2026-01-10", "type": "buy", "ticker": "SPY", "qty": 3, "priceArs": 45000, "ccl": 1500.5 },
        { "id": "t2", "date": "2026-01-20", "type": "buy", "ticker": "QQQ", "qty": 2, "priceArs": 30000, "ccl": 1510 },
        { "id": "t3", "date": "2026-01-21", "type": "sell", "ticker": "SPY", "qty": 1, "priceArs": 46000, "ccl": 1512 },
        { "id": "t4", "date": "2026-01-22", "type": "buy", "ticker": "spy", "qty": 1, "priceArs": 1, "ccl": 1 }
      ],
      "splits": [
        { "id": "s1", "ticker": "SPY", "date": "2025-06-01", "factor": 2 },
        { "id": "s2", "ticker": "QQQ", "date": "2025-06-01", "factor": 1 }
      ],
      "dismissed": [ { "ticker": "GLD", "date": "2025-07-01" } ],
      "crypto": [
        { "id": "c1", "date": "2026-01-25", "type": "buy", "asset": "BTC", "qty": 0.00123456, "ars": 150000, "cripto": 1520, "ccl": null }
      ],
      "cryptoRef": "ccl",
      "goals": [ { "from": "2025-01", "usd": 300 }, { "from": "2025-13x", "usd": 1 } ],
      "targets": { "SPY": 60, "QQQ": 27, "BTC": 13, "MAL": 150 },
      "btcVia": "IBIT",
      "minBuy": { "SPY": 5 }
    }"#;

    #[test]
    fn valida_como_la_web() {
        let p = preparar_cartera(EJEMPLO).unwrap();
        assert_eq!(p.cedears.len(), 3);
        assert_eq!(p.splits.len(), 1);
        assert_eq!(p.cripto.len(), 1);
        assert_eq!(p.objetivos.len(), 3);
        let descartadas: Vec<_> = p
            .descartadas
            .iter()
            .map(|d| (d.lista, d.posicion.as_str()))
            .collect();
        assert_eq!(
            descartadas,
            vec![
                ("transactions", "4"),
                ("splits", "2"),
                ("goals", "2"),
                ("targets", "MAL")
            ]
        );
    }

    #[test]
    fn importar_inversiones_no_toca_gastos() {
        let mut base = Base::en_memoria().unwrap();
        preparar_gastos(
            r#"{"autoFrom":"2026-01-15","ingresos":[{"id":"i","date":"2026-01-01","type":"sueldo","amount":1000000}],"egresos":[]}"#,
            crate::fechas::hoy(),
        )
        .unwrap()
        .guardar(&mut base)
        .unwrap();
        preparar_cartera(EJEMPLO)
            .unwrap()
            .guardar(&mut base)
            .unwrap();

        assert_eq!(datos_actuales(&base, Modulo::Gastos).unwrap(), 1);
        assert_eq!(base.config("cryptoRef").unwrap().as_deref(), Some("ccl"));

        // Desde autoFrom (15/01): compra QQQ 2 × 30.000, venta SPY 1 × 46.000, compra BTC 150.000.
        // La compra de SPY del 10/01 es anterior y no entra.
        let b = balances(&Movimientos::cargar(&base, crate::fechas::hoy()).unwrap());
        assert_eq!(b.desde_inversiones, 3);
        assert_eq!(
            b.liquido.centavos(),
            (1_000_000 - 60_000 + 46_000 - 150_000) * 100
        );
    }
}
