# Cambios

Formato: versiones `MAYOR.MENOR.PARCHE`. Se sube PARCHE con una corrección, MENOR cuando se agrega algo
y MAYOR cuando cambia mucho. Las notas de cada versión son las que muestra el aviso de actualización.

## [Sin publicar]

### Agregado
- Esqueleto de la app de escritorio en Rust + Slint (F0): workspace `core/` + `app/`, CI en GitHub Actions.
- `core::dinero::Pesos`: montos en centavos enteros, con formato `$ 1.234` y `$ 1.234,56`.
- La ventana se dibuja por software por defecto (unos 19 MB de RAM); la placa de video queda como opción.

### Cambiado
- La versión web pasa a `web-legacy/` y se sigue usando hasta que la app nueva la reemplace.
