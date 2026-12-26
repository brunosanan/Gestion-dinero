//! Lo exportado en JSON es igual a lo que se importó: se prueba con las muestras de los golden y, si
//! están, con tus datos (`core/tests/local/`).

use std::path::{Path, PathBuf};

use gestion_core::db::Base;
use gestion_core::exportar::{Formato, Que, archivos};
use gestion_core::fechas::hoy;
use gestion_core::importar::{Preparado, preparar_cartera, preparar_gastos};
use serde_json::Value;

/// Los números como `f64`: para JSON, `3` y `3.0` son lo mismo.
fn normal(v: &Value) -> Value {
    match v {
        Value::Number(n) => Value::from(n.as_f64().unwrap()),
        Value::Array(a) => a.iter().map(normal).collect(),
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), normal(v))).collect(),
        otro => otro.clone(),
    }
}

fn exportar(base: &Base) -> [String; 2] {
    let mut a = archivos(base, Que::Todo, Formato::Json, hoy()).unwrap();
    let cartera = a.pop().unwrap().contenido;
    [a.pop().unwrap().contenido, cartera]
}

/// Importa, exporta y compara con el original; después importa lo exportado y vuelve a comparar.
fn ida_y_vuelta(gastos: &Value, cartera: &Value, donde: &str) {
    let mut originales = [gastos.to_string(), cartera.to_string()];
    for vuelta in 0..2 {
        let mut base = Base::en_memoria().unwrap();
        preparar_gastos(&originales[0], hoy())
            .unwrap()
            .guardar(&mut base)
            .unwrap();
        preparar_cartera(&originales[1])
            .unwrap()
            .guardar(&mut base)
            .unwrap();
        let nuevos = exportar(&base);
        for (nuevo, original) in nuevos.iter().zip([gastos, cartera]) {
            let nuevo: Value = serde_json::from_str(nuevo).unwrap();
            for (clave, valor) in original.as_object().unwrap() {
                // Sin mostrar el contenido: pueden ser datos reales.
                assert!(
                    normal(&nuevo[clave]) == normal(valor),
                    "{donde}: \"{clave}\" cambió (vuelta {vuelta})"
                );
            }
        }
        originales = nuevos;
    }
}

fn leer(ruta: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(ruta).unwrap()).unwrap()
}

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

#[test]
fn las_muestras_van_y_vuelven() {
    // Un cartera.json solo con "version" no se reconoce al importar: se compara contra uno vacío.
    let vacia: Value = serde_json::json!({ "transactions": [] });
    let vacios: Value = serde_json::json!({ "ingresos": [], "egresos": [] });
    let mut n = 0;
    for carpeta in ["muestra", "muestra_inv"] {
        for archivo in std::fs::read_dir(tests().join(carpeta)).unwrap() {
            let ruta = archivo.unwrap().path();
            let doc = leer(&ruta);
            let gastos = doc.get("gastos").unwrap_or(&vacios);
            assert!(doc.get("gastos").or(doc.get("cartera")).is_some());
            let cartera = doc
                .get("cartera")
                .filter(|c| c.get("transactions").is_some())
                .unwrap_or(&vacia);
            ida_y_vuelta(gastos, cartera, &ruta.display().to_string());
            n += 1;
        }
    }
    assert!(n >= 9);
}

#[test]
fn tus_datos_van_y_vuelven() {
    let local = tests().join("local");
    let (gastos, cartera) = (local.join("gastos.json"), local.join("cartera.json"));
    if !gastos.exists() || !cartera.exists() {
        eprintln!("Sin datos locales: se saltea.");
        return;
    }
    ida_y_vuelta(&leer(&gastos), &leer(&cartera), "datos locales");
}
