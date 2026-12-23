//! Tests golden de Inversiones: los cálculos en Rust tienen que dar lo mismo que la versión web.
//!
//! - `tests/muestra_inv/*.json`: escenarios sintéticos `{ hoy, cartera, mercado, manual, planes }`
//!   (los arma `tools/golden/muestra_inv.mjs`).
//! - `tests/golden_inv/*.json`: lo que calcula la versión web sobre cada escenario (los genera
//!   `node tools/golden/golden_inv.mjs`).
//! - `tests/local/golden_inv.json`: lo mismo con tu cartera y una foto de los precios reales (fuera
//!   de git; ver `tests/local/README.md`). Si no está, ese test no hace nada.
//!
//! La cartera se importa con la misma importación que usa la app y la caché de precios se lee con el
//! mismo formato que guardaba la web. Se arma un JSON con la misma forma que el de la web y se
//! compara campo por campo, con una tolerancia mínima en los números.

use std::path::{Path, PathBuf};

use gestion_core::db::Base;
use gestion_core::fechas::{NaiveDate, fecha_ar};
use gestion_core::importar::{Preparado, preparar_cartera};
use gestion_core::inversiones::aportes::aportes;
use gestion_core::inversiones::bitcoin::{datos_ibit, entrada_ibit, flujos_btc, libro_btc};
use gestion_core::inversiones::calculo::{Cripto, posiciones};
use gestion_core::inversiones::cedears::{Tir, flujos, resumen, tir_de};
use gestion_core::inversiones::historia::{
    EvolucionBitcoin, FaltaEvolucion, IbitEnGrafico, Punto, nota_estimadas,
};
use gestion_core::inversiones::plan::{calcular, grupos};
use gestion_core::inversiones::precios::Serie;
use gestion_core::inversiones::splits::sugerencias;
use gestion_core::inversiones::total::{Colores, torta, total, var_btc, var_cedear};
use gestion_core::inversiones::{
    Cache, Cartera, Cotizacion, Historia, Manual, Mercado, RefCripto, ViaBtc,
};
use serde_json::{Map, Value, json};

fn carpeta(sub: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(sub)
}

fn leer(ruta: &Path) -> Value {
    let texto = std::fs::read_to_string(ruta).unwrap_or_else(|e| panic!("{}: {e}", ruta.display()));
    serde_json::from_str(&texto).unwrap_or_else(|e| panic!("{}: {e}", ruta.display()))
}

fn fecha(v: &Value) -> NaiveDate {
    NaiveDate::parse_from_str(v.as_str().expect("fecha"), "%Y-%m-%d").unwrap()
}

fn d(f: NaiveDate) -> Value {
    json!(f.format("%Y-%m-%d").to_string())
}

/// Importa la cartera como lo hace la app y la vuelve a leer de la base.
fn cartera(c: &Value) -> Cartera {
    let mut base = Base::en_memoria().unwrap();
    // Una cartera sin nada no se puede importar (no parece una cartera): queda la base vacía.
    if c.as_object()
        .is_none_or(|o| o.keys().all(|k| k == "version"))
    {
        return Cartera::cargar(&base).unwrap();
    }
    let informe = preparar_cartera(&c.to_string())
        .unwrap()
        .guardar(&mut base)
        .unwrap();
    assert!(
        informe.descartadas.is_empty(),
        "la importación descartó filas: {:?}",
        informe
            .descartadas
            .iter()
            .map(|d| &d.motivo)
            .collect::<Vec<_>>()
    );
    Cartera::cargar(&base).unwrap()
}

fn mercado(esc: &Value) -> Mercado {
    let cache: Cache = serde_json::from_value(esc["mercado"].clone()).expect("mercado");
    let manual: Manual = serde_json::from_value(esc["manual"].clone()).expect("manual");
    Mercado { cache, manual }
}

/// Lista de pares `{ k: v }` en el orden del JSON.
fn pares(v: &Value) -> Vec<(String, f64)> {
    v.as_object()
        .map(|o| {
            o.iter()
                .map(|(k, x)| (k.clone(), x.as_f64().unwrap()))
                .collect()
        })
        .unwrap_or_default()
}

