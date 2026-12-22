# HU5: Balance

> **Como** usuario, **quiero** ver un resumen de mis ingresos, egresos y el monto
> teórico que debería tener, **para** saber de un vistazo cuánto dinero me queda.

**Estado:** Por implementar.

## Descripción detallada

El balance es la foto global de la situación financiera del usuario. Muestra:

1. **Saldo inicial**: cuánto dinero tenía el usuario al empezar a usar la app (valor
   configurable, ver CU5.2).
2. **Total de ingresos** (histórico, todos los movimientos `INGRESO`).
3. **Total de egresos** (histórico, todos los movimientos `EGRESO`).
4. **Saldo teórico**: el monto que el usuario *debería* tener hoy.

```
saldo teórico = saldo inicial + total ingresos − total egresos
```

Se llama **teórico** porque asume que todos los movimientos reales fueron cargados:
si el usuario olvidó registrar algún gasto/ingreso, el saldo teórico diferirá del
dinero real. Sirve como referencia y, a futuro, como base para detectar diferencias.

### Dos modalidades del balance

| Modalidad | Qué muestra | Incluye saldo inicial |
|-----------|-------------|-----------------------|
| **Global / histórico** (por defecto) | Saldo teórico acumulado de toda la historia | Sí |
| **De un mes** (al indicar `MM/AAAA`) | Neto del mes = ingresos − egresos de ese mes | **No** |

El **balance de un mes** responde a "¿cómo me moví este mes?": es simplemente el neto
del período (`ingresos del mes − egresos del mes`), **sin** considerar el saldo
inicial ni el acumulado de meses anteriores.

> **Decisiones de alcance (acordadas)**:
> - **Billetera única / saldo global**: por ahora no se modelan múltiples billeteras
>   (efectivo, banco, etc.). Hay un único saldo. Dividir en varias billeteras queda
>   como mejora futura.
> - **Acumulado histórico**: el balance considera *todos* los movimientos, no un mes.
>   (El detalle mensual ya lo cubren HU3 y HU4.)
> - **Saldo inicial configurable**: el usuario fija su punto de partida.

## Criterios de aceptación

- **CA1**: El sistema calcula y muestra **saldo inicial, total de ingresos, total de
  egresos y saldo teórico**, con `saldo teórico = saldo inicial + ingresos − egresos`.
- **CA2 (Bot)**: El comando `/balance` devuelve un resumen de texto con esos cuatro
  valores.
- **CA3 (Web)**: La interfaz muestra el saldo teórico destacado y el desglose
  (inicial, ingresos, egresos).
- **CA4 (Saldo inicial configurable)**: El usuario puede consultar y modificar el
  saldo inicial. Su valor por defecto es `0`.
- **CA5 (Sin movimientos)**: Si no hay movimientos, el saldo teórico es igual al
  saldo inicial (no es un error).
- **CA6**: Los montos respetan dos decimales (`BigDecimal`), igual que los movimientos.
- **CA7 (Balance de un mes)**: Al indicar un mes (`/balance MM/AAAA`), el sistema
  devuelve el **neto del mes** (`ingresos del mes − egresos del mes`), **sin** sumar
  el saldo inicial ni el acumulado previo. Si el mes no tuvo movimientos, el neto es `0`.

## Casos de uso

### CU5.1 — Consultar el balance
- **Actor**: Usuario.
- **Precondición**: La app está disponible.
- **Flujo principal**:
  1. El usuario envía `/balance` (bot) o abre la vista de balance (web).
  2. El sistema obtiene el saldo inicial, suma los ingresos y los egresos.
  3. Calcula el saldo teórico.
  4. Responde con el resumen. Ejemplo de bot:
     ```
     💰 Balance
     Saldo inicial:   $100.000
     Ingresos:       +$75.000
     Egresos:        −$24.800
     ─────────────────────────
     Saldo teórico:   $150.200
     ```

### CU5.2 — Configurar el saldo inicial
- **Flujo principal**:
  1. El usuario fija su saldo inicial (ej: el dinero que tiene hoy al empezar).
  2. El sistema lo persiste.
  3. Las siguientes consultas de balance usan ese valor.
- **Flujo alternativo (A1) — valor inválido**:
  - Si se envía un valor no numérico, el sistema lo rechaza con mensaje claro.
  - Se permite saldo inicial negativo (ej: arranca con una deuda).

