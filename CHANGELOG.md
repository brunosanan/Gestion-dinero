# Cambios

Formato: versiones `MAYOR.MENOR.PARCHE`. Se sube PARCHE con una corrección, MENOR cuando se agrega algo
y MAYOR cuando cambia mucho. Las notas de cada versión son las que muestra el aviso de actualización.

## [Sin publicar]

## [0.4.0] - 2027-01-01

### Agregado
- Menú Ayuda, con la lista de atajos de teclado (F1), "Buscar actualizaciones" y "Acerca de".

### Cambiado
- En el menú Archivo, las opciones para importar ya no dicen "de la web": también sirven para los archivos que exporta la app.

## [0.3.0] - 2026-12-29

### Agregado
- Los balances se ven también en Ingresos y Egresos, arriba de la lista.

### Cambiado
- Los pendientes se abren y se cierran con un botón. Cerrados ocupan un solo renglón, y la app recuerda cómo quedaron.
- Ingresos y Egresos se desplazan enteros: al bajar, los filtros quedan fijos arriba y la lista ocupa toda la pantalla. El total pasa al final.

### Corregido
- En una ventana angosta, el filtro de categoría de Egresos quedaba cortado.

## [0.2.0] - 2026-12-29

### Agregado
- Configuración → "Cómo se cuentan los meses": de cobro a cobro (como hasta ahora) o mes calendario. Vale para Gastos e Inversiones, y se puede cambiar en cualquier momento.
- Un ojo en el botón "Ocultar importes": abierto si se ven, tachado si están ocultos.

### Cambiado
- Aportes y la meta que propone Plan usan los mismos meses que Gastos: lo invertido desde el día del cobro ya cuenta para el mes nuevo. Antes usaban siempre el mes calendario.
- Textos más neutros en toda la app: "importe" en vez de "monto", "copia de seguridad" en vez de "backup", y sin expresiones coloquiales. En el CSV de movimientos, la columna "Monto" ahora se llama "Importe".

## [0.1.1] - 2026-12-27

### Corregido
- A veces la ventana se abría con la parte de abajo fuera de la pantalla. Ahora siempre entra, y en pantallas chicas se achica.
- "Buscar actualizaciones" decía "Tenés la última versión" aunque no encontrara ninguna publicada.
- "Buscar actualizaciones" no contestaba si la app ya estaba buscando sola o si había una versión esperando a que la cierres.

## [0.1.0] - 2026-12-26

Primera versión para instalar. Es una beta: va a cambiar seguido.

### Agregado
- Esqueleto de la app de escritorio en Rust + Slint (F0): workspace `core/` + `app/`, CI en GitHub Actions.
- `core::dinero::Pesos`: montos en centavos enteros, con formato `$ 1.234` y `$ 1.234,56`.
- La ventana se dibuja por software por defecto (unos 19 MB de RAM); la placa de video queda como opción.
- Base de datos SQLite (`gestion.db` en `%APPDATA%\GestionDinero`) con migraciones versionadas; una base de una versión más nueva no se abre.
- Importación de `gastos.json` y `cartera.json` de la versión web, cada uno por separado: valida igual que la web, pasa los pesos a centavos,
  hace backup previo si ya había datos y muestra un popup con lo que no se pudo importar (o "Importación exitosa").
- Pantalla de inicio con el resumen de lo que hay en la base (en F3a la reemplaza la ventana de Gastos y en F4b la de Inversiones).
- Cálculos de Gastos en Rust (F2): balances, listas y pendientes, meses de sueldo a sueldo, detalle de cada mes,
  gráfico por año, Mejoras y "Este mes". Se prueban contra la versión web con una muestra sintética y con tus datos.
- Pantallas de Gastos, primera parte (F3a): barra lateral, menú Archivo y Ver, pestañas; Resumen con balances,
  gráfico de gastos por mes y tabla de meses; listas de ingresos, egresos y pendientes con filtros de mes, tipo y
  categoría y búsqueda por descripción o monto (con "Aproximado ±15%"). Atajos Ctrl+1/2, Ctrl+Tab, Ctrl+F y Ctrl+H.
  Sigue el tema claro u oscuro de Windows, recuerda "Ocultar montos" y rehace las cuentas cuando cambia el día.
- Cargar, editar y borrar en Gastos (F3b): ventana de carga con "+ Nuevo ingreso/egreso", Ctrl+I o Ctrl+E,
  que junta varios movimientos en "Para cargar" y los guarda juntos con "Cargar" (Ctrl+Enter). Monto con cuentas
  ("7.500 + 11.200"), fecha dd/mm/aaaa con +/−/H y calendario, sugerencias de descripciones ya usadas que
  proponen tipo y categoría. Lápiz o doble clic para editar; tacho o Supr para borrar, con confirmación en la fila.
  Las filas se eligen con clic o ↑/↓. Ctrl+Z / Ctrl+Y deshacen y rehacen sin límite mientras la app está abierta.
