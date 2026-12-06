/* Carpeta de datos: la carpeta (por defecto "datos", junto a index.html) donde viven los JSON de la app.

   Como la página se abre con file://, el navegador no la deja leer archivos por su cuenta: el usuario
   elige la carpeta una vez (File System Access API, Chrome / Edge) y la app guarda ese permiso en
   IndexedDB. Al volver a abrir, la carpeta se recupera sola; si el navegador pide confirmar el
   permiso, aparece el botón "Reconectar".

   Este módulo no sabe qué hay en cada JSON: solo lee y escribe archivos de la carpeta. Los datos
   de cada módulo no lo usan directo: se registran en data/file.js, que los carga y los guarda. */
(function (App) {
  var ST = App.storage;
  var SUPPORTED = typeof window.showDirectoryPicker === 'function';
  var KV_KEY = 'dataDir';     // clave en IndexedDB donde queda la carpeta elegida
  var dir = null;             // carpeta vinculada y con permiso
  var pending = null;         // carpeta recordada que espera que el usuario confirme el permiso

  /* ---------- Elegir, recordar y reconectar ---------- */
  // Abre el selector de carpetas. Devuelve la carpeta elegida (todavía sin vincular) o null si se canceló.
  async function pick() {
    var opts = { id: 'cartera-datos', mode: 'readwrite' };
    if (dir || pending) opts.startIn = dir || pending;
    try { return await window.showDirectoryPicker(opts); }
    catch (e) { if (e && e.name === 'AbortError') return null; throw e; }
  }
  // Vincula una carpeta y la recuerda para la próxima vez.
  // Devuelve una promesa: true si quedó recordada, false si el navegador no dejó guardarla.
  function use(h) {
    dir = h; pending = null;
    return ST.kvSet(KV_KEY, h).then(function () { return true; }, function (e) { console.error(e); return false; });
  }
  // Deja de usar la carpeta actual en esta sesión (por ejemplo, si la movieron o la borraron).
  function drop() { dir = null; }
  // Al abrir la página: recupera la carpeta de la vez anterior.
  async function restore() {
    if (!SUPPORTED) return;
    try {
      var h = await ST.kvGet(KV_KEY);
      if (!h) return;
      if (await h.queryPermission({ mode: 'readwrite' }) === 'granted') dir = h; else pending = h;
    } catch (e) { dir = null; }
  }
  // Pide de nuevo el permiso de la carpeta recordada (necesita un clic del usuario). true si quedó vinculada.
  async function reconnect() {
    if (!pending) return false;
    if (await pending.requestPermission({ mode: 'readwrite' }) !== 'granted') return false;
    dir = pending; pending = null;
    return true;
  }

  /* ---------- Archivos ---------- */
  // Lee un JSON de la carpeta vinculada (o de la carpeta d).
  // Devuelve undefined si el archivo no existe y null si está vacío. Si el JSON es inválido, lanza un error.
  async function readJSON(name, d) {
    d = d || dir;
    var fh;
    try { fh = await d.getFileHandle(name); }
    catch (e) { if (e && e.name === 'NotFoundError') return undefined; throw e; }
    var text = await (await fh.getFile()).text();
    return text.trim() ? JSON.parse(text) : null;
  }
  // Escribe un JSON en la carpeta vinculada (o en la carpeta d). Lo crea si no existe.
  async function writeJSON(name, data, d) {
    d = d || dir;
    var fh = await d.getFileHandle(name, { create: true });
    var w = await fh.createWritable();
    await w.write(JSON.stringify(data, null, 2));
    await w.close();
  }
  // true si el archivo existe en la carpeta vinculada (o en la carpeta d).
  async function has(name, d) {
    try { await (d || dir).getFileHandle(name); return true; }
    catch (e) { return false; }
  }
  // Subcarpeta de la carpeta vinculada (o de d), o null si no existe.
  async function child(name, d) {
    try { return await (d || dir).getDirectoryHandle(name); }
    catch (e) { return null; }
  }
  // Nombres de los .json que hay en la carpeta, en orden alfabético.
  async function listJSON(d) {
    d = d || dir;
    var out = [];
    for await (var entry of d.values()) if (entry.kind === 'file' && /\.json$/i.test(entry.name)) out.push(entry.name);
    return out.sort();
  }

  App.folder = {
    supported: function () { return SUPPORTED; },
    current: function () { return dir; },
    pending: function () { return pending; },
    pick: pick, use: use, drop: drop, restore: restore, reconnect: reconnect,
    readJSON: readJSON, writeJSON: writeJSON, listJSON: listJSON, has: has, child: child
  };
})(window.App);
