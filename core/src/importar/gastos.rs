//! Importación de `gastos.json` (formato version 1 de la web, ver `web-legacy/js/data/gastos.js`).

use chrono::NaiveDate;
use rusqlite::{Transaction, params};
use serde_json::Value;

use super::valores::{self, Ids};
use super::{Conteo, Descartada, Modulo, Preparado};
use crate::db;
use crate::error::{Error, Resultado};
use crate::gastos::{Kind, tipo_de};

/// Las categorías que existen en la migración inicial. Las que vienen en el archivo se validan contra estas.
const CATEGORIAS: &[&str] = &[
    "supermercado",
    "comida",
    "ocio",
    "futbol",
    "deporte",
    "auto",
    "transporte",
    "casa",
    "tarjetas",
    "salud",
    "tecnologia",
    "ropa",
    "regalos",
    "viajes",
    "deudas",
    "varios",
];

#[derive(Debug)]
struct Movimiento {
    id: String,
    kind: Kind,
    date: String,
    tipo: String,
    descr: String,
    monto_cent: i64,
    calc: Option<String>,
    cat: Option<String>,
    orden: usize,
}

/// `gastos.json` leído y validado.
#[derive(Debug)]
pub struct GastosPreparados {
    movimientos: Vec<Movimiento>,
    auto_from: String,
    descartadas: Vec<Descartada>,
    avisos: Vec<String>,
}

/// Lee y valida el contenido de un `gastos.json`. No toca la base.
/// `hoy` es la fecha que se usa si el archivo no trae `autoFrom` (la app pasa la fecha del día).
pub fn preparar_gastos(contenido: &str, hoy: NaiveDate) -> Resultado<GastosPreparados> {
    let doc: Value = serde_json::from_str(contenido)?;
    let tiene_listas = doc.get("ingresos").is_some_and(Value::is_array)
        || doc.get("egresos").is_some_and(Value::is_array);
    if !tiene_listas {
        let pista = if doc.get("transactions").is_some() {
            " Parece un cartera.json: importalo en Inversiones."
        } else {
            ""
        };
        return Err(Error::Formato(format!(
            "El archivo no tiene listas de ingresos ni de egresos.{pista}"
        )));
    }

    let mut p = GastosPreparados {
        movimientos: Vec::new(),
        auto_from: String::new(),
        descartadas: Vec::new(),
        avisos: Vec::new(),
    };
    let mut ids = Ids::new('g');
    let mut orden = 0;
    for (lista, kind) in [("ingresos", Kind::Ingreso), ("egresos", Kind::Egreso)] {
        let filas = doc.get(lista).and_then(Value::as_array);
        for (i, fila) in filas.into_iter().flatten().enumerate() {
            match movimiento(fila, kind) {
                Ok(mut m) => {
                    let (id, repetido) = ids.asignar(fila.get("id"));
                    if let Some(viejo) = repetido {
                        p.avisos.push(format!(
                            "{lista} #{}: el id \"{viejo}\" estaba repetido; se le asignó \"{id}\".",
                            i + 1
                        ));
                    }
                    if let Some(cat) = fila.get("cat").and_then(Value::as_str)
                        && m.cat.is_none()
                        && m.tipo == "gasto"
                    {
                        p.avisos.push(format!(
                            "{lista} #{} ({} · {}): la categoría \"{cat}\" no existe; quedó sin categoría.",
                            i + 1,
                            m.date,
                            m.descr
                        ));
                    }
                    m.id = id;
                    m.orden = orden;
                    orden += 1;
                    p.movimientos.push(m);
                }
                Err(motivo) => p.descartadas.push(Descartada {
                    lista,
                    posicion: (i + 1).to_string(),
                    motivo,
                    contenido: valores::resumen(fila),
                }),
            }
        }
    }

    p.auto_from = match valores::fecha(doc.get("autoFrom")) {
        Ok(f) => f,
        Err(_) => {
            let hoy = hoy.format("%Y-%m-%d").to_string();
            p.avisos.push(format!(
                "El archivo no tiene una fecha \"autoFrom\" válida: las operaciones de Inversiones \
                 se van a sumar a Gastos desde hoy ({hoy})."
            ));
            hoy
        }
    };
    Ok(p)
}

/// Valida una fila. Mismas reglas que `clean()` de la web: fecha, tipo conocido y monto mayor que cero.
fn movimiento(fila: &Value, kind: Kind) -> Result<Movimiento, String> {
    if !fila.is_object() {
        return Err("no es un movimiento".into());
    }
    let date = valores::fecha(fila.get("date"))?;
    let tipo = valores::texto(fila.get("type")).ok_or("falta el tipo")?;
    if tipo_de(kind, tipo).is_none() {
        return Err(format!("el tipo \"{tipo}\" no existe en {}s", kind.clave()));
    }
    let monto =
        valores::positivo(fila.get("amount")).ok_or("el monto no es un número mayor que cero")?;
    let calc = valores::texto(fila.get("calc")).map(|c| c.chars().take(120).collect());
    let cat = match fila.get("cat").and_then(Value::as_str) {
        Some(c) if kind == Kind::Egreso && tipo == "gasto" && CATEGORIAS.contains(&c) => {
            Some(c.to_string())
        }
        _ => None,
    };
    Ok(Movimiento {
        id: String::new(),
        kind,
        date,
        tipo: tipo.to_string(),
        descr: valores::texto_recortado(fila.get("desc"), 120),
        monto_cent: valores::a_centavos(monto),
        calc,
        cat,
        orden: 0,
    })
}

