//! Pantalla de inicio (F1): resumen de lo que hay en la base e importación de los JSON de la web.

use std::cell::RefCell;
use std::rc::Rc;

use gestion_core::db::Base;
use gestion_core::fechas;
use gestion_core::gastos::{self, Kind};
use gestion_core::importar::{self, Informe, Modulo, Preparado};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{Linea, VentanaPrincipal};

/// Lo que la pantalla necesita recordar entre un clic y otro.
pub struct Estado {
    pub base: Option<Base>,
    /// Un archivo ya leído que espera la confirmación del usuario para reemplazar los datos.
    pendiente: Option<Box<dyn Preparado>>,
}

impl Estado {
    pub fn new(base: Option<Base>) -> Self {
        Estado {
            base,
            pendiente: None,
        }
    }
}

/// Conecta los botones de la ventana.
pub fn conectar(ventana: &VentanaPrincipal, estado: Rc<RefCell<Estado>>) {
    let v = ventana.as_weak();
    let e = estado.clone();
    ventana.on_importar(move |modulo| {
        let modulo = if modulo == 0 {
            Modulo::Gastos
        } else {
            Modulo::Inversiones
        };
        importar(&v.unwrap(), &e, modulo);
    });

    let v = ventana.as_weak();
    let e = estado.clone();
    ventana.on_dialogo_confirmado(move || {
        let ventana = v.unwrap();
        ventana.set_dialogo_visible(false);
        let mut estado = e.borrow_mut();
        if let Some(preparado) = estado.pendiente.take() {
            guardar(&ventana, &mut estado, preparado);
        }
    });

    let v = ventana.as_weak();
    ventana.on_dialogo_cancelado(move || {
        v.unwrap().set_dialogo_visible(false);
        estado.borrow_mut().pendiente = None;
    });
}

