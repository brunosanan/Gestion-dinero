// Arma la muestra sintética de Inversiones: core/tests/muestra_inv/*.json.
// Son datos y precios inventados, pensados para pasar por todos los casos de los cálculos. Cada
// escenario tiene su "hoy" fijo y su caché de precios (con el mismo formato que guarda la web).
// Después de cambiarla, regenerar los resultados de la web:
//
//   node tools/golden/muestra_inv.mjs && node tools/golden/golden_inv.mjs
//
// Un escenario es { hoy, cartera, mercado, manual, planes }:
//   cartera  un cartera.json (version 3)
//   mercado  la caché de precios de la web (App.market.cache)
//   manual   los valores escritos a mano ({ px: {TICKER: precio}, ccl, btc, cripto })
//   planes   montos (y opcionalmente objetivos, mínimos y forma de comprar BTC) para "¿Qué compro?"
//
// Escenarios:
//   completo   de todo: compras y ventas, una venta de más, un split con la serie sin ajustar y otro
//              con la serie ajustada, un salto que parece split (sugerencia) y otro descartado, una
//              devaluación que no es split, GLD/SLV/IBIT sin histórico (estimados), un precio a mano,
//              BTC directo con y sin CCL, metas que cambian, objetivos y mínimos
//   en-ccl     BTC medido con CCL y comprado directo; sin precios en vivo; CCL y BTC escritos a mano;
//              un CEDEAR sin ningún precio (el plan no se puede calcular)
//   reciente   la primera compra hace menos de 3 meses (la TIR no se anualiza) y un solo día de datos
//   vacio      nada cargado

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const RAIZ = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const SALIDA = path.join(RAIZ, 'core', 'tests', 'muestra_inv');

// 'AAAA-MM-DD' + n días.
function dia(iso, n) {
  const d = new Date(iso + 'T00:00:00Z');
  d.setUTCDate(d.getUTCDate() + n);
  return d.toISOString().slice(0, 10);
}
const habil = (iso) => { const w = new Date(iso + 'T00:00:00Z').getUTCDay(); return w !== 0 && w !== 6; };
function dias(desde, hasta, soloHabiles) {
  const out = [];
  for (let d = desde; d <= hasta; d = dia(d, 1)) if (!soloHabiles || habil(d)) out.push(d);
  return out;
}

// Números pseudoaleatorios fijos (siempre la misma muestra).
function azar(semilla) {
  let s = semilla >>> 0;
  return () => { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return s / 4294967296; };
}
const r2 = (x) => Math.round(x * 100) / 100;

// Camino de precios: v0 en `desde`, con una tendencia diaria y algo de ruido. saltos: { fecha: multiplicador }.
function camino(fechas, v0, tendencia, ruido, semilla, saltos = {}) {
  const rnd = azar(semilla);
  let v = v0;
  return fechas.map((d, i) => {
    if (i > 0) v *= 1 + tendencia + (rnd() - 0.5) * ruido;
    if (saltos[d]) v *= saltos[d];
    return [d, v];
  });
}
const valorEn = (serie, d) => { let x = null; for (const p of serie) { if (p[0] <= d) x = p[1]; else break; } return x; };

// Un precio en pesos de un CEDEAR = precio en dólares × CCL del día.
function enPesos(usd, ccl) { return usd.map(([d, v]) => [d, r2(v * valorEn(ccl, d))]); }

const AT = (hoy) => new Date(hoy + 'T11:00:00').getTime();

