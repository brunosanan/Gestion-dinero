//! El formulario emergente de cargar y editar ingresos y egresos (decisiones F3-1, F3b-1, F3b-4 y
//! F3b-5). La parte visual está en ui/gastos/formulario.slint; los datos van por el global `Form`.
//!
//! Cargar: cada ✓ (o Enter) valida lo escrito y lo suma a "Para cargar"; "Cargar" guarda todo junto
//! (un solo Ctrl+Z lo deshace). Editar: "Guardar" cambia el movimiento.

use std::cell::RefCell;
use std::rc::Rc;

use gestion_core::dinero::{self, MASCARA, Pesos};
use gestion_core::fechas::{self, NaiveDate};
use gestion_core::gastos::{
    Borrador, CATEGORIAS, Cambio, Descripcion, Fila, Kind, Mes, Valido, pide_categoria, validar,
    vista_previa,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::cambios_ui::SOLO_INVERSIONES;
use crate::estado::{self, App, Pregunta};
use crate::gastos_ui;
use crate::{DiaCal, Form, MovUi, VentanaPrincipal};

/// Cuántas sugerencias de descripción se muestran.
const SUGERENCIAS: usize = 8;

const MESES_LARGOS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// Lo que el formulario necesita recordar mientras está abierto.
pub struct FormEstado {
    kind: Kind,
    /// El movimiento como estaba, si se está editando.
    editando: Option<Fila>,
    /// "Para cargar": lo que ya pasó la validación y espera a "Cargar".
    cargados: Vec<Fila>,
    /// Si el usuario eligió el tipo o la categoría, no se los cambia una descripción conocida.
    tipo_tocado: bool,
    cat_tocada: bool,
    sugerencias: Vec<Descripcion>,
    /// El mes que muestra el calendario.
    cal: Mes,
}

fn modelo<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn textos(v: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    modelo(v.into_iter().map(SharedString::from).collect())
}

fn nombre(kind: Kind) -> &'static str {
    match kind {
        Kind::Ingreso => "ingreso",
        Kind::Egreso => "egreso",
    }
}

/// Abre el formulario vacío para cargar (Ctrl+I, Ctrl+E o el botón "+ Nuevo").
pub fn abrir_nuevo(ventana: &VentanaPrincipal, app: &mut App, kind: Kind) {
    if app.form.is_some() || app.base.is_none() {
        return;
    }
    let f = ventana.global::<Form>();
    preparar(&f, kind);
    f.set_titulo(format!("Nuevo {}", nombre(kind)).into());
    f.set_editar(false);
    f.set_tipo(0);
    f.set_cat(0);
    f.set_fecha(fechas::fecha_ar(app.hoy).into());
    f.set_descr("".into());
    f.set_monto("".into());
    f.set_vista("".into());
    f.set_boton_final("Cargar".into());
    actualizar_tipo(&f, kind);
    app.form = Some(FormEstado {
        kind,
        editando: None,
        cargados: Vec::new(),
        tipo_tocado: false,
        cat_tocada: false,
        sugerencias: Vec::new(),
        cal: Mes::de(app.hoy),
    });
    f.set_abierto(true);
}

/// Abre el formulario con un movimiento para editarlo (lápiz, doble clic o Enter en la lista).
pub fn abrir_editar(ventana: &VentanaPrincipal, app: &mut App, id: &str) {
    if app.form.is_some() {
        return;
    }
    let de_inversiones = app
        .movs
        .as_ref()
        .and_then(|m| {
            m.todos(Kind::Ingreso)
                .iter()
                .chain(m.todos(Kind::Egreso))
                .find(|m| m.id == id)
        })
        .is_some_and(|m| m.origen.is_some());
    if de_inversiones {
        return estado::avisar(ventana, app, SOLO_INVERSIONES);
    }
    let Some(base) = app.base.as_ref() else {
        return;
    };
    let fila = match Fila::leer(base, id) {
        Ok(Some(fila)) => fila,
        Ok(None) => return,
        Err(e) => return estado::avisar(ventana, app, &format!("No se pudo leer: {e}")),
    };
    let f = ventana.global::<Form>();
    let kind = fila.kind;
    preparar(&f, kind);
    f.set_titulo(format!("Editar {}", nombre(kind)).into());
    f.set_editar(true);
    f.set_tipo(posicion(kind.tipos().iter().map(|t| t.k), fila.tipo));
    f.set_cat(
        fila.cat
            .as_deref()
            .map_or(0, |c| posicion(CATEGORIAS.iter().map(|c| c.k), c) + 1),
    );
    f.set_fecha(fechas::fecha_ar(fila.fecha).into());
    f.set_descr(fila.descr.as_str().into());
    // La cuenta tal como se escribió, si la hay; si no, el monto como se escribe a mano.
    let monto = fila
        .calc
        .clone()
        .unwrap_or_else(|| dinero::numero(fila.monto.en_pesos(), 2));
    f.set_monto(monto.as_str().into());
    mostrar_vista(&f, &monto);
    f.set_boton_final("Guardar".into());
    actualizar_tipo(&f, kind);
    app.form = Some(FormEstado {
        kind,
        cal: Mes::de(fila.fecha),
        editando: Some(fila),
        cargados: Vec::new(),
        // Al editar, lo que ya tiene no se cambia solo.
        tipo_tocado: true,
        cat_tocada: true,
        sugerencias: Vec::new(),
    });
    f.set_abierto(true);
}

