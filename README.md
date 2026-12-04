# Cartera

Seguimiento de una cartera de CEDEARs y Bitcoin, en dólares.

Para usarla, abrí `index.html` con doble clic. No hace falta servidor ni instalar nada.

## Carpeta de datos

Los datos viven en la carpeta `datos/`, que hoy tiene `cartera.json` y más adelante va a tener otros JSON. Como la página se abre con `file://`, el navegador no puede leer esa carpeta por su cuenta. Por eso:

1. La primera vez, tocá **Elegir carpeta de datos** y elegí la carpeta `datos` (necesita Chrome o Edge).
2. La app recuerda esa carpeta. En las próximas aperturas la lee sola. Si el navegador pide confirmar el permiso, aparece el botón **Reconectar carpeta**. En Chrome podés elegir "Permitir en cada visita" para que no lo pida más.
3. Con **Cambiar carpeta** pasás a usar otra carpeta:
   - Si la carpeta nueva tiene un `cartera.json`, se cargan esos datos.
   - Si no tiene, se crea uno con los datos que estás viendo.
   - Si el que tiene no es un JSON válido, no se cambia nada.

Cada cambio se guarda en `cartera.json` dentro de la carpeta y en una copia en el navegador. La copia es la que se usa si la carpeta no está disponible.

Los JSON de `datos/` no se suben al repositorio (ver `.gitignore`): tus datos quedan solo en tu PC. Para tener un respaldo, usá **Exportar** o copiá la carpeta.

## Estructura

```
index.html          HTML de todas las pestañas + lista ordenada de scripts
datos/
  cartera.json      tus datos (formato en js/data/state.js)
css/
  base.css          colores (claro/oscuro), tipografía, utilidades
  layout.css        encabezado, pestañas, menú de splits
  components.css    botones, campos, tarjetas, paneles, tablas, formularios
  views.css         torta, variación del día, IBIT, plan de compra
js/
  app.js            crea window.App (leé este primero)
  lib/              herramientas genéricas, no conocen la cartera
    dom.js          $, esc, setV
    format.js       formato de montos, % y fechas; "Ocultar montos"
    storage.js      localStorage e IndexedDB (claves fijas)
    calc.js         cálculos puros: costo promedio, splits, TIR
    chart.js        gráfico de líneas SVG
  data/             estado y datos externos
    state.js        la cartera (App.state.data) y su formato
    folder.js       carpeta de datos: elegir/recordar/reconectar, leer y escribir JSON
    file.js         guardado de la cartera: cartera.json + copia en el navegador, importar/exportar
    market.js       APIs, caché de precios, "Actualizar precios"
    quotes.js       cotización vigente / en una fecha, valores a mano
    history.js      series históricas, estimadas y ajustadas por split
  model/            cálculos de la cartera (sin tocar la pantalla)
    cedears.js  bitcoin.js  returns.js  total.js  aportes.js  plan.js
  views/            pantallas: dibujan y manejan botones y formularios
    header.js  tabs.js  total.js  cedears.js  bitcoin.js  splits.js  aportes.js  plan.js
  main.js           arranque y App.paintAll()
```

### Por qué no se usan ES modules

Con doble clic la página se abre como `file://`, y ahí el navegador bloquea `import`/`export`. Por eso cada archivo es un `<script>` clásico que se registra en `window.App`:

```js
(function (App) {
  // ...
  App.algo = { ... };
})(window.App);
```

El orden de los `<script>` en `index.html` importa: un archivo puede usar al cargarse lo que publicaron los anteriores. Lo que viene después (por ejemplo una vista llamando a `App.paintAll`) se usa recién cuando se ejecuta la función.

## Agregar algo nuevo

- **Un cálculo:** va en `model/` (o en `lib/calc.js` si es puro y genérico).
- **Una sección en una pestaña:** el HTML en `index.html` y un `views/<nombre>.js` con `paint()` y, si tiene botones, `init()`. Después registralo en `main.js` (en `App.paintAll` y en la lista de `init`) y sumá el `<script>` en `index.html` antes de `main.js`.
- **Una pestaña nueva:** igual que una sección, más el botón `tab-<nombre>` y el panel `view-<nombre>` en `index.html`, y el nombre en `TABS` (`views/tabs.js`).
- **Un JSON nuevo en la carpeta de datos:** usá `App.folder.readJSON('nombre.json')` y `App.folder.writeJSON('nombre.json', datos)`. `readJSON` devuelve `undefined` si el archivo no existe y `null` si está vacío. Para cargarlo al arrancar y al cambiar de carpeta, seguí el modelo de `useData` en `js/data/file.js`.
- **Un dato nuevo en cartera.json:** agregalo en `js/data/state.js` en tres lugares: el estado inicial `S`, `applyDoc` (con su función `clean…`) y `toDoc`. Así los archivos viejos siguen abriendo.
- **Una fuente de precios:** el loader va en `data/market.js` (y se suma a `refreshPrices`), y la consulta en `data/quotes.js`.

No cambies las claves de `js/lib/storage.js` ni el nombre de la base IndexedDB. Con ellas se encuentran los datos ya guardados en el navegador y el archivo vinculado.
