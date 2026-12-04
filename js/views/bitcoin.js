/* Pestaña Bitcoin: BTC directo + IBIT, medido en dólar cripto o en CCL. */
(function (App) {
  var $ = App.dom.$, esc = App.dom.esc, setV = App.dom.setV, F = App.format;
  var usd0 = F.usd0, usd2 = F.usd2, usd0R = F.usd0R, usd2R = F.usd2R, ars0 = F.ars0, ars2 = F.ars2, ars0R = F.ars0R;
  var signed = F.signed, pct = F.pct, plain = F.plain, cls = F.cls, qtyH = F.qtyH, btcH = F.btcH, usdA = F.usdA;
  var dateAr = F.dateAr, todayIso = F.todayIso, parseNum = F.parseNum, parseBtc = F.parseBtc;
  var State = App.state, S = State.data, IBIT = State.IBIT, Q = App.quotes, cache = App.market.cache, C = App.calc, B = App.bitcoin;

  var REF_NOTE = {
    cripto: 'Costo = pesos pagados ÷ dólar cripto de ese día. Valor = BTC × precio en dólares. Mide cuántos dólares cripto (USDT) tenés.',
    ccl: 'Costo = pesos ÷ CCL de cada día, igual que los CEDEARs, así podés comparar o sumar las dos carteras. Incluye la brecha entre dólar cripto y CCL.'
  };

  function paint() {
    var x = B.btcBook(), c = x.c, i = x.i;
    $('c-ref').value = x.ref; $('c-ref-note').textContent = REF_NOTE[x.ref];
    $('c-th-rate').textContent = x.ref === 'ccl' ? 'CCL' : 'Dólar cripto';
    // Valor, costo y resultado: solo BTC directo. IBIT entra en el precio promedio (y en el gráfico y la tabla).
    var hasD = S.crypto.length > 0, openD = c.qty > 0, costOkD = x.costOk;
    if (openD && x.dValue != null) {
      setV('c-value', usdA(x.dValue).format(x.dValue), 'v num');
      setV('c-value-sub', btcH(c.qty) + ' BTC' + (x.dArs != null ? ' · ' + ars0.format(x.dArs) : ''));
    } else {
      setV('c-value', hasD && !openD ? usd0.format(0) : '—', 'v num');
      setV('c-value-sub', !hasD ? 'Todavía no cargaste BTC' : !openD ? 'Vendiste todo' : 'Falta el precio de BTC o el dólar de hoy');
    }
    if (openD && costOkD) {
      setV('c-cost', usdA(c.costUsd).format(c.costUsd), 'v num');
    } else { setV('c-cost', '—', 'v num'); }
    setV('c-cost-sub', x.entry ? 'Promedio ' + usd0R.format(x.entry) + ' por BTC' + (i && i.qty > 0 ? ' (con IBIT)' : '')
      : (openD && !costOkD ? 'Falta el CCL de alguna operación' : ''));
    if (hasD && costOkD && (!openD || x.dValue != null)) {
      var unreal = openD ? x.dValue - c.costUsd : 0, real = c.realizedUsd, shown = openD ? unreal : real;
      setV('c-pnl', signed(shown, usdA(shown)), 'v num ' + cls(shown));
      setV('c-pnl-sub', openD
        ? (c.costUsd > 0 ? pct(unreal / c.costUsd) + ' sobre el costo' : '') + (Math.abs(real) > 0.005 ? ' · realizado ' + signed(real, usdA(real)) : '')
        : 'Resultado realizado');
    } else { setV('c-pnl', '—', 'v num'); setV('c-pnl-sub', ''); }
    // Precio BTC y dólar cripto de hoy
    var bi = $('btc-now'), ci = $('cripto-now');
    if (document.activeElement !== bi) bi.value = x.btc ? plain(x.btc.v) : '';
    setV('btc-sub', !x.btc ? 'No se pudo traer. Escribilo a mano.' : x.btc.src === 'manual' ? 'Cargado a mano. Borralo para usar el de la API.' : x.btc.src === 'hist' ? 'Cierre del ' + dateAr(x.btc.date) : 'BTC/USDT en ' + x.btc.from);
    if (document.activeElement !== ci) ci.value = x.cr ? plain(x.cr.v) : '';
    setV('cripto-sub', !x.cr ? 'No se pudo traer. Escribilo a mano.' : x.cr.src === 'manual' ? 'Cargado a mano. Borralo para usar el de la API.' :
      'Venta' + (x.cr.date ? ' del ' + dateAr(x.cr.date) : '') + (x.priceArs ? ' · 1 BTC = ' + ars0R.format(x.priceArs) : ''));
    paintBreakdown(x); paintTx(x); paintChart(); updatePreview();
  }

  /* ---------- Tabla "BTC directo y vía IBIT" ---------- */
  function paintBreakdown(x) {
    var c = x.c, i = x.i;
    $('ibit-panel').hidden = !i;
    if (!i) return;
    var num = function (v, f) { return v != null ? f(v) : '—'; };
    var ret = function (val, cost) { return val != null && cost > 0 ? '<span class="' + cls(val / cost - 1) + '">' + pct(val / cost - 1) + '</span>' : '—'; };
    var row = function (name, eqNow, sub, entry, cost, val) {
      return '<tr><td class="l" style="font-weight:600">' + name + '</td><td class="num">' + num(eqNow, btcH) + (sub ? '<span class="sub">' + sub + '</span>' : '') + '</td>' +
        '<td class="num">' + num(entry, function (v) { return usd0R.format(v); }) + '</td><td class="num">' + usd0.format(cost) + '</td>' +
        '<td class="num">' + num(val, function (v) { return usd0.format(v); }) + '</td><td class="num">' + ret(val, cost) + '</td></tr>';
    };
    var iEntry = i.qty > 0 && !i.missing && i.eq > 0 ? i.cost / i.eq : null;
    $('ibit-body').innerHTML =
      row('BTC directo', c.qty, '', c.qty > 0 ? c.costUsd / c.qty : null, c.costUsd, x.dValue) +
      row('IBIT (CEDEAR)', x.iEqNow, i.qty > 0 ? qtyH(i.qty) + ' IBIT · comprabas ' + btcH(i.eq) + ' BTC' : '', iEntry, i.cost, x.iValue);
    $('ibit-foot').innerHTML = '<tr><td class="l">Total</td><td class="num">' + num(x.qtyNow, btcH) + '</td><td class="num">' + num(x.entry, function (v) { return usd0R.format(v); }) +
      '</td><td class="num">' + usd0.format(x.cost) + '</td><td class="num">' + num(x.value, function (v) { return usd0.format(v); }) + '</td><td class="num">' + ret(x.value, x.cost) + '</td></tr>';
    var gap = x.iEqNow && i.eq > 0 ? x.iEqNow / i.eq - 1 : null;
    $('ibit-note').textContent = (gap !== null ? 'Tu IBIT equivale hoy a ' + pct(gap) + ' de BTC respecto de lo que comprabas directo con esos pesos (comisión del ETF, brecha CCL–cripto y horarios). ' : '') +
      'Precio de entrada = costo ÷ BTC equivalente al momento de comprar.' + (i.approx ? ' Sin dólar cripto histórico para alguna fecha de IBIT: se usó el CCL de esa operación.' : '');
  }

  /* ---------- Operaciones de BTC e IBIT ---------- */
  var confirmId = null;
  function paintTx(x) {
    x = x || B.btcBook();
    var ref = x.ref;
    var list = S.crypto.map(function (o) { return { k: 'd', date: o.date, o: o }; })
      .concat(x.i ? x.i.rows.map(function (r) { return { k: 'i', date: r.t.date, r: r }; }) : []);
    list = C.sortTx(list).reverse();
    $('c-tx-empty').hidden = list.length > 0;
    $('c-tx-table').hidden = list.length === 0;
    var nI = x.i ? x.i.rows.length : 0;
    $('c-tx-count').textContent = list.length ? list.length + (list.length === 1 ? ' operación' : ' operaciones') + (nI ? ' · ' + nI + ' de IBIT (se cargan en CEDEARs)' : '') : '';
    $('c-tx-body').innerHTML = list.map(function (e) {
      var date, type, via, qtyCell, ars, rate, usd, units, unitName, extra = '', act;
      if (e.k === 'd') {
        var o = e.o, id = esc(o.id);
        date = o.date; type = o.type; via = 'Directo'; ars = o.ars; rate = Q.opRate(o, ref); usd = rate > 0 ? o.ars / rate : null;
        units = o.qty; unitName = 'por BTC'; qtyCell = btcH(o.qty) + ' BTC';
        act = confirmId === o.id
          ? '<button type="button" class="quiet danger" data-cdel="' + id + '">¿Seguro? Borrar</button><button type="button" class="quiet" data-ccancel="1">Cancelar</button>'
          : '<button type="button" class="quiet" data-cask="' + id + '" aria-label="Borrar operación de BTC del ' + esc(dateAr(o.date)) + '">Borrar</button>';
      } else {
        // IBIT: cantidad y precio del CEDEAR; el precio de BTC de ese día queda como referencia.
        var r = e.r;
        date = r.t.date; type = r.t.type; via = 'IBIT'; ars = r.a; rate = r.r; usd = r.usd;
        units = r.t.qty; unitName = 'por CEDEAR'; qtyCell = qtyH(r.t.qty) + ' IBIT';
        if (r.b) extra = '<span class="sub">BTC a ' + usd0R.format(r.b) + '</span>';
        act = '<span class="muted" style="font-size:12px">En CEDEARs</span>';
      }
      return '<tr><td class="num">' + esc(dateAr(date)) + '</td>' +
        '<td class="l"><span class="tag ' + (type === 'sell' ? 'sell' : '') + '">' + (type === 'sell' ? 'Venta' : 'Compra') + '</span></td>' +
        '<td class="l">' + via + extra + '</td>' +
        '<td class="num">' + qtyCell + '</td><td class="num">' + ars2.format(ars) + '</td>' +
        '<td class="num">' + ars0R.format(ars / units) + '<span class="sub">' + unitName + '</span></td>' +
        '<td class="num">' + (rate > 0 ? plain(rate) : '—') + '</td>' +
        '<td class="num">' + (usd != null ? (e.k === 'd' ? usd0R : usd2R).format(usd / units) : '—') + '<span class="sub">' + unitName + '</span></td>' +
        '<td class="num">' + (usd != null ? usd2.format(usd) : '—') + '</td><td>' + act + '</td></tr>';
    }).join('');
  }

  /* ---------- Evolución de BTC directo + IBIT, en el dólar elegido ---------- */
  function paintChart() {
    var box = $('c-chart'), note = $('c-chart-note'), tip = $('c-tip'), ref = S.cryptoRef;
    box.innerHTML = ''; tip.style.display = 'none';
    var first = State.btcFrom();
    if (!first) { note.textContent = 'Cargá operaciones de BTC o IBIT para ver la evolución.'; return; }
    var btc = cache.btc && cache.btc.s, cr = cache.cripto && cache.cripto.s, ccl = cache.ccl && cache.ccl.s;
    var iEv = C.mergeEvents(State.ibitOps(), S.splits.filter(function (x) { return x.ticker === IBIT; })), ihs = App.history.histSeries(IBIT), ih = ihs && ihs.s;
    if (!btc || !btc.length) { note.textContent = 'Todavía no hay histórico del precio de BTC. Apretá Actualizar precios.'; return; }
    var refS = ref === 'ccl' ? ccl : cr;
    if ((ref === 'ccl' || iEv.length) && (!cr || !refS)) { note.textContent = 'Falta el histórico del dólar cripto' + (ref === 'ccl' ? ' o del CCL' : '') + '. Apretá Actualizar precios.'; return; }
    var dOps = C.sortTx(S.crypto), di = 0, ii = 0, dq = 0, iq = 0, net = 0, lastI = null, pts = [];
    btc.forEach(function (x) {
      var d = x[0]; if (d < first) return;
      while (di < dOps.length && dOps[di].date <= d) {
        var o = dOps[di++], sg = o.type === 'buy' ? 1 : -1, r = Q.opRate(o, ref);
        dq += sg * o.qty; if (dq < 1e-10) dq = 0;
        if (r > 0) net += sg * o.ars / r;
      }
      while (ii < iEv.length && iEv[ii].t.date <= d) {
        var ev = iEv[ii++], t = ev.t;
        if (ev.k === -1) { iq *= t.factor; continue; }
        var s2 = t.type === 'buy' ? 1 : -1;
        iq += s2 * t.qty; net += s2 * t.qty * t.priceArs / B.ibitRate(t, ref); lastI = t.priceArs;
      }
      var unit = x[1], rd = null;
      if (ref === 'ccl' || iq > 0) { var a = C.nearest(cr, d), rr = C.nearest(refS, d); if (!a || !rr) return; rd = rr[1]; if (ref === 'ccl') unit = x[1] * a[1] / rd; }
      var iv = 0;
      if (iq > 0) {
        var hp = ih ? C.nearest(ih, d) : null, ipx = hp ? hp[1] * App.history.adjMult(IBIT, d) : lastI;
        iv = iq * ipx / rd;
      }
      pts.push({ d: d, v: dq * unit + iv, n: net, ms: Date.parse(d + 'T00:00:00') });
    });
    if (pts.length < 2) { note.textContent = 'Hace falta más de un día de datos para dibujar la evolución.'; return; }
    note.textContent = (cache.btc.s[0][0] > first ? 'El histórico de BTC empieza el ' + dateAr(cache.btc.s[0][0]) + '. ' : '') +
      (iEv.length ? (ih && ih.length ? 'Incluye IBIT, valuado al precio del CEDEAR de cada día' + (ihs.est ? ' (estimado con el precio de BTC y ajustado a tus compras).' : '.') : 'Incluye IBIT; sin su histórico se valúa al último precio operado.') : '');
    App.chart.drawLineChart(box, tip, pts);
  }

  /* ---------- Formulario de BTC ---------- */
  var touched = { cripto: false, ccl: false }, seqN = 0, market = null; // market: precio de BTC en USD ese día
  function autofill() {
    var seq = ++seqN, d = $('c-date').value;
    if (!d) { $('c-hint').textContent = ''; return; }
    $('c-hint').textContent = 'Buscando precio de BTC, dólar cripto y CCL…';
    Promise.allSettled([Q.btcOn(d), Q.criptoOn(d), Q.cclOn(d)]).then(function (r) {
      if (seq !== seqN) return;
      var msg = [];
      market = r[0].status === 'fulfilled' ? r[0].value.v : null;
      if (r[1].status === 'fulfilled') { if (!touched.cripto) $('c-cripto').value = plain(r[1].value.v); msg.push('Dólar cripto: ' + r[1].value.src); }
      else msg.push('No se pudo traer el dólar cripto. Cargalo a mano.');
      if (r[2].status === 'fulfilled') { if (!touched.ccl) $('c-ccl').value = plain(r[2].value.v); msg.push('CCL: ' + r[2].value.src); }
      else msg.push('No se pudo traer el CCL (es opcional).');
      if (r[0].status === 'fulfilled') msg.push('Mercado: ' + r[0].value.src);
      $('c-hint').textContent = msg.join(' · '); updatePreview();
    });
  }
  function updatePreview() {
    var q = parseBtc($('c-qty').value), a = parseNum($('c-ars').value), cr = parseNum($('c-cripto').value), out = [];
    if (q > 0 && a > 0) {
      var unitArs = a / q;
      out.push(ars0R.format(unitArs) + ' por BTC');
      if (cr > 0) {
        out.push(usd0R.format(unitArs / cr) + ' por BTC en dólar cripto', 'total ' + usd2R.format(a / cr));
        if (market > 0) {
          var sp = unitArs / cr / market - 1;
          out.push(pct(sp) + ' vs. precio de mercado' + ($('c-type').value === 'buy' ? (sp > 0 ? ' (lo que cobra la app)' : '') : ''));
        }
      }
    } else if (cr > 0 && market > 0) out.push('Precio de mercado ese día: ' + ars0R.format(market * cr) + ' por BTC');
    $('c-preview').textContent = out.join(' · ');
  }
  function submit(e) {
    e.preventDefault();
    var type = $('c-type').value, date = $('c-date').value;
    var qty = parseBtc($('c-qty').value), ars = parseNum($('c-ars').value), cr = parseNum($('c-cripto').value), ccl = parseNum($('c-ccl').value);
    var err = '';
    if (!date || date > todayIso()) err = 'Elegí una fecha que no sea futura.';
    else if (!(qty > 0)) err = 'Ingresá la cantidad de BTC, por ejemplo 0,0015.';
    else if (!(ars > 0)) err = 'Faltan los pesos ' + (type === 'sell' ? 'cobrados.' : 'pagados.');
    else if (!(cr > 0)) err = 'Falta el dólar cripto de esa fecha.';
    var o = { id: 'c' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), date: date, type: type, asset: 'BTC', qty: qty, ars: ars, cripto: cr, ccl: ccl > 0 ? ccl : null };
    if (!err && C.calcCrypto(S.crypto.concat([o]), function (x) { return x.cripto; }).bad) err = 'Con esa venta tendrías BTC negativo al ' + dateAr(date) + '.';
    $('c-err').textContent = err;
    if (err) return;
    S.crypto.push(o); confirmId = null; App.file.persist();
    $('c-qty').value = ''; $('c-ars').value = ''; $('c-preview').textContent = '';
    App.paintAll(); App.market.refreshPrices(false);
    $('c-qty').focus();
  }

  function init() {
    $('c-date').value = todayIso(); $('c-date').max = todayIso();

    $('c-ref').addEventListener('change', function (e) { S.cryptoRef = e.target.value === 'ccl' ? 'ccl' : 'cripto'; App.file.persist(); App.paintAll(); });
    $('btc-now').addEventListener('change', function (e) { var n = parseNum(e.target.value); Q.manual.btc = n > 0 ? n : null; Q.saveManual(); App.paintAll(); });
    $('cripto-now').addEventListener('change', function (e) { var n = parseNum(e.target.value); Q.manual.cripto = n > 0 ? n : null; Q.saveManual(); App.paintAll(); });

    // Borrar operación de BTC directo (con confirmación)
    $('c-tx-body').addEventListener('click', function (e) {
      var b = e.target.closest('button'); if (!b) return;
      if (b.hasAttribute('data-cask')) { confirmId = b.getAttribute('data-cask'); paintTx(); }
      else if (b.hasAttribute('data-ccancel')) { confirmId = null; paintTx(); }
      else if (b.hasAttribute('data-cdel')) {
        var id = b.getAttribute('data-cdel'), next = S.crypto.filter(function (o) { return o.id !== id; });
        confirmId = null;
        var bad = C.calcCrypto(next, function (o) { return o.cripto; }).bad;
        if (bad) { $('c-err').textContent = 'No se puede borrar esa compra: la venta del ' + dateAr(bad.date) + ' quedaría sin BTC suficiente.'; paintTx(); return; }
        S.crypto = next; App.file.persist(); App.paintAll();
      }
    });

    // Formulario
    $('c-date').addEventListener('change', function () { touched.cripto = false; touched.ccl = false; $('c-cripto').value = ''; $('c-ccl').value = ''; autofill(); });
    $('c-type').addEventListener('change', function () { $('c-ars-label').textContent = $('c-type').value === 'sell' ? 'Pesos cobrados (total)' : 'Pesos pagados (total)'; updatePreview(); });
    $('c-cripto').addEventListener('input', function () { touched.cripto = true; updatePreview(); });
    $('c-ccl').addEventListener('input', function () { touched.ccl = true; });
    $('c-qty').addEventListener('input', updatePreview);
    $('c-ars').addEventListener('input', updatePreview);
    $('c-form').addEventListener('submit', submit);
  }

  App.views = App.views || {};
  App.views.bitcoin = { init: init, paint: paint, autofill: autofill };
})(window.App);
