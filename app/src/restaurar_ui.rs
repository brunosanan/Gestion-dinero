//! La ventana "Restaurar una copia de seguridad" (decisiones F5-3 y F5-4). También sirve cuando la base está dañada
//! y la app no la pudo abrir.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gestion_core::db::{self, Base};
use gestion_core::fechas::fecha_ar;
use gestion_core::respaldo::{self, Backup, TipoBackup};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::estado::{self, App, Pregunta};
use crate::importar_ui::aviso;
use crate::{BackupUi, Restaurar, VentanaPrincipal, config_ui, inversiones};

/// "22/12/2026 15:57", o solo la fecha en los diarios.
pub fn cuando(b: &Backup) -> String {
    match b.hora {
        Some(h) => h.format("%d/%m/%Y %H:%M").to_string(),
        None => fecha_ar(b.fecha),
    }
}

fn tipo(t: &TipoBackup) -> String {
    match t {
        TipoBackup::Diario => "Diaria, antes del primer cambio del día".into(),
        TipoBackup::Mensual => "La última de ese mes".into(),
        TipoBackup::Manual => "Manual".into(),
        TipoBackup::Previo(motivo) => match motivo.as_str() {
            "importar-gastos" => "Antes de importar Gastos".into(),
            "importar-inversiones" => "Antes de importar Inversiones".into(),
            "restaurar" => "Antes de restaurar otra copia".into(),
            "migracion" => "Antes de actualizar la app".into(),
            otro => format!("Previa ({otro})"),
        },
    }
}

fn contenido(registros: Option<(i64, i64)>) -> String {
    let n = |n: i64, uno: &str, varios: &str| format!("{n} {}", if n == 1 { uno } else { varios });
    match registros {
        Some((g, i)) => format!(
            "{} y {}",
            n(g, "movimiento", "movimientos"),
            n(i, "operación", "operaciones")
        ),
        None => "No se puede leer".into(),
    }
}

fn tamano(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0).replace('.', ",")
    }
}

fn abrir(ventana: &VentanaPrincipal, app: &mut App) {
    app.config.backups = respaldo::listar(&app.carpeta);
    let filas: Vec<BackupUi> = app
        .config
        .backups
        .iter()
        .map(|b| BackupUi {
            fecha: cuando(b).into(),
            tipo: tipo(&b.tipo).into(),
            contenido: contenido(b.registros).into(),
            tamano: tamano(b.bytes).into(),
            sirve: b.registros.is_some(),
        })
        .collect();
    let r = ventana.global::<Restaurar>();
    r.set_backups(ModelRc::new(VecModel::from(filas)));
    r.set_abierto(true);
}

/// Pide confirmación. `que`: "la copia de seguridad del 22/12/2026 15:57 (574 movimientos y 68 operaciones)".
fn confirmar(ventana: &VentanaPrincipal, app: &mut App, ruta: &Path, que: &str) {
    let antes = if app.base.is_some() {
        "Antes se guarda una copia de cómo están ahora."
    } else {
        "El archivo dañado no se borra: queda en la carpeta de datos con otro nombre."
    };
    estado::preguntar(
        ventana,
        app,
        Pregunta::Restaurar(ruta.to_path_buf()),
        "¿Restaurar los datos?",
        &format!(
            "Todo lo de Gastos e Inversiones se va a reemplazar por {que}. {antes}\n\n\
             No se deshace con Ctrl+Z."
        ),
        "Restaurar",
    );
}

/// Ya confirmado: restaura, olvida lo que se podía deshacer y redibuja todo.
pub fn restaurar(ventana: &VentanaPrincipal, app: &mut App, ruta: &Path) {
    let hecho = match app.base.as_mut() {
        Some(base) => respaldo::restaurar(base, ruta).map(|previo| {
            format!(
                "Si no era la copia buscada, se puede volver a como estaba con la copia de seguridad \"{}\".",
                previo.file_name().unwrap_or_default().to_string_lossy()
            )
        }),
        None => respaldo::recuperar(&app.carpeta, ruta).map(|base| {
            recuperada(ventana, app, base);
            "La base dañada quedó en la carpeta de datos con el nombre \"gestion-danada\".".into()
        }),
    };
    let detalle = match hecho {
        Ok(d) => d,
        Err(e) => {
            return aviso(
                ventana,
                "No se pudo restaurar",
                &format!("{e}\n\nLos datos quedaron como estaban."),
                vec![],
            );
        }
    };
    ventana.global::<Restaurar>().set_abierto(false);
    app.historial.vaciar();
    inversiones::olvidar_cambios(&mut app.inv);
    app.mes_abierto = None;
    estado::refrescar(ventana, app);
    config_ui::al_restaurar(ventana, app);
    // El backup puede tener tickers sin precio: se piden los que falten.
    inversiones::actualizar_precios(ventana, app, false);
    aviso(ventana, "Datos restaurados", &detalle, vec![]);
}

/// La app había abierto sin base: ahora tiene una.
fn recuperada(ventana: &VentanaPrincipal, app: &mut App, base: Base) {
    app.inv.abrir_cache(&base);
    app.base = Some(base);
    ventana.set_base_ok(true);
    ventana.set_base_danada(false);
    ventana.set_estado_base(format!("Datos en {}", app.carpeta.join(db::ARCHIVO).display()).into());
}

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let r = ventana.global::<Restaurar>();

    let v = ventana.as_weak();
    let a = app.clone();
    r.on_abrir(move || abrir(&v.unwrap(), &mut a.borrow_mut()));

    let v = ventana.as_weak();
    r.on_cerrar(move || v.unwrap().global::<Restaurar>().set_abierto(false));

    let v = ventana.as_weak();
    let a = app.clone();
    r.on_elegir(move |i| {
        let mut app = a.borrow_mut();
        let Some(b) = app.config.backups.get(i as usize).cloned() else {
            return;
        };
        let que = format!(
            "la copia de seguridad del {} ({})",
            cuando(&b),
            contenido(b.registros)
        );
        confirmar(&v.unwrap(), &mut app, &b.ruta, &que);
    });

    let v = ventana.as_weak();
    r.on_otro_archivo(move || {
        let ventana = v.unwrap();
        // El diálogo se abre antes de tomar el estado (como al importar).
        let Some(ruta) = rfd::FileDialog::new()
            .set_title("Elegir una copia de seguridad de Gestión de dinero")
            .add_filter("Copia de seguridad", &["db"])
            .set_parent(&ventana.window().window_handle())
            .pick_file()
        else {
            return; // canceló
        };
        let que = format!("lo que hay en {}", ruta.display());
        confirmar(&ventana, &mut app.borrow_mut(), &ruta, &que);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textos_de_la_lista() {
        assert_eq!(contenido(Some((1, 68))), "1 movimiento y 68 operaciones");
        assert_eq!(contenido(None), "No se puede leer");
        assert_eq!(tamano(163_840), "160 KB");
        assert_eq!(tamano(1_572_864), "1,5 MB");
        assert_eq!(
            tipo(&TipoBackup::Previo("importar-gastos".into())),
            "Antes de importar Gastos"
        );
    }
}
