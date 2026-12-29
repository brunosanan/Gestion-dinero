//! Cargar, editar y borrar en Inversiones, con deshacer y rehacer (decisiones F4-4, F4-5 y F4c-2).
//!
//! Operaciones de CEDEARs y de BTC, splits, sugerencias de split descartadas, la meta mensual y los
//! objetivos con sus mínimos. Cada cambio guarda lo necesario para volver atrás y pasa por
//! [`HistorialInv`], que escribe en la base dentro de una transacción. Antes de hacerlo, [`validar`]
//! revisa que ninguna venta quede sin respaldo, como la web.

use rusqlite::{Connection, OptionalExtension, params};

use super::calculo::{cripto, posiciones};
use super::cartera::{Cartera, Meta, OpCedear, OpCripto, Split};
use crate::db::Base;
use crate::dinero::{a_centavos, numero};
use crate::error::{Error, Resultado};
use crate::fechas::{NaiveDate, fecha_ar};
use crate::historial::{Historial, Reversible};

/// Una operación de CEDEARs o de BTC directo.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Cedear(OpCedear),
    Cripto(OpCripto),
}

impl Op {
    pub fn id(&self) -> &str {
        match self {
            Op::Cedear(o) => &o.id,
            Op::Cripto(o) => &o.id,
        }
    }

    pub fn fecha(&self) -> NaiveDate {
        match self {
            Op::Cedear(o) => o.fecha,
            Op::Cripto(o) => o.fecha,
        }
    }

    pub fn compra(&self) -> bool {
        match self {
            Op::Cedear(o) => o.compra,
            Op::Cripto(o) => o.compra,
        }
    }

    /// "compra de 10 SPY", "venta de 0,0015 BTC".
    pub fn describir(&self) -> String {
        let que = if self.compra() { "compra" } else { "venta" };
        match self {
            Op::Cedear(o) => format!("{que} de {} {}", numero(o.qty, 0), o.ticker),
            Op::Cripto(o) => format!("{que} de {} BTC", numero(o.qty, 8)),
        }
    }

    fn tabla(&self) -> &'static str {
        match self {
            Op::Cedear(_) => "cedear_op",
            Op::Cripto(_) => "cripto_op",
        }
    }
}

fn tipo(compra: bool) -> &'static str {
    if compra { "buy" } else { "sell" }
}

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn fecha(s: &str) -> Resultado<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| Error::Formato(format!("Fecha inválida en la cartera: \"{s}\".")))
}

/// Una operación con su orden de carga (desempata las del mismo día).
#[derive(Clone, Debug, PartialEq)]
pub struct FilaOp {
    pub op: Op,
    /// Se pone al guardarla por primera vez; al editar se conserva.
    pub orden: i64,
}

impl FilaOp {
    /// Una operación nueva: el orden se pone al guardarla.
    pub fn nueva(op: Op) -> FilaOp {
        FilaOp { op, orden: 0 }
    }