/* ---------------------------------------------------------------- completo */
function completo() {
  const hoy = '2026-03-18', ayer = dia(hoy, -1), at = AT(hoy);
  const habiles = dias('2025-01-02', ayer, true);
  // CCL con una devaluación de un día (no es un split: los CEDEARs suben lo mismo en pesos).
  const ccl = camino(habiles, 1150, 0.0007, 0.01, 1, { '2025-04-14': 1.3 }).map(([d, v]) => [d, r2(v)]);
  const usd = {
    SPY: camino(habiles, 25, 0.0006, 0.02, 2),
    QQQ: camino(habiles, 18, 0.0007, 0.025, 3),
    // AAPL: split 1 → 2 el 15/9; la serie viene SIN ajustar (se ve el salto). Está registrado.
    AAPL: camino(habiles, 12, 0.0004, 0.02, 4, { '2025-09-15': 0.5 }),
    // MSFT: split 1 → 3 el 3/11; la serie viene AJUSTADA (no se ve el salto). Está registrado.
    MSFT: camino(habiles, 9, 0.0005, 0.02, 5),
    // KO: salto 1 → 2 el 7/7 (sugerencia) y 3 → 1 el 2/2/2026 (descartado).
    KO: camino(habiles, 6, 0.0002, 0.015, 6, { '2025-07-07': 0.5, '2026-02-02': 3 })
  };
  const hist = {};
  for (const t of Object.keys(usd)) hist[t] = { at, s: enPesos(usd[t], ccl) };
  for (const t of ['GLD', 'SLV', 'IBIT']) hist[t] = { at, s: [], none: true };

  const todos = dias('2024-12-01', ayer, false);
  const btc = camino(todos, 95000, 0.0005, 0.04, 7).map(([d, v]) => [d, r2(v)]);
  const cripto = camino(todos, 1180, 0.0007, 0.012, 8, { '2025-04-14': 1.28 }).map(([d, v]) => [d, r2(v)]);
  const gold = camino(dias('2025-02-03', ayer, false), 2800, 0.0008, 0.012, 9).map(([d, v]) => [d, r2(v)]);

  const ultimo = (s) => s[s.length - 1][1];
  const cclHoy = r2(ultimo(ccl) * 1.004);
  const vivo = (t) => r2(ultimo(usd[t]) * 1.01 * cclHoy);
  const mercado = {
    ccl: { at, s: ccl },
    cclNow: { at, v: cclHoy, date: hoy },
    // KO no figura en vivo (se usa el último cierre); QQQ figura sin variación (se calcula con el histórico).
    live: {
      at,
      map: { SPY: vivo('SPY'), QQQ: vivo('QQQ'), AAPL: vivo('AAPL'), MSFT: vivo('MSFT'), GLD: 52000, IBIT: 61000, ZZZ: 100 },
      pct: { SPY: 1.25, AAPL: -0.8, MSFT: 0, GLD: 0.4, IBIT: -2.1 }
    },
    hist,
    btcNow: { at, v: r2(ultimo(btc) * 1.003), from: 'Binance' },
    btc: { at, from: '2024-12-20', s: btc.filter(([d]) => d >= '2024-12-13') },
    cripto: { at, s: cripto },
    criptoNow: { at, v: r2(ultimo(cripto) * 1.002), date: hoy },
    btc24: { at, pct: -1.7 },
    gold: { at, from: '2025-02-10', s: gold }
  };

  const px = (t, d) => r2(valorEn(hist[t].s, d));
  const cl = (d) => valorEn(ccl, d);
  let n = 0;
  const op = (date, type, ticker, qty, priceArs, c) => ({ id: 'x' + ++n, date, type, ticker, qty, priceArs, ccl: c ?? cl(date) });
  const transactions = [
    op('2025-01-06', 'buy', 'SPY', 10, px('SPY', '2025-01-06')),
    op('2025-01-06', 'buy', 'QQQ', 8, px('QQQ', '2025-01-06')),
    op('2025-02-10', 'buy', 'AAPL', 20, px('AAPL', '2025-02-10')),
    op('2025-02-10', 'buy', 'GLD', 3, 38000, 1210),
    op('2025-03-03', 'buy', 'KO', 15, px('KO', '2025-03-03')),
    op('2025-03-03', 'buy', 'MSFT', 6, r2(px('MSFT', '2025-03-03') * 3)),  // precio real, antes del split
    op('2025-04-07', 'buy', 'SPY', 5, px('SPY', '2025-04-07')),
    op('2025-04-15', 'buy', 'SLV', 10, 21000, 1520),
    op('2025-05-05', 'buy', 'IBIT', 4, 48000, 1500),
    op('2025-06-02', 'sell', 'QQQ', 3, px('QQQ', '2025-06-02')),
    // Venta de más: se ignora y se marca.
    op('2025-06-02', 'sell', 'KO', 50, px('KO', '2025-06-02')),
    op('2025-08-04', 'buy', 'IBIT', 6, 50500, 1640),
    op('2025-10-06', 'buy', 'AAPL', 10, px('AAPL', '2025-10-06')),
    op('2025-12-01', 'sell', 'IBIT', 2, 57000, 1700),
    op('2026-01-12', 'buy', 'SPY', 4, px('SPY', '2026-01-12')),
    op('2026-01-12', 'buy', 'GLD', 2, 49000, 1760),
    // Se vende todo QQQ: queda fuera de las posiciones abiertas.
    op('2026-02-09', 'sell', 'QQQ', 5, px('QQQ', '2026-02-09')),
    op('2026-03-02', 'buy', 'ZZZ', 1, 90, 1800)
  ];
  const cartera = {
    version: 3,
    transactions,
    splits: [
      { id: 's1', ticker: 'AAPL', date: '2025-09-15', factor: 2 },
      { id: 's2', ticker: 'MSFT', date: '2025-11-03', factor: 3 },
      { id: 's3', ticker: 'IBIT', date: '2025-10-01', factor: 2 }
    ],
    dismissed: [{ ticker: 'KO', date: '2026-02-02' }],
    crypto: [
      // Antes del CCL histórico y sin CCL propio: no se puede medir en CCL.
      { id: 'c1', date: '2024-12-20', type: 'buy', asset: 'BTC', qty: 0.002, ars: 230000, cripto: 1190, ccl: null },
      { id: 'c2', date: '2025-03-10', type: 'buy', asset: 'BTC', qty: 0.0035, ars: 420000, cripto: 1230, ccl: 1235 },
      { id: 'c3', date: '2025-06-01', type: 'buy', asset: 'BTC', qty: 0.001, ars: 140000, cripto: 1500, ccl: null },
      { id: 'c4', date: '2025-10-01', type: 'sell', asset: 'BTC', qty: 0.0015, ars: 260000, cripto: 1650, ccl: 1660 },
      // Venta de más: se ignora y se marca.
      { id: 'c5', date: '2025-11-03', type: 'sell', asset: 'BTC', qty: 1, ars: 999000, cripto: 1700, ccl: 1710 },
      { id: 'c6', date: '2026-02-16', type: 'buy', asset: 'BTC', qty: 0.0008, ars: 125000, cripto: 1790, ccl: 1800 }
    ],
    cryptoRef: 'cripto',
    goals: [{ from: '2025-01', usd: 500 }, { from: '2025-09', usd: 700 }, { from: '2026-02', usd: 0 }],
    targets: { SPY: 50, QQQ: 15, BTC: 15, GLD: 12.5, SLV: 7.5 },
    btcVia: 'IBIT',
    minBuy: { SPY: 2, BTC: 1 }
  };
  const planes = [
    { ars: 2500000 },
    { ars: 400000 },
    { ars: 0 },
    // Mínimos más caros que el monto.
    { ars: 150000 },
    // BTC directo: el mínimo de BTC es en pesos y se lleva lo que sobra.
    { ars: 3000000, via: 'BTC', mins: { SPY: 1, BTC: 150000 } },
    // Objetivos que no suman 100.
    { ars: 1000000, targets: { SPY: 60, QQQ: 20 } },
    // Sin objetivos.
    { ars: 1000000, targets: {} },
    // Un objetivo de algo que no tenés y que no tiene precio.
    { ars: 1000000, targets: { SPY: 80, NVDA: 20 } }
  ];
  return { hoy, cartera, mercado, manual: { px: { SLV: 27500 }, ccl: null, btc: null, cripto: null }, planes };
}

