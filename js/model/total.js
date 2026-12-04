/* Toda la cartera junta (CEDEARs + BTC directo), en dólares CCL. También colores por activo,
   porciones de la torta y variación del día. */
(function (App) {
  var State = App.state, S = State.data, IBIT = State.IBIT, Q = App.quotes, cache = App.market.cache;
  var dateAr = App.format.dateAr;

  // Todo en dólares CCL: los CEDEARs como en su pestaña; el BTC se pasa a pesos con el dólar cripto y de ahí a CCL.
  // items: [{ key, name, usd, ars, cost, qty? }] solo de lo que tiene precio; missing: lo que no.
  function totalData() {
    var s = App.cedears.summary(), ccl = s.ccl;
    var items = s.priced.map(function (r) { return { key: r.p.ticker, name: r.p.ticker, usd: r.valueUsd, ars: r.valueArs, cost: r.p.costUsd }; });
    var missing = s.rows.filter(function (r) { return r.valueUsd == null; }).map(function (r) { return r.p.ticker; });
    var c = App.calc.calcCrypto(S.crypto, function (o) { return Q.opRate(o, 'ccl'); }), btc = Q.btcNowInfo(), cr = Q.criptoNowInfo(), btcCostGap = false;
    if (c.qty > 0) {
      if (btc && cr && ccl) items.push({ key: 'BTC', name: 'Bitcoin', usd: c.qty * btc.v * cr.v / ccl.v, ars: c.qty * btc.v * cr.v, cost: c.missing ? null : c.costUsd, qty: c.qty });
      else missing.push('BTC');
      btcCostGap = c.missing > 0;
    }
    var value = 0, ars = 0, cost = 0, costAll = 0, costOk = true;
    items.forEach(function (it) { value += it.usd; ars += it.ars; if (it.cost == null) costOk = false; else cost += it.cost; });
    costAll = s.costAll + (c.qty > 0 && !c.missing ? c.costUsd : 0);
    return { items: items, missing: missing, value: value, ars: ars, cost: cost, costAll: costAll, costOk: costOk, btcCostGap: btcCostGap,
      realized: s.pos.realizedUsd + (c.missing ? 0 : c.realizedUsd), open: s.rows.length + (c.qty > 0 ? 1 : 0), ccl: ccl };
  }

  /* ---------- Colores ---------- */
  // Color fijo por activo, compartido por la torta y los aportes: BTC e IBIT naranja; los CEDEARs que tenés,
  // en orden alfabético con los otros 7 colores; los que ya no tenés (o pasado el 7.º), gris.
  var CEDEAR_SLOTS = [1, 3, 4, 5, 6, 7, 8];
  function assetColors() {
    var held = App.calc.calcPositions(S.tx, S.splits).open.map(function (p) { return p.ticker; }).filter(function (t) { return t !== IBIT; }).sort();
    var m = { BTC: 's2' }; m[IBIT] = 's2';
    held.forEach(function (t, i) { m[t] = i < CEDEAR_SLOTS.length ? 's' + CEDEAR_SLOTS[i] : 's-other'; });
    return function (k) { var v = m[k] || 's-other'; return { color: 'var(--' + v + ')', ink: v === 's4' ? '#0b0b0b' : '#fff' }; };
  }

  /* ---------- Torta ---------- */
  // BTC e IBIT van siempre juntos y con el mismo color (naranja), separados solo por la línea entre porciones.
  // Los CEDEARs usan los otros 7 colores en orden alfabético. Con más de 8 porciones, los CEDEARs más chicos van a "Otros".
  function pieSlices(items) {
    var isB = function (i) { return i.key === 'BTC' || i.key === IBIT; };
    var bGroup = items.filter(isB).sort(function (a, b) { return a.key === 'BTC' ? -1 : b.key === 'BTC' ? 1 : 0; });
    var ced = items.filter(function (i) { return !isB(i); }).sort(function (a, b) { return b.usd - a.usd; }), other = null;
    if (ced.length + bGroup.length > 8) {
      var room = 7 - bGroup.length, rest = ced.slice(room);
      ced = ced.slice(0, room);
      other = { key: '_other', name: 'Otros (' + rest.length + ')', usd: 0, ars: 0, color: 'var(--s-other)', ink: '#fff', members: rest.map(function (i) { return i.name; }) };
      rest.forEach(function (i) { other.usd += i.usd; other.ars += i.ars; });
    }
    var col = assetColors();
    ced.concat(bGroup).forEach(function (i) { var c = col(i.key); i.color = c.color; i.ink = c.ink; });
    // Ordenar por tamaño, tratando BTC + IBIT como un solo bloque.
    var blocks = ced.map(function (i) { return { usd: i.usd, items: [i] }; });
    if (bGroup.length) blocks.push({ usd: bGroup.reduce(function (x, i) { return x + i.usd; }, 0), items: bGroup });
    blocks.sort(function (a, b) { return b.usd - a.usd; });
    var out = [];
    blocks.forEach(function (bl) { out = out.concat(bl.items); });
    if (other) out.push(other);
    return out;
  }

  /* ---------- Variación del día ---------- */
  // CEDEAR: la variación de la rueda actual (o la última) que informa data912 en vivo, igual que los brokers.
  // Si no viene, las dos últimas ruedas del histórico.
  function dayChangeCedear(t) {
    var live = cache.live && cache.live.map[t] > 0 ? cache.live.map[t] : null;
    if (live && cache.live.pct && isFinite(cache.live.pct[t])) return { pct: cache.live.pct[t] / 100, px: live, when: 'hoy' };
    var h = cache.hist[t] && cache.hist[t].s;
    if (h && h.length >= 2) {
      var a = h[h.length - 1], b = h[h.length - 2];
      return { pct: a[1] / b[1] - 1, px: live || a[1], when: 'rueda del ' + dateAr(a[0]) };
    }
    return null;
  }
  function dayChangeBtc() {
    var btc = Q.btcNowInfo();
    if (cache.btc24 && isFinite(cache.btc24.pct)) return { pct: cache.btc24.pct / 100, px: btc ? btc.v : null, when: '24 h' };
    var s2 = cache.btc && cache.btc.s;
    if (s2 && s2.length >= 2) { var a = s2[s2.length - 1], b = s2[s2.length - 2]; return { pct: a[1] / b[1] - 1, px: btc ? btc.v : a[1], when: 'cierre del ' + dateAr(a[0]) }; }
    return null;
  }

  App.total = { totalData: totalData, assetColors: assetColors, pieSlices: pieSlices, dayChangeCedear: dayChangeCedear, dayChangeBtc: dayChangeBtc };
})(window.App);