/// Lo que es igual al cargar y al editar.
fn preparar(f: &Form, kind: Kind) {
    f.set_tipos(textos(kind.tipos().iter().map(|t| t.label.to_string())));
    f.set_cats(textos(
        std::iter::once("Elegí…".to_string()).chain(CATEGORIAS.iter().map(|c| c.label.to_string())),
    ));
    f.set_vista("".into());
    f.set_vista_error(false);
    f.set_error("".into());
    f.set_sugerencias(textos([]));
    f.set_sugerencia(-1);
    f.set_cargados(modelo(vec![]));
    f.set_cargados_total("".into());
    f.set_cal_abierto(false);
}

fn posicion<'a>(mut opciones: impl Iterator<Item = &'a str>, k: &str) -> i32 {
    opciones.position(|o| o == k).map_or(0, |i| i as i32)
}

/// La ayuda del tipo elegido, y si se pide la categoría.
fn actualizar_tipo(f: &Form, kind: Kind) {
    let tipo = &kind.tipos()[usize::try_from(f.get_tipo()).unwrap_or(0)];
    f.set_ayuda(tipo.ayuda.into());
    f.set_pide_cat(pide_categoria(kind, tipo.k));
}

fn mostrar_vista(f: &Form, monto: &str) {
    match vista_previa(monto) {
        Ok(v) => {
            f.set_vista(v.into());
            f.set_vista_error(false);
        }
        Err(e) => {
            f.set_vista(e.into());
            f.set_vista_error(true);
        }
    }
}

/// Valida lo que está escrito en el formulario.
fn leer(f: &Form, kind: Kind, hoy: NaiveDate) -> Result<Valido, String> {
    let tipo = kind
        .tipos()
        .get(usize::try_from(f.get_tipo()).unwrap_or(0))
        .map_or("", |t| t.k);
    let descr = f.get_descr();
    let monto = f.get_monto();
    let cat = usize::try_from(f.get_cat() - 1)
        .ok()
        .and_then(|i| CATEGORIAS.get(i))
        .map(|c| c.k);
    validar(
        kind,
        &Borrador {
            tipo,
            fecha: fechas::leer(&f.get_fecha(), hoy),
            descr: &descr,
            monto: &monto,
            cat,
        },
    )
}

/// Propone el tipo y la categoría con que se usó una descripción (si no los eligió el usuario).
fn proponer(f: &Form, form: &FormEstado, d: &Descripcion) {
    if !form.tipo_tocado {
        f.set_tipo(posicion(form.kind.tipos().iter().map(|t| t.k), d.tipo));
        actualizar_tipo(f, form.kind);
    }
    let tipo_actual = form
        .kind
        .tipos()
        .get(usize::try_from(f.get_tipo()).unwrap_or(0))
        .map_or("", |t| t.k);
    if !form.cat_tocada && !d.cat.is_empty() && tipo_actual == d.tipo {
        f.set_cat(posicion(CATEGORIAS.iter().map(|c| c.k), &d.cat) + 1);
    }
}

fn cerrar_sugerencias(f: &Form, form: &mut FormEstado) {
    form.sugerencias.clear();
    f.set_sugerencias(textos([]));
    f.set_sugerencia(-1);
}

/// "Para cargar" y su total.
fn pintar_cargados(f: &Form, form: &FormEstado, ocultar: bool) {
    let filas: Vec<MovUi> = form
        .cargados
        .iter()
        .map(|c| gastos_ui::fila(&c.movimiento(), String::new(), ocultar))
        .collect();
    let total: Pesos = form.cargados.iter().map(|c| c.monto).sum();
    f.set_cargados(modelo(filas));
    f.set_cargados_total(
        if ocultar {
            MASCARA.to_string()
        } else {
            total.fmt_monto()
        }
        .into(),
    );
}

