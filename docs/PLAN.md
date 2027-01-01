# Plan: Gestión de dinero como app de escritorio

> **Revisión 20 (01/01/2027).** F7 terminada. Sus decisiones (F7-1 a F7-8): lista de atajos con F1, menú Ayuda, la web queda congelada y el tag publica la versión solo. `desktop` se une a `main` cuando la 0.4.0 esté estable.
>
> **Revisión 19 (29/12/2026).** Los meses de cobro a cobro valen también para Aportes y Plan, y en Configuración se puede elegir mes calendario (decisiones M-1 a M-5). Textos neutros en toda la app y un ojo en "Ocultar importes" (U-1 a U-3). Ingresos y Egresos con los balances arriba, pendientes desplegables y un solo desplazamiento (L-1 a L-4).
>
> **Revisión 18 (26/12/2026).** Todo decidido. F0 a F6 terminadas. F6: instalador y actualizaciones con Velopack, desinstalar y una sola ventana a la vez (decisiones F6-1 a F6-7). Sigue F7.

## 0. Punto de partida

| | `cartera/` (repo `Gestion-dinero`) | `control-gastos/` (repo `control-gastos`) |
|---|---|---|
| Qué es | App web que se abre con doble clic en `index.html` | Backend Java 20 + Spring Boot + H2 en memoria |
| Estado | En uso: Inversiones (CEDEARs, BTC, splits, aportes, plan) y Gastos (resumen, detalle, Mejoras, pendientes) | Esqueleto: alta de movimientos y auto-clasificación por palabra clave |
| Datos | `cartera.json` (51 operaciones de CEDEARs y 17 de BTC), `gastos.json` (115 ingresos y 459 egresos, todos en pesos enteros) | Ninguno |
| Destino | Se porta a Rust + Slint. La versión web se sigue usando hasta que la nueva la reemplace | Se archiva. Sus HU van a `docs/` |

## 1. Decisiones

