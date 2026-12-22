//! Montos en pesos.
//!
//! Los pesos se guardan como **centavos enteros** (decisión P4b del plan): `$ 4.500,50` es `450050`.
//! Así las sumas son exactas; los decimales de punto flotante (`f64`) acumulan errores como
//! `0.1 + 0.2 = 0.30000000000000004`.

use std::fmt;

/// Espacio que no se corta, el mismo que pone el navegador entre `$` y el número.
const NBSP: char = '\u{a0}';

/// Un monto en pesos, guardado en centavos.
///
/// `#[derive(...)]` le pide al compilador que escriba solo el código para copiarlo,
/// compararlo, ordenarlo y mostrarlo en modo depuración.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pesos(i64);

impl Pesos {
    pub const CERO: Pesos = Pesos(0);

    /// Crea un monto a partir de centavos: `Pesos::desde_centavos(450050)` es `$ 4.500,50`.
    pub const fn desde_centavos(centavos: i64) -> Self {
        Pesos(centavos)
    }

    /// Los centavos, tal como se guardan en la base.
    pub const fn centavos(self) -> i64 {
        self.0
    }

    /// El monto en pesos con decimales (`450050` → `4500.5`), para promedios y porcentajes.
    /// Las sumas se hacen siempre en centavos; esto es solo para dividir.
    pub fn en_pesos(self) -> f64 {
        self.0 as f64 / 100.0
    }

    /// Formato sin decimales, como `ars0` de la versión web: `$ 1.234`.
    /// Redondea al peso más cercano; los 50 centavos se alejan del cero (como `Intl` en el navegador).
    pub fn fmt_entero(self) -> String {
        let pesos = (self.0.unsigned_abs() + 50) / 100;
        con_signo(self.0 < 0 && pesos > 0, format!("${NBSP}{}", miles(pesos)))
    }

    /// Formato con centavos, como `ars2` de la versión web: `$ 1.234,56`.
    pub fn fmt_con_centavos(self) -> String {
        let abs = self.0.unsigned_abs();
        let texto = format!("${NBSP}{},{:02}", miles(abs / 100), abs % 100);
        con_signo(self.0 < 0, texto)
    }
}

/// Las sumas y restas de montos dan otro monto.
impl std::ops::Add for Pesos {
    type Output = Pesos;
    fn add(self, otro: Pesos) -> Pesos {
        Pesos(self.0 + otro.0)
    }
}

impl std::ops::Sub for Pesos {
    type Output = Pesos;
    fn sub(self, otro: Pesos) -> Pesos {
        Pesos(self.0 - otro.0)
    }
}

/// `a += b` y `a -= b`.
impl std::ops::AddAssign for Pesos {
    fn add_assign(&mut self, otro: Pesos) {
        self.0 += otro.0;
    }
}

impl std::ops::SubAssign for Pesos {
    fn sub_assign(&mut self, otro: Pesos) {
        self.0 -= otro.0;
    }
}

/// Permite sumar una lista de montos con `.sum()`.
impl std::iter::Sum for Pesos {
    fn sum<I: Iterator<Item = Pesos>>(iter: I) -> Pesos {
        iter.fold(Pesos::CERO, |acc, p| acc + p)
    }
}

/// `format!("{monto}")` muestra el formato con centavos.
impl fmt::Display for Pesos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.fmt_con_centavos())
    }
}