/* ---------------------------------------------------------------- en-ccl */
function enCcl() {
  const hoy = '2026-03-18', ayer = dia(hoy, -1), at = AT(hoy);
  const habiles = dias('2025-06-02', ayer, true);
  const ccl = camino(habiles, 1300, 0.0006, 0.01, 11).map(([d, v]) => [d, r2(v)]);
  const usd = { SPY: camino(habiles, 27, 0.0006, 0.02, 12), QQQ: camino(habiles, 20, 0.0005, 0.02, 13) };
  const hist = {};
  for (const t of Object.keys(usd)) hist[t] = { at, s: enPesos(usd[t], ccl) };
  // GLD sin histórico y sin la serie del oro: no se puede estimar.
  hist.GLD = { at, s: [], none: true };
  const todos = dias('2025-05-20', ayer, false);
  const btc = camino(todos, 100000, 0.0004, 0.035, 14).map(([d, v]) => [d, r2(v)]);
  const cripto = camino(todos, 1320, 0.0006, 0.01, 15).map(([d, v]) => [d, r2(v)]);
  const mercado = {
    ccl: { at, s: ccl }, cclNow: null, live: null, hist,
    btcNow: null, btc: { at, from: '2025-06-03', s: btc.filter(([d]) => d >= '2025-05-27') },
    cripto: { at, s: cripto }, criptoNow: null, btc24: null, gold: null
  };
  const px = (t, d) => r2(valorEn(hist[t].s, d));
  const cl = (d) => valorEn(ccl, d);
  const cartera = {
    version: 3,
    transactions: [
      { id: 'x1', date: '2025-06-03', type: 'buy', ticker: 'SPY', qty: 12, priceArs: px('SPY', '2025-06-03'), ccl: cl('2025-06-03') },
      { id: 'x2', date: '2025-07-01', type: 'buy', ticker: 'QQQ', qty: 6, priceArs: px('QQQ', '2025-07-01'), ccl: cl('2025-07-01') },
      { id: 'x3', date: '2025-08-01', type: 'buy', ticker: 'GLD', qty: 2, priceArs: 40000, ccl: cl('2025-08-01') },
      { id: 'x4', date: '2025-11-03', type: 'sell', ticker: 'SPY', qty: 4, priceArs: px('SPY', '2025-11-03'), ccl: cl('2025-11-03') }
    ],
    crypto: [
      { id: 'c1', date: '2025-06-03', type: 'buy', asset: 'BTC', qty: 0.004, ars: 560000, cripto: 1340, ccl: null },
      { id: 'c2', date: '2025-09-01', type: 'buy', asset: 'BTC', qty: 0.002, ars: 300000, cripto: 1400, ccl: 1395 },
      { id: 'c3', date: '2026-01-05', type: 'sell', asset: 'BTC', qty: 0.001, ars: 175000, cripto: 1480, ccl: 1470 }
    ],
    cryptoRef: 'ccl',
    goals: [{ from: '2025-06', usd: 400 }],
    targets: { SPY: 55, QQQ: 25, BTC: 20 },
    btcVia: 'BTC',
    minBuy: { BTC: 50000 }
  };
  const planes = [
    // GLD no tiene precio de hoy: no se puede calcular.
    { ars: 1000000 },
    // Sin GLD en los objetivos tampoco: total.missing no está vacío.
    { ars: 1000000, targets: { SPY: 70, BTC: 30 } }
  ];
  return { hoy, cartera, mercado, manual: { px: {}, ccl: 1490, btc: 98000, cripto: null }, planes };
}