| # | Tema | Decisión |
|---|---|---|
| P1 | Tecnología | **Rust nativo + Slint**. El rendimiento al usarla importa más que el costo de desarrollo |
| P2 | Proyecto Maven | **Archivar**. Las HU pasan a `docs/`; el repo se archiva en GitHub, confirmándolo en ese momento |
| P3 | Repo | `Gestion-dinero`, **público** desde la primera versión publicada (F6-1). Los instaladores se publican ahí mismo |
| P4 | Datos | **SQLite** dentro del programa. **Instalador** por usuario, no portable. Datos aparte del programa |
| P4b | Montos | **Pesos como centavos enteros** (`$4.500,50` → `450050`). Cantidades y cotizaciones, decimales |
| P4c | Desinstalar | **Se elige** entre conservar los datos o borrar todo. Si no se puede preguntar, se conservan |
| P5 | Red | **Hilos comunes + `ureq`** (sin `tokio`). Los precios se piden **al abrir** (respetando la caché, como hoy) y con **F5 o "Actualizar precios"** |
| P6 | Instancia y carpeta | **Una sola ventana a la vez**; datos en `%APPDATA%\GestionDinero\`; botón **"Abrir carpeta de datos"** |
| P7 | Actualizaciones | **Velopack**. La app busca versiones nuevas y **pregunta** antes de bajar. Al aceptar: "Reiniciar ahora" o "Al cerrar". **Se pueden saltear versiones** |
| P8 | Respaldos | **Solo los días con cambios**: los últimos 7 + 1 por mes durante 12 meses, más los últimos 5 previos a actualizar, importar o restaurar. Export **JSON y CSV**. Caché de precios aparte, sin backup |
| P9 | Privacidad | **Sin PIN ni cifrado**, y no está previsto agregarlo. Se mantiene "Ocultar montos" |
| P10 | Interfaz | **Look actual** por ahora (rediseño después). **Todos los atajos en la v1** (§7). Se dibuja **por software** por defecto; la placa de video se activa desde Configuración |
| P11 | Calidad | Tests golden con una **muestra sintética** que cubre todos los casos (+ test local opcional con datos reales, fuera de git). Perfil de release: `opt-level = "s"`, `lto`, `codegen-units = 1`, `strip` y `panic = "abort"`. **GitHub Actions desde ya**. Sin objetivos de RAM ni medición de renderers. **Sin firma de código**. Versiones `1.2.3` + `CHANGELOG.md` |
| P12 | Plataformas | **Windows 10/11 de 64 bits**. Si la placa de video falla, se dibuja por software. Celular y otros sistemas: backlog |
| P13 | Pasaje desde la web | La web se sigue usando mientras tanto. **Se importa solo desde los JSON**. Un precio cargado a mano **vence cuando la API trae uno nuevo** |
| F2-1 | Cálculos de Gastos | **Igual que la web**, con un solo cambio: "Este mes" también cuenta los meses sin gastos (ver "Diferencias con la web"). Los movimientos con fecha futura quedan como en la web: los egresos son pendientes (plata ya reservada) y un sueldo futuro ya abre su mes |
| F2-2 | Precisión | **Mixta**: las sumas en centavos exactos; promedios y porcentajes con decimales (`f64`), redondeados recién al mostrarlos |
| F2-3 | Dónde se calcula | **En memoria**: los movimientos se leen de la base una vez (≈1 ms con tus datos) y todas las cuentas se hacen en Rust (≈0,2 ms). Se vuelve a leer solo después de un cambio, no al cambiar de pantalla |
| F2-4 | Muestra para tests | **Varios escenarios chicos**, cada uno con su "hoy" fijo: `completo`, `ahorro-mejora`, `sin-sueldos`, `pocos-meses`, `vacio` |
| F3-1 | Editar un movimiento | En una **ventana emergente**, que se abre con un **botón de lápiz** al lado del de borrar. Lo que viene de Inversiones no se edita acá |
| F3-2 | Deshacer | **Un solo historial** para toda la app: Ctrl+Z / Ctrl+Y, **sin límite** mientras está abierta. Muestra qué se deshizo y va a esa lista |
| F3-3 | Buscar (Ctrl+F) | Por **descripción** (sin importar mayúsculas ni tildes) y por **monto** exacto, con la casilla **"Aproximado"** para ±15% |
| F3-4 | Convivir con la web | **No hace falta**: la web se cierra antes de usar la app. Los backups diarios quedan para F5 |
| F3-5 | Varias ventanas | Igual que F3-4: no se contempla usar la web y la app a la vez |
| F3-6 | Al abrir | **Siempre en Gastos → Resumen**; "Ocultar montos" **se recuerda** (`config.ocultarMontos`) |
| F3-7 | Tema | **Sigue el claro/oscuro de Windows** |
| F3-8 | Cambio de día | La app **mira la fecha una vez por minuto** y, si cambió, rehace las cuentas (los pendientes de hoy pasan a la lista) |
| F3-9 | Entregas | **Tres**: F3a ventana, Resumen y listas con filtros y búsqueda · F3b cargar, editar, borrar y deshacer · F3c detalle del mes, Mejoras y "Este mes" |
| F3-10 | Letra | **Segoe UI** para el texto y **Consolas** para los números: vienen con Windows y no suman peso. No se incluye IBM Plex (la de la web) |
| F3b-1 | Formulario de carga | **Ventana emergente** con "+ Nuevo ingreso/egreso" o Ctrl+I/Ctrl+E, sin cambiar de pantalla. La misma ventana edita. ✓ o Enter pasa lo escrito a **"Para cargar"** y deja el formulario listo para el siguiente (con el cursor en la descripción); **"Cargar"** (o Ctrl+Enter) guarda todo junto, y un Ctrl+Z lo deshace entero. Esc pregunta antes de descartar lo que quedó en "Para cargar" |
| F3b-2 | Elegir una fila | **Clic** marca la fila, **↑/↓** mueven la marca, **Enter** edita y **Supr** borra. Siguen los botones de lápiz y de borrar en cada fila |
| F3b-3 | Confirmar al borrar | **En la misma fila**: "¿Borrar? Sí, borrar / No" (Enter confirma, Esc cancela). Después aparece "Borrado · Ctrl+Z para deshacer" |
| F3b-4 | Campo de fecha | Texto **dd/mm/aaaa** con +/−/H y un **calendario propio** (el de Slint usa mm/dd/aaaa y no se puede cambiar). Acepta también d/m, d/m/aa y separadores `-` o `.` |
| F3b-5 | Sugerencias de descripción | **Lista propia** debajo del campo: hasta 8 descripciones ya usadas (primero las que empiezan igual), sin importar tildes ni mayúsculas y **sin repetir**; ↑/↓ y Enter, o clic. Al elegir una, propone tipo y categoría y el cursor pasa al monto |
| F3b-6 | Historial para deshacer | **En memoria, la inversa de cada cambio** (cargar ↔ borrar con el mismo id y orden; editar guarda cómo estaba). Cada cambio se escribe en una transacción. Importar no se deshace y vacía el historial |
| F3b-7 | Backup antes de cambiar | **Queda para F5**: la app no se usa en serio hasta tener todo |
| F3b-8 | Ids nuevos | **Como la web**: `g` + hora en base 36 + 3 letras al azar |
| F3c-1 | Detalle de un mes | **Debajo de la fila del mes**, en la misma tabla, con una flecha que muestra si está abierto. Un solo mes abierto a la vez: abrir otro cierra el anterior; "Cerrar" o un clic en la fila lo cierra |
| F3c-2 | Clic en el detalle | **Solo en una categoría**: lleva a Egresos con el filtro de ese mes y esa categoría. Los gastos más grandes no se editan desde ahí ("Sin categoría" no tiene filtro, así que no se puede tocar) |
| F3c-3 | "Este mes" | **Arriba de todo en la pestaña Mejoras**, como en la web |
| F3c-4 | Teclado en la tabla de meses | **Solo mouse** por ahora. Queda la opción de sumar ↑/↓ y Enter para abrir un mes |
| F3c-5 | Cuándo se calculan Mejoras y "Este mes" | **Cada vez que se repinta Gastos**, junto con el resumen (son cuentas chicas, sin caché) |
| F4-1 | Entregas | **Tres, como Gastos**: F4a precios, caché y cálculos probados contra la web, sin pantallas · F4b pantallas para ver (pestañas y gráficos) · F4c cargar y borrar operaciones, splits, metas, objetivos, mínimos y el plan |
| F4-2 | HTTPS | **`native-tls`**: el cifrado de Windows (SChannel) y sus certificados, que se actualizan con Windows Update. El exe casi no crece |
| F4-3 | Estado de los precios | **Una línea arriba de Inversiones** ("Precios de hace 3 min · Actualizar (F5)", "Actualizando…", "No respondió data912: se usan los de ayer"). Sin ventanas emergentes. El valor de hoy se puede escribir en su recuadro, como en la web |
| F4-4 | Cargar operaciones | **Ventana emergente como en Gastos** (Ctrl+N o "+ Nueva operación"), con precio y CCL que se completan según la fecha, "Para cargar" y "Cargar" |
| F4-5 | Editar operaciones | **Lápiz al lado de borrar**, como en Gastos (la web solo dejaba borrar) |
| F4-6 | Gráficos | **Como la web**: línea vertical y cartel con fecha y valores al pasar el mouse. Como mucho un punto por píxel. Elegir el período (6M, 1A, Todo) queda para el backlog |
| F4-7 | Splits | **Como la web**: botón "Splits" en CEDEARs que abre una ventana para cargarlos, y aviso para confirmar o descartar los saltos de precio que parecen un split |
| F4-8 | Pestañas | **Total · CEDEARs · Bitcoin · Aportes · Plan**. "¿Qué compro este mes?" pasa a su propia pestaña, Plan (en la web estaba dentro de Aportes). Inversiones abre en Total |
| F4b-1 | Qué entra en F4b | **Solo ver**: Total, CEDEARs, Bitcoin y Aportes. La pestaña Plan y todo lo que edita (operaciones, Splits, metas) van en F4c |
| F4b-2 | Valores de hoy a mano | **Fuera de Ctrl+Z**: se borran dejando el recuadro vacío y vencen solos (P13) |
| F4b-3 | "Medir en" | **Se guarda en la configuración**, como `cryptoRef` en el `cartera.json` de la web |
| F4b-4 | Cuándo se piden precios | **Al abrir (solo lo vencido), con F5 o el botón (todo) y después de importar un `cartera.json`**. Sin pedidos automáticos cada tantos minutos |
| F4c-1 | Entregas de F4c | **Una sola**: operaciones, splits, metas y la pestaña Plan juntas |
| F4c-2 | Ctrl+Z | **Un historial por sección**: en Inversiones deshace solo cambios de Inversiones (operaciones, splits, metas, objetivos y mínimos), sin límite mientras la app está abierta |
| F4c-3 | Precio y CCL según la fecha | **Como la web**: primero lo guardado; si falta, se pide en un hilo ("Buscando precio y CCL…") y se muestra la fuente. Siempre se puede corregir a mano (por ejemplo, contra la app del broker): lo escrito no se pisa y la línea muestra lo que decía la API. Cambiar la fecha vuelve a buscar solo lo que no escribiste: lo escrito a mano se queda y la línea muestra lo que dice la API para la fecha nueva. Cambiar el ticker vuelve a buscar el precio (el CCL escrito a mano se queda). Un campo que dejaste vacío vuelve a completarse solo |
| F4c-4 | Ventana de carga | **Una sola, "Nueva operación"**, con selector CEDEAR / Bitcoin (abre en Bitcoin desde esa pestaña). "Para cargar" junta operaciones de los dos tipos |
| F4c-5 | Ticker | **Sugiere los que ya tenés**; si no figura en los precios en vivo de data912 avisa, pero deja cargarlo |
| F4c-6 | Meta mensual | **Como la web**: mes y dólares en la tarjeta "Meta mensual" de Aportes; tacho con confirmación en la fila |
| F4c-7 | Objetivos y mínimos | **Como la web**: se editan en la tabla de Plan con "Sin guardar" y la suma en rojo si no da 100; el plan se recalcula al instante y "Guardar" los graba (un solo paso de Ctrl+Z). El monto en pesos no se guarda y se propone con la meta del mes |
| F5-1 | Qué cuenta como cambio | **Cargar, editar, borrar, deshacer y rehacer**. Importar y restaurar hacen su propio backup previo; las preferencias no cuentan |
| F5-2 | Si el backup diario falla | **El cambio se guarda igual y la app avisa** que no pudo hacer el backup. Con el próximo cambio se intenta de nuevo. Antes de importar o restaurar, en cambio, si falla no se sigue |
| F5-3 | Qué se restaura | **Todos los datos** (Gastos e Inversiones). Las preferencias de la PC (ocultar montos, cómo se dibuja) no cambian. Con confirmación y backup previo; vacía el historial de Ctrl+Z |
| F5-4 | Desde dónde | **La lista de backups** (fecha, tipo, tamaño y registros) **o "Elegir otro archivo…"**. También se ofrece si la base está dañada y no abre; la dañada no se borra, queda como `gestion-danada-….db` |
| F5-5 | Exportar JSON | **Los dos archivos de la web**, eligiendo qué: **Todo** (los dos), **Gastos** (`gastos.json`) o **Inversiones** (`cartera.json`) |
| F5-6 | Exportar CSV | `;` entre columnas y coma decimal. Un CSV no admite varias hojas: son `movimientos.csv` (con lo de Inversiones, columna "Origen"), `cedears.csv` y `bitcoin.csv`. **Un Excel (.xlsx) con varias hojas queda en el backlog** |
| F5-7 | Dónde va | **Pantalla Configuración**, con su botón abajo en la barra lateral; exportar y restaurar están ahí. Al exportar **se elige dónde** con la ventana de Windows |
| F5-8 | Qué incluye Configuración | Cómo se dibuja la ventana, la fecha `autoFrom` (que ahora queda guardada la primera vez que se abre la app, como en la web), respaldos y exportar, y la carpeta de datos |
| F5-9 | Una sola ventana, `logs\` y editar categorías | **Al backlog**, no se hacen por ahora |
| F5-10 | Entregas de F5 | **Una sola** |
| F6-1 | Dónde se publica | **En este mismo repo, que pasa a ser público** (lo hace el usuario). La app busca las versiones en sus releases de GitHub, sin claves |
| F6-2 | Cómo se publica | **Con un tag `v…`**: GitHub Actions corre los tests, arma el instalador y deja un release **en borrador**, que el usuario publica con un clic. *Cambiado en F7-6: se publica solo* |
| F6-3 | Desinstalar | **Desde Windows se conservan siempre los datos.** En Configuración, "Desinstalar…" deja elegir entre conservarlos o borrar todo (también los backups), con una segunda confirmación para borrar |
| F6-4 | Ícono | **Sin ícono por ahora**; lo arma el usuario y se suma después |
| F6-5 | Primera versión | **0.1.0**, "beta". La 1.0.0, cuando la app se saque de verdad |
| F6-6 | Una sola ventana | **Entra en F6.** Abrir la app de nuevo trae al frente la que está. La instalada y la de desarrollo son independientes |
| F6-7 | Visual C++ | **Lo baja el instalador** si a la PC le falta; no va adentro del exe |
| F6-8 | Versión de Rust | **Fija en `rust-toolchain.toml`** (1.101.0), la misma en la PC y en GitHub. Antes GitHub usaba siempre la última, y los avisos nuevos de clippy de la 1.101 rompieron el CI. Se sube a propósito, corrigiendo los avisos en ese momento |
| M-1 | Meses de Aportes y Plan | **Los mismos que Gastos** (de cobro a cobro, contando el día del cobro), **en todo el historial**. En Configuración, "Cómo se cuentan los meses" deja elegir **mes calendario**, para toda la app a la vez |
| M-2 | Un mes que no abrió ningún cobro | **No aparece en Aportes**, igual que en Gastos: no baja el promedio ni cuenta como meta sin cumplir |
| M-3 | "Este mes" con mes calendario | **Del 1 al 1 del mes siguiente**, y los textos hablan de fin de mes y no del sueldo |
| M-4 | Instalación nueva | **De cobro a cobro** (sin sueldos cargados son los meses del calendario). A futuro, una guía inicial que explique todo (backlog) |
| M-5 | Al restaurar un backup | **La opción no cambia**: es una preferencia de la PC, como ocultar montos |
| U-1 | Textos de la app | **Neutros: sin coloquialismos ni voseo**, en forma impersonal (ni "vos", ni "tú", ni "usted"): infinitivo para lo que hay que hacer ("Cargar una meta") y sustantivos para los datos ("Gastado", "Disponible"). "Importe" y no "monto", "dinero" y no "plata" |
| U-2 | "Backup" o "respaldo" | **"Copia de seguridad"** en toda la app. Los archivos y la carpeta `backups` no cambian de nombre |
| U-3 | Ocultar importes | **Ojo y texto** en el botón de arriba: ojo abierto si los importes se ven, tachado si están ocultos |
| L-1 | Pendientes | **Desplegables**, arriba de la lista de Egresos. Cerrados ocupan un renglón con la cantidad y el total. **Se recuerda cómo quedaron** (`config.pendientesAbiertos`, preferencia de la PC); la primera vez, cerrados |
| L-2 | Balances en Ingresos y Egresos | **Las cuatro tarjetas de Resumen, arriba de la lista.** Se desplazan con el resto |
| L-3 | Desplazamiento de las listas | **Se desplaza la pestaña entera** hasta que el encabezado llega arriba y queda fijo: título, "+ Nuevo…", filtros, búsqueda y títulos de las columnas |
| L-4 | Total de la lista | **Al final de todo**, después del último movimiento |
| F7-1 | Lista de atajos (`F1`) | **Ventana emergente** dentro de la app, agrupada por tema. Se cierra con Esc |
| F7-2 | Menú Ayuda | "Atajos de teclado", "Buscar actualizaciones" y "Acerca de". Las dos últimas llevan a **Configuración → Acerca de**, sin una ventana aparte |
| F7-3 | `←`/`→` sobre las pestañas | **No se hacen**: ya está `Ctrl+Tab` |
| F7-4 | `web-legacy/` | **Queda congelada**, con un aviso en su README. Los golden se siguen regenerando con su código |
| F7-5 | Importar los JSON | **Se queda**, sin "de la web" en el nombre: también sirve para lo que exporta la app |
| F7-6 | Publicar y ramas | **El tag publica el release solo**, sin borrador (cambia F6-2). La 0.4.0 sale desde `desktop`; cuando esté estable, se une a `main` y se arma el CI de los tags siguientes al unir a `main` |
| F7-7 | Versión de F7 | **0.4.0** |
| F7-8 | Datos en la web | **Ya no se usa**: no queda nada para pasar |

## 2. Arquitectura

```mermaid
flowchart TB
    subgraph EXE["GestionDinero.exe · un solo proceso"]
        direction TB
        subgraph APP["app/ · interfaz (Slint)"]
            UI["Pantallas .slint<br/>Gastos · Inversiones · Configuración"]
            GLUE["Rust de la app<br/>callbacks, atajos y modelos de las tablas"]
            UI <--> GLUE
        end
        subgraph CORE["core/ · lógica (Rust puro, sin UI, con tests)"]
            direction LR
            DOM["dominio<br/>movimientos · operaciones · categorías"]
            CALC["cálculos<br/>balances · meses de sueldo a sueldo<br/>Mejoras · TIR · plan de compra"]
            REPO["repositorio<br/>SQLite + migraciones"]
            MKT["mercado<br/>APIs de precios + caché"]
            BK["respaldo<br/>backups · export · import"]
        end
        UPD["actualizador<br/>(Velopack)"]
        WK["hilos de fondo<br/>(red)"]
        GLUE --> DOM
        GLUE --> CALC
        GLUE --> REPO
        GLUE --> BK
        GLUE --> WK
        WK --> MKT
        WK --> UPD
    end

    REPO --> DB[("gestion.db")]
    MKT --> CDB[("cache.db")]
    BK --> BKF[("backups/")]
    MKT --> EXT["data912 · ArgentinaDatos · DolarApi<br/>Binance · CoinGecko"]
    UPD --> REL["Releases de GitHub<br/>(F6-1)"]
