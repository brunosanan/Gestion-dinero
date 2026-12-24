//! El gráfico de evolución (`drawLineChart()` de `web-legacy/js/lib/chart.js`), armado en píxeles
//! para el ancho que tiene en la ventana.
//!
//! Como mucho un punto por píxel (decisión F4-6): si en una columna caen varios días, queda el
//! último. La línea de "aportado neto" viene punteada desde acá, porque Slint no dibuja líneas
//! punteadas. Para el cartel, `indice` dice qué punto corresponde a cada píxel, así Slint no tiene
//! que buscarlo al mover el mouse.

use std::fmt::Write;

use gestion_core::fechas::{Datelike, NaiveDate};
use gestion_core::inversiones::historia::Punto;

use super::formato::{Montos, fecha, pct, tono, usd};
use crate::{EjeUi, GraficoUi, MarcaUi, PuntoUi};

// Las medidas de la web (y de `MedidasGrafico` en comun.slint).
const ALTO: f64 = 270.0;
const IZQ: f64 = 80.0;
const DER: f64 = 14.0;
const ARRIBA: f64 = 12.0;
const ABAJO: f64 = 28.0;
// La línea punteada: 5 píxeles de trazo y 4 de hueco.
const TRAZO: f64 = 5.0;
const HUECO: f64 = 4.0;

/// Un gráfico sin dibujo: solo la nota (falta algo, o todavía no se sabe el ancho).
pub fn vacio(nota: String) -> GraficoUi {
    GraficoUi {
        nota: nota.into(),
        ..Default::default()
    }
}

/// Arma el gráfico para `ancho` píxeles. `pts` tiene que estar ordenado por fecha.
pub fn armar(pts: &[Punto], ancho: f32, nota: String, m: Montos) -> GraficoUi {
    let ancho = f64::from(ancho).floor();
    if pts.len() < 2 || ancho <= IZQ + DER + 10.0 {
        return vacio(nota);
    }
    let dia = |p: &Punto| f64::from(p.fecha.num_days_from_ce());

    // Escala vertical: de lo más bajo a lo más alto de las dos líneas, con un 8% de aire.
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in pts {
        lo = lo.min(p.v).min(p.n);
        hi = hi.max(p.v).max(p.n);
    }
    let mut pad = (hi - lo) * 0.08;
    if pad == 0.0 {
        pad = hi * 0.05;
    }
    if pad == 0.0 {
        pad = 1.0;
    }
    lo = (lo - pad).max(0.0);
    hi += pad;
    let (x0, x1) = (dia(&pts[0]), dia(&pts[pts.len() - 1]));
    let ancho_plot = ancho - IZQ - DER;
    let alto_plot = ALTO - ARRIBA - ABAJO;
    let x = |d: f64| IZQ + (d - x0) / if x1 > x0 { x1 - x0 } else { 1.0 } * ancho_plot;
    let rango = if hi > lo { hi - lo } else { 1.0 };
    let y = |v: f64| ARRIBA + (hi - v) / rango * alto_plot;

    // Un punto por columna de píxeles: el último día que cae en ella.
    let mut elegidos: Vec<&Punto> = Vec::with_capacity(pts.len().min(ancho as usize));
    for p in pts {
        let col = x(dia(p)).floor();
        if elegidos.last().is_some_and(|q| x(dia(q)).floor() == col) {
            elegidos.pop();
        }
        elegidos.push(p);
    }
    let xy: Vec<(f64, f64, f64)> = elegidos
        .iter()
        .map(|p| (x(dia(p)), y(p.v), y(p.n)))
        .collect();

    let mut valor = String::new();
    for (i, (px, py, _)) in xy.iter().enumerate() {
        let _ = write!(valor, "{}{px:.1} {py:.1} ", if i == 0 { "M" } else { "L" });
    }
    let neto: Vec<(f64, f64)> = xy.iter().map(|(px, _, pn)| (*px, *pn)).collect();

    let eje = (0..=4)
        .map(|i| {
            let v = lo + (hi - lo) * f64::from(i) / 4.0;
            EjeUi {
                y: y(v) as f32,
                texto: if m.ocultar { String::new() } else { usd(v, 0) }.into(),
            }
        })
        .collect::<Vec<_>>();

    let fechas = (0..=3)
        .map(|k| {
            let d = x0 + (x1 - x0) * f64::from(k) / 3.0;
            let f = NaiveDate::from_num_days_from_ce_opt(d.floor() as i32).unwrap_or(pts[0].fecha);
            MarcaUi {
                x: x(d) as f32,
                texto: f.format("%d/%m/%y").to_string().into(),
                alinear: match k {
                    0 => 0,
                    3 => 2,
                    _ => 1,
                },
            }
        })
        .collect::<Vec<_>>();

    let puntos = elegidos
        .iter()
        .zip(&xy)
        .map(|(p, (px, py, _))| {
            let dif = p.v - p.n;
            let (texto, dif_texto, t) = if m.ocultar {
                if p.n > 0.0 {
                    ("· Resultado".to_string(), pct(dif / p.n), tono(dif))
                } else {
                    (String::new(), String::new(), 0)
                }
            } else {
                (
                    format!("· Valor {} · Aportado {} ·", m.usd0(p.v), m.usd0(p.n)),
                    m.signo_usd(dif, 0),
                    tono(dif),
                )
            };
            PuntoUi {
                x: *px as f32,
                y: *py as f32,
                fecha: fecha(p.fecha).into(),
                texto: texto.into(),
                dif: dif_texto.into(),
                tono: t,
            }
        })
        .collect::<Vec<_>>();

    GraficoUi {
        hay: true,
        ancho: ancho as f32,
        valor: valor.into(),
        neto: punteada(&neto).into(),
        eje: super::modelo(eje),
        fechas: super::modelo(fechas),
        puntos: super::modelo(puntos),
        indice: super::modelo(indice(&xy, ancho_plot)),
        nota: nota.into(),
    }
}

