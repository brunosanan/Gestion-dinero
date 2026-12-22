/* TIR: rendimiento anual en dólares CCL, teniendo en cuenta cuándo entró cada peso. */
(function (App) {
  var todayIso = App.format.todayIso;
  var IRR_MIN_DAYS = 90;

  // TIR con el valor de hoy como último flujo. Con menos de 3 meses desde la primera compra no se anualiza (da números engañosos).
  // Devuelve { r, first }, { short: true, days } o null.
  function irrOf(flows, valueNow) {
    if (!flows.length || !(valueNow >= 0)) return null;
    var first = flows.reduce(function (m, f) { return f.d < m ? f.d : m; }, flows[0].d);
    var days = (Date.parse(todayIso()) - Date.parse(first)) / 864e5;
    if (days < IRR_MIN_DAYS) return { short: true, days: Math.round(days) };
    var r = App.calc.xirr(flows.concat([{ d: todayIso(), v: valueNow }]));
    return r === null ? null : { r: r, first: first };
  }

  App.returns = { irrOf: irrOf };
})(window.App);
