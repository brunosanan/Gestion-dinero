/* CEDEARs: posiciones abiertas valuadas a precios de hoy, en dólares CCL. */
(function (App) {
  var S = App.state.data, Q = App.quotes;

  // { pos, ccl, rows: [{ p, px, valueUsd?, valueArs?, pnl?, pct? }], priced, value, valueArs, costAll, costPriced }
  // priced: las filas que tienen precio y CCL de hoy (las únicas que suman al valor).
  function summary() {
    var pos = App.calc.calcPositions(S.tx, S.splits), ccl = Q.cclNowInfo();
    var rows = pos.open.map(function (p) {
      var px = Q.priceNow(p.ticker);
      var r = { p: p, px: px };
      if (px && ccl) { r.valueUsd = p.qty * px.v / ccl.v; r.valueArs = p.qty * px.v; r.pnl = r.valueUsd - p.costUsd; r.pct = p.costUsd > 0 ? r.pnl / p.costUsd : null; }
      return r;
    });
    var priced = rows.filter(function (r) { return r.valueUsd != null; });
    var sum = function (a, f) { return a.reduce(function (x, r) { return x + f(r); }, 0); };
    return {
      pos: pos, ccl: ccl, rows: rows, priced: priced,
      value: sum(priced, function (r) { return r.valueUsd; }),
      valueArs: sum(priced, function (r) { return r.valueArs; }),
      costAll: sum(rows, function (r) { return r.p.costUsd; }),
      costPriced: sum(priced, function (r) { return r.p.costUsd; })
    };
  }

  // Flujos de los CEDEARs (de un ticker, o de todos con null): compras negativas y ventas positivas, al CCL de cada día.
  function cedearFlows(ticker) {
    return S.tx.filter(function (t) { return !ticker || t.ticker === ticker; })
      .map(function (t) { var u = t.qty * t.priceArs / t.ccl; return { d: t.date, v: t.type === 'buy' ? -u : u }; });
  }

  App.cedears = { summary: summary, cedearFlows: cedearFlows };
})(window.App);