```

- **`core/` no sabe que existe una ventana:** se testea sola y mañana la puede reusar una app de celular o un bot.
- **La ventana nunca se congela:** la red va en hilos de fondo (`std::thread` + `ureq`), que le avisan a la
  ventana con `slint::invoke_from_event_loop`.
- HTTPS con `native-tls`, el cifrado de Windows (F4-2). Cada consulta tiene un límite de 10 segundos; si una fuente falla se prueba la siguiente,
  como hoy (por ejemplo: Binance → espejo de Binance → CoinGecko).

## 3. Dónde queda cada cosa en Windows

```mermaid
flowchart LR
    subgraph PROG["%LOCALAPPDATA%\GestionDinero\  (el programa · lo maneja el instalador)"]
        P1["current\GestionDinero.exe"]
        P2["Update.exe  (Velopack)"]
        P3["packages\  (descargas de actualizaciones)"]
    end
    subgraph DATA["%APPDATA%\GestionDinero\  (tus datos · el instalador no los toca)"]
        D1[("gestion.db  · tus datos")]
        D4[("cache.db  · precios bajados, sin backup")]
        D2["backups\  diarios, mensuales y previos"]
    end
    subgraph WIN["Windows"]
        W1["Menú Inicio y escritorio: acceso directo"]
        W2["Configuración → Aplicaciones instaladas<br/>(desinstalar)"]
    end
    PROG -. usa .-> DATA
    WIN -. abre .-> PROG
