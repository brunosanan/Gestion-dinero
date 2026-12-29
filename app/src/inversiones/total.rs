//! Pestaña Total (`web-legacy/js/views/total.js`): resumen de toda la cartera, evolución,
//! composición (torta) y variación del día.

use std::f64::consts::PI;

use gestion_core::fechas::NaiveDate;
use gestion_core::inversiones::bitcoin::flujos_btc;
use gestion_core::inversiones::cedears::{Tir, flujos, tir_de};
use gestion_core::inversiones::historia::Punto;
use gestion_core::inversiones::total::{Cuando, Total, torta, total, var_btc, var_cedear};
use gestion_core::inversiones::{Cartera, Historia, IBIT, Mercado};

use super::formato::{
    Celda, Montos, ars, celda, col, col_flex, color, fecha, nada, parte, pct, tono, usd,
};
use super::{grafico, modelo};
use crate::{CeldaUi, FilaUi, PorcionUi, Stat, TablaUi, TortaUi, TotalUi};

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

/// Devuelve los puntos y la nota del gráfico (se dibuja aparte, según su ancho) y el resto armado.
pub fn pintar(
    c: &Cartera,
    m: &Mercado,
    h: &Historia,
    hoy: NaiveDate,
    f: Montos,
) -> (Vec<Punto>, String, TotalUi) {
    let t = total(c, m);
    let ev = h.total();
    let nota = ev.nota();
    let pts = if ev.falta.is_some() { vec![] } else { ev.pts };
    let d = TotalUi {
        stats: modelo(resumen(c, m, &t, hoy, f)),
        grafico: grafico::vacio(nota.clone()),
        torta: pintar_torta(c, &t, f),
        ..pintar_dia(m, &t)
    };
    (pts, nota, d)
}

fn resumen(c: &Cartera, m: &Mercado, t: &Total, hoy: NaiveDate, f: Montos) -> Vec<Stat> {
    let hay = !t.items.is_empty();
    let mut v = Vec::new();

    let sub = if hay {
        let mut s = format!("{} en pesos", f.ars0(t.ars));
        if !t.faltan.is_empty() {
            s += &format!(" · sin precio: {}", t.faltan.join(", "));
        }
        s
    } else if t.abiertas > 0 {
        "Faltan precios o el CCL de hoy".into()
    } else {
        "Todavía no hay posiciones".into()
    };
    v.push(stat(
        "Valor total",
        if hay { f.usd0(t.valor) } else { "—".into() },
        sub,
        0,
    ));

    let sub = if t.abiertas > 0 {
        let mut s = format!(
            "{} {}",
            t.abiertas,
            if t.abiertas == 1 { "activo" } else { "activos" }
        );
        if t.btc_sin_costo {
            s += " · sin el BTC (falta CCL de alguna compra)";
        }
        s
    } else {
        String::new()
    };
    v.push(stat(
        "Costo de la cartera",
        if t.abiertas > 0 {
            f.usd0(t.costo_todo)
        } else {
            "—".into()
        },
        sub,
        0,
    ));

    if hay && t.costo_ok {
        let r = t.valor - t.costo;
        let mut s = if t.costo > 0.0 {
            format!("{} sobre el costo", pct(r / t.costo))
        } else {
            String::new()
        };
        if t.realizado.abs() > 0.005 {
            s += &format!(" · realizado {}", f.signo_usd(t.realizado, 0));
        }
        v.push(stat("Resultado en USD", f.signo_usd(r, 0), s, tono(r)));
    } else {
        v.push(stat(
            "Resultado en USD",
            "—".into(),
            if hay {
                "Falta el CCL de alguna compra de BTC".into()
            } else {
                String::new()
            },
            0,
        ));
    }

    // TIR de toda la cartera: CEDEARs y BTC al CCL, con el valor de hoy al final.
    let tir = if hay && t.faltan.is_empty() {
        let mut fl = flujos(c, None);
        fl.extend(flujos_btc(c, m));
        tir_de(&fl, t.valor, hoy)
    } else {
        None
    };
    match tir {
        Some(Tir::Anual { r, desde }) => v.push(stat(
            "Rendimiento anual (TIR)",
            format!("{} anual", pct(r)),
            format!(
                "En dólares, desde {}, según cuándo se invirtió cada peso",
                fecha(desde)
            ),
            tono(r),
        )),
        _ => v.push(stat(
            "Rendimiento anual (TIR)",
            "—".into(),
            if matches!(tir, Some(Tir::Corta { .. })) {
                "Hace falta al menos 3 meses de historia".into()
            } else if hay {
                "Faltan precios de hoy".into()
            } else {
                String::new()
            },
            0,
        )),
    }

    let b = t
        .items
        .iter()
        .find(|i| i.key == "BTC")
        .map_or(0.0, |i| i.usd);
    let ib = t.items.iter().find(|i| i.key == IBIT).map(|i| i.usd);
    v.push(stat(
        "Bitcoin en la cartera",
        if hay {
            parte(b / t.valor)
        } else {
            "—".into()
        },
        if hay {
            let mut s = format!("CEDEARs {}", parte((t.valor - b) / t.valor));
            if let Some(ib) = ib {
                s += &format!(" · con IBIT, BTC {}", parte((b + ib) / t.valor));
            }
            s
        } else {
            String::new()
        },
        0,
    ));
    v
}

