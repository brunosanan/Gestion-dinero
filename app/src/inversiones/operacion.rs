//! La ventana de cargar y editar operaciones de Inversiones (decisiones F4-4, F4-5, F4c-3, F4c-4 y
//! F4c-5). La parte visual está en ui/inversiones/operacion.slint; los datos van por el global
//! `FormOp`.
//!
//! Al cambiar el ticker o la fecha, el precio y los dólares se completan con lo que ya está en la
//! caché y, si falta algo o está vencido, se pide a internet en un hilo (un rato después de dejar de
//! escribir). Lo que el usuario escribe en esos campos no se pisa, y la línea de abajo muestra lo
//! que dice la API para compararlo, por ejemplo, con la app del broker.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gestion_core::dinero::{leer_numero, numero, porcentaje};
use gestion_core::fechas::{self, NaiveDate};
use gestion_core::gastos::Mes;
use gestion_core::inversiones::cambios::{self, CambioInv, FilaOp, Op, nuevo_id};
use gestion_core::inversiones::formulario::{
    BorradorCedear, BorradorCripto, EnFecha, btc_en, ccl_en, cripto_en, leer_btc, precio_en,
    ticker, ticker_valido, validar_cedear, validar_cripto,
};
use gestion_core::inversiones::red::{self, Pedido, Red};
use slint::{ComponentHandle, Timer, TimerMode};

use super::formato::{Montos, ars, usd};
use super::{ahora_ms, modelo};
use crate::estado::{self, App, Pregunta};
use crate::{FormOp, Modulo, OpCargadaUi, VentanaPrincipal, calendario};

/// Cuántos tickers se sugieren.
const SUGERENCIAS: usize = 8;

/// Cuánto se espera después de la última tecla para pedir precios a internet.
const ESPERA: Duration = Duration::from_millis(600);

/// Lo que la ventana necesita recordar mientras está abierta.
pub struct Estado {
    /// La operación como estaba, si se está editando.
    editando: Option<FilaOp>,
    /// "Para cargar": lo que ya pasó la validación y espera a "Cargar".
    cargados: Vec<FilaOp>,
    /// Campos escritos por el usuario: lo que trae la API no los pisa.
    precio_tocado: bool,
    dolar_tocado: bool,
    ccl_tocado: bool,
    sugerencias: Vec<String>,
    cal: Mes,
    /// Lo que ya se pidió a internet con la ventana abierta (no se repite aunque falle).
    pedidos: Vec<Pedido>,
    /// Hay un pedido en camino.
    buscando: bool,
    /// Precio de BTC en dólares ese día, para compararlo con lo que se pagó.
    mercado_btc: Option<f64>,
}

impl Estado {
    fn nuevo(cal: Mes) -> Estado {
        Estado {
            editando: None,
            cargados: Vec::new(),
            precio_tocado: false,
            dolar_tocado: false,
            ccl_tocado: false,
            sugerencias: Vec::new(),
            cal,
            pedidos: Vec::new(),
            buscando: false,
            mercado_btc: None,
        }
    }
}

fn es_btc(f: &FormOp) -> bool {
    f.get_clase() == 1
}

/// Abre la ventana vacía (Ctrl+N o "+ Nueva operación"). Desde la pestaña Bitcoin abre en Bitcoin.
pub fn abrir_nueva(ventana: &VentanaPrincipal, app: &mut App) {
    if app.inv.form.is_some() || app.form.is_some() || app.base.is_none() {
        return;
    }
    let btc = ventana.get_modulo() == Modulo::Inversiones && ventana.get_inv_pestania() == 2;
    let f = ventana.global::<FormOp>();
    f.set_titulo("Nueva operación".into());
    f.set_editar(false);
    f.set_clase(i32::from(btc));
    f.set_tipo(0);
    f.set_fecha(fechas::fecha_ar(app.hoy).into());
    for campo in [
        FormOp::set_ticker,
        FormOp::set_qty,
        FormOp::set_precio,
        FormOp::set_dolar,
        FormOp::set_ccl,
    ] {
        campo(&f, "".into());
    }
    preparar(&f);
    f.set_boton_final("Cargar".into());
    f.set_campo(if btc { 3 } else { 2 });
    app.inv.form = Some(Estado::nuevo(Mes::de(app.hoy)));
    f.set_abierto(true);
    completar(ventana, app);
    buscar(ventana, app);
}