```

## 4. Ciclo de vida: instalar, abrir, actualizar, desinstalar

### Instalación

```mermaid
flowchart TD
    A([Doble clic en GestionDinero-win-Setup.exe]) --> S["SmartScreen: 'Windows protegió su PC'<br/>→ Más información → Ejecutar de todas formas<br/>(el exe no está firmado)"]
    S --> B["Se instala en %LOCALAPPDATA%<br/>sin pedir administrador<br/>(si falta Visual C++, lo baja; ahí Windows sí pide permiso)"]
    B --> C[Acceso en el menú Inicio y en el escritorio]
    C --> D([Primera apertura → ver Arranque])
```

### Arranque

```mermaid
flowchart TD
    A([Abrir la app]) --> V["Velopack: si se está instalando,<br/>actualizando o desinstalando, atiende eso y sale"]
    V --> B{¿Ya hay otra<br/>ventana abierta?}
    B -- sí --> B1[Traerla al frente y salir]
    B -- no --> C{¿Existe gestion.db?}
    C -- no --> D[Crear la base vacía con el esquema actual]
    D --> E{"¿Importar los datos<br/>de la versión web?"}
    E -- sí --> E1["Elegir cartera.json / gastos.json<br/>→ validar → importar → mostrar resumen"]
    E -- no --> H
    E1 --> H
    C -- sí --> F{"¿De qué versión<br/>es la base?"}
    F -- "más nueva que esta app" --> F0["Avisar: 'Estos datos son de una versión más nueva'<br/>y no abrirla (así no se rompe)"]
    F -- anterior --> F1[Backup previo → aplicar las migraciones pendientes]
    F -- igual --> H
    F1 --> H[Mostrar la ventana con los datos<br/>y los últimos precios guardados]
    H --> P["Hilo de fondo: actualizar los precios vencidos<br/>(en vivo 10 min · BTC 1 min · históricos 12 h)"]
    P --> I{"¿Ya se buscaron<br/>actualizaciones hoy?"}
    I -- no --> I1[Hilo de fondo: buscar una versión nueva]
    I -- sí --> J([Listo])
    I1 --> J
