//! El formulario de cargar o editar un movimiento: validarlo y la vista previa del monto
//! (como submit() y updatePreview() de web-legacy/js/views/gastos.js).

use chrono::NaiveDate;

use super::{Kind, Tipo, categoria, tipo_de};
use crate::dinero::{self, Pesos};

/// Lo que escribió el usuario, tal cual.
#[derive(Clone, Debug, Default)]
pub struct Borrador<'a> {
    pub tipo: &'a str,
    /// La fecha ya leída (None si el campo está vacío o no se entiende).
    pub fecha: Option<NaiveDate>,
    pub descr: &'a str,
    pub monto: &'a str,
    /// La categoría elegida (solo cuenta para los egresos de tipo Gasto).
    pub cat: Option<&'a str>,
}

/// Un movimiento listo para guardar.
#[derive(Clone, Debug)]
pub struct Valido {
    pub fecha: NaiveDate,
    pub tipo: &'static Tipo,
    pub descr: String,
    pub monto: Pesos,
    /// La cuenta prolija si el monto se escribió como cuenta ("7.500 + 11.200").
    pub calc: Option<String>,
    pub cat: Option<String>,
}

/// Lo más largo que puede ser una descripción (como el `maxlength` de la web).
pub const LARGO_DESCRIPCION: usize = 120;

const NO_SE_ENTIENDE: &str =
    "No se entiende el importe. Usar números con +, - o *, por ejemplo 7.500 + 11.200.";

/// Valida el formulario. El error es el mensaje para mostrar, el mismo de la web.
pub fn validar(kind: Kind, b: &Borrador) -> Result<Valido, String> {
    let ejemplo = match kind {
        Kind::Ingreso => "Sueldo Noviembre",
        Kind::Egreso => "Compra supermercado",
    };
    let tipo = tipo_de(kind, b.tipo).ok_or("Elegir el tipo.")?;
    let fecha = b
        .fecha
        .ok_or("Escribir la fecha como dd/mm/aaaa, por ejemplo 03/12/2026.")?;
    let descr = b.descr.trim();
    if descr.is_empty() {
        return Err(format!(
            "Escribir una descripción, por ejemplo \"{ejemplo}\"."
        ));
    }
    if descr.chars().count() > LARGO_DESCRIPCION {
        return Err(format!(
            "La descripción puede tener hasta {LARGO_DESCRIPCION} letras."
        ));
    }
    if b.monto.trim().is_empty() {
        return Err("Ingresar el importe.".into());
    }
    let cuenta = dinero::leer_cuenta(b.monto).ok_or(NO_SE_ENTIENDE)?;
    let monto = dinero::a_centavos(cuenta.valor);
    if monto <= Pesos::CERO {
        return Err("El importe tiene que ser mayor a cero.".into());
    }
    let pide_cat = pide_categoria(kind, tipo.k);
    let cat = if pide_cat {
        let c = b
            .cat
            .and_then(categoria)
            .ok_or("Elegir la categoría del gasto.")?;
        Some(c.k.to_string())
    } else {
        None
    };
    Ok(Valido {
        fecha,
        tipo,
        descr: descr.to_string(),
        monto,
        calc: (!cuenta.texto.is_empty()).then_some(cuenta.texto),
        cat,
    })
}

/// La categoría solo se pide para los egresos de tipo Gasto.
pub fn pide_categoria(kind: Kind, tipo: &str) -> bool {
    kind == Kind::Egreso && tipo == "gasto"
}

/// Lo que se muestra debajo del monto mientras se escribe: `"7.500 + 11.200 = $ 18.700"`.
/// `Err` con el mensaje si no se entiende; vacío si no hay nada escrito.
pub fn vista_previa(monto: &str) -> Result<String, String> {
    if monto.trim().is_empty() {
        return Ok(String::new());
    }
    let c = dinero::leer_cuenta(monto).ok_or(NO_SE_ENTIENDE)?;
    let valor = dinero::a_centavos(c.valor).fmt_monto();
    Ok(if c.texto.is_empty() {
        valor
    } else {
        format!("{} = {valor}", c.texto)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hoy() -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(2026, 12, 22)
    }

    fn gasto<'a>(descr: &'a str, monto: &'a str, cat: Option<&'a str>) -> Borrador<'a> {
        Borrador {
            tipo: "gasto",
            fecha: hoy(),
            descr,
            monto,
            cat,
        }
    }

    #[test]
    fn valida_como_la_web() {
        let v = validar(
            Kind::Egreso,
            &gasto(" Super ", "7.500 + 11.200", Some("supermercado")),
        )
        .unwrap();
        assert_eq!(v.descr, "Super");
        assert_eq!(v.monto.centavos(), 1_870_000);
        assert_eq!(v.calc.as_deref(), Some("7.500 + 11.200"));
        assert_eq!(v.cat.as_deref(), Some("supermercado"));

        let err = |b: Borrador| validar(Kind::Egreso, &b).unwrap_err();
        assert_eq!(
            err(gasto("", "1", Some("ocio"))),
            "Escribir una descripción, por ejemplo \"Compra supermercado\"."
        );
        assert_eq!(err(gasto("x", " ", Some("ocio"))), "Ingresar el importe.");
        assert_eq!(err(gasto("x", "abc", Some("ocio"))), NO_SE_ENTIENDE);
        assert_eq!(
            err(gasto("x", "5 - 5", Some("ocio"))),
            "El importe tiene que ser mayor a cero."
        );
        assert_eq!(err(gasto("x", "5", None)), "Elegir la categoría del gasto.");
        let mut sin_fecha = gasto("x", "5", Some("ocio"));
        sin_fecha.fecha = None;
        assert!(err(sin_fecha).starts_with("Escribir la fecha"));
    }

    #[test]
    fn la_categoria_solo_cuenta_en_los_gastos() {
        let b = Borrador {
            tipo: "impuesto",
            fecha: hoy(),
            descr: "IIBB",
            monto: "45.000",
            cat: Some("ocio"),
        };
        let v = validar(Kind::Egreso, &b).unwrap();
        assert_eq!(v.cat, None);
        assert_eq!(v.calc, None);
        let b = Borrador {
            tipo: "sueldo",
            ..b
        };
        assert_eq!(validar(Kind::Ingreso, &b).unwrap().tipo.k, "sueldo");
        assert!(validar(Kind::Egreso, &b).is_err());
    }

    #[test]
    fn vista_previa_del_monto() {
        assert_eq!(vista_previa(""), Ok(String::new()));
        assert_eq!(vista_previa("25.000"), Ok("$\u{a0}25.000".into()));
        assert_eq!(
            vista_previa("7.500 + 11.200,5"),
            Ok("7.500 + 11.200,5 = $\u{a0}18.700,50".into())
        );
        assert!(vista_previa("7.500 +").is_err());
    }
}
