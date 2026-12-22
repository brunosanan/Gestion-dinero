//! Archivo → Importar: trae los JSON de la versión web (F1), con confirmación si ya hay datos y un
//! popup con el resultado.

use std::cell::RefCell;
use std::rc::Rc;

use gestion_core::importar::{self, Informe, Modulo, Preparado};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::estado::{self, App};
use crate::{Linea, VentanaPrincipal};

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_importar(move |modulo| {
        let modulo = if modulo == 0 {
            Modulo::Gastos
        } else {
            Modulo::Inversiones
        };
        importar(&v.unwrap(), &a, modulo);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_dialogo_confirmado(move || {
        let ventana = v.unwrap();
        ventana.set_dialogo_visible(false);
        let mut app = a.borrow_mut();
        if let Some(preparado) = app.pendiente.take() {
            guardar(&ventana, &mut app, preparado);
        }
    });

    let v = ventana.as_weak();
    ventana.on_dialogo_cancelado(move || {
        v.unwrap().set_dialogo_visible(false);
        app.borrow_mut().pendiente = None;
    });
}

/// Paso 1: elegir el archivo, leerlo, validarlo y, si ya hay datos, pedir confirmación.
fn importar(ventana: &VentanaPrincipal, app: &Rc<RefCell<App>>, modulo: Modulo) {
    // El diálogo se abre antes de tomar el estado, y atado a la ventana: mientras está abierto,
    // la ventana no responde a otros clics.
    let Some(ruta) = rfd::FileDialog::new()
        .set_title(format!("Elegí el {} de la versión web", modulo.archivo()))
        .add_filter("JSON", &["json"])
        .set_parent(&ventana.window().window_handle())
        .pick_file()
    else {
        return; // canceló
    };
    let mut app = app.borrow_mut();
    let app = &mut *app;
    let Some(base) = app.base.as_ref() else {
        return;
    };

    let hoy = app.hoy;
    let leido = std::fs::read_to_string(&ruta)
        .map_err(gestion_core::Error::from)
        .and_then(|texto| -> gestion_core::Resultado<Box<dyn Preparado>> {
            Ok(match modulo {
                Modulo::Gastos => Box::new(importar::preparar_gastos(&texto, hoy)?),
                Modulo::Inversiones => Box::new(importar::preparar_cartera(&texto)?),
            })
        });
    let preparado = match leido {
        Ok(p) => p,
        Err(error) => {
            return aviso(
                ventana,
                "No se pudo importar",
                &format!("{}\n\nArchivo: {}", error, ruta.display()),
                vec![],
            );
        }
    };

    let actuales = match importar::datos_actuales(base, modulo) {
        Ok(n) => n,
        Err(error) => return aviso(ventana, "No se pudo importar", &error.to_string(), vec![]),
    };
    if actuales == 0 {
        return guardar(ventana, app, preparado);
    }

    let nuevos: usize = preparado.a_importar().iter().map(|(_, n)| n).sum();
    let mut mensaje = format!(
        "Ya hay {actuales} registros de {}. Se van a reemplazar por los {nuevos} del archivo. \
         Antes se hace un backup.",
        modulo.nombre()
    );
    let descartadas = preparado.descartadas().len();
    if descartadas > 0 {
        mensaje.push_str(&format!(
            "\n\nOjo: {descartadas} filas del archivo no se pueden importar. Al terminar te muestro cuáles."
        ));
    }
    app.pendiente = Some(preparado);
    ventana.set_dialogo_titulo(format!("¿Reemplazar los datos de {}?", modulo.nombre()).into());
    ventana.set_dialogo_mensaje(mensaje.into());
    ventana.set_dialogo_lineas(modelo(vec![]));
    ventana.set_dialogo_pregunta(true);
    ventana.set_dialogo_confirmar("Reemplazar".into());
    ventana.set_dialogo_visible(true);
}

/// Paso 2: guardar en la base, mostrar el resultado y redibujar todo con los datos nuevos.
fn guardar(ventana: &VentanaPrincipal, app: &mut App, preparado: Box<dyn Preparado>) {
    let Some(base) = app.base.as_mut() else {
        return;
    };
    match preparado.guardar(base) {
        Ok(informe) => {
            // Primero se redibuja y después se muestra el popup (si redibujar falla, su aviso
            // quedaría tapado por el del resultado).
            estado::refrescar(ventana, app);
            mostrar_informe(ventana, &informe);
        }
        Err(error) => aviso(
            ventana,
            "No se pudo importar",
            &format!("{error}\n\nNo se cambió nada."),
            vec![],
        ),
    }
}

/// El popup del resultado: "Importación exitosa", o la lista de lo que no se pudo importar.
fn mostrar_informe(ventana: &VentanaPrincipal, informe: &Informe) {
    let mut lineas: Vec<Linea> = informe
        .importadas
        .iter()
        .map(|(que, n)| linea(&format!("{que}: {n}"), ""))
        .collect();
    let (titulo, mensaje) = if informe.exitosa() {
        (
            "Importación exitosa".to_string(),
            format!(
                "Se importaron todos los datos de {}.",
                informe.modulo.nombre()
            ),
        )
    } else {
        let mut partes = Vec::new();
        if !informe.descartadas.is_empty() {
            partes.push(format!(
                "{} filas no se importaron",
                informe.descartadas.len()
            ));
            lineas.push(linea("No se importaron:", ""));
            for d in &informe.descartadas {
                lineas.push(linea(
                    &format!("{} #{}: {}", d.lista, d.posicion, d.motivo),
                    &d.contenido,
                ));
            }
        }
        if !informe.avisos.is_empty() {
            partes.push(format!(
                "{} se importaron con un arreglo",
                informe.avisos.len()
            ));
            lineas.push(linea("Importados con un arreglo:", ""));
            for a in &informe.avisos {
                lineas.push(linea(a, " "));
            }
        }
        (
            "Importación con observaciones".to_string(),
            format!(
                "El resto de {} se importó bien: {}.",
                informe.modulo.nombre(),
                partes.join(" y ")
            ),
        )
    };
    let mensaje = match &informe.backup {
        Some(ruta) => format!("{mensaje}\nBackup previo: {}", ruta.display()),
        None => mensaje,
    };
    aviso(ventana, &titulo, &mensaje, lineas);
}

/// Un popup con un solo botón.
pub fn aviso(ventana: &VentanaPrincipal, titulo: &str, mensaje: &str, lineas: Vec<Linea>) {
    ventana.set_dialogo_titulo(titulo.into());
    ventana.set_dialogo_mensaje(mensaje.into());
    ventana.set_dialogo_lineas(modelo(lineas));
    ventana.set_dialogo_pregunta(false);
    ventana.set_dialogo_confirmar("Aceptar".into());
    ventana.set_dialogo_visible(true);
}

pub fn linea(texto: &str, detalle: &str) -> Linea {
    Linea {
        texto: SharedString::from(texto),
        detalle: SharedString::from(detalle),
    }
}

pub fn modelo(lineas: Vec<Linea>) -> ModelRc<Linea> {
    ModelRc::new(VecModel::from(lineas))
}