    /// Lee una operación de la base, sea de CEDEARs o de BTC (None si no existe).
    pub fn leer(base: &Base, id: &str) -> Resultado<Option<FilaOp>> {
        let conn = base.conexion();
        let cedear = conn
            .query_row(
                "SELECT id, date, type, ticker, qty, precio_ars_cent, ccl, orden
                 FROM cedear_op WHERE id = ?1",
                [id],
                |f| {
                    Ok((
                        f.get::<_, String>(0)?,
                        f.get::<_, String>(1)?,
                        f.get::<_, String>(2)?,
                        f.get::<_, String>(3)?,
                        f.get::<_, f64>(4)?,
                        f.get::<_, i64>(5)?,
                        f.get::<_, f64>(6)?,
                        f.get::<_, i64>(7)?,
                    ))
                },
            )
            .optional()?;
        if let Some((id, date, tipo, ticker, qty, cent, ccl, orden)) = cedear {
            return Ok(Some(FilaOp {
                op: Op::Cedear(OpCedear {
                    id,
                    fecha: fecha(&date)?,
                    compra: tipo == "buy",
                    ticker,
                    qty,
                    precio_ars: cent as f64 / 100.0,
                    ccl,
                }),
                orden,
            }));
        }
        let btc = conn
            .query_row(
                "SELECT id, date, type, qty, ars_cent, cripto, ccl, orden
                 FROM cripto_op WHERE id = ?1",
                [id],
                |f| {
                    Ok((
                        f.get::<_, String>(0)?,
                        f.get::<_, String>(1)?,
                        f.get::<_, String>(2)?,
                        f.get::<_, f64>(3)?,
                        f.get::<_, i64>(4)?,
                        f.get::<_, f64>(5)?,
                        f.get::<_, Option<f64>>(6)?,
                        f.get::<_, i64>(7)?,
                    ))
                },
            )
            .optional()?;
        btc.map(|(id, date, tipo, qty, cent, cr, ccl, orden)| {
            Ok::<_, Error>(FilaOp {
                op: Op::Cripto(OpCripto {
                    id,
                    fecha: fecha(&date)?,
                    compra: tipo == "buy",
                    qty,
                    ars: cent as f64 / 100.0,
                    cripto: cr,
                    ccl,
                }),
                orden,
            })
        })
        .transpose()
    }

    fn insertar(&self, conn: &Connection) -> Resultado<()> {
        match &self.op {
            Op::Cedear(o) => conn.execute(
                "INSERT INTO cedear_op (id, date, type, ticker, qty, precio_ars_cent, ccl, orden)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    o.id,
                    iso(o.fecha),
                    tipo(o.compra),
                    o.ticker,
                    o.qty,
                    a_centavos(o.precio_ars).centavos(),
                    o.ccl,
                    self.orden
                ],
            )?,
            Op::Cripto(o) => conn.execute(
                "INSERT INTO cripto_op (id, date, type, asset, qty, ars_cent, cripto, ccl, orden)
                 VALUES (?1, ?2, ?3, 'BTC', ?4, ?5, ?6, ?7, ?8)",
                params![
                    o.id,
                    iso(o.fecha),
                    tipo(o.compra),
                    o.qty,
                    a_centavos(o.ars).centavos(),
                    o.cripto,
                    o.ccl,
                    self.orden
                ],
            )?,
        };
        Ok(())
    }

    fn actualizar(&self, conn: &Connection) -> Resultado<()> {
        let n = match &self.op {
            Op::Cedear(o) => conn.execute(
                "UPDATE cedear_op SET date = ?2, type = ?3, ticker = ?4, qty = ?5,
                 precio_ars_cent = ?6, ccl = ?7 WHERE id = ?1",
                params![
                    o.id,
                    iso(o.fecha),
                    tipo(o.compra),
                    o.ticker,
                    o.qty,
                    a_centavos(o.precio_ars).centavos(),
                    o.ccl
                ],
            )?,
            Op::Cripto(o) => conn.execute(
                "UPDATE cripto_op SET date = ?2, type = ?3, qty = ?4, ars_cent = ?5, cripto = ?6,
                 ccl = ?7 WHERE id = ?1",
                params![
                    o.id,
                    iso(o.fecha),
                    tipo(o.compra),
                    o.qty,
                    a_centavos(o.ars).centavos(),
                    o.cripto,
                    o.ccl
                ],
            )?,
        };
        no_encontrado(n, self.op.id())
    }

    fn borrar(&self, conn: &Connection) -> Resultado<()> {
        let sql = format!("DELETE FROM {} WHERE id = ?1", self.op.tabla());
        let n = conn.execute(&sql, [self.op.id()])?;
        no_encontrado(n, self.op.id())
    }
}

fn no_encontrado(filas: usize, id: &str) -> Resultado<()> {
    if filas == 0 {
        Err(Error::Formato(format!(
            "La operación {id} ya no está en la base."
        )))
    } else {
        Ok(())
    }
}

/// Objetivos en % y compras mínimas, que se guardan juntos (decisión F4c-7).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Objetivos {
    pub objetivos: Vec<(String, f64)>,
    pub minimos: Vec<(String, f64)>,
}

