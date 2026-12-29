//! Pestaña Aportes (`web-legacy/js/views/aportes.js`): resumen, barras por mes apiladas por activo
//! con la meta, metas cargadas y detalle por mes.

use gestion_core::fechas::NaiveDate;
use gestion_core::gastos::{Mes, Periodos};
use gestion_core::inversiones::aportes::{Aportes, aportes, meta_de};
use gestion_core::inversiones::total::Colores;
use gestion_core::inversiones::{Cartera, IBIT, Mercado};

use super::formato::{Celda, Montos, celda, col, col_flex, color, mes, parte, usd};
use super::modelo;
use crate::{AportesUi, BarraApUi, FilaUi, LeyendaUi, Stat, TablaUi, TramoUi};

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

fn nombre(k: &str) -> &str {
    if k == "BTC" { "Bitcoin" } else { k }
}

fn valor(v: &[(String, f64)], k: &str) -> f64 {
    v.iter().find(|(x, _)| x == k).map_or(0.0, |(_, u)| *u)
}

fn plural_meses(n: usize) -> String {
    format!("{n} {}", if n == 1 { "mes" } else { "meses" })
}

pub fn pintar(
    c: &Cartera,
    m: &Mercado,
    periodos: &Periodos,
    hoy: NaiveDate,
    f: Montos,
) -> AportesUi {
    let a = aportes(c, m, periodos, hoy);
    let hay = !a.meses.is_empty();
    let cur = periodos.mes_de(hoy);
    let colores = Colores::de(c);
    let color_de = |k: &str| color(colores.de_activo(k));

    // Resumen
    let este = a
        .meses
        .iter()
        .find(|r| r.mes == cur)
        .map_or(0.0, |r| r.total);
    let meta_este = meta_de(&c.metas, &cur.to_string());
    let mut stats = vec![stat(
        "Este mes",
        if hay { f.usd0(este) } else { "—".into() },
        match meta_este {
            Some(g) if g != 0.0 => format!("{} de la meta de {}", parte(este / g), f.usd0(g)),
            _ if hay => "Sin meta cargada".into(),
            _ => String::new(),
        },
        0,
    )];
    // Promedio desde la primera meta (meses cerrados), comparado con la meta promedio de esos
    // meses. Sin meta: desde la primera compra.
    let cerrados: Vec<_> = a.meses.iter().filter(|r| r.mes < cur).collect();
    let desde = c
        .metas
        .first()
        .map(|g| g.desde.clone())
        .or_else(|| a.meses.first().map(|r| r.mes.to_string()));
    let tramo: Vec<_> = match &desde {
        Some(d) => cerrados
            .iter()
            .filter(|r| r.mes.to_string() >= *d)
            .collect(),
        None => vec![],
    };
    let n = tramo.len();
    let prom = (n > 0).then(|| tramo.iter().map(|r| r.total).sum::<f64>() / n as f64);
    let prom_meta = (n > 0 && !c.metas.is_empty())
        .then(|| tramo.iter().map(|r| r.meta.unwrap_or(0.0)).sum::<f64>() / n as f64);
    let tono_prom = match (prom, prom_meta) {
        (Some(p), Some(g)) if g != 0.0 => {
            if p >= g - 0.5 {
                1
            } else {
                2
            }
        }
        _ => 0,
    };
    let sub_prom = match (&desde, n) {
        (None, _) => String::new(),
        (Some(d), 0) => format!("Desde {}: todavía sin meses cerrados", mes(d, true)),
        (Some(d), _) => format!(
            "Desde {} ({}){}",
            mes(d, true),
            plural_meses(n),
            match (prom, prom_meta) {
                (Some(p), Some(g)) if g != 0.0 => format!(" · {} de la meta", parte(p / g)),
                _ => " · sin meta cargada".into(),
            }
        ),
    };
    stats.push(stat(
        // La web dice "Promedio mensual desde la meta"; acá no entra, y el "desde" ya está abajo.
        "Promedio por mes",
        prom.map_or("—".into(), |p| f.usd0(p)),
        sub_prom,
        tono_prom,
    ));
    let con_meta: Vec<_> = cerrados
        .iter()
        .filter(|r| r.meta.is_some_and(|g| g != 0.0))
        .collect();
    let cumplidos = con_meta
        .iter()
        .filter(|r| r.total >= r.meta.unwrap_or(0.0) - 0.5)
        .count();
    stats.push(stat(
        "Meses con la meta cumplida",
        if con_meta.is_empty() {
            "—".into()
        } else {
            format!("{cumplidos} de {}", con_meta.len())
        },
        if con_meta.is_empty() {
            "Sin metas cargadas".into()
        } else {
            format!(
                "{} de los meses con meta",
                parte(cumplidos as f64 / con_meta.len() as f64)
            )
        },
        0,
    ));
    let total: f64 = a.meses.iter().map(|r| r.total).sum();
    stats.push(stat(
        "Total aportado",
        if hay { f.usd0(total) } else { "—".into() },
        a.meses
            .first()
            .map_or(String::new(), |r| format!("Desde {}", r.mes.etiqueta(true))),
        0,
    ));

    // Leyenda: BTC e IBIT comparten color y van juntos.
    let tiene = |k: &str| a.activos.iter().any(|x| x == k);
    let mut leyenda: Vec<LeyendaUi> = a
        .activos
        .iter()
        .filter(|k| !(k.as_str() == IBIT && tiene("BTC")))
        .map(|k| LeyendaUi {
            texto: if k == "BTC" && tiene(IBIT) {
                "Bitcoin / IBIT".into()
            } else {
                nombre(k).into()
            },
            tipo: 2,
            color: color_de(k),
        })
        .collect();
    if !c.metas.is_empty() {
        leyenda.push(LeyendaUi {
            texto: "Meta".into(),
            tipo: 3,
            color: 0,
        });
    }

    let (barras, eje) = barras(&a, f, &color_de);

    AportesUi {
        vacio: !hay,
        stats: modelo(stats),
        leyenda: modelo(leyenda),
        barras: modelo(barras),
        eje: modelo(eje.into_iter().map(Into::into).collect()),
        nota: if hay && !periodos.inicios().is_empty() {
            "BTC pasado a dólares al CCL de cada compra. Cada mes va desde que se cobra el sueldo hasta el cobro siguiente."
        } else if hay {
            "BTC pasado a dólares al CCL de cada compra."
        } else {
            "Cargar compras para ver los aportes."
        }
        .into(),
        hay_metas: !c.metas.is_empty(),
        metas: TablaUi {
            cols: modelo(vec![
                col_flex("Desde", 120.0, true),
                col("Meta por mes", 120.0),
            ]),
            filas: modelo(
                c.metas
                    .iter()
                    .rev()
                    .map(|g| FilaUi {
                        id: g.desde.as_str().into(),
                        celdas: modelo(vec![celda(mes(&g.desde, true)), celda(f.usd0(g.usd))]),
                    })
                    .collect(),
            ),
            pie: modelo(vec![]),
            acciones: 2,
            apretada: false,
            en_vivo: false,
        },
        detalle: detalle(&a, cur, f),
    }
}

