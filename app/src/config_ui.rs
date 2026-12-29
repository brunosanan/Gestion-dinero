//! La pantalla de Configuración (decisiones F5-7 y F5-8): backup a mano, exportar, desde qué fecha
//! entran las operaciones de Inversiones a Gastos, cómo se cuentan los meses y cómo se dibuja la ventana.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gestion_core::exportar::{self, Formato, Que};
use gestion_core::fechas::{self, NaiveDate, fecha_ar};
use gestion_core::gastos::{Mes, ModoMes};
use gestion_core::respaldo::{self, Backup};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::dibujo::{self, Dibujo};
use crate::estado::{self, App, Pregunta};
use crate::importar_ui::{aviso, linea};
use crate::{Config, VentanaPrincipal, calendario, restaurar_ui};

#[derive(Default)]
pub struct EstadoConfig {
    /// El mes que muestra el calendario.
    cal: Option<Mes>,
    /// Los backups de la ventana "Restaurar", en el orden en que se ven.
    pub backups: Vec<Backup>,
}

/// Completa la pantalla (al entrar y después de cada cosa que la cambia).
pub fn pintar(ventana: &VentanaPrincipal, app: &App) {
    let c = ventana.global::<Config>();
    c.set_base_ok(app.base.is_some());
    c.set_carpeta(app.carpeta.display().to_string().into());
    c.set_ultimo_backup(
        match respaldo::listar(&app.carpeta).first() {
            Some(b) => format!("Última: {}", restaurar_ui::cuando(b)),
            None => "Todavía no hay ninguna".into(),
        }
        .into(),
    );
    let falla = app.base.as_ref().and_then(|b| b.falla_backup());
    c.set_falla_backup(
        falla
            .map_or(String::new(), |f| {
                format!("No se pudo hacer la copia de seguridad de hoy: {f}")
            })
            .into(),
    );
    let modo = app.movs.as_ref().map_or(ModoMes::Cobro, |m| m.modo_mes());
    c.set_meses((modo == ModoMes::Calendario) as i32);
    let elegido = Dibujo::leer(app.base.as_ref());
    c.set_dibujo((elegido == Dibujo::PlacaDeVideo) as i32);
    c.set_dibujo_nota(
        if ventana.get_dibujo() == elegido.nombre() {
            ""
        } else {
            " El cambio se aplica la próxima vez que abras la app."
        }
        .into(),
    );
}

fn poner_desde(ventana: &VentanaPrincipal, app: &App) {
    let c = ventana.global::<Config>();
    c.set_desde(
        app.movs
            .as_ref()
            .map_or(String::new(), |m| fecha_ar(m.auto_desde()))
            .into(),
    );
    c.set_desde_error("".into());
}

fn backup_ahora(ventana: &VentanaPrincipal, app: &App) {
    let Some(base) = &app.base else {
        return;
    };
    match respaldo::backup_manual(base) {
        Ok(ruta) => {
            let nombre = ruta.file_name().unwrap_or_default().to_string_lossy();
            estado::avisar(ventana, app, &format!("Copia de seguridad hecha: {nombre}"));
        }
        Err(e) => aviso(
            ventana,
            "No se pudo hacer la copia de seguridad",
            &e.to_string(),
            vec![],
        ),
    }
    pintar(ventana, app);
}

/// Guarda desde qué fecha entran a Gastos las operaciones de Inversiones, y rehace las cuentas.
fn guardar_desde(ventana: &VentanaPrincipal, app: &mut App) {
    let c = ventana.global::<Config>();
    let Some(nueva) = fechas::leer(&c.get_desde(), app.hoy) else {
        return c.set_desde_error("Ingresar una fecha válida, como 15/01/2026.".into());
    };
    let (Some(base), Some(movs)) = (&app.base, &app.movs) else {
        return;
    };
    let antes = movs.auto_desde();
    if nueva != antes
        && let Err(e) = base.guardar_auto_desde(nueva)
    {
        return c.set_desde_error(format!("No se pudo guardar: {e}").into());
    }
    c.set_cal_abierto(false);
    if nueva != antes {
        estado::refrescar(ventana, app);
        let texto = format!(
            "Inversiones cuenta en Gastos desde el {} (antes, {})",
            fecha_ar(nueva),
            fecha_ar(antes)
        );
        estado::avisar(ventana, app, &texto);
    }
    poner_desde(ventana, app);
}