```

Al abrir se muestran enseguida los últimos precios guardados y en segundo plano se piden los que vencieron, como hoy.
Con F5 o con "Actualizar precios" se piden todos, sin mirar la caché.

### Actualización

```mermaid
sequenceDiagram
    participant U as Usuario
    participant App
    participant H as Hilo de fondo
    participant S as Releases de GitHub
    participant VP as Velopack
    App->>H: buscar actualización (una vez por día, o desde Configuración)
    H->>S: ¿hay versión nueva?
    alt hay versión nueva y no fue salteada
        S-->>H: 1.3.0 + notas del CHANGELOG
        H-->>App: aviso con las notas
        App->>U: ¿Actualizar a la 1.3.0?
        alt Actualizar
            App->>H: bajar solo lo que cambió (delta)
            H-->>App: lista
            App->>U: ¿Reiniciar ahora o al cerrar?
            U-->>App: elige
            App->>VP: aplicar en ese momento
            VP->>App: abre la versión nueva
            App->>App: backup previo → migraciones (ver Arranque)
        else Ahora no
            App->>App: se vuelve a avisar mañana
        else Saltear esta versión
            App->>App: no se avisa más de la 1.3.0, sí de la siguiente
        end
    else está al día
        S-->>H: sin novedades
    end
```

### Desinstalación

```mermaid
flowchart TD
    W(["Desde Windows<br/>(Aplicaciones instaladas)"]) --> K
    A(["Desde la app<br/>(Configuración → Desinstalar…)"]) --> C{"¿Borrar también<br/>los datos y los backups?"}
    C -- no --> K[Se borra solo el programa]
    C -- sí --> S{"Segunda confirmación"}
    S -- cancelar --> A
    S -- borrar todo --> X["Se borran el programa y los archivos<br/>de la app en %APPDATA%\GestionDinero"]
    K --> N["Si después se reinstala,<br/>la app encuentra los datos y los usa"]
```

> Velopack no deja mostrar ventanas mientras desinstala, por eso la pregunta va en la app. Al borrar todo solo se
> borran los archivos de la app: si en la carpeta hay otra cosa (por ejemplo, algo exportado ahí), queda.

### Publicar una versión

1. Subir `version` en `Cargo.toml` y, en el CHANGELOG, pasar "Sin publicar" a `## [1.2.3] - AAAA-MM-DD`.
   Esas notas son las que muestra el aviso.
2. Commit y push, y después el tag: `git tag v1.2.3` y `git push origin v1.2.3`.
3. El workflow Release corre los tests, arma el instalador y **publica solo** (F7-6): apenas termina, la app instalada
   ya ofrece la versión. Si algo falla antes, no se publica nada.

Para probar el instalador sin publicar nada, `tools/empaquetar.ps1 -Prueba <carpeta>`: instala una app aparte, con
otro nombre y otros datos, que busca las versiones nuevas en esa carpeta.

## 5. Respaldos

```mermaid
flowchart TD
    A([Vas a guardar un cambio]) --> B{"¿Es el primer cambio<br/>del día?"}
    B -- no --> G[Guardar el cambio]
    B -- sí --> C["Backup: copia de cómo estaba la base<br/>antes de este cambio<br/>backups/diario-AAAA-MM-DD.db"]
    C --> D["Limpieza:<br/>• quedan los últimos 7 diarios<br/>• de los más viejos, queda el último de cada mes, durante 12 meses"]
    D --> G
    P([Actualizar · importar · restaurar]) --> P1["Backup previo<br/>backups/previo-AAAA-MM-DD-hhmm-motivo.db<br/>(quedan los últimos 5)"]
```

- Un día **sin cambios no genera backup**. Los "7 diarios" son los últimos 7 días en que tocaste algo.
- Así, un error que descubrís hasta 7 días de uso después se puede deshacer restaurando.
- La copia se hace con la API de backup de SQLite, que es segura aunque la base esté en uso.
- La caché de precios (`cache.db`) no entra en los backups: se vuelve a bajar.
- **"Hacer backup ahora"** (en Configuración) guarda `manual-AAAA-MM-DD-hhmmss.db`. Esos no se borran solos.
- Exportar: **JSON** con el mismo formato que la web (para no quedar atado a la app) y **CSV** para Excel (F5-5 y F5-6).
- Restaurar: desde Configuración o Archivo → "Restaurar un backup…". Antes de tocar los datos, el archivo se copia, se
  revisa y se lleva al esquema actual: si no sirve, no cambia nada.
- Al abrir la app se revisa que la base no esté dañada (`quick_check`); así tampoco se copia una dañada a los backups.

## 6. Flujos dentro de la app

### Cargar un gasto

```mermaid
sequenceDiagram
    participant U as Usuario
    participant UI as Pantalla (Slint)
    participant A as app/
    participant C as core/
    participant DB as gestion.db
    U->>UI: Ctrl+E, "super" → elige "Compra supermercado", "7.500 + 11.200", Enter, Cargar
    UI->>A: callback terminar()
    A->>C: interpretar la cuenta → 1870000 centavos
    A->>C: validar (fecha, tipo, monto > 0, categoría)
    C->>C: ¿primer cambio del día? → backup (§5)
    C->>DB: INSERT en una transacción
    DB-->>C: ok
    C->>C: recalcular balances y meses
    C-->>A: resultados
    A-->>UI: actualizar tablas y totales
```