/// Barras apiladas por activo y las etiquetas del eje (`paintChart()`).
fn barras(a: &Aportes, f: Montos, color_de: &dyn Fn(&str) -> i32) -> (Vec<BarraApUi>, Vec<String>) {
    if a.meses.is_empty() {
        return (vec![], vec![]);
    }
    let mut hi = a
        .meses
        .iter()
        .map(|r| r.total.max(r.meta.unwrap_or(0.0)))
        .fold(0.0, f64::max)
        * 1.08;
    if hi == 0.0 {
        hi = 1.0;
    }
    let n = a.meses.len();
    let paso = n.div_ceil(8);
    let barras = a
        .meses
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut base = 0.0;
            let mut tramos = Vec::new();
            let mut partes = Vec::new();
            for k in &a.activos {
                let v = valor(&r.por, k);
                if v == 0.0 {
                    continue;
                }
                tramos.push(TramoUi {
                    desde: (base / hi) as f32,
                    alto: (v / hi) as f32,
                    color: color_de(k),
                });
                base += v;
                partes.push(LeyendaUi {
                    texto: format!(
                        "{} {}",
                        nombre(k),
                        if f.ocultar {
                            parte(v / r.total)
                        } else {
                            usd(v, 0)
                        }
                    )
                    .into(),
                    tipo: 2,
                    color: color_de(k),
                });
            }
            let mut tip = String::new();
            if !f.ocultar {
                tip += &format!("· {}", usd(r.total, 0));
            }
            if let Some(g) = r.meta.filter(|g| *g != 0.0) {
                tip += &format!(" · {} de la meta", parte(r.total / g));
            }
            BarraApUi {
                tramos: modelo(tramos),
                etiqueta: if i % paso == 0 || i == n - 1 {
                    r.mes.etiqueta(false)
                } else {
                    String::new()
                }
                .into(),
                meta: r.meta.map_or(-1.0, |g| (g / hi) as f32),
                tip_titulo: r.mes.etiqueta(true).into(),
                tip: tip.into(),
                partes: modelo(partes),
            }
        })
        .collect();
    let eje = (0..5)
        .map(|i| {
            if f.ocultar {
                String::new()
            } else {
                usd(hi * f64::from(i) / 4.0, 0)
            }
        })
        .collect();
    (barras, eje)
}

/// "Detalle por mes": un mes por fila, del más reciente al más viejo.
fn detalle(a: &Aportes, cur: Mes, f: Montos) -> TablaUi {
    let mut cols = vec![col_flex("Mes", 90.0, true)];
    cols.extend(a.activos.iter().map(|k| col(nombre(k), 90.0)));
    cols.push(col("Total", 100.0));
    cols.push(col("Meta", 70.0));
    let filas = a
        .meses
        .iter()
        .rev()
        .map(|r| {
            let mut celdas = vec![celda(r.mes.etiqueta(true))];
            celdas.extend(a.activos.iter().map(|k| {
                let v = valor(&r.por, k);
                if v >= 0.5 {
                    celda(f.usd0(v))
                } else {
                    celda("—")
                }
            }));
            celdas.push(celda(f.usd0(r.total)).negrita());
            celdas.push(match r.meta.filter(|g| *g != 0.0) {
                None => celda("—"),
                Some(g) => {
                    let ratio = r.total / g;
                    celda(parte(ratio)).tono(if ratio >= 0.995 {
                        1
                    } else if r.mes == cur {
                        0
                    } else {
                        2
                    })
                }
            });
            FilaUi {
                id: r.mes.to_string().into(),
                celdas: modelo(celdas),
            }
        })
        .collect();
    TablaUi {
        cols: modelo(cols),
        filas: modelo(filas),
        pie: modelo(vec![]),
        acciones: 0,
        apretada: false,
        en_vivo: false,
    }
}