impl Objetivos {
    pub fn de(c: &Cartera) -> Objetivos {
        Objetivos {
            objetivos: c.objetivos.clone(),
            minimos: c.minimos.clone(),
        }
    }

    fn escribir(&self, conn: &Connection) -> Resultado<()> {
        conn.execute_batch("DELETE FROM objetivo; DELETE FROM compra_minima;")?;
        let mut stmt = conn.prepare("INSERT INTO objetivo (ticker, pct) VALUES (?1, ?2)")?;
        for (t, v) in &self.objetivos {
            stmt.execute(params![t, v])?;
        }
        let mut stmt =
            conn.prepare("INSERT INTO compra_minima (ticker, cantidad) VALUES (?1, ?2)")?;
        for (t, v) in &self.minimos {
            stmt.execute(params![t, v])?;
        }
        Ok(())
    }
}

/// Un cambio en la cartera.
#[derive(Clone, Debug, PartialEq)]
pub enum CambioInv {
    /// Se cargaron estas operaciones (una o varias de una vez, de CEDEARs y de BTC).
    Alta(Vec<FilaOp>),
    Baja(FilaOp),
    Edicion {
        antes: FilaOp,
        despues: FilaOp,
    },
    AltaSplit(Split),
    BajaSplit(Split),
    /// "No es un split": la sugerencia no se vuelve a mostrar.
    Descarte {
        ticker: String,
        fecha: NaiveDate,
    },
    /// La meta desde un mes (`AAAA-MM`): `None` es que no había o que se borra.
    Meta {
        desde: String,
        antes: Option<f64>,
        despues: Option<f64>,
    },
    Objetivos {
        antes: Objetivos,
        despues: Objetivos,
    },
}

/// En qué pestaña de Inversiones se ve un cambio (1 CEDEARs, 2 Bitcoin, 3 Aportes, 4 Plan).
pub enum Pestania {
    Cedears = 1,
    Bitcoin = 2,
    Aportes = 3,
    Plan = 4,
}

/// "feb 2026" de "2026-02".
pub fn mes_corto(desde: &str) -> String {
    const MESES: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    match desde.split_once('-') {
        Some((a, m)) => match m.parse::<usize>() {
            Ok(m @ 1..=12) => format!("{} {a}", MESES[m - 1]),
            _ => desde.to_string(),
        },
        None => desde.to_string(),
    }
}

impl CambioInv {
    /// Para los avisos: "la carga de la compra de 10 SPY", "el borrado de la meta desde feb 2026".
    pub fn describir(&self) -> String {
        match self {
            CambioInv::Alta(filas) if filas.len() == 1 => {
                format!("la carga de la {}", filas[0].op.describir())
            }
            CambioInv::Alta(filas) => format!("la carga de {} operaciones", filas.len()),
            CambioInv::Baja(f) => format!("el borrado de la {}", f.op.describir()),
            CambioInv::Edicion { antes, .. } => format!("el cambio de la {}", antes.op.describir()),
            CambioInv::AltaSplit(s) => format!(
                "el cambio de ratio de {} (1 → {})",
                s.ticker,
                numero(s.factor, 4)
            ),
            CambioInv::BajaSplit(s) => format!("el borrado del cambio de ratio de {}", s.ticker),
            CambioInv::Descarte { ticker, .. } => {
                format!("el descarte del posible split de {ticker}")
            }
            CambioInv::Meta {
                desde,
                antes,
                despues,
            } => {
                let que = match (antes, despues) {
                    (None, Some(_)) => "la meta",
                    (Some(_), None) => "el borrado de la meta",
                    _ => "el cambio de la meta",
                };
                format!("{que} desde {}", mes_corto(desde))
            }
            CambioInv::Objetivos { .. } => "el cambio de objetivos y mínimos".into(),
        }
    }