/// ✓ o Enter: valida y pasa a "Para cargar" (al editar, guarda). Devuelve false si hubo un error.
fn agregar(f: &Form, form: &mut FormEstado, hoy: NaiveDate, ocultar: bool) -> bool {
    match leer(f, form.kind, hoy) {
        Err(e) => {
            f.set_error(e.into());
            false
        }
        Ok(v) => {
            form.cargados.push(Fila::nueva(form.kind, v));
            // Se quedan el tipo y la fecha, para cargar varios seguidos (como la web).
            f.set_descr("".into());
            f.set_monto("".into());
            f.set_cat(0);
            f.set_vista("".into());
            f.set_error("".into());
            form.tipo_tocado = false;
            form.cat_tocada = false;
            cerrar_sugerencias(f, form);
            pintar_cargados(f, form, ocultar);
            // El que sigue empieza por la descripción.
            f.set_campo(3);
            true
        }
    }
}

/// "Cargar" o "Guardar": escribe en la base y cierra.
fn terminar(ventana: &VentanaPrincipal, app: &mut App) {
    let (hoy, ocultar) = (app.hoy, app.ocultar);
    let Some(form) = app.form.as_mut() else {
        return;
    };
    let f = ventana.global::<Form>();
    let cambio = if let Some(antes) = form.editando.clone() {
        match leer(&f, form.kind, hoy) {
            Err(e) => return f.set_error(e.into()),
            Ok(v) => {
                let despues = antes.con(v);
                if despues == antes {
                    return cerrar(ventana, app);
                }
                Cambio::Edicion { antes, despues }
            }
        }
    } else {
        // Lo que quedó escrito sin tocar ✓ también se carga.
        let escrito = !f.get_descr().trim().is_empty() || !f.get_monto().trim().is_empty();
        if escrito && !agregar(&f, form, hoy, ocultar) {
            return;
        }
        if form.cargados.is_empty() {
            return cerrar(ventana, app);
        }
        Cambio::Alta(form.cargados.clone())
    };
    let Some(base) = app.base.as_mut() else {
        return;
    };
    match app.historial.hacer(base, cambio) {
        Ok(hecho) => {
            let texto = match hecho {
                Cambio::Alta(filas) if filas.len() == 1 => {
                    format!("Se cargó «{}» · Ctrl+Z para deshacer", filas[0].descr)
                }
                Cambio::Alta(filas) => format!(
                    "Se cargaron {} {}s · Ctrl+Z para deshacer",
                    filas.len(),
                    nombre(hecho.kind())
                ),
                _ => "Se guardó el cambio · Ctrl+Z para deshacer".to_string(),
            };
            cerrar(ventana, app);
            estado::refrescar(ventana, app);
            estado::avisar(ventana, app, &texto);
        }
        Err(e) => f.set_error(format!("No se pudo guardar: {e}").into()),
    }
}

/// Cierra el formulario sin guardar.
pub fn cerrar(ventana: &VentanaPrincipal, app: &mut App) {
    app.form = None;
    let f = ventana.global::<Form>();
    f.set_cal_abierto(false);
    f.set_abierto(false);
}

fn cancelar(ventana: &VentanaPrincipal, app: &mut App) {
    let Some(form) = app.form.as_ref() else {
        return;
    };
    let n = form.cargados.len();
    if n == 0 {
        return cerrar(ventana, app);
    }
    let que = if n == 1 {
        format!(
            "Hay 1 {} en \"Para cargar\" que todavía no se guardó. Si cerrás, se pierde.",
            nombre(form.kind)
        )
    } else {
        format!(
            "Hay {n} {}s en \"Para cargar\" que todavía no se guardaron. Si cerrás, se pierden.",
            nombre(form.kind)
        )
    };
    estado::preguntar(
        ventana,
        app,
        Pregunta::Descartar,
        "¿Descartar lo que no cargaste?",
        &que,
        "Descartar",
    );
}

