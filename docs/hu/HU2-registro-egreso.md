# HU2: Registro de Egreso

> **Como** usuario, **quiero** registrar un gasto o egreso indicando el monto y el
> concepto, **para** saber en qué se me va la plata.

**Estado:** Implementada (vía REST; el bot queda pendiente).

## Descripción detallada

El usuario registra una salida de dinero (compra, pago, servicio, etc.). El sistema
guarda el movimiento con `tipo = EGRESO`, monto positivo, descripción y fecha/hora
automática. La categoría se infiere de la descripción (ej: "McDonalds" → "Comida");
si no hay coincidencia, queda "Sin categoría". El usuario puede forzar una categoría
compatible con EGRESO (ámbito `EGRESO` o `AMBOS`).

> **Nota de diseño**: aunque la HU original mencionaba guardar el monto "como valor
> negativo o clasificado como débito", se optó por almacenar el **monto siempre
> positivo** y diferenciar por `tipo`. El egreso queda "clasificado como débito"
> mediante `tipo = EGRESO`. Esto evita errores de signo y simplifica los reportes.

## Criterios de aceptación

- **CA1**: El sistema valida que el **monto sea numérico y positivo** (`> 0`). Se
  guarda con `tipo = EGRESO` (débito), no como número negativo.
- **CA2**: Desde el bot, el formato es ágil: `/gasto <monto> <concepto>`
  (ej: `/gasto 4500 McDonalds`).
- **CA3**: El sistema registra **automáticamente** la fecha y hora.
- **CA4**: Si no se indica categoría, el sistema la **auto-clasifica**; si ninguna
  regla coincide, asigna "Sin categoría".
- **CA5**: Si se indica una categoría, debe ser **compatible con EGRESO**; si no, se
  rechaza con mensaje claro.

## Casos de uso

### CU2.1 — Registrar gasto con auto-clasificación (caso típico)
- **Actor**: Usuario.
- **Flujo principal**:
  1. El usuario envía `/gasto 4500 McDonalds` (bot) o un `POST /api/movimientos`
     con `tipo=EGRESO` y sin `categoriaId`.
  2. El sistema valida monto y concepto.
  3. Auto-clasifica: la descripción contiene "mcdonalds" → categoría "Comida".
  4. Asigna fecha/hora y persiste.
  5. Confirma: monto, concepto, categoría y fecha.

### CU2.2 — Gasto sin coincidencia de reglas
- **Flujo principal**:
  1. El usuario registra `/gasto 300 Kiosco de la esquina`.
  2. Ninguna regla coincide → categoría "Sin categoría".
  3. Persiste y confirma, idealmente ofreciendo (en el bot, a futuro) reclasificar.

### CU2.3 — Registrar egreso con categoría explícita
- **Flujo principal**:
  1. El usuario indica `categoriaId` (ej: "Inversiones", ámbito AMBOS — compra de
     dólares o aporte a un fondo).
  2. El sistema valida compatibilidad con EGRESO.
  3. Persiste y confirma.
- **Flujo alternativo (A1) — categoría incompatible**:
  - Categoría de ámbito INGRESO (ej: "Sueldo") → `400` con mensaje claro.

### CU2.4 — Datos inválidos
- **Excepciones**:
  - Monto ausente, cero o negativo → `400` (campo `monto`).
  - Concepto vacío → `400` (campo `descripcion`).

## Reglas de negocio
- Monto **siempre positivo**; `tipo = EGRESO` indica que resta del saldo.
- La auto-clasificación elige la regla cuya palabra clave es **más específica**
  (la más larga que coincida) y que sea compatible con el tipo.

## Notas técnicas (estado actual)
- **Endpoint**: `POST /api/movimientos`
- **Body**: `{ "monto": 4500, "descripcion": "McDonalds", "tipo": "EGRESO", "categoriaId": null }`
- Misma lógica de servicio que HU1, cambiando `tipo`.
- **Bot** (`/gasto`): pendiente, análogo a `/ingreso`.

### Ejemplo REST
```bash
curl -X POST http://localhost:8080/api/movimientos \
  -H "Content-Type: application/json" \
  -d '{"monto":4500,"descripcion":"McDonalds","tipo":"EGRESO"}'
```