    /// La pestaña donde se ve (para ir ahí al deshacer).
    pub fn pestania(&self) -> Pestania {
        let de_op = |f: &FilaOp| match f.op {
            Op::Cedear(_) => Pestania::Cedears,
            Op::Cripto(_) => Pestania::Bitcoin,
        };
        match self {
            CambioInv::Alta(filas) => {
                if filas.iter().all(|f| matches!(f.op, Op::Cripto(_))) {
                    Pestania::Bitcoin
                } else {
                    Pestania::Cedears
                }
            }
            CambioInv::Baja(f) | CambioInv::Edicion { despues: f, .. } => de_op(f),
            CambioInv::AltaSplit(_) | CambioInv::BajaSplit(_) | CambioInv::Descarte { .. } => {
                Pestania::Cedears
            }
            CambioInv::Meta { .. } => Pestania::Aportes,
            CambioInv::Objetivos { .. } => Pestania::Plan,
        }
    }

    /// El mismo cambio sobre una cartera en memoria (para validarlo antes de guardarlo).
    pub fn aplicar_en(&self, c: &mut Cartera) {
        fn sacar(c: &mut Cartera, op: &Op) {
            match op {
                Op::Cedear(o) => c.ops.retain(|x| x.id != o.id),
                Op::Cripto(o) => c.cripto.retain(|x| x.id != o.id),
            }
        }
        fn poner(c: &mut Cartera, op: &Op) {
            match op {
                Op::Cedear(o) => c.ops.push(o.clone()),
                Op::Cripto(o) => c.cripto.push(o.clone()),
            }
        }
        match self {
            CambioInv::Alta(filas) => filas.iter().for_each(|f| poner(c, &f.op)),
            CambioInv::Baja(f) => sacar(c, &f.op),
            CambioInv::Edicion { despues, .. } => {
                // En el mismo lugar: el orden de carga desempata las del mismo día.
                match &despues.op {
                    Op::Cedear(o) => {
                        if let Some(x) = c.ops.iter_mut().find(|x| x.id == o.id) {
                            *x = o.clone();
                        }
                    }
                    Op::Cripto(o) => {
                        if let Some(x) = c.cripto.iter_mut().find(|x| x.id == o.id) {
                            *x = o.clone();
                        }
                    }
                }
            }
            CambioInv::AltaSplit(s) => c.splits.push(s.clone()),
            CambioInv::BajaSplit(s) => c.splits.retain(|x| x.id != s.id),
            CambioInv::Descarte { ticker, fecha } => c.descartes.push((ticker.clone(), *fecha)),
            CambioInv::Meta { desde, despues, .. } => {
                c.metas.retain(|m| &m.desde != desde);
                if let Some(usd) = despues {
                    c.metas.push(Meta {
                        desde: desde.clone(),
                        usd: *usd,
                    });
                    c.metas.sort_by(|a, b| a.desde.cmp(&b.desde));
                }
            }
            CambioInv::Objetivos { despues, .. } => {
                c.objetivos = despues.objetivos.clone();
                c.minimos = despues.minimos.clone();
            }
        }
    }
}

fn poner_meta(conn: &Connection, desde: &str, usd: Option<f64>) -> Resultado<()> {
    match usd {
        Some(v) => conn.execute(
            "INSERT INTO meta_aporte (desde, usd) VALUES (?1, ?2)
             ON CONFLICT (desde) DO UPDATE SET usd = excluded.usd",
            params![desde, v],
        )?,
        None => conn.execute("DELETE FROM meta_aporte WHERE desde = ?1", [desde])?,
    };
    Ok(())
}

impl Reversible for CambioInv {
    /// En una carga, cada operación recibe su orden: después de todas las de su tabla.
    fn preparar(&mut self, conn: &Connection) -> Resultado<()> {
        if let CambioInv::Alta(filas) = self {
            let ultimo = |tabla: &str| -> Resultado<i64> {
                Ok(conn.query_row(
                    &format!("SELECT COALESCE(MAX(orden), -1) FROM {tabla}"),
                    [],
                    |f| f.get(0),
                )?)
            };
            let (mut ced, mut btc) = (ultimo("cedear_op")?, ultimo("cripto_op")?);
            for f in filas.iter_mut() {
                let n = match f.op {
                    Op::Cedear(_) => &mut ced,
                    Op::Cripto(_) => &mut btc,
                };
                *n += 1;
                f.orden = *n;
            }
        }
        Ok(())
    }

