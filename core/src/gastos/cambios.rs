//! Cargar, editar y borrar movimientos de Gastos, con deshacer y rehacer sin límite mientras la
//! app está abierta (decisiones F3-2 y F3b-6).
//!
//! Cada cambio guarda lo necesario para volver atrás: si se cargó, qué filas; si se borró, la fila
//! entera (con su id y su orden, así vuelve al mismo lugar); si se editó, cómo estaba antes.
//! Todo pasa por `Historial::hacer`, que escribe en la base dentro de una transacción.

use std::hash::{BuildHasher, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};

use super::movimientos::fecha;
use super::{Kind, Movimiento, Valido, tipo_de};
use crate::db::Base;
use crate::dinero::Pesos;
use crate::error::{Error, Resultado};

/// Una fila de la tabla `movimiento`, completa.
#[derive(Clone, Debug, PartialEq)]
pub struct Fila {
    pub id: String,
    pub kind: Kind,
    pub fecha: NaiveDate,
    /// La clave del tipo ("gasto", "sueldo"...).
    pub tipo: &'static str,
    pub descr: String,
    pub monto: Pesos,
    pub calc: Option<String>,
    pub cat: Option<String>,
    /// Orden de carga: desempata los movimientos del mismo día.
    pub orden: i64,
}

impl Fila {
    /// Una fila nueva con lo del formulario. El orden se pone al guardarla.
    pub fn nueva(kind: Kind, v: Valido) -> Fila {
        Fila {
            id: nuevo_id(),
            kind,
            fecha: v.fecha,
            tipo: v.tipo.k,
            descr: v.descr,
            monto: v.monto,
            calc: v.calc,
            cat: v.cat,
            orden: 0,
        }
    }

    /// La misma fila con lo del formulario (para editar): conserva el id, el kind y el orden.
    pub fn con(&self, v: Valido) -> Fila {
        Fila {
            fecha: v.fecha,
            tipo: v.tipo.k,
            descr: v.descr,
            monto: v.monto,
            calc: v.calc,
            cat: v.cat,
            ..self.clone()
        }
    }

    /// Como movimiento, para mostrarla en una lista.
    pub fn movimiento(&self) -> Movimiento {
        Movimiento {
            id: self.id.clone(),
            kind: self.kind,
            fecha: self.fecha,
            tipo: tipo_de(self.kind, self.tipo).expect("tipo validado"),
            descr: self.descr.clone(),
            monto: self.monto,
            calc: self.calc.clone(),
            cat: self.cat.clone(),
            origen: None,
        }
    }

