//! Borrar operaciones, la ventana de splits, la meta mensual y Ctrl+Z en Inversiones (decisiones
//! F4-5, F4-7, F4c-2 y F4c-6). Todo cambio pasa por `hacer`: valida que ninguna venta quede sin
//! respaldo, lo guarda con deshacer y redibuja.

use std::cell::RefCell;
use std::rc::Rc;

use gestion_core::dinero::numero;
use gestion_core::fechas::{self, NaiveDate};
use gestion_core::gastos::Mes;
use gestion_core::inversiones::Split;
use gestion_core::inversiones::cambios::{self, CambioInv, FilaOp, Pestania, mes_corto, nuevo_id};
use gestion_core::inversiones::formulario::{mes_escrito, validar_meta, validar_split};
use gestion_core::inversiones::splits::{Sugerencia, sugerencias};
use slint::ComponentHandle;

use super::formato::{celda, col, col_flex, fecha, plano};
use super::{Inversiones, modelo};
use crate::estado::{self, App};
use crate::{
    FilaUi, Modulo, SplitsInv, SugerenciaUi, TablaUi, VentanaPrincipal, calendario, importar_ui,
};

/// Valida un cambio, lo guarda (con deshacer) y redibuja todo. Devuelve el error para mostrarlo
/// donde corresponda.
pub fn hacer(
    ventana: &VentanaPrincipal,
    app: &mut App,
    cambio: CambioInv,
    aviso: &str,
) -> Result<(), String> {
    cambios::validar(&app.inv.cartera, &cambio)?;
    let Some(base) = app.base.as_mut() else {
        return Err("No se pudo abrir la base de datos.".into());
    };
    app.inv
        .historial
        .hacer(base, cambio)
        .map_err(|e| format!("No se pudo guardar: {e}"))?;
    estado::refrescar(ventana, app);
    estado::avisar(ventana, app, aviso);
    Ok(())
}

/// "Sí, borrar" en una operación de CEDEARs o de BTC.
fn borrar_op(ventana: &VentanaPrincipal, app: &mut App, id: &str) {
    let Some(base) = app.base.as_ref() else {
        return;
    };
    let fila = match FilaOp::leer(base, id) {
        Ok(Some(f)) => f,
        // Ya no está (por ejemplo, la sacó un deshacer).
        Ok(None) => return,
        Err(e) => {
            return importar_ui::aviso(ventana, "No se pudo borrar", &e.to_string(), vec![]);
        }
    };
    if let Err(e) = hacer(
        ventana,
        app,
        CambioInv::Baja(fila),
        "Borrado · Ctrl+Z para deshacer",
    ) {
        importar_ui::aviso(ventana, "No se puede borrar", &e, vec![]);
    }
}

/// Deshace (o rehace) el último cambio de Inversiones, muestra qué fue y va a esa pestaña.
pub fn deshacer(ventana: &VentanaPrincipal, app: &mut App, atras: bool) {
    let Some(base) = app.base.as_mut() else {
        return;
    };
    let resultado = if atras {
        app.inv.historial.deshacer(base)
    } else {
        app.inv.historial.rehacer(base)
    };
    match resultado.map(|c| c.map(|c| (c.pestania(), c.describir()))) {
        Ok(Some((pestania, que))) => {
            if matches!(pestania, Pestania::Plan) {
                app.inv.plan.borrador = None;
            }
            estado::refrescar(ventana, app);
            ventana.set_modulo(Modulo::Inversiones);
            ventana.set_inv_pestania(pestania as i32);
            let texto = if atras {
                format!("Se deshizo {que} · Ctrl+Y para rehacer")
            } else {
                format!("Se rehízo {que} · Ctrl+Z para deshacer")
            };
            estado::avisar(ventana, app, &texto);
        }
        Ok(None) => estado::avisar(
            ventana,
            app,
            if atras {
                "No hay nada para deshacer en Inversiones."
            } else {
                "No hay nada para rehacer en Inversiones."
            },
        ),
        Err(e) => importar_ui::aviso(
            ventana,
            if atras {
                "No se pudo deshacer"
            } else {
                "No se pudo rehacer"
            },
            &e.to_string(),
            vec![],
        ),
    }
}

