// Arma la muestra sintética de Gastos: core/tests/muestra/*.json.
// Son datos inventados, pensados para pasar por todos los casos de los cálculos. Cada escenario
// tiene su propio "hoy" fijo. Después de cambiarla, regenerar los resultados de la web:
//
//   node tools/golden/muestra.mjs && node tools/golden/golden.mjs
//
// Escenarios (decisión F2-4: varios chicos, porque algunos casos se excluyen entre sí):
//   completo       dos años con todo: todos los tipos y categorías, pendientes, sueldos raros,
//                  Inversiones antes y después de autoFrom, y casi todos los avisos de Mejoras
//   ahorro-mejora  lo opuesto: el ahorro y una categoría mejoran, sin avisos; sueldo atrasado
//   sin-sueldos    solo meses de calendario; sin ingresos en los últimos meses (compara contra gastos)
//   pocos-meses    menos de 4 meses cerrados (Mejoras no se puede calcular); sin autoFrom
//   vacio          nada cargado

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const RAIZ = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const SALIDA = path.join(RAIZ, 'core', 'tests', 'muestra');

// 'AAAA-MM-DD' + n días.
function dia(iso, n) {
  const d = new Date(iso + 'T00:00:00Z');
  d.setUTCDate(d.getUTCDate() + n);
  return d.toISOString().slice(0, 10);
}

// Un gastos.json que se va llenando. Los ids son i1, i2... y e1, e2... en el orden de carga.
function libro(autoFrom) {
  const g = { version: 1, ingresos: [], egresos: [] };
  if (autoFrom) g.autoFrom = autoFrom;
  let ni = 0, ne = 0;
  return {
    g,
    ing(date, type, desc, amount, extra = {}) { g.ingresos.push({ id: 'i' + ++ni, date, type, desc, amount, ...extra }); },
    egr(date, type, desc, amount, extra = {}) { g.egresos.push({ id: 'e' + ++ne, date, type, desc, amount, ...extra }); },
    gasto(date, cat, desc, amount, extra = {}) { this.egr(date, 'gasto', desc, amount, cat ? { cat, ...extra } : extra); }
  };
}