    fn aplicar(&self, conn: &Connection) -> Resultado<()> {
        match self {
            CambioInv::Alta(filas) => filas.iter().try_for_each(|f| f.insertar(conn)),
            CambioInv::Baja(f) => f.borrar(conn),
            CambioInv::Edicion { despues, .. } => despues.actualizar(conn),
            CambioInv::AltaSplit(s) => {
                conn.execute(
                    "INSERT INTO split (id, ticker, date, factor) VALUES (?1, ?2, ?3, ?4)",
                    params![s.id, s.ticker, iso(s.fecha), s.factor],
                )?;
                Ok(())
            }
            CambioInv::BajaSplit(s) => {
                conn.execute("DELETE FROM split WHERE id = ?1", [&s.id])?;
                Ok(())
            }
            CambioInv::Descarte { ticker, fecha } => {
                conn.execute(
                    "INSERT OR IGNORE INTO split_descartado (ticker, date) VALUES (?1, ?2)",
                    params![ticker, iso(*fecha)],
                )?;
                Ok(())
            }
            CambioInv::Meta { desde, despues, .. } => poner_meta(conn, desde, *despues),
            CambioInv::Objetivos { despues, .. } => despues.escribir(conn),
        }
    }

    fn revertir(&self, conn: &Connection) -> Resultado<()> {
        match self {
            CambioInv::Alta(filas) => filas.iter().try_for_each(|f| f.borrar(conn)),
            CambioInv::Baja(f) => f.insertar(conn),
            CambioInv::Edicion { antes, .. } => antes.actualizar(conn),
            CambioInv::AltaSplit(s) => CambioInv::BajaSplit(s.clone()).aplicar(conn),
            CambioInv::BajaSplit(s) => CambioInv::AltaSplit(s.clone()).aplicar(conn),
            CambioInv::Descarte { ticker, fecha } => {
                conn.execute(
                    "DELETE FROM split_descartado WHERE ticker = ?1 AND date = ?2",
                    params![ticker, iso(*fecha)],
                )?;
                Ok(())
            }
            CambioInv::Meta { desde, antes, .. } => poner_meta(conn, desde, *antes),
            CambioInv::Objetivos { antes, .. } => antes.escribir(conn),
        }
    }
}

/// Deshacer y rehacer de Inversiones (separado del de Gastos, decisión F4c-2).
pub type HistorialInv = Historial<CambioInv>;

/// Revisa que con el cambio ninguna venta quede sin respaldo (como la web antes de guardar o
/// borrar). Si la cartera ya tenía una venta así (por ejemplo, importada), no frena otros cambios.
pub fn validar(c: &Cartera, cambio: &CambioInv) -> Result<(), String> {
    let mut despues = c.clone();
    cambio.aplicar_en(&mut despues);
    let mala_ced = |c: &Cartera| posiciones(&c.ops, &c.splits).mala;
    let mala_btc = |c: &Cartera| cripto(&c.cripto, |o| Some(o.cripto)).mala;

    if let Some((t, f)) = mala_ced(&despues).filter(|m| Some(m) != mala_ced(c).as_ref()) {
        let f = fecha_ar(f);
        return Err(match cambio {
            CambioInv::Alta(_) => {
                format!("Con esa venta quedaría una cantidad negativa de {t} al {f}.")
            }
            CambioInv::Baja(_) => format!(
                "No se puede borrar esa compra: después hay una venta de {t} que quedaría sin respaldo."
            ),
            CambioInv::BajaSplit(_) => format!(
                "No se puede borrar: sin ese cambio, la venta de {t} del {f} quedaría sin respaldo."
            ),
            _ => format!("Con ese cambio, la venta de {t} del {f} quedaría sin respaldo."),
        });
    }
    if let Some(f) = mala_btc(&despues).filter(|m| Some(*m) != mala_btc(c)) {
        let f = fecha_ar(f);
        return Err(match cambio {
            CambioInv::Alta(_) => format!("Con esa venta quedaría BTC negativo al {f}."),
            CambioInv::Baja(_) => format!(
                "No se puede borrar esa compra: la venta del {f} quedaría sin BTC suficiente."
            ),
            _ => format!("Con ese cambio, la venta de BTC del {f} quedaría sin BTC suficiente."),
        });
    }
    Ok(())
}

