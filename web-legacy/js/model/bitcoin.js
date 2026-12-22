/* Bitcoin = BTC directo + IBIT (el CEDEAR del ETF de Bitcoin).
   Cada compra de IBIT cuenta como el BTC que comprabas con esos pesos ese día:
   pesos ÷ dólar cripto ÷ precio de BTC. Las operaciones de IBIT se cargan y se borran en la pestaña CEDEARs. */
(function (App) {
  var State = App.state, S = State.data, IBIT = State.IBIT, Q = App.quotes;

  // Dólar con que se convierte una operación de IBIT: el CCL de la operación, o el dólar cripto de ese día (si falta, el CCL).
  function ibitRate(t, ref) { return ref === 'ccl' ? t.ccl : (Q.criptoAt(t.date) || t.ccl); }

  // Posición de IBIT medida como BTC equivalente. null si no hay operaciones de IBIT.
  function ibitData(ref) {
    var ops = State.ibitOps(); if (!ops.length) return null;
    var splits = S.splits.filter(function (x) { return x.ticker === IBIT; });
    var rows = [], qty = 0, cost = 0, eq = 0, realized = 0, missing = false, approx = false;
    App.calc.mergeEvents(ops, splits).forEach(function (e) {
      var t = e.t;
      if (e.k === -1) { if (qty > 0) qty *= t.factor; return; }
      if (!Q.criptoAt(t.date)) approx = true;
      var a = t.qty * t.priceArs, r = ibitRate(t, ref), usd = a / r, b = Q.btcAt(t.date);
      var be = b ? a / ibitRate(t, 'cripto') / b : null;
      rows.push({ t: t, a: a, r: r, usd: usd, b: b, be: be });
      if (t.type === 'buy') { qty += t.qty; cost += usd; if (be === null) missing = true; else eq += be; }
      else {
        var f = t.qty / qty; realized += usd - cost * f;
        qty -= t.qty; cost -= cost * f; eq -= eq * f;
        if (qty < 1e-9) { qty = 0; cost = 0; eq = 0; }
      }
    });
    return { rows: rows, qty: qty, cost: cost, eq: eq, realized: realized, missing: missing, approx: approx };
  }
  // Precio de BTC promedio al que compraste IBIT (siempre en dólar cripto, que es el precio real de BTC).
  function ibitEntry() { var d = ibitData('cripto'); return d && d.qty > 0 && !d.missing && d.eq > 0 ? d.cost / d.eq : null; }

  // Todo lo que muestra la pestaña Bitcoin, medido en el dólar elegido (S.cryptoRef).
  function btcBook() {
    var ref = S.cryptoRef, c = App.calc.calcCrypto(S.crypto, function (o) { return Q.opRate(o, ref); }), i = ibitData(ref);
    var btc = Q.btcNowInfo(), cr = Q.criptoNowInfo(), ccl = Q.cclNowInfo(), px = Q.priceNow(IBIT), refNow = ref === 'ccl' ? ccl : cr;
    var x = { ref: ref, c: c, i: i, btc: btc, cr: cr, ccl: ccl };
    if (btc && cr) x.priceArs = btc.v * cr.v;
    if (btc) x.unitUsd = ref === 'ccl' ? (cr && ccl ? btc.v * cr.v / ccl.v : null) : btc.v;
    x.dValue = c.qty > 0 ? (x.unitUsd != null ? c.qty * x.unitUsd : null) : 0;
    x.dArs = c.qty > 0 ? (x.priceArs != null ? c.qty * x.priceArs : null) : 0;
    var iq = i ? i.qty : 0;
    x.iArs = iq > 0 ? (px ? iq * px.v : null) : 0;
    x.iValue = iq > 0 ? (x.iArs != null && refNow ? x.iArs / refNow.v : null) : 0;
    x.iEqNow = iq > 0 ? (x.iArs != null && cr && btc ? x.iArs / cr.v / btc.v : null) : 0;
    x.has = S.crypto.length > 0 || !!i;
    x.open = c.qty > 0 || iq > 0;
    x.value = x.dValue != null && x.iValue != null ? x.dValue + x.iValue : null;
    x.valueArs = x.dArs != null && x.iArs != null ? x.dArs + x.iArs : null;
    x.qtyNow = x.iEqNow != null ? c.qty + x.iEqNow : null;
    x.costOk = !(ref === 'ccl' && c.missing);
    x.cost = c.costUsd + (i ? i.cost : 0);
    x.eqBasis = c.qty + (i ? i.eq : 0);
    x.entry = x.eqBasis > 0 && !(i && iq > 0 && i.missing) ? x.cost / x.eqBasis : null;
    x.realized = c.realizedUsd + (i ? i.realized : 0);
    return x;
  }

  // Flujos de BTC directo al CCL, para la TIR total.
  function btcFlows() {
    return S.crypto.map(function (o) { var r = Q.opRate(o, 'ccl'); return r > 0 ? { d: o.date, v: (o.type === 'buy' ? -1 : 1) * o.ars / r } : null; })
      .filter(Boolean);
  }

  App.bitcoin = { ibitRate: ibitRate, ibitData: ibitData, ibitEntry: ibitEntry, btcBook: btcBook, btcFlows: btcFlows };
})(window.App);
