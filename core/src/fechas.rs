//! Fechas. Se usan fechas sin hora (`NaiveDate`): los movimientos tienen solo día, como en la web.

pub use chrono::NaiveDate;
use chrono::{Datelike, Days};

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

/// Como `dateAr()` de la web: `"03/12/2025"`.
pub fn fecha_ar(f: NaiveDate) -> String {
    f.format("%d/%m/%Y").to_string()
}

/// Día y mes sin ceros, como `dm()` de la web: `"3/12"`.
pub fn dia_mes(f: NaiveDate) -> String {
    format!("{}/{}", f.day(), f.month())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatos() {
        let f = NaiveDate::from_ymd_opt(2025, 12, 3).unwrap();
        assert_eq!(fecha_ar(f), "03/12/2025");
        assert_eq!(dia_mes(f), "3/12");
        assert_eq!(dias(f, 30), NaiveDate::from_ymd_opt(2026, 1, 2).unwrap());
        assert_eq!(entre(f, dias(f, -3)), -3);
    }
}
