/* Arranque de la aplicación. Es el último script que se carga: para entonces todos los
   módulos ya están registrados en App. */
(function (App) {
  var V = App.views;

  // Redibuja todas las pantallas. Se llama después de cualquier cambio en la cartera o en los precios.
  // Si agregás una pestaña o sección nueva, sumá acá su paint().
  App.paintAll = function () {
    V.cedears.paint();
    V.splits.paint();
    V.bitcoin.paint();
    V.total.paint();
    V.aportes.paint();
    V.plan.paint();
  };

  // 1) Lo guardado en el navegador: precios en caché, valores a mano y la cartera.
  App.market.restoreCache();
  App.quotes.restoreManual();
  App.file.loadLocal();

  // 2) Botones y formularios.
  App.file.init();
  App.market.init();
  V.header.init();
  V.tabs.init();
  V.cedears.init();
  V.splits.init();
  V.bitcoin.init();
  V.aportes.init();
  V.plan.init();

  // 3) Primer dibujo con la copia del navegador; después, la carpeta de datos (si ya se eligió) y precios nuevos.
  App.file.fileStatusIdle();
  App.paintAll();
  App.file.restore()
    .then(function () { App.paintAll(); return App.market.refreshPrices(false); })
    .then(V.bitcoin.autofill);
})(window.App);
