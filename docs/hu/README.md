> **Nota:** estas historias vienen del proyecto Java `control-gastos`, que quedó archivado.
> Se conservan por la parte funcional (qué tiene que poder hacer el usuario). Lo técnico
> (endpoints REST, Spring, H2) ya no aplica: ver [`../PLAN.md`](../PLAN.md).
> `Funciones-basicas.md` e `Idea-suelta.md` son las notas originales del proyecto.

# Historias de Usuario — App de Control de Gastos

Documentación detallada de las historias de usuario, con criterios de aceptación
y casos de uso. Reemplaza/expande el resumen original de `../Funciones-basicas.md`.

| HU | Título | Canal principal | Estado |
|----|--------|-----------------|--------|
| [HU1](HU1-registro-ingreso.md) | Registro de Ingreso | Bot + REST | Implementada |
| [HU2](HU2-registro-egreso.md) | Registro de Egreso | Bot + REST | Implementada |
| [HU3](HU3-visualizacion-ingresos.md) | Visualización de Ingresos | Bot + Web | Por implementar |
| [HU4](HU4-visualizacion-egresos.md) | Visualización de Egresos | Bot + Web | Por implementar |
| [HU5](HU5-balance.md) | Balance | Bot + Web | Por implementar |

## Conceptos transversales

- **Movimiento**: una transacción de dinero. Tiene `monto` (siempre positivo,
  `BigDecimal`), `descripcion`, `tipo` (`INGRESO` / `EGRESO`), `fecha` (automática)
  y `categoria`.
- **Categoría**: agrupación de movimientos (Comida, Sueldo, Inversiones…). Cada una
  tiene un **ámbito** (`INGRESO`, `EGRESO` o `AMBOS`).
- **Auto-clasificación**: al registrar, si no se indica categoría, el sistema la
  infiere de la descripción mediante reglas de palabra clave; si nada coincide,
  asigna **"Sin categoría"**.
- **Saldo teórico** (HU5): `saldo inicial + ingresos − egresos`. Es "teórico" porque
  asume que todos los movimientos reales fueron cargados. Hay un único saldo global
  (sin billeteras múltiples por ahora).
- **Canales**: la carga principal es por **bot de Telegram** (aún no implementado);
  la consulta también será por **web**. Toda la lógica vive en la capa de servicio,
  compartida por ambos canales.

## Decisiones de producto vigentes (HU3 / HU4)

- **Período**: por defecto el **mes calendario en curso**; se puede pedir otro mes
  indicando `MM/AAAA`.
- **Agrupación**: los reportes muestran **total general + desglose por categoría +
  listado** de movimientos.