/* ---------- Splits ---------- */

/// Lo que recuerda la ventana de splits.
#[derive(Default)]
pub struct EstadoSplits {
    /// Las sugerencias que se muestran (para saber cuál se tocó).
    sugerencias: Vec<Sugerencia>,
    cal: Option<Mes>,
}

/// Las sugerencias y la lista de splits (se arman en cada repintado: son pocas).
pub fn pintar_splits(ventana: &VentanaPrincipal, app: &mut App) {
    let s = ventana.global::<SplitsInv>();
    let inv = &mut app.inv;
    inv.splits.sugerencias = sugerencias(&inv.cartera, &inv.mercado);
    let sug: Vec<SugerenciaUi> = inv
        .splits
        .sugerencias
        .iter()
        .map(|c| SugerenciaUi {
            ticker: c.ticker.as_str().into(),
            texto: format!(
                "el {} el precio en dólares {} {}% de un día para el otro. Si fue un cambio de ratio, tu cantidad se multiplica por {}.",
                fecha(c.fecha),
                if c.ratio < 1.0 { "cayó" } else { "subió" },
                numero(((c.ratio - 1.0) * 100.0).abs(), 0),
                plano(c.factor)
            )
            .into(),
            boton: format!("Registrar ×{}", plano(c.factor)).into(),
        })
        .collect();
    s.set_sugerencias(modelo(sug));

    let mut lista: Vec<&Split> = inv.cartera.splits.iter().collect();
    lista.sort_by_key(|a| std::cmp::Reverse(a.fecha));
    let filas: Vec<FilaUi> = lista
        .iter()
        .map(|x| FilaUi {
            id: x.id.as_str().into(),
            celdas: modelo(vec![
                celda(fecha(x.fecha)),
                super::formato::Celda::negrita(celda(x.ticker.as_str())),
                celda(format!("1 → {}", plano(x.factor))),
            ]),
        })
        .collect();
    s.set_tabla(TablaUi {
        cols: modelo(vec![
            col("Fecha", 90.0),
            col_flex("Ticker", 90.0, true),
            col("Cambio", 90.0),
        ]),
        filas: modelo(filas),
        pie: modelo(vec![]),
        acciones: 2,
        apretada: false,
        en_vivo: false,
    });
}

fn abrir_splits(ventana: &VentanaPrincipal, app: &mut App) {
    if app.inv.form.is_some() || app.form.is_some() || app.base.is_none() {
        return;
    }
    let s = ventana.global::<SplitsInv>();
    s.set_ticker("".into());
    s.set_fecha(fechas::fecha_ar(app.hoy).into());
    s.set_factor("".into());
    s.set_error("".into());
    s.set_cal_abierto(false);
    pintar_splits(ventana, app);
    s.set_abierto(true);
}

fn split_hecho(ventana: &VentanaPrincipal, app: &mut App, cambio: CambioInv, aviso: &str) -> bool {
    let s = ventana.global::<SplitsInv>();
    match hacer(ventana, app, cambio, aviso) {
        Ok(()) => {
            s.set_error("".into());
            true
        }
        Err(e) => {
            s.set_error(e.into());
            false
        }
    }
}

fn registrar(ventana: &VentanaPrincipal, app: &mut App, i: i32) {
    let Some(c) = usize::try_from(i)
        .ok()
        .and_then(|i| app.inv.splits.sugerencias.get(i))
        .cloned()
    else {
        return;
    };
    let split = Split {
        id: nuevo_id('s'),
        ticker: c.ticker.clone(),
        fecha: c.fecha,
        factor: c.factor,
    };
    let aviso = format!(
        "Se registró el cambio de ratio de {} · Ctrl+Z para deshacer",
        c.ticker
    );
    split_hecho(ventana, app, CambioInv::AltaSplit(split), &aviso);
}

