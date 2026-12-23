# Datos reales (solo en tu PC)

Esta carpeta está en `.gitignore`: lo que pongas acá no se sube.

Con `cartera.json` y `gastos.json` (copias de los de la web) acá:

1. `node tools/golden/golden.mjs --local` calcula con la versión web y guarda `golden.json` (con la fecha de hoy).
2. `cargo test -p gestion-core` importa tus datos y compara los cálculos de Rust con ese `golden.json`
   (test `tus_datos_dan_igual_que_la_web`). Además `datos_locales` muestra los balances y cuánto tardan las cuentas:
   `cargo test --release -p gestion-core --test datos_locales -- --nocapture`.

Para Inversiones, con `cartera.json` acá:

1. `cargo run -p gestion-core --example foto_mercado` baja los precios de hoy (solo manda los tickers) y guarda
   la foto en `mercado.json`, junto con tres montos de prueba para "¿Qué compro?".
2. `node tools/golden/golden_inv.mjs --local` calcula con la versión web sobre esa foto y guarda `golden_inv.json`.
3. `cargo test -p gestion-core --test golden_inversiones` compara (test `tus_datos_dan_igual_que_la_web`).

Si faltan los archivos, esos tests se saltean.
