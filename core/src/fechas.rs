//! Fechas. Se usan fechas sin hora (`NaiveDate`): los movimientos tienen solo día, como en la web.

use chrono::Days;
pub use chrono::NaiveDate;

/// La fecha de hoy en la computadora (hora local), como `todayIso()` de la web.
/// Los cálculos la reciben de afuera, así los tests pueden usar una fecha fija.
pub fn hoy() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// `fecha` más (o menos) `n` días.
pub fn dias(fecha: NaiveDate, n: i64) -> NaiveDate {
    let d = Days::new(n.unsigned_abs());
    let r = if n >= 0 {
        fecha.checked_add_days(d)
    } else {
        fecha.checked_sub_days(d)
    };
    r.expect("fecha dentro del calendario")
}

/// Días de `a` a `b` (negativo si `b` es anterior).
pub fn entre(a: NaiveDate, b: NaiveDate) -> i64 {
    (b - a).num_days()
}