/// Un id nuevo con el formato de la web: `t…` para CEDEARs, `c…` para BTC y `s…` para splits.
pub fn nuevo_id(letra: char) -> String {
    let g = crate::gastos::nuevo_id();
    format!("{letra}{}", &g[1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn ced(id: &str, d: &str, compra: bool, t: &str, qty: f64) -> FilaOp {
        FilaOp::nueva(Op::Cedear(OpCedear {
            id: id.into(),
            fecha: f(d),
            compra,
            ticker: t.into(),
            qty,
            precio_ars: 1234.56,
            ccl: 1200.0,
        }))
    }

    fn btc(id: &str, d: &str, compra: bool, qty: f64) -> FilaOp {
        FilaOp::nueva(Op::Cripto(OpCripto {
            id: id.into(),
            fecha: f(d),
            compra,
            qty,
            ars: 100_000.0,
            cripto: 1250.0,
            ccl: None,
        }))
    }

    #[test]
    fn carga_edita_borra_y_deshace() {
        let mut base = Base::en_memoria().unwrap();
        let mut h = HistorialInv::default();
        h.hacer(
            &mut base,
            CambioInv::Alta(vec![
                ced("t1", "2026-01-05", true, "SPY", 10.0),
                btc("c1", "2026-01-06", true, 0.001),
                ced("t2", "2026-01-07", true, "QQQ", 3.0),
            ]),
        )
        .unwrap();
        let c = Cartera::cargar(&base).unwrap();
        assert_eq!(c.ops.len(), 2);
        assert_eq!(c.cripto.len(), 1);
        // El precio se guarda en centavos y vuelve igual.
        assert_eq!(c.ops[0].precio_ars, 1234.56);
        let t2 = FilaOp::leer(&base, "t2").unwrap().unwrap();
        assert_eq!(t2.orden, 1, "cada tabla tiene su orden");
        assert_eq!(FilaOp::leer(&base, "c1").unwrap().unwrap().orden, 0);

        let mut editada = t2.clone();
        if let Op::Cedear(o) = &mut editada.op {
            o.qty = 5.0;
        }
        let cambio = CambioInv::Edicion {
            antes: t2,
            despues: editada,
        };
        assert_eq!(cambio.describir(), "el cambio de la compra de 3 QQQ");
        h.hacer(&mut base, cambio).unwrap();
        assert_eq!(Cartera::cargar(&base).unwrap().ops[1].qty, 5.0);

        let c1 = FilaOp::leer(&base, "c1").unwrap().unwrap();
        h.hacer(&mut base, CambioInv::Baja(c1)).unwrap();
        assert!(Cartera::cargar(&base).unwrap().cripto.is_empty());

        let meta = CambioInv::Meta {
            desde: "2026-02".into(),
            antes: None,
            despues: Some(600.0),
        };
        assert_eq!(meta.describir(), "la meta desde feb 2026");
        h.hacer(&mut base, meta).unwrap();
        let obj = CambioInv::Objetivos {
            antes: Objetivos::default(),
            despues: Objetivos {
                objetivos: vec![("SPY".into(), 70.0), ("BTC".into(), 30.0)],
                minimos: vec![("SPY".into(), 2.0)],
            },
        };
        h.hacer(&mut base, obj).unwrap();
        let s = Split {
            id: "s1".into(),
            ticker: "SPY".into(),
            fecha: f("2026-03-01"),
            factor: 2.0,
        };
        h.hacer(&mut base, CambioInv::AltaSplit(s)).unwrap();
        h.hacer(
            &mut base,
            CambioInv::Descarte {
                ticker: "QQQ".into(),
                fecha: f("2026-04-01"),
            },
        )
        .unwrap();

        let c = Cartera::cargar(&base).unwrap();
        assert_eq!(c.metas.len(), 1);
        assert_eq!(c.objetivos[0], ("SPY".to_string(), 70.0));
        assert_eq!(c.minimos.len(), 1);
        assert_eq!(c.splits.len(), 1);
        assert_eq!(c.descartes.len(), 1);

        // Todo para atrás, de a uno.
        for que in [
            "el descarte del posible split de QQQ",
            "el cambio de ratio de SPY (1 → 2)",
            "el cambio de objetivos y mínimos",
            "la meta desde feb 2026",
            "el borrado de la compra de 0,001 BTC",
            "el cambio de la compra de 3 QQQ",
            "la carga de 3 operaciones",
        ] {
            assert_eq!(h.deshacer(&mut base).unwrap().unwrap().describir(), que);
        }
        assert_eq!(Cartera::cargar(&base).unwrap(), Cartera::default());
        assert!(h.deshacer(&mut base).unwrap().is_none());

        // Y para adelante: el borrado vuelve con su orden.
        for _ in 0..3 {
            h.rehacer(&mut base).unwrap().unwrap();
        }
        let c = Cartera::cargar(&base).unwrap();
        assert!(c.cripto.is_empty());
        h.deshacer(&mut base).unwrap();
        assert_eq!(FilaOp::leer(&base, "c1").unwrap().unwrap().orden, 0);
    }

    #[test]
    fn no_deja_ventas_sin_respaldo() {
        let mut c = Cartera::default();
        CambioInv::Alta(vec![
            ced("t1", "2026-01-05", true, "SPY", 10.0),
            btc("c1", "2026-01-06", true, 0.002),
        ])
        .aplicar_en(&mut c);

        let venta = CambioInv::Alta(vec![ced("t2", "2026-01-08", false, "SPY", 11.0)]);
        assert_eq!(
            validar(&c, &venta),
            Err("Con esa venta quedaría una cantidad negativa de SPY al 08/01/2026.".into())
        );
        assert!(
            validar(
                &c,
                &CambioInv::Alta(vec![ced("t2", "2026-01-08", false, "SPY", 10.0)])
            )
            .is_ok()
        );

        CambioInv::Alta(vec![
            ced("t2", "2026-01-08", false, "SPY", 4.0),
            btc("c2", "2026-01-09", false, 0.001),
        ])
        .aplicar_en(&mut c);
        let t1 = FilaOp::nueva(Op::Cedear(c.ops[0].clone()));
        assert_eq!(
            validar(&c, &CambioInv::Baja(t1)),
            Err("No se puede borrar esa compra: después hay una venta de SPY que quedaría sin respaldo.".into())
        );
        let c1 = FilaOp::nueva(Op::Cripto(c.cripto[0].clone()));
        assert_eq!(
            validar(&c, &CambioInv::Baja(c1)),
            Err("No se puede borrar esa compra: la venta del 09/01/2026 quedaría sin BTC suficiente.".into())
        );

        // Con un split en el medio, la venta de más se respalda; sin él, no.
        let s = Split {
            id: "s1".into(),
            ticker: "SPY".into(),
            fecha: f("2026-01-07"),
            factor: 2.0,
        };
        CambioInv::AltaSplit(s.clone()).aplicar_en(&mut c);
        CambioInv::Alta(vec![ced("t3", "2026-01-10", false, "SPY", 12.0)]).aplicar_en(&mut c);
        assert_eq!(
            validar(&c, &CambioInv::BajaSplit(s)),
            Err("No se puede borrar: sin ese cambio, la venta de SPY del 10/01/2026 quedaría sin respaldo.".into())
        );
    }

    #[test]
    fn ids_y_meses() {
        let id = nuevo_id('t');
        assert!(id.starts_with('t') && id.len() >= 10, "{id}");
        assert_eq!(mes_corto("2026-02"), "feb 2026");
        assert_eq!(mes_corto("2026-13"), "2026-13");
    }
}
