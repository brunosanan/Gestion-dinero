//! Exportar los datos (decisiones F5-5 y F5-6).
//!
//! - **JSON**: `gastos.json` y `cartera.json`, con el mismo formato que la web. Se pueden volver a
//!   importar en la app o abrir en la web.
//! - **CSV** para Excel en español: `;` entre columnas, coma decimal y fechas dd/mm/aaaa.

use std::path::Path;

use rusqlite::Connection;
use serde_json::{Map, Value, json};

use crate::db::Base;
use crate::error::Resultado;
use crate::fechas::{NaiveDate, fecha_ar};
use crate::gastos::{Kind, Movimientos, Origen, categoria};
use crate::inversiones::{Cartera, RefCripto, ViaBtc};

/// Qué parte de los datos se exporta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Que {
    Todo,
    Gastos,
    Inversiones,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formato {
    Json,
    Csv,
}

/// Un archivo listo para escribir.
#[derive(Clone, Debug)]
pub struct Archivo {
    pub nombre: &'static str,
    pub contenido: String,
}

/// Arma los archivos en memoria, sin escribir nada.
pub fn archivos(
    base: &Base,
    que: Que,
    formato: Formato,
    hoy: NaiveDate,
) -> Resultado<Vec<Archivo>> {
    let mut v = Vec::new();
    let mut agregar = |nombre, contenido| v.push(Archivo { nombre, contenido });
    if que != Que::Inversiones {
        match formato {
            Formato::Json => agregar("gastos.json", gastos_json(base, hoy)?),
            Formato::Csv => agregar("movimientos.csv", movimientos_csv(base, hoy)?),
        }
    }
    if que != Que::Gastos {
        let cartera = Cartera::cargar(base)?;
        match formato {
            Formato::Json => agregar("cartera.json", cartera_json(&cartera)?),
            Formato::Csv => {
                agregar("cedears.csv", cedears_csv(&cartera));
                agregar("bitcoin.csv", bitcoin_csv(&cartera));
            }
        }
    }
    Ok(v)
}

/// Escribe un archivo entero o nada: primero uno temporal al lado, que después toma su nombre.
pub fn escribir(ruta: &Path, contenido: &str) -> Resultado<()> {
    let mut tmp = ruta.as_os_str().to_owned();
    tmp.push(".tmp");
    let hecho = std::fs::write(&tmp, contenido).and_then(|_| std::fs::rename(&tmp, ruta));
    if hecho.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(hecho?)
}

/* ---------- JSON ---------- */

