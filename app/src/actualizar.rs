//! Actualizaciones (decisión P7) y desinstalar desde la app (F6-3), con Velopack.
//!
//! Una vez por día se busca en un hilo si hay una versión nueva; si la hay, se pregunta antes de bajarla.
//! Lo que hay que hacer con el programa cerrado (instalar la versión nueva o desinstalar) se anota en
//! `Actualizador::al_salir` y lo hace `terminar`, después de que se cerró la ventana.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gestion_core::fechas::NaiveDate;
use gestion_core::respaldo;
use slint::{ComponentHandle, Weak};
use velopack::sources::{FileSource, GithubSource};
use velopack::{UpdateCheck, UpdateInfo, UpdateManager, VelopackAsset};

use crate::estado::{self, App, Pregunta};
use crate::importar_ui::{linea, modelo};
use crate::{Actualizacion, Linea, VentanaPrincipal, rutas};

/// Claves de la tabla `config`. Son de esta PC: restaurar un backup no las cambia.
const CLAVE_BUSCADA: &str = "actualizacionBuscada";
const CLAVE_SALTEADA: &str = "versionSalteada";

/// Lo que se muestra en la ventana (`Actualizacion.paso`).
const OFRECER: i32 = 0;
const BAJANDO: i32 = 1;
const LISTA: i32 = 2;
const ERROR: i32 = 3;

/// El resultado de buscar.
enum Encontrado {
    Nueva(Box<UpdateInfo>),
    AlDia,
    /// No hay ninguna versión publicada (o las que hay son "pre-release").
    Nada,
}

/// Lo que manda el hilo.
enum Mensaje {
    Busqueda(Result<Encontrado, String>),
    Bajada(Result<(), String>),
}

/// Lo que se hace después de cerrar la ventana.
enum AlSalir {
    Instalar {
        version: Box<VelopackAsset>,
        reabrir: bool,
    },
    Desinstalar {
        borrar_datos: bool,
    },
}

#[derive(Default)]
pub struct Actualizador {
    buzon: Arc<Mutex<Option<Mensaje>>>,
    trabajando: bool,
    /// Se buscó con el botón: se contesta aunque no haya nada, y no se tiene en cuenta la salteada.
    a_pedido: bool,
    oferta: Option<Box<UpdateInfo>>,
    al_salir: Option<AlSalir>,
}

/// Falla si la app no está instalada (por ejemplo, la de desarrollo): ahí no hay nada que actualizar.
fn administrador() -> Result<UpdateManager, String> {
    match rutas::versiones_de_prueba() {
        Some(carpeta) => UpdateManager::new(FileSource::new(carpeta), None, None),
        None => UpdateManager::new(GithubSource::new(rutas::REPO, None, false), None, None),
    }
    .map_err(|e| e.to_string())
}

/// Lo primero al abrir: si Velopack abrió la app para avisarle algo (se instaló, se actualizó, se
/// desinstala), se atiende y el programa termina ahí. Esos avisos no pueden mostrar ventanas.
pub fn atender_avisos() {
    let es_aviso = std::env::args()
        .nth(1)
        .is_some_and(|a| a.starts_with("--veloapp-"));
    if es_aviso {
        velopack::VelopackApp::build().run();
        std::process::exit(0);
    }
}

/// Si quedó una versión bajada sin instalar (por ejemplo, se apagó la PC), la instala y vuelve a abrir.
/// Va después de revisar que no haya otra ventana: instalar la cerraría.
pub fn iniciar() {
    velopack::VelopackApp::build().run();
}

/* ---------- Buscar ---------- */

/// Al abrir y cuando cambia el día: busca una vez por día, sin molestar si no hay internet.
pub fn buscar_si_toca(ventana: &VentanaPrincipal, app: &mut App) {
    let buscada = app
        .base
        .as_ref()
        .and_then(|b| b.config(CLAVE_BUSCADA).ok().flatten());
    if buscada.as_deref() != Some(iso(app.hoy).as_str()) {
        buscar(ventana, app, false);
    }
}

fn iso(f: NaiveDate) -> String {
    f.format("%Y-%m-%d").to_string()
}

