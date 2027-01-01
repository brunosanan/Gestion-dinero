# Gestión de dinero (versión web, sin uso)

> **Esta versión ya no se usa ni se actualiza:** la reemplazó la app de escritorio (ver el [README](../README.md)).
> Se conserva porque los tests golden comparan los cálculos con los de `js/`: no borrarla ni cambiarla.

Dos módulos, en el menú lateral:

- **Inversiones:** seguimiento de una cartera de CEDEARs y Bitcoin, en dólares.
- **Gastos:** ingresos y egresos en pesos, con el mismo manejo que la planilla "Control de ahorro y gastos":
  - Ingresos: Sueldo, Ganancia de fondos, Otros ingresos, Rescate e Impuesto. Egresos: Gasto, Inversión e Impuesto.
  - Cada Gasto lleva una categoría (Supermercado, Comida y delivery, Ocio y salidas, Fútbol, Auto, ...; la lista está en `CATS`, en `js/data/gastos.js`). Al escribir una descripción ya usada, se propone su tipo y su categoría.
  - Etiquetas: Gasto en amarillo, Impuesto en rojo, Inversión en naranja.
  - **Balance líquido** = Sueldo + Ganancia de fondos + Otros ingresos + Rescate − Gasto − Inversión.
  - **Reservado para impuestos** = ingresos de tipo Impuesto − egresos de tipo Impuesto. Es un pozo aparte, pero entra en el balance total.
  - **Meses de sueldo a sueldo:** cada cobro de tipo Sueldo empieza un mes del resumen, que dura hasta el cobro siguiente (el Sueldo Octubre cobrado el 3/11 abre "noviembre"). Lo de antes del primer sueldo va por mes de calendario.
  - **Gastos por mes:** solo los egresos de tipo Gasto, comparados con el año anterior.
  - **Detalle por mes:** el total va arriba de la tabla. Un clic en un mes abre en qué se gastó: cada categoría con su % del mes y su diferencia contra el promedio de los 6 meses anteriores, el gasto por día, cuánto quedó de lo cobrado y los 5 gastos más grandes.
  - **Mejoras:** mira los últimos 12 meses cerrados y compara los últimos 3 con los anteriores, según qué parte de lo que cobrás se lleva cada categoría (así la inflación no distorsiona). Avisa qué categorías están subiendo y cuánto ahorrarías por mes volviendo a lo de antes, los gastos chicos que suman, los meses en rojo, los gastos que llegan de golpe y el peso de los pagos de tarjeta. También muestra lo que mejoraste y una tabla con cada categoría mes a mes. Las reglas están en `js/model/mejoras.js`.
  - **Este mes (en Mejoras):** cuánto gastaste en el mes en curso, cuánto se gasta en un mes normal (promedio de los últimos 6) y cuánto convendría tener en la cuenta para llegar al próximo sueldo. Separa el día a día (lo que en esos meses se gastó del mismo día del mes en adelante) de los pagos del mes (tarjetas, alquiler, deudas: su promedio menos lo que ya cargaste), y lo compara con el balance líquido.
  - **Pendientes:** un egreso con fecha posterior a hoy va en su propio recuadro, no en la lista; ese día pasa solo a la lista. En los balances y en los meses ya cuenta como gastado, porque esa plata queda apartada.
  - **Desde Inversiones:** las compras que cargás en Inversiones aparecen solas como egreso Inversión y las ventas como ingreso Rescate. No se guardan en `gastos.json`: se calculan desde `cartera.json`. Solo entran las de fecha desde `autoFrom` (el día en que se empezó a usar), para no repetir lo cargado a mano.
  - Los montos se pueden escribir como una cuenta: `7.500 + 11.200`, `69.000 * 4`.

Para usarla, abrí `index.html` con doble clic. No hace falta servidor ni instalar nada.

## Carpeta de datos

Los datos viven en la carpeta `datos/`: `cartera.json` (Inversiones) y `gastos.json` (Gastos). Como la página se abre con `file://`, el navegador no puede leer esa carpeta por su cuenta. Por eso:

1. La primera vez, tocá **Elegir carpeta de datos** y elegí la carpeta `datos` o la del proyecto (la que tiene `index.html`): en ese caso se usa su subcarpeta `datos`. Cuando el navegador pregunte, permití ver y editar los archivos. Necesita Chrome, Edge u Opera.
2. La app recuerda esa carpeta. En las próximas aperturas la lee sola. Si el navegador pide confirmar el permiso, el primer clic en cualquier parte de la página lo pide (también está el botón **Reconectar carpeta**). Si el navegador ofrece "Permitir en cada visita", elegilo para que no lo pida más.
   Mientras no haya carpeta vinculada, el aviso de arriba a la derecha se ve resaltado: lo que cargues se guarda solo en el navegador.
