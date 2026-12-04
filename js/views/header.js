/* Encabezado: botón "Ocultar montos". (Los botones del archivo están en data/file.js
   y "Actualizar precios" en data/market.js.) */
(function (App) {
  var $ = App.dom.$, F = App.format, ST = App.storage;

  function setHide(on) {
    F.setHidden(on); ST.lsSet(ST.KEY.hide, F.isHidden());
    var b = $('btn-hide'); b.textContent = F.isHidden() ? 'Mostrar montos' : 'Ocultar montos'; b.setAttribute('aria-pressed', F.isHidden() ? 'true' : 'false');
  }

  function init() {
    $('btn-hide').addEventListener('click', function () { setHide(!F.isHidden()); App.paintAll(); });
    setHide(ST.lsGet(ST.KEY.hide));
  }

  App.views = App.views || {};
  App.views.header = { init: init };
})(window.App);
