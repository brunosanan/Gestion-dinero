# Datos reales (solo en tu PC)

Esta carpeta está en `.gitignore`: lo que pongas acá no se sube.

Con `cartera.json` y `gastos.json` (copias de los de la web) acá:

1. `node tools/golden/golden.mjs --local` calcula con la versión web y guarda `golden.json` (con la fecha de hoy).
2. `cargo test -p gestion-core` importa tus datos y compara los cálculos de Rust con ese `golden.json`
   (test `tus_datos_dan_igual_que_la_web`). Además `datos_locales` muestra los balances y cuánto tardan las cuentas:
   `cargo test --release -p gestion-core --test datos_locales -- --nocapture`.

Si faltan los archivos, esos tests se saltean.