/// Paso 1: elegir el archivo, leerlo, validarlo y, si ya hay datos, pedir confirmación.
fn importar(ventana: &VentanaPrincipal, estado: &Rc<RefCell<Estado>>, modulo: Modulo) {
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
    let mut estado = estado.borrow_mut();
    let estado = &mut *estado;
    let Some(base) = estado.base.as_ref() else {
        return;
    };

    let leido = std::fs::read_to_string(&ruta)
        .map_err(gestion_core::Error::from)
        .and_then(|texto| -> gestion_core::Resultado<Box<dyn Preparado>> {
            Ok(match modulo {
                Modulo::Gastos => Box::new(importar::preparar_gastos(&texto, fechas::hoy())?),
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
        return guardar(ventana, estado, preparado);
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
    estado.pendiente = Some(preparado);
    ventana.set_dialogo_titulo(format!("¿Reemplazar los datos de {}?", modulo.nombre()).into());
    ventana.set_dialogo_mensaje(mensaje.into());
    ventana.set_dialogo_lineas(modelo(vec![]));
    ventana.set_dialogo_pregunta(true);
    ventana.set_dialogo_confirmar("Reemplazar".into());
    ventana.set_dialogo_visible(true);
}

/// Paso 2: guardar en la base y mostrar el resultado.
fn guardar(ventana: &VentanaPrincipal, estado: &mut Estado, preparado: Box<dyn Preparado>) {
    let Some(base) = estado.base.as_mut() else {
        return;
    };
    match preparado.guardar(base) {
        Ok(informe) => {
            mostrar_informe(ventana, &informe);
            refrescar(ventana, estado);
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

fn aviso(ventana: &VentanaPrincipal, titulo: &str, mensaje: &str, lineas: Vec<Linea>) {
    ventana.set_dialogo_titulo(titulo.into());
    ventana.set_dialogo_mensaje(mensaje.into());
    ventana.set_dialogo_lineas(modelo(lineas));
    ventana.set_dialogo_pregunta(false);
    ventana.set_dialogo_confirmar("Aceptar".into());
    ventana.set_dialogo_visible(true);
}

/// Vuelve a leer la base y actualiza los dos resúmenes.
pub fn refrescar(ventana: &VentanaPrincipal, estado: &Estado) {
    let Some(base) = estado.base.as_ref() else {
        return;
    };
    let (g, i) = match (resumen_gastos(base), resumen_inversiones(base)) {
        (Ok(g), Ok(i)) => (g, i),
        (Err(e), _) | (_, Err(e)) => {
            let error = vec![linea("No se pudo leer la base", &e.to_string())];
            (error.clone(), error)
        }
    };
    ventana.set_resumen_gastos(modelo(g));
    ventana.set_resumen_inversiones(modelo(i));
}

fn resumen_gastos(base: &Base) -> gestion_core::Resultado<Vec<Linea>> {
    let b = gastos::balances(&gastos::Movimientos::cargar(base, fechas::hoy())?);
    let contar = |k: Kind| {
        b.por_tipo
            .iter()
            .filter(|t| t.kind == k)
            .map(|t| t.cantidad)
            .sum::<usize>()
    };
    let desde = base
        .config("autoFrom")?
        .map(|f| format!("desde el {}", fecha_ar(&f)))
        .unwrap_or_else(|| "desde hoy".into());
    let mut l = vec![
        linea("Balance líquido", &b.liquido.fmt_entero()),
        linea("Reservado para impuestos", &b.reservado.fmt_entero()),
        linea("Balance total", &b.total.fmt_entero()),
        linea("Movimientos", ""),
        linea("Ingresos", &contar(Kind::Ingreso).to_string()),
        linea("Egresos", &contar(Kind::Egreso).to_string()),
        linea(
            &format!("…de ellos, desde Inversiones ({desde})"),
            &b.desde_inversiones.to_string(),
        ),
        linea("Total por tipo", ""),
    ];
    for t in &b.por_tipo {
        let k = if t.kind == Kind::Ingreso {
            "Ingreso"
        } else {
            "Egreso"
        };
        l.push(linea(
            &format!("{k} · {} ({})", t.label, t.cantidad),
            &t.total.fmt_entero(),
        ));
    }
    Ok(l)
}

fn resumen_inversiones(base: &Base) -> gestion_core::Resultado<Vec<Linea>> {
    let contar = |tabla: &str| -> gestion_core::Resultado<String> {
        let n: i64 =
            base.conexion()
                .query_row(&format!("SELECT COUNT(*) FROM {tabla}"), [], |f| f.get(0))?;
        Ok(n.to_string())
    };
    Ok(vec![
        linea("Registros", ""),
        linea("Operaciones de CEDEARs", &contar("cedear_op")?),
        linea("Operaciones de Bitcoin", &contar("cripto_op")?),
        linea("Splits", &contar("split")?),
        linea(
            "Sugerencias de split descartadas",
            &contar("split_descartado")?,
        ),
        linea("Metas de aportes", &contar("meta_aporte")?),
        linea("Objetivos", &contar("objetivo")?),
        linea("Compras mínimas", &contar("compra_minima")?),
        linea("Preferencias", ""),
        linea(
            "Dólar para medir BTC",
            &base.config("cryptoRef")?.unwrap_or_else(|| "—".into()),
        ),
        linea(
            "Cómo se compra BTC",
            &base.config("btcVia")?.unwrap_or_else(|| "—".into()),
        ),
    ])
}

/// `AAAA-MM-DD` → `DD/MM/AAAA`.
fn fecha_ar(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    match p.as_slice() {
        [a, m, d] => format!("{d}/{m}/{a}"),
        _ => iso.to_string(),
    }
}

fn linea(texto: &str, detalle: &str) -> Linea {
    Linea {
        texto: SharedString::from(texto),
        detalle: SharedString::from(detalle),
    }
}

fn modelo(lineas: Vec<Linea>) -> ModelRc<Linea> {
    ModelRc::new(VecModel::from(lineas))
}
