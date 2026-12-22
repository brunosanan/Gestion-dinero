
## HU1: Registro de Ingreso
#### Como usuario, quiero registrar un ingreso de dinero indicando el monto y una descripción corta, para mantener actualizado el saldo positivo de mi cuenta.

- Criterio de Aceptación 1: El sistema debe permitir ingresar un monto numérico positivo y una descripción obligatoria.

- Criterio de Aceptación 2: Si se realiza por el Bot, el formato debe ser simple (ej: /ingreso 50000 Sueldo).

- Criterio de Aceptación 3: El sistema debe registrar la fecha y hora exacta de la transacción automáticamente.

## HU2: Registro de Egreso
#### Como usuario, quiero registrar un gasto o egreso indicando el monto y el concepto, para saber en qué se me va la plata.

- Criterio de Aceptación 1: El sistema debe validar que el monto sea numérico. Se guardará como valor negativo o clasificado como débito.

- Criterio de Aceptación 2: Si se realiza por el Bot, el formato debe ser ágil (ej: /gasto 4500 McDonalds).

## HU3: Visualización de Ingresos
#### Como usuario,quiero ver un listado de los ingresos que tuve en el mes, para analizar mis fuentes de entrada de dinero.

- Criterio de Aceptación 1: En la app/web se debe mostrar una tabla o lista cronológica con los ingresos del mes actual.

- Criterio de Aceptación 2: Desde el bot, un comando (ej: /ingresos) debe retornar un resumen de texto con los últimos movimientos.

## HU4: Visualización de Egresos
#### Como usuario, quiero ver el detalle de los gastos acumulados, para controlar si me estoy pasando de mi presupuesto.

- Criterio de Aceptación 1: La interfaz web debe mostrar el total gastado y el desglose de egresos.

- Criterio de Aceptación 2: El bot debe responder al comando /gastos con la lista de egresos recientes y el total sumado.