fn buscar(ventana: &VentanaPrincipal, app: &mut App, a_pedido: bool) {
    let act = &mut app.actualizador;
    if act.trabajando {
        // Ya está buscando sola: que conteste como si se hubiera buscado con el botón.
        if a_pedido {
            act.a_pedido = true;
            nota(ventana, "Buscando…");
        }
        return;
    }
    if let Some(AlSalir::Instalar { version, .. }) = &act.al_salir {
        if a_pedido {
            let texto = al_cerrar(&version.Version);
            estado::avisar(ventana, app, &texto);
        }
        return;
    }
    if act.al_salir.is_some() || administrador().is_err() {
        return;
    }
    act.trabajando = true;
    act.a_pedido = a_pedido;
    nota(ventana, if a_pedido { "Buscando…" } else { "" });
    let buzon = act.buzon.clone();
    let v = ventana.as_weak();
    std::thread::spawn(move || {
        let r = administrador().and_then(|m| match m.check_for_updates() {
            Ok(UpdateCheck::UpdateAvailable(info)) => Ok(Encontrado::Nueva(info)),
            Ok(UpdateCheck::NoUpdateAvailable) => Ok(Encontrado::AlDia),
            Ok(UpdateCheck::RemoteIsEmpty) => Ok(Encontrado::Nada),
            Err(e) => Err(e.to_string()),
        });
        avisar(&buzon, &v, Mensaje::Busqueda(r));
    });
}

/// Deja el mensaje en el buzón y llama a la ventana (desde el hilo de red).
fn avisar(buzon: &Mutex<Option<Mensaje>>, v: &Weak<VentanaPrincipal>, m: Mensaje) {
    if let Ok(mut b) = buzon.lock() {
        *b = Some(m);
    }
    let _ = v.upgrade_in_event_loop(|v| v.global::<Actualizacion>().invoke_llego());
}

fn nota(ventana: &VentanaPrincipal, texto: &str) {
    ventana.global::<Actualizacion>().set_nota(texto.into());
}

fn llego(ventana: &VentanaPrincipal, app: &mut App) {
    let mensaje = app
        .actualizador
        .buzon
        .lock()
        .ok()
        .and_then(|mut b| b.take());
    let Some(mensaje) = mensaje else {
        return;
    };
    app.actualizador.trabajando = false;
    let g = ventana.global::<Actualizacion>();
    match mensaje {
        Mensaje::Busqueda(Ok(encontrada)) => {
            if let Some(base) = &app.base {
                // Si no se puede anotar, solo se vuelve a buscar la próxima vez.
                let _ = base.guardar_config(CLAVE_BUSCADA, &iso(app.hoy));
            }
            let salteada = app
                .base
                .as_ref()
                .and_then(|b| b.config(CLAVE_SALTEADA).ok().flatten());
            let info = match encontrada {
                Encontrado::Nueva(info) => info,
                Encontrado::AlDia => return nota(ventana, "Esta es la última versión."),
                Encontrado::Nada => {
                    return nota(ventana, "No se encontró ninguna versión publicada.");
                }
            };
            let version = info.TargetFullRelease.Version.clone();
            nota(ventana, &format!("Hay una versión nueva: {version}."));
            if !app.actualizador.a_pedido && salteada.as_ref() == Some(&version) {
                return;
            }
            g.set_version(version.into());
            g.set_notas(modelo(notas(&info.TargetFullRelease.NotesMarkdown)));
            g.set_paso(OFRECER);
            g.set_abierta(true);
            app.actualizador.oferta = Some(info);
        }
        // Sin internet no se dice nada, salvo que se haya buscado con el botón.
        Mensaje::Busqueda(Err(e)) => {
            if app.actualizador.a_pedido {
                nota(ventana, &format!("No se pudo buscar: {e}"));
            }
        }
        Mensaje::Bajada(Ok(())) => g.set_paso(LISTA),
        Mensaje::Bajada(Err(e)) => {
            g.set_error(e.into());
            g.set_paso(ERROR);
        }
    }
}

