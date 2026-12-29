//! Los "meses" de la app (Gastos, Aportes y Plan). En Configuración se elige cómo se cuentan
//! (`ModoMes`): del 1 a fin de mes, o de cobro a cobro, que es lo que sigue.
//!
//! Cada cobro de Sueldo empieza un mes, que dura hasta el día antes del cobro siguiente. Portado de `periods()` de `web-legacy/js/model/gastos.js`.
//!
//! - El mes se llama como el mes en que cae la mayor parte: se mira la fecha 15 días después del
//!   cobro. Así el Sueldo Octubre cobrado el 3/11 abre "noviembre", y uno cobrado el 23/12 abre "enero".
//! - Si dos cobros darían el mismo mes (por ejemplo, Julio y Agosto cobrados juntos), quedan en uno solo.
//! - Lo anterior al primer sueldo se agrupa por mes de calendario.
//! - Un sueldo con fecha futura ya abre su mes (y cierra el anterior): sirve para ver cuánto se
//!   gasta con cada sueldo.

use std::fmt;

use chrono::{Datelike, NaiveDate};

use super::{Kind, Movimientos};
use crate::db::Base;
use crate::error::Resultado;
use crate::fechas::dias;

/// Clave de `config` donde se guarda cómo se cuentan los meses. Es una preferencia de la PC: no
/// cambia al restaurar un backup (decisión M-5).
pub(crate) const CLAVE_MODO: &str = "meses";

/// Cómo se cuentan los meses en toda la app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModoMes {
    /// Cada cobro de Sueldo empieza un mes (sin sueldos cargados, son los del calendario).
    #[default]
    Cobro,
    /// Del 1 al último día.
    Calendario,
}

impl ModoMes {
    /// El elegido en Configuración; si nunca se eligió, de cobro a cobro.
    pub fn leer(base: &Base) -> Resultado<ModoMes> {
        Ok(match base.config(CLAVE_MODO)?.as_deref() {
            Some("calendario") => ModoMes::Calendario,
            _ => ModoMes::Cobro,
        })
    }

    pub fn guardar(self, base: &Base) -> Resultado<()> {
        base.guardar_config(
            CLAVE_MODO,
            match self {
                ModoMes::Cobro => "cobro",
                ModoMes::Calendario => "calendario",
            },
        )
    }
}

/// Un mes, como la clave `AAAA-MM` de la web. Se ordena como las fechas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mes {
    pub anio: i32,
    /// De 1 a 12.
    pub mes: u32,
}

impl Mes {
    /// El mes de calendario de una fecha.
    pub fn de(fecha: NaiveDate) -> Mes {
        Mes {
            anio: fecha.year(),
            mes: fecha.month(),
        }
    }

    pub fn siguiente(self) -> Mes {
        if self.mes == 12 {
            Mes {
                anio: self.anio + 1,
                mes: 1,
            }
        } else {
            Mes {
                anio: self.anio,
                mes: self.mes + 1,
            }
        }
    }

    pub fn primer_dia(self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.anio, self.mes, 1)
            .expect("un mes de 1 a 12 siempre tiene día 1")
    }

    pub fn ultimo_dia(self) -> NaiveDate {
        dias(self.siguiente().primer_dia(), -1)
    }

    pub fn anterior(self) -> Mes {
        if self.mes == 1 {
            Mes {
                anio: self.anio - 1,
                mes: 12,
            }
        } else {
            Mes {
                anio: self.anio,
                mes: self.mes - 1,
            }
        }
    }

    /// Los 42 días de la grilla de un calendario (6 semanas de lunes a domingo) que muestra este
    /// mes: empieza el lunes de la semana del día 1.
    pub fn calendario(self) -> [NaiveDate; 42] {
        let primero = self.primer_dia();
        let lunes = dias(
            primero,
            -i64::from(primero.weekday().num_days_from_monday()),
        );
        std::array::from_fn(|i| dias(lunes, i as i64))
    }

    /// Como `monthLabel()` de la web: `"dic 2025"` (largo) o `"dic 25"`.
    pub fn etiqueta(self, largo: bool) -> String {
        let nombre = MESES[self.mes as usize - 1];
        if largo {
            format!("{nombre} {}", self.anio)
        } else {
            format!("{nombre} {:02}", self.anio.rem_euclid(100))
        }
    }
}

