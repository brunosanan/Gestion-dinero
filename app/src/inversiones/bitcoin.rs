//! Pestaña Bitcoin (`web-legacy/js/views/bitcoin.js`): BTC directo + IBIT, medido en dólar cripto
//! o en CCL.

use gestion_core::fechas::NaiveDate;
use gestion_core::inversiones::bitcoin::{LibroBtc, libro_btc};
use gestion_core::inversiones::historia::Punto;
use gestion_core::inversiones::{Cartera, Fuente, Historia, Mercado, RefCripto};

use super::cedears::sub_valor_hoy;
use super::formato::{
    Celda, Montos, ars, celda, col, col_flex, col_izq, fecha, fecha_texto, pct, plano, tipo_op,
    tono, usd,
};
use super::{grafico, modelo};
use crate::{BitcoinUi, FilaUi, Stat, TablaUi};

const NOTA_CRIPTO: &str = "Costo = pesos pagados ÷ dólar cripto de ese día. Valor = BTC × precio en dólares. Mide el resultado en dólares cripto (USDT).";
const NOTA_CCL: &str = "Costo = pesos ÷ CCL de cada día, igual que los CEDEARs, para poder comparar o sumar las dos carteras. Incluye la brecha entre dólar cripto y CCL.";

fn stat(k: &str, v: String, s: String, t: i32) -> Stat {
    Stat {
        k: k.into(),
        v: v.into(),
        s: s.into(),
        rojo: t == 2,
        verde: t == 1,
        editable: false,
    }
}

pub fn pintar(
    c: &Cartera,
    m: &Mercado,
    h: &Historia,
    f: Montos,
) -> (Vec<Punto>, String, BitcoinUi) {
    let x = libro_btc(c, m, c.ref_cripto);
    let ev = h.bitcoin(c.ref_cripto);
    let nota = ev.nota();
    let pts = if ev.falta.is_some() { vec![] } else { ev.pts };
    let (hay_ibit, ibit, ibit_nota) = desglose(&x, f);
    let (ops, cuenta) = operaciones(c, m, &x, f);
    let d = BitcoinUi {
        medir: i32::from(c.ref_cripto == RefCripto::Ccl),
        medir_nota: if c.ref_cripto == RefCripto::Ccl {
            NOTA_CCL
        } else {
            NOTA_CRIPTO
        }
        .into(),
        stats: modelo(resumen(c, &x, f)),
        hay_ibit,
        ibit,
        ibit_nota: ibit_nota.into(),
        grafico: grafico::vacio(nota.clone()),
        operaciones: ops,
        ops_cuenta: cuenta.into(),
    };
    (pts, nota, d)
}

/// Valor, costo y resultado: solo BTC directo. IBIT entra en el precio promedio (y en el gráfico
/// y la tabla).
fn resumen(c: &Cartera, x: &LibroBtc, f: Montos) -> Vec<Stat> {
    let cd = &x.c;
    let hay_d = !c.cripto.is_empty();
    let abierta_d = cd.qty > 0.0;
    let mut v = Vec::new();

    match x.d_valor.filter(|_| abierta_d) {
        Some(dv) => {
            let mut s = format!("{} BTC", f.btc(cd.qty));
            if let Some(a) = x.d_ars {
                s += &format!(" · {}", f.ars0(a));
            }
            v.push(stat("Valor actual", f.usd_a(dv), s, 0));
        }
        None => v.push(stat(
            "Valor actual",
            if hay_d && !abierta_d {
                f.usd0(0.0)
            } else {
                "—".into()
            },
            if !hay_d {
                "Todavía no hay BTC cargado"
            } else if !abierta_d {
                "Todo vendido"
            } else {
                "Falta el precio de BTC o el dólar de hoy"
            }
            .into(),
            0,
        )),
    }

    let sub_costo = match x.entrada {
        Some(e) => format!(
            "Promedio {} por BTC{}",
            usd(e, 0),
            if x.ibit.as_ref().is_some_and(|i| i.qty > 0.0) {
                " (con IBIT)"
            } else {
                ""
            }
        ),
        None if abierta_d && !x.costo_ok => "Falta el CCL de alguna operación".into(),
        None => String::new(),
    };
    v.push(stat(
        "Costo de la cartera",
        if abierta_d && x.costo_ok {
            f.usd_a(cd.costo_usd)
        } else {
            "—".into()
        },
        sub_costo,
        0,
    ));

    if hay_d && x.costo_ok && (!abierta_d || x.d_valor.is_some()) {
        let no_real = if abierta_d {
            x.d_valor.unwrap_or(0.0) - cd.costo_usd
        } else {
            0.0
        };
        let real = cd.realizado_usd;
        let mostrado = if abierta_d { no_real } else { real };
        let s = if abierta_d {
            let mut s = if cd.costo_usd > 0.0 {
                format!("{} sobre el costo", pct(no_real / cd.costo_usd))
            } else {
                String::new()
            };
            if real.abs() > 0.005 {
                s += &format!(" · realizado {}", f.signo_usd_a(real));
            }
            s
        } else {
            "Resultado realizado".into()
        };
        v.push(stat(
            "Resultado en USD",
            f.signo_usd_a(mostrado),
            s,
            tono(mostrado),
        ));
    } else {
        v.push(stat("Resultado en USD", "—".into(), String::new(), 0));
    }

    let sub_btc = match &x.btc {
        None => "No se pudo traer. Ingresarlo manualmente.".to_string(),
        Some(b) if b.fuente == Fuente::Manual => {
            "Valor manual. Borrarlo para usar el de la API.".into()
        }
        Some(b) if b.fuente == Fuente::Historico => format!(
            "Cierre del {}",
            b.fecha.as_deref().map_or(String::new(), fecha_texto)
        ),
        Some(b) => format!("BTC/USDT en {}", b.de.as_deref().unwrap_or("")),
    };
    v.push(Stat {
        editable: true,
        ..stat(
            "BTC hoy (USD)",
            x.btc.as_ref().map_or(String::new(), |b| plano(b.v)),
            sub_btc,
            0,
        )
    });

    let mut sub_cr = sub_valor_hoy(x.cripto.as_ref(), true);
    if x.cripto
        .as_ref()
        .is_some_and(|c| c.fuente != Fuente::Manual)
        && let Some(p) = x.precio_ars
    {
        sub_cr += &format!(" · 1 BTC = {}", ars(p, 0));
    }
    v.push(Stat {
        editable: true,
        ..stat(
            "Dólar cripto hoy",
            x.cripto.as_ref().map_or(String::new(), |c| plano(c.v)),
            sub_cr,
            0,
        )
    });
    v
}