/// Un número como lo escribe JavaScript: `3`, no `3.0`.
fn num(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 9e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

fn pesos(centavos: i64) -> Value {
    num(centavos as f64 / 100.0)
}

fn iso(f: NaiveDate) -> String {
    f.format("%Y-%m-%d").to_string()
}

/// Como `JSON.stringify(doc, null, 2)` de la web.
fn texto(doc: &Value) -> Resultado<String> {
    Ok(serde_json::to_string_pretty(doc)?)
}

fn gastos_json(base: &Base, hoy: NaiveDate) -> Resultado<String> {
    let conn = base.conexion();
    let desde = base.config("autoFrom")?.unwrap_or_else(|| iso(hoy));
    texto(&json!({
        "version": 1,
        "ingresos": lista(conn, Kind::Ingreso)?,
        "egresos": lista(conn, Kind::Egreso)?,
        "autoFrom": desde,
    }))
}

/// Solo lo cargado en Gastos: lo de Inversiones sale de `cartera.json`, como en la web.
fn lista(conn: &Connection, kind: Kind) -> Resultado<Vec<Value>> {
    let mut stmt = conn.prepare(
        "SELECT id, date, type, descr, monto_cent, calc, cat FROM movimiento
         WHERE kind = ?1 ORDER BY orden",
    )?;
    let mut filas = stmt.query([kind.clave()])?;
    let mut v = Vec::new();
    while let Some(f) = filas.next()? {
        let mut m = Map::new();
        m.insert("id".into(), f.get::<_, String>(0)?.into());
        m.insert("date".into(), f.get::<_, String>(1)?.into());
        m.insert("type".into(), f.get::<_, String>(2)?.into());
        m.insert("desc".into(), f.get::<_, String>(3)?.into());
        m.insert("amount".into(), pesos(f.get(4)?));
        if let Some(calc) = f.get::<_, Option<String>>(5)? {
            m.insert("calc".into(), calc.into());
        }
        if let Some(cat) = f.get::<_, Option<String>>(6)? {
            m.insert("cat".into(), cat.into());
        }
        v.push(m.into());
    }
    Ok(v)
}

fn cartera_json(c: &Cartera) -> Resultado<String> {
    let tipo = |compra| if compra { "buy" } else { "sell" };
    let mapa = |pares: &[(String, f64)]| -> Map<String, Value> {
        pares.iter().map(|(t, v)| (t.clone(), num(*v))).collect()
    };
    texto(&json!({
        "version": 3,
        "transactions": c.ops.iter().map(|o| json!({
            "id": o.id, "date": iso(o.fecha), "type": tipo(o.compra), "ticker": o.ticker,
            "qty": num(o.qty), "priceArs": num(o.precio_ars), "ccl": num(o.ccl),
        })).collect::<Vec<_>>(),
        "splits": c.splits.iter().map(|s| json!({
            "id": s.id, "ticker": s.ticker, "date": iso(s.fecha), "factor": num(s.factor),
        })).collect::<Vec<_>>(),
        "dismissed": c.descartes.iter().map(|(t, f)| json!({
            "ticker": t, "date": iso(*f),
        })).collect::<Vec<_>>(),
        "crypto": c.cripto.iter().map(|o| json!({
            "id": o.id, "date": iso(o.fecha), "type": tipo(o.compra), "asset": "BTC",
            "qty": num(o.qty), "ars": num(o.ars), "cripto": num(o.cripto), "ccl": o.ccl.map(num),
        })).collect::<Vec<_>>(),
        "cryptoRef": match c.ref_cripto { RefCripto::Cripto => "cripto", RefCripto::Ccl => "ccl" },
        "goals": c.metas.iter().map(|m| json!({
            "from": m.desde, "usd": num(m.usd),
        })).collect::<Vec<_>>(),
        "targets": mapa(&c.objetivos),
        "btcVia": match c.via_btc { ViaBtc::Ibit => "IBIT", ViaBtc::Btc => "BTC" },
        "minBuy": mapa(&c.minimos),
    }))
}

/* ---------- CSV ---------- */

/// La marca del principio con que Excel reconoce las tildes (UTF-8).
const BOM: char = '\u{feff}';

fn csv(filas: impl IntoIterator<Item = Vec<String>>) -> String {
    let mut s = String::from(BOM);
    for fila in filas {
        let campos: Vec<String> = fila.iter().map(|c| campo(c)).collect();
        s.push_str(&campos.join(";"));
        s.push_str("\r\n");
    }
    s
}

/// Entre comillas si tiene un separador, comillas o un salto de línea.
fn campo(c: &str) -> String {
    if c.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", c.replace('"', "\"\""))
    } else {
        c.to_string()
    }
}

fn encabezado(nombres: &[&str]) -> Vec<String> {
    nombres.iter().map(|n| n.to_string()).collect()
}

/// Con coma decimal y sin puntos de miles, para que Excel lo tome como número.
fn decimal(v: f64) -> String {
    v.to_string().replace('.', ",")
}

/// Todos los movimientos, del más nuevo al más viejo, con los que vienen de Inversiones (columna
/// "Origen"): así los totales dan lo mismo que en la app.
fn movimientos_csv(base: &Base, hoy: NaiveDate) -> Resultado<String> {
    let movs = Movimientos::cargar(base, hoy)?;
    let mut todos: Vec<_> = [Kind::Ingreso, Kind::Egreso]
        .iter()
        .flat_map(|k| movs.todos(*k))
        .collect();
    todos.sort_by_key(|m| std::cmp::Reverse(m.fecha));
    let filas = todos.into_iter().map(|m| {
        vec![
            fecha_ar(m.fecha),
            match m.kind {
                Kind::Ingreso => "Ingreso",
                Kind::Egreso => "Egreso",
            }
            .into(),
            m.tipo.label.into(),
            m.cat
                .as_deref()
                .and_then(categoria)
                .map_or("", |c| c.label)
                .into(),
            m.descr.clone(),
            decimal(m.monto.centavos() as f64 / 100.0),
            m.calc.clone().unwrap_or_default(),
            match m.origen {
                None => "Gastos",
                Some(Origen::Cedears) => "Inversiones (CEDEARs)",
                Some(Origen::Cripto) => "Inversiones (Bitcoin)",
            }
            .into(),
        ]
    });
    let titulos = encabezado(&[
        "Fecha",
        "Movimiento",
        "Tipo",
        "Categoría",
        "Descripción",
        "Importe",
        "Cuenta",
        "Origen",
    ]);
    Ok(csv(std::iter::once(titulos).chain(filas)))
}

fn compra_o_venta(compra: bool) -> String {
    if compra { "Compra" } else { "Venta" }.into()
}

