//! El calendario de las fechas de los formularios (Gastos e Inversiones) y lo que hacen +, − y H.

use gestion_core::fechas::{self, NaiveDate};
use gestion_core::gastos::Mes;

use crate::DiaCal;

const MESES_LARGOS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// El título ("diciembre 2026") y los 42 días del mes `mes`, con `elegida` marcada.
pub fn armar(mes: Mes, elegida: Option<NaiveDate>, hoy: NaiveDate) -> (String, Vec<DiaCal>) {
    let titulo = format!("{} {}", MESES_LARGOS[mes.mes as usize - 1], mes.anio);
    let dias = mes
        .calendario()
        .iter()
        .map(|&d| DiaCal {
            n: fechas::dia(d) as i32,
            iso: d.format("%Y-%m-%d").to_string().into(),
            fuera: Mes::de(d) != mes,
            hoy: d == hoy,
            elegido: Some(d) == elegida,
        })
        .collect();
    (titulo, dias)
}

/// + / − un día desde lo escrito (o desde hoy si no se entiende); 0 vuelve a hoy.
pub fn mover(escrita: &str, n: i32, hoy: NaiveDate) -> NaiveDate {
    if n == 0 {
        return hoy;
    }
    let actual = fechas::leer(escrita, hoy).unwrap_or(hoy);
    fechas::dias(actual, i64::from(n))
}
