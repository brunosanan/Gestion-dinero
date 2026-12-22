/* Cotizaciones: el valor vigente de cada cosa (precio de un CEDEAR, CCL, BTC, dólar cripto)
   y el valor en una fecha dada. Combina lo traído de las APIs con lo cargado a mano. */
(function (App) {
  var ST = App.storage, M = App.market, cache = M.cache, nearest = App.calc.nearest, F = App.format;
  var plain = F.plain, dateAr = F.dateAr, todayIso = F.todayIso;

  /* ---------- Valores cargados a mano ---------- */
  // Si una API no responde, el usuario puede escribir el valor en la pantalla.
  var manual = { px: {}, ccl: null, btc: null, cripto: null };
  function restoreManual() {
    var m0 = ST.lsGet(ST.KEY.manual);
    if (m0) Object.assign(manual, { px: m0.px || {}, ccl: m0.ccl || null, btc: m0.btc || null, cripto: m0.cripto || null });
  }
  function saveManual() { ST.lsSet(ST.KEY.manual, manual); }

  /* ---------- Valores de hoy: { v, src, date? } o null ---------- */
  function priceNow(t) {
    if (cache.live && cache.live.map[t] > 0) return { v: cache.live.map[t], src: 'live' };
    var h = cache.hist[t];
    if (h && h.s.length) return { v: h.s[h.s.length - 1][1], src: 'hist', date: h.s[h.s.length - 1][0] };
    if (manual.px[t] > 0) return { v: manual.px[t], src: 'manual' };
    return null;
  }
  function cclNowInfo() {
    if (manual.ccl > 0) return { v: manual.ccl, src: 'manual' };
    if (cache.cclNow && cache.cclNow.v > 0) return { v: cache.cclNow.v, src: 'live', date: cache.cclNow.date };
    if (cache.ccl && cache.ccl.s.length) { var l = cache.ccl.s[cache.ccl.s.length - 1]; return { v: l[1], src: 'series', date: l[0] }; }
    return null;
  }
  function btcNowInfo() {
    if (manual.btc > 0) return { v: manual.btc, src: 'manual' };
    if (cache.btcNow && cache.btcNow.v > 0) return { v: cache.btcNow.v, src: 'live', from: cache.btcNow.from };
    if (cache.btc && cache.btc.s.length) { var l = cache.btc.s[cache.btc.s.length - 1]; return { v: l[1], src: 'hist', date: l[0] }; }
    return null;
  }
  function criptoNowInfo() {
    if (manual.cripto > 0) return { v: manual.cripto, src: 'manual' };
    if (cache.criptoNow && cache.criptoNow.v > 0) return { v: cache.criptoNow.v, src: 'live', date: cache.criptoNow.date };
    if (cache.cripto && cache.cripto.s.length) { var l = cache.cripto.s[cache.cripto.s.length - 1]; return { v: l[1], src: 'series', date: l[0] }; }
    return null;
  }

  /* ---------- Valores en una fecha (de lo que ya está en caché) ---------- */
  function btcAt(d) { var e = cache.btc ? nearest(cache.btc.s, d) : null; return e ? e[1] : null; }
  function criptoAt(d) { var e = cache.cripto ? nearest(cache.cripto.s, d) : null; return e ? e[1] : null; }
  // Dólar con que se convierte una operación de BTC directo, según la referencia elegida ('cripto' o 'ccl').
  function opRate(o, ref) {
    if (ref !== 'ccl') return o.cripto;
    if (o.ccl > 0) return o.ccl;
    var e = cache.ccl ? nearest(cache.ccl.s, o.date) : null;
    return e ? e[1] : null;
  }

  /* ---------- Valores en una fecha, trayéndolos si hace falta (para completar formularios) ----------
     Devuelven una promesa de { v, src } donde src es el texto que explica de dónde salió el dato. */
  function priceOn(t, d) {
    if (d >= todayIso()) {
      return M.loadLive(false).catch(function () {}).then(function () {
        if (cache.live && cache.live.map[t] > 0) return { v: cache.live.map[t], src: 'último precio (data912)' };
        throw new Error('no figura ' + t + ' en los precios en vivo');
      });
    }
    return M.loadHist(t, false).catch(function () {}).then(function () {
      var h = cache.hist[t];
      if (!h || !h.s.length) throw new Error('sin histórico de ' + t);
      var e = nearest(h.s, d);
      if (!e) throw new Error('no hay precios de ' + t + ' tan atrás');
      var m = App.history.adjMult(t, d);
      return { v: e[1] * m, src: 'cierre del ' + dateAr(e[0]) + ' (data912' + (m !== 1 ? ', llevado al precio previo al split' : '') + ')' };
    });
  }
  function cclOn(d) {
    return M.loadCclSeries(false).catch(function () {}).then(function () {
      var e = cache.ccl ? nearest(cache.ccl.s, d) : null;
      if (e && (d < todayIso() || e[0] === d)) return { v: e[1], src: 'venta del ' + dateAr(e[0]) + ' (ArgentinaDatos)' };
      return M.loadCclNow(false).catch(function () {}).then(function () {
        if (d >= todayIso() && cache.cclNow) return { v: cache.cclNow.v, src: 'venta de hoy (DolarApi)' };
        if (e) return { v: e[1], src: 'venta del ' + dateAr(e[0]) + ' (ArgentinaDatos)' };
        throw new Error('sin CCL para esa fecha');
      });
    });
  }
  function btcOn(d) {
    if (d >= todayIso()) return M.loadBtcNow(false).catch(function () {}).then(function () {
      if (cache.btcNow && cache.btcNow.v > 0) return { v: cache.btcNow.v, src: 'BTC US$ ' + plain(cache.btcNow.v) + ' ahora (' + cache.btcNow.from + ')' };
      throw new Error('sin precio de BTC');
    });
    var from = App.state.btcFrom();
    var need = from && from < d ? from : d;
    return M.loadBtcHist(need, false).catch(function () {}).then(function () {
      var e = cache.btc ? nearest(cache.btc.s, d) : null;
      if (!e) throw new Error('sin precio de BTC para esa fecha');
      return { v: e[1], src: 'BTC US$ ' + plain(e[1]) + ' al cierre del ' + dateAr(e[0]) };
    });
  }
  function criptoOn(d) {
    return M.loadCriptoSeries(false).catch(function () {}).then(function () {
      var e = cache.cripto ? nearest(cache.cripto.s, d) : null;
      if (e && (d < todayIso() || e[0] === d)) return { v: e[1], src: 'venta del ' + dateAr(e[0]) + ' (ArgentinaDatos)' };
      return M.loadCriptoNow(false).catch(function () {}).then(function () {
        if (d >= todayIso() && cache.criptoNow) return { v: cache.criptoNow.v, src: 'venta de hoy (DolarApi)' };
        if (e) return { v: e[1], src: 'venta del ' + dateAr(e[0]) + ' (ArgentinaDatos)' };
        throw new Error('sin dólar cripto para esa fecha');
      });
    });
  }

  App.quotes = {
    manual: manual, restoreManual: restoreManual, saveManual: saveManual,
    priceNow: priceNow, cclNowInfo: cclNowInfo, btcNowInfo: btcNowInfo, criptoNowInfo: criptoNowInfo,
    btcAt: btcAt, criptoAt: criptoAt, opRate: opRate,
    priceOn: priceOn, cclOn: cclOn, btcOn: btcOn, criptoOn: criptoOn
  };
})(window.App);