/* ---------------------------------------------------------------- completo */
function completo() {
  const L = libro('2025-06-01');
  // Antes del primer sueldo: meses de calendario. Enero con movimientos, febrero vacío (se completa solo).
  L.ing('2024-01-05', 'otros', 'Venta bici', 300000);
  L.gasto('2024-01-10', 'supermercado', 'Supermercado', 50000);
  L.gasto('2024-01-15', 'comida', 'Delivery', 20000);
  // El 2/3, antes del primer sueldo (4/3) pero en su mismo mes de calendario: queda en "marzo".
  L.gasto('2024-03-02', 'transporte', 'Taxi', 5000);

  // Sueldos. El del 23/12 abre enero; el del 10/7 cae en el mismo mes que el del 3/7 (quedan en uno
  // solo y no hay "agosto"); el del 2/4/2026 es futuro: ya abre abril y cierra marzo.
  const sueldos = [
    '2024-03-04', '2024-04-03', '2024-05-03', '2024-06-03', '2024-07-03', '2024-08-02', '2024-09-03',
    '2024-10-03', '2024-11-04', '2024-12-03', '2024-12-23', '2025-02-03', '2025-03-03', '2025-04-03',
    '2025-05-02', '2025-06-03', '2025-07-03', '2025-07-10', '2025-09-02', '2025-10-03', '2025-11-03',
    '2025-12-03', '2026-01-05', '2026-02-03', '2026-03-03', '2026-04-02'
  ];
  for (const s of sueldos) L.ing(s, 'sueldo', s === '2025-07-10' ? 'Sueldo Agosto' : 'Sueldo', s < '2025-06-01' ? 1500000 : 1800000);

  // Gastos de cada mes cerrado, del sueldo del 4/3/2024 al del 3/2/2026.
  const recientes = ['2025-12-03', '2026-01-05', '2026-02-03'];
  for (const s of sueldos.filter((s) => s < '2026-03-01' && s !== '2025-07-10')) {
    if (s === '2025-10-03') continue; // un mes sin ningún gasto (cuenta en los promedios)
    L.gasto(dia(s, 1), 'casa', 'Alquiler', 300000);
    L.gasto(dia(s, 2), 'supermercado', 'Supermercado', 120000);
    L.gasto(dia(s, 4), 'varios', 'Kiosco', 8000);
    L.gasto(dia(s, 5), 'comida', 'Delivery', 40000);
    if (s < '2025-08-01') L.gasto(dia(s, 6), 'deudas', 'Cuota préstamo', 100000); // se termina de pagar: mejora
    L.gasto(dia(s, 7), 'futbol', 'Cancha', 15000);
    L.gasto(dia(s, 8), 'tarjetas', 'Tarjeta Visa', 350000);
    L.gasto(dia(s, 9), 'deporte', 'Gimnasio', 20000);
    L.gasto(dia(s, 10), 'transporte', 'SUBE', 30000);
    L.gasto(dia(s, 12), 'salud', 'Farmacia', 25000);
    L.gasto(dia(s, 14), 'varios', 'Kiosco', 8000);
    // Misma descripción con otras mayúsculas y un espacio: en las sugerencias va una sola vez.
    L.gasto(dia(s, 15), 'supermercado', 'supermercado ', 80000);
    // Ocio: sube fuerte en los últimos 3 meses.
    if (recientes.includes(s)) L.gasto(dia(s, 18), 'ocio', 'Salida', 500000);
    else L.gasto(dia(s, 18), 'ocio', 'Cine', 30000);
    L.gasto(dia(s, 20), 'varios', 'Kiosco', 8000);
  }
  // Casos sueltos.
  L.gasto('2024-08-10', 'supermercado', 'Chino', 18700, { calc: '7.500 + 11.200' }); // monto cargado como cuenta
  L.gasto('2024-11-20', 'tecnologia', 'Notebook', 350000);
  L.gasto('2025-03-15', 'ropa', 'Zapatillas', 60000);
  L.gasto('2025-04-20', 'auto', 'Arreglo auto', 1200000); // mes en rojo y gasto de golpe
  L.gasto('2025-05-15', 'viajes', 'Pasajes', 600000);     // gasto de golpe
  L.gasto('2025-06-20', null, 'Gasto sin categoría', 50000);
  L.gasto('2025-09-05', 'comida', 'Almuerzo', 10000);     // misma fecha que una compra de Inversiones
  L.gasto('2025-09-12', 'comida', 'Pizza', 12345.67);     // con centavos
  L.gasto('2025-12-22', 'regalos', 'Regalos navidad', 80000);
  L.gasto('2026-02-10', 'comida', 'Café', 3000);          // dos el mismo día: el último cargado va primero
  L.gasto('2026-02-10', 'varios', 'Diario', 2000);
  L.egr('2024-05-10', 'inversion', 'Plazo fijo', 400000);
  L.egr('2025-03-08', 'inversion', 'Dólares', 300000);
  L.egr('2024-07-15', 'impuesto', 'Monotributo', 200000);
  L.egr('2025-07-15', 'impuesto', 'Monotributo', 250000);
  L.ing('2024-06-10', 'impuesto', 'Para monotributo', 500000);
  L.ing('2025-06-10', 'impuesto', 'Para monotributo', 300000);
  L.ing('2025-02-10', 'rescate', 'Rescate FCI', 200000);
  L.ing('2025-01-20', 'ganancia', 'Intereses FCI', 15000.5);
  L.ing('2025-09-20', 'ganancia', 'Intereses FCI', 22000);
  L.ing('2025-06-30', 'otros', 'Aguinaldo', 750000);
  L.ing('2025-12-20', 'otros', 'Aguinaldo', 900000);

  // Mes en curso (desde el 3/3/2026; hoy es 18/3): a mitad de camino.
  L.gasto('2026-03-04', 'casa', 'Alquiler', 300000);
  L.gasto('2026-03-05', 'supermercado', 'Supermercado', 120000);
  L.gasto('2026-03-10', 'ocio', 'Salida', 50000);
  L.gasto('2026-03-11', 'tarjetas', 'Tarjeta Visa', 100000);
  // Pendientes (fecha futura): ya cuentan en el balance y en su mes.
  L.gasto('2026-03-25', 'tarjetas', 'Tarjeta Master', 150000);
  L.gasto('2026-03-28', 'regalos', 'Cumpleaños', 40000);
  L.gasto('2026-04-05', 'casa', 'Alquiler abril', 300000); // en el mes futuro que abre el sueldo del 2/4
  // Un ingreso con fecha futura cuenta como cobrado (no hay "ingresos pendientes").
  L.ing('2026-03-25', 'otros', 'Devolución', 50000);

  const cartera = {
    version: 3,
    transactions: [
      { id: 't1', date: '2025-01-15', type: 'buy', ticker: 'SPY', qty: 10, priceArs: 30000, ccl: 1200 }, // antes de autoFrom: no entra
      { id: 't2', date: '2025-07-20', type: 'buy', ticker: 'SPY', qty: 5, priceArs: 35000.5, ccl: 1250 },
      { id: 't3', date: '2025-09-05', type: 'buy', ticker: 'AAPL', qty: 1234, priceArs: 100, ccl: 1300 },
      { id: 't4', date: '2025-11-12', type: 'sell', ticker: 'SPY', qty: 3, priceArs: 40000, ccl: 1400 },
      { id: 't5', date: '2026-03-30', type: 'buy', ticker: 'QQQ', qty: 2.5, priceArs: 20000, ccl: 1450 } // pendiente
    ],
    crypto: [
      { id: 'c1', date: '2025-03-01', type: 'buy', asset: 'BTC', qty: 0.001, ars: 100000, cripto: 1200, ccl: null },
      { id: 'c2', date: '2025-08-15', type: 'buy', asset: 'BTC', qty: 0.00123456, ars: 150000.5, cripto: 1300, ccl: null },
      { id: 'c3', date: '2026-01-20', type: 'sell', asset: 'BTC', qty: 0.0005, ars: 70000, cripto: 1400, ccl: 1390 }
    ]
  };
  return { hoy: '2026-03-18', gastos: L.g, cartera };
}

