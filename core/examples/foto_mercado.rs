//! Baja los precios reales de tu cartera y guarda la foto en `core/tests/local/mercado.json`, para
//! comparar los cálculos de Inversiones con la web sobre tus datos (ver `tests/local/README.md`):
//!
//!   cargo run -p gestion-core --example foto_mercado
//!   node tools/golden/golden_inv.mjs --local
//!   cargo test -p gestion-core --test golden_inversiones
//!
//! Usa la misma red que la app (`inversiones::red`), así también sirve para probarla.

use std::path::Path;
use std::time::Instant;

use gestion_core::db::Base;
use gestion_core::importar::{Preparado, preparar_cartera};
use gestion_core::inversiones::red::{Red, actualizar, pedir, pendientes};
use gestion_core::inversiones::{Cartera, Mercado};
use serde_json::json;

fn main() {
    let local = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("local");
    let texto = std::fs::read_to_string(local.join("cartera.json"))
        .expect("falta core/tests/local/cartera.json");
    let mut base = Base::en_memoria().unwrap();
    preparar_cartera(&texto)
        .unwrap()
        .guardar(&mut base)
        .unwrap();
    let c = Cartera::cargar(&base).unwrap();

    let mut m = Mercado::default();
    let red = Red::nueva();
    if std::env::args().any(|a| a == "--detalle") {
        let ahora = chrono::Utc::now().timestamp_millis();
        for p in pendientes(&c, &m.cache, ahora, true) {
            if let Err(e) = pedir(&p, &red, ahora) {
                println!("{}: {e}", p.nombre());
            }
        }
    }
    let ahora = chrono::Utc::now().timestamp_millis();
    let t = Instant::now();
    let (llegaron, fallaron) = actualizar(&mut m, &c, &red, ahora, true);
    println!(
        "{} datos en {:.1} s; no se pudo traer: {}",
        llegaron.len(),
        t.elapsed().as_secs_f64(),
        if fallaron.is_empty() {
            "nada".into()
        } else {
            fallaron.join(", ")
        }
    );

    let hoy = gestion_core::fechas::hoy().format("%Y-%m-%d").to_string();
    // Unos montos para probar "¿Qué compro?" con tus objetivos.
    let planes = json!([{ "ars": 500000 }, { "ars": 1500000 }, { "ars": 3000000, "via": "BTC" }]);
    let foto = json!({ "hoy": hoy, "mercado": m.cache, "manual": m.manual, "planes": planes });
    std::fs::write(
        local.join("mercado.json"),
        serde_json::to_string(&foto).unwrap(),
    )
    .unwrap();
    println!("listo: core/tests/local/mercado.json (hoy = {hoy})");
}
