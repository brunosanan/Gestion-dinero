// Corre los cálculos de Inversiones de la versión web (web-legacy/js) sobre una cartera, una caché de
// precios y una fecha de "hoy" fijas, y guarda los resultados en JSON. Esos resultados ("golden") son
// contra lo que se comparan los cálculos en Rust (core/tests/golden_inversiones.rs).
//
// Uso:
//   node tools/golden/golden_inv.mjs                     regenera core/tests/golden_inv/ desde core/tests/muestra_inv/
//   node tools/golden/golden_inv.mjs --local             con tus datos: core/tests/local/cartera.json y la caché
//                                                        core/tests/local/mercado.json → core/tests/local/golden_inv.json
//   node tools/golden/golden_inv.mjs <escenario.json> <salida.json>
//
// El escenario está explicado en muestra_inv.mjs. No usa navegador ni red: carga los .js en un contexto
// aislado de Node, con stubs para lo que no interviene en los cálculos (archivos, almacenamiento, pantalla).

import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const RAIZ = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const JS = path.join(RAIZ, 'web-legacy', 'js');

// Los mismos archivos y en el mismo orden que index.html, solo los que hacen falta para Inversiones.
const ARCHIVOS = [
  'app.js', 'lib/format.js', 'lib/storage.js', 'lib/calc.js',
  'data/state.js', 'data/market.js', 'data/quotes.js', 'data/history.js',
  'model/cedears.js', 'model/bitcoin.js', 'model/returns.js', 'model/total.js', 'model/aportes.js', 'model/plan.js'
];

// Algunas cuentas viven en las pantallas y no se exportan: se publican con un agregado al final.
const VISTAS = [
  ['views/splits.js', 'App.views.splits = { init: init, paint: paint };', 'App.views.splits = { init: init, paint: paint, suggestions: suggestions };'],
  ['views/total.js', 'App.views.total = { paint: paint };', 'App.views.total = { paint: paint, paintChart: paintChart };'],
  ['views/bitcoin.js', 'App.views.bitcoin = { init: init, paint: paint, autofill: autofill };', 'App.views.bitcoin = { init: init, paint: paint, autofill: autofill, paintChart: paintChart };']
];

function cargar(hoy) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(hoy)) throw new Error('hoy inválido: ' + hoy);
  // Date con "ahora" fijo al mediodía de hoy (hora local): todayIso() y new Date() devuelven ese día.
  const Real = Date;
  const ahora = new Real(hoy + 'T12:00:00').getTime();
  class Fija extends Real {
    constructor(...a) { if (a.length) super(...a); else super(ahora); }
    static now() { return ahora; }
  }
  const ctx = { Date: Fija, Intl, Math, Number, String, Object, Array, JSON, Set, console, isFinite, isNaN };
  ctx.window = ctx;
  ctx.App = {};
  ctx.App.file = { register() {}, persist() {} };
  // Elementos de pantalla de mentira: guardan lo que se les escribe, para leer las notas de los gráficos.
  const elementos = {};
  const elemento = () => ({
    textContent: '', innerHTML: '', hidden: false, disabled: false, style: {},
    setAttribute() {}, getAttribute() { return null; }, addEventListener() {},
    classList: { add() {}, remove() {}, toggle() {} }
  });
  ctx.App.dom = {
    $: (id) => elementos[id] || (elementos[id] = elemento()),
    esc: (s) => String(s), setV() {}, delBtns: () => ''
  };
  ctx.App.chart = { drawLineChart(box, tip, pts) { box.pts = pts; } };
  vm.createContext(ctx);
  for (const f of ARCHIVOS) vm.runInContext(fs.readFileSync(path.join(JS, f), 'utf8'), ctx, { filename: f });
  for (const [f, de, a] of VISTAS) {
    const s = fs.readFileSync(path.join(JS, f), 'utf8');
    if (s.split(de).length !== 2) throw new Error(f + ' cambió: revisar el agregado');
    vm.runInContext(s.replace(de, a), ctx, { filename: f });
  }
  return { ctx, elementos };
}

// undefined → null, para que el JSON tenga todas las claves.
const n = (x) => (x === undefined ? null : x);
const info = (x) => (x ? { v: x.v, src: x.src, date: n(x.date), from: n(x.from) } : null);
const tir = (x) => (!x ? null : x.short ? { short: true, days: x.days } : { r: x.r, first: x.first });
const puntos = (pts) => pts.map((p) => ({ d: p.d, v: p.v, n: p.n }));