/* ----------------------------------------------------------- ahorro-mejora */
function ahorroMejora() {
  const L = libro('2025-01-01');
  const sueldos = [];
  for (let m = 1; m <= 14; m++) {
    const y = 2025 + Math.floor((m - 1) / 12), mo = ((m - 1) % 12) + 1;
    sueldos.push(y + '-' + String(mo).padStart(2, '0') + '-02');
  }
  const recientes = ['2025-11-02', '2025-12-02', '2026-01-02'];
  for (const s of sueldos) {
    L.ing(s, 'sueldo', 'Sueldo', 1000000);
    if (s === '2026-02-02') break; // el mes en curso: el sueldo de marzo todavía no llegó
    L.gasto(dia(s, 1), 'casa', 'Alquiler', 250000);
    L.gasto(dia(s, 3), 'supermercado', 'Supermercado', 150000);
    L.gasto(dia(s, 6), 'comida', 'Delivery', recientes.includes(s) ? 50000 : 200000); // mejora
    L.gasto(dia(s, 8), 'tarjetas', 'Tarjeta Visa', 100000);
    L.gasto(dia(s, 10), 'transporte', 'Nafta', 50000);
  }
  // Mes en curso (desde el 2/2; hoy es 10/3, el sueldo viene atrasado): solo algunos gastos, sin tarjeta.
  L.gasto('2026-02-03', 'casa', 'Alquiler', 250000);
  L.gasto('2026-02-05', 'supermercado', 'Supermercado', 150000);
  L.gasto('2026-02-08', 'comida', 'Delivery', 50000);
  return { hoy: '2026-03-10', gastos: L.g };
}

