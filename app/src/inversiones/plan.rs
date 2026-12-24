//! Pestaña Plan: "¿Qué compro este mes?" (`web-legacy/js/views/plan.js`, decisiones F4-8 y F4c-7).
//!
//! Los objetivos y mínimos se editan en la tabla y quedan como borrador ("Sin guardar") hasta
//! "Guardar objetivos", que los graba como un solo cambio con deshacer. El plan se recalcula al
//! instante con el borrador. El monto en pesos no se guarda: se propone con la meta del mes.

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use gestion_core::dinero::leer_numero;
use gestion_core::inversiones::aportes::meta_de;
use gestion_core::inversiones::cambios::{CambioInv, Objetivos};
use gestion_core::inversiones::formulario::ticker_valido;
use gestion_core::inversiones::plan::{self, nombre_grupo};
use gestion_core::inversiones::total::total;
use gestion_core::inversiones::{IBIT, ViaBtc};

use super::formato::{Celda, Montos, ars, celda, col, col_flex, parte, plano};
use super::{editar, modelo};
use crate::estado::App;
use crate::{CeldaUi, FilaUi, PlanUi, TablaUi, VentanaPrincipal};

/// Lo de la pestaña que no está en la base.
#[derive(Default)]
pub struct EstadoPlan {
    /// Objetivos y mínimos que se están editando y todavía no se guardaron.
    pub borrador: Option<Objetivos>,
    /// "Sin guardar", "Guardado".
    mensaje: String,
    /// Las filas de "Tus objetivos", que se reusan al redibujar (ver `filas_fijas`).
    filas: Option<FilasFijas>,
}

struct FilasFijas {
    filas: Rc<VecModel<FilaUi>>,
    celdas: Vec<Rc<VecModel<CeldaUi>>>,
}

/// Pone `nuevas` en las filas de antes, cambiando solo los valores, si tienen la misma forma.
///
/// Slint vuelve a crear las filas de una tabla cuando recibe una lista nueva, y el recuadro donde
/// se está escribiendo perdería el foco con cada tecla. Con la misma lista, solo cambia lo que
/// muestran (el recuadro que se está escribiendo no se pisa: ver `Entrada` en `componentes.slint`).
fn filas_fijas(antes: &mut Option<FilasFijas>, nuevas: Vec<FilaUi>) -> ModelRc<FilaUi> {
    let nuevas: Vec<(slint::SharedString, Vec<CeldaUi>)> = nuevas
        .into_iter()
        .map(|f| (f.id, f.celdas.iter().collect()))
        .collect();
    let misma_forma = antes.as_ref().is_some_and(|a| {
        a.celdas.len() == nuevas.len()
            && nuevas.iter().enumerate().all(|(i, (id, cs))| {
                a.filas.row_data(i).is_some_and(|f| f.id == *id)
                    && a.celdas[i].row_count() == cs.len()
            })
    });
    if !misma_forma {
        let celdas: Vec<_> = nuevas
            .iter()
            .map(|(_, cs)| Rc::new(VecModel::from(cs.clone())))
            .collect();
        let filas = nuevas
            .iter()
            .zip(&celdas)
            .map(|((id, _), m)| FilaUi {
                id: id.clone(),
                celdas: ModelRc::from(m.clone()),
            })
            .collect::<Vec<_>>();
        *antes = Some(FilasFijas {
            filas: Rc::new(VecModel::from(filas)),
            celdas,
        });
    } else if let Some(a) = antes.as_ref() {
        for (i, (_, cs)) in nuevas.into_iter().enumerate() {
            for (j, c) in cs.into_iter().enumerate() {
                if a.celdas[i].row_data(j).as_ref() != Some(&c) {
                    a.celdas[i].set_row_data(j, c);
                }
            }
        }
    }
    ModelRc::from(antes.as_ref().map(|a| a.filas.clone()).unwrap_or_default())
}

/// Un recuadro para escribir con su valor (vacío si no hay).
fn entrada(guia: &str, v: Option<f64>) -> CeldaUi {
    CeldaUi {
        entrada: true,
        sub: v.map_or_else(String::new, plano).into(),
        ..celda(guia)
    }
}

fn de(v: &[(String, f64)], k: &str) -> Option<f64> {
    v.iter().find(|p| p.0 == k).map(|p| p.1)
}

