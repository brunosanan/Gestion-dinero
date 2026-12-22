/* Pestaña Aportes: resumen, gráfico de barras por mes, meta mensual y detalle por mes.
   (El panel "¿Qué compro este mes?" de esta misma pestaña está en views/plan.js.) */
(function (App) {
  var $ = App.dom.$, esc = App.dom.esc, setV = App.dom.setV, F = App.format;
  var usd0 = F.usd0, pct = F.pct, monthLabel = F.monthLabel, todayIso = F.todayIso, parseNum = F.parseNum;
  var State = App.state, S = State.data, IBIT = State.IBIT, Ap = App.aportes;

  var name = function (k) { return k === 'BTC' ? 'Bitcoin' : k; };
  var goalConfirm = null; // meta con la confirmación de borrar abierta

  function paint() {
    var A = Ap.aportesData(), months = A.months, has = months.length > 0, col = App.total.assetColors();
    $('a-empty').hidden = has; $('a-table').hidden = !has;
    // Resumen
    var cur = todayIso().slice(0, 7), thisM = months.filter(function (r) { return r.m === cur; })[0];
    var thisTot = thisM ? thisM.total : 0, thisGoal = Ap.goalFor(cur);
    setV('a-month', has ? usd0.format(thisTot) : '—', 'v num');
    setV('a-month-sub', thisGoal ? pct(thisTot / thisGoal).replace('+', '') + ' de la meta de ' + usd0.format(thisGoal) : (has ? 'Sin meta cargada' : ''));
    // Promedio desde que pusiste la primera meta (meses cerrados), comparado con la meta promedio de esos meses.
    // Sin meta: desde la primera compra.
    var done = months.filter(function (r) { return r.m < cur; });
    var since = S.goals.length ? S.goals[0].from : (months.length ? months[0].m : null);
    var span = done.filter(function (r) { return r.m >= since; });
    var avg = span.length ? span.reduce(function (x, r) { return x + r.total; }, 0) / span.length : null;
    var avgGoal = span.length && S.goals.length ? span.reduce(function (x, r) { return x + (r.goal || 0); }, 0) / span.length : null;
    setV('a-avg', avg !== null ? usd0.format(avg) : '—', 'v num ' + (avg !== null && avgGoal ? (avg >= avgGoal - 0.5 ? 'gain' : 'loss') : ''));
    setV('a-avg-sub', !span.length ? (since ? 'Desde ' + monthLabel(since, true) + ': todavía sin meses cerrados' : '') :
      'Desde ' + monthLabel(since, true) + ' (' + span.length + (span.length === 1 ? ' mes' : ' meses') + ')' +
      (avgGoal ? ' · ' + pct(avg / avgGoal).replace('+', '') + ' de la meta' : ' · sin meta cargada'));
    var withGoal = done.filter(function (r) { return r.goal; }), hit = withGoal.filter(function (r) { return r.total >= r.goal - 0.5; });
    setV('a-hit', withGoal.length ? hit.length + ' de ' + withGoal.length : '—', 'v num');
    setV('a-hit-sub', withGoal.length ? pct(hit.length / withGoal.length).replace('+', '') + ' de los meses con meta' : 'Cargá una meta abajo');
    var total = months.reduce(function (x, r) { return x + r.total; }, 0);
    setV('a-total', has ? usd0.format(total) : '—', 'v num');
    setV('a-total-sub', has ? 'Desde ' + monthLabel(months[0].m, true) : '');
    // Leyenda. BTC e IBIT comparten color: en la leyenda van juntos.
    var legendKeys = A.assets.filter(function (k) { return !(k === IBIT && A.assets.indexOf('BTC') >= 0); });
    $('a-legend').innerHTML = legendKeys.map(function (k) { return '<span><span class="sw" style="background:' + col(k).color + '"></span>' + esc(k === 'BTC' && A.assets.indexOf(IBIT) >= 0 ? 'Bitcoin / IBIT' : name(k)) + '</span>'; }).join('') +
      (S.goals.length ? '<span><span class="goal-key"></span>Meta</span>' : '');
    paintChart(A, col);
    // Tabla: un mes por fila, del más reciente al más viejo.
    $('a-head').innerHTML = '<tr><th class="l">Mes</th>' + A.assets.map(function (k) { return '<th>' + esc(name(k)) + '</th>'; }).join('') + '<th>Total</th><th>Meta</th></tr>';
    $('a-body').innerHTML = months.slice().reverse().map(function (r) {
      var g = r.goal, ratio = g ? r.total / g : null;
      return '<tr><td class="l">' + esc(monthLabel(r.m, true)) + '</td>' +
        A.assets.map(function (k) { return '<td class="num">' + (r.by[k] >= 0.5 ? usd0.format(r.by[k]) : '<span class="muted">—</span>') + '</td>'; }).join('') +
        '<td class="num" style="font-weight:600">' + usd0.format(r.total) + '</td>' +
        '<td class="num ' + (ratio === null ? '' : ratio >= 0.995 ? 'gain' : r.m === cur ? '' : 'loss') + '">' + (ratio === null ? '—' : pct(ratio).replace('+', '')) + '</td></tr>';
    }).join('');
    // Metas guardadas
    $('goal-table').hidden = !S.goals.length;
    $('goal-body').innerHTML = S.goals.slice().reverse().map(function (g) {
      return '<tr><td class="l">' + esc(monthLabel(g.from, true)) + '</td><td class="num">' + usd0.format(g.usd) + '</td>' +
        '<td>' + App.dom.delBtns(goalConfirm === g.from, ['data-gask', 'data-gdel', 'data-gcancel'], esc(g.from), 'Borrar la meta desde ' + esc(monthLabel(g.from, true))) + '</td></tr>';
    }).join('');
  }

  // Barras apiladas por activo, un mes por barra, con la meta como línea punteada.
  function paintChart(A, col) {
    var HIDE = F.isHidden();
    var box = $('a-chart'), tip = $('a-tip'), note = $('a-chart-note'), months = A.months;
    box.innerHTML = ''; tip.style.display = 'none';
    if (!months.length) { note.textContent = 'Cargá compras para ver tus aportes.'; return; }
    note.textContent = 'BTC pasado a dólares al CCL de cada compra.';
    var W = 720, H = 260, L = 80, R = 14, T = 12, B = 28, n = months.length;
    var hi = 0; months.forEach(function (r) { hi = Math.max(hi, r.total, r.goal || 0); }); hi = hi * 1.08 || 1;
    var band = (W - L - R) / n, bw = Math.max(2, Math.min(40, band * 0.7));
    var Y = function (v) { return T + (hi - v) / hi * (H - T - B); };
    var g = '';
    for (var i = 0; i <= 4; i++) {
      var val = hi * i / 4, y = Y(val);
      g += '<line x1="' + L + '" x2="' + (W - R) + '" y1="' + y.toFixed(1) + '" y2="' + y.toFixed(1) + '" stroke="var(--line)" stroke-width="1"/>' +
        '<text x="' + (L - 8) + '" y="' + (y + 4).toFixed(1) + '" text-anchor="end" font-size="11" fill="var(--muted)" font-family="IBM Plex Mono, monospace">' + (HIDE ? '' : esc(usd0.format(val))) + '</text>';
    }
    var step = Math.ceil(n / 8);
    months.forEach(function (r, idx) {
      var x = L + band * idx + (band - bw) / 2, base = H - B;
      A.assets.forEach(function (k) {
        var v = r.by[k]; if (!v) return;
        var h = (H - T - B) * v / hi, y = base - h;
        g += '<rect x="' + x.toFixed(1) + '" y="' + y.toFixed(1) + '" width="' + bw.toFixed(1) + '" height="' + Math.max(h, 0.5).toFixed(1) + '" fill="' + col(k).color + '" stroke="var(--surface)" stroke-width="1.5" pointer-events="none"/>';
        base = y;
      });
      if (idx % step === 0 || idx === n - 1) g += '<text x="' + (L + band * idx + band / 2).toFixed(1) + '" y="' + (H - 8) + '" text-anchor="middle" font-size="11" fill="var(--muted)" font-family="IBM Plex Mono, monospace">' + esc(monthLabel(r.m)) + '</text>';
      g += '<rect data-i="' + idx + '" x="' + (L + band * idx).toFixed(1) + '" y="' + T + '" width="' + band.toFixed(1) + '" height="' + (H - T - B) + '" fill="transparent"/>';
    });
    // Meta: línea punteada escalonada (un tramo por mes con meta).
    var gp = '';
    months.forEach(function (r, idx) { if (r.goal == null) return; var y = Y(r.goal).toFixed(1); gp += 'M' + (L + band * idx).toFixed(1) + ' ' + y + 'H' + (L + band * (idx + 1)).toFixed(1); });
    if (gp) g += '<path d="' + gp + '" fill="none" stroke="var(--ink)" stroke-width="1.6" stroke-dasharray="5 4" pointer-events="none"/>';
    box.innerHTML = '<svg viewBox="0 0 ' + W + ' ' + H + '" role="img" aria-label="Aportes por mes en dólares, por activo. El detalle está en la tabla de abajo.">' + g + '</svg>';
    box.querySelectorAll('rect[data-i]').forEach(function (el) {
      el.addEventListener('mouseenter', function () {
        var HIDE = F.isHidden();
        var r = months[Number(el.getAttribute('data-i'))];
        var parts = A.assets.filter(function (k) { return r.by[k]; }).map(function (k) {
          return '<span class="sw" style="background:' + col(k).color + '"></span>' + esc(name(k)) + ' ' + (HIDE ? pct(r.by[k] / r.total).replace('+', '') : esc(usd0.format(r.by[k])));
        });
        tip.innerHTML = '<b>' + esc(monthLabel(r.m, true)) + '</b> · ' + (HIDE ? '' : esc(usd0.format(r.total))) + (r.goal ? (HIDE ? '' : ' · ') + pct(r.total / r.goal).replace('+', '') + ' de la meta' : '') +
          (parts.length ? '<br>' + parts.join(' · ') : '');
        tip.style.display = 'block';
      });
      el.addEventListener('mouseleave', function () { tip.style.display = 'none'; });
    });
  }

  function init() {
    $('g-from').value = todayIso().slice(0, 7);
    $('goal-form').addEventListener('submit', function (e) {
      e.preventDefault();
      var v = parseNum($('g-usd').value), m = $('g-from').value, err = '';
      if (!(v >= 0) || $('g-usd').value.trim() === '') err = 'Ingresá la meta en dólares, por ejemplo 600.';
      else if (!/^\d{4}-\d{2}$/.test(m)) err = 'Elegí desde qué mes rige.';
      $('g-err').textContent = err;
      if (err) return;
      S.goals = State.cleanGoals(S.goals.filter(function (g) { return g.from !== m; }).concat([{ from: m, usd: v }]));
      $('g-usd').value = ''; App.state.save(); App.paintAll();
    });
    // Borrar una meta (con confirmación)
    $('goal-body').addEventListener('click', function (e) {
      var b = e.target.closest('button'); if (!b) return;
      if (b.hasAttribute('data-gask')) { goalConfirm = b.getAttribute('data-gask'); paint(); App.dom.refocus($('goal-body'), 'data-gdel', goalConfirm); }
      else if (b.hasAttribute('data-gcancel')) { goalConfirm = null; paint(); App.dom.refocus($('goal-body'), 'data-gask', b.getAttribute('data-gcancel')); }
      else if (b.hasAttribute('data-gdel')) {
        var m = b.getAttribute('data-gdel'); goalConfirm = null;
        S.goals = S.goals.filter(function (g) { return g.from !== m; }); App.state.save(); App.paintAll();
      }
    });
  }

  App.views = App.views || {};
  App.views.aportes = { init: init, paint: paint };
})(window.App);