fn pintar_calendario(c: &Config, app: &App) {
    let Some(mes) = app.config.cal else {
        return;
    };
    let elegida = fechas::leer(&c.get_desde(), app.hoy);
    let (titulo, dias) = calendario::armar(mes, elegida, app.hoy);
    c.set_cal_titulo(titulo.into());
    c.set_cal_dias(ModelRc::new(VecModel::from(dias)));
}

fn elegir_dibujo(ventana: &VentanaPrincipal, app: &App, i: i32) {
    let elegido = if i == 1 {
        Dibujo::PlacaDeVideo
    } else {
        Dibujo::Software
    };
    if let Some(base) = &app.base
        && let Err(e) = base.guardar_config(dibujo::CLAVE, elegido.clave())
    {
        aviso(ventana, "No se pudo guardar", &e.to_string(), vec![]);
    }
    pintar(ventana, app);
}

/// Cambia cómo se cuentan los meses y rehace las cuentas de Gastos e Inversiones.
fn elegir_meses(ventana: &VentanaPrincipal, app: &mut App, i: i32) {
    let elegido = if i == 1 {
        ModoMes::Calendario
    } else {
        ModoMes::Cobro
    };
    if let Some(base) = &app.base {
        match elegido.guardar(base) {
            Ok(()) => estado::refrescar(ventana, app),
            Err(e) => aviso(ventana, "No se pudo guardar", &e.to_string(), vec![]),
        }
    }
    pintar(ventana, app);
}

/// Arma los archivos y pregunta dónde guardarlos. Uno solo: el diálogo "Guardar como" de Windows, que
/// ya avisa si existe. Varios: se elige la carpeta y, si alguno ya está, se pregunta antes de pisarlo.
fn exportar(ventana: &VentanaPrincipal, app: &Rc<RefCell<App>>) {
    let c = ventana.global::<Config>();
    let que = match c.get_que() {
        1 => Que::Gastos,
        2 => Que::Inversiones,
        _ => Que::Todo,
    };
    let (formato, filtro, extension) = if c.get_formato() == 1 {
        (Formato::Csv, "CSV", "csv")
    } else {
        (Formato::Json, "JSON", "json")
    };
    // El estado se suelta antes de abrir el diálogo: mientras está abierto, la app sigue andando.
    let archivos = {
        let app = app.borrow();
        let Some(base) = &app.base else {
            return;
        };
        exportar::archivos(base, que, formato, app.hoy)
    };
    let archivos = match archivos {
        Ok(a) => a,
        Err(e) => return aviso(ventana, "No se pudo exportar", &e.to_string(), vec![]),
    };
    let dialogo = rfd::FileDialog::new().set_parent(&ventana.window().window_handle());
    if let [archivo] = archivos.as_slice() {
        let ruta = dialogo
            .set_title(format!("Exportar {}", archivo.nombre))
            .set_file_name(archivo.nombre)
            .add_filter(filtro, &[extension])
            .save_file();
        if let Some(ruta) = ruta {
            escribir(ventana, &[(ruta, archivo.contenido.clone())]);
        }
        return;
    }
    let Some(carpeta) = dialogo
        .set_title("Elegir la carpeta donde guardar los archivos")
        .pick_folder()
    else {
        return; // canceló
    };
    let archivos: Vec<(PathBuf, String)> = archivos
        .into_iter()
        .map(|a| (carpeta.join(a.nombre), a.contenido))
        .collect();
    let ya_estan: Vec<String> = archivos
        .iter()
        .filter(|(ruta, _)| ruta.exists())
        .map(|(ruta, _)| nombre(ruta))
        .collect();
    if ya_estan.is_empty() {
        return escribir(ventana, &archivos);
    }
    estado::preguntar(
        ventana,
        &mut app.borrow_mut(),
        Pregunta::Exportar(archivos),
        "¿Reemplazar los archivos?",
        &format!(
            "En {} ya hay: {}. Se van a reemplazar por los exportados.",
            carpeta.display(),
            ya_estan.join(", ")
        ),
        "Reemplazar",
    );
}

