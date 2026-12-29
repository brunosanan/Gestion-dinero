//! Los movimientos de Gastos tal como los usan los cálculos: los cargados y los que vienen de
//! Inversiones. Portado de `all()`, `sorted()`, `pending()`, `descriptions()` y `fromInvestments()`
//! de `web-legacy/js/model/gastos.js`.
//!
//! Se leen de la base una sola vez y quedan en memoria (decisión F2-3): todas las cuentas
//! (resumen, detalle, Mejoras, "Este mes") se hacen sobre esta copia, sin volver a la base.

use chrono::NaiveDate;
use rusqlite::params;

use super::{Kind, ModoMes, Tipo, plegar, tipo_de};
use crate::db::Base;
use crate::dinero::{self, Pesos};
use crate::error::{Error, Resultado};

/// De qué parte de Inversiones viene un movimiento automático.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origen {
    Cedears,
    Cripto,
}

impl Origen {
    /// La misma clave que usa la web (`auto`).
    pub fn clave(self) -> &'static str {
        match self {
            Origen::Cedears => "cedears",
            Origen::Cripto => "crypto",
        }
    }
}

/// Un ingreso o un egreso.
#[derive(Clone, Debug)]
pub struct Movimiento {
    pub id: String,
    pub kind: Kind,
    pub fecha: NaiveDate,
    pub tipo: &'static Tipo,
    pub descr: String,
    pub monto: Pesos,
    /// La cuenta con que se cargó el monto ("7.500 + 11.200"), si fue así.
    pub calc: Option<String>,
    /// Categoría, solo en los egresos de tipo Gasto.
    pub cat: Option<String>,
    /// `Some` si viene de una compra o venta de Inversiones (no se edita desde Gastos).
    pub origen: Option<Origen>,
}

impl Movimiento {
    /// Un egreso con fecha posterior a hoy todavía no se pagó: es "pendiente".
    /// Los ingresos con fecha futura no son pendientes: cuentan como cobrados.
    pub fn es_pendiente(&self, hoy: NaiveDate) -> bool {
        self.kind == Kind::Egreso && self.fecha > hoy
    }

    /// La categoría, o `""` si no tiene (la web la muestra como "Sin categoría").
    pub fn cat_o_vacia(&self) -> &str {
        self.cat.as_deref().unwrap_or("")
    }
}

/// Una descripción ya usada, con el último tipo y categoría con que se usó (para autocompletar).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descripcion {
    pub descr: String,
    pub tipo: &'static str,
    pub cat: String,
}

/// Todos los movimientos de Gastos, en memoria.
#[derive(Clone, Debug)]
pub struct Movimientos {
    /// En el orden de la web: primero los cargados (en el orden de carga) y después los de Inversiones.
    ingresos: Vec<Movimiento>,
    egresos: Vec<Movimiento>,
    /// Desde qué fecha entran las operaciones de Inversiones (`autoFrom`).
    auto_desde: NaiveDate,
    /// Cómo se cuentan los meses (se elige en Configuración).
    modo_mes: ModoMes,
}

