//! "Este mes" (pestaña Mejoras): cuánto necesitás en la cuenta para llegar al próximo sueldo.
//! Portado de `thisMonth()` de `web-legacy/js/model/mejoras.js`, con un cambio acordado (F2-1):
//! los meses anteriores con que se compara incluyen los que no tuvieron gastos, como en el detalle
//! de un mes y en Mejoras. La web solo usaba los que tuvieron gastos.
//!
//! Se compara el mes en curso con los últimos 6 meses cerrados, separando:
//! - Pagos del mes (tarjetas, alquiler, deudas): se pagan una o dos veces por mes, así que lo que
//!   falta es su promedio mensual menos lo que ya cargaste este mes (si ya pagaste todo, no falta
//!   nada). Solo cuentan si aparecen en alguno de los 2 últimos meses cerrados o ya este mes.
//! - Día a día (el resto): lo que en esos meses se gastó del mismo día del mes en adelante.
//!
//! Lo cargado este mes, pendientes incluidos, ya está descontado del balance líquido.

use chrono::NaiveDate;

use super::Balances;
use super::meses::{FilaMes, Resumen};
use super::periodos::Mes;
use crate::dinero::Pesos;
use crate::fechas::{dias, entre};

/// Con cuántos meses cerrados se compara.
pub const PREVIOS: usize = 6;
/// Las categorías que son pagos del mes, en este orden.
pub const PAGOS: [&str; 3] = ["tarjetas", "casa", "deudas"];

/// Un pago del mes (tarjetas, alquiler, deudas).
#[derive(Clone, Debug, PartialEq)]
pub struct Pago {
    pub k: &'static str,
    /// Lo que se pagó en promedio por mes (en pesos).
    pub promedio: f64,
    /// El mes que más se pagó.
    pub maximo: Pesos,
    /// Lo ya cargado este mes.
    pub pagado: Pesos,
    /// Lo que faltaría en un mes normal (en pesos) y en el mes que más.
    pub falta: f64,
    pub falta_max: Pesos,
}

/// Lo del día a día que falta, en un mes normal (`promedio`, en pesos) y en el que más (`maximo`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiaADia {
    pub promedio: f64,
    pub maximo: Pesos,
}

#[derive(Clone, Debug)]
pub struct EsteMes<'r> {
    pub mes: Mes,
    pub desde: NaiveDate,
    /// El primer día del mes siguiente: el del próximo sueldo.
    pub fin: NaiveDate,
    /// `true` si `fin` es una estimación (todavía no está cargado el próximo sueldo).
    pub estimado: bool,
    /// Qué día del mes es hoy (el del sueldo es el 1).
    pub dia: i64,
    /// Días que faltan, contando hoy (al menos 1).
    pub faltan: i64,
    /// Los meses con que se compara, del más nuevo al más viejo.
    pub previos: Vec<&'r FilaMes<'r>>,
    /// Lo gastado este mes, pendientes incluidos.
    pub gastado: Pesos,
    /// Lo de este mes con fecha posterior a hoy.
    pub pendiente: Pesos,
    /// Cuánto se solía llevar gastado a esta altura del mes (en pesos).
    pub ritmo: f64,
    /// Lo que se gasta en un mes normal (en pesos).
    pub normal: f64,
    pub dia_a_dia: DiaADia,
    /// Los pagos del mes vigentes, del más grande al más chico.
    pub pagos: Vec<Pago>,
    pub pagos_faltan: f64,
    pub pagos_faltan_max: Pesos,
    /// Lo ideal en la cuenta para llegar al sueldo gastando como siempre (en pesos), y con margen.
    pub necesita: f64,
    pub necesita_max: Pesos,
    /// El balance líquido.
    pub tiene: Pesos,
    /// Lo que se puede gastar por día en el día a día, después de apartar los pagos que faltan.
    pub por_dia: f64,
    /// Lo que se suele gastar por día en el día a día de acá al sueldo.
    pub por_dia_habitual: f64,
}

