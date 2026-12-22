/* Almacenamiento en el navegador: localStorage para datos chicos e IndexedDB para el
   permiso de la carpeta de datos (que no se puede guardar en localStorage).
   Las claves NO se deben cambiar: con ellas se encuentran los datos que ya están guardados. */
(function (App) {
  var KEY = {
    doc: 'cartera-cedears-doc-v2',      // copia de la cartera (lo mismo que va al cartera.json)
    tx: 'cartera-cedears-tx-v1',        // formato viejo, solo para migrar
    cache: 'cartera-cedears-cache-v1',  // precios y cotizaciones traídos de las APIs
    manual: 'cartera-cedears-manual-v1',// precios cargados a mano
    tab: 'cartera-cedears-tab-v1',      // última pestaña abierta de Inversiones
    hide: 'cartera-cedears-hide-v1',    // "Ocultar montos"
    module: 'cartera-module-v1',        // último módulo abierto (Inversiones, Gastos)
    gastos: 'cartera-gastos-doc-v1',    // copia de gastos.json
    gtab: 'cartera-gastos-tab-v1'       // última pestaña abierta de Gastos
  };

  function lsGet(k) { try { return JSON.parse(localStorage.getItem(k)); } catch (e) { return null; } }
  function lsSet(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch (e) {} }

  // Si la base no responde (por ejemplo, otra pestaña la tiene bloqueada), se da por fallida a los 5 segundos
  // para que la app no se quede esperando.
  function idb() {
    return new Promise(function (res, rej) {
      var r = indexedDB.open('cartera-cedears', 1);
      var t = setTimeout(function () { rej(new Error('IndexedDB no respondió')); }, 5000);
      r.onupgradeneeded = function () { r.result.createObjectStore('kv'); };
      r.onsuccess = function () { clearTimeout(t); res(r.result); };
      r.onerror = function () { clearTimeout(t); rej(r.error); };
      r.onblocked = function () { clearTimeout(t); rej(new Error('IndexedDB bloqueada por otra pestaña')); };
    });
  }
  function kvGet(k) {
    return idb().then(function (db) {
      return new Promise(function (res, rej) { var q = db.transaction('kv').objectStore('kv').get(k); q.onsuccess = function () { res(q.result); }; q.onerror = function () { rej(q.error); }; });
    });
  }
  function kvSet(k, v) {
    return idb().then(function (db) {
      return new Promise(function (res, rej) { var q = db.transaction('kv', 'readwrite').objectStore('kv').put(v, k); q.onsuccess = function () { res(); }; q.onerror = function () { rej(q.error); }; });
    });
  }

  App.storage = { KEY: KEY, lsGet: lsGet, lsSet: lsSet, kvGet: kvGet, kvSet: kvSet };
})(window.App);
