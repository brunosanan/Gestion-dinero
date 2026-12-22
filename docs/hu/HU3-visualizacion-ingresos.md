# HU3: Visualización de Ingresos

> **Como** usuario, **quiero** ver un listado de los ingresos que tuve en el mes,
> **para** analizar mis fuentes de entrada de dinero.

**Estado:** Por implementar.

## Descripción detallada

El usuario consulta sus ingresos de un período. Por defecto el período es el **mes
calendario en curso**, pero puede pedir otro mes indicando `MM/AAAA`. El reporte
incluye tres niveles de información:

1. **Total general** de ingresos del período.
2. **Desglose por categoría**: subtotal y cantidad de movimientos de cada categoría
   de ingreso (Sueldo, Inversiones, etc.), ordenado de mayor a menor monto. Permite
   "analizar las fuentes de entrada de dinero".
3. **Listado cronológico** de los ingresos del período (fecha, monto, descripción,
   categoría).

Solo se consideran movimientos con `tipo = INGRESO`.

## Criterios de aceptación

- **CA1 (Web)**: La interfaz muestra el **total de ingresos**, el **desglose por
  categoría** y una **lista/tabla cronológica** de los ingresos del período.
- **CA2 (Bot)**: El comando `/ingresos` devuelve un **resumen de texto** con el total
  del mes y el subtotal por categoría; opcionalmente los últimos movimientos.
- **CA3 (Período)**: Sin parámetros, el período es el **mes actual**. Con
  `/ingresos MM/AAAA` (ej: `/ingresos 05/2026`) se consulta ese mes.
- **CA4 (Período vacío)**: Si no hubo ingresos en el período, se informa con un
  mensaje claro (total `$0`, sin filas), no un error.
- **CA5 (Orden)**: El desglose por categoría se ordena por monto descendente; el
  listado, por fecha (cronológico).

## Casos de uso

### CU3.1 — Ver ingresos del mes actual (Web)
- **Actor**: Usuario.
- **Precondición**: Hay ingresos registrados en el mes en curso.
- **Flujo principal**:
  1. El usuario abre la vista de ingresos.
  2. El sistema toma el mes calendario actual.
  3. Calcula total, subtotales por categoría y arma el listado cronológico.
  4. Muestra total destacado + tabla de categorías + tabla de movimientos.

### CU3.2 — Ver ingresos del mes actual (Bot)
- **Flujo principal**:
  1. El usuario envía `/ingresos`.
  2. El bot responde con un texto del tipo:
     ```
     📈 Ingresos de junio 2026
     Total: $75.000

     Por categoría:
     • Sueldo:       $50.000  (1)
     • Inversiones:  $25.000  (1)
     ```

### CU3.3 — Consultar un mes específico
- **Flujo principal**:
  1. El usuario envía `/ingresos 05/2026` (o la web permite elegir mes/año).
  2. El sistema interpreta el período y arma el reporte de ese mes.
- **Flujo alternativo (A1) — formato de mes inválido**:
  - `/ingresos 13/2026` o texto no parseable → el bot responde con un mensaje de
    ayuda indicando el formato correcto `MM/AAAA`.

### CU3.4 — Mes sin ingresos
- **Flujo principal**:
  1. El usuario consulta un mes sin ingresos.
  2. El sistema responde total `$0` y un mensaje "No registraste ingresos en este
     período", sin filas y sin error.

## Reglas de negocio
- "Mes" = mes calendario completo (día 1 a fin de mes) según la fecha del movimiento.
- Solo `tipo = INGRESO`.
- Montos siempre positivos; el total es la suma directa.

## Notas técnicas (propuesta de implementación)
- **Endpoint REST** sugerido: `GET /api/reportes/ingresos?anio=2026&mes=6`
  (sin parámetros → mes actual).
- **Servicio**: nuevo método en `MovimientoService` (o un `ReporteService`) que
  consulte por tipo y rango `[inicioMes, finMes)`. Conviene una query en
  `MovimientoRepository` que filtre por `tipo` y `fecha` entre límites, y una
  agregación por categoría (`GROUP BY categoria`).
- **Respuesta sugerida**:
  ```json
  {
    "periodo": "2026-06",
    "tipo": "INGRESO",
    "total": 75000,
    "porCategoria": [
      { "categoria": "Sueldo", "total": 50000, "cantidad": 1 },
      { "categoria": "Inversiones", "total": 25000, "cantidad": 1 }
    ],
    "movimientos": [
      { "id": 3, "fecha": "2026-06-01T09:00:00", "monto": 50000, "descripcion": "Sueldo mayo", "categoria": "Sueldo" }
    ]
  }
  ```
- **Bot** (`/ingresos [MM/AAAA]`): pendiente; formatea la misma respuesta a texto.

## Fuera de alcance (por ahora)
- Comparativas entre meses, gráficos, exportación. (Posibles mejoras futuras.)
