//! Gastos → Resumen → el detalle de un mes, debajo de su fila (decisión F3c-1). Como monthDetail()
//! y bindDetail() de web-legacy/js/views/gastos.js; las cuentas están en `Resumen::detalle`.
//!
//! Un clic en una categoría lleva a Egresos con ese mes y esa categoría (decisión F3c-2).

use std::cell::RefCell;
use std::rc::Rc;

use gestion_core::dinero::{self, Pesos, a_centavos};
use gestion_core::fechas;
use gestion_core::gastos::{self, Kind, Mes, Resumen};
use slint::ComponentHandle;

use crate::estado::App;
use crate::gastos_ui::{entero, modelo, plata, rango};
use crate::md::{self, Colores};
use crate::{CatMesUi, DetalleMesUi, GastoGrandeUi, KpiUi, VentanaPrincipal};

/// La diferencia contra el promedio, con signo: "+12,0%".
fn vs_texto(v: f64, promedio: f64) -> String {
    if promedio > 0.0 {
        dinero::porcentaje(v / promedio - 1.0)
    } else {
        String::new()
    }
}

/// Gastar más que el promedio va en rojo (1); menos, en verde (2).
fn vs_tono(v: f64, promedio: f64) -> i32 {
    // Sin promedio (o NaN) no hay con qué comparar.
    if promedio.is_nan() || promedio <= 0.0 {
        0
    } else if v > promedio * 1.005 {
        1
    } else if v < promedio * 0.995 {
        2
    } else {
        0
    }
}

/// Arma el detalle del mes abierto (si hay uno) y lo pone en la ventana.
pub fn pintar(ventana: &VentanaPrincipal, app: &App, r: &Resumen) {
    let Some(i) = app.mes_abierto.and_then(|m| r.posicion(m)) else {
        return;
    };
    let colores = Colores::de(ventana);
    ventana.set_detalle(detalle(r, i, app, &colores));
}

