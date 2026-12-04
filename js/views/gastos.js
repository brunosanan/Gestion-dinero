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
  // Estado de la pantalla de cada lista: la fila con "¿Seguro?" abierto y si el tipo lo eligió el usuario.
  var ui = { ingresos: { confirmId: null, typeTouched: false }, egresos: { confirmId: null, typeTouched: false } };

  // Montos de tu plata: se tapan con "Ocultar montos".
  var money = function (n) { return n < 0 ? F.signed(n, ars0) : ars0.format(n); };
  var amountText = function (n) { return (n % 1 ? ars2 : ars0).format(n); };
  var cell = function (n) { return n ? money(n) : '<span class="muted">—</span>'; };
  var shortMonth = function (mo) { return monthLabel('2000-' + String(mo).padStart(2, '0')).split(' ')[0]; };
  // '2026-12-03' -> "3/12"
  var dm = function (iso) { return Number(iso.slice(8)) + '/' + Number(iso.slice(5, 7)); };
  // Desde cuándo hasta cuándo va un mes del resumen: "3/11 – 2/12", o "desde 3/12" si sigue abierto.
  var rangeText = function (r) { return r.to ? dm(r.from) + ' – ' + dm(r.to) : 'desde ' + dm(r.from); };

  function paint() { paintResumen(); paintList('ingresos'); paintList('egresos'); }

  /* ---------- Resumen ---------- */
  function paintResumen() {
    var b = M.balances(), has = b.count > 0, BM = M.byMonth();
    setV('g-liquid', has ? money(b.liquido) : '—', 'v num' + (b.liquido < 0 ? ' loss' : ''));
    setV('g-liquid-sub', has ? 'Sueldo, ganancias, otros ingresos y rescates, menos gastos e inversiones' : 'Cargá tus ingresos y egresos para ver tus balances');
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

  function paintMonths(BM) {
    var rows = BM.months, has = rows.length > 0;
    $('g-months-empty').hidden = has; $('g-months-table').hidden = !has;
    $('g-months-body').innerHTML = rows.map(function (r) {
      return '<tr><td class="l">' + esc(monthLabel(r.m, true)) + '<span class="sub">' + esc(rangeText(r)) + (r.m === BM.current ? ' · en curso' : '') + '</span></td>' +
        '<td class="num">' + cell(r.ingresos) + '</td><td class="num">' + cell(r.gasto) + '</td>' +
        '<td class="num">' + cell(r.inversion) + '</td><td class="num">' + cell(r.impuesto) + '</td>' +
        '<td class="num ' + (r.balance < 0 ? 'loss' : '') + '" style="font-weight:600">' + money(r.balance) + '</td></tr>';
    }).join('');
    var t = rows.reduce(function (a, r) { a.i += r.ingresos; a.g += r.gasto; a.v += r.inversion; a.x += r.impuesto; a.b += r.balance; return a; }, { i: 0, g: 0, v: 0, x: 0, b: 0 });
    $('g-months-foot').innerHTML = has ? '<tr><td class="l">Total</td><td class="num">' + money(t.i) + '</td><td class="num">' + money(t.g) + '</td><td class="num">' + money(t.v) + '</td><td class="num">' + money(t.x) + '</td>' +
      '<td class="num ' + (t.b < 0 ? 'loss' : '') + '">' + money(t.b) + '</td></tr>' : '';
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
  }
  function paintList(kind) {
    var k = KINDS[kind], p = k.p, all = M.sorted(kind), st = ui[kind], P = M.periods();
    fillFilters(kind, all, P);
    var fm = $(p + '-f-month').value, ft = $(p + '-f-type').value;
    var list = all.filter(function (m) { return (!fm || P.of(m.date) === fm) && (!ft || m.type === ft); });
    $(p + '-empty').hidden = all.length > 0;
    $(p + '-table').hidden = all.length === 0;
    $(p + '-f-month').closest('.filters').hidden = all.length === 0;
    $(p + '-count').textContent = all.length ? list.length + ' ' + (list.length === 1 ? k.noun : k.nouns) + (list.length !== all.length ? ' de ' + all.length : '') : '';
    var hide = F.isHidden();
    $(p + '-body').innerHTML = list.length ? list.map(function (m) {
      var t = D.typeOf(kind, m.type), id = esc(m.id);
      // Lo que viene de Inversiones se cambia o se borra allá.
      var act = m.auto ? '<button type="button" class="quiet" data-ginv="' + esc(m.auto) + '" title="Se cambia o se borra en Inversiones">Ver en Inversiones</button>'
        : st.confirmId === m.id
        ? '<button type="button" class="quiet danger" data-gdel="' + id + '">¿Seguro? Borrar</button><button type="button" class="quiet" data-gcancel="1">Cancelar</button>'
        : '<button type="button" class="quiet" data-gask="' + id + '" aria-label="Borrar ' + esc(k.noun + ' ' + m.desc) + '">Borrar</button>';
      return '<tr><td class="num">' + esc(dateAr(m.date)) + '</td>' +
        '<td class="l"><span class="tag' + (t.pool === 'reservado' ? ' warn' : '') + '">' + esc(t.label) + '</span></td>' +
        '<td class="l desc">' + esc(m.desc) + (m.auto ? '<span class="sub">Desde Inversiones</span>' : '') + '</td>' +
        '<td class="num">' + amountText(m.amount) + (m.calc && !hide ? '<span class="sub">' + esc(m.calc) + '</span>' : '') + '</td>' +
        '<td>' + act + '</td></tr>';
    }).join('') : '<tr><td colspan="5" class="l muted">No hay ' + k.nouns + ' con esos filtros.</td></tr>';
    var total = list.reduce(function (a, m) { return a + m.amount; }, 0);
    $(p + '-foot').innerHTML = list.length ? '<tr><td class="l">Total</td><td></td><td></td><td class="num">' + money(total) + '</td><td></td></tr>' : '';
    $(p + '-auto').textContent = k.auto + ' que cargues en Inversiones con fecha desde el ' + dateAr(G.autoFrom || todayIso()) +
      ' aparecen acá solas, como ' + k.autoType + '. Se cambian o se borran desde Inversiones.';
    // Sugerencias para la descripción: las que ya usaste, la más reciente primero.
    $(p + '-desc-list').innerHTML = M.descriptions(kind).slice(0, 300).map(function (d) { return '<option value="' + esc(d.desc) + '">'; }).join('');
  }

  /* ---------- Formularios ---------- */
  function updateHint(kind) {
    var p = KINDS[kind].p, t = D.typeOf(kind, $(p + '-type').value);
    $(p + '-hint').textContent = t ? t.hint : '';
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
    $(p + '-err').textContent = err;
    if (err) return;
    var m = { id: 'g' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), date: date, type: type, desc: desc, amount: Math.round(r.value * 100) / 100 };
    if (r.text) m.calc = r.text;
    G[kind].push(m); ui[kind].confirmId = null; ui[kind].typeTouched = false; D.save();
    // Se queda el tipo y la fecha, para cargar varios seguidos como en la planilla.
    $(p + '-desc').value = ''; $(p + '-amount').value = ''; $(p + '-preview').textContent = '';
    paint();
    $(p + '-desc').focus();
  }

  function initKind(kind) {
    var p = KINDS[kind].p, st = ui[kind];
    $(p + '-type').innerHTML = D.TYPES[kind].map(function (t) { return '<option value="' + t.k + '">' + esc(t.label) + '</option>'; }).join('');
    $(p + '-date').value = todayIso();
    updateHint(kind);
    $(p + '-type').addEventListener('change', function () { st.typeTouched = true; updateHint(kind); });
    // Al elegir una descripción que ya usaste, propone el mismo tipo (si no lo elegiste vos).
    $(p + '-desc').addEventListener('change', function () {
      if (st.typeTouched) return;
      var v = $(p + '-desc').value.trim().toLowerCase(), hit = M.descriptions(kind).filter(function (d) { return d.desc.toLowerCase() === v; })[0];
      if (hit) { $(p + '-type').value = hit.type; updateHint(kind); }
    });
    $(p + '-amount').addEventListener('input', function () { updatePreview(kind); });
    $(p + '-form').addEventListener('submit', function (e) { submit(kind, e); });
    $(p + '-f-month').addEventListener('change', function () { paintList(kind); });
    $(p + '-f-type').addEventListener('change', function () { paintList(kind); });
    // Borrar (con confirmación)
    $(p + '-body').addEventListener('click', function (e) {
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
    });
  }

  function init() {
    App.views.tabs.gastos = App.views.tabs.create(['g-resumen', 'g-ingresos', 'g-egresos'], App.storage.KEY.gtab);
    initKind('ingresos'); initKind('egresos');
  }

  App.views = App.views || {};
  App.views.gastos = { init: init, paint: paint };
})(window.App);
