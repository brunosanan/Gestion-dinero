/* Menú lateral: cambia entre los módulos de la app (Inversiones, Gastos).

   Para sumar un módulo:
   1. En index.html: un botón en .side-nav con id "nav-<nombre>" y data-module="<nombre>",
      y un contenedor <div id="module-<nombre>" class="module" hidden>.
   2. Acá: una entrada en MODULES con el título y la bajada del encabezado.
   Lo que solo tiene sentido en un módulo lleva data-only="<nombre>" en el HTML y se oculta en los demás. */
(function (App) {
  var $ = App.dom.$, ST = App.storage;

  var MODULES = {
    inversiones: { title: 'Inversiones', sub: 'CEDEARs y Bitcoin en dólares. Cada operación guarda el dólar de su fecha.' },
    gastos: { title: 'Gastos', sub: 'Ingresos y egresos en pesos. Cada movimiento suma o resta del balance líquido o del reservado para impuestos.' }
  };

  function setModule(name) {
    if (!(name in MODULES)) name = 'inversiones';
    Object.keys(MODULES).forEach(function (n) {
      var on = n === name, nav = $('nav-' + n);
      $('module-' + n).hidden = !on;
      if (on) nav.setAttribute('aria-current', 'page'); else nav.removeAttribute('aria-current');
    });
    document.querySelectorAll('[data-only]').forEach(function (el) { el.hidden = el.getAttribute('data-only') !== name; });
    $('page-title').textContent = MODULES[name].title;
    $('page-sub').textContent = MODULES[name].sub;
    ST.lsSet(ST.KEY.module, name);
  }

  function init() {
    document.querySelectorAll('.side-nav [data-module]').forEach(function (b) {
      b.addEventListener('click', function () { setModule(b.getAttribute('data-module')); });
    });
    setModule(ST.lsGet(ST.KEY.module));
  }

  App.views = App.views || {};
  App.views.modules = { init: init, setModule: setModule };
})(window.App);
