# Instrucciones para agentes

App de escritorio para Windows (Rust + Slint + SQLite) que reemplaza a la versión web de `web-legacy/`.
El plan, con **todas** las decisiones tomadas y por qué, está en [`docs/PLAN.md`](docs/PLAN.md): leelo
antes de proponer o cambiar algo. Lo que ya se hizo está en [`CHANGELOG.md`](CHANGELOG.md).

## Cómo trabajar con el usuario

- **Siempre en castellano rioplatense** (respuestas, comentarios del código, PLAN y CHANGELOG). Nunca en
  inglés. **Los textos de la app, en cambio, son neutros** (U-1): sin voseo ni coloquialismos, en forma
  impersonal ("Cargar una meta", "Gastado"); "importe", "dinero" y "copia de seguridad". También las
  notas del CHANGELOG, que se ven en el aviso de actualización.
- **Está aprendiendo Rust.** Explicá en palabras simples lo que haga falta. Prefiere que la app gaste
  pocos recursos aunque cueste más programarla.
- **No asumir decisiones.** Antes de cada fase, armá las preguntas (F5-1, F5-2…) con qué es cada
  cosa, las opciones y qué gana o pierde cada una, y una recomendación. Esperá una respuesta
  explícita: el silencio no aprueba nada. Las respuestas van a la tabla de decisiones del PLAN.
  Si en el camino aparece algo no decidido, se pregunta; lo que se ajusta solo por cómo se ve
  (anchos, textos que no entran) se hace y se avisa al terminar.
- **Git: solo lectura.** Se puede `status`, `log`, `diff`, `show`, `branch -v`. Nunca `add`, `commit`,
  `push`, `stash`, `checkout`, `reset`, `restore`, `tag` ni nada que escriba: los commits los hace el
  usuario. Al terminar algo, pasá las verificaciones y sugerí el mensaje del commit.
- **Datos personales nunca al repo:** los JSON de la web, las `.db` y `core/tests/local/*` están en
  `.gitignore`. A las APIs de precios solo se les mandan tickers.
- Al cerrar una fase: PLAN (revisión nueva, fase con ✅) y CHANGELOG, y un resumen de lo hecho, lo
  que no se pudo probar y lo que queda por contestar.

## Estado

F0 a F7 terminadas (Gastos e Inversiones completos, backups, exportar, Configuración, instalador y
actualizaciones con Velopack, una sola ventana, atajos y Ayuda). `web-legacy/` está congelada: solo la usan los
golden. **Sigue ordenar el backlog** (PLAN, §11) y, con la 0.4.0 estable, unir `desktop` a `main` y armar el CI
de los tags (F7-6). Ojo: subir un tag `v…` **publica la versión solo**, sin borrador.

## Comandos

En Git Bash, primero `export PATH="$HOME/.cargo/bin:$PATH"`.

```bash
cargo build -p gestion-dinero                                # la app (paquete gestion-dinero, exe GestionDinero)
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings       # tiene que quedar sin avisos
cargo test --workspace                                       # incluye los golden contra la web
```

Los golden comparan los cálculos de Rust con los de la web (`tools/golden/`, con Node). Con datos reales
(opcionales, solo en la PC del usuario) ver [`core/tests/local/README.md`](core/tests/local/README.md).

La versión de Rust está fija en `rust-toolchain.toml` (también para GitHub Actions): se sube a propósito.

## Datos mientras se programa

- La compilación de desarrollo usa **`%APPDATA%\GestionDinero-dev`**; la versión final,
  `%APPDATA%\GestionDinero`. Las pruebas nunca tocan los datos reales.
- Antes de probar algo que guarda (cargar, borrar, importar), copiá `gestion.db` de esa carpeta a un
  lugar temporal y volvela a poner al terminar.
- Si la carpeta está vacía (PC nueva), se cargan datos desde el menú Archivo → "Importar gastos.json
  de la web…" y "Importar cartera.json de la web…" (los JSON los copia el usuario a mano).
- Una sola ventana a la vez: si el usuario tiene abierta la de desarrollo, abrir otra solo trae la suya al
  frente y sale.
- Instalador: `tools/empaquetar.ps1 -Prueba <carpeta>` arma uno aparte (otro nombre, otros datos). El crate
  `velopack` y `vpk` tienen que ser de la misma versión.

## Probar en pantalla

Con [`tools/captura.ps1`](tools/captura.ps1): clics, rueda y teclas como mensajes a la ventana y una
captura con PrintWindow. El uso está al principio del script. Reglas:

- **Nunca mandar teclas ni clics reales** (SendInput, mover el mouse): el usuario puede estar usando la PC.
- Abrir la app con `Start-Process -PassThru`, anotar el PID y cerrar **solo ese** al terminar. Hay que
  cerrarla antes de compilar (si no, el exe queda bloqueado).
- Ctrl/Alt/Mayús y el menú de arriba no se pueden probar así: decile al usuario qué probar a mano.
- En las capturas, lo que queda fuera de la pantalla sale blanco (no es un error de dibujo).
- La ventana arranca en 1240×820; lo que se vea tiene que entrar en ese tamaño.

## Estructura y convenciones

- `core/`: lógica sin interfaz, con tests. `app/src/`: conecta las pantallas con `core`.
  `app/ui/*.slint`: las pantallas. `core` no depende de `app`.
- Montos en pesos: centavos enteros (`core::dinero::Pesos`). Fechas en la base: `AAAA-MM-DD`.
- Deshacer: `core::historial::Historial<C: Reversible>`, uno por sección (`gastos::cambios::Historial`
  e `inversiones::cambios::HistorialInv`).
- Todo cambio en los datos pasa por `Historial`, que hace el backup del día (`respaldo::con_backup_diario`).
- Internet: hilos comunes con `ureq` (sin tokio). El hilo deja el resultado en un buzón
  (`Arc<Mutex<Option<…>>>`) y avisa con `slint::invoke_from_event_loop`.
- Los mensajes de error y los textos parten de los de la web, pasados a la forma neutra (U-1). Si cambia uno
  que comparan los golden, va a la tabla `TEXTOS` de `core/tests/golden_inversiones.rs`.
- **Finales de línea:** hay archivos con CRLF y otros con LF (git los normaliza). Al editar con un
  script, respetá los que tenga el archivo.

### Slint 1.19: cosas que ya trajeron problemas

- Un componente se declara antes de usarse. `col` y `row` son nombres reservados.
- Un elemento dentro de un `if` no se puede nombrar desde afuera.
- `viewport-y` está obsoleto: usar `content-y`.
- En un `ScrollView`, `content-height` no puede depender de `content-y` (ni a través de otra propiedad): compila,
  pero al usar la rueda la app se cierra con "Recursion detected". Ver `retener` en `app/ui/gastos/lista.slint`.
- Un `Text` con `x` o `y` propios deja de pasarle su tamaño y estiramiento al componente que lo contiene (ver `Boton`).
- Para usar un `global` desde Rust hay que exportarlo en `main.slint`.
- Una tabla (`for`) vuelve a crear sus filas cuando recibe un modelo nuevo, y un recuadro donde se
  está escribiendo pierde el foco. Para actualizar mientras se escribe, reusar el mismo modelo y cambiar
  solo las filas (ver `filas_fijas` en `app/src/inversiones/plan.rs`).
