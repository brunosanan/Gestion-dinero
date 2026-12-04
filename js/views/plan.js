/* Panel "¿Qué compro este mes?" (pestaña Aportes): objetivos, mínimos y la compra sugerida.
   El cálculo está en model/plan.js; acá solo se muestra y se editan los objetivos. */
(function (App) {
  var $ = App.dom.$, esc = App.dom.esc, F = App.format;
  var ars0 = F.ars0, ars0R = F.ars0R, pct = F.pct, plain = F.plain, qtyH = F.qtyH, todayIso = F.todayIso, parseNum = F.parseNum;
  var State = App.state, S = State.data, IBIT = State.IBIT, P = App.plan;

  // Objetivos y mínimos que estás editando y todavía no guardaste (null = usar los guardados).
  var draftTargets = null, draftMins = null;
  function targets() { return draftTargets || S.targets; }
  function mins() { return draftMins || S.minBuy; }

  function paint() {
    var tg = targets(), mn = mins(), G = P.planGroups(tg), t = G.t;
    $('p-via').value = S.btcVia;
    // Monto sugerido: la meta del mes pasada a pesos, redondeada a miles.
    if (!$('p-ars').value && document.activeElement !== $('p-ars')) {
      var goal = App.aportes.goalFor(todayIso().slice(0, 7));
      if (goal && t.ccl) $('p-ars').value = plain(Math.round(goal * t.ccl.v / 1000) * 1000);
    }
    var sumT = P.sumTargets(tg);
    $('t-body').innerHTML = G.keys.map(function (k) {
      var now = t.value > 0 && G.vals[k] ? G.vals[k] / t.value : 0;
      return '<tr><td class="l" style="font-weight:600">' + esc(P.groupName(k)) + '</td>' +
        '<td class="num"><input class="num" type="text" inputmode="decimal" data-tg="' + esc(k) + '" value="' + (tg[k] ? esc(plain(tg[k])) : '') + '" placeholder="0" aria-label="Objetivo % de ' + esc(P.groupName(k)) + '"></td>' +
        '<td class="num"><input class="num" type="text" inputmode="decimal" data-min="' + esc(k) + '" value="' + (mn[k] ? esc(plain(mn[k])) : '') + '" placeholder="' + (k === 'BTC' && S.btcVia === 'BTC' ? '$' : '0') + '" aria-label="Compra mínima de ' + esc(P.groupName(k)) + '"></td>' +
        '<td class="num">' + pct(now).replace('+', '') + '</td></tr>';
    }).join('');
    $('t-foot').innerHTML = '<tr><td class="l">Suma</td><td class="num ' + (Math.abs(sumT - 100) < 0.01 ? '' : 'loss') + '">' + plain(sumT) + '%</td><td></td><td></td></tr>';
    paintResult(G);
  }

  function paintResult(G) {
    var note = $('plan-note'), body = $('plan-body'), foot = $('plan-foot'), mn = mins(), tg = targets();
    body.innerHTML = ''; foot.innerHTML = '';
    var r = P.computePlan({ groups: G, targets: tg, mins: mn, ars: parseNum($('p-ars').value), via: S.btcVia });
    if (r.error) { note.textContent = r.error; return; }
    body.innerHTML = r.rows.map(function (row) {
      var what = row.units !== null ? qtyH(row.units) + ' ' + (row.k === 'BTC' ? IBIT : row.k) : (row.pesos > 0 ? 'BTC' : '—');
      return '<tr><td class="l" style="font-weight:600">' + esc(P.groupName(row.k)) + '</td>' +
        '<td class="num">' + (row.pesos > 0 ? what : '<span class="muted">nada</span>') + (mn[row.k] ? '<span class="sub">mínimo ' + esc(row.units !== null ? plain(mn[row.k]) : ars0R.format(mn[row.k])) + '</span>' : '') + '</td>' +
        '<td class="num">' + (row.pesos > 0 ? ars0.format(row.pesos) : '—') + '</td>' +
        '<td class="num">' + pct(row.after).replace('+', '') + '<span class="sub">objetivo ' + plain(tg[row.k]) + '%</span></td></tr>';
    }).join('');
    foot.innerHTML = '<tr><td class="l">Total</td><td></td><td class="num">' + ars0.format(r.used) + '</td><td></td></tr>';
    note.textContent = (r.left >= 1 ? 'Te sobran ' + ars0.format(r.left) + ' que no alcanzan para otro CEDEAR. ' : '') +
      'Con precios de hoy y el CCL a ' + plain(r.ccl.v) + '. Los precios cambian: revisá antes de comprar.';
  }

  function init() {
    $('p-ars').addEventListener('input', function () { paintResult(P.planGroups(targets())); });
    $('p-via').addEventListener('change', function () { S.btcVia = $('p-via').value === 'BTC' ? 'BTC' : 'IBIT'; App.file.persist(); paint(); });
    $('t-body').addEventListener('change', function (e) {
      var mk = e.target.getAttribute && e.target.getAttribute('data-min');
      if (mk) {
        draftMins = draftMins || Object.assign({}, S.minBuy);
        var mv = parseNum(e.target.value); if (mv > 0) draftMins[mk] = mv; else delete draftMins[mk];
        $('t-msg').textContent = 'Sin guardar'; paint(); return;
      }
      var k = e.target.getAttribute && e.target.getAttribute('data-tg'); if (!k) return;
      draftTargets = draftTargets || Object.assign({}, S.targets);
      var v = parseNum(e.target.value); if (v > 0) draftTargets[k] = v; else delete draftTargets[k];
      $('t-msg').textContent = 'Sin guardar'; paint();
    });
    $('t-save').addEventListener('click', function () {
      S.targets = State.cleanTargets(draftTargets || S.targets); draftTargets = null;
      S.minBuy = State.cleanMins(draftMins || S.minBuy); draftMins = null;
      App.file.persist(); $('t-msg').textContent = 'Guardado en tu cartera'; paint();
    });
    $('t-excel').addEventListener('click', function () { draftTargets = Object.assign({}, P.EXCEL_TARGETS); $('t-msg').textContent = 'Sin guardar'; paint(); });
  }

  App.views = App.views || {};
  App.views.plan = { init: init, paint: paint };
})(window.App);