fn cedears_csv(c: &Cartera) -> String {
    let mut ops: Vec<_> = c.ops.iter().collect();
    ops.sort_by_key(|o| std::cmp::Reverse(o.fecha));
    let filas = ops.into_iter().map(|o| {
        vec![
            fecha_ar(o.fecha),
            compra_o_venta(o.compra),
            o.ticker.clone(),
            decimal(o.qty),
            decimal(o.precio_ars),
            decimal(o.ccl),
        ]
    });
    let titulos = encabezado(&[
        "Fecha",
        "Operación",
        "Ticker",
        "Cantidad",
        "Precio en pesos",
        "CCL",
    ]);
    csv(std::iter::once(titulos).chain(filas))
}

fn bitcoin_csv(c: &Cartera) -> String {
    let mut ops: Vec<_> = c.cripto.iter().collect();
    ops.sort_by_key(|o| std::cmp::Reverse(o.fecha));
    let filas = ops.into_iter().map(|o| {
        vec![
            fecha_ar(o.fecha),
            compra_o_venta(o.compra),
            decimal(o.qty),
            decimal(o.ars),
            decimal(o.cripto),
            o.ccl.map(decimal).unwrap_or_default(),
        ]
    });
    let titulos = encabezado(&[
        "Fecha",
        "Operación",
        "Cantidad de BTC",
        "Total en pesos",
        "Dólar cripto",
        "CCL",
    ]);
    csv(std::iter::once(titulos).chain(filas))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::importar::{Preparado, preparar_cartera, preparar_gastos};

    fn hoy() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 2, 1).unwrap()
    }

    fn base() -> Base {
        let mut base = Base::en_memoria().unwrap();
        preparar_gastos(
            r#"{"autoFrom":"2026-01-15","ingresos":[{"id":"i","date":"2026-01-01","type":"sueldo","desc":"Sueldo","amount":1000000}],
                "egresos":[{"id":"e","date":"2026-01-03","type":"gasto","desc":"Pan; \"casero\"","amount":18700.5,"calc":"7.500 + 11.200,50","cat":"supermercado"}]}"#,
            hoy(),
        )
        .unwrap()
        .guardar(&mut base)
        .unwrap();
        preparar_cartera(
            r#"{"transactions":[{"id":"t","date":"2026-01-20","type":"buy","ticker":"SPY","qty":3,"priceArs":45000,"ccl":1500.5}],
                "crypto":[{"id":"c","date":"2026-01-10","type":"sell","qty":0.00001234,"ars":150000,"cripto":1520,"ccl":null}]}"#,
        )
        .unwrap()
        .guardar(&mut base)
        .unwrap();
        base
    }

    #[test]
    fn que_archivos_salen() {
        let base = base();
        let nombres = |q, f| -> Vec<&str> {
            archivos(&base, q, f, hoy())
                .unwrap()
                .iter()
                .map(|a| a.nombre)
                .collect()
        };
        assert_eq!(
            nombres(Que::Todo, Formato::Json),
            ["gastos.json", "cartera.json"]
        );
        assert_eq!(nombres(Que::Gastos, Formato::Json), ["gastos.json"]);
        assert_eq!(nombres(Que::Inversiones, Formato::Json), ["cartera.json"]);
        assert_eq!(
            nombres(Que::Todo, Formato::Csv),
            ["movimientos.csv", "cedears.csv", "bitcoin.csv"]
        );
    }

    #[test]
    fn csv_para_excel_en_espanol() {
        let a = archivos(&base(), Que::Todo, Formato::Csv, hoy()).unwrap();
        assert_eq!(
            a[0].contenido,
            "\u{feff}Fecha;Movimiento;Tipo;Categoría;Descripción;Importe;Cuenta;Origen\r\n\
             20/01/2026;Egreso;Inversión;;Compra SPY (3);135000;;Inversiones (CEDEARs)\r\n\
             03/01/2026;Egreso;Gasto;Supermercado;\"Pan; \"\"casero\"\"\";18700,5;7.500 + 11.200,50;Gastos\r\n\
             01/01/2026;Ingreso;Sueldo;;Sueldo;1000000;;Gastos\r\n"
        );
        assert!(
            a[1].contenido
                .ends_with("20/01/2026;Compra;SPY;3;45000;1500,5\r\n")
        );
        assert!(
            a[2].contenido
                .ends_with("10/01/2026;Venta;0,00001234;150000;1520;\r\n")
        );
    }

    #[test]
    fn escribir_reemplaza_y_no_deja_restos() {
        let c = std::env::temp_dir().join(format!("gestion-test-exportar-{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        let ruta = c.join("gastos.json");
        escribir(&ruta, "uno").unwrap();
        escribir(&ruta, "dos").unwrap();
        assert_eq!(std::fs::read_to_string(&ruta).unwrap(), "dos");
        assert_eq!(std::fs::read_dir(&c).unwrap().count(), 1);
        std::fs::remove_dir_all(&c).unwrap();
    }
}
