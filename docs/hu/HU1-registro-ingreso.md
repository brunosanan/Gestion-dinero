# HU1: Registro de Ingreso

> **Como** usuario, **quiero** registrar un ingreso de dinero indicando el monto y
> una descripción corta, **para** mantener actualizado el saldo positivo de mi cuenta.

**Estado:** Implementada (vía REST; el bot queda pendiente).

## Descripción detallada

El usuario registra una entrada de dinero (sueldo, venta, devolución, etc.). El
sistema guarda el movimiento con `tipo = INGRESO`, monto positivo, descripción y la
fecha/hora del momento del registro. La categoría se infiere automáticamente desde
la descripción; si no hay coincidencia, queda "Sin categoría". El usuario puede
indicar una categoría explícita, que debe ser compatible con el tipo INGRESO
(ámbito `INGRESO` o `AMBOS`).

## Criterios de aceptación

- **CA1**: El sistema exige un **monto numérico positivo** (`> 0`) y una
  **descripción no vacía**. Si falta alguno o el monto no es válido, rechaza el
  registro con un mensaje claro.
- **CA2**: Desde el bot, el formato es simple: `/ingreso <monto> <descripción>`
  (ej: `/ingreso 50000 Sueldo`).
- **CA3**: El sistema registra **automáticamente** la fecha y hora exacta de la
  transacción (el usuario no la informa).
- **CA4**: Si no se indica categoría, el sistema la **auto-clasifica**; si ninguna
  regla coincide, asigna "Sin categoría".
- **CA5**: Si se indica una categoría, debe ser **compatible con INGRESO**; si no,
  se rechaza con mensaje claro.

## Casos de uso

### CU1.1 — Registrar ingreso con auto-clasificación
- **Actor**: Usuario.
- **Precondición**: La app está disponible; existen categorías sembradas.
- **Flujo principal**:
  1. El usuario envía `/ingreso 50000 Sueldo` (bot) o un `POST /api/movimientos`
     con `tipo=INGRESO` y sin `categoriaId`.
  2. El sistema valida monto (`> 0`) y descripción (no vacía).
  3. Auto-clasifica por la descripción → categoría "Sueldo" (o la que corresponda).
  4. Asigna fecha/hora actual y persiste.
  5. Responde confirmando: monto, descripción, categoría asignada y fecha.

### CU1.2 — Registrar ingreso con categoría explícita
- **Flujo principal**:
  1. El usuario indica `categoriaId` (ej: "Inversiones", ámbito AMBOS).
  2. El sistema valida que la categoría aplique a INGRESO.
  3. Persiste con esa categoría y confirma.
- **Flujo alternativo (A1) — categoría incompatible**:
  - Si la categoría es de ámbito EGRESO (ej: "Comida"), el sistema **rechaza**
    con `400` y mensaje: *"La categoría 'Comida' no aplica a un movimiento de tipo INGRESO"*.

### CU1.3 — Datos inválidos
- **Excepciones**:
  - Monto ausente, cero o negativo → `400` con detalle del campo `monto`.
  - Descripción vacía → `400` con detalle del campo `descripcion`.

## Reglas de negocio
- El monto se almacena **siempre positivo**; el signo lo determina el `tipo`.
- La fecha la pone el sistema, no el usuario.

## Notas técnicas (estado actual)
- **Endpoint**: `POST /api/movimientos`
- **Body**: `{ "monto": 50000, "descripcion": "Sueldo", "tipo": "INGRESO", "categoriaId": null }`
- `categoriaId` es opcional.
- Lógica en `MovimientoService.registrar(...)`; auto-clasificación en `ClasificadorService`.
- **Bot** (`/ingreso`): pendiente. El handler parseará `monto` y `descripción` y
  llamará a `MovimientoService.registrar(monto, descripcion, INGRESO, null)`.

### Ejemplo REST
```bash
curl -X POST http://localhost:8080/api/movimientos \
  -H "Content-Type: application/json" \
  -d '{"monto":50000,"descripcion":"Sueldo mayo","tipo":"INGRESO"}'
```
