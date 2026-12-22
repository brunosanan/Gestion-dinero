// Corre los cálculos de Gastos de la versión web (web-legacy/js) sobre unos datos y una fecha de "hoy"
// fija, y guarda los resultados en JSON. Esos resultados ("golden") son contra lo que se comparan los
// cálculos en Rust (core/tests/golden_gastos.rs).
//
// Uso:
//   node tools/golden/golden.mjs                         regenera core/tests/golden/ desde core/tests/muestra/
//   node tools/golden/golden.mjs --local                 con tus datos: core/tests/local/{gastos,cartera}.json
//                                                        → core/tests/local/golden.json (hoy = la fecha del día)
//   node tools/golden/golden.mjs <escenario.json> <salida.json>
//
// Un escenario es { "hoy": "AAAA-MM-DD", "gastos": <gastos.json>, "cartera": <cartera.json> }.
// No usa navegador: carga los .js en un contexto aislado de Node, con stubs mínimos para lo que no
// interviene en los cálculos (archivos, almacenamiento, pantalla).

import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const RAIZ = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const JS = path.join(RAIZ, 'web-legacy', 'js');

// Los mismos archivos y en el mismo orden que index.html, solo los que hacen falta para Gastos.
const ARCHIVOS = [
  'app.js', 'lib/format.js', 'lib/storage.js', 'lib/calc.js',
  'data/state.js', 'data/gastos.js', 'model/gastos.js', 'model/mejoras.js'
];

// Cambios acordados respecto de la web (docs/PLAN.md, "Diferencias con la web"). Se aplican al
// código JS antes de correrlo, así los resultados reflejan lo que tiene que hacer la app nueva.
const CAMBIOS = [
  {
    archivo: 'model/mejoras.js',
    motivo: 'F2-1: "Este mes" también compara con los meses cerrados sin gastos',
    de: 'r.m < BM.current && r.gasto > 0 && r.to',
    a: 'r.m < BM.current && r.to'
  },
  {
    archivo: 'model/gastos.js',
    motivo: 'Sugerencias sin repetir: dos descripciones que solo cambian en tildes o espacios cuentan como una',
    de: 'var k = m.desc.trim().toLowerCase();',
    a: "var k = m.desc.trim().split(/\\s+/).join(' ').toLowerCase().normalize('NFD').replace(/[\\u0300-\\u036f]/g, '');"
  }
];

function fuente(archivo) {
  let s = fs.readFileSync(path.join(JS, archivo), 'utf8');
  for (const c of CAMBIOS.filter((c) => c.archivo === archivo)) {
    if (s.split(c.de).length !== 2) throw new Error(archivo + ' cambió: no se puede aplicar "' + c.motivo + '"');
    s = s.replace(c.de, c.a);
  }
  return s;
}

function cargar(hoy) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(hoy)) throw new Error('hoy inválido: ' + hoy);
  // Date con "ahora" fijo al mediodía de hoy (hora local): todayIso() y new Date() devuelven ese día.
  const Real = Date;
  const ahora = new Real(hoy + 'T12:00:00').getTime();
  class Fija extends Real {
    constructor(...a) { if (a.length) super(...a); else super(ahora); }
    static now() { return ahora; }
  }
  const ctx = { Date: Fija, Intl, Math, Number, String, Object, Array, JSON, console, isFinite, isNaN };
  ctx.window = ctx;
  ctx.App = {};
  ctx.App.file = { register() {}, persist() {} };
  vm.createContext(ctx);
  for (const f of ARCHIVOS) vm.runInContext(fuente(f), ctx, { filename: f });
  // Las funciones del detalle de un mes viven en views/gastos.js y no se exportan: se cargan con un
  // agregado al final que las publica. Las que usan la pantalla no se llaman.
  const vista = fs.readFileSync(path.join(JS, 'views/gastos.js'), 'utf8')
    .replace('App.views.gastos = { init: init, paint: paint };',
      'App.views.gastos = { init: init, paint: paint, previous: previous, catRows: catRows };');
  if (!vista.includes('catRows: catRows')) throw new Error('views/gastos.js cambió: revisar el agregado');
  ctx.App.dom = { $: () => null, esc: (s) => s, setV() {} };
  vm.runInContext(vista, ctx, { filename: 'views/gastos.js' });
  return ctx;
}

// Lo que se compara de un movimiento.
const mov = (m) => ({ id: m.id, date: m.date, type: m.type, desc: m.desc, amount: m.amount, cat: m.cat ?? null, calc: m.calc ?? null, auto: m.auto ?? null });
const mes = (r) => r && r.m;