/// Las notas del CHANGELOG (Markdown) como líneas: los títulos y cada punto de la lista entero, aunque
/// en el archivo ocupe varios renglones.
fn notas(markdown: &str) -> Vec<Linea> {
    let mut v: Vec<(bool, String)> = Vec::new();
    let mut seguir = false;
    for renglon in markdown.lines() {
        let r = renglon.trim();
        if r.is_empty() {
            seguir = false;
        } else if let Some(titulo) = r.strip_prefix('#') {
            v.push((true, titulo.trim_start_matches('#').trim().to_string()));
            seguir = false;
        } else if let Some(punto) = r.strip_prefix("- ") {
            v.push((false, punto.to_string()));
            seguir = true;
        } else if seguir && let Some(ultimo) = v.last_mut() {
            ultimo.1.push(' ');
            ultimo.1.push_str(r);
        } else {
            v.push((false, r.to_string()));
            seguir = true;
        }
    }
    v.into_iter()
        .map(|(titulo, t)| {
            let t = t.replace("**", "").replace('`', "");
            // En `Linea`, sin detalle es un título (negrita); con un espacio, texto común.
            linea(&t, if titulo { "" } else { " " })
        })
        .collect()
}

/* ---------- Actualizar ---------- */

fn bajar(ventana: &VentanaPrincipal, app: &mut App) {
    let act = &mut app.actualizador;
    let Some(info) = act.oferta.clone() else {
        return;
    };
    if act.trabajando {
        return;
    }
    act.trabajando = true;
    let g = ventana.global::<Actualizacion>();
    g.set_progreso(0);
    g.set_paso(BAJANDO);

    let (enviar, recibir) = std::sync::mpsc::channel::<i16>();
    let v = ventana.as_weak();
    std::thread::spawn(move || {
        for p in recibir {
            let _ = v.upgrade_in_event_loop(move |v| {
                v.global::<Actualizacion>().set_progreso(p.into());
            });
        }
    });
    let buzon = act.buzon.clone();
    let v = ventana.as_weak();
    std::thread::spawn(move || {
        let r = administrador().and_then(|m| {
            m.download_updates(&info, Some(enviar))
                .map_err(|e| e.to_string())
        });
        avisar(&buzon, &v, Mensaje::Bajada(r));
    });
}

/// "Reiniciar ahora" o "Al cerrar la app".
fn instalar(ventana: &VentanaPrincipal, app: &mut App, ahora: bool) {
    let Some(info) = app.actualizador.oferta.take() else {
        return;
    };
    let version = info.TargetFullRelease.Version.clone();
    app.actualizador.al_salir = Some(AlSalir::Instalar {
        version: Box::new(info.TargetFullRelease),
        reabrir: ahora,
    });
    ventana.global::<Actualizacion>().set_abierta(false);
    if ahora {
        let _ = slint::quit_event_loop();
    } else {
        let texto = al_cerrar(&version);
        nota(ventana, &texto);
        estado::avisar(ventana, app, &texto);
    }
}

fn al_cerrar(version: &str) -> String {
    format!("La versión {version} se instala al cerrar la app.")
}

fn saltear(ventana: &VentanaPrincipal, app: &mut App) {
    if let (Some(info), Some(base)) = (app.actualizador.oferta.take(), &app.base) {
        let _ = base.guardar_config(CLAVE_SALTEADA, &info.TargetFullRelease.Version);
    }
    ventana.global::<Actualizacion>().set_abierta(false);
}

/* ---------- Desinstalar ---------- */

/// "Desinstalar" en su ventana. Para borrar los datos se pregunta otra vez.
fn desinstalar(ventana: &VentanaPrincipal, app: &mut App) {
    let borrar = ventana.global::<Actualizacion>().get_borrar_datos();
    if !borrar {
        return confirmar_desinstalar(app, false);
    }
    estado::preguntar(
        ventana,
        app,
        Pregunta::DesinstalarTodo,
        "¿Borrar también todos los datos?",
        &format!(
            "Se borran los movimientos, las operaciones y todas las copias de seguridad de {}. \
             No se pueden recuperar.\n\nPara guardar una copia, cancelar y exportarlos antes.",
            app.carpeta.display()
        ),
        "Borrar todo y desinstalar",
    );
}

