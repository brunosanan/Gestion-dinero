/* Estado de la cartera: lo que se guarda en datos/cartera.json (carpeta de datos, ver data/folder.js).

   Formato del archivo (version 3), no cambiarlo sin migrar los archivos existentes:
   {
     version: 3,
     transactions: [{ id, date, type: 'buy'|'sell', ticker, qty, priceArs, ccl }],   CEDEARs
     splits:       [{ id, ticker, date, factor }],                                   cambios de ratio
     dismissed:    [{ ticker, date }],                                               sugerencias de split descartadas
     crypto:       [{ id, date, type, asset: 'BTC', qty, ars, cripto, ccl|null }],   BTC directo
     cryptoRef:    'cripto' | 'ccl',                                                 dólar con que se mide BTC
     goals:        [{ from: 'AAAA-MM', usd }],                                       meta mensual de aportes
     targets:      { SPY: 60, BTC: 13, ... },                                        objetivos en %
     btcVia:       'IBIT' | 'BTC',                                                   cómo se compra la parte de BTC
     minBuy:       { SPY: 5, ... }                                                   compra mínima por mes
   }

   Las demás partes leen y modifican App.state.data (nunca lo reemplazan: siempre es el mismo objeto). */
(function (App) {
  var sortTx = App.calc.sortTx;
  var TICKER_RE = /^[A-Z0-9.\-]{1,10}$/, DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

  var S = { tx: [], splits: [], dismissed: [], crypto: [], cryptoRef: 'cripto', goals: [], targets: {}, btcVia: 'IBIT', minBuy: {} };

  /* ---------- Limpieza de lo que viene del archivo ---------- */
  function cleanTx(arr) {
    if (!Array.isArray(arr)) return [];
    return arr.filter(function (t) {
      return t && DATE_RE.test(t.date) && (t.type === 'buy' || t.type === 'sell') &&
        TICKER_RE.test(t.ticker) && t.qty > 0 && t.priceArs > 0 && t.ccl > 0;
    }).map(function (t) {
      return { id: String(t.id || 'x' + Math.random().toString(36).slice(2, 8)), date: t.date, type: t.type, ticker: t.ticker, qty: Number(t.qty), priceArs: Number(t.priceArs), ccl: Number(t.ccl) };
    });
  }
  function cleanSplits(arr) {
    if (!Array.isArray(arr)) return [];
    return arr.filter(function (s) { return s && DATE_RE.test(s.date) && TICKER_RE.test(s.ticker) && s.factor > 0 && s.factor !== 1; })
      .map(function (s) { return { id: String(s.id || 's' + Math.random().toString(36).slice(2, 8)), ticker: s.ticker, date: s.date, factor: Number(s.factor) }; });
  }
  function cleanDismissed(arr) {
    if (!Array.isArray(arr)) return [];
    return arr.filter(function (x) { return x && x.ticker && DATE_RE.test(x.date); }).map(function (x) { return { ticker: String(x.ticker), date: x.date }; });
  }
  function cleanCrypto(arr) {
    if (!Array.isArray(arr)) return [];
    return arr.filter(function (o) { return o && DATE_RE.test(o.date) && (o.type === 'buy' || o.type === 'sell') && o.qty > 0 && o.ars > 0 && o.cripto > 0; })
      .map(function (o) { return { id: String(o.id || 'c' + Math.random().toString(36).slice(2, 8)), date: o.date, type: o.type, asset: 'BTC', qty: Number(o.qty), ars: Number(o.ars), cripto: Number(o.cripto), ccl: o.ccl > 0 ? Number(o.ccl) : null }; });
  }
  // Meta mensual de aportes en USD, vigente desde un mes: [{ from: 'AAAA-MM', usd }].
  function cleanGoals(arr) {
    if (!Array.isArray(arr)) return [];
    return arr.filter(function (g) { return g && /^\d{4}-\d{2}$/.test(g.from) && Number(g.usd) >= 0; })
      .map(function (g) { return { from: g.from, usd: Number(g.usd) }; }).sort(function (a, b) { return a.from < b.from ? -1 : 1; });
  }
  // Objetivos de la cartera en %: { SPY: 60, QQQ: 20, BTC: 13, ... }. "BTC" es Bitcoin directo + IBIT.
  function cleanTargets(o) {
    var out = {};
    if (o && typeof o === 'object') Object.keys(o).forEach(function (k) { var v = Number(o[k]); if (TICKER_RE.test(k) && v > 0 && v <= 100) out[k] = v; });
    return out;
  }
  // Compra mínima obligatoria por mes: { SPY: 5 } en nominales. Para Bitcoin: nominales de IBIT, o pesos si se compra BTC directo.
  function cleanMins(o) {
    var out = {};
    if (o && typeof o === 'object') Object.keys(o).forEach(function (k) { var v = Number(o[k]); if (TICKER_RE.test(k) && v > 0) out[k] = v; });
    return out;
  }

  /* ---------- Documento <-> estado ---------- */
  function applyDoc(d) {
    S.tx = cleanTx(d && d.transactions); S.splits = cleanSplits(d && d.splits); S.dismissed = cleanDismissed(d && d.dismissed);
    S.crypto = cleanCrypto(d && d.crypto); S.cryptoRef = d && d.cryptoRef === 'ccl' ? 'ccl' : 'cripto'; S.goals = cleanGoals(d && d.goals);
    S.targets = cleanTargets(d && d.targets); S.btcVia = d && d.btcVia === 'BTC' ? 'BTC' : 'IBIT'; S.minBuy = cleanMins(d && d.minBuy);
  }
  function toDoc() {
    return { version: 3, transactions: S.tx, splits: S.splits, dismissed: S.dismissed, crypto: S.crypto, cryptoRef: S.cryptoRef, goals: S.goals, targets: S.targets, btcVia: S.btcVia, minBuy: S.minBuy };
  }

  /* ---------- Consultas sobre el estado ---------- */
  // CEDEAR de un ETF de Bitcoin que se compara contra BTC en la pestaña Bitcoin.
  var IBIT = 'IBIT';
  function tickers() { return Array.from(new Set(S.tx.map(function (t) { return t.ticker; }))); }
  function firstCrypto() { return sortTx(S.crypto)[0].date; }
  function firstOf(t) { var o = sortTx(S.tx.filter(function (x) { return x.ticker === t; })); return o.length ? o[0].date : null; }
  function ibitOps() { return S.tx.filter(function (t) { return t.ticker === IBIT; }); }
  // Fecha desde la que hace falta el histórico de BTC: la primera compra de BTC o de IBIT.
  function btcFrom() {
    var d = [], io = ibitOps();
    if (S.crypto.length) d.push(firstCrypto());
    if (io.length) d.push(sortTx(io)[0].date);
    return d.sort()[0] || null;
  }

  /* ---------- Guardado ---------- */
  var FILE = 'cartera.json';
  // Guarda la cartera (en la carpeta de datos y en el navegador). Llamarlo después de cada cambio.
  function save() { App.file.persist(FILE); }
  App.file.register({
    name: FILE, key: App.storage.KEY.doc, toDoc: toDoc, applyDoc: applyDoc,
    // Copia del navegador, o el formato viejo que solo tenía transacciones.
    loadLocal: function () {
      var ST = App.storage, d0 = ST.lsGet(ST.KEY.doc);
      if (d0) applyDoc(d0); else S.tx = cleanTx(ST.lsGet(ST.KEY.tx));
    }
  });

  App.state = {
    data: S,
    FILE: FILE, save: save,
    TICKER_RE: TICKER_RE,
    IBIT: IBIT,
    cleanTx: cleanTx, cleanCrypto: cleanCrypto, cleanGoals: cleanGoals, cleanTargets: cleanTargets, cleanMins: cleanMins,
    applyDoc: applyDoc, toDoc: toDoc,
    tickers: tickers, firstCrypto: firstCrypto, firstOf: firstOf, ibitOps: ibitOps, btcFrom: btcFrom
  };
})(window.App);
