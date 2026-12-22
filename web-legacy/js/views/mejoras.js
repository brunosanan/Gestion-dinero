/* Pestaña Mejoras (módulo Gastos): en qué estás gastando de más en los últimos 12 meses.
   Los cálculos están en model/mejoras.js; acá solo se arma el texto y los gráficos chiquitos. */
(function (App) {
  var $ = App.dom.$, esc = App.dom.esc, setV = App.dom.setV, F = App.format, D = App.gastosData;
  var ars0 = F.ars0, monthLabel = F.monthLabel;

  var money = function (n) { return ars0.format(n); };
  var pctOf = function (x) { return (x * 100).toLocaleString('es-AR', { maximumFractionDigits: 1 }) + '%'; };
  var catLabel = function (k) { var c = D.catOf(k); return c ? c.label : 'Sin categoría'; };
  var ml = function (m) { return monthLabel(m, true); };
  var list = function (a) { return a.length < 2 ? a.join('') : a.slice(0, -1).join(', ') + ' y ' + a[a.length - 1]; };

  // Barras de los 12 meses de una categoría. Los últimos 3 (los que se comparan) en azul, los anteriores en gris.
  function spark(win, series, recent) {
    var W = 132, H = 26, n = series.length, gap = 2, bw = (W - gap * (n - 1)) / n, hi = Math.max.apply(null, series) || 1;
    return '<svg class="spark" viewBox="0 0 ' + W + ' ' + H + '" width="' + W + '" height="' + H + '" role="img" aria-label="Gasto de cada mes">' +
      series.map(function (v, i) {
        var h = v > 0 ? Math.max(2, v / hi * (H - 1)) : 1, x = i * (bw + gap);
        return '<rect x="' + x.toFixed(1) + '" y="' + (H - h).toFixed(1) + '" width="' + bw.toFixed(1) + '" height="' + h.toFixed(1) + '" rx="1.5" fill="' +
          (v > 0 ? (i >= n - recent ? 'var(--accent)' : 'var(--s-other)') : 'var(--line)') + '"><title>' + esc(ml(win[i].m) + ': ' + money(v)) + '</title></rect>';
      }).join('') + '</svg>';
  }

  // Cada consejo: etiqueta, título, explicación y (si se puede) cuánto ahorrarías por mes.
  function tipHtml(t, A) {
    var tag, title, body, gain = '', ref = A.byIncome ? 'de lo que cobrás' : 'de tus gastos';
    if (t.kind === 'up') {
      var c = t.cat;
      tag = ['warn', 'Subió']; title = catLabel(c.k) + ' está subiendo';
      body = 'En los últimos 3 meses se llevó el ' + pctOf(c.now) + ' ' + ref + '; en los ' + A.base.length + ' meses anteriores, el ' + pctOf(c.before) + '.' +
        (c.recentTop.part >= 0.5 ? ' Sobre todo en ' + ml(c.recentTop.m) + ' (' + money(c.recentTop.v) + ').' : '');
      gain = ['Volviendo a lo de antes', t.impact];
      body += spark(A.win, c.series, A.recent.length);
    } else if (t.kind === 'save') {
      tag = ['warn', 'Ahorro']; title = 'Estás ahorrando menos';
      body = 'En los últimos 3 meses te quedó el ' + pctOf(t.to) + ' de lo que cobraste después de los gastos; antes, el ' + pctOf(t.from) + '.';
      gain = ['Volviendo a lo de antes', t.impact];
    } else if (t.kind === 'small') {
      tag = ['warn', 'Gastos chicos']; title = 'Gastos chicos que suman';
      body = t.count + ' gastos de menos de ' + money(t.limit) + ' (sobre todo en ' + list(t.top.map(catLabel)) + ') suman ' + money(t.total) +
        ' en ' + A.win.length + ' meses: ' + money(t.perMonth) + ' por mes. De a uno no se notan.';
      gain = ['Recortando un tercio', t.impact];
    } else if (t.kind === 'red') {
      tag = ['red', 'En rojo']; title = t.months.length === 1 ? '1 mes gastaste más de lo que cobraste' : t.months.length + ' meses gastaste más de lo que cobraste';
      body = list(t.months.map(function (r) { return ml(r.m) + ' (gastaste ' + money(r.gasto) + ', cobraste ' + money(r.liquidos) + ')'; })) + '.';
    } else if (t.kind === 'peak') {
      tag = ['', 'De golpe']; title = 'Gastos que llegan de golpe';
      body = list(t.cats.map(function (c) { return catLabel(c.k) + ' (' + ml(c.peak.m) + ': ' + money(c.peak.v) + ')'; })) +
        (t.cats.length === 1 ? ' tuvo un mes' : ' tuvieron meses') + ' con más de 3 veces lo normal. Apartar unos ' + money(t.perMonth) +
        ' por mes (su promedio) evita que un mes así te desarme.';
    } else if (t.kind === 'cards') {
      tag = ['', 'Tarjetas']; title = 'El ' + Math.round(t.cat.share * 100) + '% de tus gastos son pagos de tarjeta';
      body = 'Ahí no se ve en qué se gastó: puede esconder comida, compras o suscripciones. Si cargás las compras de la tarjeta con su categoría, en vez del pago total, este análisis va a ser mucho más preciso.';
    }
    return '<li class="mj-card"><div class="mj-main"><span class="tag ' + (tag[0] === 'warn' ? 'warn' : tag[0] === 'red' ? 't-impuesto' : '') + '">' + esc(tag[1]) + '</span>' +
      '<h3>' + esc(title) + '</h3><p>' + body + '</p></div>' +
      (gain ? '<div class="mj-gain"><span class="k">' + esc(gain[0]) + '</span><span class="v num">≈ ' + esc(money(gain[1])) + '</span><span class="k">por mes</span></div>' : '') + '</li>';
  }

  var dm = function (iso) { return Number(iso.slice(8)) + '/' + Number(iso.slice(5, 7)); };
  var kpi = function (k, v, s, cls) {
    return '<div class="stat"><span class="k">' + k + '</span><span class="v num' + (cls ? ' ' + cls : '') + '">' + v + '</span><span class="s">' + s + '</span></div>';
  };

  // "Este mes": lo gastado, un mes normal, lo que haría falta en la cuenta hasta el sueldo y lo que tenés.
  function paintMonth() {
    var T = App.mejoras.thisMonth();
    $('mj-month').hidden = !T.ok;
    if (!T.ok) return;
    var prevRange = T.prev.length === 1 ? ml(T.prev[0].m) : ml(T.prev[T.prev.length - 1].m) + ' a ' + ml(T.prev[0].m);
    var until = (T.estimated ? 'cerca del ' : 'el ') + dm(T.end);
    $('mj-month-sub').textContent = 'Mes de ' + ml(T.m) + ', desde el ' + dm(T.from) + '. Vas por el día ' + T.day + '; el próximo sueldo llegaría ' + until +
      ' (' + (T.left === 1 ? 'falta 1 día' : 'faltan ' + T.left + ' días') + ').';

    var gap = T.have - T.need, gapMax = T.have - T.needMax, haveSub, haveCls;
    if (gap < 0) { haveSub = 'Te faltan ≈ ' + money(-gap) + ' para un mes normal'; haveCls = 'loss'; }
    else if (gapMax < 0) { haveSub = 'Alcanza para un mes normal (sobran ≈ ' + money(gap) + '); para ir con margen faltan ≈ ' + money(-gapMax); haveCls = ''; }
    else { haveSub = 'Te sobran ≈ ' + money(gap) + ' (≈ ' + money(gapMax) + ' aun con margen)'; haveCls = 'gain'; }
    $('mj-month-kpis').innerHTML = '<div class="stats">' +
      kpi('Gastaste', money(T.spent), (T.pending > 0 ? 'Con ' + money(T.pending) + ' pendientes. ' : '') + 'A esta altura solías llevar ' + money(T.pace)) +
      kpi('Un mes normal', money(T.normal), 'Promedio de ' + prevRange + (T.prev.length > 1 ? ' (' + T.prev.length + ' meses)' : '')) +
      kpi('Lo ideal en tu cuenta', money(T.need), 'Para llegar al ' + dm(T.end) + ' gastando como siempre · con margen: ' + money(T.needMax)) +
      kpi('Tenés', money(T.have), 'Balance líquido. ' + haveSub, T.have < 0 ? 'loss' : haveCls) + '</div>';

    // Barra: lo gastado + lo que suele faltar, contra un mes normal.
    var proj = T.spent + T.need, hi = Math.max(proj, T.normal, T.spent + T.needMax) || 1;
    var w = function (v) { return (v / hi * 100).toFixed(2) + '%'; };
    var vs = T.normal > 0 ? proj / T.normal - 1 : 0;
    $('mj-month-bar').innerHTML =
      '<div class="mm-track" role="img" aria-label="' + esc('Gastado ' + money(T.spent) + ', falta ≈ ' + money(T.need) + ', un mes normal ' + money(T.normal)) + '">' +
        '<span class="mm-spent" style="width:' + w(T.spent) + '" title="' + esc('Gastado: ' + money(T.spent)) + '"></span>' +
        '<span class="mm-need" style="width:' + w(T.need) + '" title="' + esc('Lo que suele faltar: ' + money(T.need)) + '"></span>' +
        '<span class="mm-normal" style="left:' + w(T.normal) + '" title="' + esc('Un mes normal: ' + money(T.normal)) + '"></span>' +
      '</div>' +
      '<div class="mm-key"><span><i class="sw mm-spent"></i>Gastado</span><span><i class="sw mm-need"></i>Lo que suele faltar</span><span><i class="sw mm-normal"></i>Un mes normal</span></div>' +
      '<p class="mm-proj">Si seguís como siempre, el mes cierra en ≈ <b class="num">' + esc(money(proj)) + '</b>' +
        (T.normal > 0 ? ' <span class="' + (vs > 0.05 ? 'loss' : vs < -0.05 ? 'gain' : 'muted') + '">(' + esc(F.pct(vs)) + ' vs. un mes normal)</span>' : '') + '.</p>';

    // De dónde sale lo ideal.
    var items = ['<li><b>Día a día</b> · del día ' + T.day + ' al sueldo solías gastar ≈ ' + money(T.daily.avg) + ' en todo lo que no son pagos del mes' +
      (T.left > 0 ? ' (≈ ' + money(T.usualPerDay) + ' por día)' : '') + '. En el mes que más, ' + money(T.daily.max) + '.</li>'];
    T.bills.forEach(function (b) {
      items.push('<li><b>' + esc(catLabel(b.k)) + '</b> · ' + (b.paid > 0 ? 'este mes ya cargaste ' + money(b.paid) : 'este mes todavía no cargaste nada') + '; en un mes normal, ' + money(b.avg) + '. ' +
        (b.due > 0 ? 'Faltarían ≈ ' + money(b.due) + '.' : b.dueMax > 0 ? 'No debería faltar nada (con margen, ' + money(b.dueMax) + ').' : 'No debería faltar nada.') + '</li>');
    });
    items.push('<li><b>Por día</b> · con lo que tenés' + (T.billsDue > 0 ? ', después de apartar ' + money(T.billsDue) + ' de pagos que faltan,' : '') +
      ' podés gastar ≈ <b class="num ' + (T.perDay < T.usualPerDay ? 'loss' : '') + '">' + money(T.perDay) + '</b> por día hasta el ' + dm(T.end) +
      ' (solés gastar ≈ ' + money(T.usualPerDay) + ').</li>');
    $('mj-month-list').innerHTML = items.join('');
    $('mj-month-note').textContent = 'Se compara con los últimos ' + (T.prev.length === 1 ? 'mes cerrado' : T.prev.length + ' meses cerrados') +
      ', en pesos de esos meses: con la inflación, lo que falta puede ser algo más. "Con margen" es como el mes que más se gastó. Las inversiones no se cuentan: si pensás invertir antes del sueldo, sumalo.';
  }

  function paint() {
    paintMonth();
    var A = App.mejoras.analyze();
    $('mj-empty').hidden = A.ok; $('mj-body').hidden = !A.ok;
    if (!A.ok) {
      $('mj-empty').textContent = 'Para comparar hacen falta al menos ' + A.need + ' meses cerrados con movimientos (tenés ' + A.months + '). Cuando cargues más, acá vas a ver en qué estás gastando de más.';
      return;
    }
    var first = A.win[0].m, last = A.win[A.win.length - 1].m, ref = A.byIncome ? 'de lo que cobrás' : 'de tus gastos';
    $('mj-range').textContent = 'De ' + ml(first) + ' a ' + ml(last) + ' (' + A.win.length + ' meses, sin contar el mes en curso). Los últimos 3 meses se comparan con los ' + A.base.length + ' anteriores.';

    // Números de arriba
    setV('mj-avg', money(A.avg), 'v num');
    setV('mj-avg-sub', A.liquidos > 0 ? 'El ' + pctOf(A.gasto / A.liquidos) + ' de lo que cobraste' : 'Promedio de ' + A.win.length + ' meses');
    var ch = A.avgBase > 0 ? A.avgRecent / A.avgBase - 1 : 0;
    setV('mj-recent', money(A.avgRecent), 'v num');
    setV('mj-recent-sub', A.avgBase > 0 ? F.pct(ch) + ' vs. los ' + A.base.length + ' meses anteriores (en pesos, sin descontar la inflación)' : '');
    setV('mj-save', A.saveRecent === null ? '—' : pctOf(A.saveRecent), 'v num' + (A.saveRecent !== null && A.saveRecent < 0 ? ' loss' : ''));
    setV('mj-save-sub', A.saveRecent === null ? 'No hay ingresos cargados' : 'De lo cobrado en los últimos 3 meses' + (A.saveBase !== null ? ' · antes ' + pctOf(A.saveBase) : ''));
    setV('mj-red', A.red.length + ' de ' + A.win.length, 'v num' + (A.red.length ? ' loss' : ''));
    setV('mj-red-sub', 'Meses en que gastaste más de lo que cobraste');

    // Consejos
    $('mj-tips').innerHTML = A.tips.length ? A.tips.map(function (t) { return tipHtml(t, A); }).join('')
      : '<li class="mj-none">No encontramos categorías en las que estés gastando de más. Seguí así.</li>';

    // Lo que mejoraste
    $('mj-better-panel').hidden = A.better.length === 0;
    $('mj-better').innerHTML = A.better.map(function (b) {
      if (b.k === 'save') return '<li><b>Ahorro</b> · antes te quedaba el ' + pctOf(b.from) + ' de lo que cobrabas, ahora el ' + pctOf(b.to) + '.</li>';
      return '<li><b>' + esc(catLabel(b.k)) + '</b> · antes se llevaba el ' + pctOf(b.cat.before) + ' ' + ref + ', ahora el ' + pctOf(b.cat.now) +
        ' <span class="muted">(≈ ' + esc(money(b.saved)) + ' menos por mes)</span>.</li>';
    }).join('');

    // Tabla de categorías
    var up = {}, down = {};
    A.tips.forEach(function (t) { if (t.kind === 'up') up[t.k] = 1; });
    A.better.forEach(function (b) { down[b.k] = 1; });
    $('mj-cats-sub').textContent = 'Las barras son cada mes, de ' + ml(first) + ' a ' + ml(last) + '; en azul, los últimos 3.';
    $('mj-cats-head-ref').textContent = A.byIncome ? '% de lo cobrado' : '% de los gastos';
    $('mj-cats-body').innerHTML = A.cats.map(function (c) {
      var cls = up[c.k] ? 'loss' : down[c.k] ? 'gain' : '';
      return '<tr><td class="l">' + esc(catLabel(c.k)) + '<span class="sub">' + c.count + (c.count === 1 ? ' gasto' : ' gastos') + '</span></td>' +
        '<td class="l spark-cell">' + spark(A.win, c.series, A.recent.length) + '</td>' +
        '<td class="num">' + money(c.total) + '</td><td class="num">' + money(c.avg) + '</td>' +
        '<td class="num">' + pctOf(A.byIncome ? c.incomeShare : c.share) + '</td>' +
        '<td class="num ' + cls + '">' + pctOf(c.before) + ' → ' + pctOf(c.now) + '</td></tr>';
    }).join('');
  }

  App.views = App.views || {};
  App.views.mejoras = { paint: paint };
})(window.App);
