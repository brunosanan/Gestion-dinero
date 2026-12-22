# Cambios

Formato: versiones `MAYOR.MENOR.PARCHE`. Se sube PARCHE con una corrección, MENOR cuando se agrega algo
y MAYOR cuando cambia mucho. Las notas de cada versión son las que muestra el aviso de actualización.

## [Sin publicar]

### Agregado
- Esqueleto de la app de escritorio en Rust + Slint (F0): workspace `core/` + `app/`, CI en GitHub Actions.
- `core::dinero::Pesos`: montos en centavos enteros, con formato `$ 1.234` y `$ 1.234,56`.
- La ventana se dibuja por software por defecto (unos 19 MB de RAM); la placa de video queda como opción.
- Base de datos SQLite (`gestion.db` en `%APPDATA%\GestionDinero`) con migraciones versionadas; una base de una versión más nueva no se abre.
- Importación de `gastos.json` y `cartera.json` de la versión web, cada uno por separado: valida igual que la web, pasa los pesos a centavos,
  hace backup previo si ya había datos y muestra un popup con lo que no se pudo importar (o "Importación exitosa").
- Pantalla de inicio con el resumen de lo que hay en la base (en F3a la reemplaza la ventana de Gastos; Inversiones la mantiene hasta F4).
- Cálculos de Gastos en Rust (F2): balances, listas y pendientes, meses de sueldo a sueldo, detalle de cada mes,
  gráfico por año, Mejoras y "Este mes". Se prueban contra la versión web con una muestra sintética y con tus datos.
- Pantallas de Gastos, primera parte (F3a): barra lateral, menú Archivo y Ver, pestañas; Resumen con balances,
  gráfico de gastos por mes y tabla de meses; listas de ingresos, egresos y pendientes con filtros de mes, tipo y
  categoría y búsqueda por descripción o monto (con "Aproximado ±15%"). Atajos Ctrl+1/2, Ctrl+Tab, Ctrl+F y Ctrl+H.
  Sigue el tema claro u oscuro de Windows, recuerda "Ocultar montos" y rehace las cuentas cuando cambia el día.

### Cambiado
- La versión web pasa a `web-legacy/` y se sigue usando hasta que la app nueva la reemplace.
- "Este mes" también compara con los meses cerrados sin gastos (la web los salteaba).
