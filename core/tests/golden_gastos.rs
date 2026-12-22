//! Tests golden de Gastos: los cálculos en Rust tienen que dar lo mismo que la versión web.
//!
//! - `tests/muestra/*.json`: escenarios sintéticos `{ hoy, gastos, cartera }` (los arma
//!   `tools/golden/muestra.mjs`).
//! - `tests/golden/*.json`: lo que calcula la versión web sobre cada escenario, con los cambios
//!   acordados (los genera `node tools/golden/golden.mjs`).
//! - `tests/local/golden.json`: lo mismo con tus datos reales (fuera de git; se genera con
//!   `node tools/golden/golden.mjs --local`). Si no está, ese test no hace nada.
//!
//! Cada escenario se importa con la misma importación que usa la app, se calcula todo y se arma
//! un JSON con la misma forma que el de la web. Después se comparan campo por campo: los montos
//! y porcentajes con una tolerancia mínima (la web suma con decimales, que arrastran errores de
//! redondeo del orden de 0,000000001).

use std::path::{Path, PathBuf};

use gestion_core::db::Base;
use gestion_core::dinero::Pesos;
use gestion_core::fechas::NaiveDate;
use gestion_core::gastos::{
    Consejo, FilaMes, Kind, Mejora, Mejoras, Movimiento, Movimientos, Resumen, analizar, balances,
    este_mes,
};
use gestion_core::importar::{Preparado, preparar_cartera, preparar_gastos};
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

/// Importa los datos como lo hace la app (los dos módulos, por separado).
fn importar(gastos: &Value, cartera: Option<&Value>, hoy: NaiveDate) -> Base {
    let mut base = Base::en_memoria().unwrap();
    let mut informes = Vec::new();
    if let Some(c) = cartera.filter(|c| !c.is_null()) {
        informes.push(
            preparar_cartera(&c.to_string())
                .unwrap()
                .guardar(&mut base)
                .unwrap(),
        );
    }
    informes.push(
        preparar_gastos(&gastos.to_string(), hoy)
            .unwrap()
            .guardar(&mut base)
            .unwrap(),
    );
    for i in informes {
        assert!(
            i.descartadas.is_empty(),
            "la importación descartó filas: {:?}",
            i.descartadas.iter().map(|d| &d.motivo).collect::<Vec<_>>()
        );
    }
    base
}

fn fecha(v: &Value) -> NaiveDate {
    NaiveDate::parse_from_str(v.as_str().expect("hoy"), "%Y-%m-%d").unwrap()
}

/* ---------- Resultados de Rust con la forma del JSON de la web ---------- */

fn p(x: Pesos) -> Value {
    json!(x.en_pesos())
}

fn d(f: NaiveDate) -> Value {
    json!(f.format("%Y-%m-%d").to_string())
}

fn mov(m: &Movimiento) -> Value {
    json!({
        "id": m.id, "date": d(m.fecha), "type": m.tipo.k, "desc": m.descr, "amount": p(m.monto),
        "cat": m.cat, "calc": m.calc, "auto": m.origen.map(|o| o.clave()),
    })
}

fn fila(f: &FilaMes) -> Value {
    json!({
        "m": f.mes.to_string(), "from": d(f.desde), "to": f.hasta.map(d), "salary": f.de_sueldo,
        "ingresos": p(f.ingresos), "egresos": p(f.egresos), "balance": p(f.balance),
        "gasto": p(f.gasto), "inversion": p(f.inversion), "impuesto": p(f.impuesto),
        "liquidos": p(f.liquidos),
        "cats": f.cats.iter().map(|(k, v)| json!([k, p(*v)])).collect::<Vec<_>>(),
        "gastos": f.gastos.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
    })
}