/* ---------- Torta ---------- */

const CENTRO: f64 = 120.0;
const RADIO: f64 = 112.0;

fn pintar_torta(c: &Cartera, t: &Total, f: Montos) -> TortaUi {
    if t.items.is_empty() || t.valor.is_nan() || t.valor <= 0.0 {
        return TortaUi {
            nota: if t.abiertas > 0 {
                "Faltan precios o el CCL de hoy para armar el gráfico. Presionar Actualizar precios o cargarlos manualmente en cada pestaña."
            } else {
                "Cargar operaciones en CEDEARs o Bitcoin para ver la composición."
            }
            .into(),
            ..Default::default()
        };
    }
    let sl = torta(c, &t.items);
    let mut porciones = Vec::new();
    let mut filas = Vec::new();
    let mut indice = vec![-1; 360];
    let mut a0 = -PI / 2.0;
    let mut acumulado = 0.0;
    for (i, x) in sl.iter().enumerate() {
        let parte_x = x.usd / t.valor;
        let a1 = a0 + parte_x * 2.0 * PI;
        let (cx, r) = (CENTRO, RADIO);
        let comandos = if parte_x > 0.9999 {
            format!(
                "M{cx} {} A{r} {r} 0 1 1 {cx} {} A{r} {r} 0 1 1 {cx} {} Z",
                cx - r,
                cx + r,
                cx - r
            )
        } else {
            format!(
                "M{cx} {cx} L{:.2} {:.2} A{r} {r} 0 {} 1 {:.2} {:.2} Z",
                cx + r * a0.cos(),
                cx + r * a0.sin(),
                if parte_x > 0.5 { 1 } else { 0 },
                cx + r * a1.cos(),
                cx + r * a1.sin()
            )
        };
        let (etiqueta, ex, ey) = if parte_x >= 0.06 {
            let am = (a0 + a1) / 2.0;
            let lr = if parte_x > 0.9999 { 0.0 } else { r * 0.64 };
            (parte(parte_x), cx + lr * am.cos(), cx + lr * am.sin())
        } else {
            (String::new(), 0.0, 0.0)
        };
        let mut tip = format!("{} · {}", x.nombre, parte(parte_x));
        if !f.ocultar {
            tip += &format!(" · {} · {}", f.usd0(x.usd), f.ars0(x.ars));
        }
        porciones.push(PorcionUi {
            comandos: comandos.into(),
            color: color(x.color),
            etiqueta: etiqueta.into(),
            ex: ex as f32,
            ey: ey as f32,
            tip: tip.into(),
        });
        // Los grados (desde arriba, como el reloj) que ocupa esta porción.
        let desde = acumulado;
        acumulado += parte_x;
        for (g, celda_g) in indice.iter_mut().enumerate() {
            let medio = (g as f64 + 0.5) / 360.0;
            if medio >= desde && medio < acumulado {
                *celda_g = i as i32;
            }
        }
        a0 = a1;

        let sub = if x.key == "BTC" {
            t.items
                .iter()
                .find(|i| i.key == "BTC")
                .and_then(|i| i.qty)
                .map_or(String::new(), |q| format!("{} BTC", f.btc(q)))
        } else {
            x.miembros.as_ref().map_or(String::new(), |v| v.join(", "))
        };
        filas.push(FilaUi {
            id: x.key.as_str().into(),
            celdas: modelo(vec![
                celda(x.nombre.as_str())
                    .negrita()
                    .color(color(x.color))
                    .sub(sub),
                celda(f.usd0(x.usd)),
                celda(f.ars0(x.ars)),
                celda(parte(parte_x)),
            ]),
        });
    }
    // Lo que redondeó de menos va a la última porción.
    if let Some(ultima) = indice.iter().rposition(|i| *i >= 0) {
        let ult = indice[ultima];
        for g in indice.iter_mut().skip(ultima) {
            *g = ult;
        }
    }

    let mut nota = String::new();
    if !t.faltan.is_empty() {
        nota += &format!(
            "Sin precio actual, no entran en el total: {}. ",
            t.faltan.join(", ")
        );
    }
    if t.items.iter().any(|i| i.key == "BTC") {
        nota += "El BTC se valúa en pesos con el dólar cripto y se pasa a dólares al CCL de hoy, igual que los CEDEARs.";
    }
    TortaUi {
        hay: true,
        porciones: modelo(porciones),
        indice: modelo(indice),
        tabla: TablaUi {
            cols: modelo(vec![
                col_flex("Activo", 120.0, true),
                col("Valor USD", 110.0),
                col("Valor ARS", 120.0),
                col("Peso", 64.0),
            ]),
            filas: modelo(filas),
            pie: modelo(vec![
                celda("Total").negrita(),
                celda(f.usd0(t.valor)).negrita(),
                celda(f.ars0(t.ars)).negrita(),
                celda("100%").negrita(),
            ]),
            acciones: 0,
            apretada: false,
            en_vivo: false,
        },
        nota: nota.into(),
    }
}

