# Gestión de dinero

App de escritorio para Windows con dos módulos:

- **Gastos:** ingresos y egresos en pesos, balances, meses de sueldo a sueldo, detalle por mes y Mejoras.
- **Inversiones:** cartera de CEDEARs y Bitcoin, en dólares.

Está hecha en **Rust + [Slint](https://slint.dev)**, guarda los datos en **SQLite** y se instala con **Velopack**.

> **Estado:** beta. Gastos e Inversiones están completos, con backups, exportar, instalador y actualizaciones
> (fases F0 a F6); faltan las terminaciones (F7). La versión web anterior está en
> [`web-legacy/`](web-legacy/README.md). El plan
> completo, con decisiones y diagramas, está en [`docs/PLAN.md`](docs/PLAN.md). Si trabajás con un
> agente (Claude Code), sus instrucciones están en [`CLAUDE.md`](CLAUDE.md).

## Instalar

Bajá `GestionDinero-win-Setup.exe` de la [última versión](https://github.com/brunosanan/Gestion-dinero/releases/latest)
y abrilo (Windows 10/11 de 64 bits). Como no está firmado, Windows muestra "Windows protegió su PC": tocá
**Más información → Ejecutar de todas formas**. La app avisa sola cuando hay una versión nueva.

Para desinstalarla, desde Windows (conserva tus datos) o desde Configuración → Desinstalar… (podés borrarlos).

## Requisitos para compilar

- Windows 10/11 de 64 bits.
- [Rust](https://rustup.rs) con el toolchain `stable-x86_64-pc-windows-msvc`:
  `winget install Rustlang.Rustup`.
- Las herramientas de C++ de Visual Studio (Build Tools 2022, con "Desarrollo para el escritorio con C++":
  MSVC y el Windows SDK). Revisá que estén esos componentes: una instalación a medias no alcanza.
- Para los tests golden contra la web, [Node.js](https://nodejs.org) (solo si hay que regenerarlos).

## Comandos

```powershell
cargo run -p gestion-dinero            # abre la app (modo desarrollo, con consola para ver errores)
cargo test --workspace                 # corre todos los tests
cargo fmt --all                        # da formato al código
cargo clippy --workspace --all-targets # revisa el código en busca de problemas comunes
cargo build --release -p gestion-dinero  # versión final: target\release\GestionDinero.exe
```

La primera compilación tarda varios minutos porque baja y compila Slint; las siguientes son rápidas.

Cómo publicar una versión y cómo probar el instalador: "Publicar una versión" en [`docs/PLAN.md`](docs/PLAN.md).

## Estructura

```
core/        lógica en Rust puro, sin interfaz: datos, cálculos, base, APIs. Con tests.
app/         la ventana: pantallas en app/ui/*.slint y el código que las conecta con core.
web-legacy/  la versión web actual, sin cambios hasta que la app nueva la reemplace.
docs/        plan (PLAN.md) e historias de usuario (hu/).
tools/       golden/ (cálculos de la web para comparar), captura.ps1 (probar la app en pantalla)
             y empaquetar.ps1 (armar el instalador).
```

`core/` no depende de `app/`: los cálculos se pueden probar sin abrir ninguna ventana.

## Datos

Los datos van en `%APPDATA%\GestionDinero\` y **nunca** se suben al repo (ver `.gitignore`).
La compilación de desarrollo (`cargo run`) usa `%APPDATA%\GestionDinero-dev\`, así las pruebas no tocan
los datos reales. En una PC nueva esa carpeta arranca vacía: se cargan los datos con Archivo → Importar.

## Cambios

Ver [`CHANGELOG.md`](CHANGELOG.md).

## Licencias de terceros

La interfaz usa Slint bajo su *Royalty-free license*, que pide mencionar a Slint en la app
(está en Configuración → Acerca de).
