//! Montos en pesos.
//!
//! Los pesos se guardan como **centavos enteros** (decisión P4b del plan): `$ 4.500,50` es `450050`.
//! Así las sumas son exactas; los decimales de punto flotante (`f64`) acumulan errores como
//! `0.1 + 0.2 = 0.30000000000000004`.

use std::fmt;

/// Espacio que no se corta, el mismo que pone el navegador entre `$` y el número.
const NBSP: char = '\u{a0}';

/// Lo que se muestra en lugar de un monto con "Ocultar importes" (como la web).
pub const MASCARA: &str = "•••••";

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

    /// Como `money()` de la web: `$ 1.234`, y los negativos con el signo menos tipográfico: `−$ 1.234`.
    /// Es el formato de los balances y de las tablas de meses.
    pub fn fmt_balance(self) -> String {
        if self.0 < 0 {
            format!("−{}", Pesos(-self.0).fmt_entero())
        } else {
            self.fmt_entero()
        }
    }

    /// Como `amountText()` de la web: con centavos solo si los tiene (`$ 1.234` o `$ 1.234,56`).
    pub fn fmt_monto(self) -> String {
        if self.0 % 100 != 0 {
            self.fmt_con_centavos()
        } else {
            self.fmt_entero()
        }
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
    decimal(x, 0, max_decimales)
}

/// Un monto con moneda y decimales fijos, como `Intl.NumberFormat('es-AR', { style: 'currency' })` de la
/// web: `moneda(1234.5, "US$", 0)` → `"US$ 1.235"`, `moneda(-0.5, "US$", 2)` → `"-US$ 0,50"`,
/// `moneda(10.0, "$", 2)` → `"$ 10,00"`. Sirve para dólares y para pesos que no son centavos
/// exactos (precios de mercado).
pub fn moneda(x: f64, simbolo: &str, decimales: usize) -> String {
    let n = decimal(x.abs(), decimales, decimales);
    let signo = if x < 0.0 && n.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        "-"
    } else {
        ""
    };
    format!("{signo}{simbolo}{NBSP}{n}")
}

/// Como `pct()` de la web: una variación con signo y un decimal. `0.12` → `"+12,0%"`, `-0.05` → `"−5,0%"`.
pub fn porcentaje(x: f64) -> String {
    let signo = if x > 0.0 {
        "+"
    } else if x < 0.0 {
        "−"
    } else {
        ""
    };
    format!("{signo}{}%", decimal((x * 100.0).abs(), 1, 1))
}

/// Un número escrito a la argentina, como `parseNum()` de la web: `"1.234,5"`, `"$ 1.000"`, `"1234.5"`.
/// `None` si no se entiende.
pub fn leer_numero(texto: &str) -> Option<f64> {
    let mut s: String = texto.chars().filter(|c| !c.is_whitespace()).collect();
    if let Some(r) = s.strip_prefix('$') {
        s = r.to_string();
    }
    if let Some(r) = s.strip_prefix("US$") {
        s = r.to_string();
    }
    if s.is_empty() {
        return None;
    }
    if s.contains(',') {
        s = s.replace('.', "").replacen(',', ".", 1);
    } else if es_miles_con_puntos(&s) {
        s = s.replace('.', "");
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Un monto escrito como cuenta, como `parseSum()` de la web: `"7.500 + 11.200"`, `"69.000 * 4"`.
#[derive(Clone, Debug, PartialEq)]
pub struct Cuenta {
    pub valor: f64,
    /// La cuenta prolija (`"7.500 + 11.200"`, `"69.000 × 4"`), o vacío si era un solo número.
    pub texto: String,
}

/// Lee un monto que puede ser una cuenta con `+`, `-` y `*` (o `×`); la multiplicación va primero.
/// Puede empezar con `=` (como en la planilla) o con un signo. `None` si no se entiende.
pub fn leer_cuenta(texto: &str) -> Option<Cuenta> {
    // El "−" tipográfico es el que se guarda en las cuentas prolijas ("1.000 − 500"): al editar
    // un movimiento vuelve al campo, así que se entiende como un "-" común.
    let t = texto.trim().replace('−', "-");
    let t = t.strip_prefix('=').unwrap_or(&t);
    // Se parte en números y operadores, como `split(/([+\-*×])/)`.
    let mut toks: Vec<String> = Vec::new();
    let mut actual = String::new();
    for c in t.chars() {
        if matches!(c, '+' | '-' | '*' | '×') {
            toks.push(actual.trim().to_string());
            actual.clear();
            toks.push(c.to_string());
        } else {
            actual.push(c);
        }
    }
    toks.push(actual.trim().to_string());
    toks.retain(|t| !t.is_empty());
    if toks.is_empty() {
        return None;
    }
    let es = |i: usize, ops: &[&str]| toks.get(i).is_some_and(|t| ops.contains(&t.as_str()));
    let no_negativo = |i: usize| {
        toks.get(i)
            .and_then(|t| leer_numero(t))
            .filter(|n| *n >= 0.0)
    };
    let (mut i, mut signo, mut total, mut ops) = (0, 1.0, 0.0, 0);
    let mut partes = String::new();
    if es(0, &["-", "+"]) {
        signo = if toks[0] == "-" { -1.0 } else { 1.0 };
        i = 1;
        ops += 1;
    }
    while i < toks.len() {
        let n = no_negativo(i)?;
        i += 1;
        let (mut prod, mut txt) = (n, numero(n, 2));
        while es(i, &["*", "×"]) {
            let f = no_negativo(i + 1)?;
            prod *= f;
            txt.push_str(&format!(" × {}", numero(f, 2)));
            i += 2;
            ops += 1;
        }
        total += signo * prod;
        let antes = match (partes.is_empty(), signo < 0.0) {
            (false, true) => " − ",
            (false, false) => " + ",
            (true, true) => "−",
            (true, false) => "",
        };
        partes.push_str(antes);
        partes.push_str(&txt);
        if i < toks.len() {
            if !es(i, &["+", "-"]) {
                return None;
            }
            signo = if toks[i] == "-" { -1.0 } else { 1.0 };
            i += 1;
            ops += 1;
            if i >= toks.len() {
                return None;
            }
        }
    }
    Some(Cuenta {
        valor: total,
        texto: if ops > 0 { partes } else { String::new() },
    })
}

/// Pesos con decimales a centavos, redondeando al centavo.
pub fn a_centavos(pesos: f64) -> Pesos {
    Pesos((pesos * 100.0).round() as i64)
}

/// `1.234` o `12.345.678`: grupos de 3 dígitos separados por puntos (no un decimal).
fn es_miles_con_puntos(s: &str) -> bool {
    let mut grupos = s.split('.');
    let primero = grupos.next().unwrap_or("");
    let mut resto = grupos.peekable();
    resto.peek().is_some()
        && (1..=3).contains(&primero.len())
        && primero.bytes().all(|b| b.is_ascii_digit())
        && resto.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()))
}

