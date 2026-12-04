/* Pestañas: Total, CEDEARs, Bitcoin y Aportes. Para agregar una pestaña nueva: sumar el botón
   (id "tab-<nombre>") y el panel (id "view-<nombre>") en index.html, y el nombre a TABS. */
(function (App) {
  var $ = App.dom.$, ST = App.storage;
  var TABS = ['total', 'cedears', 'crypto', 'aportes'];

  function setTab(name, focus) {
    if (TABS.indexOf(name) < 0) name = 'total';
    TABS.forEach(function (n) {
      var on = n === name, t = $('tab-' + n);
      $('view-' + n).hidden = !on; t.setAttribute('aria-selected', on ? 'true' : 'false'); t.tabIndex = on ? 0 : -1;
      if (on && focus) t.focus();
    });
    ST.lsSet(ST.KEY.tab, name);
  }

  function init() {
    TABS.forEach(function (n, i) {
      $('tab-' + n).addEventListener('click', function () { setTab(n); });
      $('tab-' + n).addEventListener('keydown', function (e) {
        if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') { e.preventDefault(); setTab(TABS[(i + (e.key === 'ArrowRight' ? 1 : TABS.length - 1)) % TABS.length], true); }
      });
    });
    setTab(ST.lsGet(ST.KEY.tab));
  }

  App.views = App.views || {};
  App.views.tabs = { init: init, setTab: setTab };
})(window.App);