function calcular(esc) {
  const { ctx, elementos } = cargar(esc.hoy);
  const App = ctx.App;
  App.state.applyDoc(esc.cartera || {});
  const cache = App.market.cache;
  Object.assign(cache, esc.mercado || {});
  if (!cache.hist) cache.hist = {};
  Object.assign(App.quotes.manual, esc.manual || {});
  if (!App.quotes.manual.px) App.quotes.manual.px = {};

  const State = App.state, S = State.data, Q = App.quotes, C = App.calc, H = App.history;
  const B = App.bitcoin, T = App.total, irrOf = App.returns.irrOf, flows = App.cedears.cedearFlows;
  const hoy = App.format.todayIso();
  if (hoy !== esc.hoy) throw new Error('la fecha fija no tomó: ' + hoy);
  const tickers = State.tickers();

  const pos = C.calcPositions(S.tx, S.splits);
  const posiciones = {
    open: pos.open.map((p) => ({ ticker: p.ticker, qty: p.qty, costUsd: p.costUsd, costArs: p.costArs, avgUsd: p.avgUsd })),
    realizedUsd: pos.realizedUsd, bad: pos.bad
  };

  const pxDe = {};
  for (const t of tickers.concat(['IBIT', 'NVDA'])) pxDe[t] = info(Q.priceNow(t));
  const cotizaciones = { px: pxDe, ccl: info(Q.cclNowInfo()), btc: info(Q.btcNowInfo()), cripto: info(Q.criptoNowInfo()) };

  const s = App.cedears.summary();
  const cedears = {
    rows: s.rows.map((r) => ({
      ticker: r.p.ticker, px: r.px ? r.px.v : null, usd: n(r.valueUsd), ars: n(r.valueArs), pnl: n(r.pnl), pct: n(r.pct),
      tir: r.valueUsd != null ? tir(irrOf(flows(r.p.ticker), r.valueUsd)) : null
    })),
    value: s.value, valueArs: s.valueArs, costAll: s.costAll, costPriced: s.costPriced,
    tir: s.priced.length === s.rows.length ? tir(irrOf(flows(null), s.value)) : null
  };

  const cripto = {};
  for (const ref of ['cripto', 'ccl']) cripto[ref] = C.calcCrypto(S.crypto, (o) => Q.opRate(o, ref));

  const ibit = {};
  for (const ref of ['cripto', 'ccl']) {
    const d = B.ibitData(ref);
    ibit[ref] = d && {
      rows: d.rows.map((x) => ({ id: x.t.id, a: x.a, r: x.r, usd: x.usd, b: x.b, be: x.be })),
      qty: d.qty, cost: d.cost, eq: d.eq, realized: d.realized, missing: d.missing, approx: d.approx
    };
  }
  ibit.entry = B.ibitEntry();

  const libro = {}, refGuardada = S.cryptoRef;
  for (const ref of ['cripto', 'ccl']) {
    S.cryptoRef = ref;
    const x = B.btcBook();
    libro[ref] = {};
    for (const k of ['priceArs', 'unitUsd', 'dValue', 'dArs', 'iArs', 'iValue', 'iEqNow', 'has', 'open', 'value', 'valueArs',
      'qtyNow', 'costOk', 'cost', 'eqBasis', 'entry', 'realized']) libro[ref][k] = n(x[k]);
  }
  S.cryptoRef = refGuardada;

  const t = T.totalData();
  const has = t.items.length > 0;
  const total = {
    items: t.items.map((i) => ({ key: i.key, name: i.name, usd: i.usd, ars: i.ars, cost: n(i.cost), qty: n(i.qty) })),
    missing: t.missing, value: t.value, ars: t.ars, cost: t.cost, costAll: t.costAll, costOk: t.costOk,
    btcCostGap: t.btcCostGap, realized: t.realized, open: t.open,
    tir: has && !t.missing.length ? tir(irrOf(flows(null).concat(B.btcFlows()), t.value)) : null
  };
  const col = T.assetColors();
  const colores = {};
  for (const k of tickers.concat(['BTC', 'NVDA'])) colores[k] = col(k).color.replace('var(--', '').replace(')', '');
  const torta = T.pieSlices(T.totalData().items).map((i) => ({
    key: i.key, name: i.name, usd: i.usd, ars: i.ars, color: i.color.replace('var(--', '').replace(')', ''), members: n(i.members)
  }));

  const variacion = { cedears: {}, btc: null };
  for (const k of tickers) { const v = T.dayChangeCedear(k); variacion.cedears[k] = v && { pct: v.pct, px: v.px, when: v.when }; }
  const vb = T.dayChangeBtc();
  variacion.btc = vb && { pct: vb.pct, px: n(vb.px), when: vb.when };

  const historicos = {};
  for (const k of tickers) { const h = H.histSeries(k); historicos[k] = h && { est: h.est, s: h.s }; }
  const ajustes = S.tx.map((x) => H.adjMult(x.ticker, x.date)).concat(S.splits.map((x) => H.adjMult(x.ticker, x.date)));

  const A = H.cedearPts(), Bp = H.btcCclPts();
  const evolucion = {
    cedears: { pts: puntos(A.pts), noHist: n(A.noHist), est: n(A.est), err: A.err },
    btcCcl: { pts: puntos(Bp.pts), err: Bp.err },
    nota: H.estNote(A.est)
  };
  // Los gráficos de Total y de Bitcoin (sus cuentas están en las pantallas).
  App.views.total.paintChart();
  const ct = elementos['t-chart'];
  evolucion.total = { pts: ct.pts ? puntos(ct.pts) : null, nota: elementos['t-chart-note'].textContent };
  ct.pts = null;
  evolucion.bitcoin = {};
  for (const ref of ['cripto', 'ccl']) {
    S.cryptoRef = ref;
    App.views.bitcoin.paintChart();
    const cb = elementos['c-chart'];
    evolucion.bitcoin[ref] = { pts: cb.pts ? puntos(cb.pts) : null, nota: elementos['c-chart-note'].textContent };
    cb.pts = null;
  }
  S.cryptoRef = refGuardada;

  const ap = App.aportes.aportesData();
  const aportes = { months: ap.months, assets: ap.assets, totals: n(ap.totals) };

  const P = App.plan;
  const planes = (esc.planes || []).map((p) => {
    const targets = p.targets || S.targets, mins = p.mins || S.minBuy, via = p.via || S.btcVia;
    const G = P.planGroups(targets);
    const r = P.computePlan({ groups: G, targets, mins, ars: p.ars, via });
    return {
      grupos: { vals: G.vals, keys: G.keys },
      res: r.error ? { error: r.error } : { rows: r.rows, used: r.used, left: r.left }
    };
  });

  const sugerencias = App.views.splits.suggestions();

  return {
    hoy, posiciones, cotizaciones, cedears, cripto, ibit, libro, total, colores, torta, variacion,
    historicos, ajustes, evolucion, aportes, planes, sugerencias,
    btcFrom: State.btcFrom()
  };
}

