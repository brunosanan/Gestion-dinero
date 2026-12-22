/* Pestaña Mejoras: en qué estás gastando de más en los últimos 12 meses.

   Se miran los últimos 12 meses cerrados del resumen (de sueldo a sueldo, sin el mes en curso) y se
   comparan los últimos 3 con los anteriores. Las comparaciones usan el PORCENTAJE DE LO QUE COBRÁS
   (sueldo, ganancias y otros ingresos) que se fue en cada categoría, no los pesos: así la inflación
   no hace parecer que todo sube, y una categoría que desaparece (por ejemplo, terminar de pagar una
   deuda) no infla a las demás. Los montos de "cuánto ahorrarías" son por mes, a valores de hoy. */
(function (App) {
  var M = App.gastos;
  var WINDOW = 12, RECENT = 3;
  // Lo que se paga sin elegir en el momento: no cuenta como "gasto chico".
  var NOT_SMALL = { tarjetas: 1, deudas: 1, casa: 1 };
  // Una categoría "subió" si ahora se lleva al menos 1,5 puntos más de lo que cobrás y un 25% más que antes.
  var UP_POINTS = 0.015, UP_RATIO = 1.25;

  var sumOf = function (rows, f) { return rows.reduce(function (a, r) { return a + f(r); }, 0); };
  var part = function (x, whole) { return whole > 0 ? x / whole : 0; };

  function analyze() {
    var BM = M.byMonth();
    var win = BM.months.filter(function (r) { return r.m < BM.current; }).slice(0, WINDOW).reverse(); // del más viejo al más nuevo
    if (win.length < RECENT + 1) return { ok: false, months: win.length, need: RECENT + 1 };
    var recent = win.slice(-RECENT), base = win.slice(0, -RECENT), n = win.length;
    var G = function (r) { return r.gasto; }, I = function (r) { return r.liquidos; };
    var gasto = sumOf(win, G), liquidos = sumOf(win, I);
    var gR = sumOf(recent, G), gB = sumOf(base, G), lR = sumOf(recent, I), lB = sumOf(base, I);
    // Contra qué se compara: lo cobrado; si en algún tramo no hay ingresos cargados, el total de gastos.
    var byIncome = lR > 0 && lB > 0, refR = byIncome ? lR : gR, refB = byIncome ? lB : gB;
    var incomeRecent = refR / recent.length;

    // Categorías, de la que más se llevó a la que menos.
    var keys = {};
    win.forEach(function (r) { Object.keys(r.cats).forEach(function (k) { keys[k] = 1; }); });
    var cats = Object.keys(keys).map(function (k) {
      var val = function (r) { return r.cats[k] || 0; };
      var series = win.map(val), total = sumOf(win, val), cR = sumOf(recent, val), cB = sumOf(base, val);
      var peakI = series.indexOf(Math.max.apply(null, series));
      var rs = series.slice(-RECENT), topR = rs.indexOf(Math.max.apply(null, rs));
      return {
        k: k, series: series, total: total, avg: total / n, share: part(total, gasto), incomeShare: part(total, liquidos),
        before: part(cB, refB), now: part(cR, refR), avgRecent: cR / recent.length, avgBase: cB / base.length,
        count: win.reduce(function (a, r) { return a + r.gastos.filter(function (m) { return (m.cat || '') === k; }).length; }, 0),
        peak: { m: win[peakI].m, v: series[peakI] },
        // El mes que más pesó de los últimos 3, por si una sola compra explica la suba.
        recentTop: { m: recent[topR].m, v: rs[topR], part: part(rs[topR], cR) }
      };
    }).sort(function (a, b) { return b.total - a.total; });

    var tips = [], better = [], monthlyIncome = liquidos / n;

    // 1) Categorías que se llevan cada vez más de lo que cobrás.
    cats.forEach(function (c) {
      var diff = c.now - c.before;
      if (c.k === 'tarjetas') return;
      if (diff >= UP_POINTS && c.now >= c.before * UP_RATIO) tips.push({ kind: 'up', k: c.k, impact: diff * incomeRecent, cat: c });
      else if (-diff >= UP_POINTS && c.now <= c.before / UP_RATIO) better.push({ k: c.k, saved: -diff * incomeRecent, cat: c });
    });
    var upKeys = tips.map(function (t) { return t.k; });

    // 2) Ahorrás menos que antes (o más: va a lo que mejoraste).
    var saveR = lR > 0 ? 1 - gR / lR : null, saveB = lB > 0 ? 1 - gB / lB : null;
    if (saveR !== null && saveB !== null) {
      if (saveB - saveR >= 0.05) tips.push({ kind: 'save', impact: (saveB - saveR) * lR / recent.length, from: saveB, to: saveR });
      else if (saveR - saveB >= 0.05) better.push({ k: 'save', from: saveB, to: saveR });
    }

    // 3) Gastos chicos que suman: los de menos del 2% de lo que cobrás por mes.
    if (monthlyIncome > 0) {
      var limit = monthlyIncome * 0.02, small = [], byCat = {};
      win.forEach(function (r) {
        r.gastos.forEach(function (m) {
          if (NOT_SMALL[m.cat] || m.amount >= limit) return;
          small.push(m); byCat[m.cat || ''] = (byCat[m.cat || ''] || 0) + m.amount;
        });
      });
      var smallTotal = sumOf(small, function (m) { return m.amount; });
      if (small.length >= n * 3 && smallTotal / n >= monthlyIncome * 0.03)
        tips.push({ kind: 'small', impact: smallTotal / n / 3, count: small.length, total: smallTotal, perMonth: smallTotal / n, limit: limit,
          top: Object.keys(byCat).sort(function (a, b) { return byCat[b] - byCat[a]; }).slice(0, 3) });
    }

    // 4) Meses en que los gastos superaron lo que cobraste.
    var red = win.filter(function (r) { return r.liquidos > 0 && r.gasto > r.liquidos; });
    if (red.length) tips.push({ kind: 'red', impact: 0, months: red });

    // 5) Gastos que llegan de golpe: un mes con 3 veces lo normal (conviene apartar un poco todos los meses).
    var peaks = cats.filter(function (c) {
      return c.k !== 'tarjetas' && c.k !== 'deudas' && upKeys.indexOf(c.k) < 0 && c.peak.v >= c.avg * 3 && c.peak.v >= monthlyIncome * 0.1;
    });
    if (peaks.length) tips.push({ kind: 'peak', impact: 0, cats: peaks, perMonth: sumOf(peaks, function (c) { return c.avg; }) });

    // 6) Pagos de tarjeta: esconden en qué se gastó.
    var tj = cats.filter(function (c) { return c.k === 'tarjetas'; })[0];
    if (tj && tj.share >= 0.2) tips.push({ kind: 'cards', impact: 0, cat: tj });

    // Primero lo que más plata te ahorraría por mes; después los avisos sin monto.
    var order = { up: 0, save: 0, small: 0, red: 1, peak: 2, cards: 3 };
    tips.sort(function (a, b) { return order[a.kind] - order[b.kind] || b.impact - a.impact; });
    better.sort(function (a, b) { return (b.saved || 0) - (a.saved || 0); });

    return {
      ok: true, win: win, recent: recent, base: base, cats: cats, tips: tips, better: better, byIncome: byIncome,
      gasto: gasto, liquidos: liquidos, avg: gasto / n, avgRecent: gR / recent.length, avgBase: gB / base.length,
      save: liquidos > 0 ? 1 - gasto / liquidos : null, saveRecent: saveR, saveBase: saveB, red: red
    };
  }

  /* ---------- Este mes: cuánto necesitás en la cuenta para llegar al próximo sueldo ----------
     Se compara el mes en curso con los últimos 6 meses cerrados que tuvieron gastos, separando:
     - Pagos del mes (tarjetas, alquiler, deudas): se pagan una o dos veces por mes, así que lo que
       falta es su promedio mensual menos lo que ya cargaste este mes (si ya pagaste todo, no falta nada).
       Solo cuentan si aparecen en alguno de los 2 últimos meses cerrados o ya este mes.
     - Día a día (el resto): lo que en esos meses se gastó del mismo día del mes en adelante.
     Lo cargado este mes, pendientes incluidos, ya está descontado del balance líquido. */
  var PREV = 6, BILLS = { tarjetas: 1, casa: 1, deudas: 1 };
  var dayDiff = function (a, b) { return Math.round((new Date(b + 'T12:00:00') - new Date(a + 'T12:00:00')) / 864e5); };
  var addDays = function (iso, n) {
    var d = new Date(iso + 'T12:00:00'); d.setDate(d.getDate() + n);
    return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0');
  };

  function thisMonth() {
    var BM = M.byMonth(), today = App.format.todayIso(), cur = BM.byM[BM.current];
    var prev = BM.months.filter(function (r) { return r.m < BM.current && r.gasto > 0 && r.to; }).slice(0, PREV);
    if (!cur || !prev.length) return { ok: false };
    var n = prev.length, day = dayDiff(cur.from, today) + 1; // día del mes (el del sueldo es el 1)
    var avgOf = function (f) { return sumOf(prev, f) / n; };

    // Hasta cuándo: el próximo sueldo, a la distancia de siempre (o el fin del mes de calendario).
    var len = Math.round(avgOf(function (r) { return dayDiff(r.from, r.to) + 1; }));
    var end = cur.to ? addDays(cur.to, 1) : addDays(cur.from, Math.max(len, day)); // primer día del mes siguiente
    var left = Math.max(1, dayDiff(today, end));                   // días que faltan, contando hoy

    var isBill = function (m) { return !!BILLS[m.cat]; };
    var spent = cur.gasto, pending = sumOf(cur.gastos.filter(function (m) { return m.date > today; }), function (m) { return m.amount; });
    // A esta altura del mes, cuánto se solía llevar gastado.
    var pace = avgOf(function (r) { return sumOf(r.gastos.filter(function (m) { return dayDiff(r.from, m.date) < day; }), function (m) { return m.amount; }); });

    // Día a día: lo que se gastaba del día de hoy en adelante, menos lo de ese tipo que ya cargaste para después de hoy.
    var restOf = function (r) { return sumOf(r.gastos.filter(function (m) { return !isBill(m) && dayDiff(r.from, m.date) >= day; }), function (m) { return m.amount; }); };
    var rests = prev.map(restOf);
    var dailyAhead = sumOf(cur.gastos.filter(function (m) { return !isBill(m) && m.date > today; }), function (m) { return m.amount; });
    var daily = { avg: Math.max(0, rests.reduce(function (a, v) { return a + v; }, 0) / n - dailyAhead), max: Math.max(0, Math.max.apply(null, rests) - dailyAhead) };

    // Pagos del mes, categoría por categoría. Solo los vigentes: aparecen en alguno de los 2 últimos meses (una deuda saldada no cuenta).
    var bills = Object.keys(BILLS).map(function (k) {
      var vals = prev.map(function (r) { return r.cats[k] || 0; }), paid = cur.cats[k] || 0;
      var avg = vals.reduce(function (a, v) { return a + v; }, 0) / n, max = Math.max.apply(null, vals);
      return { k: k, avg: avg, max: max, paid: paid, due: Math.max(0, avg - paid), dueMax: Math.max(0, max - paid) };
    }).filter(function (b) { return b.paid > 0 || prev.slice(0, 2).some(function (r) { return (r.cats[b.k] || 0) > 0; }); }).sort(function (a, b) { return b.avg - a.avg; });
    var billsDue = sumOf(bills, function (b) { return b.due; }), billsDueMax = sumOf(bills, function (b) { return b.dueMax; });

    var need = daily.avg + billsDue, needMax = daily.max + billsDueMax, have = M.balances().liquido;
    return {
      ok: true, m: cur.m, from: cur.from, end: end, estimated: !cur.to, day: day, left: left, prev: prev,
      spent: spent, pending: pending, pace: pace, normal: avgOf(function (r) { return r.gasto; }),
      daily: daily, bills: bills, billsDue: billsDue, need: need, needMax: needMax, have: have,
      // Lo que podés gastar por día en el día a día, después de apartar los pagos que faltan.
      perDay: Math.max(0, have - billsDue) / left, usualPerDay: daily.avg / left
    };
  }

  App.mejoras = { analyze: analyze, thisMonth: thisMonth, WINDOW: WINDOW, RECENT: RECENT };
})(window.App);
