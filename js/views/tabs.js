/* Pestañas de cada módulo. Cada pestaña es un botón con id "tab-<nombre>" y un panel con id
   "view-<nombre>" en index.html. create() las conecta y recuerda la última abierta. */
(function (App) {
  var $ = App.dom.$, ST = App.storage;

  // names: nombres de las pestañas (la primera es la que se abre por defecto). key: clave de localStorage.
  function create(names, key) {
    function setTab(name, focus) {
      if (names.indexOf(name) < 0) name = names[0];
      names.forEach(function (n) {
        var on = n === name, t = $('tab-' + n);
        $('view-' + n).hidden = !on; t.setAttribute('aria-selected', on ? 'true' : 'false'); t.tabIndex = on ? 0 : -1;
        if (on && focus) t.focus();
      });
      ST.lsSet(key, name);
    }
    names.forEach(function (n, i) {
      $('tab-' + n).addEventListener('click', function () { setTab(n); });
      $('tab-' + n).addEventListener('keydown', function (e) {
        if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') { e.preventDefault(); setTab(names[(i + (e.key === 'ArrowRight' ? 1 : names.length - 1)) % names.length], true); }
      });
    });
    setTab(ST.lsGet(key));
    return { setTab: setTab };
  }

  // Pestañas de Inversiones. Para sumar una: el botón y el panel en index.html, y el nombre acá.
  function init() { App.views.tabs.inversiones = create(['total', 'cedears', 'crypto', 'aportes'], ST.KEY.tab); }

  App.views = App.views || {};
  App.views.tabs = { init: init, create: create };
})(window.App);