impl Movimientos {
    /// Lee los movimientos y las operaciones de Inversiones desde `autoFrom`.
    /// Si la base no tiene `autoFrom` (nunca se importó un gastos.json), se usa `hoy`, como la web.
    pub fn cargar(base: &Base, hoy: NaiveDate) -> Resultado<Movimientos> {
        let auto_desde = match base.config("autoFrom")? {
            Some(f) => fecha(&f)?,
            None => hoy,
        };
        let mut movs = Movimientos {
            ingresos: Vec::new(),
            egresos: Vec::new(),
            auto_desde,
            modo_mes: ModoMes::leer(base)?,
        };
        let conn = base.conexion();

        let mut stmt = conn.prepare(
            "SELECT id, kind, date, type, descr, monto_cent, calc, cat FROM movimiento ORDER BY orden",
        )?;
        let mut filas = stmt.query([])?;
        while let Some(f) = filas.next()? {
            let id: String = f.get(0)?;
            let kind_txt: String = f.get(1)?;
            let tipo_txt: String = f.get(3)?;
            let kind = Kind::desde_clave(&kind_txt).ok_or_else(|| {
                Error::Formato(format!(
                    "Movimiento {id}: \"{kind_txt}\" no es ingreso ni egreso."
                ))
            })?;
            let tipo = tipo_de(kind, &tipo_txt).ok_or_else(|| {
                Error::Formato(format!(
                    "Movimiento {id}: el tipo \"{tipo_txt}\" no existe."
                ))
            })?;
            movs.agregar(Movimiento {
                id,
                kind,
                fecha: fecha(&f.get::<_, String>(2)?)?,
                tipo,
                descr: f.get(4)?,
                monto: Pesos::desde_centavos(f.get(5)?),
                calc: f.get(6)?,
                cat: f.get(7)?,
                origen: None,
            });
        }

        // Compras y ventas de CEDEARs: "Compra SPY (10)".
        let desde = auto_desde.format("%Y-%m-%d").to_string();
        let mut stmt = conn.prepare(
            "SELECT id, date, type, ticker, qty, precio_ars_cent FROM cedear_op
             WHERE date >= ?1 ORDER BY orden",
        )?;
        let mut ops = stmt.query(params![desde])?;
        while let Some(f) = ops.next()? {
            let qty: f64 = f.get(4)?;
            let precio_ars = f.get::<_, i64>(5)? as f64 / 100.0;
            let ticker: String = f.get(3)?;
            // Igual que la web: Math.round(qty * priceArs * 100) / 100.
            let monto = Pesos::desde_centavos((qty * precio_ars * 100.0).round() as i64);
            movs.agregar_operacion(
                Origen::Cedears,
                f.get(0)?,
                &f.get::<_, String>(1)?,
                &f.get::<_, String>(2)?,
                format!("{ticker} ({})", dinero::numero(qty, 2)),
                monto,
            )?;
        }

        // Compras y ventas de BTC: "Compra BTC (0,0012)".
        let mut stmt = conn.prepare(
            "SELECT id, date, type, asset, qty, ars_cent FROM cripto_op
             WHERE date >= ?1 ORDER BY orden",
        )?;
        let mut ops = stmt.query(params![desde])?;
        while let Some(f) = ops.next()? {
            let asset: String = f.get(3)?;
            let qty: f64 = f.get(4)?;
            movs.agregar_operacion(
                Origen::Cripto,
                f.get(0)?,
                &f.get::<_, String>(1)?,
                &f.get::<_, String>(2)?,
                format!("{asset} ({})", dinero::numero(qty, 8)),
                Pesos::desde_centavos(f.get(5)?),
            )?;
        }
        Ok(movs)
    }

    fn agregar(&mut self, m: Movimiento) {
        match m.kind {
            Kind::Ingreso => self.ingresos.push(m),
            Kind::Egreso => self.egresos.push(m),
        }
    }

    /// Una compra es un egreso de tipo Inversión; una venta, un ingreso de tipo Rescate.
    fn agregar_operacion(
        &mut self,
        origen: Origen,
        id: String,
        date: &str,
        tipo_op: &str,
        que: String,
        monto: Pesos,
    ) -> Resultado<()> {
        let compra = tipo_op == "buy";
        let (kind, tipo) = if compra {
            (Kind::Egreso, "inversion")
        } else {
            (Kind::Ingreso, "rescate")
        };
        self.agregar(Movimiento {
            id: format!("{}:{id}", origen.clave()),
            kind,
            fecha: fecha(date)?,
            tipo: tipo_de(kind, tipo).expect("inversion y rescate existen"),
            descr: format!("{} {que}", if compra { "Compra" } else { "Venta" }),
            monto,
            calc: None,
            cat: None,
            origen: Some(origen),
        });
        Ok(())
    }

    /// Desde qué fecha entran las operaciones de Inversiones.
    pub fn auto_desde(&self) -> NaiveDate {
        self.auto_desde
    }

    /// Cómo se cuentan los meses.
    pub fn modo_mes(&self) -> ModoMes {
        self.modo_mes
    }

    /// Todos los movimientos de una lista, incluidos los pendientes y los de Inversiones.
    pub fn todos(&self, kind: Kind) -> &[Movimiento] {
        match kind {
            Kind::Ingreso => &self.ingresos,
            Kind::Egreso => &self.egresos,
        }
    }

