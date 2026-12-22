//! Lectura tolerante de valores JSON, imitando a JavaScript (`Number(x)`, `String(x || '')`),
//! para aceptar exactamente lo mismo que acepta la versión web.

use std::collections::HashSet;

use chrono::NaiveDate;
use serde_json::Value;

/// Como `Number(x)` de JS para lo que puede aparecer en estos archivos: números o texto con un número.
/// Devuelve None si no es un número finito.
pub fn numero(v: Option<&Value>) -> Option<f64> {
    let n = match v? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) if s.trim().is_empty() => 0.0,
        Value::String(s) => s.trim().parse().ok()?,
        _ => return None,
    };
    n.is_finite().then_some(n)
}

/// Un número mayor que cero.
pub fn positivo(v: Option<&Value>) -> Option<f64> {
    numero(v).filter(|n| *n > 0.0)
}

/// Texto, si el valor es un texto no vacío.
pub fn texto(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// Como `String(x).slice(0, max)`: también convierte números a texto.
pub fn texto_recortado(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    };
    s.chars().take(max).collect()
}

/// Una fecha `AAAA-MM-DD` que existe en el calendario.
pub fn fecha(v: Option<&Value>) -> Result<String, String> {
    let s = texto(v).ok_or("falta la fecha")?;
    let formato_ok = s.len() == 10
        && s.char_indices().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == '-'
            } else {
                c.is_ascii_digit()
            }
        });
    if !formato_ok {
        return Err(format!("fecha con formato inválido: \"{s}\""));
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| format!("la fecha {s} no existe"))?;
    Ok(s.to_string())
}

/// Un mes `AAAA-MM`.
pub fn mes(v: Option<&Value>) -> Option<String> {
    let s = texto(v)?;
    let ok = s.len() == 7
        && s.char_indices()
            .all(|(i, c)| if i == 4 { c == '-' } else { c.is_ascii_digit() });
    ok.then(|| s.to_string())
}

/// Un ticker como los que acepta la web: `^[A-Z0-9.\-]{1,10}$`.
pub fn es_ticker(s: &str) -> bool {
    (1..=10).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '.' || c == '-')
}

/// Pesos a centavos, redondeando.
pub fn a_centavos(pesos: f64) -> i64 {
    (pesos * 100.0).round() as i64
}

/// La fila como texto corto, para mostrar en el informe.
pub fn resumen(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 140 {
        format!("{}…", s.chars().take(140).collect::<String>())
    } else {
        s
    }
}

/// Reparte ids: usa el del archivo si es único y, si falta o se repite, genera uno nuevo.
pub struct Ids {
    usados: HashSet<String>,
    prefijo: char,
    siguiente: usize,
}

impl Ids {
    pub fn new(prefijo: char) -> Self {
        Ids {
            usados: HashSet::new(),
            prefijo,
            siguiente: 1,
        }
    }

    /// Devuelve el id y, si hubo que cambiarlo porque se repetía, el id original.
    pub fn asignar(&mut self, v: Option<&Value>) -> (String, Option<String>) {
        let original = texto_recortado(v, 64);
        if !original.is_empty() && self.usados.insert(original.clone()) {
            return (original, None);
        }
        let nuevo = loop {
            let candidato = format!("{}imp{}", self.prefijo, self.siguiente);
            self.siguiente += 1;
            if self.usados.insert(candidato.clone()) {
                break candidato;
            }
        };
        let repetido = (!original.is_empty()).then_some(original);
        (nuevo, repetido)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numeros_como_en_js() {
        assert_eq!(numero(Some(&json!(1500))), Some(1500.0));
        assert_eq!(numero(Some(&json!("1500"))), Some(1500.0));
        assert_eq!(numero(Some(&json!(""))), Some(0.0));
        assert_eq!(numero(Some(&json!("abc"))), None);
        assert_eq!(numero(None), None);
        assert_eq!(positivo(Some(&json!(0))), None);
    }

    #[test]
    fn fechas() {
        assert!(fecha(Some(&json!("2026-02-28"))).is_ok());
        assert!(fecha(Some(&json!("2026-02-30"))).is_err());
        assert!(fecha(Some(&json!("28/02/2026"))).is_err());
        assert!(fecha(None).is_err());
    }

    #[test]
    fn tickers() {
        assert!(es_ticker("SPY"));
        assert!(es_ticker("BRK.B"));
        assert!(!es_ticker("spy"));
        assert!(!es_ticker(""));
        assert!(!es_ticker("ABCDEFGHIJK"));
    }

    #[test]
    fn ids_repetidos() {
        let mut ids = Ids::new('g');
        assert_eq!(ids.asignar(Some(&json!("a"))), ("a".into(), None));
        assert_eq!(
            ids.asignar(Some(&json!("a"))),
            ("gimp1".into(), Some("a".into()))
        );
        assert_eq!(ids.asignar(None), ("gimp2".into(), None));
    }
}
