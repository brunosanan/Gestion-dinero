//! Test opcional con tus datos reales: importa `core/tests/local/gastos.json` y `cartera.json`
//! (carpeta fuera de git). Si no están, el test no hace nada.
//!
//! Para ver los números: `cargo test -p gestion-core --test datos_locales -- --nocapture`

use std::path::Path;

use gestion_core::db::Base;
use gestion_core::gastos::balances;
use gestion_core::importar::{Preparado, preparar_cartera, preparar_gastos};

#[test]
fn importa_tus_datos_sin_descartar_nada() {
    let carpeta = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/local");
    let (gastos, cartera) = (carpeta.join("gastos.json"), carpeta.join("cartera.json"));
    if !gastos.exists() || !cartera.exists() {
        eprintln!("Sin datos locales en {}: se saltea.", carpeta.display());
        return;
    }

    let mut base = Base::en_memoria().unwrap();
    for informe in [
        preparar_cartera(&std::fs::read_to_string(&cartera).unwrap())
            .unwrap()
            .guardar(&mut base)
            .unwrap(),
        preparar_gastos(&std::fs::read_to_string(&gastos).unwrap())
            .unwrap()
            .guardar(&mut base)
            .unwrap(),
    ] {
        println!("{}: {:?}", informe.modulo.nombre(), informe.importadas);
        for d in &informe.descartadas {
            println!("  descartada {} #{}: {}", d.lista, d.posicion, d.motivo);
        }
        for a in &informe.avisos {
            println!("  aviso: {a}");
        }
        assert!(informe.descartadas.is_empty(), "no debería descartar nada");
    }

    let b = balances(&base).unwrap();
    println!("ingresos_cent={}", b.ingresos.centavos());
    println!("egresos_cent={}", b.egresos.centavos());
    println!("liquido_cent={}", b.liquido.centavos());
    println!("reservado_cent={}", b.reservado.centavos());
    println!("desde_inversiones={}", b.desde_inversiones);
    for t in &b.por_tipo {
        println!(
            "{}:{} cent={} n={}",
            t.kind.clave(),
            t.tipo,
            t.total.centavos(),
            t.cantidad
        );
    }
}