function calcular(esc) {
  const ctx = cargar(esc.hoy);
  const App = ctx.App;
  App.state.applyDoc(esc.cartera || {});
  App.gastosData.applyDoc(esc.gastos || {});
  const M = App.gastos, F = App.format, V = App.views.gastos;
  const hoy = F.todayIso();
  if (hoy !== esc.hoy) throw new Error('la fecha fija no tomó: ' + hoy);

  const BM = M.byMonth();
  const P = BM.P;
  const fila = (r) => ({
    m: r.m, from: r.from, to: r.to, salary: r.salary,
    ingresos: r.ingresos, egresos: r.egresos, balance: r.balance,
    gasto: r.gasto, inversion: r.inversion, impuesto: r.impuesto, liquidos: r.liquidos,
    // En el orden en que aparecen: el desempate de los ordenamientos depende de eso.
    cats: Object.keys(r.cats).map((k) => [k, r.cats[k]]),
    gastos: r.gastos.map((m) => m.id)
  });

  // Detalle de cada mes, con las mismas cuentas que monthDetail() en views/gastos.js.
  const detalle = BM.months.map((r) => {
    const prev = V.previous(BM, r), n = prev.length;
    const avgGasto = n ? prev.reduce((a, p) => a + p.gasto, 0) / n : 0;
    const last = r.gastos.reduce((a, m) => (m.date > a ? m.date : a), hoy);
    const end = r.to || last;
    const days = Math.round(F.daysBetween(r.from, end < r.from ? r.from : end)) + 1;
    const saved = r.liquidos > 0 ? (r.liquidos - r.gasto) / r.liquidos : null;
    const big = r.gastos.slice().sort((a, b) => b.amount - a.amount).slice(0, 5).map((m) => m.id);
    return {
      m: r.m, previos: prev.map(mes), promedio_gasto: avgGasto, dias: days, por_dia: r.gasto / days,
      hasta: end, te_quedo: saved, mas_grandes: big,
      cats: V.catRows(BM, r).map((c) => ({ k: c.k, v: c.v, avg: c.avg, count: c.count }))
    };
  });

  // Barras del gráfico: gastos de cada mes (clave AAAA-MM) del año en curso y del anterior.
  const anio = Number(BM.current.slice(0, 4));
  const valores = (y) => Array.from({ length: 12 }, (_, i) => { const r = BM.byM[y + '-' + String(i + 1).padStart(2, '0')]; return r ? r.gasto : 0; });

  const A = App.mejoras.analyze();
  const mejoras = !A.ok ? { ok: false, months: A.months, need: A.need } : {
    ok: true, win: A.win.map(mes), recent: A.recent.map(mes), base: A.base.map(mes), byIncome: A.byIncome,
    gasto: A.gasto, liquidos: A.liquidos, avg: A.avg, avgRecent: A.avgRecent, avgBase: A.avgBase,
    save: A.save, saveRecent: A.saveRecent, saveBase: A.saveBase, red: A.red.map(mes),
    cats: A.cats.map((c) => ({
      k: c.k, series: c.series, total: c.total, avg: c.avg, share: c.share, incomeShare: c.incomeShare,
      before: c.before, now: c.now, avgRecent: c.avgRecent, avgBase: c.avgBase, count: c.count,
      peak: c.peak, recentTop: c.recentTop
    })),
    tips: A.tips.map((t) => {
      const o = { kind: t.kind, impact: t.impact };
      if (t.kind === 'up') o.k = t.k;
      if (t.kind === 'save') { o.from = t.from; o.to = t.to; }
      if (t.kind === 'small') { o.count = t.count; o.total = t.total; o.perMonth = t.perMonth; o.limit = t.limit; o.top = t.top; }
      if (t.kind === 'red') o.months = t.months.map(mes);
      if (t.kind === 'peak') { o.cats = t.cats.map((c) => c.k); o.perMonth = t.perMonth; }
      if (t.kind === 'cards') o.k = t.cat.k;
      return o;
    }),
    better: A.better.map((b) => (b.k === 'save' ? { k: 'save', from: b.from, to: b.to } : { k: b.k, saved: b.saved }))
  };

  const T = App.mejoras.thisMonth();
  const esteMes = !T.ok ? { ok: false } : {
    ok: true, m: T.m, from: T.from, end: T.end, estimated: T.estimated, day: T.day, left: T.left,
    prev: T.prev.map(mes), spent: T.spent, pending: T.pending, pace: T.pace, normal: T.normal,
    daily: T.daily, bills: T.bills, billsDue: T.billsDue, need: T.need, needMax: T.needMax,
    have: T.have, perDay: T.perDay, usualPerDay: T.usualPerDay
  };

  return {
    hoy,
    balances: M.balances(),
    ingresos: M.sorted('ingresos').map(mov),
    egresos: M.sorted('egresos').map(mov),
    pendientes: M.pending().map(mov),
    descripciones: { ingresos: M.descriptions('ingresos'), egresos: M.descriptions('egresos') },
    periodos: P.starts,
    mes_de: Object.fromEntries([...new Set(M.all('ingresos').concat(M.all('egresos')).map((m) => m.date).concat([hoy]))].sort().map((d) => [d, P.of(d)])),
    actual: BM.current,
    meses: BM.months.map(fila),
    detalle,
    grafico: { anio, este: valores(anio), anterior: valores(anio - 1) },
    mejoras,
    este_mes: esteMes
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
  const d = new Date();
  const hoy = d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0');
  escribir(path.join(local, 'golden.json'), calcular({ hoy, gastos: leer('gastos.json'), cartera: leer('cartera.json') }));
  console.log('listo: core/tests/local/golden.json (hoy = ' + hoy + ')');
} else if (args.length === 2) {
  escribir(args[1], calcular(JSON.parse(fs.readFileSync(args[0], 'utf8'))));
  console.log('listo: ' + args[1]);
} else if (args.length === 0) {
  const muestra = path.join(RAIZ, 'core', 'tests', 'muestra');
  const golden = path.join(RAIZ, 'core', 'tests', 'golden');
  const nombres = fs.readdirSync(muestra).filter((f) => f.endsWith('.json')).sort();
  for (const f of nombres) {
    escribir(path.join(golden, f), calcular(JSON.parse(fs.readFileSync(path.join(muestra, f), 'utf8'))));
    console.log('listo: golden/' + f);
  }
} else {
  console.error('uso: node tools/golden/golden.mjs [<escenario.json> <salida.json>]');
  process.exit(2);
}
