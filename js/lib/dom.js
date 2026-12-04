/* Ayudas mínimas para trabajar con el HTML. */
(function (App) {
  var $ = function (id) { return document.getElementById(id); };

  // Escapa texto antes de meterlo en innerHTML.
  var esc = function (s) {
    return String(s).replace(/[&<>"']/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]; });
  };

  // Pone el texto de un elemento y, si se pasa, su clase.
  function setV(id, text, k) { var e = $(id); e.textContent = text; if (k !== undefined) e.className = k; }

  App.dom = { $: $, esc: esc, setV: setV };
})(window.App);