/// Abre la ventana con una operación para editarla (el lápiz de la fila).
pub fn abrir_editar(ventana: &VentanaPrincipal, app: &mut App, id: &str) {
    if app.inv.form.is_some() || app.form.is_some() {
        return;
    }
    let Some(base) = app.base.as_ref() else {
        return;
    };
    let fila = match FilaOp::leer(base, id) {
        Ok(Some(fila)) => fila,
        Ok(None) => return,
        Err(e) => return estado::avisar(ventana, app, &format!("No se pudo leer: {e}")),
    };
    let f = ventana.global::<FormOp>();
    f.set_titulo("Editar operación".into());
    f.set_editar(true);
    f.set_tipo(i32::from(!fila.op.compra()));
    f.set_fecha(fechas::fecha_ar(fila.op.fecha()).into());
    match &fila.op {
        Op::Cedear(o) => {
            f.set_clase(0);
            f.set_ticker(o.ticker.as_str().into());
            f.set_qty(numero(o.qty, 0).into());
            f.set_precio(numero(o.precio_ars, 2).into());
            f.set_dolar(numero(o.ccl, 2).into());
            f.set_ccl("".into());
        }
        Op::Cripto(o) => {
            f.set_clase(1);
            f.set_ticker("".into());
            f.set_qty(numero(o.qty, 8).into());
            f.set_precio(numero(o.ars, 2).into());
            f.set_dolar(numero(o.cripto, 2).into());
            f.set_ccl(o.ccl.map_or_else(String::new, |c| numero(c, 2)).into());
        }
    }
    preparar(&f);
    f.set_boton_final("Guardar".into());
    f.set_campo(3);
    let mut est = Estado::nuevo(Mes::de(fila.op.fecha()));
    // Lo que ya tiene no se cambia solo.
    est.precio_tocado = true;
    est.dolar_tocado = true;
    est.ccl_tocado = true;
    est.editando = Some(fila);
    app.inv.form = Some(est);
    f.set_abierto(true);
    completar(ventana, app);
    buscar(ventana, app);
}

/// Lo que es igual al cargar y al editar.
fn preparar(f: &FormOp) {
    f.set_vista("".into());
    f.set_pista("".into());
    f.set_error("".into());
    f.set_sugerencias(modelo(vec![]));
    f.set_sugerencia(-1);
    f.set_cargados(modelo(vec![]));
    f.set_cargados_total("".into());
    f.set_cal_abierto(false);
}

/// Cierra la ventana sin guardar.
pub fn cerrar(ventana: &VentanaPrincipal, app: &mut App) {
    app.inv.form = None;
    let f = ventana.global::<FormOp>();
    f.set_cal_abierto(false);
    f.set_abierto(false);
}

/* ---------- Completar según la fecha ---------- */

/// Lo que falta pedir a internet para el ticker y la fecha escritos (sin lo ya pedido).
fn faltan(f: &FormOp, app: &App) -> Vec<Pedido> {
    let Some(est) = app.inv.form.as_ref() else {
        return Vec::new();
    };
    let Some(d) = fechas::leer(&f.get_fecha(), app.hoy) else {
        return Vec::new();
    };
    let cache = &app.inv.mercado.cache;
    let ahora = ahora_ms();
    let pedidos = if es_btc(f) {
        red::para_cripto(cache, app.inv.cartera.btc_desde(), d, app.hoy, ahora)
    } else {
        let t = ticker(&f.get_ticker());
        if !ticker_valido(&t) {
            return Vec::new();
        }
        red::para_cedear(cache, &t, d, app.hoy, ahora)
    };
    pedidos
        .into_iter()
        .filter(|p| !est.pedidos.contains(p))
        .collect()
}

