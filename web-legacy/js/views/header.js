/* Encabezado: "Ocultar montos" (vale para toda la app) e "Importar" / "Exportar" (solo la cartera
   de Inversiones). La carpeta de datos está en data/file.js y "Actualizar precios" en data/market.js. */
(function (App) {
  var $ = App.dom.$, F = App.format, ST = App.storage, State = App.state, S = State.data;
  var pendingImport = null;

  function setHide(on) {
    F.setHidden(on); ST.lsSet(ST.KEY.hide, F.isHidden());
    var b = $('btn-hide'); b.textContent = F.isHidden() ? 'Mostrar montos' : 'Ocultar montos'; b.setAttribute('aria-pressed', F.isHidden() ? 'true' : 'false');
  }
  function afterImport() { State.save(); App.paintAll(); App.market.refreshPrices(false); }

  function init() {
    $('btn-hide').addEventListener('click', function () { setHide(!F.isHidden()); App.paintAll(); });
    setHide(ST.lsGet(ST.KEY.hide));

    // Exportar: descarga la cartera como cartera.json.
    $('btn-export').addEventListener('click', function () {
      var a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([JSON.stringify(State.toDoc(), null, 2)], { type: 'application/json' }));
      a.download = State.FILE;
      document.body.appendChild(a); a.click(); a.remove();
    });
    // Importar: reemplaza la cartera con la de un archivo (pide confirmación si ya hay operaciones).
    $('btn-import').addEventListener('click', function () { $('import-input').click(); });
    $('import-input').addEventListener('change', function (e) {
      var f = e.target.files[0]; e.target.value = '';
      if (!f) return;
      f.text().then(function (text) {
        var data = JSON.parse(text), list = State.cleanTx(data.transactions), clist = State.cleanCrypto(data.crypto);
        if (!S.tx.length && !S.crypto.length) { State.applyDoc(data); afterImport(); return; }
        pendingImport = data;
        $('confirm-text').textContent = 'Importar reemplaza tus ' + S.tx.length + ' operaciones de CEDEARs y ' + S.crypto.length + ' de BTC por ' + list.length + ' y ' + clist.length + ' del archivo.';
        $('confirm').hidden = false;
      }).catch(function () { App.file.setFileStatus('Ese archivo no es un JSON de cartera válido.'); });
    });
    $('confirm-yes').addEventListener('click', function () { if (pendingImport) { State.applyDoc(pendingImport); pendingImport = null; afterImport(); } $('confirm').hidden = true; });
    $('confirm-no').addEventListener('click', function () { pendingImport = null; $('confirm').hidden = true; });
  }

  App.views = App.views || {};
  App.views.header = { init: init };
})(window.App);