fn nombre(ruta: &std::path::Path) -> String {
    ruta.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Escribe los archivos y muestra dónde quedaron.
pub fn escribir(ventana: &VentanaPrincipal, archivos: &[(PathBuf, String)]) {
    let mut lineas = Vec::new();
    for (ruta, contenido) in archivos {
        if let Err(e) = exportar::escribir(ruta, contenido) {
            let mensaje = if lineas.is_empty() {
                format!("{e}\n\nArchivo: {}", ruta.display())
            } else {
                format!(
                    "{e}\n\nArchivo: {}\n\nEstos sí se guardaron:",
                    ruta.display()
                )
            };
            return aviso(ventana, "No se pudo exportar", &mensaje, lineas);
        }
        lineas.push(linea(&nombre(ruta), &ruta.display().to_string()));
    }
    aviso(ventana, "Exportación lista", "Se guardó:", lineas);
}

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let c = ventana.global::<Config>();

    let v = ventana.as_weak();
    let a = app.clone();
    c.on_abierta(move || {
        let ventana = v.unwrap();
        let app = a.borrow();
        poner_desde(&ventana, &app);
        pintar(&ventana, &app);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    c.on_backup_ahora(move || backup_ahora(&v.unwrap(), &a.borrow()));

    let v = ventana.as_weak();
    let a = app.clone();
    c.on_exportar(move || exportar(&v.unwrap(), &a));

    let v = ventana.as_weak();
    let a = app.clone();
    c.on_desde_guardar(move || guardar_desde(&v.unwrap(), &mut a.borrow_mut()));

    let v = ventana.as_weak();
    let a = app.clone();
    c.on_desde_mover(move |n| {
        let ventana = v.unwrap();
        let c = ventana.global::<Config>();
        let f = calendario::mover(&c.get_desde(), n, a.borrow().hoy);
        c.set_desde(fecha_ar(f).into());
        pintar_calendario(&c, &a.borrow());
    });

    let v = ventana.as_weak();
    let a = app.clone();
    c.on_cal_abrir(move || {
        let ventana = v.unwrap();
        let c = ventana.global::<Config>();
        let mut app = a.borrow_mut();
        let elegida = fechas::leer(&c.get_desde(), app.hoy).unwrap_or(app.hoy);
        app.config.cal = Some(Mes::de(elegida));
        pintar_calendario(&c, &app);
        c.set_cal_abierto(true);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    c.on_cal_mover(move |n| {
        let mut app = a.borrow_mut();
        app.config.cal = app
            .config
            .cal
            .map(|m| if n < 0 { m.anterior() } else { m.siguiente() });
        pintar_calendario(&v.unwrap().global::<Config>(), &app);
    });

    let v = ventana.as_weak();
    c.on_cal_elegir(move |iso| {
        let ventana = v.unwrap();
        let c = ventana.global::<Config>();
        if let Ok(f) = NaiveDate::parse_from_str(&iso, "%Y-%m-%d") {
            c.set_desde(fecha_ar(f).into());
        }
        c.set_cal_abierto(false);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    c.on_meses_elegido(move |i| elegir_meses(&v.unwrap(), &mut a.borrow_mut(), i));

    let v = ventana.as_weak();
    c.on_dibujo_elegido(move |i| elegir_dibujo(&v.unwrap(), &app.borrow(), i));
}

/// Los datos cambiaron por otros: la fecha escrita y el último backup también.
pub fn al_restaurar(ventana: &VentanaPrincipal, app: &App) {
    poner_desde(ventana, app);
    pintar(ventana, app);
}