fn objeto(v: &[(String, f64)]) -> Value {
    Value::Object(v.iter().map(|(k, x)| (k.clone(), json!(x))).collect())
}

/* ---------- Resultados de Rust con la forma del JSON de la web ---------- */

fn info(c: &Option<Cotizacion>) -> Value {
    match c {
        None => Value::Null,
        Some(c) => json!({ "v": c.v, "src": c.fuente.clave(), "date": c.fecha, "from": c.de }),
    }
}

fn tir(t: Option<Tir>) -> Value {
    match t {
        None => Value::Null,
        Some(Tir::Corta { dias }) => json!({ "short": true, "days": dias }),
        Some(Tir::Anual { r, desde }) => json!({ "r": r, "first": d(desde) }),
    }
}

fn cripto_json(c: &Cripto) -> Value {
    json!({
        "qty": c.qty, "costUsd": c.costo_usd, "costArs": c.costo_ars, "realizedUsd": c.realizado_usd,
        "bad": c.mala.map(|f| json!({ "date": d(f) })), "missing": c.faltan
    })
}

fn serie(s: &Serie) -> Value {
    Value::Array(s.iter().map(|(f, v)| json!([d(*f), v])).collect())
}

fn puntos(p: &[Punto]) -> Value {
    Value::Array(
        p.iter()
            .map(|p| json!({ "d": d(p.fecha), "v": p.v, "n": p.n }))
            .collect(),
    )
}

/// La nota y los puntos del gráfico de la pestaña Bitcoin, como los deja la web.
fn grafico_btc(e: &EvolucionBitcoin) -> Value {
    if let Some(f) = e.falta {
        return json!({ "pts": null, "nota": f.texto() });
    }
    let mut nota = String::new();
    if let Some(f) = e.empieza {
        nota += &format!("El histórico de BTC empieza el {}. ", fecha_ar(f));
    }
    match e.ibit {
        Some(IbitEnGrafico::ConHistorico { est }) => {
            nota += "Incluye IBIT, valuado al precio del CEDEAR de cada día";
            nota += if est {
                " (estimado con el precio de BTC y ajustado a tus compras)."
            } else {
                "."
            };
        }
        Some(IbitEnGrafico::SinHistorico) => {
            nota += "Incluye IBIT; sin su histórico se valúa al último precio operado.";
        }
        None => {}
    }
    json!({ "pts": puntos(&e.pts), "nota": nota })
}