/// Pide a internet lo que falte, en un hilo. Cuando llega, `llegaron` completa de nuevo.
pub fn buscar(ventana: &VentanaPrincipal, app: &mut App) {
    let f = ventana.global::<FormOp>();
    if app.inv.form.as_ref().is_none_or(|e| e.buscando) {
        return;
    }
    let pedidos = faltan(&f, app);
    if pedidos.is_empty() {
        return;
    }
    let est = app.inv.form.as_mut().expect("abierta");
    est.pedidos.extend(pedidos.iter().cloned());
    est.buscando = true;
    let buzon = app.inv.buzon_form.clone();
    let v = ventana.as_weak();
    let ahora = ahora_ms();
    std::thread::spawn(move || {
        let resultado = red::pedir_todos(&pedidos, &Red::nueva(), ahora);
        if let Ok(mut b) = buzon.lock() {
            *b = Some(resultado);
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ventana) = v.upgrade() {
                ventana.global::<FormOp>().invoke_precios_llegaron();
            }
        });
    });
    completar(ventana, app);
}

/// Llegó lo pedido: se guarda en la caché (como los demás precios) y se completa de nuevo.
fn llegaron(ventana: &VentanaPrincipal, app: &mut App) {
    let Some((datos, _)) = app.inv.buzon_form.lock().ok().and_then(|mut b| b.take()) else {
        return;
    };
    super::guardar_datos(&mut app.inv, &datos);
    if let Some(est) = app.inv.form.as_mut() {
        est.buscando = false;
    }
    super::pintar(ventana, app);
    completar(ventana, app);
    // Mientras llegaba, quizás cambió el ticker o la fecha.
    buscar(ventana, app);
}

/// "Precio: cierre del 20/12/2026 (data912)", o lo escrito a mano y lo que dice la API.
fn texto_valor(
    nombre: &str,
    api: &Result<EnFecha, String>,
    tocado: bool,
    escrito: &str,
    que: &str,
    formato: impl Fn(f64) -> String,
) -> String {
    match api {
        Ok(e) if tocado && leer_numero(escrito).is_some_and(|v| (v - e.v).abs() > 0.005) => {
            format!(
                "{nombre}: ingresado manualmente (la API dice {})",
                formato(e.v)
            )
        }
        Ok(e) => format!("{nombre}: {}", e.fuente),
        Err(_) if tocado => format!("{nombre}: ingresado manualmente"),
        Err(e) => format!("No se pudo traer {que} ({e}). Cargarlo manualmente."),
    }
}

fn valor(r: &Result<EnFecha, String>) -> slint::SharedString {
    r.as_ref()
        .map_or_else(|_| String::new(), |e| numero(e.v, 2))
        .into()
}

