/* "¿Qué compro este mes?": reparte un monto en pesos entre los activos para acercarse a los
   objetivos de la cartera. Primero los mínimos obligatorios; nunca sugiere vender. */
(function (App) {
  var IBIT = App.state.IBIT, Q = App.quotes, F = App.format;

  // Valor de hoy por grupo (USD CCL). BTC = Bitcoin directo + IBIT. targets: los objetivos que se muestran.
  // { t: totalData, vals: {grupo: usd}, keys: [grupos, de mayor a menor] }
  function planGroups(targets) {
    var t = App.total.totalData(), vals = {};
    t.items.forEach(function (i) { var g = i.key === IBIT ? 'BTC' : i.key; vals[g] = (vals[g] || 0) + i.usd; });
    var keys = Object.keys(vals);
    Object.keys(targets).forEach(function (k) { if (keys.indexOf(k) < 0) keys.push(k); });
    keys.sort(function (a, b) { return (vals[b] || 0) - (vals[a] || 0); });
    return { t: t, vals: vals, keys: keys };
  }
  function groupName(k) { return k === 'BTC' ? 'Bitcoin (BTC + IBIT)' : k; }
  function sumTargets(tg) { var s = 0; Object.keys(tg).forEach(function (k) { s += tg[k]; }); return s; }

  /* Calcula la compra.
     p = { groups: planGroups(...), targets, mins, ars: pesos a invertir, via: 'IBIT' | 'BTC' }
     Devuelve { error: 'texto' } si no se puede, o
     { rows: [{ k, pesos, after, units }], used, left, ccl } donde units es null para BTC directo. */
  function computePlan(p) {
    var G = p.groups, t = G.t, tg = p.targets, mins = p.mins, ars = p.ars, via = p.via, ccl = t.ccl;
    var sumT = sumTargets(tg);
    if (Math.abs(sumT - 100) > 0.01) return { error: sumT ? 'Los objetivos tienen que sumar 100% (ahora suman ' + F.plain(sumT) + '%).' : 'Cargá tus objetivos para ver qué comprar.' };
    if (!(ars > 0)) return { error: 'Poné cuántos pesos vas a invertir.' };
    if (!ccl || t.missing.length) return { error: 'Faltan precios de hoy' + (t.missing.length ? ' (' + t.missing.join(', ') + ')' : '') + '. Apretá Actualizar precios.' };
    // Precio de compra en pesos de cada grupo; BTC directo no tiene unidad (se compra fraccionado).
    var unitArs = {}, missingPx = [];
    Object.keys(tg).forEach(function (k) {
      if (k === 'BTC' && via === 'BTC') return;
      var px = Q.priceNow(k === 'BTC' ? IBIT : k);
      if (px) unitArs[k] = px.v; else missingPx.push(k === 'BTC' ? IBIT : k);
    });
    if (missingPx.length) return { error: 'Falta el precio de hoy de ' + missingPx.join(', ') + '.' };
    // 0) Primero los mínimos obligatorios (nominales, o pesos para BTC directo).
    var keys = Object.keys(tg), minBuy = {}, minArs = 0;
    keys.forEach(function (k) {
      var m = mins[k] || 0;
      minBuy[k] = unitArs[k] ? Math.ceil(m) : Math.round(m);
      minArs += unitArs[k] ? minBuy[k] * unitArs[k] : minBuy[k];
    });
    if (minArs > ars) return { error: 'Los mínimos suman ' + F.ars0R.format(minArs) + ', más de lo que vas a invertir. Bajalos o subí el monto.' };
    // 1) El resto se reparte en dólares: primero a lo que más lejos quedó de su objetivo (ya contando los mínimos).
    var base = {}; keys.forEach(function (k) { base[k] = (G.vals[k] || 0) + (unitArs[k] ? minBuy[k] * unitArs[k] : minBuy[k]) / ccl.v; });
    var A = (ars - minArs) / ccl.v, T = t.value + ars / ccl.v, need = {}, sumNeed = 0, alloc = {};
    keys.forEach(function (k) { need[k] = Math.max(0, T * tg[k] / 100 - base[k]); sumNeed += need[k]; });
    keys.forEach(function (k) { alloc[k] = sumNeed >= A ? (sumNeed > 0 ? A * need[k] / sumNeed : 0) : need[k] + (A - sumNeed) * tg[k] / 100; });
    // 2) A unidades enteras de CEDEAR; lo que sobra va de a uno a lo que más le falta.
    var buy = {}, spent = minArs;
    keys.forEach(function (k) {
      if (unitArs[k]) { var u = Math.floor(alloc[k] * ccl.v / unitArs[k]); buy[k] = minBuy[k] + u; spent += u * unitArs[k]; }
      else { var p2 = Math.floor(alloc[k] * ccl.v); buy[k] = minBuy[k] + p2; spent += p2; }
    });
    var left = ars - spent;
    for (var guard = 0; guard < 2000; guard++) {
      var best = null, bestGap = -Infinity;
      keys.forEach(function (k) {
        if (!unitArs[k] || unitArs[k] > left) return;
        var gap = T * tg[k] / 100 - ((G.vals[k] || 0) + buy[k] * unitArs[k] / ccl.v);
        if (gap > bestGap) { bestGap = gap; best = k; }
      });
      if (!best) break;
      buy[best]++; left -= unitArs[best];
    }
    // BTC directo se lleva lo que sobra si le falta para el objetivo.
    if (keys.indexOf('BTC') >= 0 && via === 'BTC' && left > 0) { buy.BTC += Math.floor(left); left -= Math.floor(left); }
    var rows = keys.map(function (k) {
      var pesos = unitArs[k] ? buy[k] * unitArs[k] : buy[k], after = ((G.vals[k] || 0) + pesos / ccl.v) / T;
      return { k: k, pesos: pesos, after: after, units: unitArs[k] ? buy[k] : null };
    }).sort(function (a, b) { return b.pesos - a.pesos; });
    return { rows: rows, used: ars - left, left: left, ccl: ccl };
  }

  // Objetivos de tu planilla de Excel, para cargarlos con un clic.
  var EXCEL_TARGETS = { SPY: 60, QQQ: 20, BTC: 13, GLD: 4.5, SLV: 2.5 };

  App.plan = { planGroups: planGroups, groupName: groupName, sumTargets: sumTargets, computePlan: computePlan, EXCEL_TARGETS: EXCEL_TARGETS };
})(window.App);