/// Una cantidad (de CEDEARs, de BTC...) como la escribe `toLocaleString('es-AR')` en la web:
/// separador de miles `.`, coma decimal y hasta `max_decimales`, sin ceros de más.
/// `numero(1234.0, 2)` → `"1.234"`, `numero(2.5, 2)` → `"2,5"`, `numero(0.00123456, 8)` → `"0,00123456"`.
///
/// Redondea como el navegador: sobre el número escrito en decimal más corto, y el 5 redondea
/// para arriba (`2.675` → `"2,68"`, aunque en binario sea 2,67499…).
pub fn numero(x: f64, max_decimales: usize) -> String {
    let texto = format!("{}", x.abs());
    let (entera, decimales) = texto.split_once('.').unwrap_or((&texto, ""));
    let mut digitos: Vec<u8> = entera
        .bytes()
        .chain(decimales.bytes())
        .map(|b| b - b'0')
        .collect();
    let mut largo_entera = entera.len();
    let corte = largo_entera + max_decimales.min(decimales.len());
    let sube = decimales.len() > max_decimales && digitos[corte] >= 5;
    digitos.truncate(corte);
    if sube {
        // Se suma 1 en el último dígito que queda, llevando lo que haga falta.
        let mut i = corte;
        loop {
            if i == 0 {
                digitos.insert(0, 1);
                largo_entera += 1;
                break;
            }
            i -= 1;
            if digitos[i] == 9 {
                digitos[i] = 0;
            } else {
                digitos[i] += 1;
                break;
            }
        }
    }
    let n_entera: String = digitos[..largo_entera]
        .iter()
        .map(|d| char::from(b'0' + d))
        .collect();
    let n_entera = n_entera.trim_start_matches('0');
    let mut out = miles(n_entera.parse().unwrap_or(0));
    let frac: String = digitos[largo_entera..]
        .iter()
        .map(|d| char::from(b'0' + d))
        .collect();
    let frac = frac.trim_end_matches('0');
    if !frac.is_empty() {
        out.push(',');
        out.push_str(frac);
    }
    let es_cero = out == "0";
    con_signo(x < 0.0 && !es_cero, out)
}

/// `1234567` → `"1.234.567"`.
fn miles(n: u64) -> String {
    let digitos = n.to_string();
    let mut out = String::with_capacity(digitos.len() + digitos.len() / 3);
    for (i, c) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

fn con_signo(negativo: bool, texto: String) -> String {
    if negativo { format!("-{texto}") } else { texto }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cantidades_como_el_navegador() {
        // Los mismos casos se probaron en Node con toLocaleString('es-AR').
        let casos = [
            (1.0, 2, "1"),
            (12.5, 2, "12,5"),
            (1234.0, 2, "1.234"),
            (1234567.891, 2, "1.234.567,89"),
            (1234567.891, 8, "1.234.567,891"),
            (0.005, 2, "0,01"),
            (2.675, 2, "2,68"),
            (1.005, 2, "1,01"),
            (9.999, 2, "10"),
            (999.996, 2, "1.000"),
            (1e-7, 2, "0"),
            (1e-7, 8, "0,0000001"),
            (0.00012345678, 8, "0,00012346"),
            (0.123456789, 8, "0,12345679"),
        ];
        for (x, dec, esperado) in casos {
            assert_eq!(numero(x, dec), esperado, "numero({x}, {dec})");
        }
    }

    /// En los tests se compara con un espacio común para que se lea mejor.
    fn ver(s: String) -> String {
        s.replace(NBSP, " ")
    }

    #[test]
    fn formato_entero() {
        assert_eq!(ver(Pesos::desde_centavos(0).fmt_entero()), "$ 0");
        assert_eq!(ver(Pesos::desde_centavos(450_000).fmt_entero()), "$ 4.500");
        assert_eq!(
            ver(Pesos::desde_centavos(123_456_789).fmt_entero()),
            "$ 1.234.568"
        );
        assert_eq!(ver(Pesos::desde_centavos(-150).fmt_entero()), "-$ 2");
        assert_eq!(ver(Pesos::desde_centavos(-49).fmt_entero()), "$ 0");
    }

    #[test]
    fn formato_con_centavos() {
        assert_eq!(
            ver(Pesos::desde_centavos(450_050).fmt_con_centavos()),
            "$ 4.500,50"
        );
        assert_eq!(ver(Pesos::desde_centavos(5).fmt_con_centavos()), "$ 0,05");
        assert_eq!(
            ver(Pesos::desde_centavos(-100_000_000).fmt_con_centavos()),
            "-$ 1.000.000,00"
        );
    }

    #[test]
    fn sumas_exactas() {
        // Con f64, 0.1 + 0.2 no da 0.3. Con centavos, sí.
        let total: Pesos = [10, 20].into_iter().map(Pesos::desde_centavos).sum();
        assert_eq!(total, Pesos::desde_centavos(30));
        assert_eq!(
            Pesos::desde_centavos(100) - Pesos::desde_centavos(250),
            Pesos::desde_centavos(-150)
        );
    }
}