/// Completa el precio y los dólares de esa fecha con lo que hay (sin pisar lo escrito), y arma la
/// línea de las fuentes y la vista previa.
fn completar(ventana: &VentanaPrincipal, app: &mut App) {
    let f = ventana.global::<FormOp>();
    let hoy = app.hoy;
    let buscando = !faltan(&f, app).is_empty() || app.inv.form.as_ref().is_some_and(|e| e.buscando);
    let (c, m) = (&app.inv.cartera, &app.inv.mercado);
    let Some(est) = app.inv.form.as_mut() else {
        return;
    };
    let fecha = fechas::leer(&f.get_fecha(), hoy);
    let mut partes: Vec<String> = Vec::new();
    if !es_btc(&f) {
        let t = ticker(&f.get_ticker());
        let valido = ticker_valido(&t);
        if valido
            && let Some(vivo) = m.cache.live.as_ref()
            && !vivo.map.is_empty()
            && !vivo.map.contains_key(&t)
        {
            partes.push(format!(
                "{t} no figura en los precios en vivo de data912: revisar el ticker."
            ));
        }
        if let (true, Some(d)) = (valido, fecha) {
            let p = precio_en(c, m, &t, d, hoy);
            let cc = ccl_en(m, d, hoy);
            if !est.precio_tocado {
                f.set_precio(valor(&p));
            }
            if !est.dolar_tocado {
                f.set_dolar(valor(&cc));
            }
            if buscando {
                partes.push("Buscando precio y CCL…".into());
            } else {
                partes.push(texto_valor(
                    "Precio",
                    &p,
                    est.precio_tocado,
                    &f.get_precio(),
                    "el precio",
                    |v| ars(v, 2),
                ));
                partes.push(texto_valor(
                    "CCL",
                    &cc,
                    est.dolar_tocado,
                    &f.get_dolar(),
                    "el CCL",
                    |v| numero(v, 2),
                ));
            }
        }
    } else if let Some(d) = fecha {
        let b = btc_en(m, d, hoy);
        let cr = cripto_en(m, d, hoy);
        let cc = ccl_en(m, d, hoy);
        est.mercado_btc = b.as_ref().ok().map(|e| e.v);
        if !est.dolar_tocado {
            f.set_dolar(valor(&cr));
        }
        if !est.ccl_tocado {
            f.set_ccl(valor(&cc));
        }
        if buscando {
            partes.push("Buscando precio de BTC, dólar cripto y CCL…".into());
        } else {
            partes.push(match &cr {
                Err(_) if !est.dolar_tocado => {
                    "No se pudo traer el dólar cripto. Cargarlo manualmente.".into()
                }
                _ => texto_valor(
                    "Dólar cripto",
                    &cr,
                    est.dolar_tocado,
                    &f.get_dolar(),
                    "el dólar cripto",
                    |v| numero(v, 2),
                ),
            });
            partes.push(match &cc {
                Err(_) if !est.ccl_tocado => "No se pudo traer el CCL (es opcional).".into(),
                _ => texto_valor("CCL", &cc, est.ccl_tocado, &f.get_ccl(), "el CCL", |v| {
                    numero(v, 2)
                }),
            });
            if let Ok(e) = &b {
                partes.push(format!("Mercado: {}", e.fuente));
            }
        }
    }
    f.set_pista(partes.join(" · ").into());
    vista(&f, est);
}

/// Cuánto da en dólares lo escrito (`updatePreview()`).
fn vista(f: &FormOp, est: &Estado) {
    let num = |s: slint::SharedString| leer_numero(&s).filter(|v| *v > 0.0);
    let texto = if !es_btc(f) {
        match (num(f.get_precio()), num(f.get_dolar())) {
            (Some(p), Some(c)) => {
                let mut s = format!("{} por CEDEAR", usd(p / c, 2));
                if let Some(q) = num(f.get_qty()) {
                    s += &format!(" · total {}", usd(q * p / c, 2));
                }
                s
            }
            _ => String::new(),
        }
    } else {
        let q = leer_btc(&f.get_qty()).filter(|v| *v > 0.0);
        let (a, cr, mercado) = (num(f.get_precio()), num(f.get_dolar()), est.mercado_btc);
        let mut out = Vec::new();
        if let (Some(q), Some(a)) = (q, a) {
            let unidad = a / q;
            out.push(format!("{} por BTC", ars(unidad, 0)));
            if let Some(cr) = cr {
                out.push(format!("{} por BTC en dólar cripto", usd(unidad / cr, 0)));
                out.push(format!("total {}", usd(a / cr, 2)));
                if let Some(mk) = mercado.filter(|v| *v > 0.0) {
                    let sp = unidad / cr / mk - 1.0;
                    let cobra = f.get_tipo() == 0 && sp > 0.0;
                    out.push(format!(
                        "{} vs. precio de mercado{}",
                        porcentaje(sp),
                        if cobra { " (lo que cobra la app)" } else { "" }
                    ));
                }
            }
        } else if let (Some(cr), Some(mk)) = (cr, mercado.filter(|v| *v > 0.0)) {
            out.push(format!(
                "Precio de mercado ese día: {} por BTC",
                ars(mk * cr, 0)
            ));
        }
        out.join(" · ")
    };
    f.set_vista(texto.into());
}

/* ---------- Agregar y guardar ---------- */