### Actualizar precios (al abrir, con F5 o con el botón)

```mermaid
sequenceDiagram
    participant U as Usuario
    participant UI as Pantalla
    participant H as Hilos de fondo
    participant API as APIs de precios
    participant DB as cache.db
    U->>UI: abre la app (solo lo vencido) · F5 / "Actualizar precios" (todo)
    UI->>H: actualizar
    UI->>UI: "Actualizando…" (la ventana sigue respondiendo)
    par por cada fuente
        H->>API: CEDEARs en vivo, CCL, BTC, dólar cripto, históricos
        API-->>H: datos o error (10 s como máximo, después la fuente de respaldo)
    end
    H->>DB: guardar lo traído
    H->>DB: borrar los valores a mano que la API ya reemplazó
    H-->>UI: listo + lo que falló
    UI->>UI: recalcular y redibujar Inversiones
```

**Valores a mano:** si una API no responde, se puede escribir el valor de hoy (precio de un CEDEAR, CCL, BTC,
dólar cripto), que se muestra con la marca "a mano". **Vence solo** apenas la API trae un valor más nuevo.
Lo vence solo un valor **de hoy** (precios en vivo, CCL de hoy, BTC de hoy, dólar cripto de hoy) llegado
**después** de cargarlo; una serie histórica no lo vence, porque su último dato puede ser de ayer.

**Conexión:** `ureq` con el cifrado de Windows (SChannel) y los certificados de Windows, los mismos que usa el
navegador. Cada pedido espera 10 s como máximo; los de cada fuente van en paralelo.

## 7. Atajos de teclado (todos en la v1)

| Atajo | Qué hace |
|---|---|
| `Ctrl+1` / `Ctrl+2` | Ir a Inversiones / Gastos (el orden del menú lateral) |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Pestaña siguiente / anterior |
| `Ctrl+I` | Nuevo ingreso: abre la ventana de carga sin cambiar de pantalla |
| `Ctrl+E` | Nuevo egreso: abre la ventana de carga sin cambiar de pantalla |
| `Ctrl+N` | Nueva operación de CEDEAR o de BTC, según la pestaña |
| `Enter` / `Esc` | En la carga: pasar a "Para cargar" (al editar, guardar) / cancelar o cerrar la ventana emergente |
| `Ctrl+Enter` | En la carga: "Cargar" todo lo de "Para cargar" |
| `↑` / `↓` / `Enter` en una lista | Mover la fila elegida / editarla |
| `Supr` | Borrar el movimiento seleccionado, con confirmación |
| `Ctrl+Z` | Deshacer, sin límite de pasos dentro de la sesión (`Ctrl+Y` rehace) |
| `Ctrl+F` | Buscar en la lista por descripción |
| `Ctrl+H` | Ocultar o mostrar los montos |
| `F5` | Actualizar precios |
| `+` / `−` / `H` en un campo de fecha | Un día más / un día menos / hoy |
| `F1` | Lista de atajos |

## 8. Modelo de datos (SQLite)

`gestion.db` (tus datos, con backup):

```mermaid
erDiagram
    movimiento {
        text id PK
        text kind "ingreso | egreso"
        text date "AAAA-MM-DD"
        text type "sueldo, ganancia, otros, rescate, impuesto, gasto, inversion"
        text descr
        int  monto_cent "pesos en centavos"
        text calc "cuenta original: 7.500 + 11.200"
        text cat FK "solo egresos de tipo gasto"
        int  orden "orden de carga: desempata el mismo día"
    }
    categoria {
        text k PK
        text label
        int  orden
        int  activa
    }
    cedear_op {
        text id PK
        text date
        text type "buy | sell"
        text ticker
        real qty
        int  precio_ars_cent
        real ccl
        int  orden
    }
    split {
        text id PK
        text ticker
        text date
        real factor
    }
    split_descartado {
        text ticker PK
        text date PK
    }
    cripto_op {
        text id PK
        text date
        text type "buy | sell"
        text asset "BTC"
        real qty
        int  ars_cent
        real cripto
        real ccl "puede ser NULL"
        int  orden
    }
    meta_aporte {
        text desde PK "AAAA-MM"
        real usd
    }
    objetivo {
        text ticker PK
        real pct
    }
    compra_minima {
        text ticker PK
        real cantidad
    }
    config {
        text clave PK "autoFrom, cryptoRef, btcVia, ocultar montos, tema, ventana, versión salteada..."
        text valor
    }
    categoria ||--o{ movimiento : clasifica
```

`cache.db` (se puede borrar sin perder nada):

```mermaid
erDiagram
    cache_mercado {
        text clave PK "live, ccl, hist:SPY, btc..."
        int  fetched_at
        text json
    }
    precio_manual {
        text clave PK "px:SPY, ccl, btc, cripto"
        real valor
        int  cargado_at
    }
```

- **Montos en pesos como centavos enteros** (`*_cent`). Las cotizaciones (CCL, dólar cripto) y las cantidades quedan como decimales.
- **Las categorías pasan a una tabla**, así se pueden agregar, renombrar o desactivar desde la app.
  Los tipos (Sueldo, Gasto, Impuesto…) siguen en el código porque cambian reglas de cálculo.
- Las migraciones van numeradas (`001_inicial.sql`, …), están dentro del exe y se aplican solas.
  La versión del esquema se guarda en `PRAGMA user_version`. Una app más vieja que la base se niega a abrirla.