/// Para cada píxel del área del gráfico, el punto más cercano (`move()` de la web, por adelantado).
fn indice(xy: &[(f64, f64, f64)], ancho_plot: f64) -> Vec<i32> {
    let n = ancho_plot.ceil() as usize;
    let mut out = Vec::with_capacity(n);
    let mut j = 0;
    for px in 0..n {
        // El primer y el último píxel caen justo en los bordes: así se llega al primer y al
        // último día.
        let cx = IZQ + px as f64 * ancho_plot / (n.max(2) - 1) as f64;
        while j + 1 < xy.len() && (xy[j + 1].0 - cx).abs() <= (xy[j].0 - cx).abs() {
            j += 1;
        }
        out.push(j as i32);
    }
    out
}

/// Comandos de una línea punteada que pasa por `pts`.
fn punteada(pts: &[(f64, f64)]) -> String {
    let mut out = String::new();
    let mut prendido = true;
    let mut resta = TRAZO;
    let mut lapiz_abajo = false;
    for w in pts.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]);
        let largo = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
        if largo == 0.0 {
            continue;
        }
        let mut t = 0.0;
        while t < largo {
            let paso = resta.min(largo - t);
            if prendido {
                let (sx, sy) = (ax + (bx - ax) * t / largo, ay + (by - ay) * t / largo);
                let (ex, ey) = (
                    ax + (bx - ax) * (t + paso) / largo,
                    ay + (by - ay) * (t + paso) / largo,
                );
                if !lapiz_abajo {
                    let _ = write!(out, "M{sx:.1} {sy:.1} ");
                    lapiz_abajo = true;
                }
                let _ = write!(out, "L{ex:.1} {ey:.1} ");
            }
            t += paso;
            resta -= paso;
            if resta <= 1e-9 {
                prendido = !prendido;
                lapiz_abajo = false;
                resta = if prendido { TRAZO } else { HUECO };
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(d: &str, v: f64, n: f64) -> Punto {
        Punto {
            fecha: NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap(),
            v,
            n,
        }
    }

    #[test]
    fn un_punto_por_pixel_y_el_indice_apunta_al_mas_cercano() {
        // 400 días en 200 píxeles de gráfico: quedan 200 puntos como mucho.
        let inicio = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
        let pts: Vec<Punto> = (0..400)
            .map(|i| Punto {
                fecha: gestion_core::fechas::dias(inicio, i),
                v: 100.0 + i as f64,
                n: 100.0,
            })
            .collect();
        let g = armar(
            &pts,
            (200.0 + IZQ + DER) as f32,
            String::new(),
            Montos { ocultar: false },
        );
        assert!(g.hay);
        use slint::Model;
        let n = g.puntos.row_count();
        assert!(n <= 201 && n > 150, "{n}");
        assert_eq!(g.indice.row_count(), 200);
        // El último píxel apunta al último punto.
        assert_eq!(g.indice.row_data(199), Some(n as i32 - 1));
    }

    #[test]
    fn la_punteada_alterna_trazos_y_huecos() {
        let s = punteada(&[(0.0, 0.0), (18.0, 0.0)]);
        // 0–5, 9–14 y 18 (el tercer trazo empieza justo al final).
        assert!(s.starts_with("M0.0 0.0 L5.0 0.0 M9.0 0.0 L14.0 0.0"), "{s}");
    }

    #[test]
    fn con_un_solo_punto_no_hay_dibujo() {
        let g = armar(
            &[p("2025-01-01", 1.0, 1.0)],
            600.0,
            "nota".into(),
            Montos { ocultar: false },
        );
        assert!(!g.hay);
        assert_eq!(g.nota, "nota");
    }
}
