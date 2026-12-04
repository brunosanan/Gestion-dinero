/* Arranque de la aplicación. Es el último script que se carga: para entonces todos los
   módulos ya están registrados en App. */
(function (App) {
  var V = App.views;

  // Redibuja todas las pantallas. Se llama después de cualquier cambio en los datos o en los precios.
  // Si agregás una pestaña, sección o módulo nuevo, sumá acá su paint().
  App.paintAll = function () {
    // Inversiones
    V.cedears.paint();
    V.splits.paint();
    V.bitcoin.paint();
    V.total.paint();
    V.aportes.paint();
    V.plan.paint();
    // Gastos
    V.gastos.paint();
  };

  // 1) Lo guardado en el navegador: precios en caché, valores a mano y los datos de cada módulo.
  App.market.restoreCache();
  App.quotes.restoreManual();
  App.file.loadLocal();

  // 2) Botones y formularios.
  App.file.init();
  App.market.init();
  V.header.init();
  V.modules.init();
  V.tabs.init();
  V.cedears.init();
  V.splits.init();
  V.bitcoin.init();
  V.aportes.init();
  V.plan.init();
  V.gastos.init();

  // 3) Primer dibujo con la copia del navegador; después, la carpeta de datos (si ya se eligió) y precios nuevos.
  App.file.fileStatusIdle();
  App.paintAll();
  App.file.restore()
    .then(function () { App.paintAll(); return App.market.refreshPrices(false); })
    .then(V.bitcoin.autofill);
})(window.App);
