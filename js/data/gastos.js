/* Datos del módulo Gastos: lo que se guarda en datos/gastos.json.

   Formato (version 1), igual que las dos tablas de la planilla "Control de ahorro y gastos":
   {
     version: 1,
     ingresos: [{ id, date: 'AAAA-MM-DD', type, desc, amount, calc? }],
     egresos:  [{ id, date: 'AAAA-MM-DD', type, desc, amount, calc?, cat? }],
     autoFrom: 'AAAA-MM-DD'
   }
   amount está en pesos. calc guarda la cuenta si el monto se cargó como cuenta ("7.500 + 11.200", "69.000 × 4").

   Los tipos de cada lista están en TYPES. "pool" dice a qué balance va cada uno:
   liquido (la plata disponible) o reservado (la apartada para impuestos).
   Los cobros de tipo Sueldo además marcan dónde empieza cada mes del resumen (ver model/gastos.js).
   Los egresos de tipo Gasto llevan una categoría (cat), de las de CATS.

   Las compras y ventas de Inversiones (cartera.json) aparecen solas como egresos de tipo Inversión y
   ingresos de tipo Rescate. No se guardan acá: se calculan cada vez (model/gastos.js), así que si
   cambiás o borrás la operación en Inversiones, cambia también acá. Solo cuentan las operaciones con
   fecha desde autoFrom: el día en que se empezó a usar esto, para no repetir las que ya estaban
   cargadas a mano (por ejemplo, las que vienen de la planilla). */
(function (App) {
  var DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

  var TYPES = {
    ingresos: [
      { k: 'sueldo', label: 'Sueldo', pool: 'liquido', opensPeriod: true, hint: 'Solo el sueldo del mes. Cada cobro empieza un mes nuevo en el resumen: el Sueldo Octubre cobrado el 3/11 abre noviembre. Suma al balance líquido.' },
      { k: 'ganancia', label: 'Ganancia de fondos', pool: 'liquido', hint: 'Lo que te dieron de ganancia los fondos. Suma al balance líquido.' },
      { k: 'otros', label: 'Otros ingresos', pool: 'liquido', hint: 'Aumentos, aguinaldo, regalos, cashback, préstamos... Suma al balance líquido, pero no empieza un mes nuevo.' },
      { k: 'rescate', label: 'Rescate', pool: 'liquido', hint: 'Plata que sacás de una inversión: suma al balance líquido. Las ventas que cargás en Inversiones aparecen solas; usalo para lo que no está ahí, como fondos comunes.' },
      { k: 'impuesto', label: 'Impuesto', pool: 'reservado', hint: 'Plata que apartás para pagar impuestos: suma al balance reservado, no al líquido.' }
    ],
    egresos: [
      { k: 'gasto', label: 'Gasto', pool: 'liquido', hint: 'Resta del balance líquido y cuenta en los gastos del mes.' },
      { k: 'inversion', label: 'Inversión', pool: 'liquido', hint: 'Plata que pasás a una inversión: resta del balance líquido. Las compras que cargás en Inversiones aparecen solas; usalo para lo que no está ahí, como fondos comunes o dólares.' },
      { k: 'impuesto', label: 'Impuesto', pool: 'reservado', hint: 'Pago de impuestos (monotributo, IIBB...): resta del balance reservado.' }
    ]
  };
  function typeOf(kind, k) { var l = TYPES[kind]; for (var i = 0; i < l.length; i++) if (l[i].k === k) return l[i]; return null; }

  // Categorías de los gastos. Para sumar una, agregala acá (la clave k es la que se guarda: no cambiarla).
  var CATS = [
    { k: 'supermercado', label: 'Supermercado' },
    { k: 'comida', label: 'Comida y delivery' },
    { k: 'ocio', label: 'Ocio y salidas' },
    { k: 'futbol', label: 'Fútbol' },
    { k: 'deporte', label: 'Deporte y gimnasio' },
    { k: 'auto', label: 'Auto' },
    { k: 'transporte', label: 'Transporte' },
    { k: 'casa', label: 'Alquiler y casa' },
    { k: 'tarjetas', label: 'Tarjetas de crédito' },
    { k: 'salud', label: 'Salud y cuidado personal' },
    { k: 'tecnologia', label: 'Tecnología' },
    { k: 'ropa', label: 'Ropa' },
    { k: 'regalos', label: 'Regalos' },
    { k: 'viajes', label: 'Viajes' },
    { k: 'deudas', label: 'Deudas' },
    { k: 'varios', label: 'Varios y efectivo' }
  ];
  function catOf(k) { for (var i = 0; i < CATS.length; i++) if (CATS[i].k === k) return CATS[i]; return null; }

  var G = { ingresos: [], egresos: [], autoFrom: null };

  function clean(arr, kind) {
    if (!Array.isArray(arr)) return [];
    return arr.filter(function (m) { return m && DATE_RE.test(m.date) && typeOf(kind, m.type) && Number(m.amount) > 0; })
      .map(function (m) {
        var out = { id: String(m.id || 'g' + Math.random().toString(36).slice(2, 10)), date: m.date, type: m.type, desc: String(m.desc || '').slice(0, 120), amount: Number(m.amount) };
        if (m.calc) out.calc = String(m.calc).slice(0, 120);
        if (kind === 'egresos' && m.type === 'gasto' && catOf(m.cat)) out.cat = m.cat;
        return out;
      });
  }
  function applyDoc(d) {
    G.ingresos = clean(d && d.ingresos, 'ingresos'); G.egresos = clean(d && d.egresos, 'egresos');
    if (d && DATE_RE.test(d.autoFrom)) G.autoFrom = d.autoFrom;
  }
  function toDoc() { return { version: 1, ingresos: G.ingresos, egresos: G.egresos, autoFrom: G.autoFrom || App.format.todayIso() }; }

  var FILE = 'gastos.json';
  // Guarda (en la carpeta de datos y en el navegador). Llamarlo después de cada cambio.
  function save() { App.file.persist(FILE); }
  App.file.register({
    name: FILE, key: App.storage.KEY.gastos, toDoc: toDoc, applyDoc: applyDoc,
    // La primera vez, la fecha desde la que entran las operaciones de Inversiones es hoy, y queda guardada.
    loadLocal: function () {
      var ST = App.storage, d = ST.lsGet(ST.KEY.gastos);
      if (d) applyDoc(d);
      if (!G.autoFrom) { G.autoFrom = App.format.todayIso(); ST.lsSet(ST.KEY.gastos, toDoc()); }
    }
  });

  App.gastosData = { data: G, FILE: FILE, TYPES: TYPES, typeOf: typeOf, CATS: CATS, catOf: catOf, applyDoc: applyDoc, toDoc: toDoc, save: save };
})(window.App);
