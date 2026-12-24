//! Borrar, deshacer y rehacer (decisiones F3-2, F3b-3 y F3b-6).

use std::cell::RefCell;
use std::rc::Rc;

use gestion_core::gastos::{Cambio, Fila, Kind};
use slint::ComponentHandle;

use crate::estado::{self, App};
use crate::{Modulo, VentanaPrincipal, form_ui, importar_ui, inversiones};

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_borrar(move |id| borrar(&v.unwrap(), &mut a.borrow_mut(), &id));

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_deshacer(move || deshacer(&v.unwrap(), &mut a.borrow_mut(), true));

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_rehacer(move || deshacer(&v.unwrap(), &mut a.borrow_mut(), false));

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_nuevo(move |kind| {
        let kind = if kind == 0 {
            Kind::Ingreso
        } else {
            Kind::Egreso
        };
        form_ui::abrir_nuevo(&v.unwrap(), &mut a.borrow_mut(), kind);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_editar(move |id| form_ui::abrir_editar(&v.unwrap(), &mut a.borrow_mut(), &id));

    let v = ventana.as_weak();
    ventana.on_solo_inversiones(move || {
        estado::avisar(&v.unwrap(), &app.borrow(), SOLO_INVERSIONES);
    });
}

pub const SOLO_INVERSIONES: &str =
    "Lo que viene de Inversiones se cambia o se borra allá (con la flecha de la fila).";

fn borrar(ventana: &VentanaPrincipal, app: &mut App, id: &str) {
    let Some(base) = app.base.as_mut() else {
        return;
    };
    let hecho = Fila::leer(base, id).and_then(|fila| match fila {
        Some(fila) => app.historial.hacer(base, Cambio::Baja(fila)).map(|_| ()),
        // Ya no está (por ejemplo, lo borró un deshacer): no hay nada que borrar.
        None => Ok(()),
    });
    match hecho {
        Ok(()) => {
            estado::refrescar(ventana, app);
            estado::avisar(ventana, app, "Borrado · Ctrl+Z para deshacer");
        }
        Err(e) => importar_ui::aviso(ventana, "No se pudo borrar", &e.to_string(), vec![]),
    }
}

/// Deshace (o rehace) el último cambio, muestra qué fue y va a esa lista. Cada sección tiene su
/// historial (decisión F4c-2): en Inversiones deshace solo lo de Inversiones.
fn deshacer(ventana: &VentanaPrincipal, app: &mut App, atras: bool) {
    if app.form.is_some() || app.inv.form.is_some() {
        return;
    }
    if ventana.get_modulo() == Modulo::Inversiones {
        return inversiones::editar::deshacer(ventana, app, atras);
    }
    let Some(base) = app.base.as_mut() else {
        return;
    };
    let resultado = if atras {
        app.historial.deshacer(base)
    } else {
        app.historial.rehacer(base)
    };
    let hecho = resultado.map(|c| c.map(|c| (c.kind(), c.describir())));
    match hecho {
        Ok(Some((kind, que))) => {
            estado::refrescar(ventana, app);
            ir_a_lista(ventana, kind);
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
                "No hay nada para deshacer."
            } else {
                "No hay nada para rehacer."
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

/// Gastos → Ingresos o Egresos.
fn ir_a_lista(ventana: &VentanaPrincipal, kind: Kind) {
    ventana.set_modulo(Modulo::Gastos);
    ventana.set_pestania(match kind {
        Kind::Ingreso => 1,
        Kind::Egreso => 2,
    });
}
