//! Deshacer y rehacer sin límite mientras la app está abierta (decisiones F3b-6 y F4c-2).
//!
//! Cada sección tiene su historial (Gastos y Inversiones): Ctrl+Z deshace solo lo de la sección
//! que se está viendo. Un cambio sabe aplicarse y revertirse en la base; el historial lo hace
//! dentro de una transacción y lo anota.

use rusqlite::Connection;

use crate::db::Base;
use crate::error::Resultado;

/// Un cambio en la base que se puede deshacer.
pub trait Reversible {
    /// Lo que se completa recién al guardarlo la primera vez (por ejemplo, el orden de carga).
    fn preparar(&mut self, _conn: &Connection) -> Resultado<()> {
        Ok(())
    }
    fn aplicar(&self, conn: &Connection) -> Resultado<()>;
    fn revertir(&self, conn: &Connection) -> Resultado<()>;
}

/// Lo hecho y lo deshecho en esta sesión.
pub struct Historial<C> {
    hechos: Vec<C>,
    deshechos: Vec<C>,
}

impl<C> Default for Historial<C> {
    fn default() -> Self {
        Historial {
            hechos: Vec::new(),
            deshechos: Vec::new(),
        }
    }
}

impl<C: Reversible> Historial<C> {
    /// Aplica un cambio en la base y lo anota. Un cambio nuevo borra lo que se podía rehacer.
    pub fn hacer(&mut self, base: &mut Base, mut cambio: C) -> Resultado<&C> {
        let tx = base.conexion_mut().transaction()?;
        cambio.preparar(&tx)?;
        cambio.aplicar(&tx)?;
        tx.commit()?;
        self.deshechos.clear();
        self.hechos.push(cambio);
        Ok(self.hechos.last().expect("recién agregado"))
    }

    /// Deshace el último cambio. None si no hay nada para deshacer.
    pub fn deshacer(&mut self, base: &mut Base) -> Resultado<Option<&C>> {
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
    pub fn rehacer(&mut self, base: &mut Base) -> Resultado<Option<&C>> {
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

    /// Lo hecho, del más viejo al último.
    pub fn hechos(&self) -> &[C] {
        &self.hechos
    }

    /// Olvida todo (por ejemplo, después de importar: los cambios anteriores apuntan a datos que
    /// ya no están).
    pub fn vaciar(&mut self) {
        self.hechos.clear();
        self.deshechos.clear();
    }
}