/* ---------- Variación del día ---------- */

fn pintar_dia(m: &Mercado, t: &Total) -> TotalUi {
    let mut filas = Vec::new();
    let mut faltan = Vec::new();
    let mut cuandos: Vec<String> = Vec::new();
    for it in &t.items {
        let d = if it.key == "BTC" {
            var_btc(m)
        } else {
            var_cedear(m, &it.key)
        };
        let Some(d) = d else {
            faltan.push(it.nombre.clone());
            continue;
        };
        if it.key != "BTC" && d.cuando != Cuando::Hoy {
            let w = d.cuando.texto();
            if !cuandos.contains(&w) {
                cuandos.push(w);
            }
        }
        filas.push((it, d));
    }
    if filas.is_empty() {
        return TotalUi {
            nota_dia: if t.items.is_empty() {
                "Cuando haya posiciones, aquí se va a ver cuánto se movieron hoy."
            } else {
                "Todavía no hay datos para calcular la variación. Presionar Actualizar precios."
            }
            .into(),
            ..Default::default()
        };
    }
    // De la que más subió a la que más bajó (estable, como `sort` de la web).
    filas.sort_by(|a, b| b.1.pct.total_cmp(&a.1.pct));
    let max = filas.iter().map(|(_, d)| d.pct.abs()).fold(0.0, f64::max);
    let max = if max > 0.0 { max } else { 1.0 };
    let filas_ui: Vec<FilaUi> = filas
        .iter()
        .map(|(it, d)| {
            let p = d.pct;
            // Ancho de la barra, en partes de media celda (la web: hasta el 50%, mínimo 1,5%).
            let w = (p.abs() / max * 50.0).max(if p.abs() > 0.0 { 1.5 } else { 0.0 }) / 50.0;
            let precio = if it.key == "BTC" {
                d.px.map_or("—".into(), |v| usd(v, 0))
            } else {
                d.px.map_or("—".into(), |v| ars(v, 2))
            };
            let sub = if it.key == "BTC" {
                "24 h".to_string()
            } else if d.cuando != Cuando::Hoy {
                d.cuando.texto()
            } else {
                String::new()
            };
            FilaUi {
                id: it.key.as_str().into(),
                celdas: modelo(vec![
                    celda(it.nombre.as_str()).negrita().sub(sub),
                    celda(precio),
                    celda(pct(p)).tono(tono(p)),
                    CeldaUi {
                        es_barra: true,
                        barra: (if p >= 0.0 { w } else { -w }) as f32,
                        ..nada()
                    },
                ]),
            }
        })
        .collect();
    let mut nota = String::new();
    if !cuandos.is_empty() {
        nota += &format!("Sin precio en vivo: se muestra la {}. ", cuandos.join(", "));
    }
    if !faltan.is_empty() {
        nota += &format!("Sin datos para: {}.", faltan.join(", "));
    }
    TotalUi {
        hay_dia: true,
        dia: TablaUi {
            cols: modelo(vec![
                col_flex("Activo", 110.0, true),
                col("Precio", 120.0),
                col("Variación", 90.0),
                col_flex("", 160.0, true),
            ]),
            filas: modelo(filas_ui),
            pie: modelo(vec![]),
            acciones: 0,
            apretada: false,
            en_vivo: false,
        },
        nota_dia: nota.into(),
        ..Default::default()
    }
}
