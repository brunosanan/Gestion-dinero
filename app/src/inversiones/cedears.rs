//! Pestaña CEDEARs (`web-legacy/js/views/cedears.js`): resumen con el CCL de hoy, evolución,
//! posiciones y operaciones.

use gestion_core::fechas::NaiveDate;
use gestion_core::inversiones::bitcoin::entrada_ibit;
use gestion_core::inversiones::calculo::por_fecha;
use gestion_core::inversiones::cedears::{Tir, flujos, resumen, tir_de};
use gestion_core::inversiones::historia::Punto;
use gestion_core::inversiones::splits::sugerencias;
use gestion_core::inversiones::{Cartera, Cotizacion, Fuente, Historia, IBIT, Mercado};

use super::formato::{
    Celda, Montos, ars, celda, col, col_flex, col_izq, entrada, fecha, fecha_texto, nada, parte,
    pct, plano, tipo_op, tono, usd,
};
use super::{grafico, modelo};
use crate::{CedearsUi, CeldaUi, FilaUi, Stat, TablaUi};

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

/// El texto debajo de un valor de hoy que se puede escribir a mano (CCL, BTC, dólar cripto).
pub fn sub_valor_hoy(c: Option<&Cotizacion>, venta: bool) -> String {
    match c {
        None => "No se pudo traer. Ingresarlo manualmente.".into(),
        Some(c) if c.fuente == Fuente::Manual => {
            "Valor manual. Borrarlo para usar el de la API.".into()
        }
        Some(c) => {
            let mut s = if venta {
                "Venta".to_string()
            } else {
                String::new()
            };
            if let Some(d) = &c.fecha {
                s += &format!(" del {}", fecha_texto(d));
            }
            s
        }
    }
}

/// Celda de TIR (`irrCell()`).
fn celda_tir(t: Option<Tir>) -> CeldaUi {
    match t {
        None => celda("—"),
        Some(Tir::Corta { .. }) => celda("—").tono(3),
        Some(Tir::Anual { r, .. }) => celda(pct(r)).tono(tono(r)),
    }
}