/// Valida lo escrito. Al editar conserva el id.
fn leer(f: &FormOp, est: &Estado, hoy: NaiveDate) -> Result<Op, String> {
    let fecha = fechas::leer(&f.get_fecha(), hoy);
    let compra = f.get_tipo() == 0;
    let id = |letra| {
        est.editando
            .as_ref()
            .map_or_else(|| nuevo_id(letra), |e| e.op.id().to_string())
    };
    let (qty, precio, dolar, ccl) = (f.get_qty(), f.get_precio(), f.get_dolar(), f.get_ccl());
    if es_btc(f) {
        let b = BorradorCripto {
            compra,
            fecha,
            qty: &qty,
            ars: &precio,
            cripto: &dolar,
            ccl: &ccl,
        };
        validar_cripto(&b, hoy, id('c')).map(Op::Cripto)
    } else {
        let t = f.get_ticker();
        let b = BorradorCedear {
            compra,
            fecha,
            ticker: &t,
            qty: &qty,
            precio: &precio,
            ccl: &dolar,
        };
        validar_cedear(&b, hoy, id('t')).map(Op::Cedear)
    }
}

/// Los pesos de una operación: lo pagado o cobrado.
fn pesos(op: &Op) -> f64 {
    match op {
        Op::Cedear(o) => o.qty * o.precio_ars,
        Op::Cripto(o) => o.ars,
    }
}

/// "Para cargar" y su total en pesos.
fn pintar_cargados(f: &FormOp, est: &Estado, m: Montos) {
    let filas: Vec<OpCargadaUi> = est
        .cargados
        .iter()
        .map(|c| OpCargadaUi {
            fecha: fechas::fecha_ar(c.op.fecha()).into(),
            tipo: if c.op.compra() { "Compra" } else { "Venta" }.into(),
            venta: !c.op.compra(),
            que: match &c.op {
                Op::Cedear(o) => format!("{} {}", numero(o.qty, 0), o.ticker),
                Op::Cripto(o) => format!("{} BTC", numero(o.qty, 8)),
            }
            .into(),
            monto: m.ars0(pesos(&c.op)).into(),
        })
        .collect();
    let total: f64 = est.cargados.iter().map(|c| pesos(&c.op)).sum();
    f.set_cargados(modelo(filas));
    f.set_cargados_total(m.ars0(total).into());
}

/// ✓ o Enter: valida y pasa a "Para cargar" (al editar, guarda). Devuelve false si hubo un error.
fn agregar(ventana: &VentanaPrincipal, app: &mut App) -> bool {
    let f = ventana.global::<FormOp>();
    let (hoy, m) = (
        app.hoy,
        Montos {
            ocultar: app.ocultar,
        },
    );
    let cartera = &app.inv.cartera;
    let Some(est) = app.inv.form.as_mut() else {
        return false;
    };
    let op = match leer(&f, est, hoy) {
        Ok(op) => op,
        Err(e) => {
            f.set_error(e.into());
            return false;
        }
    };
    // Contra la cartera con lo que ya está en "Para cargar".
    let mut con_cargados = cartera.clone();
    CambioInv::Alta(est.cargados.clone()).aplicar_en(&mut con_cargados);
    let nueva = FilaOp::nueva(op);
    if let Err(e) = cambios::validar(&con_cargados, &CambioInv::Alta(vec![nueva.clone()])) {
        f.set_error(e.into());
        return false;
    }
    est.cargados.push(nueva);
    // Se quedan el tipo y la fecha, para cargar varias seguidas (como la web). En BTC también los
    // dólares del día.
    f.set_qty("".into());
    f.set_precio("".into());
    est.precio_tocado = false;
    if es_btc(&f) {
        f.set_campo(3);
    } else {
        f.set_ticker("".into());
        f.set_dolar("".into());
        est.dolar_tocado = false;
        f.set_campo(2);
    }
    f.set_error("".into());
    est.sugerencias.clear();
    f.set_sugerencias(modelo(vec![]));
    f.set_sugerencia(-1);
    pintar_cargados(&f, est, m);
    completar(ventana, app);
    true
}