/// El calendario del mes `form.cal`, con la fecha del campo marcada.
fn pintar_calendario(f: &Form, form: &FormEstado, hoy: NaiveDate) {
    let elegida = fechas::leer(&f.get_fecha(), hoy);
    let mes = form.cal;
    f.set_cal_titulo(format!("{} {}", MESES_LARGOS[mes.mes as usize - 1], mes.anio).into());
    let dias: Vec<DiaCal> = mes
        .calendario()
        .iter()
        .map(|&d| DiaCal {
            n: fechas::dia(d) as i32,
            iso: d.format("%Y-%m-%d").to_string().into(),
            fuera: Mes::de(d) != mes,
            hoy: d == hoy,
            elegido: Some(d) == elegida,
        })
        .collect();
    f.set_cal_dias(modelo(dias));
}

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let f = ventana.global::<Form>();

    // Ayuda para los callbacks: corre `accion` con el formulario abierto.
    let con = |accion: fn(&VentanaPrincipal, &Form, &mut App)| {
        let v = ventana.as_weak();
        let a = app.clone();
        move || {
            let ventana = v.unwrap();
            let f = ventana.global::<Form>();
            let mut app = a.borrow_mut();
            if app.form.is_some() {
                accion(&ventana, &f, &mut app);
            }
        }
    };

    f.on_tipo_cambiado(con(|_, f, app| {
        let form = app.form.as_mut().expect("abierto");
        form.tipo_tocado = true;
        actualizar_tipo(f, form.kind);
        cerrar_sugerencias(f, form);
    }));

    f.on_cat_cambiada(con(|_, _, app| {
        app.form.as_mut().expect("abierto").cat_tocada = true;
    }));

    f.on_descr_editada(con(|_, f, app| {
        let hoy = app.hoy;
        let (Some(form), Some(movs)) = (app.form.as_mut(), app.movs.as_ref()) else {
            return;
        };
        let texto = f.get_descr();
        form.sugerencias = movs.sugerencias(form.kind, &texto, hoy, SUGERENCIAS);
        f.set_sugerencias(textos(form.sugerencias.iter().map(|d| d.descr.clone())));
        f.set_sugerencia(-1);
        if let Some(d) = movs.descripcion_igual(form.kind, &texto, hoy) {
            proponer(f, form, &d);
        }
    }));

    f.on_monto_editado(con(|_, f, app| {
        mostrar_vista(f, &f.get_monto());
        cerrar_sugerencias(f, app.form.as_mut().expect("abierto"));
    }));

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_elegir_sugerencia(move |i| {
        let ventana = v.unwrap();
        let f = ventana.global::<Form>();
        let mut app = a.borrow_mut();
        let Some(form) = app.form.as_mut() else {
            return;
        };
        let Some(d) = usize::try_from(i)
            .ok()
            .and_then(|i| form.sugerencias.get(i))
            .cloned()
        else {
            return;
        };
        f.set_descr(d.descr.as_str().into());
        cerrar_sugerencias(&f, form);
        proponer(&f, form, &d);
    });

    f.on_agregar(con(|ventana, f, app| {
        let (hoy, ocultar) = (app.hoy, app.ocultar);
        if app.form.as_ref().is_some_and(|f| f.editando.is_some()) {
            return terminar(ventana, app);
        }
        agregar(f, app.form.as_mut().expect("abierto"), hoy, ocultar);
    }));

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_quitar(move |i| {
        let ventana = v.unwrap();
        let f = ventana.global::<Form>();
        let mut app = a.borrow_mut();
        let ocultar = app.ocultar;
        let Some(form) = app.form.as_mut() else {
            return;
        };
        if let Ok(i) = usize::try_from(i)
            && i < form.cargados.len()
        {
            form.cargados.remove(i);
            pintar_cargados(&f, form, ocultar);
        }
    });

    f.on_terminar(con(|ventana, _, app| terminar(ventana, app)));
    f.on_cancelar(con(|ventana, _, app| cancelar(ventana, app)));

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_mover_fecha(move |n| {
        let ventana = v.unwrap();
        let f = ventana.global::<Form>();
        let mut app = a.borrow_mut();
        let hoy = app.hoy;
        let Some(form) = app.form.as_mut() else {
            return;
        };
        let actual = fechas::leer(&f.get_fecha(), hoy).unwrap_or(hoy);
        let nueva = if n == 0 {
            hoy
        } else {
            fechas::dias(actual, i64::from(n))
        };
        f.set_fecha(fechas::fecha_ar(nueva).into());
        if f.get_cal_abierto() {
            form.cal = Mes::de(nueva);
            pintar_calendario(&f, form, hoy);
        }
    });

    f.on_cal_abrir(con(|_, f, app| {
        let hoy = app.hoy;
        let form = app.form.as_mut().expect("abierto");
        if f.get_cal_abierto() {
            return f.set_cal_abierto(false);
        }
        form.cal = Mes::de(fechas::leer(&f.get_fecha(), hoy).unwrap_or(hoy));
        pintar_calendario(f, form, hoy);
        f.set_cal_abierto(true);
    }));

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_cal_mover(move |n| {
        let ventana = v.unwrap();
        let f = ventana.global::<Form>();
        let mut app = a.borrow_mut();
        let hoy = app.hoy;
        let Some(form) = app.form.as_mut() else {
            return;
        };
        form.cal = if n > 0 {
            form.cal.siguiente()
        } else {
            form.cal.anterior()
        };
        pintar_calendario(&f, form, hoy);
    });

    let v = ventana.as_weak();
    f.on_cal_elegir(move |iso| {
        let ventana = v.unwrap();
        let f = ventana.global::<Form>();
        let hoy = app.borrow().hoy;
        if let Some(d) = fechas::leer(&iso, hoy) {
            f.set_fecha(fechas::fecha_ar(d).into());
        }
        f.set_cal_abierto(false);
    });
}