    /// Lee una fila de la base (None si no existe).
    pub fn leer(base: &Base, id: &str) -> Resultado<Option<Fila>> {
        let fila = base
            .conexion()
            .query_row(
                "SELECT id, kind, date, type, descr, monto_cent, calc, cat, orden
                 FROM movimiento WHERE id = ?1",
                [id],
                |f| {
                    Ok((
                        f.get::<_, String>(0)?,
                        f.get::<_, String>(1)?,
                        f.get::<_, String>(2)?,
                        f.get::<_, String>(3)?,
                        f.get::<_, String>(4)?,
                        f.get::<_, i64>(5)?,
                        f.get::<_, Option<String>>(6)?,
                        f.get::<_, Option<String>>(7)?,
                        f.get::<_, i64>(8)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, kind, date, tipo, descr, cent, calc, cat, orden)) = fila else {
            return Ok(None);
        };
        let kind = Kind::desde_clave(&kind)
            .ok_or_else(|| Error::Formato(format!("Movimiento {id}: kind \"{kind}\".")))?;
        let tipo = tipo_de(kind, &tipo)
            .ok_or_else(|| Error::Formato(format!("Movimiento {id}: tipo \"{tipo}\".")))?;
        Ok(Some(Fila {
            fecha: fecha(&date)?,
            id,
            kind,
            tipo: tipo.k,
            descr,
            monto: Pesos::desde_centavos(cent),
            calc,
            cat,
            orden,
        }))
    }

    fn insertar(&self, conn: &Connection) -> Resultado<()> {
        conn.execute(
            "INSERT INTO movimiento (id, kind, date, type, descr, monto_cent, calc, cat, orden)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                self.id,
                self.kind.clave(),
                self.fecha.format("%Y-%m-%d").to_string(),
                self.tipo,
                self.descr,
                self.monto.centavos(),
                self.calc,
                self.cat,
                self.orden
            ],
        )?;
        Ok(())
    }

    fn actualizar(&self, conn: &Connection) -> Resultado<()> {
        let n = conn.execute(
            "UPDATE movimiento SET date = ?2, type = ?3, descr = ?4, monto_cent = ?5, calc = ?6,
             cat = ?7 WHERE id = ?1",
            params![
                self.id,
                self.fecha.format("%Y-%m-%d").to_string(),
                self.tipo,
                self.descr,
                self.monto.centavos(),
                self.calc,
                self.cat
            ],
        )?;
        no_encontrado(n, &self.id)
    }

    fn borrar(&self, conn: &Connection) -> Resultado<()> {
        let n = conn.execute("DELETE FROM movimiento WHERE id = ?1", [&self.id])?;
        no_encontrado(n, &self.id)
    }
}

fn no_encontrado(filas: usize, id: &str) -> Resultado<()> {
    if filas == 0 {
        Err(Error::Formato(format!(
            "El movimiento {id} ya no está en la base."
        )))
    } else {
        Ok(())
    }
}

/// Un id nuevo con el formato de la web (`'g' + Date.now().toString(36) + 3 letras al azar`),
/// así lo que se exporte tiene la misma forma de siempre (decisión F3b-8).
pub fn nuevo_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    // Tres letras al azar: el hasher estándar arranca con una semilla aleatoria cada vez.
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(ms);
    let azar = h.finish() % 36u64.pow(3);
    format!("g{}{:0>3}", base36(ms), base36(azar))
}

fn base36(mut n: u64) -> String {
    const DIGITOS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut s = Vec::new();
    while n > 0 {
        s.push(DIGITOS[(n % 36) as usize]);
        n /= 36;
    }
    s.reverse();
    String::from_utf8(s).expect("ascii")
}

/// Un cambio en los movimientos.
#[derive(Clone, Debug, PartialEq)]
pub enum Cambio {
    /// Se cargaron estas filas (una o varias de una vez).
    Alta(Vec<Fila>),
    Baja(Fila),
    Edicion {
        antes: Fila,
        despues: Fila,
    },
}

impl Cambio {
    /// De qué lista es.
    pub fn kind(&self) -> Kind {
        match self {
            Cambio::Alta(filas) => filas.first().map_or(Kind::Egreso, |f| f.kind),
            Cambio::Baja(f) => f.kind,
            Cambio::Edicion { despues, .. } => despues.kind,
        }
    }

    /// Para los avisos: "la carga de «Super»", "la carga de 3 egresos", "el borrado de «Super»".
    pub fn describir(&self) -> String {
        match self {
            Cambio::Alta(filas) if filas.len() == 1 => format!("la carga de «{}»", filas[0].descr),
            Cambio::Alta(filas) => format!(
                "la carga de {} {}",
                filas.len(),
                match self.kind() {
                    Kind::Ingreso => "ingresos",
                    Kind::Egreso => "egresos",
                }
            ),
            Cambio::Baja(f) => format!("el borrado de «{}»", f.descr),
            Cambio::Edicion { antes, .. } => format!("el cambio de «{}»", antes.descr),
        }
    }

    fn aplicar(&self, conn: &Connection) -> Resultado<()> {
        match self {
            Cambio::Alta(filas) => filas.iter().try_for_each(|f| f.insertar(conn)),
            Cambio::Baja(f) => f.borrar(conn),
            Cambio::Edicion { despues, .. } => despues.actualizar(conn),
        }
    }

    fn revertir(&self, conn: &Connection) -> Resultado<()> {
        match self {
            Cambio::Alta(filas) => filas.iter().try_for_each(|f| f.borrar(conn)),
            Cambio::Baja(f) => f.insertar(conn),
            Cambio::Edicion { antes, .. } => antes.actualizar(conn),
        }
    }
}

/// Lo hecho y lo deshecho en esta sesión.
#[derive(Default)]
pub struct Historial {
    hechos: Vec<Cambio>,
    deshechos: Vec<Cambio>,
}

