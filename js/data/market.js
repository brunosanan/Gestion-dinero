/* Datos de mercado: fuentes (APIs), caché en el navegador y descarga de precios.
   Todo lo traído queda en App.market.cache, con la hora en que se trajo (at) para saber si sigue fresco. */
(function (App) {
  var $ = App.dom.$, ST = App.storage, State = App.state;

  var API = {
    live: 'https://data912.com/live/arg_cedears',
    hist: function (t) { return 'https://data912.com/historical/cedears/' + encodeURIComponent(t); },
    cclSeries: 'https://api.argentinadatos.com/v1/cotizaciones/dolares/contadoconliqui',
    cclNow: 'https://dolarapi.com/v1/ambito/dolares/contadoconliqui',
    // Bitcoin: Binance (BTC/USDT) con su espejo público y CoinGecko de respaldo. Dólar cripto: ArgentinaDatos y DolarApi.
    binance: ['https://api.binance.com', 'https://data-api.binance.vision'],
    btcNowCg: 'https://api.coingecko.com/api/v3/simple/price?ids=bitcoin&vs_currencies=usd',
    btcHistCg: 'https://api.coingecko.com/api/v3/coins/bitcoin/market_chart?vs_currency=usd&days=365&interval=daily',
    criptoSeries: 'https://api.argentinadatos.com/v1/cotizaciones/dolares/cripto',
    criptoNow: 'https://dolarapi.com/v1/dolares/cripto'
  };
  var HOURS12 = 12 * 3600 * 1000, MIN10 = 10 * 60 * 1000, MIN1 = 60 * 1000;

  // Series: [[fecha, valor], ...] ordenadas por fecha.
  var cache = {
    ccl: null,       // { at, s }  CCL histórico
    cclNow: null,    // { at, v, date }
    live: null,      // { at, map: {TICKER: precio}, pct: {TICKER: variación %} }
    hist: {},        // { TICKER: { at, s, none? } }  cierres diarios de cada CEDEAR
    btcNow: null,    // { at, v, from }
    btc: null,       // { at, from, s }  cierre diario de BTC en USD
    cripto: null,    // { at, s }  dólar cripto histórico
    criptoNow: null, // { at, v, date }
    btc24: null,     // { at, pct }
    gold: null       // { at, from, s }  PAXG/USDT, para estimar GLD
  };

  function restoreCache() {
    var c0 = ST.lsGet(ST.KEY.cache);
    if (c0 && c0.hist) Object.assign(cache, { ccl: c0.ccl || null, cclNow: c0.cclNow || null, live: c0.live || null, hist: c0.hist || {}, btcNow: c0.btcNow || null, btc: c0.btc || null, cripto: c0.cripto || null, criptoNow: c0.criptoNow || null, btc24: c0.btc24 || null, gold: c0.gold || null });
  }
  function saveCache() { ST.lsSet(ST.KEY.cache, cache); }
  function fresh(entry, ms) { return entry && Date.now() - entry.at < ms; }

  function getJSON(url) {
    return fetch(url).then(function (r) { if (!r.ok) throw new Error('HTTP ' + r.status); return r.json(); });
  }
  // Prueba cada fuente en orden hasta que una devuelva un dato válido.
  function tryEach(fns) { return fns.reduce(function (p, f) { return p.catch(function () { return f(); }); }, Promise.reject(new Error('sin fuentes'))); }
  function posNum(v) { v = Number(v); if (!(v > 0)) throw new Error('sin dato'); return v; }
  var byDateAsc = function (a, b) { return a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0; };
  var validRow = function (x) { return /^\d{4}-\d{2}-\d{2}$/.test(x[0]) && x[1] > 0; };

  /* ---------- CEDEARs y CCL ---------- */
  function loadLive(force) {
    if (!force && fresh(cache.live, MIN10)) return Promise.resolve();
    return getJSON(API.live).then(function (arr) {
      var map = {}, pct = {};
      (Array.isArray(arr) ? arr : []).forEach(function (r) {
        var p = r.c > 0 ? r.c : (r.px_bid > 0 && r.px_ask > 0 ? (r.px_bid + r.px_ask) / 2 : 0);
        if (r.symbol && p > 0) map[String(r.symbol).toUpperCase()] = p;
        if (r.symbol && isFinite(Number(r.pct_change)) && r.pct_change !== null && r.pct_change !== '') pct[String(r.symbol).toUpperCase()] = Number(r.pct_change);
      });
      cache.live = { at: Date.now(), map: map, pct: pct }; saveCache();
    });
  }
  function loadCclNow(force) {
    if (!force && fresh(cache.cclNow, MIN10)) return Promise.resolve();
    return getJSON(API.cclNow).then(function (r) {
      var v = r.venta > 0 ? r.venta : r.compra;
      if (!(v > 0)) throw new Error('sin dato');
      cache.cclNow = { at: Date.now(), v: v, date: String(r.fechaActualizacion || '').slice(0, 10) }; saveCache();
    });
  }
  function loadCclSeries(force) {
    var last = cache.ccl && cache.ccl.s.length ? cache.ccl.s[cache.ccl.s.length - 1][0] : '';
    if (!force && fresh(cache.ccl, HOURS12) && last) return Promise.resolve();
    return getJSON(API.cclSeries).then(function (arr) {
      var s = (Array.isArray(arr) ? arr : []).map(function (r) {
        return [String(r.fecha).slice(0, 10), r.venta > 0 ? r.venta : r.compra];
      }).filter(validRow).sort(byDateAsc);
      if (!s.length) throw new Error('sin datos');
      cache.ccl = { at: Date.now(), s: s }; saveCache();
    });
  }
  function loadHist(t, force) {
    var h = cache.hist[t];
    if (!force && fresh(h, HOURS12)) return Promise.resolve();
    return getJSON(API.hist(t)).then(function (arr) {
      // data912 no tiene histórico de algunos CEDEARs (GLD, SLV, IBIT): contesta {"Error": ...}. No es una falla: se usa el precio en vivo.
      if (arr && !Array.isArray(arr) && arr.Error) { cache.hist[t] = { at: Date.now(), s: [], none: true }; saveCache(); return; }
      var s = (Array.isArray(arr) ? arr : []).map(function (r) { return [String(r.date).slice(0, 10), r.c]; })
        .filter(validRow).sort(byDateAsc);
      if (!s.length) throw new Error('sin datos');
      cache.hist[t] = { at: Date.now(), s: s }; saveCache();
    });
  }

  /* ---------- Bitcoin, oro y dólar cripto ---------- */
  function loadBtcNow(force) {
    if (!force && fresh(cache.btcNow, MIN1)) return Promise.resolve();
    return tryEach(API.binance.map(function (b) {
      return function () { return getJSON(b + '/api/v3/ticker/price?symbol=BTCUSDT').then(function (r) { return { v: posNum(r && r.price), from: 'Binance' }; }); };
    }).concat([function () { return getJSON(API.btcNowCg).then(function (r) { return { v: posNum(r && r.bitcoin && r.bitcoin.usd), from: 'CoinGecko' }; }); }]))
      .then(function (x) { cache.btcNow = { at: Date.now(), v: x.v, from: x.from }; saveCache(); });
  }
  // Velas diarias de Binance desde startMs, paginando de a 1000.
  function klines(base, startMs, symbol) {
    var out = [];
    function page(st) {
      return getJSON(base + '/api/v3/klines?symbol=' + (symbol || 'BTCUSDT') + '&interval=1d&limit=1000&startTime=' + st).then(function (arr) {
        if (!Array.isArray(arr)) throw new Error('formato');
        arr.forEach(function (k) { out.push([new Date(k[0]).toISOString().slice(0, 10), Number(k[4])]); });
        return arr.length === 1000 ? page(arr[arr.length - 1][0] + 864e5) : out;
      });
    }
    return page(startMs);
  }
  // Cierre diario de BTC en USD desde la fecha "from" (UTC).
  function loadBtcHist(from, force) {
    if (!force && cache.btc && fresh(cache.btc, HOURS12) && cache.btc.from <= from) return Promise.resolve();
    var start = Date.parse(from + 'T00:00:00Z') - 7 * 864e5;
    return tryEach(API.binance.map(function (b) { return function () { return klines(b, start); }; })
      .concat([function () { return getJSON(API.btcHistCg).then(function (r) { return (r && r.prices || []).map(function (x) { return [new Date(x[0]).toISOString().slice(0, 10), Number(x[1])]; }); }); }]))
      .then(function (rows) {
        var byDate = {};
        rows.forEach(function (x) { if (x[1] > 0) byDate[x[0]] = x[1]; });
        var s = Object.keys(byDate).sort().map(function (d) { return [d, byDate[d]]; });
        if (!s.length) throw new Error('sin datos');
        cache.btc = { at: Date.now(), from: from, s: s }; saveCache();
      });
  }
  // Oro: PAXG/USDT diario en Binance (1 PAXG = 1 onza troy). Sirve para estimar el histórico del CEDEAR de GLD.
  function loadGold(from, force) {
    if (!force && cache.gold && fresh(cache.gold, HOURS12) && cache.gold.from <= from) return Promise.resolve();
    var start = Date.parse(from + 'T00:00:00Z') - 7 * 864e5;
    return tryEach(API.binance.map(function (b) { return function () { return klines(b, start, 'PAXGUSDT'); }; }))
      .then(function (rows) {
        var s2 = rows.filter(function (x) { return x[1] > 0; });
        if (!s2.length) throw new Error('sin datos');
        cache.gold = { at: Date.now(), from: from, s: s2 }; saveCache();
      });
  }
  // Variación de BTC en las últimas 24 h (Binance, o CoinGecko de respaldo). En porcentaje, ej. -2.5.
  function loadBtc24(force) {
    if (!force && fresh(cache.btc24, MIN10)) return Promise.resolve();
    var num = function (v) { v = Number(v); if (!isFinite(v)) throw new Error('sin dato'); return v; };
    return tryEach(API.binance.map(function (b) {
      return function () { return getJSON(b + '/api/v3/ticker/24hr?symbol=BTCUSDT').then(function (r) { return num(r && r.priceChangePercent); }); };
    }).concat([function () { return getJSON(API.btcNowCg + '&include_24hr_change=true').then(function (r) { return num(r && r.bitcoin && r.bitcoin.usd_24h_change); }); }]))
      .then(function (v) { cache.btc24 = { at: Date.now(), pct: v }; saveCache(); });
  }
  function loadCriptoNow(force) {
    if (!force && fresh(cache.criptoNow, MIN10)) return Promise.resolve();
    return getJSON(API.criptoNow).then(function (r) {
      var v = r.venta > 0 ? r.venta : r.compra;
      if (!(v > 0)) throw new Error('sin dato');
      cache.criptoNow = { at: Date.now(), v: v, date: String(r.fechaActualizacion || '').slice(0, 10) }; saveCache();
    });
  }
  function loadCriptoSeries(force) {
    if (!force && cache.cripto && fresh(cache.cripto, HOURS12) && cache.cripto.s.length) return Promise.resolve();
    return getJSON(API.criptoSeries).then(function (arr) {
      var s = (Array.isArray(arr) ? arr : []).map(function (r) { return [String(r.fecha).slice(0, 10), r.venta > 0 ? r.venta : r.compra]; })
        .filter(validRow).sort(byDateAsc);
      if (!s.length) throw new Error('sin datos');
      cache.cripto = { at: Date.now(), s: s }; saveCache();
    });
  }

  /* ---------- Actualizar todo ---------- */
  // Trae todo lo que hace falta para la cartera actual. force: ignora la caché.
  var refreshing = false;
  function refreshPrices(force) {
    if (refreshing) return Promise.resolve();
    refreshing = true;
    $('btn-refresh').disabled = true;
    $('price-status').textContent = 'Actualizando precios…';
    var btcFrom = State.btcFrom(), gldFrom = State.firstOf('GLD');
    var jobs = [['precios en vivo', loadLive(force)], ['CCL de hoy', loadCclNow(force)], ['CCL histórico', loadCclSeries(force)]]
      .concat(State.tickers().map(function (t) { return ['histórico de ' + t, loadHist(t, force)]; }))
      .concat([['precio de BTC', loadBtcNow(force)], ['variación de BTC', loadBtc24(force)], ['dólar cripto de hoy', loadCriptoNow(force)]])
      .concat(btcFrom ? [['histórico de BTC', loadBtcHist(btcFrom, force)], ['dólar cripto histórico', loadCriptoSeries(force)]] : [])
      .concat(gldFrom ? [['histórico del oro', loadGold(gldFrom, force)]] : []);
    return Promise.allSettled(jobs.map(function (j) { return j[1]; })).then(function (res) {
      var failed = [];
      res.forEach(function (r, i) { if (r.status === 'rejected') failed.push(jobs[i][0]); });
      var now = new Date();
      $('price-status').textContent = failed.length
        ? 'No se pudo traer: ' + failed.join(', ') + '. Si el navegador bloquea la consulta, cargá esos valores a mano.'
        : 'Precios actualizados a las ' + now.toLocaleTimeString('es-AR', { hour: '2-digit', minute: '2-digit' }) + '.';
      refreshing = false; $('btn-refresh').disabled = false;
      App.paintAll();
    });
  }

  function init() {
    $('btn-refresh').addEventListener('click', function () { refreshPrices(true); });
  }

  App.market = {
    cache: cache, restoreCache: restoreCache, init: init, refreshPrices: refreshPrices,
    loadLive: loadLive, loadCclNow: loadCclNow, loadCclSeries: loadCclSeries, loadHist: loadHist,
    loadBtcNow: loadBtcNow, loadBtcHist: loadBtcHist, loadGold: loadGold, loadBtc24: loadBtc24,
    loadCriptoNow: loadCriptoNow, loadCriptoSeries: loadCriptoSeries
  };
})(window.App);