/// `sugerir`: proponer el monto si está vacío (no mientras se escribe en él).
pub fn pintar(ventana: &VentanaPrincipal, app: &mut App, sugerir: bool) {
    let m = Montos {
        ocultar: app.ocultar,
    };
    let inv = &mut app.inv;
    let c = &inv.cartera;
    let guardados = Objetivos::de(c);
    let o = inv.plan.borrador.as_ref().unwrap_or(&guardados);
    let t = total(c, &inv.mercado);
    let g = plan::grupos(&t, &o.objetivos);

    // Monto propuesto: la meta del mes en pesos, redondeada a miles.
    if sugerir && ventana.get_plan_monto().trim().is_empty() {
        let mes = app.hoy.format("%Y-%m").to_string();
        if let (Some(meta), Some(ccl)) = (meta_de(&c.metas, &mes).filter(|v| *v > 0.0), &t.ccl) {
            let pesos = (meta * ccl.v / 1000.0).round() * 1000.0;
            ventana.set_plan_monto(plano(pesos).into());
        }
    }

    let btc_directo = c.via_btc == ViaBtc::Btc;
    let filas: Vec<FilaUi> = g
        .keys
        .iter()
        .map(|k| {
            let hoy = if t.valor > 0.0 && g.valor(k) > 0.0 {
                g.valor(k) / t.valor
            } else {
                0.0
            };
            let guia_min = if k == "BTC" && btc_directo { "$" } else { "0" };
            FilaUi {
                id: k.as_str().into(),
                celdas: modelo(vec![
                    celda(nombre_grupo(k)).negrita(),
                    entrada("0", de(&o.objetivos, k)),
                    entrada(guia_min, de(&o.minimos, k)),
                    celda(parte(hoy)),
                ]),
            }
        })
        .collect();
    let suma = o.objetivos.iter().map(|x| x.1).sum::<f64>();
    let objetivos = TablaUi {
        cols: modelo(vec![
            col_flex("Activo", 140.0, true),
            col("Objetivo", 80.0),
            col("Mínimo", 90.0),
            col("Hoy", 64.0),
        ]),
        filas: filas_fijas(&mut inv.plan.filas, filas),
        pie: modelo(vec![
            celda("Suma").negrita(),
            celda(format!("{}%", plano(suma)))
                .negrita()
                .tono(if (suma - 100.0).abs() < 0.01 { 0 } else { 2 }),
            celda(""),
            celda(""),
        ]),
        acciones: 0,
        apretada: false,
        en_vivo: true,
    };

    let ars_plan = leer_numero(&ventana.get_plan_monto()).unwrap_or(f64::NAN);
    let r = plan::calcular(
        &g,
        &t,
        &inv.mercado,
        &o.objetivos,
        &o.minimos,
        ars_plan,
        c.via_btc,
    );
    let (resultado, hay, nota) = match r {
        Err(e) => (TablaUi::default(), false, e.texto()),
        Ok(p) => {
            let filas: Vec<FilaUi> = p
                .filas
                .iter()
                .map(|row| {
                    let k = row.k.as_str();
                    let que = match row.unidades {
                        Some(u) => format!("{} {}", m.cant(u), if k == "BTC" { IBIT } else { k }),
                        None if row.pesos > 0.0 => "BTC".into(),
                        None => "—".into(),
                    };
                    let mut comprar = if row.pesos > 0.0 {
                        celda(que)
                    } else {
                        celda("nada").tono(3)
                    };
                    if let Some(mn) = de(&o.minimos, k) {
                        let mn = if row.unidades.is_some() {
                            plano(mn)
                        } else {
                            ars(mn, 0)
                        };
                        comprar = comprar.sub(format!("mínimo {mn}"));
                    }
                    FilaUi {
                        id: k.into(),
                        celdas: modelo(vec![
                            celda(nombre_grupo(k)).negrita(),
                            comprar,
                            celda(if row.pesos > 0.0 {
                                m.ars0(row.pesos)
                            } else {
                                "—".into()
                            }),
                            celda(parte(row.despues)).sub(format!(
                                "objetivo {}%",
                                plano(de(&o.objetivos, k).unwrap_or(0.0))
                            )),
                        ]),
                    }
                })
                .collect();
            let sobra = if p.sobra >= 1.0 {
                format!(
                    "Te sobran {} que no alcanzan para otro CEDEAR. ",
                    m.ars0(p.sobra)
                )
            } else {
                String::new()
            };
            let nota = format!(
                "{sobra}Con precios de hoy y el CCL a {}. Los precios cambian: revisá antes de comprar.",
                plano(p.ccl.v)
            );
            let tabla = TablaUi {
                cols: modelo(vec![
                    col_flex("Activo", 140.0, true),
                    col("Comprar", 110.0),
                    col("Pesos", 110.0),
                    col("Queda en", 90.0),
                ]),
                filas: modelo(filas),
                pie: modelo(vec![
                    celda("Total").negrita(),
                    celda(""),
                    celda(m.ars0(p.usado)).negrita(),
                    celda(""),
                ]),
                acciones: 0,
                apretada: false,
                en_vivo: false,
            };
            (tabla, true, nota)
        }
    };

    ventana.set_inv_plan(PlanUi {
        objetivos,
        sin_guardar: inv.plan.borrador.is_some(),
        mensaje: inv.plan.mensaje.as_str().into(),
        resultado,
        hay_resultado: hay,
        nota: nota.into(),
        via: i32::from(btc_directo),
    });
}

