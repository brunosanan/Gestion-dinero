//! Búsqueda en las listas de ingresos y egresos (Ctrl+F, decisión F3-3).
//!
//! Un movimiento coincide si su descripción contiene el texto, sin importar mayúsculas ni tildes
//! ("cafe" encuentra "Café"), o si el texto es un monto y el movimiento es de ese monto. Con
//! "Aproximado", el monto puede estar hasta un 15% arriba o abajo.

use super::Movimiento;
use crate::dinero;

/// Cuánto se puede alejar el monto con "Aproximado".
pub const MARGEN_APROXIMADO: f64 = 0.15;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Busqueda {
    texto: String,
    monto: Option<f64>,
    aproximado: bool,
}

impl Busqueda {
    pub fn nueva(texto: &str, aproximado: bool) -> Busqueda {
        let texto = texto.trim();
        Busqueda {
            texto: plegar(texto),
            monto: dinero::leer_numero(texto).filter(|n| *n >= 0.0),
            aproximado,
        }
    }

    /// Sin texto: no filtra nada.
    pub fn vacia(&self) -> bool {
        self.texto.is_empty()
    }

    pub fn coincide(&self, m: &Movimiento) -> bool {
        if self.vacia() || plegar(&m.descr).contains(&self.texto) {
            return true;
        }
        let Some(buscado) = self.monto else {
            return false;
        };
        let monto = m.monto.en_pesos();
        if self.aproximado {
            (monto - buscado).abs() <= buscado * MARGEN_APROXIMADO
        } else {
            (monto - buscado).abs() < 0.005
        }
    }
}

/// En minúsculas y sin tildes, para comparar: "Café Ñandú" → "cafe nandu".
pub fn plegar(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            otro => otro,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dinero::Pesos;
    use crate::gastos::{Kind, tipo_de};
    use chrono::NaiveDate;

    fn mov(descr: &str, cent: i64) -> Movimiento {
        Movimiento {
            id: "e1".into(),
            kind: Kind::Egreso,
            fecha: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            tipo: tipo_de(Kind::Egreso, "gasto").unwrap(),
            descr: descr.into(),
            monto: Pesos::desde_centavos(cent),
            calc: None,
            cat: None,
            origen: None,
        }
    }

    #[test]
    fn por_descripcion_sin_tildes_ni_mayusculas() {
        let m = mov("Café con Ñoquis", 350_000);
        assert!(Busqueda::nueva("cafe", false).coincide(&m));
        assert!(Busqueda::nueva("ÑOQUI", false).coincide(&m));
        assert!(Busqueda::nueva("  ", false).coincide(&m), "vacía no filtra");
        assert!(!Busqueda::nueva("té", false).coincide(&m));
    }

    #[test]
    fn por_monto_exacto_o_aproximado() {
        let m = mov("Super", 1_150_000); // $ 11.500
        assert!(Busqueda::nueva("11.500", false).coincide(&m));
        assert!(Busqueda::nueva("11500", false).coincide(&m));
        assert!(!Busqueda::nueva("10.000", false).coincide(&m));
        // 10.000 ± 15% = 8.500 a 11.500: entra justo.
        assert!(Busqueda::nueva("10.000", true).coincide(&m));
        assert!(!Busqueda::nueva("9.000", true).coincide(&m));
        assert!(Busqueda::nueva("$ 13.000", true).coincide(&m));
    }
}