    /// La lista de la pantalla: del más nuevo al más viejo (a igual fecha, el último cargado
    /// primero), sin los pendientes.
    pub fn ordenados(&self, kind: Kind, hoy: NaiveDate) -> Vec<&Movimiento> {
        mas_nuevo_primero(self.todos(kind).iter().filter(|m| !m.es_pendiente(hoy)))
    }

    /// Los egresos pendientes, el más próximo primero.
    pub fn pendientes(&self, hoy: NaiveDate) -> Vec<&Movimiento> {
        let mut v = mas_nuevo_primero(self.egresos.iter().filter(|m| m.es_pendiente(hoy)));
        v.reverse();
        v
    }

    /// Las descripciones ya usadas en una lista (solo las cargadas en Gastos), de la más reciente a
    /// la más vieja, sin repetir: dos que solo cambian en mayúsculas, tildes o espacios cuentan como
    /// una, y queda la más reciente.
    pub fn descripciones(&self, kind: Kind, hoy: NaiveDate) -> Vec<Descripcion> {
        let mut vistas = std::collections::HashSet::new();
        let mut out = Vec::new();
        for m in self.ordenados(kind, hoy) {
            if m.origen.is_some() {
                continue;
            }
            let descr = m.descr.trim();
            let clave = clave(descr);
            if clave.is_empty() || !vistas.insert(clave) {
                continue;
            }
            out.push(Descripcion {
                descr: descr.to_string(),
                tipo: m.tipo.k,
                cat: m.cat_o_vacia().to_string(),
            });
        }
        out
    }
}

impl Movimientos {
    /// Las descripciones ya usadas que contienen `texto` (sin importar mayúsculas ni tildes), para
    /// sugerirlas mientras se escribe (decisión F3b-5): primero las que empiezan así y después las
    /// demás, cada grupo de la más reciente a la más vieja, hasta `max`. Vacío si no hay texto, o si
    /// lo escrito ya es la única que coincide.
    pub fn sugerencias(
        &self,
        kind: Kind,
        texto: &str,
        hoy: NaiveDate,
        max: usize,
    ) -> Vec<Descripcion> {
        let buscado = clave(texto);
        if buscado.is_empty() {
            return Vec::new();
        }
        let (mut empiezan, mut contienen) = (Vec::new(), Vec::new());
        for d in self.descripciones(kind, hoy) {
            let p = clave(&d.descr);
            if p.starts_with(&buscado) {
                empiezan.push(d);
            } else if p.contains(&buscado) {
                contienen.push(d);
            }
        }
        empiezan.extend(contienen);
        empiezan.truncate(max);
        if empiezan.len() == 1 && clave(&empiezan[0].descr) == buscado {
            empiezan.clear();
        }
        empiezan
    }

    /// La descripción ya usada igual a `texto` (sin importar mayúsculas, tildes ni espacios), para
    /// proponer su tipo y su categoría, como el `change` de la web.
    pub fn descripcion_igual(
        &self,
        kind: Kind,
        texto: &str,
        hoy: NaiveDate,
    ) -> Option<Descripcion> {
        let buscado = clave(texto);
        if buscado.is_empty() {
            return None;
        }
        self.descripciones(kind, hoy)
            .into_iter()
            .find(|d| clave(&d.descr) == buscado)
    }
}

/// Para comparar descripciones: sin mayúsculas, sin tildes y con un solo espacio entre palabras
/// ("Compra  Carnicería " → "compra carniceria").
fn clave(descr: &str) -> String {
    plegar(&descr.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Del más nuevo al más viejo; a igual fecha, el que estaba más atrás en la lista primero.
fn mas_nuevo_primero<'a>(lista: impl Iterator<Item = &'a Movimiento>) -> Vec<&'a Movimiento> {
    let mut v: Vec<&Movimiento> = lista.collect();
    // Se da vuelta y después se ordena por fecha: el ordenamiento es estable, así que a igual
    // fecha queda el orden dado vuelta (el último cargado primero).
    v.reverse();
    v.sort_by_key(|m| std::cmp::Reverse(m.fecha));
    v
}

/// Una fecha `AAAA-MM-DD` guardada en la base.
pub(crate) fn fecha(texto: &str) -> Resultado<NaiveDate> {
    NaiveDate::parse_from_str(texto, "%Y-%m-%d")
        .map_err(|_| Error::Formato(format!("La fecha \"{texto}\" de la base no es válida.")))
}