/// Se escribió un objetivo (columna 1) o un mínimo (columna 2): queda en el borrador.
fn escrito(ventana: &VentanaPrincipal, app: &mut App, k: &str, col: i32, texto: &str) {
    let inv = &mut app.inv;
    let b = inv
        .plan
        .borrador
        .get_or_insert_with(|| Objetivos::de(&inv.cartera));
    let lista = match col {
        1 => &mut b.objetivos,
        2 => &mut b.minimos,
        _ => return,
    };
    let v = leer_numero(texto).filter(|v| *v > 0.0);
    match (lista.iter_mut().find(|p| p.0 == k), v) {
        (Some(p), Some(v)) => p.1 = v,
        (None, Some(v)) => lista.push((k.to_string(), v)),
        (_, None) => lista.retain(|p| p.0 != k),
    }
    inv.plan.mensaje = "Sin guardar".into();
    pintar(ventana, app, true);
}

/// Como `cleanTargets()` y `cleanMins()` de la web.
fn limpiar(o: &Objetivos) -> Objetivos {
    Objetivos {
        objetivos: o
            .objetivos
            .iter()
            .filter(|(k, v)| ticker_valido(k) && *v > 0.0 && *v <= 100.0)
            .cloned()
            .collect(),
        minimos: o
            .minimos
            .iter()
            .filter(|(k, v)| ticker_valido(k) && *v > 0.0)
            .cloned()
            .collect(),
    }
}

fn guardar(ventana: &VentanaPrincipal, app: &mut App) {
    let Some(b) = app.inv.plan.borrador.take() else {
        return;
    };
    let antes = Objetivos::de(&app.inv.cartera);
    let despues = limpiar(&b);
    app.inv.plan.mensaje = "Guardado".into();
    if despues == antes {
        return pintar(ventana, app, true);
    }
    let cambio = CambioInv::Objetivos { antes, despues };
    if let Err(e) = editar::hacer(
        ventana,
        app,
        cambio,
        "Se guardaron los objetivos · Ctrl+Z para deshacer",
    ) {
        app.inv.plan.borrador = Some(b);
        app.inv.plan.mensaje = e;
        pintar(ventana, app, true);
    }
}

/// Cómo se compra la parte de Bitcoin (se guarda en la configuración, como `btcVia`).
fn via(ventana: &VentanaPrincipal, app: &mut App, i: i32) {
    let v = if i == 1 { ViaBtc::Btc } else { ViaBtc::Ibit };
    if app.inv.cartera.via_btc == v {
        return;
    }
    app.inv.cartera.via_btc = v;
    if let Some(base) = &app.base {
        let _ = base.guardar_config("btcVia", if i == 1 { "BTC" } else { "IBIT" });
    }
    pintar(ventana, app, true);
}

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_plan_escrito(move |k, col, texto| {
        escrito(&v.unwrap(), &mut a.borrow_mut(), &k, col, &texto);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_plan_guardar(move || guardar(&v.unwrap(), &mut a.borrow_mut()));

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_plan_via(move |i| via(&v.unwrap(), &mut a.borrow_mut(), i));

    let v = ventana.as_weak();
    ventana.on_plan_monto_editado(move || pintar(&v.unwrap(), &mut app.borrow_mut(), false));
}
