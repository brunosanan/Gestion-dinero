/* Menú "Splits": cambios de ratio de los CEDEARs, cargados a mano o sugeridos al detectar
   saltos en el precio histórico. */
(function (App) {
  var $ = App.dom.$, esc = App.dom.esc, F = App.format;
  var plain = F.plain, dateAr = F.dateAr, todayIso = F.todayIso, parseNum = F.parseNum;
  var State = App.state, S = State.data, cache = App.market.cache, C = App.calc;

  var confirmSplit = null, lastSugg = [];

  // Posibles splits que todavía no registraste ni descartaste.
  function suggestions() {
    var out = [];
    if (!cache.ccl) return out;
    State.tickers().forEach(function (t) {
      var h = cache.hist[t]; if (!h) return;
      var from = State.firstOf(t);
      C.detectSplits(h.s, cache.ccl.s, from).forEach(function (c) {
        if (S.splits.some(function (s) { return s.ticker === t && F.daysBetween(s.date, c.date) <= 3; })) return;
        if (S.dismissed.some(function (x) { return x.ticker === t && x.date === c.date; })) return;
        out.push({ ticker: t, date: c.date, factor: c.factor, ratio: c.ratio });
      });
    });
    return out;
  }
  function addSplit(t, d, f) {
    S.splits.push({ id: 's' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), ticker: t, date: d, factor: f });
    App.file.persist(); App.paintAll();
  }

  function paint() {
    lastSugg = suggestions();
    $('split-badge').textContent = lastSugg.length; $('split-badge').hidden = lastSugg.length === 0;
    $('btn-splits').setAttribute('aria-label', 'Splits' + (lastSugg.length ? ', ' + lastSugg.length + (lastSugg.length === 1 ? ' posible cambio de ratio para revisar' : ' posibles cambios de ratio para revisar') : ''));
    $('sugg').innerHTML = lastSugg.map(function (c, i) {
      var move = Math.abs((c.ratio - 1) * 100).toLocaleString('es-AR', { maximumFractionDigits: 0 });
      return '<div class="notice"><span><b>' + esc(c.ticker) + '</b>: el ' + esc(dateAr(c.date)) + ' el precio en dólares ' + (c.ratio < 1 ? 'cayó ' : 'subió ') + move +
        '% de un día para el otro. Si fue un cambio de ratio, tu cantidad se multiplica por ' + esc(plain(c.factor)) + '.</span>' +
        '<span><button type="button" data-acc="' + i + '">Registrar ×' + esc(plain(c.factor)) + '</button> <button type="button" data-dis="' + i + '">No es un split</button></span></div>';
    }).join('');
    var list = S.splits.slice().sort(function (a, b) { return a.date < b.date ? 1 : a.date > b.date ? -1 : 0; });
    $('split-table').hidden = list.length === 0;
    $('split-body').innerHTML = list.map(function (s) {
      var id = esc(s.id);
      var act = confirmSplit === s.id
        ? '<button type="button" class="quiet danger" data-sdel="' + id + '">¿Seguro? Borrar</button><button type="button" class="quiet" data-scancel="1">Cancelar</button>'
        : '<button type="button" class="quiet" data-sask="' + id + '" aria-label="Borrar cambio de ratio de ' + esc(s.ticker) + '">Borrar</button>';
      return '<tr><td class="num">' + esc(dateAr(s.date)) + '</td><td class="l" style="font-weight:600">' + esc(s.ticker) + '</td>' +
        '<td class="num">1 → ' + esc(plain(s.factor)) + '</td><td>' + act + '</td></tr>';
    }).join('');
  }

  function setSplitMenu(open) {
    $('split-pop').hidden = !open; $('btn-splits').setAttribute('aria-expanded', open ? 'true' : 'false');
    if (open) $('s-ticker').focus();
  }

  function init() {
    $('s-date').max = todayIso();
    $('btn-splits').addEventListener('click', function () { setSplitMenu($('split-pop').hidden); });
    $('split-close').addEventListener('click', function () { setSplitMenu(false); $('btn-splits').focus(); });
    // composedPath se calcula al hacer clic, así un botón que se redibuja adentro del menú no lo cierra.
    document.addEventListener('click', function (e) {
      if ($('split-pop').hidden) return;
      var path = e.composedPath();
      if (path.indexOf($('split-pop')) < 0 && path.indexOf($('btn-splits')) < 0) setSplitMenu(false);
    });
    document.addEventListener('keydown', function (e) { if (e.key === 'Escape' && !$('split-pop').hidden) { setSplitMenu(false); $('btn-splits').focus(); } });
    // Sugerencias: registrar o descartar
    $('sugg').addEventListener('click', function (e) {
      var b = e.target.closest('button'); if (!b) return;
      var c = lastSugg[Number(b.getAttribute('data-acc') != null ? b.getAttribute('data-acc') : b.getAttribute('data-dis'))];
      if (!c) return;
      if (b.hasAttribute('data-acc')) addSplit(c.ticker, c.date, c.factor);
      else { S.dismissed.push({ ticker: c.ticker, date: c.date }); App.file.persist(); App.paintAll(); }
    });
    // Borrar un split (con confirmación)
    $('split-body').addEventListener('click', function (e) {
      var b = e.target.closest('button'); if (!b) return;
      if (b.hasAttribute('data-sask')) { confirmSplit = b.getAttribute('data-sask'); paint(); }
      else if (b.hasAttribute('data-scancel')) { confirmSplit = null; paint(); }
      else if (b.hasAttribute('data-sdel')) {
        var id = b.getAttribute('data-sdel');
        var next = S.splits.filter(function (s) { return s.id !== id; });
        confirmSplit = null;
        var bad = C.calcPositions(S.tx, next).bad;
        if (bad) { $('s-err').textContent = 'No se puede borrar: sin ese cambio, la venta de ' + bad.ticker + ' del ' + dateAr(bad.date) + ' quedaría sin respaldo.'; paint(); return; }
        S.splits = next; App.file.persist(); App.paintAll();
      }
    });
    // Cargar un split a mano
    $('split-form').addEventListener('submit', function (e) {
      e.preventDefault();
      var t = $('s-ticker').value.trim().toUpperCase(), d = $('s-date').value, f = parseNum($('s-factor').value), err = '';
      if (!State.TICKER_RE.test(t)) err = 'Ingresá el ticker.';
      else if (!d || d > todayIso()) err = 'Elegí la fecha del cambio (no puede ser futura).';
      else if (!(f > 0) || f === 1) err = 'Ingresá cuántos CEDEARs nuevos recibís por cada uno, por ejemplo 2.';
      $('s-err').textContent = err;
      if (err) return;
      $('s-ticker').value = ''; $('s-factor').value = '';
      addSplit(t, d, f);
    });
  }

  App.views = App.views || {};
  App.views.splits = { init: init, paint: paint };
})(window.App);