/* ------------------------------------------------------------- sin-sueldos */
function sinSueldos() {
  const L = libro('2025-01-01');
  for (const m of ['01', '02', '03']) L.ing('2025-' + m + '-05', 'otros', 'Changas', 500000);
  L.ing('2025-02-10', 'impuesto', 'Para impuestos', 100000);
  L.egr('2025-06-10', 'impuesto', 'Ganancias', 100000);
  for (const m of ['01', '02', '03', '05', '06', '07', '08']) { // abril sin movimientos
    L.gasto('2025-' + m + '-03', 'supermercado', 'Supermercado', 100000);
    L.gasto('2025-' + m + '-10', 'comida', 'Delivery', 30000);
    if (m <= '03') L.gasto('2025-' + m + '-15', 'tarjetas', 'Tarjeta', 200000);
    L.gasto('2025-' + m + '-20', 'ocio', 'Salidas', ['05', '06', '07'].includes(m) ? 150000 : 20000);
  }
  L.gasto('2025-08-25', 'casa', 'Expensas', 200000);     // pendiente en el mes en curso
  L.gasto('2025-09-05', 'casa', 'Expensas', 200000);     // pendiente en un mes que todavía no empezó
  return { hoy: '2025-08-20', gastos: L.g };
}

/* ------------------------------------------------------------- pocos-meses */
function pocosMeses() {
  const L = libro(null); // sin autoFrom: las operaciones de Inversiones entran desde hoy
  L.ing('2026-03-01', 'otros', 'Freelance', 100000);
  L.ing('2026-03-25', 'sueldo', 'Sueldo', 900000);
  L.ing('2026-04-24', 'sueldo', 'Sueldo', 900000);
  L.gasto('2026-03-10', 'supermercado', 'Supermercado', 80000);
  L.gasto('2026-03-28', 'comida', 'Delivery', 20000);
  L.gasto('2026-04-26', 'casa', 'Alquiler', 200000);
  L.gasto('2026-05-02', 'supermercado', 'Supermercado', 90000);
  L.gasto('2026-05-21', 'tarjetas', 'Tarjeta', 100000); // pendiente
  const cartera = {
    version: 3,
    transactions: [
      { id: 't1', date: '2026-05-19', type: 'buy', ticker: 'SPY', qty: 1, priceArs: 50000, ccl: 1400 }, // antes de hoy: no entra
      { id: 't2', date: '2026-05-20', type: 'buy', ticker: 'SPY', qty: 1, priceArs: 50000, ccl: 1400 },
      { id: 't3', date: '2026-05-25', type: 'buy', ticker: 'QQQ', qty: 0.5, priceArs: 30000, ccl: 1400 } // pendiente
    ],
    crypto: [{ id: 'c1', date: '2026-05-20', type: 'sell', asset: 'BTC', qty: 0.0001, ars: 10000, cripto: 1400, ccl: null }]
  };
  return { hoy: '2026-05-20', gastos: L.g, cartera };
}

/* ------------------------------------------------------------------- vacio */
function vacio() {
  return { hoy: '2026-01-15', gastos: { version: 1, ingresos: [], egresos: [], autoFrom: '2025-01-01' } };
}

const ESCENARIOS = { completo, 'ahorro-mejora': ahorroMejora, 'sin-sueldos': sinSueldos, 'pocos-meses': pocosMeses, vacio };
fs.mkdirSync(SALIDA, { recursive: true });
for (const [nombre, f] of Object.entries(ESCENARIOS)) {
  fs.writeFileSync(path.join(SALIDA, nombre + '.json'), JSON.stringify(f(), null, 1) + '\n');
  console.log('listo: muestra/' + nombre + '.json');
}
