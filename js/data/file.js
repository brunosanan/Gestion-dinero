/* Guardado de la cartera: datos/cartera.json dentro de la carpeta de datos (ver data/folder.js),
   con una copia en el navegador (localStorage) por si la carpeta no está disponible.
   También los botones "Carpeta de datos", "Reconectar", "Importar" y "Exportar". */
(function (App) {
  var $ = App.dom.$, ST = App.storage, State = App.state, S = State.data, Folder = App.folder;

  var FILE = 'cartera.json';
  var pendingImport = null, wTimer = null;

  /* ---------- Estado visible ---------- */
  function setFileStatus(t) { $('file-status').textContent = t; }
  function fileStatusIdle() {
    var d = Folder.current(), p = Folder.pending();
    if (d) setFileStatus('Datos en la carpeta «' + d.name + '». ' + FILE + ' se guarda con cada cambio.');
    else if (p) setFileStatus('Falta reconectar la carpeta «' + p.name + '». Mientras tanto se guarda en este navegador.');
    else setFileStatus(Folder.supported()
      ? 'Sin carpeta de datos. Elegí la carpeta datos (junto a index.html). Mientras tanto se guarda en este navegador.'
      : 'Este navegador no permite usar una carpeta de datos (usá Chrome o Edge). Se guarda en el navegador; usá Exportar para tener una copia.');
    $('btn-folder').textContent = d ? 'Cambiar carpeta' : 'Elegir carpeta de datos';
    $('btn-folder').title = d ? 'Ahora: ' + d.name : '';
    $('btn-reconnect').hidden = !p;
    if (p) $('btn-reconnect').textContent = 'Reconectar carpeta «' + p.name + '»';
  }

  /* ---------- Guardar y cargar ---------- */
  // Guarda el estado actual. Se llama después de cada cambio en la cartera.
  function persist() {
    ST.lsSet(ST.KEY.doc, State.toDoc());
    if (!Folder.current()) { fileStatusIdle(); return; }
    clearTimeout(wTimer);
    wTimer = setTimeout(function () {
      var d = Folder.current(); if (!d) return;
      Folder.writeJSON(FILE, State.toDoc()).then(fileStatusIdle).catch(function () {
        setFileStatus('No se pudo escribir ' + FILE + ' en «' + d.name + '». Los datos quedan en este navegador; probá elegir la carpeta de nuevo o Exportar.');
      });
    }, 250);
  }
  // Pasa a la app lo leído de cartera.json. Si no existe o está vacío, lo crea con lo que hay ahora.
  async function useData(data) {
    if (data == null) { await Folder.writeJSON(FILE, State.toDoc()); return 'created'; }
    State.applyDoc(data);
    ST.lsSet(ST.KEY.doc, State.toDoc());
    return 'loaded';
  }
  // Carga lo guardado en el navegador (o el formato viejo, solo con transacciones). Es lo primero que se muestra.
  function loadLocal() {
    var d0 = ST.lsGet(ST.KEY.doc);
    if (d0) State.applyDoc(d0); else S.tx = State.cleanTx(ST.lsGet(ST.KEY.tx));
  }
  // Al abrir la página: recupera la carpeta de la vez anterior y lee su cartera.json.
  async function restore() {
    await Folder.restore();
    var d = Folder.current();
    if (d) {
      try { await useData(await Folder.readJSON(FILE)); }
      catch (e) {
        Folder.drop(); fileStatusIdle();
        setFileStatus('No se pudo leer ' + FILE + ' en la carpeta «' + d.name + '». ¿La moviste o la borraste? Elegila de nuevo. Mientras tanto se usa la copia del navegador.');
        return;
      }
    }
    fileStatusIdle();
  }
  function afterReplace() { App.paintAll(); App.market.refreshPrices(false); }

  /* ---------- Botones ---------- */
  // Elegir o cambiar la carpeta. Primero lee y valida su cartera.json; recién entonces la vincula.
  async function chooseFolder() {
    if (!Folder.supported()) { setFileStatus('Este navegador no permite elegir una carpeta de datos. Usá Chrome o Edge, o Importar y Exportar.'); return; }
    var h, data;
    try { h = await Folder.pick(); } catch (e) { setFileStatus('No se pudo abrir esa carpeta.'); return; }
    if (!h) return;
    try { data = await Folder.readJSON(FILE, h); }
    catch (e) { setFileStatus('El ' + FILE + ' de la carpeta «' + h.name + '» no es un JSON válido. Se sigue usando la carpeta anterior.'); return; }
    clearTimeout(wTimer); // no escribir en la carpeta nueva algo pendiente de la anterior
    Folder.use(h);
    try {
      var how = await useData(data);
      fileStatusIdle();
      if (how === 'created') setFileStatus('La carpeta «' + h.name + '» no tenía ' + FILE + ': se creó con tus datos actuales. Se guarda con cada cambio.');
    } catch (e) {
      Folder.drop(); fileStatusIdle();
      setFileStatus('No se pudo escribir en la carpeta «' + h.name + '».');
      return;
    }
    afterReplace();
  }
  async function reconnect() {
    try {
      if (!(await Folder.reconnect())) return;
      await useData(await Folder.readJSON(FILE));
      fileStatusIdle(); afterReplace();
    } catch (e) { Folder.drop(); fileStatusIdle(); setFileStatus('No se pudo reconectar la carpeta. Elegila de nuevo.'); }
  }

  function init() {
    $('btn-folder').addEventListener('click', chooseFolder);
    $('btn-reconnect').addEventListener('click', reconnect);
    $('btn-export').addEventListener('click', function () {
      var a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([JSON.stringify(State.toDoc(), null, 2)], { type: 'application/json' }));
      a.download = FILE;
      document.body.appendChild(a); a.click(); a.remove();
    });
    $('btn-import').addEventListener('click', function () { $('import-input').click(); });
    $('import-input').addEventListener('change', function (e) {
      var f = e.target.files[0]; e.target.value = '';
      if (!f) return;
      f.text().then(function (text) {
        var data = JSON.parse(text), list = State.cleanTx(data.transactions), clist = State.cleanCrypto(data.crypto);
        if (!S.tx.length && !S.crypto.length) { State.applyDoc(data); persist(); afterReplace(); return; }
        pendingImport = data;
        $('confirm-text').textContent = 'Importar reemplaza tus ' + S.tx.length + ' operaciones de CEDEARs y ' + S.crypto.length + ' de BTC por ' + list.length + ' y ' + clist.length + ' del archivo.';
        $('confirm').hidden = false;
      }).catch(function () { setFileStatus('Ese archivo no es un JSON de cartera válido.'); });
    });
    $('confirm-yes').addEventListener('click', function () { if (pendingImport) { State.applyDoc(pendingImport); pendingImport = null; persist(); afterReplace(); } $('confirm').hidden = true; });
    $('confirm-no').addEventListener('click', function () { pendingImport = null; $('confirm').hidden = true; });
  }

  App.file = { init: init, persist: persist, loadLocal: loadLocal, restore: restore, fileStatusIdle: fileStatusIdle };
})(window.App);