/* ---------------------------------------------------------------- reciente */
function reciente() {
  const hoy = '2026-05-20', at = AT(hoy);
  const mercado = {
    ccl: { at, s: [['2026-05-19', 1600]] },
    cclNow: { at, v: 1610, date: hoy },
    live: { at, map: { SPY: 52000 }, pct: {} },
    hist: { SPY: { at, s: [['2026-04-30', 48000], ['2026-05-19', 51000]] } },
    btcNow: { at, v: 104000, from: 'CoinGecko' },
    btc: { at, from: '2026-04-15', s: [['2026-05-18', 103000], ['2026-05-19', 103500]] },
    cripto: { at, s: [['2026-05-19', 1620]] },
    criptoNow: { at, v: 1625, date: hoy },
    btc24: null,
    gold: null
  };
  const cartera = {
    version: 3,
    transactions: [{ id: 'x1', date: '2026-04-30', type: 'buy', ticker: 'SPY', qty: 3, priceArs: 48000, ccl: 1580 }],
    crypto: [{ id: 'c1', date: '2026-04-15', type: 'buy', asset: 'BTC', qty: 0.001, ars: 160000, cripto: 1590, ccl: null }],
    cryptoRef: 'cripto',
    targets: { SPY: 70, BTC: 30 },
    btcVia: 'BTC'
  };
  return { hoy, cartera, mercado, manual: { px: {}, ccl: null, btc: null, cripto: null }, planes: [{ ars: 300000 }] };
}

/* ---------------------------------------------------------------- vacio */
function vacio() {
  return {
    hoy: '2026-03-18', cartera: { version: 3 },
    mercado: { ccl: null, cclNow: null, live: null, hist: {}, btcNow: null, btc: null, cripto: null, criptoNow: null, btc24: null, gold: null },
    manual: { px: {}, ccl: null, btc: null, cripto: null }, planes: [{ ars: 100000 }]
  };
}

fs.mkdirSync(SALIDA, { recursive: true });
for (const [nombre, f] of [['completo', completo], ['en-ccl', enCcl], ['reciente', reciente], ['vacio', vacio]]) {
  fs.writeFileSync(path.join(SALIDA, nombre + '.json'), JSON.stringify(f()) + '\n');
  console.log('listo: muestra_inv/' + nombre + '.json');
}