impl Historial {
    /// Aplica un cambio en la base y lo anota. Un cambio nuevo borra lo que se podía rehacer.
    ///
    /// En una carga, las filas reciben acá su orden (después de todas las que ya hay).
    pub fn hacer(&mut self, base: &mut Base, mut cambio: Cambio) -> Resultado<&Cambio> {
        let tx = base.conexion_mut().transaction()?;
        if let Cambio::Alta(filas) = &mut cambio {
            let ultimo: i64 =
                tx.query_row("SELECT COALESCE(MAX(orden), -1) FROM movimiento", [], |f| {
                    f.get(0)
                })?;
            for (i, f) in filas.iter_mut().enumerate() {
                f.orden = ultimo + 1 + i as i64;
            }
        }
        cambio.aplicar(&tx)?;
        tx.commit()?;
        self.deshechos.clear();
        self.hechos.push(cambio);
        Ok(self.hechos.last().expect("recién agregado"))
    }

    /// Deshace el último cambio. None si no hay nada para deshacer.
    pub fn deshacer(&mut self, base: &mut Base) -> Resultado<Option<&Cambio>> {
        let Some(cambio) = self.hechos.pop() else {
            return Ok(None);
        };
        let tx = base.conexion_mut().transaction()?;
        if let Err(e) = cambio.revertir(&tx).and_then(|_| Ok(tx.commit()?)) {
            // No se pudo: queda como estaba, para poder intentar de nuevo.
            self.hechos.push(cambio);
            return Err(e);
        }
        self.deshechos.push(cambio);
        Ok(self.deshechos.last())
    }

    /// Rehace lo último que se deshizo. None si no hay nada para rehacer.
    pub fn rehacer(&mut self, base: &mut Base) -> Resultado<Option<&Cambio>> {
        let Some(cambio) = self.deshechos.pop() else {
            return Ok(None);
        };
        let tx = base.conexion_mut().transaction()?;
        if let Err(e) = cambio.aplicar(&tx).and_then(|_| Ok(tx.commit()?)) {
            self.deshechos.push(cambio);
            return Err(e);
        }
        self.hechos.push(cambio);
        Ok(self.hechos.last())
    }

    /// Olvida todo (por ejemplo, después de importar: los cambios anteriores apuntan a datos que
    /// ya no están).
    pub fn vaciar(&mut self) {
        self.hechos.clear();
        self.deshechos.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gastos::{Borrador, Movimientos, validar};

    fn hoy() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()
    }

    fn fila(descr: &str, monto: &str) -> Fila {
        let b = Borrador {
            tipo: "gasto",
            fecha: Some(hoy()),
            descr,
            monto,
            cat: Some("supermercado"),
        };
        Fila::nueva(Kind::Egreso, validar(Kind::Egreso, &b).unwrap())
    }

    fn descripciones(base: &Base) -> Vec<String> {
        let movs = Movimientos::cargar(base, hoy()).unwrap();
        movs.ordenados(Kind::Egreso, hoy())
            .iter()
            .map(|m| format!("{} {}", m.descr, m.monto.centavos()))
            .collect()
    }