fn calcular_todo(esc: &Value) -> Value {
    let hoy = fecha(&esc["hoy"]);
    let c = cartera(&esc["cartera"]);
    let m = mercado(esc);
    let tickers: Vec<String> = c.tickers().iter().map(|t| t.to_string()).collect();

    let pos = posiciones(&c.ops, &c.splits);
    let posiciones = json!({
        "open": pos.abiertas.iter().map(|p| json!({
            "ticker": p.ticker, "qty": p.qty, "costUsd": p.costo_usd, "costArs": p.costo_ars, "avgUsd": p.prom_usd
        })).collect::<Vec<_>>(),
        "realizedUsd": pos.realizado_usd,
        "bad": pos.mala.as_ref().map(|(t, f)| json!({ "ticker": t, "date": d(*f) })),
    });

    let mut px = Map::new();
    for t in tickers.iter().map(String::as_str).chain(["IBIT", "NVDA"]) {
        px.insert(t.to_string(), info(&m.precio_hoy(t)));
    }
    let cotizaciones = json!({
        "px": px, "ccl": info(&m.ccl_hoy()), "btc": info(&m.btc_hoy()), "cripto": info(&m.cripto_hoy())
    });

    let s = resumen(&c, &m);
    let cedears = json!({
        "rows": s.filas.iter().map(|f| json!({
            "ticker": f.pos.ticker, "px": f.px.as_ref().map(|p| p.v), "usd": f.valor_usd, "ars": f.valor_ars,
            "pnl": f.resultado, "pct": f.pct,
            "tir": f.valor_usd.map_or(Value::Null, |v| tir(tir_de(&flujos(&c, Some(&f.pos.ticker)), v, hoy))),
        })).collect::<Vec<_>>(),
        "value": s.valor, "valueArs": s.valor_ars, "costAll": s.costo_todo, "costPriced": s.costo_con_precio,
        "tir": if s.todas_con_precio() { tir(tir_de(&flujos(&c, None), s.valor, hoy)) } else { Value::Null },
    });

    let refs = [("cripto", RefCripto::Cripto), ("ccl", RefCripto::Ccl)];
    let mut cripto = Map::new();
    let mut ibit = Map::new();
    let mut libro = Map::new();
    for (nombre, r) in refs {
        cripto.insert(
            nombre.into(),
            cripto_json(&gestion_core::inversiones::calculo::cripto(
                &c.cripto,
                |o| m.tasa_op(o, r),
            )),
        );
        ibit.insert(
            nombre.into(),
            datos_ibit(&c, &m, r).map_or(Value::Null, |x| {
                json!({
                    "rows": x.filas.iter().map(|f| json!({
                        "id": f.id, "a": f.a, "r": f.r, "usd": f.usd, "b": f.b, "be": f.be
                    })).collect::<Vec<_>>(),
                    "qty": x.qty, "cost": x.costo, "eq": x.eq, "realized": x.realizado,
                    "missing": x.falta, "approx": x.aprox
                })
            }),
        );
        let l = libro_btc(&c, &m, r);
        libro.insert(
            nombre.into(),
            json!({
                "priceArs": l.precio_ars, "unitUsd": l.unidad_usd, "dValue": l.d_valor, "dArs": l.d_ars,
                "iArs": l.i_ars, "iValue": l.i_valor, "iEqNow": l.i_eq_hoy, "has": l.hay, "open": l.abierta,
                "value": l.valor, "valueArs": l.valor_ars, "qtyNow": l.qty_hoy, "costOk": l.costo_ok,
                "cost": l.costo, "eqBasis": l.base_eq, "entry": l.entrada, "realized": l.realizado
            }),
        );
    }
    ibit.insert("entry".into(), json!(entrada_ibit(&c, &m)));

    let t = total(&c, &m);
    let mut todos_flujos = flujos(&c, None);
    todos_flujos.extend(flujos_btc(&c, &m));
    let total_json = json!({
        "items": t.items.iter().map(|i| json!({
            "key": i.key, "name": i.nombre, "usd": i.usd, "ars": i.ars, "cost": i.costo, "qty": i.qty
        })).collect::<Vec<_>>(),
        "missing": t.faltan, "value": t.valor, "ars": t.ars, "cost": t.costo, "costAll": t.costo_todo,
        "costOk": t.costo_ok, "btcCostGap": t.btc_sin_costo, "realized": t.realizado, "open": t.abiertas,
        "tir": if !t.items.is_empty() && t.faltan.is_empty() { tir(tir_de(&todos_flujos, t.valor, hoy)) } else { Value::Null },
    });
    let col = Colores::de(&c);
    let mut colores = Map::new();
    for k in tickers.iter().map(String::as_str).chain(["BTC", "NVDA"]) {
        colores.insert(k.into(), json!(col.de_activo(k)));
    }
    let torta = torta(&c, &t.items)
        .iter()
        .map(|p| {
            json!({
                "key": p.key, "name": p.nombre, "usd": p.usd, "ars": p.ars, "color": p.color, "members": p.miembros
            })
        })
        .collect::<Vec<_>>();

    let var = |v: Option<gestion_core::inversiones::total::VarDia>| {
        v.map_or(
            Value::Null,
            |v| json!({ "pct": v.pct, "px": v.px, "when": v.cuando.texto() }),
        )
    };
    let mut var_ced = Map::new();
    for k in &tickers {
        var_ced.insert(k.clone(), var(var_cedear(&m, k)));
    }
    let variacion = json!({ "cedears": var_ced, "btc": var(var_btc(&m)) });

    let h = Historia::nueva(&c, &m, hoy);
    let mut historicos = Map::new();
    for k in &tickers {
        historicos.insert(
            k.clone(),
            h.serie(k)
                .map_or(Value::Null, |s| json!({ "est": s.est, "s": serie(&s.s) })),
        );
    }
    let ajustes: Vec<f64> = c
        .ops
        .iter()
        .map(|o| h.ajuste(&o.ticker, o.fecha))
        .chain(c.splits.iter().map(|s| h.ajuste(&s.ticker, s.fecha)))
        .collect();

    let a = h.cedears();
    // Sin operaciones o sin histórico, la web no arma la lista de estimados.
    let a_est = match a.falta {
        Some(FaltaEvolucion::SinOperaciones | FaltaEvolucion::SinHistorico) => Value::Null,
        _ => json!(a.est),
    };
    let (b_pts, b_falta) = h.btc_ccl();
    let tot = h.total();
    let nota_total = match tot.falta {
        Some(f) if tot.falta_parte => format!("{} Apretá Actualizar precios.", f.texto()),
        Some(f) => f.texto().to_string(),
        None => format!(
            "CEDEARs e IBIT al CCL de cada día; BTC pasado a pesos con el dólar cripto y a dólares al CCL. {}{}",
            nota_estimadas(&tot.est),
            if tot.sin_hist.is_empty() {
                String::new()
            } else {
                format!(
                    "Sin histórico de {}: se valúan al último precio operado.",
                    tot.sin_hist.join(", ")
                )
            }
        ),
    };
    let evolucion = json!({
        "cedears": {
            "pts": puntos(&a.pts), "noHist": a.sin_hist, "est": a_est,
            "err": a.falta.map_or("", |f| f.texto())
        },
        "btcCcl": { "pts": puntos(&b_pts), "err": b_falta.map_or("", |f| f.texto()) },
        "nota": nota_estimadas(&a.est),
        "total": {
            "pts": if tot.falta.is_some() { Value::Null } else { puntos(&tot.pts) },
            "nota": nota_total
        },
        "bitcoin": {
            "cripto": grafico_btc(&h.bitcoin(RefCripto::Cripto)),
            "ccl": grafico_btc(&h.bitcoin(RefCripto::Ccl))
        }
    });

    let ap = aportes(&c, &m, hoy);
    let aportes = json!({
        "months": ap.meses.iter().map(|r| json!({
            "m": r.mes, "by": objeto(&r.por), "total": r.total, "goal": r.meta
        })).collect::<Vec<_>>(),
        "assets": ap.activos,
        "totals": if ap.meses.is_empty() { Value::Null } else { objeto(&ap.totales) },
    });

    let planes: Vec<Value> = esc["planes"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|p| {
            let obj = if p.get("targets").is_some() {
                pares(&p["targets"])
            } else {
                c.objetivos.clone()
            };
            let mins = if p.get("mins").is_some() {
                pares(&p["mins"])
            } else {
                c.minimos.clone()
            };
            let via = match p.get("via").and_then(Value::as_str) {
                Some("BTC") => ViaBtc::Btc,
                Some(_) => ViaBtc::Ibit,
                None => c.via_btc,
            };
            let g = grupos(&t, &obj);
            let res = match calcular(&g, &t, &m, &obj, &mins, p["ars"].as_f64().unwrap(), via) {
                Err(e) => json!({ "error": e.texto() }),
                Ok(pl) => json!({
                    "rows": pl.filas.iter().map(|f| json!({
                        "k": f.k, "pesos": f.pesos, "after": f.despues, "units": f.unidades
                    })).collect::<Vec<_>>(),
                    "used": pl.usado, "left": pl.sobra
                }),
            };
            json!({ "grupos": { "vals": objeto(&g.vals), "keys": g.keys }, "res": res })
        })
        .collect();

    let sugerencias = sugerencias(&c, &m)
        .iter()
        .map(|s| json!({ "ticker": s.ticker, "date": d(s.fecha), "factor": s.factor, "ratio": s.ratio }))
        .collect::<Vec<_>>();

    json!({
        "hoy": d(hoy), "posiciones": posiciones, "cotizaciones": cotizaciones, "cedears": cedears,
        "cripto": cripto, "ibit": ibit, "libro": libro, "total": total_json, "colores": colores,
        "torta": torta, "variacion": variacion, "historicos": historicos, "ajustes": ajustes,
        "evolucion": evolucion, "aportes": aportes, "planes": planes, "sugerencias": sugerencias,
        "btcFrom": c.btc_desde().map(d)
    })
}