pub fn pintar(
    c: &Cartera,
    m: &Mercado,
    h: &Historia,
    hoy: NaiveDate,
    f: Montos,
) -> (Vec<Punto>, String, CedearsUi) {
    let s = resumen(c, m);
    let con_precio = s.con_precio().count();
    let filas = s.filas.len();

    // Resumen
    let faltan = filas - con_precio;
    let mut stats = vec![
        stat(
            "Valor actual",
            if con_precio > 0 {
                f.usd0(s.valor)
            } else {
                "—".into()
            },
            if con_precio > 0 {
                let mut x = format!("{} en pesos", f.ars0(s.valor_ars));
                if faltan > 0 {
                    x += &format!(" · faltan {faltan} precios");
                }
                x
            } else if filas > 0 {
                "Falta el precio actual o el CCL de hoy".into()
            } else {
                String::new()
            },
            0,
        ),
        stat(
            "Costo de la cartera",
            if filas > 0 {
                f.usd0(s.costo_todo)
            } else {
                "—".into()
            },
            if filas > 0 {
                format!(
                    "{filas} {}",
                    if filas == 1 {
                        "posición abierta"
                    } else {
                        "posiciones abiertas"
                    }
                )
            } else {
                String::new()
            },
            0,
        ),
    ];
    let no_realizado = s.valor - s.costo_con_precio;
    if con_precio > 0 {
        let mut x = if s.costo_con_precio > 0.0 {
            format!("{} sobre el costo", pct(no_realizado / s.costo_con_precio))
        } else {
            String::new()
        };
        let real = s.pos.realizado_usd;
        if real.abs() > 0.005 {
            x += &format!(" · realizado {}", f.signo_usd(real, 0));
        }
        stats.push(stat(
            "Resultado en USD",
            f.signo_usd(no_realizado, 0),
            x,
            tono(no_realizado),
        ));
    } else {
        stats.push(stat("Resultado en USD", "—".into(), String::new(), 0));
    }
    stats.push(Stat {
        editable: true,
        ..stat(
            "Dólar CCL hoy",
            s.ccl.as_ref().map_or(String::new(), |c| plano(c.v)),
            sub_valor_hoy(s.ccl.as_ref(), true),
            0,
        )
    });

    // Posiciones
    let entrada_ib = entrada_ibit(c, m);
    let pos: Vec<FilaUi> = s
        .filas
        .iter()
        .map(|r| {
            let p = &r.pos;
            let nota_px = match &r.px {
                Some(x) if x.fuente == Fuente::Historico => {
                    format!(
                        " · cierre {}",
                        x.fecha.as_deref().map_or(String::new(), fecha_texto)
                    )
                }
                Some(x) if x.fuente == Fuente::Manual => " · manual".into(),
                _ => String::new(),
            };
            let precio = match (&r.px, &s.ccl) {
                (Some(x), Some(ccl)) => {
                    celda(usd(x.v / ccl.v, 2)).sub(format!("{}{nota_px}", ars(x.v, 2)))
                }
                (Some(x), None) => celda(ars(x.v, 2)).sub(format!("falta CCL de hoy{nota_px}")),
                (None, _) => entrada("Precio ARS"),
            };
            let ticker = {
                let x = celda(p.ticker.as_str()).negrita();
                match entrada_ib.filter(|_| p.ticker == IBIT) {
                    Some(e) => x.sub(format!("BTC prom. {}", usd(e, 0))),
                    None => x,
                }
            };
            let tir = r
                .valor_usd
                .and_then(|v| tir_de(&flujos(c, Some(&p.ticker)), v, hoy));
            FilaUi {
                id: p.ticker.as_str().into(),
                celdas: modelo(vec![
                    ticker,
                    celda(f.cant(p.qty)),
                    celda(usd(p.prom_usd, 2)).sub(ars(p.costo_ars / p.qty, 2)),
                    precio,
                    match (r.valor_usd, r.valor_ars) {
                        (Some(u), Some(a)) => celda(f.usd0(u)).sub(f.ars0(a)),
                        _ => celda("—"),
                    },
                    r.resultado
                        .map_or(celda("—"), |x| celda(f.signo_usd(x, 0)).tono(tono(x))),
                    r.pct.map_or(celda("—"), |x| celda(pct(x)).tono(tono(x))),
                    if r.valor_usd.is_some() {
                        celda_tir(tir)
                    } else {
                        celda("—")
                    },
                    match r.valor_usd {
                        Some(u) if s.valor > 0.0 => celda(parte(u / s.valor)),
                        _ => celda("—"),
                    },
                ]),
            }
        })
        .collect();
    let pie = if filas > 0 {
        let hay = con_precio > 0;
        vec![
            celda("Total").negrita(),
            nada(),
            nada(),
            nada(),
            if hay {
                celda(f.usd0(s.valor)).negrita()
            } else {
                celda("—")
            },
            if hay {
                celda(f.signo_usd(no_realizado, 0))
                    .tono(tono(no_realizado))
                    .negrita()
            } else {
                celda("—")
            },
            if hay && s.costo_con_precio > 0.0 {
                celda(pct(no_realizado / s.costo_con_precio))
                    .tono(tono(no_realizado))
                    .negrita()
            } else {
                celda("—")
            },
            if s.todas_con_precio() {
                celda_tir(tir_de(&flujos(c, None), s.valor, hoy)).negrita()
            } else {
                celda("—")
            },
            nada(),
        ]
    } else {
        vec![]
    };

    // Operaciones, la más nueva primero.
    let mut lista = por_fecha(&c.ops, |o| o.fecha);
    lista.reverse();
    let n = lista.len();
    let ops: Vec<FilaUi> = lista
        .iter()
        .map(|t| {
            let unidad = t.precio_ars / t.ccl;
            let ticker = celda(t.ticker.as_str()).negrita();
            let ticker = match m.btc_en(t.fecha).filter(|_| t.ticker == IBIT) {
                Some(b) => ticker.sub(format!("BTC a {}", usd(b, 0))),
                None => ticker,
            };
            FilaUi {
                id: t.id.as_str().into(),
                celdas: modelo(vec![
                    celda(fecha(t.fecha)),
                    tipo_op(t.compra),
                    ticker,
                    celda(f.cant(t.qty)),
                    celda(ars(t.precio_ars, 2)),
                    celda(plano(t.ccl)),
                    celda(usd(unidad, 2)),
                    celda(f.usd0(unidad * t.qty)),
                ]),
            }
        })
        .collect();

    let ev = h.cedears();
    let nota = ev.nota();
    let pts = if ev.falta.is_some() { vec![] } else { ev.pts };
    let d = CedearsUi {
        stats: modelo(stats),
        grafico: grafico::vacio(nota.clone()),
        hay_posiciones: filas > 0,
        posiciones: TablaUi {
            cols: modelo(vec![
                col_flex("Ticker", 90.0, true),
                col("Cantidad", 80.0),
                col("Costo prom.", 100.0),
                col("Precio actual", 110.0),
                col("Valor", 100.0),
                col("Resultado", 100.0),
                col("Rend. USD", 80.0),
                col("TIR anual", 80.0),
                col("Peso", 64.0),
            ]),
            filas: modelo(pos),
            pie: modelo(pie),
            acciones: 0,
            apretada: false,
            en_vivo: false,
        },
        operaciones: TablaUi {
            cols: modelo(vec![
                col("Fecha", 90.0),
                col_izq("Tipo", 70.0),
                col_flex("Ticker", 90.0, true),
                col("Cantidad", 80.0),
                col("Precio ARS", 120.0),
                col("CCL", 80.0),
                col("Precio USD", 100.0),
                col("Total USD", 100.0),
            ]),
            filas: modelo(ops),
            pie: modelo(vec![]),
            acciones: 1,
            apretada: false,
            en_vivo: false,
        },
        ops_cuenta: if n == 0 {
            String::new()
        } else {
            format!("{n} {}", if n == 1 { "operación" } else { "operaciones" })
        }
        .into(),
        splits_pendientes: sugerencias(c, m).len() as i32,
    };
    (pts, nota, d)
}
