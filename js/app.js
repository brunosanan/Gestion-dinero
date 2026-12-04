/* Espacio de nombres de la aplicación.

   La app se abre con doble clic en index.html (file://), sin servidor. En ese modo el navegador
   no permite ES modules (import/export), así que cada archivo es un <script> clásico que se
   registra dentro de window.App. El orden de carga está en index.html: primero lo que no depende
   de nada (lib), después los datos (data), los cálculos de la cartera (model), las pantallas
   (views) y al final main.js, que arranca todo.

   Convención: cada módulo es una función autoejecutable que recibe App y publica lo suyo en
   App.<nombre>. Los módulos que tienen botones o formularios exponen init(), que main.js llama
   una sola vez cuando la página ya está cargada. */
window.App = window.App || {};