/// "Cargar" o "Guardar": escribe en la base y cierra.
fn terminar(ventana: &VentanaPrincipal, app: &mut App) {
    let f = ventana.global::<FormOp>();
    let hoy = app.hoy;
    let Some(est) = app.inv.form.as_ref() else {
        return;
    };
    let cambio = if let Some(antes) = est.editando.clone() {
        match leer(&f, est, hoy) {
            Err(e) => return f.set_error(e.into()),
            Ok(op) => {
                let despues = FilaOp {
                    op,
                    orden: antes.orden,
                };
                if despues == antes {
                    return cerrar(ventana, app);
                }
                CambioInv::Edicion { antes, despues }
            }
        }
    } else {
        // Lo que quedó escrito sin tocar ✓ también se carga. El precio de un CEDEAR y los dólares
        // se completan solos, así que no cuentan.
        let lleno = |s: slint::SharedString| !s.trim().is_empty();
        let escrito = if es_btc(&f) {
            lleno(f.get_qty()) || lleno(f.get_precio())
        } else {
            lleno(f.get_ticker()) || lleno(f.get_qty())
        };
        if escrito && !agregar(ventana, app) {
            return;
        }
        let cargados = app
            .inv
            .form
            .as_ref()
            .map(|e| e.cargados.clone())
            .unwrap_or_default();
        if cargados.is_empty() {
            return cerrar(ventana, app);
        }
        CambioInv::Alta(cargados)
    };
    if let Err(e) = cambios::validar(&app.inv.cartera, &cambio) {
        return f.set_error(e.into());
    }
    let Some(base) = app.base.as_mut() else {
        return;
    };
    match app.inv.historial.hacer(base, cambio) {
        Ok(hecho) => {
            let texto = match hecho {
                CambioInv::Alta(filas) if filas.len() == 1 => format!(
                    "Se cargó la {} · Ctrl+Z para deshacer",
                    filas[0].op.describir()
                ),
                CambioInv::Alta(filas) => {
                    format!(
                        "Se cargaron {} operaciones · Ctrl+Z para deshacer",
                        filas.len()
                    )
                }
                _ => "Se guardó el cambio · Ctrl+Z para deshacer".to_string(),
            };
            let pestania = hecho.pestania() as i32;
            cerrar(ventana, app);
            estado::refrescar(ventana, app);
            ventana.set_modulo(Modulo::Inversiones);
            ventana.set_inv_pestania(pestania);
            estado::avisar(ventana, app, &texto);
            // Un ticker nuevo necesita sus precios.
            super::actualizar_precios(ventana, app, false);
        }
        Err(e) => f.set_error(format!("No se pudo guardar: {e}").into()),
    }
}

fn cancelar(ventana: &VentanaPrincipal, app: &mut App) {
    let n = app.inv.form.as_ref().map_or(0, |e| e.cargados.len());
    if n == 0 {
        return cerrar(ventana, app);
    }
    let que = if n == 1 {
        "Hay 1 operación en \"Para cargar\" que todavía no se guardó. Al cerrar, se pierde."
            .to_string()
    } else {
        format!(
            "Hay {n} operaciones en \"Para cargar\" que todavía no se guardaron. Al cerrar, se pierden."
        )
    };
    estado::preguntar(
        ventana,
        app,
        Pregunta::DescartarOp,
        "¿Descartar lo que no se cargó?",
        &que,
        "Descartar",
    );
}

/* ---------- Cambios en la ventana ---------- */

/// Cambió la fecha o el ticker: lo escrito en el precio y los dólares era de otra cosa, así que se
/// vuelve a completar (decisión F4c-3).
/// Qué cambió de lo que decide los valores de la fecha.
#[derive(Clone, Copy, PartialEq)]
enum Clave {
    /// CEDEAR o Bitcoin: los campos quedan vacíos y todo se vuelve a completar solo.
    Clase,
    /// Otro ticker: su precio es otro; el CCL depende solo de la fecha y queda.
    Ticker,
    /// Otra fecha: lo escrito a mano se queda (decisión F4c-3) y la línea muestra lo que dice la
    /// API para la fecha nueva.
    Fecha,
}

