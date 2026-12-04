/* Pestaña Total: resumen de toda la cartera, evolución, composición (torta) y variación del día. */
(function (App) {
  var $ = App.dom.$, esc = App.dom.esc, setV = App.dom.setV, F = App.format;
  var usd0 = F.usd0, usd0R = F.usd0R, ars0 = F.ars0, ars2R = F.ars2R;
  var signed = F.signed, pct = F.pct, cls = F.cls, btcH = F.btcH, dateAr = F.dateAr;
  var State = App.state, S = State.data, IBIT = State.IBIT, T = App.total;

  function paint() {
    var t = T.totalData(), has = t.items.length > 0;
    setV('t-value', has ? usd0.format(t.value) : '—', 'v num');
    setV('t-value-sub', has ? ars0.format(t.ars) + ' en pesos' + (t.missing.length ? ' · sin precio: ' + t.missing.join(', ') : '') : (t.open ? 'Faltan precios o el CCL de hoy' : 'Todavía no hay posiciones'));
    setV('t-cost', t.open ? usd0.format(t.costAll) : '—', 'v num');
    setV('t-cost-sub', t.open ? t.open + (t.open === 1 ? ' activo' : ' activos') + (t.btcCostGap ? ' · sin el BTC (falta CCL de alguna compra)' : '') : '');
    if (has && t.costOk) {
      var pnl = t.value - t.cost;
      setV('t-pnl', signed(pnl, usd0), 'v num ' + cls(pnl));
      setV('t-pnl-sub', (t.cost > 0 ? pct(pnl / t.cost) + ' sobre el costo' : '') + (Math.abs(t.realized) > 0.005 ? ' · realizado ' + signed(t.realized, usd0) : ''));
    } else { setV('t-pnl', '—', 'v num'); setV('t-pnl-sub', has ? 'Falta el CCL de alguna compra de BTC' : ''); }
    var b = t.items.filter(function (i) { return i.key === 'BTC'; })[0];
    // TIR de toda la cartera: CEDEARs y BTC al CCL, con el valor de hoy al final.
    var irr = has && !t.missing.length ? App.returns.irrOf(App.cedears.cedearFlows(null).concat(App.bitcoin.btcFlows()), t.value) : null;
    if (irr && !irr.short) {
      setV('t-irr', pct(irr.r) + ' anual', 'v num ' + cls(irr.r));
      setV('t-irr-sub', 'En dólares, desde ' + dateAr(irr.first) + ', según cuándo pusiste cada peso');
    } else { setV('t-irr', '—', 'v num'); setV('t-irr-sub', irr && irr.short ? 'Hace falta al menos 3 meses de historia' : has ? 'Faltan precios de hoy' : ''); }
    setV('t-mix', has ? pct(b ? b.usd / t.value : 0).replace('+', '') : '—', 'v num');
    var ib = t.items.filter(function (i) { return i.key === IBIT; })[0];
    setV('t-mix-sub', has ? 'CEDEARs ' + pct((t.value - (b ? b.usd : 0)) / t.value).replace('+', '') + (ib ? ' · con IBIT, BTC ' + pct(((b ? b.usd : 0) + ib.usd) / t.value).replace('+', '') : '') : '');
    paintChart(); paintPie(t); paintDay(t);
  }

  /* ---------- Evolución total: CEDEARs + BTC directo, todo en dólares CCL ---------- */
  function paintChart() {
    var H = App.history, box = $('t-chart'), note = $('t-chart-note'), tip = $('t-tip');
    box.innerHTML = ''; tip.style.display = 'none';
    if (!S.tx.length && !S.crypto.length) { note.textContent = 'Cargá operaciones para ver la evolución.'; return; }
    var A = S.tx.length ? H.cedearPts() : { pts: [], noHist: [], err: '' }, B = H.btcCclPts();
    if ((S.tx.length && A.err && !A.pts.length) || (S.crypto.length && B.err)) { note.textContent = (A.err || B.err) + ' Apretá Actualizar precios.'; return; }
    // Une las dos series por fecha; un día sin dato de una de ellas usa su último valor conocido.
    var dset = {};
    A.pts.concat(B.pts).forEach(function (p) { dset[p.d] = 1; });
    var dates = Object.keys(dset).sort(), ia = -1, ib = -1, pts = [];
    dates.forEach(function (d) {
      while (ia + 1 < A.pts.length && A.pts[ia + 1].d <= d) ia++;
      while (ib + 1 < B.pts.length && B.pts[ib + 1].d <= d) ib++;
      var a = ia >= 0 ? A.pts[ia] : { v: 0, n: 0 }, b = ib >= 0 ? B.pts[ib] : { v: 0, n: 0 };
      pts.push({ d: d, v: a.v + b.v, n: a.n + b.n, ms: Date.parse(d + 'T00:00:00') });
    });
    if (pts.length < 2) { note.textContent = 'Hace falta más de un día de datos para dibujar la evolución.'; return; }
    note.textContent = 'CEDEARs e IBIT al CCL de cada día; BTC pasado a pesos con el dólar cripto y a dólares al CCL. ' + H.estNote(A.est) +
      (A.noHist && A.noHist.length ? 'Sin histórico de ' + A.noHist.join(', ') + ': se valúan al último precio operado.' : '');
    App.chart.drawLineChart(box, tip, pts);
  }

  /* ---------- Composición actual (torta) ---------- */
  function paintPie(t) {
    var box = $('pie'), tip = $('pie-tip'), note = $('pie-note');
    tip.style.display = 'none';
    $('pie-table').hidden = !t.items.length;
    if (!t.items.length || !(t.value > 0)) {
      box.innerHTML = ''; $('pie-body').innerHTML = ''; $('pie-foot').innerHTML = '';
      note.textContent = t.open ? 'Faltan precios o el CCL de hoy para armar el gráfico. Apretá Actualizar precios o cargalos a mano en cada pestaña.' : 'Cargá operaciones en CEDEARs o Bitcoin para ver la composición.';
      return;
    }
    var sl = T.pieSlices(t.items), Cx = 120, Rr = 112, a0 = -Math.PI / 2, g = '';
    sl.forEach(function (x, i) {
      var f = x.usd / t.value, a1 = a0 + f * 2 * Math.PI;
      x.share = f;
      var d = f > 0.9999
        ? 'M' + Cx + ' ' + (Cx - Rr) + 'A' + Rr + ' ' + Rr + ' 0 1 1 ' + Cx + ' ' + (Cx + Rr) + 'A' + Rr + ' ' + Rr + ' 0 1 1 ' + Cx + ' ' + (Cx - Rr) + 'Z'
        : 'M' + Cx + ' ' + Cx + 'L' + (Cx + Rr * Math.cos(a0)).toFixed(2) + ' ' + (Cx + Rr * Math.sin(a0)).toFixed(2) +
          'A' + Rr + ' ' + Rr + ' 0 ' + (f > 0.5 ? 1 : 0) + ' 1 ' + (Cx + Rr * Math.cos(a1)).toFixed(2) + ' ' + (Cx + Rr * Math.sin(a1)).toFixed(2) + 'Z';
      g += '<path data-i="' + i + '" d="' + d + '" fill="' + x.color + '" stroke="var(--surface)" stroke-width="2" stroke-linejoin="round"/>';
      if (f >= 0.06) {
        var am = (a0 + a1) / 2, lr = f > 0.9999 ? 0 : Rr * 0.64;
        g += '<text x="' + (Cx + lr * Math.cos(am)).toFixed(1) + '" y="' + (Cx + lr * Math.sin(am) + 4).toFixed(1) + '" text-anchor="middle" font-size="12" font-weight="600" fill="' + x.ink + '" font-family="IBM Plex Sans, sans-serif" pointer-events="none">' +
          esc(pct(f).replace('+', '')) + '</text>';
      }
      a0 = a1;
    });
    box.innerHTML = '<svg viewBox="0 0 240 240" role="img" aria-label="Composición de la cartera por activo. Los valores están en la tabla.">' + g + '</svg>';
    $('pie-body').innerHTML = sl.map(function (x, i) {
      var sub = x.key === 'BTC' ? '<span class="sub">' + btcH(x.qty) + ' BTC</span>' : x.members ? '<span class="sub">' + esc(x.members.join(', ')) + '</span>' : '';
      return '<tr data-i="' + i + '"><td class="l" style="font-weight:600"><span class="sw" style="background:' + x.color + '"></span>' + esc(x.name) + sub + '</td>' +
        '<td class="num">' + usd0.format(x.usd) + '</td><td class="num">' + ars0.format(x.ars) + '</td><td class="num">' + pct(x.share).replace('+', '') + '</td></tr>';
    }).join('');
    $('pie-foot').innerHTML = '<tr><td class="l">Total</td><td class="num">' + usd0.format(t.value) + '</td><td class="num">' + ars0.format(t.ars) + '</td><td class="num">100%</td></tr>';
    note.textContent = (t.missing.length ? 'Sin precio actual, no entran en el total: ' + t.missing.join(', ') + '. ' : '') +
      (t.items.some(function (i) { return i.key === 'BTC'; }) ? 'El BTC se valúa en pesos con el dólar cripto y se pasa a dólares al CCL de hoy, igual que los CEDEARs.' : '');
    // Resaltar una porción al pasar el mouse por la torta o por la tabla.
    var paths = box.querySelectorAll('path'), rows = $('pie-body').querySelectorAll('tr');
    function hi(i) {
      paths.forEach(function (p, k) { p.style.opacity = i === null || k === i ? 1 : 0.4; });
      rows.forEach(function (r, k) { r.classList.toggle('dim', i !== null && k !== i); });
      if (i === null) { tip.style.display = 'none'; return; }
      var x = sl[i];
      tip.innerHTML = '<b>' + esc(x.name) + '</b> · ' + esc(pct(x.share).replace('+', '')) + (F.isHidden() ? '' : ' · ' + esc(usd0.format(x.usd)) + ' · ' + esc(ars0.format(x.ars)));
      tip.style.display = 'block';
    }
    paths.forEach(function (p, k) { p.addEventListener('mouseenter', function () { hi(k); }); p.addEventListener('mouseleave', function () { hi(null); }); });
    rows.forEach(function (r, k) { r.addEventListener('mouseenter', function () { hi(k); }); r.addEventListener('mouseleave', function () { hi(null); }); });
  }

  /* ---------- Variación del día ---------- */
  function paintDay(t) {
    var ccl = t.ccl, rows = [], missing = [], whens = {};
    t.items.forEach(function (it) {
      var d = it.key === 'BTC' ? T.dayChangeBtc() : T.dayChangeCedear(it.key);
      if (!d) { missing.push(it.name); return; }
      // Lo que se movió hoy tu posición: valor actual × var / (1 + var).
      var dArs = it.ars * d.pct / (1 + d.pct), dUsd = ccl ? dArs / ccl.v : null;
      if (it.key !== 'BTC') whens[d.when] = 1;
      rows.push({ it: it, d: d, dArs: dArs, dUsd: dUsd });
    });
    $('day-table').hidden = !rows.length;
    if (!rows.length) {
      $('day-body').innerHTML = ''; $('day-foot').innerHTML = '';
      $('day-note').textContent = t.items.length ? 'Todavía no hay datos para calcular la variación. Apretá Actualizar precios.' : 'Cuando tengas posiciones, acá vas a ver cuánto se movieron hoy.';
      return;
    }
    rows.sort(function (a, b) { return b.d.pct - a.d.pct; });
    var maxAbs = Math.max.apply(null, rows.map(function (r) { return Math.abs(r.d.pct); })) || 1;
    $('day-body').innerHTML = rows.map(function (r) {
      var p = r.d.pct, w = Math.max(Math.abs(p) / maxAbs * 50, Math.abs(p) > 0 ? 1.5 : 0);
      var price = r.it.key === 'BTC' ? (r.d.px ? usd0R.format(r.d.px) : '—') : ars2R.format(r.d.px);
      return '<tr><td class="l" style="font-weight:600">' + esc(r.it.name) + (r.it.key === 'BTC' ? '<span class="sub" style="font-weight:400">24 h</span>' : r.d.when !== 'hoy' ? '<span class="sub" style="font-weight:400">' + esc(r.d.when) + '</span>' : '') + '</td>' +
        '<td class="num">' + price + '</td>' +
        '<td class="num ' + cls(p) + '">' + pct(p) + '</td>' +
        '<td class="bar-cell" style="width:45%"><div class="day-bar"><span class="' + (p >= 0 ? 'up' : 'down') + '" style="width:' + w.toFixed(1) + '%"></span></div></td></tr>';
    }).join('');
    $('day-foot').innerHTML = '';
    var w = Object.keys(whens).filter(function (k) { return k !== 'hoy'; });
    $('day-note').textContent = (w.length ? 'Sin precio en vivo: se muestra la ' + w.join(', ') + '. ' : '') +
      (missing.length ? 'Sin datos para: ' + missing.join(', ') + '.' : '');
  }

  App.views = App.views || {};
  App.views.total = { paint: paint };
})(window.App);
