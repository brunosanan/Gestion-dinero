/* Guardado de los datos de la app: un JSON por módulo dentro de la carpeta de datos
   (datos/cartera.json, datos/gastos.json, ...), cada uno con una copia en el navegador
   (localStorage) por si la carpeta no está disponible. También los botones "Carpeta de datos"
   y "Reconectar".

   Cada módulo registra su documento con App.file.register({...}) (ver data/state.js o
   data/gastos.js) y, después de cada cambio, llama a App.file.persist('<archivo>.json').
   Este archivo no sabe qué hay adentro de cada JSON. */
(function (App) {
  var $ = App.dom.$, ST = App.storage, Folder = App.folder;

  /* ---------- Documentos registrados ---------- */
  // { name: 'gastos.json', key: clave de localStorage, toDoc(): objeto a guardar, applyDoc(objeto), loadLocal()? }
  var docs = [], timers = {};
  function register(d) { docs.push(d); }
  function byName(name) { for (var i = 0; i < docs.length; i++) if (docs[i].name === name) return docs[i]; throw new Error('Documento no registrado: ' + name); }
  function names() {
    var n = docs.map(function (d) { return d.name; });
    return n.length > 1 ? n.slice(0, -1).join(', ') + ' y ' + n[n.length - 1] : n.join('');
  }

  /* ---------- Estado visible ---------- */
  // warn: el texto se muestra como aviso (sin carpeta o con un error), para que no pase desapercibido.
  function setFileStatus(t, warn) {
    $('file-status').textContent = t;
    $('file-status').classList.toggle('warn', warn === undefined ? !Folder.current() : !!warn);
  }
  // Nombre y detalle de un error, para mostrarlo: "NotAllowedError: ...".
  function errText(e) { return e ? (e.name || 'Error') + (e.message ? ': ' + e.message : '') : 'error desconocido'; }
  function fileStatusIdle() {
    var d = Folder.current(), p = Folder.pending();
    if (d) setFileStatus('Datos en la carpeta «' + d.name + '». ' + names() + ' se guardan con cada cambio.');
    else if (p) setFileStatus('Falta reconectar la carpeta «' + p.name + '». Mientras tanto se guarda en este navegador.');
    else setFileStatus(Folder.supported()
      ? 'Sin carpeta de datos. Elegí la carpeta datos (junto a index.html). Mientras tanto se guarda en este navegador.'
      : 'Este navegador no permite usar una carpeta de datos (usá Chrome o Edge). Se guarda en el navegador; usá Exportar para tener una copia.');
    $('btn-folder').textContent = d ? 'Cambiar carpeta' : 'Elegir carpeta de datos';
    $('btn-folder').title = d ? 'Ahora: ' + d.name : '';
    $('btn-reconnect').hidden = !p;
    if (p) $('btn-reconnect').textContent = 'Reconectar carpeta «' + p.name + '»';
  }
  function createdNote(dirName, created) {
    if (!created.length) return;
    setFileStatus('En la carpeta «' + dirName + '» no estaba ' + created.join(' ni ') + ': se creó con tus datos actuales. Todo se guarda con cada cambio.');
  }

  /* ---------- Guardar y cargar ---------- */
  // Guarda un documento. Se llama después de cada cambio, con el nombre de su archivo.
  function persist(name) {
    var doc = byName(name);
    ST.lsSet(doc.key, doc.toDoc());
    if (!Folder.current()) { fileStatusIdle(); return; }
    clearTimeout(timers[name]);
    timers[name] = setTimeout(function () {
      var d = Folder.current(); if (!d) return;
      Folder.writeJSON(name, doc.toDoc()).then(fileStatusIdle).catch(function () {
        setFileStatus('No se pudo escribir ' + name + ' en «' + d.name + '». Los datos quedan en este navegador; probá elegir la carpeta de nuevo.');
      });
    }, 250);
  }
  function cancelPending() { Object.keys(timers).forEach(function (k) { clearTimeout(timers[k]); }); }
  // Carga las copias del navegador. Es lo primero que se muestra al abrir.
  function loadLocal() {
    docs.forEach(function (doc) {
      if (doc.loadLocal) { doc.loadLocal(); return; }
      var v = ST.lsGet(doc.key); if (v) doc.applyDoc(v);
    });
  }
  // Lee todos los documentos de una carpeta, sin aplicar nada. Si alguno no se puede leer o es inválido,
  // el error dice cuál (e.file).
  async function readAll(dir) {
    var out = {};
    for (var i = 0; i < docs.length; i++) {
      try { out[docs[i].name] = await Folder.readJSON(docs[i].name, dir); }
      catch (e) { e.file = docs[i].name; throw e; }
    }
    return out;
  }
  // Usa lo leído: aplica los que existen y crea los que faltan (o están vacíos) con lo que hay ahora.
  // Devuelve los nombres de los que se crearon.
  async function useAll(data) {
    var created = [];
    for (var i = 0; i < docs.length; i++) {
      var doc = docs[i], v = data[doc.name];
      if (v == null) { await Folder.writeJSON(doc.name, doc.toDoc()); created.push(doc.name); }
      else { doc.applyDoc(v); ST.lsSet(doc.key, doc.toDoc()); }
    }
    return created;
  }
  // Al abrir la página: recupera la carpeta de la vez anterior y lee sus JSON.
  async function restore() {
    await Folder.restore();
    var d = Folder.current();
    if (!d) { fileStatusIdle(); return; }
    try {
      var created = await useAll(await readAll());
      fileStatusIdle(); createdNote(d.name, created);
    } catch (e) {
      console.error(e); Folder.drop(); fileStatusIdle();
      setFileStatus(readError(e, d.name) + ' ¿La moviste o la borraste? Elegila de nuevo. Mientras tanto se usa la copia del navegador.', true);
    }
  }
  function afterReplace() { App.paintAll(); App.market.refreshPrices(false); }

  function readError(e, dirName) {
    return e instanceof SyntaxError
      ? 'El ' + e.file + ' de la carpeta «' + dirName + '» no es un JSON válido.'
      : 'No se pudo leer ' + (e.file || 'los datos') + ' de la carpeta «' + dirName + '» (' + errText(e) + ').';
  }
  // Si eligieron la carpeta del proyecto (la que tiene index.html) en vez de "datos", se usa su subcarpeta datos.
  async function dataDirIn(h) {
    for (var i = 0; i < docs.length; i++) if (await Folder.has(docs[i].name, h)) return h;
    var sub = await Folder.child('datos', h);
    if (sub) for (var j = 0; j < docs.length; j++) if (await Folder.has(docs[j].name, sub)) return sub;
    return h;
  }

  /* ---------- Botones ---------- */
  // Elegir o cambiar la carpeta. Primero lee y valida todos sus JSON; recién entonces la vincula.
  async function chooseFolder() {
    if (!Folder.supported()) { setFileStatus('Este navegador no permite elegir una carpeta de datos. Usá Chrome, Edge u Opera.', true); return; }
    var h, data;
    // Se muestra en qué paso está, por si el navegador se queda esperando (por ejemplo, un permiso sin contestar).
    setFileStatus('Elegí la carpeta en la ventana que se abrió y tocá "Seleccionar carpeta". Si el navegador pregunta, permití ver y editar los archivos.', true);
    try { h = await Folder.pick(); }
    catch (e) { console.error(e); setFileStatus('No se pudo abrir esa carpeta (' + errText(e) + ').', true); return; }
    if (!h) {
      if (Folder.current()) { fileStatusIdle(); return; } // canceló un cambio de carpeta: sigue la de antes
      setFileStatus('No se vinculó ninguna carpeta. Elegí la carpeta datos (o la del proyecto) y, cuando el navegador pregunte, permití ver y editar los archivos.', true);
      return;
    }
    setFileStatus('Leyendo la carpeta «' + h.name + '»…', true);
    try { h = await dataDirIn(h); data = await readAll(h); }
    catch (e) { console.error(e); setFileStatus(readError(e, h.name) + ' Se sigue usando la carpeta anterior.', true); return; }
    cancelPending(); // no escribir en la carpeta nueva algo pendiente de la anterior
    var remembered = Folder.use(h);
    try {
      var created = await useAll(data);
      fileStatusIdle(); createdNote(h.name, created);
      remembered.then(function (ok) {
        if (!ok) setFileStatus('Carpeta «' + h.name + '» vinculada, pero el navegador no dejó recordarla: la próxima vez que abras la app vas a tener que elegirla de nuevo.', true);
      });
    } catch (e) {
      console.error(e); Folder.drop(); fileStatusIdle();
      setFileStatus('No se pudo escribir en la carpeta «' + h.name + '» (' + errText(e) + ').', true);
      return;
    }
    afterReplace();
  }
  async function reconnect() {
    try {
      if (!(await Folder.reconnect())) return;
      var d = Folder.current(), created = await useAll(await readAll());
      fileStatusIdle(); createdNote(d.name, created); afterReplace();
    } catch (e) { console.error(e); Folder.drop(); fileStatusIdle(); setFileStatus('No se pudo reconectar la carpeta (' + errText(e) + '). Elegila de nuevo.', true); }
  }

  function init() {
    $('btn-folder').addEventListener('click', chooseFolder);
    $('btn-reconnect').addEventListener('click', reconnect);
    // Si la carpeta recordada espera permiso, el primer clic en cualquier lado de la página lo pide
    // (el navegador solo deja pedirlo después de un clic). Así no hace falta buscar "Reconectar".
    document.addEventListener('pointerdown', function (e) {
      if (!Folder.pending() || e.target.closest('#btn-reconnect, #btn-folder')) return;
      reconnect();
    }, true);
  }

  App.file = { register: register, init: init, persist: persist, loadLocal: loadLocal, restore: restore, fileStatusIdle: fileStatusIdle, setFileStatus: setFileStatus };
})(window.App);