fn clave_cambiada(ventana: &VentanaPrincipal, app: &mut App, clave: Clave) {
    let f = ventana.global::<FormOp>();
    let Some(est) = app.inv.form.as_mut() else {
        return;
    };
    if clave != Clave::Fecha {
        est.precio_tocado = false;
    }
    if clave == Clave::Clase {
        est.dolar_tocado = false;
        est.ccl_tocado = false;
    }
    // Un campo que se dejó vacío vuelve a completarse solo.
    est.precio_tocado &= !f.get_precio().trim().is_empty();
    est.dolar_tocado &= !f.get_dolar().trim().is_empty();
    est.ccl_tocado &= !f.get_ccl().trim().is_empty();
    est.mercado_btc = None;
    // Sugerencias: los tickers que ya tenés que empiezan con lo escrito.
    if f.get_campo() == 2 && !es_btc(&f) {
        let t = ticker(&f.get_ticker());
        est.sugerencias = if t.is_empty() {
            Vec::new()
        } else {
            app.inv
                .cartera
                .tickers()
                .into_iter()
                .filter(|x| x.starts_with(&t) && **x != t)
                .take(SUGERENCIAS)
                .map(String::from)
                .collect()
        };
        f.set_sugerencias(modelo(
            est.sugerencias.iter().map(|s| s.as_str().into()).collect(),
        ));
        f.set_sugerencia(-1);
    }
    completar(ventana, app);
}

fn pintar_calendario(f: &FormOp, est: &Estado, hoy: NaiveDate) {
    let (titulo, dias) = calendario::armar(est.cal, fechas::leer(&f.get_fecha(), hoy), hoy);
    f.set_cal_titulo(titulo.into());
    f.set_cal_dias(modelo(dias));
}

pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let f = ventana.global::<FormOp>();
    // Para pedir a internet un rato después de la última tecla.
    let reloj = Rc::new(Timer::default());

    // Ayuda para los callbacks: corre `accion` con la ventana abierta.
    let con = |accion: fn(&VentanaPrincipal, &FormOp, &mut App)| {
        let v = ventana.as_weak();
        let a = app.clone();
        move || {
            let ventana = v.unwrap();
            let f = ventana.global::<FormOp>();
            let mut app = a.borrow_mut();
            if app.inv.form.is_some() {
                accion(&ventana, &f, &mut app);
            }
        }
    };

    f.on_clase_cambiada(con(|ventana, f, app| {
        for campo in [
            FormOp::set_qty,
            FormOp::set_precio,
            FormOp::set_dolar,
            FormOp::set_ccl,
        ] {
            campo(f, "".into());
        }
        f.set_error("".into());
        f.set_campo(if es_btc(f) { 3 } else { 2 });
        clave_cambiada(ventana, app, Clave::Clase);
        buscar(ventana, app);
    }));

    f.on_tipo_cambiado(con(|ventana, _, app| completar(ventana, app)));

    let v = ventana.as_weak();
    let a = app.clone();
    let r = reloj.clone();
    f.on_clave_editada(move || {
        let ventana = v.unwrap();
        {
            let mut app = a.borrow_mut();
            if app.inv.form.is_none() {
                return;
            }
            // Se escribe en la fecha (campo 1) o en el ticker.
            let clave = if ventana.global::<FormOp>().get_campo() == 1 {
                Clave::Fecha
            } else {
                Clave::Ticker
            };
            clave_cambiada(&ventana, &mut app, clave);
        }
        let (v, a) = (v.clone(), a.clone());
        r.start(TimerMode::SingleShot, ESPERA, move || {
            if let (Some(ventana), Ok(mut app)) = (v.upgrade(), a.try_borrow_mut()) {
                buscar(&ventana, &mut app);
            }
        });
    });

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_campo_editado(move |n| {
        let ventana = v.unwrap();
        let mut app = a.borrow_mut();
        let Some(est) = app.inv.form.as_mut() else {
            return;
        };
        match n {
            4 => est.precio_tocado = true,
            5 => est.dolar_tocado = true,
            6 => est.ccl_tocado = true,
            _ => {}
        }
        completar(&ventana, &mut app);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_elegir_sugerencia(move |i| {
        let ventana = v.unwrap();
        let f = ventana.global::<FormOp>();
        let mut app = a.borrow_mut();
        let Some(t) = app
            .inv
            .form
            .as_ref()
            .and_then(|e| e.sugerencias.get(usize::try_from(i).ok()?))
            .cloned()
        else {
            return;
        };
        f.set_ticker(t.as_str().into());
        f.set_campo(3);
        clave_cambiada(&ventana, &mut app, Clave::Ticker);
        if let Some(est) = app.inv.form.as_mut() {
            est.sugerencias.clear();
        }
        f.set_sugerencias(modelo(vec![]));
        f.set_sugerencia(-1);
        buscar(&ventana, &mut app);
    });

    f.on_agregar(con(|ventana, _, app| {
        if app.inv.form.as_ref().is_some_and(|e| e.editando.is_some()) {
            return terminar(ventana, app);
        }
        agregar(ventana, app);
    }));

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_quitar(move |i| {
        let ventana = v.unwrap();
        let f = ventana.global::<FormOp>();
        let mut app = a.borrow_mut();
        let m = Montos {
            ocultar: app.ocultar,
        };
        let Some(est) = app.inv.form.as_mut() else {
            return;
        };
        if let Ok(i) = usize::try_from(i)
            && i < est.cargados.len()
        {
            est.cargados.remove(i);
            pintar_cargados(&f, est, m);
        }
    });

    f.on_terminar(con(|ventana, _, app| terminar(ventana, app)));
    f.on_cancelar(con(|ventana, _, app| cancelar(ventana, app)));
    f.on_precios_llegaron(con(|ventana, _, app| llegaron(ventana, app)));

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_mover_fecha(move |n| {
        let ventana = v.unwrap();
        let f = ventana.global::<FormOp>();
        let mut app = a.borrow_mut();
        let hoy = app.hoy;
        let Some(est) = app.inv.form.as_mut() else {
            return;
        };
        let nueva = calendario::mover(&f.get_fecha(), n, hoy);
        f.set_fecha(fechas::fecha_ar(nueva).into());
        if f.get_cal_abierto() {
            est.cal = Mes::de(nueva);
            pintar_calendario(&f, est, hoy);
        }
        clave_cambiada(&ventana, &mut app, Clave::Fecha);
        buscar(&ventana, &mut app);
    });

    f.on_cal_abrir(con(|_, f, app| {
        let hoy = app.hoy;
        let est = app.inv.form.as_mut().expect("abierta");
        if f.get_cal_abierto() {
            return f.set_cal_abierto(false);
        }
        est.cal = Mes::de(fechas::leer(&f.get_fecha(), hoy).unwrap_or(hoy));
        pintar_calendario(f, est, hoy);
        f.set_cal_abierto(true);
    }));

    let v = ventana.as_weak();
    let a = app.clone();
    f.on_cal_mover(move |n| {
        let ventana = v.unwrap();
        let f = ventana.global::<FormOp>();
        let mut app = a.borrow_mut();
        let hoy = app.hoy;
        let Some(est) = app.inv.form.as_mut() else {
            return;
        };
        est.cal = if n > 0 {
            est.cal.siguiente()
        } else {
            est.cal.anterior()
        };
        pintar_calendario(&f, est, hoy);
    });

    let v = ventana.as_weak();
    f.on_cal_elegir(move |iso| {
        let ventana = v.unwrap();
        let f = ventana.global::<FormOp>();
        let mut app = app.borrow_mut();
        let hoy = app.hoy;
        if let Some(d) = fechas::leer(&iso, hoy) {
            f.set_fecha(fechas::fecha_ar(d).into());
        }
        f.set_cal_abierto(false);
        clave_cambiada(&ventana, &mut app, Clave::Fecha);
        buscar(&ventana, &mut app);
    });
}