3. Con **Cambiar carpeta** pasás a usar otra carpeta:
   - Los JSON que la carpeta nueva tenga se cargan.
   - Los que falten se crean con los datos que estás viendo.
   - Si alguno no es un JSON válido, no se cambia nada.

Cada cambio se guarda en su JSON dentro de la carpeta y en una copia en el navegador. La copia es la que se usa si la carpeta no está disponible.

Los JSON de `datos/` no se suben al repositorio (ver `.gitignore`): tus datos quedan solo en tu PC. Para tener un respaldo, copiá la carpeta `datos` (en Inversiones también está **Exportar**, que baja `cartera.json`).

## Estructura

```
index.html          menú lateral, HTML de cada módulo + lista ordenada de scripts
datos/
  cartera.json      inversiones (formato en js/data/state.js)
  gastos.json       ingresos y egresos (formato en js/data/gastos.js)
css/
  base.css          colores (claro/oscuro), tipografía, utilidades
  layout.css        menú lateral, encabezado, pestañas, menú de splits
  components.css    botones, campos, tarjetas, paneles, tablas, formularios
  views.css         torta, variación del día, IBIT, plan de compra
js/
  app.js            crea window.App (leé este primero)
  lib/              herramientas genéricas, no conocen la cartera
    dom.js          $, esc, setV
    format.js       formato de montos, % y fechas; "Ocultar montos"
    storage.js      localStorage e IndexedDB (claves fijas)
    calc.js         cálculos puros: costo promedio, splits, TIR
    chart.js        gráficos SVG: líneas y barras agrupadas
  data/             estado y datos externos
    state.js        la cartera (App.state.data) y su formato
    folder.js       carpeta de datos: elegir/recordar/reconectar, leer y escribir JSON
    file.js         registro de documentos JSON: carga, guardado (carpeta + copia en el navegador), cambio de carpeta
    gastos.js       ingresos y egresos (App.gastosData) y sus tipos
    market.js       APIs, caché de precios, "Actualizar precios"
    quotes.js       cotización vigente / en una fecha, valores a mano
    history.js      series históricas, estimadas y ajustadas por split
  model/            cálculos de la cartera (sin tocar la pantalla)
    cedears.js  bitcoin.js  returns.js  total.js  aportes.js  plan.js
    gastos.js       balances y totales por mes
  views/            pantallas: dibujan y manejan botones y formularios
    header.js  modules.js (menú lateral)  tabs.js
    total.js  cedears.js  bitcoin.js  splits.js  aportes.js  plan.js   (Inversiones)
    gastos.js       resumen, ingresos y egresos (Gastos)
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
- **Una pestaña nueva:** igual que una sección, más el botón `tab-<nombre>` y el panel `view-<nombre>` en `index.html`, y el nombre en la lista que se pasa a `App.views.tabs.create(...)`.
- **Un módulo nuevo en el menú lateral:** un botón `data-module="<nombre>"` en `.side-nav`, un `<div id="module-<nombre>" class="module" hidden>` y su título en `MODULES` (`views/modules.js`). Los botones del encabezado que son solo de un módulo llevan `data-only="<nombre>"`.
- **Un JSON nuevo en la carpeta de datos:** registralo en `js/data/file.js` como lo hace `js/data/gastos.js`:
  ```js
  App.file.register({ name: 'nombre.json', key: App.storage.KEY.nombre, toDoc: toDoc, applyDoc: applyDoc });
  // y después de cada cambio:
  App.file.persist('nombre.json');
  ```
  Con eso se carga al arrancar, se guarda en la carpeta y en el navegador, y entra en el cambio de carpeta. La clave de localStorage va en `js/lib/storage.js`.
- **Un dato nuevo en cartera.json:** agregalo en `js/data/state.js` en tres lugares: el estado inicial `S`, `applyDoc` (con su función `clean…`) y `toDoc`. Así los archivos viejos siguen abriendo.
- **Una fuente de precios:** el loader va en `data/market.js` (y se suma a `refreshPrices`), y la consulta en `data/quotes.js`.

No cambies las claves de `js/lib/storage.js` ni el nombre de la base IndexedDB. Con ellas se encuentran los datos ya guardados en el navegador y el archivo vinculado.
