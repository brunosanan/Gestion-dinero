/* Ayudas mínimas para trabajar con el HTML. */
(function (App) {
  var $ = function (id) { return document.getElementById(id); };

  // Escapa texto antes de meterlo en innerHTML.
  var esc = function (s) {
    return String(s).replace(/[&<>"']/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]; });
  };

  // Pone el texto de un elemento y, si se pasa, su clase.
  function setV(id, text, k) { var e = $(id); e.textContent = text; if (k !== undefined) e.className = k; }

  // Botón de borrar de las listas: una X (roja al pasar el mouse). Al tocarla, la fila muestra un tick
  // para confirmar y una X para cancelar. attrs = [atributo de "preguntar", de "borrar", de "cancelar"].
  var ICON_X = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7"/></svg>';
  var ICON_OK = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7"/></svg>';
  function delBtns(confirming, attrs, id, label) {
    if (!confirming) return '<button type="button" class="icon-btn x-del" ' + attrs[0] + '="' + id + '" aria-label="' + label + '" title="Borrar">' + ICON_X + '</button>';
    return '<span class="del-confirm"><button type="button" class="icon-btn x-ok" ' + attrs[1] + '="' + id + '" aria-label="Confirmar: ' + label + '" title="Sí, borrar">' + ICON_OK + '</button>' +
      '<button type="button" class="icon-btn x-cancel" ' + attrs[2] + '="' + id + '" aria-label="Cancelar" title="Cancelar">' + ICON_X + '</button></span>';
  }
  // Después de redibujar una lista, devuelve el foco al botón que corresponde (para quien usa el teclado).
  function refocus(box, attr, id) {
    var b = Array.prototype.filter.call(box.querySelectorAll('[' + attr + ']'), function (x) { return x.getAttribute(attr) === id; })[0];
    if (b) b.focus();
  }

  App.dom = { $: $, esc: esc, setV: setV, delBtns: delBtns, refocus: refocus };
})(window.App);