### CU5.3 — Balance sin movimientos
- **Flujo principal**:
  1. El usuario consulta el balance sin haber cargado movimientos.
  2. El sistema responde `ingresos $0`, `egresos $0` y `saldo teórico = saldo inicial`.

### CU5.4 — Balance de un mes específico
- **Actor**: Usuario.
- **Intención**: "Quiero ver cómo me moví este mes, sin arrastrar el saldo inicial ni
  los meses anteriores."
- **Precondición**: La app está disponible.
- **Flujo principal**:
  1. El usuario envía `/balance 6/2026` (bot) o elige un mes en la web.
  2. El sistema interpreta el período `06/2026`.
  3. Suma los ingresos y los egresos **de ese mes** y calcula el neto
     (`ingresos − egresos`), **ignorando el saldo inicial** y los movimientos de otros
     meses.
  4. Responde con el resumen del mes. Ejemplo de bot:
     ```
     📅 Balance de junio 2026
     Ingresos:  +$75.000
     Egresos:   −$24.800
     ──────────────────────
     Neto:       $50.200
     ```
- **Flujo alternativo (A1) — mes sin movimientos**:
  - El sistema responde `ingresos $0`, `egresos $0` y `neto $0` (no es un error).
- **Flujo alternativo (A2) — formato de mes inválido**:
  - `/balance 13/2026` o texto no parseable → mensaje de ayuda con el formato `MM/AAAA`.

## Reglas de negocio
- **Balance global** (sin parámetros): `saldo teórico = saldo inicial + Σ(INGRESO) − Σ(EGRESO)`,
  sobre todos los movimientos.
- **Balance de un mes** (`MM/AAAA`): `neto = Σ(INGRESO del mes) − Σ(EGRESO del mes)`,
  **sin** saldo inicial ni acumulado previo.
- Saldo inicial por defecto: `0`. Puede ser negativo.
- Único saldo global (sin billeteras múltiples).

## Notas técnicas (propuesta de implementación)
- **Persistir el saldo inicial**: como es un único valor de configuración, conviene
  una tabla clave-valor simple (ej. entidad `Parametro { clave, valor }` con la clave
  `saldo_inicial`) o un endpoint dedicado. Empezar con una sola clave evita
  sobre-diseñar y deja lugar para futuros parámetros de configuración.
- **Agregaciones**: agregar al `MovimientoRepository` consultas de suma por tipo, p.ej.
  ```java
  @Query("select coalesce(sum(m.monto), 0) from Movimiento m where m.tipo = :tipo")
  BigDecimal sumarPorTipo(TipoMovimiento tipo);
  ```
  (`coalesce` para devolver 0 cuando no hay filas.)
  Y una variante que sume por tipo **acotada a un rango de fechas** (para el balance
  mensual), reutilizando los límites `[inicioMes, finMes)` de HU3/HU4.
- **Servicio**: `BalanceService` con dos métodos:
  - `calcularGlobal()` → saldo inicial + sumas históricas.
  - `calcularMes(anio, mes)` → neto del mes (sumas acotadas al período, **sin** saldo
    inicial).
- **Endpoints REST** sugeridos:
  - `GET /api/balance` → balance global (histórico, con saldo inicial).
  - `GET /api/balance?anio=2026&mes=6` → balance del mes (neto, sin saldo inicial).
  - `PUT /api/balance/saldo-inicial` → setear el saldo inicial.
- **Respuesta — balance global**:
  ```json
  {
    "saldoInicial": 100000,
    "totalIngresos": 75000,
    "totalEgresos": 24800,
    "saldoTeorico": 150200
  }
  ```
- **Respuesta — balance de un mes** (sin saldo inicial):
  ```json
  {
    "periodo": "2026-06",
    "totalIngresos": 75000,
    "totalEgresos": 24800,
    "neto": 50200
  }
  ```
- **Bot** (`/balance [MM/AAAA]`): pendiente; sin argumento → balance global; con
  `MM/AAAA` → balance del mes. Formatea la respuesta a texto.

## Fuera de alcance (por ahora)
- Múltiples billeteras/cuentas con saldo propio.
- Conciliación: registrar el saldo real y comparar contra el teórico para detectar
  diferencias.
- Balance por período/mes (lo cubren HU3 y HU4).