/// `None` si no hay mes en curso o meses cerrados con que comparar.
pub fn este_mes<'r>(
    resumen: &'r Resumen<'r>,
    balances: &Balances,
    hoy: NaiveDate,
) -> Option<EsteMes<'r>> {
    let cur = resumen.fila(resumen.actual)?;
    let previos: Vec<&'r FilaMes<'r>> = resumen
        .meses
        .iter()
        .filter(|f| f.mes < resumen.actual && f.hasta.is_some())
        .take(PREVIOS)
        .collect();
    if previos.is_empty() {
        return None;
    }
    let n = previos.len() as f64;
    let promedio = |f: &dyn Fn(&FilaMes) -> f64| previos.iter().map(|r| f(r)).sum::<f64>() / n;
    let dia = entre(cur.desde, hoy) + 1;

    // Hasta cuándo: el próximo sueldo, a la distancia de siempre (o el fin del mes de calendario).
    let largo = promedio(&|r| (entre(r.desde, r.hasta.expect("filtrado arriba")) + 1) as f64)
        .round() as i64;
    let fin = match cur.hasta {
        Some(h) => dias(h, 1),
        None => dias(cur.desde, largo.max(dia)),
    };
    let faltan = entre(hoy, fin).max(1);

    let es_pago = |k: &str| PAGOS.contains(&k);
    let sumar = |r: &FilaMes, f: &dyn Fn(&super::Movimiento) -> bool| -> Pesos {
        r.gastos.iter().filter(|m| f(m)).map(|m| m.monto).sum()
    };
    let pendiente = sumar(cur, &|m| m.fecha > hoy);
    // A esta altura del mes, cuánto se solía llevar gastado.
    let ritmo = promedio(&|r| sumar(r, &|m| entre(r.desde, m.fecha) < dia).en_pesos());

    // Día a día: lo que se gastaba del día de hoy en adelante, menos lo de ese tipo que ya cargaste para después de hoy.
    let restos: Vec<Pesos> = previos
        .iter()
        .map(|r| {
            sumar(r, &|m| {
                !es_pago(m.cat_o_vacia()) && entre(r.desde, m.fecha) >= dia
            })
        })
        .collect();
    let adelante = sumar(cur, &|m| !es_pago(m.cat_o_vacia()) && m.fecha > hoy);
    let dia_a_dia = DiaADia {
        promedio: (restos.iter().copied().sum::<Pesos>().en_pesos() / n - adelante.en_pesos())
            .max(0.0),
        maximo: (restos.iter().copied().max().unwrap_or(Pesos::CERO) - adelante).max(Pesos::CERO),
    };

    // Pagos del mes. Solo los vigentes: aparecen en alguno de los 2 últimos meses (una deuda saldada no cuenta).
    let mut pagos: Vec<Pago> = PAGOS
        .iter()
        .map(|&k| {
            let pagado = cur.cat(k);
            let promedio = previos.iter().map(|r| r.cat(k)).sum::<Pesos>().en_pesos() / n;
            let maximo = previos
                .iter()
                .map(|r| r.cat(k))
                .max()
                .unwrap_or(Pesos::CERO);
            Pago {
                k,
                promedio,
                maximo,
                pagado,
                falta: (promedio - pagado.en_pesos()).max(0.0),
                falta_max: (maximo - pagado).max(Pesos::CERO),
            }
        })
        .filter(|p| {
            p.pagado > Pesos::CERO || previos.iter().take(2).any(|r| r.cat(p.k) > Pesos::CERO)
        })
        .collect();
    pagos.sort_by(|a, b| {
        b.promedio
            .partial_cmp(&a.promedio)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let pagos_faltan: f64 = pagos.iter().map(|p| p.falta).sum();
    let pagos_faltan_max: Pesos = pagos.iter().map(|p| p.falta_max).sum();

    let necesita = dia_a_dia.promedio + pagos_faltan;
    let tiene = balances.liquido;
    Some(EsteMes {
        mes: cur.mes,
        desde: cur.desde,
        fin,
        estimado: cur.hasta.is_none(),
        dia,
        faltan,
        gastado: cur.gasto,
        pendiente,
        ritmo,
        normal: promedio(&|r| r.gasto.en_pesos()),
        necesita,
        necesita_max: dia_a_dia.maximo + pagos_faltan_max,
        por_dia: (tiene.en_pesos() - pagos_faltan).max(0.0) / faltan as f64,
        por_dia_habitual: dia_a_dia.promedio / faltan as f64,
        dia_a_dia,
        pagos,
        pagos_faltan,
        pagos_faltan_max,
        tiene,
        previos,
    })
}