/// Un número con separador de miles y entre `min` y `max` decimales (sin ceros de más).
fn decimal(x: f64, min_decimales: usize, max_decimales: usize) -> String {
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
    let mut frac = frac.trim_end_matches('0').to_string();
    while frac.len() < min_decimales {
        frac.push('0');
    }
    if !frac.is_empty() {
        out.push(',');
        out.push_str(&frac);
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
    #[test]
    fn moneda_como_intl() {
        let n = |s: String| s.replace('\u{a0}', " ");
        assert_eq!(n(super::moneda(1234.5, "US$", 0)), "US$ 1.235");
        assert_eq!(n(super::moneda(-1234.5, "US$", 0)), "-US$ 1.235");
        assert_eq!(n(super::moneda(0.5, "US$", 2)), "US$ 0,50");
        assert_eq!(n(super::moneda(-0.2, "US$", 0)), "US$ 0");
        assert_eq!(n(super::moneda(1_234_567.891, "$", 2)), "$ 1.234.567,89");
        assert_eq!(n(super::moneda(0.0, "$", 0)), "$ 0");
    }

    use super::*;

    #[test]
    fn formatos_de_la_web() {
        let c = |cent| Pesos::desde_centavos(cent);
        assert_eq!(ver(c(-123_456).fmt_balance()), "−$ 1.235");
        assert_eq!(ver(c(123_456).fmt_balance()), "$ 1.235");
        assert_eq!(ver(c(123_400).fmt_monto()), "$ 1.234");
        assert_eq!(ver(c(123_456).fmt_monto()), "$ 1.234,56");
        assert_eq!(porcentaje(0.12), "+12,0%");
        assert_eq!(porcentaje(-0.0549), "−5,5%");
        assert_eq!(porcentaje(0.0), "0,0%");
        assert_eq!(porcentaje(12.5), "+1.250,0%");
    }

    #[test]
    fn lee_cuentas_como_la_web() {
        let c = |s: &str| leer_cuenta(s).map(|c| (c.valor, c.texto));
        assert_eq!(
            c("7.500 + 11.200"),
            Some((18700.0, "7.500 + 11.200".into()))
        );
        assert_eq!(c("69.000 * 4"), Some((276000.0, "69.000 × 4".into())));
        assert_eq!(
            c("=1.000+2*3 - 500"),
            Some((506.0, "1.000 + 2 × 3 − 500".into()))
        );
        assert_eq!(c("25.000"), Some((25000.0, String::new())));
        assert_eq!(c("1.234,5"), Some((1234.5, String::new())));
        assert_eq!(c("$ 1.000"), Some((1000.0, String::new())));
        assert_eq!(c("-500 + 200"), Some((-300.0, "−500 + 200".into())));
        assert_eq!(c("1.000 − 500"), Some((500.0, "1.000 − 500".into())));
        assert_eq!(c("-"), Some((0.0, String::new())));
        assert_eq!(c("7.500 +"), None);
        assert_eq!(c("7.500 ++ 2"), None);
        assert_eq!(c("abc"), None);
        assert_eq!(c("3 * "), None);
        assert_eq!(c(""), None);
        assert_eq!(a_centavos(18700.004).centavos(), 1_870_000);
        assert_eq!(a_centavos(1234.5).centavos(), 123_450);
    }

    #[test]
    fn lee_numeros_como_la_web() {
        // Los mismos casos que parseNum() en la web.
        let casos = [
            ("1.234,5", Some(1234.5)),
            ("$ 1.000", Some(1000.0)),
            ("US$12", Some(12.0)),
            ("1234.5", Some(1234.5)),
            ("1.234", Some(1234.0)),
            ("12.345.678", Some(12_345_678.0)),
            ("1.23", Some(1.23)),
            ("12000", Some(12000.0)),
            (" 7 500 ", Some(7500.0)),
            ("", None),
            ("abc", None),
            ("1,2,3", None),
        ];
        for (texto, esperado) in casos {
            assert_eq!(leer_numero(texto), esperado, "leer_numero({texto:?})");
        }
    }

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