fn calcular(base: &Base, hoy: NaiveDate) -> Value {
    let movs = Movimientos::cargar(base, hoy).unwrap();
    let b = balances(&movs);
    let r = Resumen::calcular(&movs, hoy);
    let lista = |v: Vec<&Movimiento>| v.into_iter().map(mov).collect::<Vec<_>>();
    let descripciones = |k: Kind| {
        movs.descripciones(k, hoy)
            .into_iter()
            .map(|x| json!({ "desc": x.descr, "type": x.tipo, "cat": x.cat }))
            .collect::<Vec<_>>()
    };

    let mut fechas: Vec<NaiveDate> = movs
        .todos(Kind::Ingreso)
        .iter()
        .chain(movs.todos(Kind::Egreso))
        .map(|m| m.fecha)
        .chain([hoy])
        .collect();
    fechas.sort();
    fechas.dedup();
    let mes_de: Map<String, Value> = fechas
        .into_iter()
        .map(|f| {
            (
                f.format("%Y-%m-%d").to_string(),
                json!(r.periodos.mes_de(f).to_string()),
            )
        })
        .collect();

    let detalle: Vec<Value> = (0..r.meses.len())
        .map(|i| {
            let x = r.detalle(i, hoy);
            json!({
                "m": r.meses[i].mes.to_string(),
                "previos": x.previos.iter().map(|m| m.to_string()).collect::<Vec<_>>(),
                "promedio_gasto": x.promedio_gasto, "dias": x.dias, "por_dia": x.por_dia,
                "hasta": d(x.hasta), "te_quedo": x.te_quedo,
                "mas_grandes": x.mas_grandes.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
                "cats": x.cats.iter().map(|c| json!({ "k": c.k, "v": p(c.monto), "avg": c.promedio, "count": c.cantidad })).collect::<Vec<_>>(),
            })
        })
        .collect();

    let g = r.grafico();
    let mejoras = match analizar(&r) {
        Mejoras::Faltan { tiene, necesita } => {
            json!({ "ok": false, "months": tiene, "need": necesita })
        }
        Mejoras::Listo(a) => {
            let meses = |v: &[&FilaMes]| v.iter().map(|f| f.mes.to_string()).collect::<Vec<_>>();
            json!({
                "ok": true, "win": meses(&a.ventana), "recent": meses(a.recientes()), "base": meses(a.base()),
                "byIncome": a.por_ingresos, "gasto": p(a.gasto), "liquidos": p(a.liquidos),
                "avg": a.promedio, "avgRecent": a.promedio_reciente, "avgBase": a.promedio_base,
                "save": a.ahorro, "saveRecent": a.ahorro_reciente, "saveBase": a.ahorro_base,
                "red": meses(&a.en_rojo),
                "cats": a.cats.iter().map(|c| json!({
                    "k": c.k, "series": c.serie.iter().map(|v| p(*v)).collect::<Vec<_>>(),
                    "total": p(c.total), "avg": c.promedio, "share": c.parte_gastos, "incomeShare": c.parte_ingresos,
                    "before": c.antes, "now": c.ahora, "avgRecent": c.promedio_reciente, "avgBase": c.promedio_base,
                    "count": c.cantidad,
                    "peak": { "m": c.pico.0.to_string(), "v": p(c.pico.1) },
                    "recentTop": { "m": c.pico_reciente.0.to_string(), "v": p(c.pico_reciente.1), "part": c.pico_reciente.2 },
                })).collect::<Vec<_>>(),
                "tips": a.consejos.iter().map(|t| match t {
                    Consejo::Sube { k, impacto } => json!({ "kind": "up", "impact": impacto, "k": k }),
                    Consejo::Ahorro { impacto, antes, ahora } => json!({ "kind": "save", "impact": impacto, "from": antes, "to": ahora }),
                    Consejo::Chicos { impacto, cantidad, total, por_mes, limite, top } => json!({
                        "kind": "small", "impact": impacto, "count": cantidad, "total": p(*total),
                        "perMonth": por_mes, "limit": limite, "top": top }),
                    Consejo::EnRojo { meses } => json!({ "kind": "red", "impact": 0, "months": meses.iter().map(|m| m.to_string()).collect::<Vec<_>>() }),
                    Consejo::DeGolpe { cats, por_mes } => json!({ "kind": "peak", "impact": 0, "cats": cats, "perMonth": por_mes }),
                    Consejo::Tarjetas { .. } => json!({ "kind": "cards", "impact": 0, "k": "tarjetas" }),
                }).collect::<Vec<_>>(),
                "better": a.mejoras.iter().map(|m| match m {
                    Mejora::Categoria { k, ahorro } => json!({ "k": k, "saved": ahorro }),
                    Mejora::Ahorro { antes, ahora } => json!({ "k": "save", "from": antes, "to": ahora }),
                }).collect::<Vec<_>>(),
            })
        }
    };

    let este = match este_mes(&r, &b, hoy) {
        None => json!({ "ok": false }),
        Some(t) => json!({
            "ok": true, "m": t.mes.to_string(), "from": d(t.desde), "end": d(t.fin), "estimated": t.estimado,
            "day": t.dia, "left": t.faltan,
            "prev": t.previos.iter().map(|f| f.mes.to_string()).collect::<Vec<_>>(),
            "spent": p(t.gastado), "pending": p(t.pendiente), "pace": t.ritmo, "normal": t.normal,
            "daily": { "avg": t.dia_a_dia.promedio, "max": p(t.dia_a_dia.maximo) },
            "bills": t.pagos.iter().map(|x| json!({
                "k": x.k, "avg": x.promedio, "max": p(x.maximo), "paid": p(x.pagado),
                "due": x.falta, "dueMax": p(x.falta_max) })).collect::<Vec<_>>(),
            "billsDue": t.pagos_faltan, "need": t.necesita, "needMax": p(t.necesita_max),
            "have": p(t.tiene), "perDay": t.por_dia, "usualPerDay": t.por_dia_habitual,
        }),
    };

    json!({
        "hoy": d(hoy),
        "balances": {
            "liquido": p(b.liquido), "reservado": p(b.reservado), "total": p(b.total),
            "ingresos": p(b.ingresos), "egresos": p(b.egresos), "count": b.cantidad,
        },
        "ingresos": lista(movs.ordenados(Kind::Ingreso, hoy)),
        "egresos": lista(movs.ordenados(Kind::Egreso, hoy)),
        "pendientes": lista(movs.pendientes(hoy)),
        "descripciones": { "ingresos": descripciones(Kind::Ingreso), "egresos": descripciones(Kind::Egreso) },
        "periodos": r.periodos.inicios().iter().map(|s| json!({ "key": s.mes.to_string(), "from": d(s.desde) })).collect::<Vec<_>>(),
        "mes_de": mes_de,
        "actual": r.actual.to_string(),
        "meses": r.meses.iter().map(fila).collect::<Vec<_>>(),
        "detalle": detalle,
        "grafico": {
            "anio": g.anio,
            "este": g.este.iter().map(|v| p(*v)).collect::<Vec<_>>(),
            "anterior": g.anterior.iter().map(|v| p(*v)).collect::<Vec<_>>(),
        },
        "mejoras": mejoras,
        "este_mes": este,
    })
}