fn descartar(ventana: &VentanaPrincipal, app: &mut App, i: i32) {
    let Some(c) = usize::try_from(i)
        .ok()
        .and_then(|i| app.inv.splits.sugerencias.get(i))
        .cloned()
    else {
        return;
    };
    let cambio = CambioInv::Descarte {
        ticker: c.ticker,
        fecha: c.fecha,
    };
    split_hecho(
        ventana,
        app,
        cambio,
        "No se vuelve a sugerir · Ctrl+Z para deshacer",
    );
}

fn agregar_split(ventana: &VentanaPrincipal, app: &mut App) {
    let s = ventana.global::<SplitsInv>();
    let hoy = app.hoy;
    let split = match validar_split(
        &s.get_ticker(),
        fechas::leer(&s.get_fecha(), hoy),
        &s.get_factor(),
        hoy,
        nuevo_id('s'),
    ) {
        Ok(x) => x,
        Err(e) => return s.set_error(e.into()),
    };
    let aviso = format!(
        "Se registró el cambio de ratio de {} · Ctrl+Z para deshacer",
        split.ticker
    );
    if split_hecho(ventana, app, CambioInv::AltaSplit(split), &aviso) {
        s.set_ticker("".into());
        s.set_factor("".into());
    }
}

fn borrar_split(ventana: &VentanaPrincipal, app: &mut App, id: &str) {
    let Some(split) = app.inv.cartera.splits.iter().find(|x| x.id == id).cloned() else {
        return;
    };
    split_hecho(
        ventana,
        app,
        CambioInv::BajaSplit(split),
        "Borrado · Ctrl+Z para deshacer",
    );
}

fn pintar_cal_splits(s: &SplitsInv, mes: Mes, hoy: NaiveDate) {
    let (titulo, dias) = calendario::armar(mes, fechas::leer(&s.get_fecha(), hoy), hoy);
    s.set_cal_titulo(titulo.into());
    s.set_cal_dias(modelo(dias));
}

/* ---------- Meta mensual ---------- */

/// El mes de la meta empieza en el actual (como `g-from` de la web). Si el actual cambia (un cobro
/// nuevo, u otra forma de contar los meses), también, salvo que se haya escrito otro.
pub fn proponer_mes_meta(ventana: &VentanaPrincipal, inv: &mut Inversiones, actual: Mes) {
    let nueva = mes_escrito(&actual.to_string());
    if ventana.get_meta_mes() == inv.meta_propuesta.as_str() {
        ventana.set_meta_mes(nueva.as_str().into());
    }
    inv.meta_propuesta = nueva;
}

/// "Guardar meta": la nueva rige desde el mes que se escribió (reemplaza la de ese mes si había).
fn guardar_meta(ventana: &VentanaPrincipal, app: &mut App) {
    let (desde, usd) = match validar_meta(&ventana.get_meta_usd(), &ventana.get_meta_mes()) {
        Ok(x) => x,
        Err(e) => return ventana.set_meta_error(e.into()),
    };
    let antes = app
        .inv
        .cartera
        .metas
        .iter()
        .find(|m| m.desde == desde)
        .map(|m| m.usd);
    ventana.set_meta_error("".into());
    if antes == Some(usd) {
        ventana.set_meta_usd("".into());
        return;
    }
    let aviso = format!(
        "Se guardó la meta desde {} · Ctrl+Z para deshacer",
        mes_corto(&desde)
    );
    let cambio = CambioInv::Meta {
        desde,
        antes,
        despues: Some(usd),
    };
    match hacer(ventana, app, cambio, &aviso) {
        Ok(()) => ventana.set_meta_usd("".into()),
        Err(e) => ventana.set_meta_error(e.into()),
    }
}