pub fn confirmar_desinstalar(app: &mut App, borrar_datos: bool) {
    app.actualizador.al_salir = Some(AlSalir::Desinstalar { borrar_datos });
    let _ = slint::quit_event_loop();
}

/// Con la ventana ya cerrada: instala la versión nueva o desinstala, si se eligió.
pub fn terminar(app: &mut App) {
    // Se cierran la base y la caché, para que nadie las tenga abiertas.
    app.base = None;
    app.inv.cerrar_cache();
    match app.actualizador.al_salir.take() {
        Some(AlSalir::Instalar { version, reabrir }) => {
            if let Ok(m) = administrador() {
                // Si no se puede, `iniciar` lo intenta la próxima vez que se abra.
                let _ = m.wait_exit_then_apply_updates(
                    version.as_ref(),
                    !reabrir,
                    reabrir,
                    Vec::<String>::new(),
                );
            }
        }
        Some(AlSalir::Desinstalar { borrar_datos }) => {
            // Primero el desinstalador: si no arranca, no se borra nada.
            if let Err(e) = lanzar_desinstalador() {
                error_al_salir(&format!(
                    "No se pudo desinstalar: {e}\n\nOtra opción es hacerlo desde Configuración \
                     de Windows → Aplicaciones. Los datos siguen como estaban."
                ));
            } else if borrar_datos && let Err(e) = respaldo::borrar_datos(&app.carpeta) {
                error_al_salir(&format!(
                    "La app se desinstaló, pero no se pudieron borrar todos los datos de {}: \
                     {e}\n\nEsa carpeta se puede borrar manualmente.",
                    app.carpeta.display()
                ));
            }
        }
        None => {}
    }
}

/// Un cartel de Windows: la ventana de la app ya se cerró.
fn error_al_salir(texto: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Gestión de dinero")
        .set_description(texto)
        .show();
}

/// El programa está en `…\current\GestionDinero.exe`, y `Update.exe` una carpeta más arriba.
fn lanzar_desinstalador() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let raiz = exe
        .parent()
        .and_then(Path::parent)
        .ok_or(std::io::ErrorKind::NotFound)?;
    std::process::Command::new(raiz.join("Update.exe"))
        .args(["uninstall", "--silent"])
        // Si la carpeta de trabajo fuera la del programa, Windows no dejaría borrarla.
        .current_dir(std::env::temp_dir())
        .spawn()?;
    Ok(())
}

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let g = ventana.global::<Actualizacion>();
    let instalada = administrador().is_ok();
    g.set_instalada(instalada);
    if !instalada {
        g.set_nota("Esta copia no está instalada: no se actualiza sola.".into());
    }

    // Todos los botones hacen lo mismo: tomar la ventana y el estado, y llamar a su función.
    let con = |f: fn(&VentanaPrincipal, &mut App)| {
        let (v, a) = (ventana.as_weak(), app.clone());
        move || f(&v.unwrap(), &mut a.borrow_mut())
    };
    g.on_buscar(con(|v, a| buscar(v, a, true)));
    g.on_llego(con(llego));
    g.on_bajar(con(bajar));
    g.on_reiniciar_ahora(con(|v, a| instalar(v, a, true)));
    g.on_al_cerrar(con(|v, a| instalar(v, a, false)));
    g.on_saltear(con(saltear));
    g.on_desinstalar(con(desinstalar));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notas_del_changelog() {
        let v = notas(
            "### Agregado\n- Uno que sigue\n  en otro renglón.\n- **Dos** con `código`\n\nSuelto\n",
        );
        let v: Vec<(String, bool)> = v
            .iter()
            .map(|l| (l.texto.to_string(), l.detalle.is_empty()))
            .collect();
        assert_eq!(
            v,
            [
                ("Agregado".to_string(), true),
                ("Uno que sigue en otro renglón.".to_string(), false),
                ("Dos con código".to_string(), false),
                ("Suelto".to_string(), false),
            ]
        );
        assert!(notas("").is_empty());
    }
}
