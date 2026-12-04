/* Pestaña CEDEARs: resumen, gráfico, posiciones, formulario de operaciones y lista de operaciones. */
(function (App) {
  var $ = App.dom.$, esc = App.dom.esc, setV = App.dom.setV, F = App.format;
  var usd0 = F.usd0, usd0R = F.usd0R, usd2R = F.usd2R, ars0 = F.ars0, ars2R = F.ars2R;
  var signed = F.signed, pct = F.pct, plain = F.plain, cls = F.cls, qtyH = F.qtyH, dateAr = F.dateAr, todayIso = F.todayIso, parseNum = F.parseNum;
  var State = App.state, S = State.data, IBIT = State.IBIT, Q = App.quotes, H = App.history;

  var confirmId = null; // operación con el "¿Seguro? Borrar" abierto

  function paint() { paintSummary(); paintPositions(); paintTx(); paintChart(); updatePreview(); }

  /* ---------- Resumen ---------- */
  function paintSummary() {
    var s = App.cedears.summary();
    var unp = s.rows.length - s.priced.length;
    setV('s-value', s.priced.length ? usd0.format(s.value) : '—', 'v num');
    setV('s-value-sub', s.priced.length ? ars0.format(s.valueArs) + ' en pesos' + (unp ? ' · faltan ' + unp + ' precios' : '') : (s.rows.length ? 'Falta el precio actual o el CCL de hoy' : ''));
    setV('s-cost', s.rows.length ? usd0.format(s.costAll) : '—', 'v num');
    setV('s-cost-sub', s.rows.length ? s.rows.length + (s.rows.length === 1 ? ' posición abierta' : ' posiciones abiertas') : '');
    if (s.priced.length) {
      var unreal = s.value - s.costPriced;
      setV('s-pnl', signed(unreal, usd0), 'v num ' + cls(unreal));
      var real = s.pos.realizedUsd;
      setV('s-pnl-sub', (s.costPriced > 0 ? pct(unreal / s.costPriced) + ' sobre el costo' : '') + (Math.abs(real) > 0.005 ? ' · realizado ' + signed(real, usd0) : ''));
    } else { setV('s-pnl', '—', 'v num'); setV('s-pnl-sub', ''); }
    var c = s.ccl, inp = $('ccl-now');
    if (document.activeElement !== inp) inp.value = c ? plain(c.v) : '';
    setV('ccl-sub', c ? (c.src === 'manual' ? 'Cargado a mano. Borralo para usar el de la API.' : 'Venta' + (c.date ? ' del ' + dateAr(c.date) : '')) : 'No se pudo traer. Escribilo a mano.');
  }

  /* ---------- Posiciones ---------- */
  function irrCell(x) {
    if (!x) return '<td class="num">—</td>';
    if (x.short) return '<td class="num muted" title="Menos de 3 meses: no se anualiza">—</td>';
    return '<td class="num ' + cls(x.r) + '">' + pct(x.r) + '</td>';
  }
  function paintPositions() {
    var s = App.cedears.summary(), irrOf = App.returns.irrOf, flows = App.cedears.cedearFlows;
    $('pos-empty').hidden = s.rows.length > 0;
    $('pos-body').innerHTML = s.rows.map(function (r) {
      var p = r.p, t = esc(p.ticker);
      // Igual que "Valor": dólares arriba, pesos abajo. El precio en USD usa el CCL de hoy.
      var srcNote = r.px && r.px.src === 'hist' ? ' · cierre ' + esc(dateAr(r.px.date)) : r.px && r.px.src === 'manual' ? ' · a mano' : '';
      var pxCell = r.px
        ? (s.ccl ? usd2R.format(r.px.v / s.ccl.v) + '<span class="sub">' + ars2R.format(r.px.v) + srcNote + '</span>'
                 : ars2R.format(r.px.v) + '<span class="sub">falta CCL de hoy' + srcNote + '</span>')
        : '<input class="num" type="text" inputmode="decimal" data-mpx="' + t + '" placeholder="Precio ARS" aria-label="Precio actual de ' + t + '">';
      var ie = p.ticker === IBIT ? App.bitcoin.ibitEntry() : null;
      return '<tr><td style="font-weight:600">' + t + (ie ? '<span class="sub" style="font-weight:400">BTC prom. ' + usd0R.format(ie) + '</span>' : '') + '</td><td class="num">' + qtyH(p.qty) + '</td>' +
        '<td class="num">' + usd2R.format(p.avgUsd) + '<span class="sub">' + ars2R.format(p.costArs / p.qty) + '</span></td>' +
        '<td class="num">' + pxCell + '</td>' +
        '<td class="num">' + (r.valueUsd != null ? usd0.format(r.valueUsd) + '<span class="sub">' + ars0.format(r.valueArs) + '</span>' : '—') + '</td>' +
        '<td class="num ' + (r.pnl != null ? cls(r.pnl) : '') + '">' + (r.pnl != null ? signed(r.pnl, usd0) : '—') + '</td>' +
        '<td class="num ' + (r.pct != null ? cls(r.pct) : '') + '">' + (r.pct != null ? pct(r.pct) : '—') + '</td>' +
        irrCell(r.valueUsd != null ? irrOf(flows(p.ticker), r.valueUsd) : null) +
        '<td class="num">' + (r.valueUsd != null && s.value > 0 ? pct(r.valueUsd / s.value).replace('+', '') : '—') + '</td></tr>';
    }).join('');
    var f = '';
    if (s.rows.length) {
      var unreal = s.value - s.costPriced;
      f = '<tr><td>Total</td><td></td><td></td><td></td><td class="num">' + (s.priced.length ? usd0.format(s.value) : '—') + '</td>' +
        '<td class="num ' + (s.priced.length ? cls(unreal) : '') + '">' + (s.priced.length ? signed(unreal, usd0) : '—') + '</td>' +
        '<td class="num ' + (s.priced.length && s.costPriced > 0 ? cls(unreal) : '') + '">' + (s.priced.length && s.costPriced > 0 ? pct(unreal / s.costPriced) : '—') + '</td>' +
        irrCell(s.priced.length === s.rows.length ? irrOf(flows(null), s.value) : null) + '<td></td></tr>';
    }
    $('pos-foot').innerHTML = f;
  }

  /* ---------- Operaciones ---------- */
  function paintTx() {
    var list = App.calc.sortTx(S.tx).reverse();
    $('tx-empty').hidden = list.length > 0;
    $('tx-table').hidden = list.length === 0;
    $('tx-count').textContent = list.length ? list.length + (list.length === 1 ? ' operación' : ' operaciones') : '';
    $('tx-body').innerHTML = list.map(function (t) {
      var id = esc(t.id), unit = t.priceArs / t.ccl;
      var act = confirmId === t.id
        ? '<button type="button" class="quiet danger" data-del="' + id + '">¿Seguro? Borrar</button><button type="button" class="quiet" data-cancel="1">Cancelar</button>'
        : '<button type="button" class="quiet" data-ask="' + id + '" aria-label="Borrar operación de ' + esc(t.ticker) + '">Borrar</button>';
      var btcThen = t.ticker === IBIT ? Q.btcAt(t.date) : null;
      return '<tr><td class="num">' + esc(dateAr(t.date)) + '</td>' +
        '<td class="l"><span class="tag ' + (t.type === 'sell' ? 'sell' : '') + '">' + (t.type === 'sell' ? 'Venta' : 'Compra') + '</span></td>' +
        '<td class="l" style="font-weight:600">' + esc(t.ticker) + (btcThen ? '<span class="sub" style="font-weight:400">BTC a ' + usd0R.format(btcThen) + '</span>' : '') + '</td>' +
        '<td class="num">' + qtyH(t.qty) + '</td><td class="num">' + ars2R.format(t.priceArs) + '</td>' +
        '<td class="num">' + plain(t.ccl) + '</td><td class="num">' + usd2R.format(unit) + '</td>' +
        '<td class="num">' + usd0.format(unit * t.qty) + '</td><td>' + act + '</td></tr>';
    }).join('');
  }

  /* ---------- Gráfico ---------- */
  function paintChart() {
    var box = $('chart'), note = $('chart-note');
    box.innerHTML = ''; $('tip').style.display = 'none';
    var r = H.cedearPts();
    if (r.err) { note.textContent = r.err; return; }
    note.textContent = H.estNote(r.est) + (r.noHist.length ? 'Sin histórico de ' + r.noHist.join(', ') + ': en el gráfico se valúan al último precio operado.' : '');
    App.chart.drawLineChart(box, $('tip'), r.pts);
  }

  /* ---------- Formulario ---------- */
  var touched = { price: false, ccl: false }, fillSeq = 0;
  var tickerVal = function () { return $('f-ticker').value.trim().toUpperCase(); };
  function setHint(t) { $('f-hint').textContent = t; }

  // Completa precio y CCL según ticker y fecha (sin pisar lo que el usuario ya escribió).
  function autofill() {
    var seq = ++fillSeq, t = tickerVal(), d = $('f-date').value;
    if (!State.TICKER_RE.test(t) || !d) { setHint(''); return; }
    setHint('Buscando precio y CCL…');
    Promise.allSettled([Q.priceOn(t, d), Q.cclOn(d)]).then(function (r) {
      if (seq !== fillSeq) return;
      var msg = [];
      if (r[0].status === 'fulfilled') { if (!touched.price) $('f-price').value = plain(r[0].value.v); msg.push('Precio: ' + r[0].value.src); }
      else msg.push('No se pudo traer el precio (' + r[0].reason.message + '). Cargalo a mano.');
      if (r[1].status === 'fulfilled') { if (!touched.ccl) $('f-ccl').value = plain(r[1].value.v); msg.push('CCL: ' + r[1].value.src); }
      else msg.push('No se pudo traer el CCL (' + r[1].reason.message + '). Cargalo a mano.');
      setHint(msg.join(' · ')); updatePreview();
    });
  }
  function updatePreview() {
    var p = parseNum($('f-price').value), c = parseNum($('f-ccl').value), q = parseNum($('f-qty').value);
    if (p > 0 && c > 0) {
      $('f-preview').textContent = usd2R.format(p / c) + ' por CEDEAR' + (q > 0 ? ' · total ' + usd2R.format(q * p / c) : '');
    } else $('f-preview').textContent = '';
  }
  function submit(e) {
    e.preventDefault();
    var type = $('f-type').value, date = $('f-date').value, ticker = tickerVal();
    var qty = parseNum($('f-qty').value), price = parseNum($('f-price').value), ccl = parseNum($('f-ccl').value);
    var err = '';
    if (!date || date > todayIso()) err = 'Elegí una fecha que no sea futura.';
    else if (!State.TICKER_RE.test(ticker)) err = 'Ingresá el ticker, por ejemplo AAPL.';
    else if (!(qty > 0) || Math.floor(qty) !== qty) err = 'La cantidad tiene que ser un entero mayor a cero.';
    else if (!(price > 0)) err = 'Falta el precio en pesos.';
    else if (!(ccl > 0)) err = 'Falta el CCL de esa fecha.';
    var t = { id: 't' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), date: date, type: type, ticker: ticker, qty: qty, priceArs: price, ccl: ccl };
    if (!err) {
      var bad = App.calc.calcPositions(S.tx.concat([t]), S.splits).bad;
      if (bad) err = 'Con esa venta tendrías cantidad negativa de ' + bad.ticker + ' al ' + dateAr(bad.date) + '.';
    }
    $('f-err').textContent = err;
    if (err) return;
    S.tx.push(t); confirmId = null; App.file.persist();
    $('f-qty').value = ''; $('f-price').value = ''; $('f-ccl').value = ''; $('f-ticker').value = '';
    touched.price = false; touched.ccl = false; setHint(''); $('f-preview').textContent = '';
    App.paintAll(); App.market.refreshPrices(false);
    $('f-ticker').focus();
  }

  function init() {
    $('f-date').value = todayIso(); $('f-date').max = todayIso();

    // CCL de hoy escrito a mano
    $('ccl-now').addEventListener('change', function (e) {
      var n = parseNum(e.target.value);
      Q.manual.ccl = n > 0 ? n : null; Q.saveManual(); App.paintAll();
    });
    // Precio actual escrito a mano (cuando no hay precio de la API)
    $('pos-body').addEventListener('change', function (e) {
      var t = e.target.getAttribute && e.target.getAttribute('data-mpx');
      if (!t) return;
      var n = parseNum(e.target.value);
      if (n > 0) { Q.manual.px[t] = n; Q.saveManual(); App.paintAll(); }
    });
    // Borrar operación (con confirmación)
    $('tx-body').addEventListener('click', function (e) {
      var b = e.target.closest('button'); if (!b) return;
      if (b.hasAttribute('data-ask')) { confirmId = b.getAttribute('data-ask'); paintTx(); }
      else if (b.hasAttribute('data-cancel')) { confirmId = null; paintTx(); }
      else if (b.hasAttribute('data-del')) {
        var id = b.getAttribute('data-del');
        var next = S.tx.filter(function (t) { return t.id !== id; });
        var bad = App.calc.calcPositions(next, S.splits).bad;
        confirmId = null;
        if (bad) { $('f-err').textContent = 'No se puede borrar esa compra: después hay una venta de ' + bad.ticker + ' que quedaría sin respaldo.'; paintTx(); return; }
        S.tx = next; App.file.persist(); App.paintAll();
      }
    });
    // Formulario
    ['f-ticker', 'f-date', 'f-type'].forEach(function (id) {
      $(id).addEventListener('change', function () { touched.price = false; touched.ccl = false; if (id !== 'f-type') { $('f-price').value = ''; $('f-ccl').value = ''; } autofill(); });
    });
    $('f-price').addEventListener('input', function () { touched.price = true; updatePreview(); });
    $('f-ccl').addEventListener('input', function () { touched.ccl = true; updatePreview(); });
    $('f-qty').addEventListener('input', updatePreview);
    $('form').addEventListener('submit', submit);
  }

  App.views = App.views || {};
  App.views.cedears = { init: init, paint: paint };
})(window.App);