/// "BTC directo y vía IBIT" (`paintBreakdown()`).
fn desglose(x: &LibroBtc, f: Montos) -> (bool, TablaUi, String) {
    let Some(i) = &x.ibit else {
        return (false, TablaUi::default(), String::new());
    };
    let cd = &x.c;
    let num = |v: Option<f64>, g: &dyn Fn(f64) -> String| v.map_or("—".to_string(), g);
    let rend = |val: Option<f64>, costo: f64| match val {
        Some(v) if costo > 0.0 => celda(pct(v / costo - 1.0)).tono(tono(v / costo - 1.0)),
        _ => celda("—"),
    };
    let fila = |nombre: &str,
                eq: Option<f64>,
                sub: String,
                entrada: Option<f64>,
                costo: f64,
                valor: Option<f64>| FilaUi {
        id: nombre.into(),
        celdas: modelo(vec![
            celda(nombre).negrita(),
            celda(num(eq, &|v| f.btc(v))).sub(sub),
            celda(num(entrada, &|v| usd(v, 0))),
            celda(f.usd0(costo)),
            celda(num(valor, &|v| f.usd0(v))),
            rend(valor, costo),
        ]),
    };
    let entrada_i = if i.qty > 0.0 && !i.falta && i.eq > 0.0 {
        Some(i.costo / i.eq)
    } else {
        None
    };
    let filas = vec![
        fila(
            "BTC directo",
            Some(cd.qty),
            String::new(),
            if cd.qty > 0.0 {
                Some(cd.costo_usd / cd.qty)
            } else {
                None
            },
            cd.costo_usd,
            x.d_valor,
        ),
        fila(
            "IBIT (CEDEAR)",
            x.i_eq_hoy,
            if i.qty > 0.0 {
                format!("{} IBIT · equivalía a {} BTC", f.cant(i.qty), f.btc(i.eq))
            } else {
                String::new()
            },
            entrada_i,
            i.costo,
            x.i_valor,
        ),
    ];
    let pie = vec![
        celda("Total").negrita(),
        celda(num(x.qty_hoy, &|v| f.btc(v))).negrita(),
        celda(num(x.entrada, &|v| usd(v, 0))).negrita(),
        celda(f.usd0(x.costo)).negrita(),
        celda(num(x.valor, &|v| f.usd0(v))).negrita(),
        rend(x.valor, x.costo).negrita(),
    ];
    let mut nota = String::new();
    if let Some(eq) = x.i_eq_hoy.filter(|_| i.eq > 0.0) {
        nota += &format!(
            "El IBIT equivale hoy a {} de BTC respecto de lo que se compraba directo con esos pesos (comisión del ETF, brecha CCL–cripto y horarios). ",
            pct(eq / i.eq - 1.0)
        );
    }
    nota += "Precio de entrada = costo ÷ BTC equivalente al momento de comprar.";
    if i.aprox {
        nota += " Sin dólar cripto histórico para alguna fecha de IBIT: se usó el CCL de esa operación.";
    }
    let tabla = TablaUi {
        cols: modelo(vec![
            col_flex("Vía", 110.0, true),
            col("BTC equivalente", 190.0),
            col("Precio de entrada", 120.0),
            col("Costo USD", 100.0),
            col("Valor USD", 100.0),
            col("Rend. USD", 80.0),
        ]),
        filas: modelo(filas),
        pie: modelo(pie),
        acciones: 0,
        apretada: false,
        en_vivo: false,
    };
    (true, tabla, nota)
}

