/* Cálculos del módulo Gastos, como los de la planilla:
   - Balance líquido = ingresos líquidos (sueldo, ganancias, otros, rescates) − egresos líquidos (gasto, inversión)
   - Reservado para impuestos = ingresos de impuesto − impuestos pagados
   - Balance total = todos los ingresos − todos los egresos
   - Gastos de cada mes: solo los egresos de tipo Gasto.

   Los "meses" del resumen no son de calendario: cada cobro de Sueldo empieza uno, que dura hasta el
   cobro siguiente (ver periods()).

   Además de lo cargado en gastos.json, las listas incluyen las compras (egreso Inversión) y ventas
   (ingreso Rescate) de Inversiones con fecha desde autoFrom. Se calculan cada vez desde cartera.json:
   no se guardan ni se borran desde acá.

   Los egresos con fecha posterior a hoy son "pendientes": se muestran en su propio recuadro, no en la
   lista, pero en los balances y en los meses cuentan como ya gastados (esa plata ya está apartada). */
(function (App) {
  var D = App.gastosData, G = D.data, F = App.format, todayIso = F.todayIso;

  /* ---------- Movimientos que vienen de Inversiones ---------- */
  function fromInvestments() {
    var S = App.state.data, from = G.autoFrom || todayIso(), out = { ingresos: [], egresos: [] };
    var add = function (src, o, what, amount) {
      var buy = o.type === 'buy';
      out[buy ? 'egresos' : 'ingresos'].push({
        id: src + ':' + o.id, date: o.date, type: buy ? 'inversion' : 'rescate',
        desc: (buy ? 'Compra ' : 'Venta ') + what, amount: Math.round(amount * 100) / 100, auto: src
      });
    };
    S.tx.forEach(function (t) { if (t.date >= from) add('cedears', t, t.ticker + ' (' + F.plain(t.qty) + ')', t.qty * t.priceArs); });
    S.crypto.forEach(function (o) { if (o.date >= from) add('crypto', o, o.asset + ' (' + F.btcFmt(o.qty) + ')', o.ars); });
    return out;
  }

  // Un egreso con fecha posterior a hoy todavía no se pagó.
  function isPending(kind, m) { return kind === 'egresos' && m.date > todayIso(); }

  // Todos los movimientos de una lista: los cargados acá y los que vienen de Inversiones (con los pendientes).
  function all(kind) { return G[kind].concat(fromInvestments()[kind]); }

  var newestFirst = function (list) {
    return list.map(function (m, i) { return { m: m, i: i }; })
      .sort(function (a, b) { return a.m.date < b.m.date ? 1 : a.m.date > b.m.date ? -1 : b.i - a.i; })
      .map(function (x) { return x.m; });
  };
  // La lista de la pantalla, de la más nueva a la más vieja (a igual fecha, la última cargada primero), sin los pendientes.
  function sorted(kind) { return newestFirst(all(kind).filter(function (m) { return !isPending(kind, m); })); }
  // Egresos pendientes, el más próximo primero.
  function pending() { return newestFirst(all('egresos').filter(function (m) { return isPending('egresos', m); })).reverse(); }

  // { liquido, reservado, total, ingresos, egresos, count }
  function balances() {
    var b = { liquido: 0, reservado: 0, total: 0, ingresos: 0, egresos: 0, count: 0 };
    all('ingresos').forEach(function (m) { b.count++; b.ingresos += m.amount; b[D.typeOf('ingresos', m.type).pool] += m.amount; });
    all('egresos').forEach(function (m) { b.count++; b.egresos += m.amount; b[D.typeOf('egresos', m.type).pool] -= m.amount; });
    b.total = b.ingresos - b.egresos;
    return b;
  }

  /* ---------- Meses del resumen (períodos) ---------- */
  function addDays(iso, n) {
    var d = new Date(iso + 'T12:00:00'); d.setDate(d.getDate() + n);
    return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0');
  }
  function nextMonth(m) { var y = Number(m.slice(0, 4)), mo = Number(m.slice(5)) + 1; if (mo > 12) { mo = 1; y++; } return y + '-' + String(mo).padStart(2, '0'); }

  // Cada cobro de Sueldo empieza un mes, que va hasta el día antes del cobro siguiente.
  // El mes se llama como el mes en que cae la mayor parte: se mira la fecha 15 días después del cobro.
  // Así el Sueldo Octubre cobrado el 3/11 abre "noviembre", y un sueldo cobrado el 23/12 abre "enero".
  // Si dos cobros darían el mismo mes (por ejemplo, Julio y Agosto cobrados juntos) quedan en uno solo.
  // Lo anterior al primer sueldo se agrupa por mes de calendario.
  // Devuelve { starts: [{ key: 'AAAA-MM', from: 'AAAA-MM-DD' }], of(fecha) → key, info(key) → { from, to } }
  // (to es el último día del mes, o null si es el mes en curso, que sigue abierto hasta el próximo sueldo).
  function periods() {
    var starts = [];
    G.ingresos.filter(function (m) { var t = D.typeOf('ingresos', m.type); return t && t.opensPeriod; })
      .map(function (m) { return m.date; }).sort()
      .forEach(function (d) {
        var key = addDays(d, 15).slice(0, 7), last = starts[starts.length - 1];
        if (!last || key > last.key) starts.push({ key: key, from: d });
      });
    function of(date) {
      for (var i = starts.length - 1; i >= 0; i--) if (date >= starts[i].from) return starts[i].key;
      return date.slice(0, 7);
    }
    function info(key) {
      for (var i = 0; i < starts.length; i++) if (starts[i].key === key) {
        var from = starts[i].from;
        // Lo de antes del primer sueldo que cae en su mismo mes de calendario queda en este mes.
        if (i === 0 && key + '-01' < from) from = key + '-01';
        return { from: from, to: starts[i + 1] ? addDays(starts[i + 1].from, -1) : null, salary: true };
      }
      // Mes de calendario (antes del primer sueldo).
      var to = addDays(nextMonth(key) + '-01', -1);
      if (starts.length && to >= starts[0].from) to = addDays(starts[0].from, -1);
      return { from: key + '-01', to: to, salary: false };
    }
    return { starts: starts, of: of, info: info };
  }

  // Totales por mes del resumen. { P: periods(), byM: { key: fila }, months: [filas, la más nueva primero], current: key }
  // fila = { m, from, to, ingresos, egresos, balance, gasto, inversion, impuesto (egresos por tipo),
  //          liquidos (ingresos sin rescates ni impuestos), cats: { categoría: monto de gastos }, gastos: [los egresos de tipo Gasto] }
  // Están todos los meses desde el primer movimiento hasta el actual, aunque no tengan nada.
  function byMonth() {
    var P = periods(), byM = {};
    var row = function (k) { return byM[k] || (byM[k] = { m: k, ingresos: 0, egresos: 0, balance: 0, gasto: 0, inversion: 0, impuesto: 0, liquidos: 0, cats: {}, gastos: [] }); };
    all('ingresos').forEach(function (x) {
      var r = row(P.of(x.date)); r.ingresos += x.amount;
      if (x.type !== 'rescate' && D.typeOf('ingresos', x.type).pool === 'liquido') r.liquidos += x.amount;
    });
    all('egresos').forEach(function (x) {
      var r = row(P.of(x.date)); r.egresos += x.amount; r[x.type] += x.amount;
      if (x.type === 'gasto') { var c = x.cat || ''; r.cats[c] = (r.cats[c] || 0) + x.amount; r.gastos.push(x); }
    });
    var current = P.of(todayIso()), keys = Object.keys(byM);
    if (!keys.length) return { P: P, byM: byM, months: [], current: current };
    // Meses sin movimientos: los de calendario que falten antes del primer sueldo, y los de cada sueldo.
    keys.sort();
    var calEnd = P.starts.length ? P.starts[0].key : current;
    for (var m = keys[0]; m < calEnd; m = nextMonth(m)) row(m);
    P.starts.forEach(function (s) { if (s.key >= keys[0]) row(s.key); });
    row(current);
    var months = Object.keys(byM).sort().reverse().map(function (k) {
      var r = byM[k], inf = P.info(k);
      r.balance = r.ingresos - r.egresos; r.from = inf.from; r.to = inf.to; r.salary = inf.salary;
      return r;
    });
    return { P: P, byM: byM, months: months, current: current };
  }

  // Descripciones ya usadas en una lista (solo lo cargado acá), de la más reciente a la más vieja,
  // con el último tipo (y categoría) que se usó.
  function descriptions(kind) {
    var seen = {}, out = [];
    sorted(kind).forEach(function (m) {
      if (m.auto) return;
      var k = m.desc.trim().toLowerCase();
      if (!k || seen[k]) return;
      seen[k] = 1; out.push({ desc: m.desc.trim(), type: m.type, cat: m.cat || '' });
    });
    return out;
  }

  App.gastos = { all: all, sorted: sorted, pending: pending, isPending: isPending, balances: balances, periods: periods, byMonth: byMonth, descriptions: descriptions, fromInvestments: fromInvestments };
})(window.App);
