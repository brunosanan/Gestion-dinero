/* Aportes: solo compras, en dólares al CCL del día de cada una, agrupadas por mes. */
(function (App) {
  var State = App.state, S = State.data, IBIT = State.IBIT, Q = App.quotes, todayIso = App.format.todayIso;

  // Meta mensual vigente para un mes 'AAAA-MM' (la última cargada con from <= m). null si no hay.
  function goalFor(m) { var g = null; S.goals.forEach(function (x) { if (x.from <= m) g = x.usd; }); return g; }

  // { months: [{ m, by: {activo: usd}, total, goal }], assets: [activos ordenados], totals: {activo: usd} }
  function aportesData() {
    var by = {}, keys = {};
    var add = function (m, k, usd) { (by[m] = by[m] || {})[k] = (by[m][k] || 0) + usd; keys[k] = 1; };
    S.tx.forEach(function (t) { if (t.type === 'buy') add(t.date.slice(0, 7), t.ticker, t.qty * t.priceArs / t.ccl); });
    S.crypto.forEach(function (o) { if (o.type !== 'buy') return; var r = Q.opRate(o, 'ccl'); if (r > 0) add(o.date.slice(0, 7), 'BTC', o.ars / r); });
    var ms = Object.keys(by).sort();
    if (!ms.length) return { months: [], assets: [] };
    // Todos los meses desde la primera compra hasta hoy, aunque no hayas comprado.
    var months = [], cur = ms[0], last = todayIso().slice(0, 7);
    if (ms[ms.length - 1] > last) last = ms[ms.length - 1];
    while (cur <= last) {
      var row = by[cur] || {}, tot = 0;
      Object.keys(row).forEach(function (k) { tot += row[k]; });
      months.push({ m: cur, by: row, total: tot, goal: goalFor(cur) });
      var y = Number(cur.slice(0, 4)), mo = Number(cur.slice(5)) + 1; if (mo > 12) { mo = 1; y++; }
      cur = y + '-' + String(mo).padStart(2, '0');
    }
    // Activos ordenados por total aportado; BTC e IBIT juntos.
    var totals = {}; months.forEach(function (r) { Object.keys(r.by).forEach(function (k) { totals[k] = (totals[k] || 0) + r.by[k]; }); });
    var assets = Object.keys(keys).sort(function (a, b) {
      var ga = a === 'BTC' || a === IBIT, gb = b === 'BTC' || b === IBIT;
      if (ga && gb) return a === 'BTC' ? -1 : 1;
      var va = ga ? (totals.BTC || 0) + (totals[IBIT] || 0) : totals[a], vb = gb ? (totals.BTC || 0) + (totals[IBIT] || 0) : totals[b];
      return vb - va;
    });
    return { months: months, assets: assets, totals: totals };
  }

  App.aportes = { goalFor: goalFor, aportesData: aportesData };
})(window.App);