/// Nombres cortos de los meses, como la web.
pub const MESES: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

/// `2026-03`, como la web.
impl fmt::Display for Mes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.anio, self.mes)
    }
}

/// Dónde empieza un mes de sueldo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inicio {
    pub mes: Mes,
    /// La fecha del cobro.
    pub desde: NaiveDate,
}

/// Desde cuándo hasta cuándo va un mes del resumen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InfoMes {
    pub desde: NaiveDate,
    /// El último día, o `None` si es el último mes de sueldo, que sigue abierto hasta el próximo cobro.
    pub hasta: Option<NaiveDate>,
    /// `true` si lo empezó un sueldo; `false` si es un mes de calendario (antes del primer sueldo).
    pub de_sueldo: bool,
}

/// Los meses de sueldo, calculados con los cobros de Sueldo. Sin ninguno (`default()`), todos los
/// meses son de calendario.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Periodos {
    inicios: Vec<Inicio>,
}

impl Periodos {
    pub fn calcular(movs: &Movimientos) -> Periodos {
        if movs.modo_mes() == ModoMes::Calendario {
            return Periodos::default();
        }
        let mut cobros: Vec<NaiveDate> = movs
            .todos(Kind::Ingreso)
            .iter()
            .filter(|m| m.tipo.abre_mes)
            .map(|m| m.fecha)
            .collect();
        cobros.sort();
        let mut inicios: Vec<Inicio> = Vec::new();
        for desde in cobros {
            let mes = Mes::de(dias(desde, 15));
            if inicios.last().is_none_or(|u| mes > u.mes) {
                inicios.push(Inicio { mes, desde });
            }
        }
        Periodos { inicios }
    }

    /// Los meses de sueldo, del más viejo al más nuevo.
    pub fn inicios(&self) -> &[Inicio] {
        &self.inicios
    }

    /// A qué mes del resumen pertenece una fecha.
    pub fn mes_de(&self, fecha: NaiveDate) -> Mes {
        self.inicios
            .iter()
            .rev()
            .find(|s| fecha >= s.desde)
            .map_or_else(|| Mes::de(fecha), |s| s.mes)
    }

    /// Si el mes existe: después del primer sueldo, solo los que abrió un cobro. Uno sin cobro no
    /// existe, porque el anterior sigue abierto hasta el cobro siguiente.
    pub fn existe(&self, mes: Mes) -> bool {
        self.inicios.first().is_none_or(|p| mes < p.mes)
            || self.inicios.iter().any(|s| s.mes == mes)
    }

    /// Desde cuándo hasta cuándo va un mes del resumen.
    pub fn info(&self, mes: Mes) -> InfoMes {
        if let Some(i) = self.inicios.iter().position(|s| s.mes == mes) {
            let mut desde = self.inicios[i].desde;
            // Lo de antes del primer sueldo que cae en su mismo mes de calendario queda en este mes.
            if i == 0 && mes.primer_dia() < desde {
                desde = mes.primer_dia();
            }
            return InfoMes {
                desde,
                hasta: self.inicios.get(i + 1).map(|s| dias(s.desde, -1)),
                de_sueldo: true,
            };
        }
        // Mes de calendario (antes del primer sueldo): termina a fin de mes o el día antes del primer sueldo.
        let mut hasta = mes.ultimo_dia();
        if let Some(primero) = self.inicios.first()
            && hasta >= primero.desde
        {
            hasta = dias(primero.desde, -1);
        }
        InfoMes {
            desde: mes.primer_dia(),
            hasta: Some(hasta),
            de_sueldo: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grilla_del_calendario() {
        let f = |a, m, d| NaiveDate::from_ymd_opt(a, m, d).unwrap();
        // El 1/12/2026 es martes: la grilla empieza el lunes 30/11.
        let c = Mes {
            anio: 2026,
            mes: 12,
        }
        .calendario();
        assert_eq!(c[0], f(2026, 11, 30));
        assert_eq!(c[1], f(2026, 12, 1));
        assert_eq!(c[41], f(2027, 1, 10));
        // Si el 1 es lunes, la grilla empieza ese día.
        assert_eq!(Mes { anio: 2026, mes: 6 }.calendario()[0], f(2026, 6, 1));
    }
}