/* ---------- Comparación ---------- */

/// Compara dos JSON y anota cada diferencia con su ruta (`meses[3].gasto`).
fn comparar(ruta: &str, rust: &Value, web: &Value, difs: &mut Vec<String>) {
    match (rust, web) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-7 * b.abs().max(1.0) {
                difs.push(format!("{ruta}: rust {a} ≠ web {b}"));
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

/// Corre un escenario y devuelve las diferencias.
fn diferencias(gastos: &Value, cartera: Option<&Value>, golden: &Value) -> Vec<String> {
    let hoy = fecha(&golden["hoy"]);
    let base = importar(gastos, cartera, hoy);
    let mut difs = Vec::new();
    comparar("", &calcular(&base, hoy), golden, &mut difs);
    difs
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
    let mut nombres: Vec<String> = std::fs::read_dir(carpeta("muestra"))
        .expect("falta tests/muestra")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".json"))
        .collect();
    nombres.sort();
    assert!(!nombres.is_empty(), "no hay escenarios en tests/muestra");
    let mut bien = true;
    for n in &nombres {
        let esc = leer(&carpeta("muestra").join(n));
        let golden = leer(&carpeta("golden").join(n));
        assert_eq!(
            esc["hoy"], golden["hoy"],
            "{n}: el golden es de otra fecha; regenerarlo"
        );
        bien &= informar(n, &diferencias(&esc["gastos"], esc.get("cartera"), &golden));
    }
    assert!(
        bien,
        "hay escenarios que no coinciden con la web (detalle arriba)"
    );
}

#[test]
fn tus_datos_dan_igual_que_la_web() {
    let local = carpeta("local");
    let golden = local.join("golden.json");
    if !golden.exists() {
        eprintln!(
            "Sin {}: se saltea (node tools/golden/golden.mjs --local).",
            golden.display()
        );
        return;
    }
    let difs = diferencias(
        &leer(&local.join("gastos.json")),
        Some(&leer(&local.join("cartera.json"))),
        &leer(&golden),
    );
    assert!(
        informar("tus datos", &difs),
        "tus datos no coinciden con la web (detalle arriba)"
    );
}