- Detalle del mes, Mejoras y "Este mes" (F3c): un clic en un mes de la tabla abre debajo sus gastos por
  categoría (con el promedio de los 6 meses anteriores), cuánto gastaste por día, qué parte del sueldo te quedó y
  los gastos más grandes; un clic en una categoría lleva a Egresos filtrado por ese mes y esa categoría. La pestaña
  Mejoras muestra arriba "Este mes" (cuánto necesitás para llegar al sueldo) y abajo el análisis de los últimos
  12 meses: dónde estás gastando de más, lo que mejoraste y cada categoría mes a mes.
- Con la ventana angosta, los números de arriba pasan a dos filas, las tablas se corren de costado y el detalle
  del mes va en una sola columna.
- Cálculos de Inversiones en Rust (F4a, todavía sin pantallas): precios de CEDEARs, CCL, BTC y dólar cripto de
  las mismas fuentes que la web, pedidos en paralelo y guardados en `cache.db`; valores a mano que vencen cuando
  la API trae el de hoy; posiciones, TIR, BTC e IBIT, total y torta, variación del día, gráficos de evolución,
  aportes, "¿Qué compro?" y sugerencias de splits. Se prueban contra la versión web con escenarios sintéticos
  y con tus datos.
- Pantallas de Inversiones para ver (F4b): pestañas Total, CEDEARs, Bitcoin y Aportes (Ctrl+Tab), con los
  números de arriba, gráficos de evolución con la línea de lo aportado y cartel al pasar el mouse, torta de la
  composición, posiciones, operaciones, BTC directo y vía IBIT, "Medir en" (dólar cripto o CCL) y aportes por
  mes con la meta. Arriba, "Actualizar precios" (F5) y una línea con la edad de los precios y lo que no se
  pudo traer. El CCL, BTC, el dólar cripto y el precio de un CEDEAR sin cotización se pueden escribir a mano.
  "Ocultar montos" también tapa los de Inversiones.
- Cargar, editar y borrar en Inversiones (F4c): "+ Nueva operación" (Ctrl+N) abre una sola ventana con
  CEDEAR o Bitcoin que junta operaciones de los dos tipos en "Para cargar". Precio, CCL y dólar cripto de la
  fecha se completan solos (de lo guardado o pidiéndolos a internet) y dicen de dónde salieron; si los
  corregís a mano no se pisan y la línea muestra lo que decía la API. El ticker sugiere los tuyos y avisa si
  no figura en data912. Lápiz para editar y tacho con confirmación en las operaciones. Ventana de Splits con
  las sugerencias para revisar. Meta mensual en Aportes. Pestaña Plan: objetivos y mínimos editables con
  "Sin guardar", la suma en rojo si no da 100 y el plan recalculado con cada tecla. Ctrl+Z / Ctrl+Y en
  Inversiones deshacen solo lo de Inversiones.
- Respaldos (F5): antes del primer cambio de cada día se guarda sola una copia de los datos (quedan las de los
  últimos 7 días con cambios y una por mes durante un año); si no se puede, el cambio se guarda igual y la app avisa.
  "Hacer backup ahora" y "Restaurar un backup", con la lista de los que hay o eligiendo otro archivo. Si la base
  está dañada, la app lo dice al abrir y ofrece restaurar.
- Exportar (F5): Todo, Gastos o Inversiones, en JSON (los mismos archivos que la web) o en CSV para Excel.
- Pantalla Configuración (F5), abajo en la barra lateral: respaldos, exportar, desde qué fecha entran las operaciones de
  Inversiones a Gastos, dibujar por software o con la placa de video, y la carpeta de datos.
- Instalador para Windows (F6): instala por usuario, con accesos en el escritorio y el menú Inicio.
- Actualizaciones (F6): una vez por día la app se fija si hay una versión nueva, muestra qué cambió y pregunta antes de
  bajarla. Se instala reiniciando o al cerrar la app, y se puede saltear una versión. También se puede buscar a mano desde
  Configuración.
- Desinstalar (F6): desde Windows los datos se conservan siempre; desde Configuración se puede elegir borrarlos también.
- Una sola ventana (F6): si la app ya está abierta, abrirla de nuevo la trae al frente.

### Corregido
- Sin haber importado un `gastos.json`, la fecha desde la que las operaciones de Inversiones cuentan en Gastos no quedaba
  guardada y se corría cada día: lo cargado un día dejaba de contar al siguiente.

### Cambiado
- La versión web pasa a `web-legacy/` y se sigue usando hasta que la app nueva la reemplace.
- "Este mes" también compara con los meses cerrados sin gastos (la web los salteaba).