impl Preparado for GastosPreparados {
    fn modulo(&self) -> Modulo {
        Modulo::Gastos
    }

    fn a_importar(&self) -> Conteo {
        let n = |k| self.movimientos.iter().filter(|m| m.kind == k).count();
        vec![("Ingresos", n(Kind::Ingreso)), ("Egresos", n(Kind::Egreso))]
    }

    fn descartadas(&self) -> &[Descartada] {
        &self.descartadas
    }

    fn avisos(&self) -> &[String] {
        &self.avisos
    }

    fn escribir(&self, tx: &Transaction) -> Resultado<()> {
        tx.execute("DELETE FROM movimiento", [])?;
        let mut stmt = tx.prepare(
            "INSERT INTO movimiento (id, kind, date, type, descr, monto_cent, calc, cat, orden)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for m in &self.movimientos {
            stmt.execute(params![
                m.id,
                m.kind.clave(),
                m.date,
                m.tipo,
                m.descr,
                m.monto_cent,
                m.calc,
                m.cat,
                m.orden as i64
            ])?;
        }
        db::guardar_config(tx, "autoFrom", &self.auto_from)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Base;
    use crate::gastos::{Movimientos, balances};

    fn hoy() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 2, 1).unwrap()
    }

    const EJEMPLO: &str = r#"{
      "version": 1,
      "autoFrom": "2026-01-15",
      "ingresos": [
        { "id": "i1", "date": "2026-01-03", "type": "sueldo", "desc": "Sueldo Diciembre", "amount": 1000000 },
        { "id": "i2", "date": "2026-01-10", "type": "impuesto", "desc": "Para IIBB", "amount": "50000" },
        { "id": "i3", "date": "2026-01-11", "type": "aguinaldo", "desc": "Tipo que no existe", "amount": 1 },
        { "id": "i4", "date": "2026-02-30", "type": "otros", "desc": "Fecha que no existe", "amount": 1 }
      ],
      "egresos": [
        { "id": "e1", "date": "2026-01-04", "type": "gasto", "desc": "Super", "amount": 18700, "calc": "7.500 + 11.200", "cat": "supermercado" },
        { "id": "e2", "date": "2026-01-05", "type": "gasto", "desc": "Algo", "amount": 300, "cat": "inventada" },
        { "id": "e3", "date": "2026-01-06", "type": "inversion", "desc": "Fondo", "amount": 100000 },
        { "id": "e4", "date": "2026-01-07", "type": "impuesto", "desc": "Monotributo", "amount": 20000 },
        { "id": "e5", "date": "2026-01-08", "type": "gasto", "desc": "Monto cero", "amount": 0 },
        { "id": "e1", "date": "2026-01-09", "type": "gasto", "desc": "Id repetido", "amount": 1500.5, "cat": "comida" }
      ]
    }"#;

    #[test]
    fn valida_como_la_web() {
        let p = preparar_gastos(EJEMPLO, hoy()).unwrap();
        assert_eq!(p.a_importar(), vec![("Ingresos", 2), ("Egresos", 5)]);
        let motivos: Vec<_> = p
            .descartadas
            .iter()
            .map(|d| (d.lista, d.posicion.as_str()))
            .collect();
        assert_eq!(
            motivos,
            vec![("ingresos", "3"), ("ingresos", "4"), ("egresos", "5")]
        );
        assert_eq!(
            p.avisos.len(),
            2,
            "categoría desconocida e id repetido: {:?}",
            p.avisos
        );
    }

    #[test]
    fn guarda_en_centavos_y_reemplaza() {
        let mut base = Base::en_memoria().unwrap();
        preparar_gastos(EJEMPLO, hoy())
            .unwrap()
            .guardar(&mut base)
            .unwrap();
        preparar_gastos(EJEMPLO, hoy())
            .unwrap()
            .guardar(&mut base)
            .unwrap();

        let (n, cent_repetido): (i64, i64) = base
            .conexion()
            .query_row(
                "SELECT COUNT(*), (SELECT monto_cent FROM movimiento WHERE descr = 'Id repetido') FROM movimiento",
                [],
                |f| Ok((f.get(0)?, f.get(1)?)),
            )
            .unwrap();
        assert_eq!(n, 7, "importar dos veces reemplaza, no duplica");
        assert_eq!(cent_repetido, 150_050);
        assert_eq!(
            base.config("autoFrom").unwrap().as_deref(),
            Some("2026-01-15")
        );

        let b = balances(&Movimientos::cargar(&base, hoy()).unwrap());
        // Líquido: 1.000.000 − 18.700 − 300 − 100.000 − 1.500,50
        assert_eq!(b.liquido.centavos(), 87_949_950);
        // Reservado: 50.000 − 20.000
        assert_eq!(b.reservado.centavos(), 3_000_000);
        assert_eq!(b.total, b.liquido + b.reservado);
    }

    #[test]
    fn sin_auto_from_usa_hoy() {
        let p = preparar_gastos(r#"{"ingresos":[],"egresos":[]}"#, hoy()).unwrap();
        assert_eq!(p.auto_from, "2026-02-01");
        assert_eq!(p.avisos.len(), 1);
    }

    #[test]
    fn avisa_si_es_un_cartera_json() {
        let err = preparar_gastos(r#"{"version":3,"transactions":[]}"#, hoy()).unwrap_err();
        assert!(err.to_string().contains("Inversiones"));
    }
}
