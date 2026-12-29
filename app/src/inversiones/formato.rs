//! Formatos de Inversiones, como `web-legacy/js/lib/format.js`, y atajos para armar las celdas de
//! las tablas.
//!
//! Como en la web, los precios de mercado se ven siempre y los montos de tu cartera se tapan con
//! "Ocultar importes".

use gestion_core::dinero::{MASCARA, moneda, numero, porcentaje};
use gestion_core::fechas::NaiveDate;

use crate::{CeldaUi, ColUi};

/// `usd0R`, `usd2R`, `ars0R`, `ars2R`: precios de mercado, siempre visibles.
pub fn usd(x: f64, decimales: usize) -> String {
    moneda(x, "US$", decimales)
}

pub fn ars(x: f64, decimales: usize) -> String {
    moneda(x, "$", decimales)
}

/// `pct()`: `+12,3%`, `−4,0%`.
pub fn pct(x: f64) -> String {
    porcentaje(x)
}

/// `pct(x).replace('+', '')`: un peso o una parte, sin el `+`.
pub fn parte(x: f64) -> String {
    porcentaje(x).replace('+', "")
}

/// `plain()`: hasta 2 decimales, sin ceros de más.
pub fn plano(x: f64) -> String {
    numero(x, 2)
}

/// `cls()`: 1 verde si sube, 2 rojo si baja.
pub fn tono(x: f64) -> i32 {
    if x > 0.0 {
        1
    } else if x < 0.0 {
        2
    } else {
        0
    }
}

/// "AAAA-MM-DD" → "DD/MM/AAAA" (`dateAr()`).
pub fn fecha_texto(iso: &str) -> String {
    match iso.split('-').collect::<Vec<_>>()[..] {
        [a, m, d] => format!("{d}/{m}/{a}"),
        _ => iso.to_string(),
    }
}

pub fn fecha(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

const MESES: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

/// "AAAA-MM" → "ene 25" o, largo, "ene 2025" (`monthLabel()`).
pub fn mes(m: &str, largo: bool) -> String {
    let (a, n) = m.split_once('-').unwrap_or((m, "1"));
    let nombre = MESES[n.parse::<usize>().unwrap_or(1).clamp(1, 12) - 1];
    if largo {
        format!("{nombre} {a}")
    } else {
        format!("{nombre} {}", &a[a.len().saturating_sub(2)..])
    }
}

/// Los montos de tu cartera (`usd0`, `ars0`, `qtyH`...): se tapan con "Ocultar importes".
#[derive(Clone, Copy)]
pub struct Montos {
    pub ocultar: bool,
}

impl Montos {
    fn tapar(self, s: String) -> String {
        if self.ocultar { MASCARA.into() } else { s }
    }
    pub fn usd0(self, x: f64) -> String {
        self.tapar(usd(x, 0))
    }
    pub fn usd2(self, x: f64) -> String {
        self.tapar(usd(x, 2))
    }
    /// `usdA()`: con centavos los montos chicos (menos de 10.000 dólares).
    pub fn usd_a(self, x: f64) -> String {
        if x.abs() < 10000.0 {
            self.usd2(x)
        } else {
            self.usd0(x)
        }
    }
    pub fn ars0(self, x: f64) -> String {
        self.tapar(ars(x, 0))
    }
    pub fn ars2(self, x: f64) -> String {
        self.tapar(ars(x, 2))
    }
    /// `signed(x, usd0)` / `signed(x, usd2)`: `+US$ 120`, `−US$ 40`.
    pub fn signo_usd(self, x: f64, decimales: usize) -> String {
        let s = if x > 0.0 {
            "+"
        } else if x < 0.0 {
            "−"
        } else {
            ""
        };
        self.tapar(format!("{s}{}", usd(x.abs(), decimales)))
    }
    /// `signed(x, usdA(x))`.
    pub fn signo_usd_a(self, x: f64) -> String {
        self.signo_usd(x, if x.abs() < 10000.0 { 2 } else { 0 })
    }
    /// `qtyH()`: cantidades de CEDEARs.
    pub fn cant(self, x: f64) -> String {
        self.tapar(plano(x))
    }
    /// `btcH()`: cantidades de BTC, hasta 8 decimales.
    pub fn btc(self, x: f64) -> String {
        self.tapar(numero(x, 8))
    }
}

/* ---------- Celdas y columnas ---------- */

/// Una celda con un texto.
pub fn celda(texto: impl Into<String>) -> CeldaUi {
    CeldaUi {
        texto: texto.into().into(),
        color: -1,
        ..Default::default()
    }
}

/// Una celda vacía.
pub fn nada() -> CeldaUi {
    celda("")
}

/// Para encadenar: `celda("x").sub("y").negrita()`.
pub trait Celda {
    fn sub(self, s: impl Into<String>) -> Self;
    fn tono(self, t: i32) -> Self;
    fn negrita(self) -> Self;
    fn color(self, c: i32) -> Self;
}

impl Celda for CeldaUi {
    fn sub(mut self, s: impl Into<String>) -> Self {
        self.sub = s.into().into();
        self
    }
    fn tono(mut self, t: i32) -> Self {
        self.tono = t;
        self
    }
    fn negrita(mut self) -> Self {
        self.negrita = true;
        self
    }
    fn color(mut self, c: i32) -> Self {
        self.color = c;
        self
    }
}

/// "Compra" (azul) o "Venta" (amarilla).
pub fn tipo_op(compra: bool) -> CeldaUi {
    CeldaUi {
        etiqueta: if compra { 1 } else { 2 },
        ..celda(if compra { "Compra" } else { "Venta" })
    }
}

/// Un recuadro para escribir un valor, con `guia` adentro mientras está vacío.
pub fn entrada(guia: &str) -> CeldaUi {
    CeldaUi {
        entrada: true,
        ..celda(guia)
    }
}

/// Una columna de ancho fijo, con el texto a la derecha (números).
pub fn col(texto: &str, ancho: f32) -> ColUi {
    ColUi {
        texto: texto.into(),
        ancho,
        minimo: 0.0,
        izq: false,
    }
}

/// Una columna de ancho fijo con el texto a la izquierda.
pub fn col_izq(texto: &str, ancho: f32) -> ColUi {
    ColUi {
        izq: true,
        ..col(texto, ancho)
    }
}

/// Una columna que se estira, con un ancho mínimo.
pub fn col_flex(texto: &str, minimo: f32, izq: bool) -> ColUi {
    ColUi {
        texto: texto.into(),
        ancho: 0.0,
        minimo,
        izq,
    }
}

/// El número de color de la web (`s1`…`s8`; 0 es `s-other`).
pub fn color(slot: &str) -> i32 {
    slot.strip_prefix('s')
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatos_como_la_web() {
        let n = |s: String| s.replace('\u{a0}', " ");
        let m = Montos { ocultar: false };
        assert_eq!(n(m.signo_usd(-1234.4, 0)), "−US$ 1.234");
        assert_eq!(n(m.usd_a(9999.5)), "US$ 9.999,50");
        assert_eq!(parte(0.4567), "45,7%");
        assert_eq!(mes("2025-03", false), "mar 25");
        assert_eq!(mes("2025-12", true), "dic 2025");
        assert_eq!(fecha_texto("2026-01-05"), "05/01/2026");
        assert_eq!(color("s7"), 7);
        assert_eq!(color("s-other"), 0);
        assert_eq!(Montos { ocultar: true }.usd0(5.0), MASCARA);
    }
}
