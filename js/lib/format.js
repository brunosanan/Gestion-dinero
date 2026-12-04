/* Formato de números y fechas, y lectura de lo que escribe el usuario. */
(function (App) {
  // Formatos "R": precios de mercado, siempre visibles. Sin R: montos de tu cartera, se tapan con "Ocultar montos".
  var hidden = false, MASK = '•••••';
  var usd0R = new Intl.NumberFormat('es-AR', { style: 'currency', currency: 'USD', maximumFractionDigits: 0 });
  var usd2R = new Intl.NumberFormat('es-AR', { style: 'currency', currency: 'USD', minimumFractionDigits: 2, maximumFractionDigits: 2 });
  var ars0R = new Intl.NumberFormat('es-AR', { style: 'currency', currency: 'ARS', maximumFractionDigits: 0 });
  var ars2R = new Intl.NumberFormat('es-AR', { style: 'currency', currency: 'ARS', minimumFractionDigits: 2, maximumFractionDigits: 2 });
  var masked = function (f) { return { format: function (n) { return hidden ? MASK : f.format(n); } }; };
  var usd0 = masked(usd0R), usd2 = masked(usd2R), ars0 = masked(ars0R), ars2 = masked(ars2R);
  var signed = function (n, f) { return hidden ? MASK : (n > 0 ? '+' : n < 0 ? '−' : '') + f.format(Math.abs(n)); };
  var pct = function (n) { return (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n * 100).toLocaleString('es-AR', { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + '%'; };
  var plain = function (n) { return n.toLocaleString('es-AR', { maximumFractionDigits: 2 }); };
  var usdA = function (n) { return Math.abs(n) < 10000 ? usd2 : usd0; };
  var btcFmt = function (n) { return n.toLocaleString('es-AR', { maximumFractionDigits: 8 }); };
  var qtyH = function (n) { return hidden ? MASK : plain(n); }, btcH = function (n) { return hidden ? MASK : btcFmt(n); };
  var cls = function (n) { return n > 0 ? 'gain' : n < 0 ? 'loss' : ''; };

  // Cantidades de BTC: el punto o la coma siempre son decimales (0.001 = 0,001).
  function parseBtc(s) {
    s = String(s == null ? '' : s).trim().replace(/\s/g, '').replace(',', '.');
    if (!/^\d*\.?\d+$/.test(s)) return NaN;
    var n = Number(s); return isFinite(n) ? n : NaN;
  }
  // Números escritos a la argentina: "1.234,5", "$ 1.000", "1234.5".
  function parseNum(s) {
    s = String(s == null ? '' : s).trim().replace(/\s/g, '').replace(/^\$/, '').replace(/^US\$/, '');
    if (!s) return NaN;
    if (s.indexOf(',') >= 0) s = s.replace(/\./g, '').replace(',', '.');
    else if (/^\d{1,3}(\.\d{3})+$/.test(s)) s = s.replace(/\./g, '');
    var n = Number(s);
    return isFinite(n) ? n : NaN;
  }

  // Monto que puede ser una cuenta, como en la planilla: "7.500 + 11.200", "=1.702.080 - 42.552", "69.000 * 4".
  // Acepta +, - y * (o ×); la multiplicación va primero, como en Excel.
  // Devuelve { value, text }: value es NaN si algo no se entiende; text es la cuenta escrita prolija
  // ("69.000 × 4") o '' si era un número solo.
  function parseSum(s) {
    var toks = String(s == null ? '' : s).trim().replace(/^=/, '').split(/([+\-*×])/)
      .map(function (t) { return t.trim(); }).filter(Boolean);
    var i = 0, sign = 1, total = 0, parts = [], ok = toks.length > 0, ops = 0;
    if (toks[0] === '-' || toks[0] === '+') { sign = toks[0] === '-' ? -1 : 1; i = 1; ops++; }
    while (ok && i < toks.length) {
      var n = parseNum(toks[i]); i++;
      if (!(n >= 0)) { ok = false; break; }
      var prod = n, txt = plain(n);
      while (toks[i] === '*' || toks[i] === '×') {
        var f = parseNum(toks[i + 1]);
        if (!(f >= 0)) { ok = false; break; }
        prod *= f; txt += ' × ' + plain(f); i += 2; ops++;
      }
      if (!ok) break;
      total += sign * prod;
      parts.push((parts.length ? (sign < 0 ? ' − ' : ' + ') : (sign < 0 ? '−' : '')) + txt);
      if (i < toks.length) {
        if (toks[i] !== '+' && toks[i] !== '-') { ok = false; break; }
        sign = toks[i] === '-' ? -1 : 1; i++; ops++;
        if (i >= toks.length) ok = false;
      }
    }
    return { value: ok ? total : NaN, text: ok && ops ? parts.join('') : '' };
  }

  /* Fechas */
  var dateAr = function (iso) { var p = String(iso).split('-'); return p.length === 3 ? p[2] + '/' + p[1] + '/' + p[0] : iso; };
  var todayIso = function () { var d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); };
  function daysBetween(a, b) { return Math.abs(Date.parse(a) - Date.parse(b)) / 864e5; }
  var MESES = ['ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sep', 'oct', 'nov', 'dic'];
  // 'AAAA-MM' → "ene 25" o, con long, "ene 2025".
  function monthLabel(m, long) { var p = m.split('-'); return MESES[Number(p[1]) - 1] + (long ? ' ' + p[0] : ' ' + p[0].slice(2)); }

  App.format = {
    // "Ocultar montos"
    isHidden: function () { return hidden; },
    setHidden: function (on) { hidden = !!on; },
    usd0R: usd0R, usd2R: usd2R, ars0R: ars0R, ars2R: ars2R,
    usd0: usd0, usd2: usd2, ars0: ars0, ars2: ars2,
    signed: signed, pct: pct, plain: plain, usdA: usdA, btcFmt: btcFmt, qtyH: qtyH, btcH: btcH, cls: cls,
    parseBtc: parseBtc, parseNum: parseNum, parseSum: parseSum,
    dateAr: dateAr, todayIso: todayIso, daysBetween: daysBetween, monthLabel: monthLabel
  };
})(window.App);
