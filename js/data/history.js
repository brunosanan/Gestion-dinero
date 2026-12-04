/* Series históricas: precios diarios de cada CEDEAR (reales o estimados), ajuste por splits
   y la evolución diaria de la cartera que dibujan los gráficos. */
(function (App) {
  var C = App.calc, nearest = C.nearest, sortTx = C.sortTx, mergeEvents = C.mergeEvents;
  var cache = App.market.cache, State = App.state, S = State.data, Q = App.quotes;
  var todayIso = App.format.todayIso;

  /* ---------- Histórico estimado ----------
     Para los CEDEARs que data912 no tiene (GLD, SLV, IBIT).
     precio(d) = factor(d) × base(d) × CCL(d). Base: oro (PAXG) para GLD, BTC para IBIT, nada para SLV (base = 1).
     El factor sale de tus precios de compra y del precio de hoy, y se interpola entre ellos: la curva pasa por precios reales. */
  var ESTIMATE_BASE = { GLD: 'gold', IBIT: 'btc', SLV: null };
  function synthHist(t) {
    if (!(t in ESTIMATE_BASE)) return null;
    var ccl = cache.ccl && cache.ccl.s; if (!ccl) return null;
    var baseKey = ESTIMATE_BASE[t], base = baseKey ? cache[baseKey] && cache[baseKey].s : null;
    if (baseKey && !base) return null;
    var B = function (d) { if (!baseKey) return 1; var e = nearest(base, d); return e ? e[1] : null; };
    var Cc = function (d) { var e = nearest(ccl, d); return e ? e[1] : null; };
    var splits = S.splits.filter(function (x) { return x.ticker === t; });
    var cur = function (d) { return splits.reduce(function (m, x) { return x.date > d ? m * x.factor : m; }, 1); }; // a unidades de hoy
    var anchors = [];
    S.tx.forEach(function (x) { if (x.ticker !== t) return; var b = B(x.date), c = Cc(x.date) || x.ccl; if (b) anchors.push({ ms: Date.parse(x.date), f: x.priceArs / cur(x.date) / (b * c) }); });
    var today = todayIso(), live = cache.live && cache.live.map[t] > 0 ? cache.live.map[t] : null, ct = Cc(today), bt = B(today);
    if (live && ct && bt) anchors.push({ ms: Date.parse(today), f: live / (bt * ct) });
    if (!anchors.length) return null;
    anchors.sort(function (a, b) { return a.ms - b.ms; });
    var Fx = function (ms) {
      if (ms <= anchors[0].ms) return anchors[0].f;
      for (var i = 1; i < anchors.length; i++) if (ms <= anchors[i].ms) { var a = anchors[i - 1], b = anchors[i]; return a.f + (b.f - a.f) * (ms - a.ms) / (b.ms - a.ms || 1); }
      return anchors[anchors.length - 1].f;
    };
    var first = State.firstOf(t), out = [];
    ccl.forEach(function (x) { if (x[0] < first) return; var b = B(x[0]); if (b) out.push([x[0], Fx(Date.parse(x[0])) * b * x[1]]); });
    return out.length ? out : null;
  }
  // Serie de precios de un CEDEAR para los gráficos: la de data912 o, si no la tiene, la estimada. { s, est } o null.
  var synthMemo = {};
  function histSeries(t) {
    var h = cache.hist[t];
    if (h && h.s.length) return { s: h.s, est: false };
    var key = t + ':' + (cache.ccl ? cache.ccl.at : 0) + ':' + (cache.btc ? cache.btc.at : 0) + ':' + (cache.gold ? cache.gold.at : 0) + ':' + (cache.live ? cache.live.at : 0) + ':' + S.tx.length + ':' + S.splits.length;
    if (!(key in synthMemo)) synthMemo[key] = synthHist(t);
    return synthMemo[key] ? { s: synthMemo[key], est: true } : null;
  }

  /* ---------- Ajuste por splits ---------- */
  // Si los precios históricos ya vienen ajustados por un split posterior a la fecha d, los lleva a las unidades de esa fecha.
  var adjCache = {};
  function adjMult(t, d) {
    var m = 1, hs = histSeries(t), h = hs ? { s: hs.s } : null;
    if (!h) return 1;
    S.splits.forEach(function (s) {
      if (s.ticker !== t || s.date <= d) return;
      var key = s.id + ':' + h.s.length;
      if (!(key in adjCache)) adjCache[key] = C.seriesIsRaw(h.s, s) === false;
      if (adjCache[key]) m *= s.factor;
    });
    return m;
  }

  /* ---------- Evolución diaria ---------- */
  // CEDEARs en dólares CCL: { pts: [{d, v, n, ms}], noHist, est, err }. v = valor, n = aportado neto.
  function cedearPts() {
    var chartPts = [];
    if (!S.tx.length) return { pts: [], noHist: [], err: 'Cargá operaciones para ver la evolución.' };
    var tickers = State.tickers();
    var ccl = cache.ccl && cache.ccl.s;
    var series = {}, noHist = [];
    var est = [];
    tickers.forEach(function (t) { var hs = histSeries(t); if (hs) { series[t] = hs.s; if (hs.est) est.push(t); } else noHist.push(t); });
    if (!ccl || !Object.keys(series).length) return { pts: [], noHist: noHist, err: 'Todavía no hay histórico de precios y CCL. Apretá Actualizar precios.' };
    var sorted = mergeEvents(S.tx, S.splits), first = sortTx(S.tx)[0].date;
    adjCache = {};
    var dset = {};
    Object.keys(series).forEach(function (t) { series[t].forEach(function (x) { if (x[0] >= first) dset[x[0]] = 1; }); });
    var dates = Object.keys(dset).sort();
    var ti = 0, qty = {}, lastPx = {}, ptr = {}, net = 0, ci = -1;
    tickers.forEach(function (t) { ptr[t] = -1; });
    dates.forEach(function (d) {
      while (ti < sorted.length && sorted[ti].t.date <= d) {
        var ev = sorted[ti++], x = ev.t;
        if (ev.k === -1) { if (qty[x.ticker]) qty[x.ticker] *= x.factor; continue; }
        var sg = x.type === 'buy' ? 1 : -1;
        qty[x.ticker] = (qty[x.ticker] || 0) + sg * x.qty;
        net += sg * x.qty * x.priceArs / x.ccl;
        lastPx[x.ticker] = x.priceArs;
      }
      while (ci + 1 < ccl.length && ccl[ci + 1][0] <= d) ci++;
      if (ci < 0) return;
      var c = ccl[ci][1], v = 0;
      tickers.forEach(function (t) {
        var q = qty[t] || 0; if (!q) return;
        var px;
        if (series[t]) { while (ptr[t] + 1 < series[t].length && series[t][ptr[t] + 1][0] <= d) ptr[t]++; px = ptr[t] >= 0 ? series[t][ptr[t]][1] : lastPx[t]; }
        else px = lastPx[t];
        v += q * px * (series[t] ? adjMult(t, d) : 1) / c;
      });
      chartPts.push({ d: d, v: v, n: net, ms: Date.parse(d + 'T00:00:00') });
    });
    return { pts: chartPts, noHist: noHist, est: est, err: chartPts.length < 2 ? 'Hace falta más de un día de datos para dibujar la evolución.' : '' };
  }
  // BTC directo en CCL: BTC × precio × dólar cripto ÷ CCL de cada día. El aporte, pesos ÷ CCL de la compra.
  function btcCclPts() {
    if (!S.crypto.length) return { pts: [], err: '' };
    var btc = cache.btc && cache.btc.s, cr = cache.cripto && cache.cripto.s, ccl = cache.ccl && cache.ccl.s;
    if (!btc || !cr || !ccl) return { pts: [], err: 'Falta el histórico de BTC, del dólar cripto o del CCL.' };
    var ops = sortTx(S.crypto), first = ops[0].date, i = 0, q = 0, net = 0, pts = [];
    btc.forEach(function (x) {
      var d = x[0]; if (d < first) return;
      while (i < ops.length && ops[i].date <= d) {
        var o = ops[i++], sg = o.type === 'buy' ? 1 : -1, r = Q.opRate(o, 'ccl');
        q += sg * o.qty; if (q < 1e-10) q = 0;
        if (r > 0) net += sg * o.ars / r;
      }
      var a = nearest(cr, d), b = nearest(ccl, d); if (!a || !b) return;
      pts.push({ d: d, v: q * x[1] * a[1] / b[1], n: net });
    });
    return { pts: pts, err: '' };
  }
  // Texto que aclara qué series son estimadas.
  function estNote(est) {
    if (!est || !est.length) return '';
    var how = { GLD: 'GLD con el precio del oro', IBIT: 'IBIT con el de BTC', SLV: 'SLV uniendo tus precios de compra' };
    return 'Histórico estimado (data912 no lo tiene): ' + est.map(function (t) { return how[t] || t; }).join(', ') + ', ajustados a tus compras y al precio de hoy. ';
  }

  App.history = { histSeries: histSeries, adjMult: adjMult, cedearPts: cedearPts, btcCclPts: btcCclPts, estNote: estNote };
})(window.App);