/// "Operaciones de BTC e IBIT", la más nueva primero (`paintTx()`).
fn operaciones(c: &Cartera, m: &Mercado, x: &LibroBtc, f: Montos) -> (TablaUi, String) {
    // Primero las de BTC directo y después las de IBIT, ordenadas por fecha (estable) y al revés.
    enum Op<'a> {
        Directa(&'a gestion_core::inversiones::OpCripto),
        Ibit(
            &'a gestion_core::inversiones::bitcoin::FilaIbit,
            &'a gestion_core::inversiones::OpCedear,
        ),
    }
    let mut lista: Vec<(NaiveDate, Op)> =
        c.cripto.iter().map(|o| (o.fecha, Op::Directa(o))).collect();
    let mut n_ibit = 0;
    if let Some(i) = &x.ibit {
        for r in &i.filas {
            if let Some(t) = c.ops.iter().find(|o| o.id == r.id) {
                lista.push((t.fecha, Op::Ibit(r, t)));
                n_ibit += 1;
            }
        }
    }
    lista.sort_by_key(|(d, _)| *d);
    lista.reverse();
    let filas: Vec<FilaUi> = lista
        .iter()
        .map(|(_, op)| {
            let (fecha_op, compra, via, cant, pesos, tasa, usd_total, unidades, unidad, id) =
                match op {
                    Op::Directa(o) => {
                        let tasa = m.tasa_op(o, x.r).unwrap_or(0.0);
                        (
                            o.fecha,
                            o.compra,
                            celda("Directo"),
                            format!("{} BTC", f.btc(o.qty)),
                            o.ars,
                            tasa,
                            if tasa > 0.0 { Some(o.ars / tasa) } else { None },
                            o.qty,
                            "por BTC",
                            o.id.as_str(),
                        )
                    }
                    Op::Ibit(r, t) => {
                        let via = match r.b {
                            Some(b) => celda("IBIT").sub(format!("BTC a {}", usd(b, 0))),
                            None => celda("IBIT"),
                        };
                        (
                            t.fecha,
                            t.compra,
                            via,
                            format!("{} IBIT", f.cant(t.qty)),
                            r.a,
                            r.r,
                            Some(r.usd),
                            t.qty,
                            "por CEDEAR",
                            t.id.as_str(),
                        )
                    }
                };
            let directa = matches!(op, Op::Directa(_));
            FilaUi {
                id: id.into(),
                celdas: modelo(vec![
                    celda(fecha(fecha_op)),
                    tipo_op(compra),
                    via,
                    celda(cant),
                    celda(f.ars2(pesos)),
                    celda(ars(pesos / unidades, 0)).sub(unidad),
                    celda(if tasa > 0.0 {
                        plano(tasa)
                    } else {
                        "—".into()
                    }),
                    match usd_total {
                        Some(u) => {
                            celda(usd(u / unidades, if directa { 0 } else { 2 })).sub(unidad)
                        }
                        None => celda("—"),
                    },
                    usd_total.map_or(celda("—"), |u| celda(f.usd2(u))),
                ]),
            }
        })
        .collect();
    let n = filas.len();
    let cuenta = if n == 0 {
        String::new()
    } else {
        let mut s = format!("{n} {}", if n == 1 { "operación" } else { "operaciones" });
        if n_ibit > 0 {
            s += &format!(" · {n_ibit} de IBIT (se cargan en CEDEARs)");
        }
        s
    };
    let tabla = TablaUi {
        cols: modelo(vec![
            col("Fecha", 86.0),
            col_izq("Tipo", 66.0),
            col_flex("Vía", 64.0, true),
            col("Cantidad", 118.0),
            col("Pesos", 104.0),
            col("Precio ARS", 104.0),
            col(
                if x.r == RefCripto::Ccl {
                    "CCL"
                } else {
                    "Dólar cripto"
                },
                86.0,
            ),
            col("Precio USD", 92.0),
            col("Total USD", 84.0),
        ]),
        filas: modelo(filas),
        pie: modelo(vec![]),
        acciones: 1,
        apretada: true,
        en_vivo: false,
    };
    (tabla, cuenta)
}
