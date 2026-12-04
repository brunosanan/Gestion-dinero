/* Cálculos puros de la cartera: no tocan la pantalla, el estado ni la red.
   Reciben datos y devuelven resultados, así se pueden probar o reutilizar por separado. */
(function (App) {

  function sortTx(tx) {
    return tx.map(function (t, i) { return { t: t, i: i }; })
      .sort(function (a, b) { return a.t.date < b.t.date ? -1 : a.t.date > b.t.date ? 1 : a.i - b.i; })
      .map(function (x) { return x.t; });
  }
  // Última entrada con fecha <= d en una serie ordenada [[fecha, valor], ...]. null si d es anterior al inicio.
  function nearest(series, d) {
    if (!series || !series.length || d < series[0][0]) return null;
    var lo = 0, hi = series.length - 1;
    while (lo < hi) {
      var mid = (lo + hi + 1) >> 1;
      if (series[mid][0] <= d) lo = mid; else hi = mid - 1;
    }
    return series[lo];
  }
  // Posiciones con costo promedio en USD. Devuelve posiciones abiertas, resultado realizado y la primera venta inválida (si hay).
  // Operaciones y splits en orden de fecha. En una misma fecha el split va primero.
  function mergeEvents(tx, splits) {
    var ev = tx.map(function (t) { return { k: 0, t: t }; }).concat((splits || []).map(function (s) { return { k: -1, t: s }; }));
    ev.forEach(function (e, i) { e.i = i; });
    return ev.sort(function (a, b) { return a.t.date < b.t.date ? -1 : a.t.date > b.t.date ? 1 : a.k !== b.k ? a.k - b.k : a.i - b.i; });
  }
  function calcPositions(tx, splits) {
    var m = {}, realized = 0, bad = null;
    mergeEvents(tx, splits).forEach(function (e) {
      var t = e.t;
      if (e.k === -1) { var q = m[t.ticker]; if (q && q.qty > 0) q.qty *= t.factor; return; }
      var p = m[t.ticker] || (m[t.ticker] = { ticker: t.ticker, qty: 0, costUsd: 0, costArs: 0 });
      var usd = t.qty * t.priceArs / t.ccl;
      if (t.type === 'buy') {
        p.qty += t.qty; p.costUsd += usd; p.costArs += t.qty * t.priceArs;
      } else {
        if (t.qty > p.qty + 1e-9) { if (!bad) bad = { ticker: t.ticker, date: t.date }; return; }
        var avgUsd = p.costUsd / p.qty, avgArs = p.costArs / p.qty;
        realized += usd - avgUsd * t.qty;
        p.costUsd -= avgUsd * t.qty; p.costArs -= avgArs * t.qty; p.qty -= t.qty;
        if (p.qty < 1e-9) { p.qty = 0; p.costUsd = 0; p.costArs = 0; }
      }
    });
    var open = Object.keys(m).sort().map(function (k) { return m[k]; }).filter(function (p) { return p.qty > 0; });
    open.forEach(function (p) { p.avgUsd = p.costUsd / p.qty; });
    return { open: open, realizedUsd: realized, bad: bad };
  }
  var SPLIT_FACTORS = [1.5, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 20, 25, 30, 40, 50];
  // Busca saltos de un día en el precio en USD (precio ARS / CCL) que parezcan un cambio de ratio.
  // Se mide en USD para que una devaluación no se confunda con un split.
  function detectSplits(series, ccl, fromDate) {
    var out = [];
    for (var i = 1; i < series.length; i++) {
      var d = series[i][0];
      if (d < fromDate) continue;
      var c1 = nearest(ccl, d), c0 = nearest(ccl, series[i - 1][0]);
      if (!c1 || !c0) continue;
      var r = (series[i][1] / c1[1]) / (series[i - 1][1] / c0[1]);
      var k = r < 1 ? 1 / r : r, best = null;
      SPLIT_FACTORS.forEach(function (f) { var e = Math.abs(k - f) / f; if (e < 0.08 && (best === null || e < best.e)) best = { f: f, e: e }; });
      if (best) out.push({ date: d, factor: r < 1 ? best.f : 1 / best.f, ratio: r });
    }
    return out;
  }
  // ¿La serie de precios muestra el salto del split (precios sin ajustar)? true / false, o null si no hay datos cerca de esa fecha.
  function seriesIsRaw(series, split) {
    var lo = null, n = 0;
    for (var i = 1; i < series.length; i++) {
      var dd = (Date.parse(series[i][0]) - Date.parse(split.date)) / 864e5;
      if (dd < -5 || dd > 5) continue;
      n++;
      var dev = Math.abs(series[i][1] / series[i - 1][1] * split.factor - 1);
      if (lo === null || dev < lo) lo = dev;
    }
    return n ? lo < 0.3 : null;
  }
  // BTC por precio promedio. rate(op) devuelve el dólar con que se convierte esa operación (null si falta).
  function calcCrypto(ops, rate) {
    var qty = 0, costUsd = 0, costArs = 0, realized = 0, bad = null, missing = 0;
    sortTx(ops).forEach(function (o) {
      var r = rate(o), usd = r > 0 ? o.ars / r : null;
      if (usd === null) missing++;
      if (o.type === 'buy') { qty += o.qty; costArs += o.ars; if (usd !== null) costUsd += usd; return; }
      if (o.qty > qty + 1e-10) { if (!bad) bad = { date: o.date }; return; }
      var f = o.qty / qty, cu = costUsd * f;
      if (usd !== null) realized += usd - cu;
      costUsd -= cu; costArs -= costArs * f; qty -= o.qty;
      if (qty < 1e-10) { qty = 0; costUsd = 0; costArs = 0; }
    });
    return { qty: qty, costUsd: costUsd, costArs: costArs, realizedUsd: realized, bad: bad, missing: missing };
  }
  // TIR (rendimiento anual) de una serie de flujos [{ d: 'AAAA-MM-DD', v }]: compras negativas, ventas y valor final positivos.
  // Busca por bisección la tasa anual r con VAN = 0. null si no hay cambio de signo.
  function xirr(flows) {
    if (flows.length < 2) return null;
    var t0 = Date.parse(flows[0].d);
    flows.forEach(function (f) { if (Date.parse(f.d) < t0) t0 = Date.parse(f.d); });
    var npv = function (r) { return flows.reduce(function (x, f) { return x + f.v / Math.pow(1 + r, (Date.parse(f.d) - t0) / 864e5 / 365); }, 0); };
    var lo = -0.99, hi = 10, flo = npv(lo), fhi = npv(hi);
    if (!isFinite(flo) || !isFinite(fhi) || flo * fhi > 0) return null;
    for (var i = 0; i < 200; i++) {
      var mid = (lo + hi) / 2, fm = npv(mid);
      if (Math.abs(fm) < 1e-7) return mid;
      if (flo * fm < 0) { hi = mid; fhi = fm; } else { lo = mid; flo = fm; }
    }
    return (lo + hi) / 2;
  }

  App.calc = {
    sortTx: sortTx,
    nearest: nearest,
    mergeEvents: mergeEvents,
    calcPositions: calcPositions,
    SPLIT_FACTORS: SPLIT_FACTORS,
    detectSplits: detectSplits,
    seriesIsRaw: seriesIsRaw,
    calcCrypto: calcCrypto,
    xirr: xirr
  };
})(window.App);
