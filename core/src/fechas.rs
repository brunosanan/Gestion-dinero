//! Fechas. Se usan fechas sin hora (`NaiveDate`): los movimientos tienen solo día, como en la web.

use chrono::Days;
pub use chrono::{Datelike, NaiveDate};

/// La fecha de hoy en la computadora (hora local), como `todayIso()` de la web.
/// Los cálculos la reciben de afuera, así los tests pueden usar una fecha fija.
pub fn hoy() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// El día (en la hora de la computadora) de un instante en milisegundos desde 1970, como
/// `new Date(ms)` de la web.
pub fn de_ms(ms: i64) -> Option<NaiveDate> {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.with_timezone(&chrono::Local).date_naive())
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

/// El día del mes (1 a 31).
pub fn dia(f: NaiveDate) -> u32 {
    f.day()
}

/// Una fecha escrita a mano: `"3/12/2026"`, `"03/12/26"` o `"3/12"` (de este año). También
/// acepta `-` o `.` en vez de `/`, y `AAAA-MM-DD`. `None` si no se entiende o no existe (`31/2`).
pub fn leer(texto: &str, hoy: NaiveDate) -> Option<NaiveDate> {
    let t = texto.trim();
    if let Ok(f) = NaiveDate::parse_from_str(t, "%Y-%m-%d") {
        return Some(f);
    }
    let partes: Vec<&str> = t.split(['/', '-', '.']).map(str::trim).collect();
    let num = |s: &str| -> Option<u32> {
        (!s.is_empty() && s.len() <= 4 && s.chars().all(|c| c.is_ascii_digit()))
            .then(|| s.parse().ok())
            .flatten()
    };
    let (d, m, a) = match partes.as_slice() {
        [d, m] => (num(d)?, num(m)?, hoy.year()),
        [d, m, a] => {
            let a = num(a)? as i32;
            let a = match a {
                0..=99 => 2000 + a,
                1000..=9999 => a,
                _ => return None,
            };
            (num(d)?, num(m)?, a)
        }
        _ => return None,
    };
    NaiveDate::from_ymd_opt(a, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_fechas_escritas_a_mano() {
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        let f = |a, m, d| NaiveDate::from_ymd_opt(a, m, d);
        assert_eq!(leer("3/12/2026", hoy), f(2026, 12, 3));
        assert_eq!(leer(" 03/12/26 ", hoy), f(2026, 12, 3));
        assert_eq!(leer("3/1", hoy), f(2026, 1, 3));
        assert_eq!(leer("3-1-2025", hoy), f(2025, 1, 3));
        assert_eq!(leer("2025-01-03", hoy), f(2025, 1, 3));
        assert_eq!(leer("31/2/2026", hoy), None);
        assert_eq!(leer("", hoy), None);
        assert_eq!(leer("ayer", hoy), None);
        assert_eq!(leer("3/12/202", hoy), None);
    }

    #[test]
    fn formatos() {
        let f = NaiveDate::from_ymd_opt(2025, 12, 3).unwrap();
        assert_eq!(fecha_ar(f), "03/12/2025");
        assert_eq!(dia_mes(f), "3/12");
        assert_eq!(dias(f, 30), NaiveDate::from_ymd_opt(2026, 1, 2).unwrap());
        assert_eq!(entre(f, dias(f, -3)), -3);
    }
}
