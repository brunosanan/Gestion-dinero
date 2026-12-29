//! Cómo se cuentan los meses (de cobro a cobro o de calendario) en Gastos y en Inversiones.

use gestion_core::db::Base;
use gestion_core::fechas::NaiveDate;
use gestion_core::gastos::{ModoMes, Movimientos, Periodos, Resumen, balances, este_mes};
use gestion_core::importar::{Preparado, preparar_cartera, preparar_gastos};
use gestion_core::inversiones::aportes::{Aportes, aportes};
use gestion_core::inversiones::{Cartera, Mercado};

fn dia(a: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, d).unwrap()
}

/// Cobros el 3/9, 2/10 y 29/12/2026: ninguno abre noviembre ni diciembre. Compras de US$ 100 antes
/// y después de los cobros, y dos el mismo 29/12.
fn base() -> Base {
    let mut base = Base::en_memoria().unwrap();
    preparar_gastos(
        r#"{"autoFrom":"2026-01-01","ingresos":[
            {"id":"a","date":"2026-09-03","type":"sueldo","amount":1000},
            {"id":"b","date":"2026-10-02","type":"sueldo","amount":1000},
            {"id":"c","date":"2026-12-29","type":"sueldo","amount":1000}],
          "egresos":[
            {"id":"g","date":"2026-09-10","type":"gasto","amount":300},
            {"id":"h","date":"2026-12-29","type":"gasto","amount":50}]}"#,
        dia(2026, 12, 29),
    )
    .unwrap()
    .guardar(&mut base)
    .unwrap();
    let ops: Vec<String> = [
        "2026-08-20",
        "2026-10-01",
        "2026-12-28",
        "2026-12-29",
        "2026-12-29",
    ]
    .iter()
    .enumerate()
    .map(|(i, f)| {
        format!(
            r#"{{"id":"t{i}","date":"{f}","type":"buy","ticker":"SPY","qty":1,"priceArs":100000,"ccl":1000}}"#
        )
    })
    .collect();
    preparar_cartera(&format!(r#"{{"transactions":[{}]}}"#, ops.join(",")))
        .unwrap()
        .guardar(&mut base)
        .unwrap();
    base
}

fn aportes_de(base: &Base, hoy: NaiveDate) -> Vec<(String, f64)> {
    let p = Periodos::calcular(&Movimientos::cargar(base, hoy).unwrap());
    let a: Aportes = aportes(
        &Cartera::cargar(base).unwrap(),
        &Mercado::default(),
        &p,
        hoy,
    );
    a.meses
        .iter()
        .map(|m| (m.mes.to_string(), m.total))
        .collect()
}

fn esperado(v: &[(&str, f64)]) -> Vec<(String, f64)> {
    v.iter().map(|(m, x)| (m.to_string(), *x)).collect()
}

#[test]
fn los_aportes_van_de_cobro_a_cobro() {
    // El 1/10 todavía es septiembre; octubre sigue hasta el 28/12; el 29/12 ya es enero.
    // Noviembre y diciembre no existen: no los abrió ningún cobro.
    assert_eq!(
        aportes_de(&base(), dia(2026, 12, 29)),
        esperado(&[
            ("2026-08", 100.0),
            ("2026-09", 100.0),
            ("2026-10", 100.0),
            ("2027-01", 200.0),
        ])
    );
}

#[test]
fn los_aportes_por_mes_calendario() {
    let base = base();
    ModoMes::Calendario.guardar(&base).unwrap();
    assert_eq!(
        aportes_de(&base, dia(2026, 12, 29)),
        esperado(&[
            ("2026-08", 100.0),
            ("2026-09", 0.0),
            ("2026-10", 100.0),
            ("2026-11", 0.0),
            ("2026-12", 300.0),
        ])
    );
}

#[test]
fn gastos_y_este_mes_segun_el_modo() {
    let base = base();
    let hoy = dia(2026, 12, 29);

    let movs = Movimientos::cargar(&base, hoy).unwrap();
    let r = Resumen::calcular(&movs, hoy);
    assert_eq!(r.actual.to_string(), "2027-01");
    let e = este_mes(&r, &balances(&movs), hoy).unwrap();
    assert_eq!((e.desde, e.estimado), (hoy, true));

    // Calendario: del 1 al 1 (decisión M-3), y volver deja todo como estaba.
    ModoMes::Calendario.guardar(&base).unwrap();
    let movs = Movimientos::cargar(&base, hoy).unwrap();
    let r = Resumen::calcular(&movs, hoy);
    assert_eq!(r.actual.to_string(), "2026-12");
    let e = este_mes(&r, &balances(&movs), hoy).unwrap();
    assert_eq!((e.desde, e.fin), (dia(2026, 12, 1), dia(2027, 1, 1)));
    assert_eq!((e.dia, e.faltan, e.estimado), (29, 3, false));

    ModoMes::Cobro.guardar(&base).unwrap();
    let movs = Movimientos::cargar(&base, hoy).unwrap();
    assert_eq!(Resumen::calcular(&movs, hoy).actual.to_string(), "2027-01");
}