function escribir(salida, datos) {
  fs.mkdirSync(path.dirname(salida), { recursive: true });
  fs.writeFileSync(salida, JSON.stringify(datos, null, 1) + '\n');
}

const args = process.argv.slice(2);
if (args.length === 1 && args[0] === '--local') {
  const local = path.join(RAIZ, 'core', 'tests', 'local');
  const leer = (f) => JSON.parse(fs.readFileSync(path.join(local, f), 'utf8'));
  const m = leer('mercado.json');
  escribir(path.join(local, 'golden_inv.json'), calcular({ hoy: m.hoy, cartera: leer('cartera.json'), mercado: m.mercado, manual: m.manual, planes: m.planes }));
  console.log('listo: core/tests/local/golden_inv.json (hoy = ' + m.hoy + ')');
} else if (args.length === 2) {
  escribir(args[1], calcular(JSON.parse(fs.readFileSync(args[0], 'utf8'))));
  console.log('listo: ' + args[1]);
} else if (args.length === 0) {
  const muestra = path.join(RAIZ, 'core', 'tests', 'muestra_inv');
  const golden = path.join(RAIZ, 'core', 'tests', 'golden_inv');
  const nombres = fs.readdirSync(muestra).filter((f) => f.endsWith('.json')).sort();
  for (const f of nombres) {
    escribir(path.join(golden, f), calcular(JSON.parse(fs.readFileSync(path.join(muestra, f), 'utf8'))));
    console.log('listo: golden_inv/' + f);
  }
} else {
  console.error('uso: node tools/golden/golden_inv.mjs [--local | <escenario.json> <salida.json>]');
  process.exit(2);
}