/* ---------- Comparación ---------- */

fn comparar(ruta: &str, rust: &Value, web: &Value, difs: &mut Vec<String>) {
    match (rust, web) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-7 * b.abs().max(1.0) {
                difs.push(format!("{ruta}: rust {a} ≠ web {b}"));
            }
        }
        // Intl.NumberFormat separa "$" del número con un espacio duro.
        (Value::String(a), Value::String(b)) => {
            if a.replace('\u{a0}', " ") != b.replace('\u{a0}', " ") {
                difs.push(format!("{ruta}: rust {a:?} ≠ web {b:?}"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                difs.push(format!(
                    "{ruta}: rust tiene {} elementos, web {}",
                    a.len(),
                    b.len()
                ));
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                comparar(&format!("{ruta}[{i}]"), x, y, difs);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for k in b.keys().filter(|k| !a.contains_key(*k)) {
                difs.push(format!("{ruta}.{k}: falta en rust"));
            }
            for k in a.keys().filter(|k| !b.contains_key(*k)) {
                difs.push(format!("{ruta}.{k}: sobra en rust"));
            }
            for (k, x) in a {
                if let Some(y) = b.get(k) {
                    comparar(&format!("{ruta}.{k}"), x, y, difs);
                }
            }
        }
        _ if rust == web => {}
        _ => difs.push(format!("{ruta}: rust {rust} ≠ web {web}")),
    }
}

fn informar(nombre: &str, difs: &[String]) -> bool {
    if difs.is_empty() {
        return true;
    }
    eprintln!("✗ {nombre}: {} diferencias", difs.len());
    for x in difs.iter().take(40) {
        eprintln!("    {x}");
    }
    false
}

#[test]
fn la_muestra_da_igual_que_la_web() {
    let mut nombres: Vec<String> = std::fs::read_dir(carpeta("muestra_inv"))
        .expect("falta tests/muestra_inv")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".json"))
        .collect();
    nombres.sort();
    assert!(
        !nombres.is_empty(),
        "no hay escenarios en tests/muestra_inv"
    );
    let mut bien = true;
    for n in &nombres {
        let esc = leer(&carpeta("muestra_inv").join(n));
        let golden = leer(&carpeta("golden_inv").join(n));
        assert_eq!(
            esc["hoy"], golden["hoy"],
            "{n}: el golden es de otra fecha; regenerarlo"
        );
        let mut difs = Vec::new();
        comparar("", &calcular_todo(&esc), &golden, &mut difs);
        bien &= informar(n, &difs);
    }
    assert!(
        bien,
        "hay escenarios que no coinciden con la web (detalle arriba)"
    );
}

#[test]
fn tus_datos_dan_igual_que_la_web() {
    let local = carpeta("local");
    let golden = local.join("golden_inv.json");
    if !golden.exists() {
        eprintln!(
            "Sin {}: se saltea (node tools/golden/golden_inv.mjs --local).",
            golden.display()
        );
        return;
    }
    let m = leer(&local.join("mercado.json"));
    let esc = json!({
        "hoy": m["hoy"], "cartera": leer(&local.join("cartera.json")), "mercado": m["mercado"],
        "manual": m["manual"], "planes": m["planes"]
    });
    let mut difs = Vec::new();
    comparar("", &calcular_todo(&esc), &leer(&golden), &mut difs);
    assert!(
        informar("tus datos", &difs),
        "tus datos no coinciden con la web (detalle arriba)"
    );
}
