# HU4: Visualización de Egresos

> **Como** usuario, **quiero** ver el detalle de los gastos acumulados, **para**
> controlar si me estoy pasando de mi presupuesto.

**Estado:** Por implementar.

## Descripción detallada

El usuario consulta sus egresos de un período. Por defecto el período es el **mes
calendario en curso**, con posibilidad de pedir otro mes (`MM/AAAA`). El reporte
está centrado en el **control de gastos**, por lo que el desglose por categoría es
protagonista (saber en qué categorías se concentra el gasto). Incluye:

1. **Total gastado** en el período.
2. **Desglose por categoría**: subtotal, cantidad y **porcentaje** sobre el total,
   ordenado de mayor a menor. Es el corazón de la HU ("desglose de egresos").
3. **Listado** de egresos recientes del período (fecha, monto, descripción, categoría).

Solo se consideran movimientos con `tipo = EGRESO`.

## Criterios de aceptación

- **CA1 (Web)**: La interfaz muestra el **total gastado** y el **desglose de egresos
  por categoría** (con subtotal y porcentaje), más el listado de movimientos.
- **CA2 (Bot)**: El comando `/gastos` responde con la **lista de egresos recientes y
  el total sumado**, e incluye el subtotal por categoría.
- **CA3 (Período)**: Sin parámetros → mes actual; con `/gastos MM/AAAA` → ese mes.
- **CA4 (Período vacío)**: Sin egresos en el período, total `$0` y mensaje claro, sin
  error.
- **CA5 (Orden)**: El desglose por categoría se ordena por monto descendente; el
  listado, cronológico (o más recientes primero en el bot).

## Casos de uso

### CU4.1 — Ver gastos del mes actual (Web)
- **Actor**: Usuario.
- **Flujo principal**:
  1. El usuario abre la vista de egresos.
  2. El sistema toma el mes en curso, calcula total, subtotales y porcentajes por
     categoría y arma el listado.
  3. Muestra total destacado + desglose por categoría (con %) + tabla de movimientos.

### CU4.2 — Ver gastos del mes actual (Bot)
- **Flujo principal**:
  1. El usuario envía `/gastos`.
  2. El bot responde:
     ```
     📉 Gastos de junio 2026
     Total: $24.800

     Por categoría:
     • Comida:        $4.500   (18%) (1)
     • Inversiones:   $20.000  (81%) (1)
     • Sin categoría: $300     (1%)  (1)

     Últimos movimientos:
     01/06  $4.500   McDonalds        [Comida]
     01/06  $300     Kiosco           [Sin categoría]
     ```

### CU4.3 — Consultar un mes específico
- **Flujo principal**:
  1. `/gastos 05/2026` o selección de mes en la web.
  2. El sistema arma el reporte de ese mes.
- **Flujo alternativo (A1) — formato inválido**:
  - Mes fuera de rango o no parseable → mensaje de ayuda con el formato `MM/AAAA`.

### CU4.4 — Control de presupuesto (intención de la HU)
- **Flujo principal**:
  1. El usuario revisa el total y el desglose para ver dónde se concentra el gasto.
  2. Identifica categorías con mayor porcentaje (ej: "Comida" es el 40% del mes).
- **Nota**: la definición y alerta de un presupuesto/límite es una **mejora futura**;
  esta HU solo provee la información para que el usuario controle manualmente.

## Reglas de negocio
- "Mes" = mes calendario completo según la fecha del movimiento.
- Solo `tipo = EGRESO`.
- Porcentaje por categoría = subtotal categoría / total del período (redondeo a
  entero; si el total es 0, no se muestran porcentajes).

## Notas técnicas (propuesta de implementación)
- **Endpoint REST** sugerido: `GET /api/reportes/egresos?anio=2026&mes=6`
  (sin parámetros → mes actual).
- **Servicio**: análogo a HU3 pero con `tipo = EGRESO` y cálculo de porcentaje por
  categoría. Reutiliza la misma query parametrizada por `tipo`.
- **Respuesta sugerida**:
  ```json
  {
    "periodo": "2026-06",
    "tipo": "EGRESO",
    "total": 24800,
    "porCategoria": [
      { "categoria": "Inversiones", "total": 20000, "cantidad": 1, "porcentaje": 81 },
      { "categoria": "Comida", "total": 4500, "cantidad": 1, "porcentaje": 18 },
      { "categoria": "Sin categoría", "total": 300, "cantidad": 1, "porcentaje": 1 }
    ],
    "movimientos": [
      { "id": 1, "fecha": "2026-06-01T12:00:00", "monto": 4500, "descripcion": "McDonalds", "categoria": "Comida" }
    ]
  }
  ```
- **Bot** (`/gastos [MM/AAAA]`): pendiente; formatea la respuesta a texto.

## Relación con HU3
HU3 y HU4 comparten la misma mecánica de reporte (período + total + desglose por
categoría + listado); la única diferencia es el `tipo` filtrado y, en egresos, el
cálculo de porcentaje. Conviene implementarlas juntas reutilizando un único servicio
de reportes parametrizado por tipo.

## Fuera de alcance (por ahora)
- Presupuestos/límites y alertas, comparativas entre meses, gráficos, exportación.