**Durante el desarrollo** la app compilada en modo desarrollo usa `%APPDATA%\GestionDinero-dev\`, así las pruebas no tocan los datos reales.

**Importación (F1):** cada archivo (`gastos.json`, `cartera.json`) se importa por separado y reemplaza solo los datos de su módulo,
con backup previo si había datos. Las filas que no pasan la validación de la web no se importan y se listan en un popup;
si no hay ninguna, el popup dice "Importación exitosa".

**Deshacer:** cada cambio guarda cómo era el dato antes, en memoria y **sin límite** durante la sesión.
Al cerrar la app el historial se vacía; para volver más atrás están los backups (§5).

**Perfil de release:** `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.
El registro de errores graves en `logs\` quedó en el backlog (F5-9).

## 9. Estructura del repo

```
Gestion-dinero/
├── Cargo.toml                 workspace + perfil de release
├── rust-toolchain.toml        versión de Rust del proyecto (F6-8)
├── core/                      lógica, Rust puro (el lugar para aprender Rust, con tests)
│   ├── src/
│   │   ├── lib.rs
│   │   ├── dinero.rs          tipo Pesos (centavos), formato es-AR, parser de cuentas
│   │   ├── fechas.rs
│   │   ├── gastos/            tipos, categorías, balances, meses, detalle, mejoras, este_mes
│   │   ├── inversiones/       cartera, cálculo (posiciones, TIR), historia (gráficos), cedears, bitcoin,
│   │   │                      total, aportes, plan, splits; precios (caché y valores a mano), red, cache_db
│   │   ├── db/                conexión, migraciones, repositorios
│   │   ├── importar.rs        cartera.json / gastos.json → SQLite
│   │   ├── exportar.rs        SQLite → gastos.json / cartera.json y CSV
│   │   └── respaldo.rs        backups, retención, restaurar
│   ├── migrations/001_inicial.sql
│   └── tests/
│       ├── muestra/           datos sintéticos que cubren todos los casos (en git)
│       ├── golden/            resultados de la versión JS sobre esa muestra (en git)
│       ├── muestra_inv/       escenarios de Inversiones: cartera + precios fijos + valores a mano + planes
│       ├── golden_inv/        resultados de la versión JS sobre esos escenarios
│       └── local/             test opcional con tus datos reales (fuera de git)
├── app/
│   ├── build.rs               compila los .slint
│   ├── ui/
│   │   ├── main.slint         ventana, menú lateral, encabezado
│   │   ├── tema.slint         colores claro/oscuro, tipografía
│   │   ├── componentes/       botón, campo de monto, campo de fecha, tabla, tarjeta, gráfico
│   │   ├── gastos/            resumen, ingresos, egresos, detalle, mejoras
│   │   └── inversiones/       total, cedears, bitcoin, splits, aportes, plan
│   └── src/
│       ├── main.rs            arranque
│       ├── instancia.rs       una sola ventana a la vez
│       ├── ventana.rs         traerla al frente y que entre en la pantalla al abrir
│       ├── actualizar.rs      actualizaciones y desinstalar (Velopack)
│       ├── atajos.rs
│       └── pantallas/         conecta cada pantalla .slint con core
├── tools/golden/              muestra.mjs arma la muestra; golden.mjs corre la versión JS y genera golden/
│                              (muestra_inv.mjs y golden_inv.mjs, lo mismo para Inversiones)
├── tools/empaquetar.ps1       arma el instalador (lo usa release.yml)
├── web-legacy/                la app web actual, sin cambios hasta que se reemplace
├── docs/                      este plan + HU del proyecto Maven
├── .github/workflows/
│   ├── ci.yml                 en cada push: cargo fmt, clippy y test
│   └── release.yml            con un tag v1.2.3: tests + instalador, y publica el release
├── CHANGELOG.md
└── README.md
```

### De dónde sale cada parte

| Hoy (JS) | Va a | Notas |
|---|---|---|
| `lib/calc.js`, `model/*.js` | `core/gastos`, `core/inversiones` | Port 1:1, con tests golden |
| `lib/format.js` | `core/dinero.rs`, `core/fechas.rs` | Formato `$ 1.234,56` y fechas es-AR |
| `data/market.js`, `quotes.js`, `history.js` | `core/inversiones` (`precios`, `red`, `historia`) | Las mismas fuentes y respaldos |
| `data/state.js`, `data/gastos.js` | `core/db` + migración inicial | Las validaciones `clean…` pasan a la importación |
| `data/folder.js`, `data/file.js`, `lib/storage.js` | Se borran | Los reemplaza SQLite |
| `views/*.js` + `index.html` | `app/ui/**/*.slint` + `app/src/pantallas` | Mismo look |
| `lib/chart.js` | `app/ui/componentes/grafico.slint` | Líneas y barras con `Path` |
| `css/*.css` | `app/ui/tema.slint` | Colores claro/oscuro |

### Muestra sintética para los tests

Datos inventados, chicos y legibles, armados para pasar por **todos** los casos:

- **Gastos:** movimientos antes del primer sueldo (meses de calendario); sueldos que abren meses, incluido uno cobrado
  a principio del mes siguiente; todos los tipos de ingreso y egreso; los dos balances (líquido y reservado);
  todas las categorías; montos cargados como cuenta; pendientes con fecha futura; comparación con el año anterior;
  operaciones de Inversiones antes y después de `autoFrom`.
- **Mejoras y Este mes:** una categoría que sube, una que mejora, gastos chicos que suman, un mes en rojo,
  un gasto que llega de golpe, pagos de tarjeta, el mes en curso a mitad de camino.
Cómo se regenera (hace falta Node): `node tools/golden/muestra.mjs && node tools/golden/golden.mjs`. Con tus
datos: `node tools/golden/golden.mjs --local` (usa `core/tests/local/`, fuera de git) y después `cargo test`.

#### Diferencias con la web

Los cálculos dan igual que la web salvo estos cambios acordados. `golden.mjs` los aplica al código JS antes de
correrlo (lista `CAMBIOS`), así los tests comparan contra lo que tiene que hacer la app nueva.

| Cambio | Decisión |
|---|---|
| "Este mes" compara con los últimos 6 meses cerrados **incluidos los que no tuvieron gastos** (la web los salteaba). Así cuenta igual que el detalle de un mes y que Mejoras | F2-1 |
| Los textos son más neutros (los golden comparan los mensajes con una tabla de equivalencias, `TEXTOS` en `core/tests/golden_inversiones.rs`) | U-1 |
| Aportes y Plan usan los meses de cobro a cobro (la web, siempre los del calendario). Con "Mes calendario" dan igual que la web, y así se comparan en los golden | M-1 |
| Las descripciones sugeridas **no se repiten** aunque cambien en tildes o espacios ("Compra carnicería" y "Compra  carniceria" son una sola, la más reciente). La web solo juntaba las que cambiaban en mayúsculas | F3b-5 |

- **Inversiones:** compras y ventas de CEDEARs, un split, una sugerencia de split descartada, BTC medido con
  dólar cripto y con CCL, IBIT, GLD, metas de aportes que cambian, objetivos y compras mínimas para el plan, TIR.
- **Precios:** una caché fija guardada en el repo, así los tests no dependen de internet.

Cómo se regenera: `node tools/golden/muestra_inv.mjs && node tools/golden/golden_inv.mjs`. Con tus datos:
`cargo run -p gestion-core --example foto_mercado` baja los precios de hoy a `core/tests/local/mercado.json`
(con el mismo código de red que la app), después `node tools/golden/golden_inv.mjs --local` y `cargo test`.

## 10. Fases de desarrollo

```mermaid
flowchart LR
    F0["F0 · Preparación<br/>Rust, workspace, CI,<br/>repo reorganizado"] --> F1
    F1["F1 · Datos<br/>esquema SQLite,<br/>migraciones, importación"] --> F2
    F2["F2 · Cálculos de Gastos<br/>muestra + golden + port"] --> F3
    F3["F3 · Pantallas de Gastos<br/>★ primera versión usable"] --> F4
    F4["F4 · Inversiones<br/>mercado, cálculos,<br/>pantallas, gráficos"] --> F5
    F5["F5 · Respaldos<br/>backups, export,<br/>restaurar, configuración"] --> F6
    F6["F6 · Instalador<br/>Velopack, actualizaciones,<br/>desinstalar"] --> F7
    F7["F7 · Pulido<br/>atajos restantes, Acerca de,<br/>se jubila la web"]
```

| Fase | Resultado que se puede probar |
|---|---|
| F0 ✅ | `cargo run -p gestion-dinero` abre una ventana Slint vacía; CI en verde en GitHub; HU en `docs/`; Maven archivado (lo hace el usuario) |
| F1 ✅ | Se crea `gestion.db` y se importan tus JSON (cada módulo por separado, con backup previo y popup de resultado); conteos y balances coinciden con un cálculo independiente y con la web |
| F2 ✅ | Balances, listas y pendientes, meses de sueldo a sueldo, detalle, gráfico, Mejoras y "Este mes" dan igual que en JS (con los cambios acordados) sobre la muestra y sobre tus datos |
| F3 ✅ | **Ya podés usar Gastos en la app nueva:** cargar, editar, borrar, deshacer, buscar, pendientes, resumen, detalle, Mejoras. F3a ✅ (ventana, Resumen, listas con filtros y búsqueda, pendientes) · F3b ✅ (cargar, editar, borrar, deshacer) · F3c ✅ (detalle del mes, Mejoras, "Este mes"; con la ventana angosta las tablas se corren de costado y el detalle va en una columna, como la web) |
| F4 ✅ | Inversiones completo: precios con F5, valores a mano que vencen solos, CEDEARs, BTC, splits, total, aportes, plan. F4a ✅ (precios, `cache.db` y todos los cálculos y gráficos, iguales a la web sobre la muestra y sobre tus datos; sin pantallas) · F4b ✅ (pestañas Total, CEDEARs, Bitcoin y Aportes con sus gráficos y tablas, línea de estado de los precios, valores de hoy escritos a mano) · F4c ✅, en una entrega (cargar, editar y borrar operaciones con Ctrl+Z, splits, metas, objetivos, mínimos y la pestaña Plan) |
| F5 ✅ | Backups solo los días con cambios y con retención; restaurar (también una base dañada); exportar JSON (verificado: tus datos exportados son iguales a los importados) y CSV; pantalla Configuración |
| F6 ✅ | `Setup.exe` que instala, avisa y aplica actualizaciones (probadas desde una carpeta local); desinstalar desde la app preguntando por los datos; una sola ventana; tag → release en borrador |
| F7 ✅ | Todos los atajos, con su lista en `F1`; menú Ayuda; se deja de usar la web; el tag publica la versión solo. Unir `desktop` a `main` espera a la 0.4.0 estable (F7-6) |

Gastos va primero porque es lo que más usás, tiene la mayor parte de los datos y no depende de la red.

**Ramas y carpetas durante el desarrollo:** la app nueva se hace en la rama `desktop`, abierta con
`git worktree` en la carpeta `Gestion-dinero-desktop/`. La carpeta `cartera/` sigue en `main`, con la
versión web intacta (misma ruta, misma carpeta de datos). `desktop` se une a `main` cuando la 0.4.0 esté estable (F7-6).

**Crates previstos:** `slint`, `rusqlite` (con la opción `bundled`), `ureq`, `serde` + `serde_json`, `chrono`,
`dirs`, `velopack`, `thiserror`/`anyhow`, `log`.

### Mediciones de F0 (versión final, PC de desarrollo)

| | Placa de video (femtovg) | **Software (elegido)** |
|---|---|---|
| RAM (working set) | 81–108 MB | **19 MB** |
| Ventana visible | ~315 ms | ~350 ms |
| Tamaño del exe | 7,7 MB | 7,7 MB |

**F4a:** la red (`ureq` + `native-tls`) suma 0,43 MB al exe de release (12,16 → 12,59 MB, medido llamándola
desde `main`). Bajar todos los precios de una cartera real tarda menos de medio segundo.

## 11. Backlog (después de la v1)

- **App de celular**, sincronizada con la de escritorio. Idea: usar como punto de encuentro una copia en el Drive personal.
- Copiar los backups a OneDrive o Google Drive.
- Auto-clasificación por reglas de palabra clave (del proyecto Maven), además de la sugerencia actual por descripción repetida.
- Saldo inicial y conciliación: saldo teórico vs. saldo real (HU5).
- Alertas de cierre y vencimiento de tarjetas (de "Idea suelta").
- Bot de Telegram para cargar desde el celular.
- Varias cuentas o billeteras (efectivo, banco, USD).
- Rediseño visual.
- Exportar a Excel (`.xlsx`): un solo archivo con varias hojas (F5-6).
- **Registro de errores** en `logs\` y aviso ante un error grave (§8).
- **Editar las categorías** desde la app (§8). Hoy son fijas en el código; la web descarta las que no conoce.
- Ícono de la app (F6-4).
- Elegir el período de los gráficos: 6M, 1A, Todo (F4-6).
- **Guía inicial** (onboarding) para quien abre la app por primera vez: qué es cada parte y cómo se cuentan los meses (M-4).
- Firma de código: sin ella, Windows avisa "protegió su PC" al instalar.
- macOS y Linux.