    #[test]
    fn hace_deshace_y_rehace() {
        let mut base = Base::en_memoria().unwrap();
        let mut h = Historial::default();

        h.hacer(
            &mut base,
            Cambio::Alta(vec![fila("A", "100"), fila("B", "200")]),
        )
        .unwrap();
        // El último cargado va primero.
        assert_eq!(descripciones(&base), ["B 20000", "A 10000"]);

        let a = Fila::leer(&base, &h.hechos[0].clone().filas()[0].id)
            .unwrap()
            .unwrap();
        assert_eq!(a.orden, 0);
        let editada = a.con(
            validar(
                Kind::Egreso,
                &Borrador {
                    tipo: "gasto",
                    fecha: Some(hoy()),
                    descr: "A2",
                    monto: "1 + 2",
                    cat: Some("ocio"),
                },
            )
            .unwrap(),
        );
        h.hacer(
            &mut base,
            Cambio::Edicion {
                antes: a.clone(),
                despues: editada,
            },
        )
        .unwrap();
        assert_eq!(descripciones(&base), ["B 20000", "A2 300"]);

        let b = Fila::leer(&base, &h.hechos[0].clone().filas()[1].id)
            .unwrap()
            .unwrap();
        let hecho = h.hacer(&mut base, Cambio::Baja(b)).unwrap();
        assert_eq!(hecho.describir(), "el borrado de «B»");
        assert_eq!(descripciones(&base), ["A2 300"]);

        // Deshacer el borrado lo deja en el mismo lugar (mismo orden).
        let d = h.deshacer(&mut base).unwrap().unwrap();
        assert_eq!(d.describir(), "el borrado de «B»");
        assert_eq!(descripciones(&base), ["B 20000", "A2 300"]);
        assert_eq!(
            h.deshacer(&mut base).unwrap().unwrap().describir(),
            "el cambio de «A»"
        );
        assert_eq!(descripciones(&base), ["B 20000", "A 10000"]);
        assert_eq!(
            h.deshacer(&mut base).unwrap().unwrap().describir(),
            "la carga de 2 egresos"
        );
        assert!(descripciones(&base).is_empty());
        assert!(h.deshacer(&mut base).unwrap().is_none());

        h.rehacer(&mut base).unwrap().unwrap();
        h.rehacer(&mut base).unwrap().unwrap();
        assert_eq!(descripciones(&base), ["B 20000", "A2 300"]);

        // Un cambio nuevo borra lo que se podía rehacer.
        h.hacer(&mut base, Cambio::Alta(vec![fila("C", "5")]))
            .unwrap();
        assert!(h.rehacer(&mut base).unwrap().is_none());
        assert_eq!(descripciones(&base), ["C 500", "B 20000", "A2 300"]);
    }

    #[test]
    fn sugiere_descripciones_ya_usadas() {
        let mut base = Base::en_memoria().unwrap();
        let filas = [
            "Compra supermercado",
            "Café",
            "Supermercado chino",
            "café",
            "Pago IIBB",
            "Pago IIBB",
            "Pago IIBB",
            "Compra carnicería",
            "Compra  carniceria ",
        ]
        .map(|d| fila(d, "1"))
        .to_vec();
        Historial::default()
            .hacer(&mut base, Cambio::Alta(filas))
            .unwrap();
        let movs = Movimientos::cargar(&base, hoy()).unwrap();
        let sug = |t: &str| -> Vec<String> {
            movs.sugerencias(Kind::Egreso, t, hoy(), 8)
                .into_iter()
                .map(|d| d.descr)
                .collect()
        };
        // Primero las que empiezan así; "café" y "Café" son la misma (queda la más reciente).
        assert_eq!(sug("SUPER"), ["Supermercado chino", "Compra supermercado"]);
        assert_eq!(sug("caf"), ["café"]);
        assert!(sug("cafe").is_empty(), "ya está escrita entera");
        assert!(sug("  ").is_empty());
        // Repetidas, o distintas solo en tildes o espacios: se sugieren una vez.
        assert_eq!(sug("pago"), ["Pago IIBB"]);
        assert_eq!(sug("compra car"), ["Compra  carniceria"]);
        assert!(
            sug("compra carniceria").is_empty(),
            "ya está escrita entera"
        );
        assert!(sug("super").len() <= 8);
        let igual = movs.descripcion_igual(Kind::Egreso, " compra SUPERMERCADO ", hoy());
        assert_eq!(igual.map(|d| d.cat), Some("supermercado".to_string()));
        assert!(
            movs.sugerencias(Kind::Ingreso, "super", hoy(), 8)
                .is_empty()
        );
    }

    #[test]
    fn ids_como_la_web() {
        let a = nuevo_id();
        let b = nuevo_id();
        assert!(a.starts_with('g') && a.len() >= 10, "{a}");
        assert!(
            a.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        );
        assert_ne!(a, b);
        assert_eq!(base36(35), "z");
        assert_eq!(base36(36), "10");
    }

    impl Cambio {
        fn filas(self) -> Vec<Fila> {
            match self {
                Cambio::Alta(f) => f,
                _ => vec![],
            }
        }
    }
}