fn borrar_meta(ventana: &VentanaPrincipal, app: &mut App, desde: &str) {
    let Some(antes) = app
        .inv
        .cartera
        .metas
        .iter()
        .find(|m| m.desde == desde)
        .map(|m| m.usd)
    else {
        return;
    };
    let cambio = CambioInv::Meta {
        desde: desde.to_string(),
        antes: Some(antes),
        despues: None,
    };
    if let Err(e) = hacer(ventana, app, cambio, "Borrado · Ctrl+Z para deshacer") {
        ventana.set_meta_error(e.into());
    }
}

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_inv_borrar(move |id| borrar_op(&v.unwrap(), &mut a.borrow_mut(), &id));

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_meta_guardar(move || guardar_meta(&v.unwrap(), &mut a.borrow_mut()));

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_meta_borrar(move |desde| borrar_meta(&v.unwrap(), &mut a.borrow_mut(), &desde));

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_splits_abrir(move || abrir_splits(&v.unwrap(), &mut a.borrow_mut()));

    let s = ventana.global::<SplitsInv>();

    let v = ventana.as_weak();
    let a = app.clone();
    s.on_registrar(move |i| registrar(&v.unwrap(), &mut a.borrow_mut(), i));

    let v = ventana.as_weak();
    let a = app.clone();
    s.on_descartar(move |i| descartar(&v.unwrap(), &mut a.borrow_mut(), i));

    let v = ventana.as_weak();
    let a = app.clone();
    s.on_agregar(move || agregar_split(&v.unwrap(), &mut a.borrow_mut()));

    let v = ventana.as_weak();
    let a = app.clone();
    s.on_borrar(move |id| borrar_split(&v.unwrap(), &mut a.borrow_mut(), &id));

    let v = ventana.as_weak();
    s.on_cerrar(move || {
        let ventana = v.unwrap();
        let s = ventana.global::<SplitsInv>();
        s.set_cal_abierto(false);
        s.set_abierto(false);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    s.on_mover_fecha(move |n| {
        let ventana = v.unwrap();
        let s = ventana.global::<SplitsInv>();
        let mut app = a.borrow_mut();
        let hoy = app.hoy;
        let nueva = calendario::mover(&s.get_fecha(), n, hoy);
        s.set_fecha(fechas::fecha_ar(nueva).into());
        if s.get_cal_abierto() {
            app.inv.splits.cal = Some(Mes::de(nueva));
            pintar_cal_splits(&s, Mes::de(nueva), hoy);
        }
    });

    let v = ventana.as_weak();
    let a = app.clone();
    s.on_cal_abrir(move || {
        let ventana = v.unwrap();
        let s = ventana.global::<SplitsInv>();
        let mut app = a.borrow_mut();
        if s.get_cal_abierto() {
            return s.set_cal_abierto(false);
        }
        let hoy = app.hoy;
        let mes = Mes::de(fechas::leer(&s.get_fecha(), hoy).unwrap_or(hoy));
        app.inv.splits.cal = Some(mes);
        pintar_cal_splits(&s, mes, hoy);
        s.set_cal_abierto(true);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    s.on_cal_mover(move |n| {
        let ventana = v.unwrap();
        let s = ventana.global::<SplitsInv>();
        let mut app = a.borrow_mut();
        let hoy = app.hoy;
        let mes = app.inv.splits.cal.unwrap_or(Mes::de(hoy));
        let mes = if n > 0 {
            mes.siguiente()
        } else {
            mes.anterior()
        };
        app.inv.splits.cal = Some(mes);
        pintar_cal_splits(&s, mes, hoy);
    });

    let v = ventana.as_weak();
    s.on_cal_elegir(move |iso| {
        let ventana = v.unwrap();
        let s = ventana.global::<SplitsInv>();
        let hoy = app.borrow().hoy;
        if let Some(d) = fechas::leer(&iso, hoy) {
            s.set_fecha(fechas::fecha_ar(d).into());
        }
        s.set_cal_abierto(false);
    });
}
