/* Módulo Gastos: pestañas Resumen, Ingresos y Egresos.
   Ingresos y Egresos usan el mismo código; cambian el prefijo de los ids del HTML ("gi" / "ge"). */
(function (App) {
  var $ = App.dom.$, esc = App.dom.esc, setV = App.dom.setV, F = App.format;
  var ars0 = F.ars0, ars2 = F.ars2, ars0R = F.ars0R, ars2R = F.ars2R, pct = F.pct, dateAr = F.dateAr, monthLabel = F.monthLabel, todayIso = F.todayIso;
  var D = App.gastosData, G = D.data, M = App.gastos;

  var KINDS = {
    ingresos: { p: 'gi', noun: 'ingreso', nouns: 'ingresos', example: 'Sueldo Noviembre', auto: 'Las ventas', autoType: 'Rescate' },
    egresos: { p: 'ge', noun: 'egreso', nouns: 'egresos', example: 'Compra supermercado', auto: 'Las compras', autoType: 'Inversión' }
  };
  // Estado de la pantalla de cada lista: la fila con "¿Seguro?" abierto y si el tipo o la categoría los eligió el usuario.
  var ui = { ingresos: { confirmId: null, typeTouched: false, catTouched: false }, egresos: { confirmId: null, typeTouched: false, catTouched: false } };
  // Solo Egresos tiene categorías (las de los gastos).
  var hasCats = function (kind) { return kind === 'egresos'; };
  // Color de la etiqueta de cada tipo: Gasto amarillo, Impuesto rojo, Inversión naranja.
  var TAG = { gasto: 't-gasto', impuesto: 't-impuesto', inversion: 't-inversion' };
  // Mes del resumen con el detalle abierto (o null).
  var openMonth = null;
  // Cuántos meses anteriores se promedian para comparar.
  var AVG_MONTHS = 6;

  // Montos de tu plata: se tapan con "Ocultar montos".
  var money = function (n) { return n < 0 ? F.signed(n, ars0) : ars0.format(n); };
  var amountText = function (n) { return (n % 1 ? ars2 : ars0).format(n); };
  var cell = function (n) { return n ? money(n) : '<span class="muted">—</span>'; };
  var shortMonth = function (mo) { return monthLabel('2000-' + String(mo).padStart(2, '0')).split(' ')[0]; };
  // '2026-12-03' -> "3/12"
  var dm = function (iso) { return Number(iso.slice(8)) + '/' + Number(iso.slice(5, 7)); };
  // Desde cuándo hasta cuándo va un mes del resumen: "3/11 – 2/12", o "desde 3/12" si sigue abierto.
  var rangeText = function (r) { return r.to ? dm(r.from) + ' – ' + dm(r.to) : 'desde ' + dm(r.from); };
  var catLabel = function (k) { var c = D.catOf(k); return c ? c.label : 'Sin categoría'; };
  var sum = function (list) { return list.reduce(function (a, m) { return a + m.amount; }, 0); };

  function paint() { paintResumen(); paintList('ingresos'); paintList('egresos'); App.views.mejoras.paint(); }

  /* ---------- Resumen ---------- */
  function paintResumen() {
    var b = M.balances(), has = b.count > 0, BM = M.byMonth();
    setV('g-liquid', has ? money(b.liquido) : '—', 'v num' + (b.liquido < 0 ? ' loss' : ''));
    var pend = M.pending().filter(function (m) { return D.typeOf('egresos', m.type).pool === 'liquido'; }), pt = sum(pend);
    setV('g-liquid-sub', !has ? 'Cargá tus ingresos y egresos para ver tus balances'
      : pt > 0 ? 'Ya descuenta ' + ars0.format(pt) + ' de egresos pendientes'
      : 'Sueldo, ganancias, otros ingresos y rescates, menos gastos e inversiones');
    setV('g-reserved', has ? money(b.reservado) : '—', 'v num' + (b.reservado < 0 ? ' loss' : ''));
    setV('g-reserved-sub', has ? 'Apartado para impuestos, menos lo ya pagado' : '');
    setV('g-total', has ? money(b.total) : '—', 'v num' + (b.total < 0 ? ' loss' : ''));
    setV('g-total-sub', has ? ars0.format(b.ingresos) + ' de ingresos − ' + ars0.format(b.egresos) + ' de egresos' : '');
    // El mes en curso es el que empezó con el último sueldo cobrado; el anterior, el de la fila siguiente.
    var cur = BM.byM[BM.current], idx = BM.months.indexOf(cur), prev = idx >= 0 ? BM.months[idx + 1] : null;
    setV('g-month', has ? money(cur ? cur.gasto : 0) : '—', 'v num');
    setV('g-month-sub', has && cur ? (cur.salary ? 'Desde el ' + dm(cur.from) + ', cuando cobraste el sueldo' : monthLabel(cur.m, true)) +
      (prev && prev.gasto > 0 ? ' · ' + monthLabel(prev.m, true) + ': ' + ars0.format(prev.gasto) : '') : '');
    paintChart(BM, Number(BM.current.slice(0, 4)));
    paintMonths(BM);
  }

  // Gastos de cada mes de este año contra el anterior, como las columnas de "Gastos históricos" de la planilla.
  function paintChart(BM, year) {
    var box = $('g-chart'), tip = $('g-tip'), note = $('g-chart-note');
    box.innerHTML = ''; tip.style.display = 'none';
    var vals = function (y) { var out = []; for (var mo = 1; mo <= 12; mo++) { var r = BM.byM[y + '-' + String(mo).padStart(2, '0')]; out.push(r ? r.gasto : 0); } return out; };
    var any = function (a) { return a.some(function (v) { return v > 0; }); };
    var now = vals(year), before = vals(year - 1);
    var series = (any(before) ? [{ name: String(year - 1), color: 'var(--s-other)', values: before }] : []).concat([{ name: String(year), color: 'var(--accent)', values: now }]);
    $('g-legend').innerHTML = any(now) || any(before) ? series.map(function (s) { return '<span><span class="sw" style="background:' + s.color + '"></span>' + esc(s.name) + '</span>'; }).join('') : '';
    if (!any(now) && !any(before)) { note.textContent = 'Cuando cargues gastos, acá vas a ver cuánto gastaste cada mes.'; return; }
    note.textContent = 'Solo egresos de tipo Gasto. Cada mes va desde que cobrás el sueldo hasta el cobro siguiente.' + (series.length > 1 ? ' Compara ' + year + ' con ' + (year - 1) + ' mes a mes.' : '');
    var labels = []; for (var mo = 1; mo <= 12; mo++) labels.push(shortMonth(mo));
    App.chart.drawBarChart(box, tip, {
      labels: labels, series: series, fmt: ars0,
      ariaLabel: 'Gastos por mes de ' + year + (series.length > 1 ? ' y ' + (year - 1) : '') + '. El detalle está en la tabla de abajo.',
      tip: function (i) {
        var hide = F.isHidden(), parts = series.map(function (s) {
          return '<span class="sw" style="background:' + s.color + '"></span>' + esc(s.name) + (hide ? '' : ' ' + esc(ars0R.format(s.values[i])));
        });
        var a = before[i], c = now[i];
        return '<b>' + esc(labels[i]) + '</b> · ' + parts.join(' · ') + (series.length > 1 && a > 0 && c > 0 ? ' · ' + esc(pct(c / a - 1)) + ' vs. ' + (year - 1) : '');
      }
    });
  }

  // Tabla de meses. El total va arriba; cada mes se abre con un clic y muestra en qué se gastó.
  function paintMonths(BM) {
    var rows = BM.months, has = rows.length > 0;
    $('g-months-empty').hidden = has; $('g-months-table').hidden = !has;
    if (openMonth && !BM.byM[openMonth]) openMonth = null;
    $('g-months-body').innerHTML = rows.map(function (r) {
      var open = r.m === openMonth;
      return '<tr class="mrow' + (open ? ' open' : '') + '" data-gm="' + r.m + '">' +
        '<td class="l"><button type="button" class="mlink" aria-expanded="' + open + '"' + (open ? ' aria-controls="gm-detail"' : '') + '>' +
          '<span class="chev" aria-hidden="true"></span>' + esc(monthLabel(r.m, true)) + '</button>' +
          '<span class="sub">' + esc(rangeText(r)) + (r.m === BM.current ? ' · en curso' : '') + '</span></td>' +
        '<td class="num">' + cell(r.ingresos) + '</td><td class="num">' + cell(r.gasto) + '</td>' +
        '<td class="num">' + cell(r.inversion) + '</td><td class="num">' + cell(r.impuesto) + '</td>' +
        '<td class="num ' + (r.balance < 0 ? 'loss' : '') + '" style="font-weight:600">' + money(r.balance) + '</td></tr>' +
        (open ? '<tr class="mdetail"><td colspan="6" id="gm-detail">' + monthDetail(BM, r) + '</td></tr>' : '');
    }).join('');
    var t = rows.reduce(function (a, r) { a.i += r.ingresos; a.g += r.gasto; a.v += r.inversion; a.x += r.impuesto; a.b += r.balance; return a; }, { i: 0, g: 0, v: 0, x: 0, b: 0 });
    $('g-months-total').innerHTML = has ? '<tr><td class="l">Total<span class="sub">' + rows.length + ' meses</span></td><td class="num">' + money(t.i) + '</td><td class="num">' + money(t.g) + '</td><td class="num">' + money(t.v) + '</td><td class="num">' + money(t.x) + '</td>' +
      '<td class="num ' + (t.b < 0 ? 'loss' : '') + '">' + money(t.b) + '</td></tr>' : '';
    var box = $('gm-detail'); if (box) bindDetail(box, BM, BM.byM[openMonth]);
  }

  /* ---------- Detalle de un mes ---------- */
  // Los meses anteriores a r con los que se compara (hasta AVG_MONTHS).
  function previous(BM, r) { var i = BM.months.indexOf(r); return BM.months.slice(i + 1, i + 1 + AVG_MONTHS); }
  // Categorías de los gastos de un mes, de la que más se gastó a la que menos, con su promedio en los meses anteriores.
  function catRows(BM, r) {
    var prev = previous(BM, r), n = prev.length;
    return Object.keys(r.cats).map(function (k) {
      return {
        k: k, v: r.cats[k],
        avg: n ? prev.reduce(function (a, p) { return a + (p.cats[k] || 0); }, 0) / n : 0,
        count: r.gastos.filter(function (m) { return (m.cat || '') === k; }).length
      };
    }).sort(function (a, b) { return b.v - a.v; });
  }
  // Diferencia contra el promedio, como texto con signo: "+12,0%". Gastar más que el promedio va en rojo.
  var vsText = function (v, avg) { return avg > 0 ? pct(v / avg - 1) : ''; };
  var vsCls = function (v, avg) { return !(avg > 0) ? '' : v > avg * 1.005 ? 'loss' : v < avg * 0.995 ? 'gain' : ''; };

  function monthDetail(BM, r) {
    var prev = previous(BM, r), n = prev.length, avgName = n === 1 ? 'el mes anterior' : 'los ' + n + ' meses anteriores';
    var avgGasto = n ? prev.reduce(function (a, p) { return a + p.gasto; }, 0) / n : 0;
    var head = '<div class="md-head"><h3>Gastos de ' + esc(monthLabel(r.m, true)) + ' <span class="muted">· ' + esc(rangeText(r)) + '</span></h3>' +
      '<button type="button" class="quiet" data-gm-close="1">Cerrar</button></div>';
    if (!(r.gasto > 0)) return head + '<p class="empty">No hay gastos cargados en este mes.</p>';

    var cats = catRows(BM, r), hi = cats.reduce(function (a, c) { return Math.max(a, c.v, c.avg); }, 0) || 1;
    var bars = cats.map(function (c, i) {
      return '<div class="cbar" role="listitem" data-i="' + i + '" tabindex="0">' +
        '<span class="cl">' + esc(catLabel(c.k)) + '</span>' +
        '<span class="ct" aria-hidden="true"><span class="cf" style="width:' + (c.v / hi * 100).toFixed(2) + '%"></span>' +
          (c.avg > 0 ? '<span class="ca" style="left:' + (c.avg / hi * 100).toFixed(2) + '%"></span>' : '') + '</span>' +
        '<span class="cv num">' + money(c.v) + '</span>' +
        '<span class="cp num">' + Math.round(c.v / r.gasto * 100) + '%</span>' +
        '<span class="cd num ' + vsCls(c.v, c.avg) + '">' + (c.avg > 0 ? esc(vsText(c.v, c.avg)) : n ? 'nuevo' : '') + '</span></div>';
    }).join('');

    // Números del mes.
    // En el mes en curso se cuenta hasta hoy, o hasta el último pendiente si hay alguno más adelante.
    var last = r.gastos.reduce(function (a, m) { return m.date > a ? m.date : a; }, todayIso());
    var end = r.to || last, days = Math.round(F.daysBetween(r.from, end < r.from ? r.from : end)) + 1;
    var saved = r.liquidos > 0 ? (r.liquidos - r.gasto) / r.liquidos : null;
    var big = r.gastos.slice().sort(function (a, b) { return b.amount - a.amount; }).slice(0, 5);
    var kpi = function (k, v, s, c) { return '<div class="md-kpi"><span class="k">' + k + '</span><span class="v num ' + (c || '') + '">' + v + '</span><span class="s">' + s + '</span></div>'; };
    var side =
      '<div class="md-kpis">' +
        kpi('Gastaste', money(r.gasto), n && avgGasto > 0
          ? '<span class="' + vsCls(r.gasto, avgGasto) + '">' + esc(vsText(r.gasto, avgGasto)) + '</span> vs. el promedio de ' + avgName + ' (' + ars0.format(avgGasto) + ')'
          : r.gastos.length + ' gastos') +
        kpi('Por día', money(r.gasto / days), days + ' días' + (r.to ? '' : last > todayIso() ? ', hasta el ' + dm(last) + ' (con los pendientes)' : ', hasta hoy')) +
        kpi('Te quedó', saved === null ? '—' : Math.round(saved * 100) + '%',
          saved === null ? 'No hay ingresos en este mes' : 'de lo que cobraste (' + ars0.format(r.liquidos) + ') después de los gastos', saved !== null && saved < 0 ? 'loss' : '') +
      '</div>' +
      '<h4>Los gastos más grandes</h4><ol class="md-top">' + big.map(function (m) {
        return '<li><span>' + esc(m.desc) + '<span class="sub">' + esc(dateAr(m.date)) + ' · ' + esc(catLabel(m.cat || '')) + '</span></span><span class="num">' + money(m.amount) + '</span></li>';
      }).join('') + '</ol>';

    return head + '<div class="md-grid">' +
      '<div class="md-cats"><div class="md-legend"><span><span class="sw" style="background:var(--accent)"></span>Este mes</span>' +
        (n ? '<span><span class="avg-key"></span>Promedio de ' + avgName + '</span>' : '') +
        '<span class="md-cols"><span>% del mes</span><span>vs. prom.</span></span></div>' +
        '<div class="cbars" role="list" aria-label="Gastos por categoría">' + bars + '</div>' +
        '<div class="tip" data-k="tip"></div></div>' +
      '<div class="md-side">' + side + '</div></div>';
  }

  // Cartelito al pasar (o enfocar) cada categoría.
  function bindDetail(box, BM, r) {
    var tip = box.querySelector('[data-k=tip]'); if (!tip) return;
    var cats = catRows(BM, r), n = previous(BM, r).length;
    var show = function (el) {
      var c = cats[Number(el.getAttribute('data-i'))];
      tip.innerHTML = '<b>' + esc(catLabel(c.k)) + '</b> · ' + esc(ars0.format(c.v)) + ' en ' + c.count + (c.count === 1 ? ' gasto' : ' gastos') +
        (n ? ' · Promedio: ' + esc(ars0.format(c.avg)) + (c.avg > 0 ? ' (' + esc(vsText(c.v, c.avg)) + ')' : '') : '');
      tip.style.display = 'block';
      tip.style.top = (el.offsetTop - tip.offsetHeight - 4) + 'px';
    };
    box.querySelectorAll('.cbar').forEach(function (el) {
      el.addEventListener('mouseenter', function () { show(el); });
      el.addEventListener('focus', function () { show(el); });
      el.addEventListener('mouseleave', function () { tip.style.display = 'none'; });
      el.addEventListener('blur', function () { tip.style.display = 'none'; });
    });
  }

  /* ---------- Listas de ingresos y egresos ---------- */
  // Opciones de los filtros, sin perder lo que estaba elegido.
  // El filtro de mes usa los mismos meses que el resumen (de sueldo a sueldo).
  function fillFilters(kind, all, P) {
    var p = KINDS[kind].p, ms = $(p + '-f-month'), ts = $(p + '-f-type'), mv = ms.value, tv = ts.value;
    var months = []; all.forEach(function (m) { var k = P.of(m.date); if (months.indexOf(k) < 0) months.push(k); });
    months.sort().reverse();
    ms.innerHTML = '<option value="">Todos los meses</option>' + months.map(function (m) {
      return '<option value="' + m + '">' + esc(monthLabel(m, true) + ' (' + rangeText(P.info(m)) + ')') + '</option>';
    }).join('');
    ms.value = months.indexOf(mv) >= 0 ? mv : '';
    ts.innerHTML = '<option value="">Todos los tipos</option>' + D.TYPES[kind].map(function (t) { return '<option value="' + t.k + '">' + esc(t.label) + '</option>'; }).join('');
    ts.value = tv;
    if (hasCats(kind)) {
      var cs = $(p + '-f-cat'), cv = cs.value;
      cs.innerHTML = '<option value="">Todas las categorías</option>' + D.CATS.map(function (c) { return '<option value="' + c.k + '">' + esc(c.label) + '</option>'; }).join('');
      cs.value = cv;
    }
  }
  function paintList(kind) {
    var k = KINDS[kind], p = k.p, all = M.sorted(kind), st = ui[kind], P = M.periods();
    fillFilters(kind, all, P);
    var fm = $(p + '-f-month').value, ft = $(p + '-f-type').value, fc = hasCats(kind) ? $(p + '-f-cat').value : '';
    var list = all.filter(function (m) { return (!fm || P.of(m.date) === fm) && (!ft || m.type === ft) && (!fc || m.cat === fc); });
    $(p + '-empty').hidden = all.length > 0;
    $(p + '-table').hidden = all.length === 0;
    $(p + '-f-month').closest('.filters').hidden = all.length === 0;
    $(p + '-count').textContent = all.length ? list.length + ' ' + (list.length === 1 ? k.noun : k.nouns) + (list.length !== all.length ? ' de ' + all.length : '') : '';
    $(p + '-body').innerHTML = list.length ? list.map(function (m) { return rowHtml(kind, m); }).join('')
      : '<tr><td colspan="5" class="l muted">No hay ' + k.nouns + ' con esos filtros.</td></tr>';
    var total = sum(list);
    if (kind === 'egresos') paintPending();
    $(p + '-foot').innerHTML = list.length ? '<tr><td class="l">Total</td><td></td><td></td><td class="num">' + money(total) + '</td><td></td></tr>' : '';
    $(p + '-auto').textContent = k.auto + ' que cargues en Inversiones con fecha desde el ' + dateAr(G.autoFrom || todayIso()) +
      ' aparecen acá solas, como ' + k.autoType + '. Se cambian o se borran desde Inversiones.';
    // Sugerencias para la descripción: las que ya usaste, la más reciente primero.
    $(p + '-desc-list').innerHTML = M.descriptions(kind).slice(0, 300).map(function (d) { return '<option value="' + esc(d.desc) + '">'; }).join('');
  }

  // Una fila de la lista. sub: texto extra debajo de la fecha.
  function rowHtml(kind, m, sub) {
    var k = KINDS[kind], st = ui[kind], t = D.typeOf(kind, m.type), id = esc(m.id), hide = F.isHidden();
    // Lo que viene de Inversiones se cambia o se borra allá.
    var act = m.auto ? '<button type="button" class="quiet" data-ginv="' + esc(m.auto) + '" title="Se cambia o se borra en Inversiones">Ver en Inversiones</button>'
      : st.confirmId === m.id
      ? '<button type="button" class="quiet danger" data-gdel="' + id + '">¿Seguro? Borrar</button><button type="button" class="quiet" data-gcancel="1">Cancelar</button>'
      : '<button type="button" class="quiet" data-gask="' + id + '" aria-label="Borrar ' + esc(k.noun + ' ' + m.desc) + '">Borrar</button>';
    return '<tr><td class="num">' + esc(dateAr(m.date)) + (sub ? '<span class="sub">' + esc(sub) + '</span>' : '') + '</td>' +
      '<td class="l"><span class="tag ' + (TAG[m.type] || '') + '">' + esc(t.label) + '</span>' +
        (m.cat && D.catOf(m.cat) ? '<span class="sub">' + esc(D.catOf(m.cat).label) + '</span>' : '') + '</td>' +
      '<td class="l desc">' + esc(m.desc) + (m.auto ? '<span class="sub">Desde Inversiones</span>' : '') + '</td>' +
      '<td class="num">' + amountText(m.amount) + (m.calc && !hide ? '<span class="sub">' + esc(m.calc) + '</span>' : '') + '</td>' +
      '<td>' + act + '</td></tr>';
  }

  // Egresos con fecha posterior a hoy: van en su propio recuadro, el más próximo primero.
  function paintPending() {
    var list = M.pending(), today = todayIso();
    $('ge-pend').hidden = list.length === 0;
    $('ge-pend-count').textContent = list.length + (list.length === 1 ? ' pendiente' : ' pendientes');
    $('ge-pend-body').innerHTML = list.map(function (m) {
      var d = Math.round(F.daysBetween(today, m.date));
      return rowHtml('egresos', m, d === 1 ? 'mañana' : 'en ' + d + ' días');
    }).join('');
    $('ge-pend-foot').innerHTML = list.length ? '<tr><td class="l">Total</td><td></td><td></td><td class="num">' + money(sum(list)) + '</td><td></td></tr>' : '';
  }

  /* ---------- Formularios ---------- */
  function updateHint(kind) {
    var p = KINDS[kind].p, t = D.typeOf(kind, $(p + '-type').value);
    $(p + '-hint').textContent = t ? t.hint : '';
    // La categoría solo se pide para los gastos.
    if (hasCats(kind)) $(p + '-cat').closest('label').hidden = $(p + '-type').value !== 'gasto';
  }
  function updatePreview(kind) {
    var p = KINDS[kind].p, s = $(p + '-amount').value, out = '';
    if (s.trim()) {
      var r = F.parseSum(s);
      if (isNaN(r.value)) out = 'No se entiende el monto. Usá números con +, - o *, por ejemplo 7.500 + 11.200.';
      else out = (r.text ? r.text + ' = ' : '') + (r.value % 1 ? ars2R : ars0R).format(r.value);
    }
    $(p + '-preview').textContent = out;
  }
  function submit(kind, e) {
    e.preventDefault();
    var k = KINDS[kind], p = k.p;
    var type = $(p + '-type').value, date = $(p + '-date').value, desc = $(p + '-desc').value.trim(), r = F.parseSum($(p + '-amount').value), err = '';
    if (!date) err = 'Elegí la fecha.';
    else if (!desc) err = 'Escribí una descripción, por ejemplo "' + k.example + '".';
    else if (!$(p + '-amount').value.trim()) err = 'Ingresá el monto.';
    else if (isNaN(r.value)) err = 'No se entiende el monto. Usá números con +, - o *, por ejemplo 7.500 + 11.200.';
    else if (!(r.value > 0)) err = 'El monto tiene que ser mayor a cero.';
    var cat = hasCats(kind) && type === 'gasto' ? $(p + '-cat').value : '';
    if (!err && hasCats(kind) && type === 'gasto' && !cat) err = 'Elegí la categoría del gasto.';
    $(p + '-err').textContent = err;
    if (err) return;
    var m = { id: 'g' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), date: date, type: type, desc: desc, amount: Math.round(r.value * 100) / 100 };
    if (r.text) m.calc = r.text;
    if (cat) m.cat = cat;
    G[kind].push(m); ui[kind].confirmId = null; ui[kind].typeTouched = false; ui[kind].catTouched = false; D.save();
    // La categoría no se queda: la próxima descripción propone la suya.
    if (hasCats(kind)) $(p + '-cat').value = '';
    // Se queda el tipo y la fecha, para cargar varios seguidos como en la planilla.
    $(p + '-desc').value = ''; $(p + '-amount').value = ''; $(p + '-preview').textContent = '';
    paint();
    $(p + '-desc').focus();
  }

  function initKind(kind) {
    var p = KINDS[kind].p, st = ui[kind];
    $(p + '-type').innerHTML = D.TYPES[kind].map(function (t) { return '<option value="' + t.k + '">' + esc(t.label) + '</option>'; }).join('');
    $(p + '-date').value = todayIso();
    if (hasCats(kind)) {
      $(p + '-cat').innerHTML = '<option value="">Elegí…</option>' + D.CATS.map(function (c) { return '<option value="' + c.k + '">' + esc(c.label) + '</option>'; }).join('');
      $(p + '-cat').addEventListener('change', function () { st.catTouched = true; });
      $(p + '-f-cat').addEventListener('change', function () { paintList(kind); });
    }
    updateHint(kind);
    $(p + '-type').addEventListener('change', function () { st.typeTouched = true; updateHint(kind); });
    // Al elegir una descripción que ya usaste, propone el mismo tipo y la misma categoría (si no los elegiste vos).
    $(p + '-desc').addEventListener('change', function () {
      var v = $(p + '-desc').value.trim().toLowerCase(), hit = M.descriptions(kind).filter(function (d) { return d.desc.toLowerCase() === v; })[0];
      if (!hit) return;
      if (!st.typeTouched) $(p + '-type').value = hit.type;
      if (hasCats(kind) && !st.catTouched && hit.cat && $(p + '-type').value === hit.type) $(p + '-cat').value = hit.cat;
      updateHint(kind);
    });
    $(p + '-amount').addEventListener('input', function () { updatePreview(kind); });
    $(p + '-form').addEventListener('submit', function (e) { submit(kind, e); });
    $(p + '-f-month').addEventListener('change', function () { paintList(kind); });
    $(p + '-f-type').addEventListener('change', function () { paintList(kind); });
    // Borrar (con confirmación), en la lista y en los pendientes.
    var bodies = [$(p + '-body')]; if (kind === 'egresos') bodies.push($('ge-pend-body'));
    bodies.forEach(function (body) { body.addEventListener('click', function (e) {
      var b = e.target.closest('button'); if (!b) return;
      if (b.hasAttribute('data-ginv')) {
        App.views.modules.setModule('inversiones');
        App.views.tabs.inversiones.setTab(b.getAttribute('data-ginv') === 'crypto' ? 'crypto' : 'cedears');
        window.scrollTo(0, 0);
      }
      else if (b.hasAttribute('data-gask')) { st.confirmId = b.getAttribute('data-gask'); paintList(kind); }
      else if (b.hasAttribute('data-gcancel')) { st.confirmId = null; paintList(kind); }
      else if (b.hasAttribute('data-gdel')) {
        var id = b.getAttribute('data-gdel');
        G[kind] = G[kind].filter(function (m) { return m.id !== id; });
        st.confirmId = null; D.save(); paint();
      }
    }); });
  }

  function init() {
    App.views.tabs.gastos = App.views.tabs.create(['g-resumen', 'g-ingresos', 'g-egresos', 'g-mejoras'], App.storage.KEY.gtab);
    initKind('ingresos'); initKind('egresos');
    // Tabla de meses: un clic en un mes abre (o cierra) su detalle.
    $('g-months-body').addEventListener('click', function (e) {
      if (e.target.closest('[data-gm-close]')) { openMonth = null; paintMonths(M.byMonth()); return; }
      var tr = e.target.closest('tr.mrow'); if (!tr) return;
      var key = tr.getAttribute('data-gm');
      openMonth = openMonth === key ? null : key;
      paintMonths(M.byMonth());
      // Con el teclado (Enter sobre el botón) el foco vuelve al mes, que se redibujó.
      var btn = $('g-months-body').querySelector('tr[data-gm="' + key + '"] .mlink'); if (btn && e.detail === 0) btn.focus();
    });
  }

  App.views = App.views || {};
  App.views.gastos = { init: init, paint: paint };
})(window.App);
