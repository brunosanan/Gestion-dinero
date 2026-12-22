/* Gráfico de líneas en SVG: valor de la cartera (línea llena) contra aportado neto (punteada).
   Lo usan las pestañas Total, CEDEARs y Bitcoin. */
(function (App) {
  var esc = App.dom.esc, F = App.format;

  // pts: [{ d: 'AAAA-MM-DD', ms, v: valor, n: aportado neto }]. tip: el cartelito que sigue al mouse.
  function drawLineChart(box, tip, pts) {
    var HIDE = F.isHidden(), usd0 = F.usd0;
    var W = 720, H = 270, L = 80, R = 14, T = 12, B = 28;
    var lo = Infinity, hi = -Infinity;
    pts.forEach(function (p) { lo = Math.min(lo, p.v, p.n); hi = Math.max(hi, p.v, p.n); });
    var padY = (hi - lo) * 0.08 || hi * 0.05 || 1; lo = Math.max(0, lo - padY); hi += padY;
    var x0 = pts[0].ms, x1 = pts[pts.length - 1].ms;
    var X = function (ms) { return L + (ms - x0) / (x1 - x0 || 1) * (W - L - R); };
    var Y = function (v) { return T + (hi - v) / (hi - lo || 1) * (H - T - B); };
    var path = function (k) { return pts.map(function (p, i) { return (i ? 'L' : 'M') + X(p.ms).toFixed(1) + ' ' + Y(p[k]).toFixed(1); }).join(''); };
    var g = '';
    for (var i = 0; i <= 4; i++) {
      var val = lo + (hi - lo) * i / 4, y = Y(val);
      g += '<line x1="' + L + '" x2="' + (W - R) + '" y1="' + y.toFixed(1) + '" y2="' + y.toFixed(1) + '" stroke="var(--line)" stroke-width="1"/>' +
        '<text x="' + (L - 8) + '" y="' + (y + 4).toFixed(1) + '" text-anchor="end" font-size="11" fill="var(--muted)" font-family="IBM Plex Mono, monospace">' + (HIDE ? '' : esc(usd0.format(val))) + '</text>';
    }
    for (var k = 0; k <= 3; k++) {
      var ms = x0 + (x1 - x0) * k / 3, dd = new Date(ms);
      var lab = String(dd.getDate()).padStart(2, '0') + '/' + String(dd.getMonth() + 1).padStart(2, '0') + '/' + String(dd.getFullYear()).slice(2);
      g += '<text x="' + X(ms).toFixed(1) + '" y="' + (H - 8) + '" text-anchor="' + (k === 0 ? 'start' : k === 3 ? 'end' : 'middle') + '" font-size="11" fill="var(--muted)" font-family="IBM Plex Mono, monospace">' + lab + '</text>';
    }
    box.innerHTML = '<svg viewBox="0 0 ' + W + ' ' + H + '" role="img" aria-label="Evolución del valor de la cartera y del aporte neto en dólares">' + g +
      '<path d="' + path('n') + '" fill="none" stroke="var(--muted)" stroke-width="1.6" stroke-dasharray="5 4"/>' +
      '<path d="' + path('v') + '" fill="none" stroke="var(--accent)" stroke-width="2.2" stroke-linejoin="round"/>' +
      '<line data-k="line" y1="' + T + '" y2="' + (H - B) + '" stroke="var(--muted)" stroke-width="1" style="display:none"/>' +
      '<circle data-k="dot" r="4" fill="var(--accent)" style="display:none"/>' +
      '<rect data-k="hit" x="' + L + '" y="' + T + '" width="' + (W - L - R) + '" height="' + (H - T - B) + '" fill="transparent"/></svg>';
    var svg = box.querySelector('svg'), hit = svg.querySelector('[data-k=hit]'), ln = svg.querySelector('[data-k=line]'), dot = svg.querySelector('[data-k=dot]');
    function move(ev) {
      var r = svg.getBoundingClientRect(), px = (ev.clientX - r.left) / r.width * W;
      var ms = x0 + (px - L) / (W - L - R) * (x1 - x0), best = 0, bd = Infinity;
      pts.forEach(function (p, i) { var dd = Math.abs(p.ms - ms); if (dd < bd) { bd = dd; best = i; } });
      var p = pts[best], cx = X(p.ms);
      ln.setAttribute('x1', cx); ln.setAttribute('x2', cx); ln.style.display = '';
      dot.setAttribute('cx', cx); dot.setAttribute('cy', Y(p.v)); dot.style.display = '';
      var diff = p.v - p.n;
      tip.innerHTML = F.isHidden()
        ? '<b>' + esc(F.dateAr(p.d)) + '</b>' + (p.n > 0 ? ' · Resultado <span class="' + F.cls(diff) + '">' + esc(F.pct(diff / p.n)) + '</span>' : '')
        : '<b>' + esc(F.dateAr(p.d)) + '</b> · Valor ' + esc(usd0.format(p.v)) + ' · Aportado ' + esc(usd0.format(p.n)) + ' · <span class="' + F.cls(diff) + '">' + esc(F.signed(diff, usd0)) + '</span>';
      tip.style.display = 'block';
    }
    hit.addEventListener('mousemove', move);
    hit.addEventListener('mouseleave', function () { tip.style.display = 'none'; ln.style.display = 'none'; dot.style.display = 'none'; });
  }

  /* Barras agrupadas en SVG: una barra por serie en cada categoría (por ejemplo, gastos de cada mes
     de este año contra el anterior).
     o = { labels: ['ene', ...], series: [{ name, color, values: [n, ...] }], fmt: formato del eje,
           tip: function (i) { return html del cartelito de la categoría i }, ariaLabel } */
  function drawBarChart(box, tip, o) {
    var HIDE = F.isHidden(), fmt = o.fmt || F.ars0;
    var W = 720, H = 260, L = 80, R = 14, T = 12, B = 28, n = o.labels.length, k = o.series.length;
    var hi = 0;
    o.series.forEach(function (s) { s.values.forEach(function (v) { hi = Math.max(hi, v || 0); }); });
    hi = hi * 1.08 || 1;
    var band = (W - L - R) / n, bw = Math.max(2, Math.min(18, band * 0.72 / k));
    var Y = function (v) { return T + (hi - v) / hi * (H - T - B); };
    var g = '';
    for (var i = 0; i <= 4; i++) {
      var val = hi * i / 4, y = Y(val);
      g += '<line x1="' + L + '" x2="' + (W - R) + '" y1="' + y.toFixed(1) + '" y2="' + y.toFixed(1) + '" stroke="var(--line)" stroke-width="1"/>' +
        '<text x="' + (L - 8) + '" y="' + (y + 4).toFixed(1) + '" text-anchor="end" font-size="11" fill="var(--muted)" font-family="IBM Plex Mono, monospace">' + (HIDE ? '' : esc(fmt.format(val))) + '</text>';
    }
    o.labels.forEach(function (lab, idx) {
      var x0 = L + band * idx + (band - bw * k) / 2;
      o.series.forEach(function (s, si) {
        var v = s.values[idx] || 0; if (!(v > 0)) return;
        var h = (H - T - B) * v / hi;
        g += '<rect x="' + (x0 + si * bw).toFixed(1) + '" y="' + (H - B - h).toFixed(1) + '" width="' + bw.toFixed(1) + '" height="' + Math.max(h, 0.5).toFixed(1) + '" fill="' + s.color + '" stroke="var(--surface)" stroke-width="1" pointer-events="none"/>';
      });
      g += '<text x="' + (L + band * idx + band / 2).toFixed(1) + '" y="' + (H - 8) + '" text-anchor="middle" font-size="11" fill="var(--muted)" font-family="IBM Plex Mono, monospace">' + esc(lab) + '</text>';
      g += '<rect data-i="' + idx + '" x="' + (L + band * idx).toFixed(1) + '" y="' + T + '" width="' + band.toFixed(1) + '" height="' + (H - T - B) + '" fill="transparent"/>';
    });
    box.innerHTML = '<svg viewBox="0 0 ' + W + ' ' + H + '" role="img" aria-label="' + esc(o.ariaLabel || '') + '">' + g + '</svg>';
    box.querySelectorAll('rect[data-i]').forEach(function (el) {
      el.addEventListener('mouseenter', function () { tip.innerHTML = o.tip(Number(el.getAttribute('data-i'))); tip.style.display = 'block'; });
      el.addEventListener('mouseleave', function () { tip.style.display = 'none'; });
    });
  }

  App.chart = { drawLineChart: drawLineChart, drawBarChart: drawBarChart };
})(window.App);