fn detalle(r: &Resumen, i: usize, app: &App, colores: &Colores) -> DetalleMesUi {
    let (hoy, ocultar) = (app.hoy, app.ocultar);
    let f = &r.meses[i];
    let d = r.detalle(i, hoy);
    let n = d.previos.len();
    let prom_nombre = match n {
        0 => String::new(),
        1 => "el mes anterior".to_string(),
        _ => format!("los {n} meses anteriores"),
    };
    let mut ui = DetalleMesUi {
        titulo: format!("Gastos de {}", f.mes.etiqueta(true)).into(),
        rango: rango(f.desde, f.hasta).into(),
        vacio: f.gasto <= Pesos::CERO,
        prom_nombre: prom_nombre.as_str().into(),
        ..Default::default()
    };
    if ui.vacio {
        return ui;
    }

    let gasto = f.gasto.en_pesos();
    let hi = d
        .cats
        .iter()
        .map(|c| c.monto.en_pesos().max(c.promedio))
        .fold(0.0, f64::max);
    let hi = if hi > 0.0 { hi } else { 1.0 };
    let cats = d
        .cats
        .iter()
        .map(|c| {
            let v = c.monto.en_pesos();
            let nombre = gastos::etiqueta_categoria(c.k);
            let mut tip = format!(
                "{nombre} · {} en {} {}",
                entero(c.monto, ocultar),
                c.cantidad,
                if c.cantidad == 1 { "gasto" } else { "gastos" }
            );
            if n > 0 {
                tip.push_str(&format!(
                    " · Promedio: {}",
                    entero(a_centavos(c.promedio), ocultar)
                ));
                if c.promedio > 0.0 {
                    tip.push_str(&format!(" ({})", vs_texto(v, c.promedio)));
                }
            }
            CatMesUi {
                k: c.k.into(),
                nombre: nombre.into(),
                monto: plata(c.monto, ocultar).into(),
                parte: format!("{}%", (v / gasto * 100.0).round() as i64).into(),
                vs: if c.promedio > 0.0 {
                    vs_texto(v, c.promedio)
                } else if n > 0 {
                    "nuevo".to_string()
                } else {
                    String::new()
                }
                .into(),
                vs_tono: vs_tono(v, c.promedio),
                ancho: (v / hi) as f32,
                promedio: if c.promedio > 0.0 {
                    (c.promedio / hi) as f32
                } else {
                    -1.0
                },
                tip: tip.into(),
            }
        })
        .collect();

    // Los números del mes.
    let gastaste = if n > 0 && d.promedio_gasto > 0.0 {
        format!(
            "{} vs. el promedio de {prom_nombre} ({})",
            md::color(
                colores,
                vs_tono(gasto, d.promedio_gasto),
                &vs_texto(gasto, d.promedio_gasto)
            ),
            md::esc(&entero(a_centavos(d.promedio_gasto), ocultar))
        )
    } else {
        md::esc(&format!("{} gastos", f.gastos.len()))
    };
    // En el mes en curso se cuenta hasta hoy, o hasta el último pendiente si hay alguno más adelante.
    let hasta = if f.hasta.is_some() {
        String::new()
    } else if d.hasta > hoy {
        format!(
            ", hasta el {} (con los pendientes)",
            fechas::dia_mes(d.hasta)
        )
    } else {
        ", hasta hoy".to_string()
    };
    let (quedo, quedo_sub, quedo_tono) = match d.te_quedo {
        None => (
            "—".to_string(),
            "No hay ingresos en este mes".to_string(),
            0,
        ),
        Some(x) => (
            format!("{}%", (x * 100.0).round() as i64),
            format!(
                "de lo que cobraste ({}) después de los gastos",
                entero(f.liquidos, ocultar)
            ),
            i32::from(x < 0.0),
        ),
    };
    let kpis = vec![
        KpiUi {
            k: "Gastaste".into(),
            v: plata(f.gasto, ocultar).into(),
            tono: 0,
            s: md::texto(&gastaste),
        },
        KpiUi {
            k: "Por día".into(),
            v: plata(a_centavos(d.por_dia), ocultar).into(),
            tono: 0,
            s: md::plano(&format!("{} días{hasta}", d.dias)),
        },
        KpiUi {
            k: "Te quedó".into(),
            v: quedo.into(),
            tono: quedo_tono,
            s: md::plano(&quedo_sub),
        },
    ];

    let grandes = d
        .mas_grandes
        .iter()
        .map(|m| GastoGrandeUi {
            descr: m.descr.as_str().into(),
            sub: format!(
                "{} · {}",
                fechas::fecha_ar(m.fecha),
                gastos::etiqueta_categoria(m.cat_o_vacia())
            )
            .into(),
            monto: plata(m.monto, ocultar).into(),
        })
        .collect();

    ui.cats = modelo(cats);
    ui.kpis = modelo(kpis);
    ui.grandes = modelo(grandes);
    ui
}

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_abrir_mes(move |i| {
        let ventana = v.unwrap();
        let mut app = a.borrow_mut();
        let Some(mes) = app.movs.as_ref().and_then(|movs| {
            let r = Resumen::calcular(movs, app.hoy);
            usize::try_from(i)
                .ok()
                .and_then(|i| r.meses.get(i))
                .map(|f| f.mes)
        }) else {
            return;
        };
        // El mismo mes lo cierra; otro abre ese (hay uno abierto a la vez, como en la web).
        app.mes_abierto = if app.mes_abierto == Some(mes) {
            None
        } else {
            Some(mes)
        };
        crate::gastos_ui::pintar_resumen(&ventana, &app);
    });

    let v = ventana.as_weak();
    ventana.on_ver_categoria(move |k| {
        let ventana = v.unwrap();
        let mut app = app.borrow_mut();
        let Some(mes) = app.mes_abierto else { return };
        ver_categoria(&ventana, &mut app, mes, &k);
    });
}

/// Egresos con solo los gastos de un mes y una categoría.
fn ver_categoria(ventana: &VentanaPrincipal, app: &mut App, mes: Mes, k: &str) {
    let Some(cat) = gastos::categoria(k) else {
        return;
    };
    // La búsqueda se limpia: si no, podría esconder lo que se quiere ver.
    ventana.set_egresos_buscar("".into());
    ventana.set_egresos_aproximado(false);
    crate::gastos_ui::filtrar_mes_y_categoria(app, mes, cat.k);
    crate::gastos_ui::pintar_lista(ventana, app, Kind::Egreso);
    ventana.set_pestania(2);
}
