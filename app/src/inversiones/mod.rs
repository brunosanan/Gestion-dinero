//! Inversiones: la cartera y los precios en memoria, la actualización de precios en segundo plano
//! (decisión P5), las pestañas Total, CEDEARs, Bitcoin, Aportes y Plan (F4b) y lo que se carga,
//! edita y borra, con su propio Ctrl+Z (F4c).
//!
//! Los precios se piden al abrir (solo los vencidos) y con F5 o "Actualizar precios" (todos), en un
//! hilo aparte con `ureq`: la ventana sigue respondiendo. Cuando llegan, el hilo deja el resultado
//! en un buzón y le avisa a la ventana, que lo guarda en `cache.db` y redibuja.

mod aportes;
mod bitcoin;
mod cedears;
pub mod editar;
pub mod formato;
mod grafico;
pub mod operacion;
mod plan;
mod total;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use gestion_core::db::Base;
use gestion_core::dinero::leer_numero;
use gestion_core::fechas::de_ms;
use gestion_core::inversiones::cache_db::CacheDb;
use gestion_core::inversiones::cambios::HistorialInv;
use gestion_core::inversiones::historia::Punto;
use gestion_core::inversiones::precios::ClaveManual;
use gestion_core::inversiones::red::{self, Dato, Red};
use gestion_core::inversiones::{Cartera, Historia, Mercado, RefCripto};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::VentanaPrincipal;
use crate::estado::App;
use formato::{Montos, fecha};

pub fn modelo<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Milisegundos desde 1970, como `Date.now()` (la caché guarda así cuándo llegó cada dato).
pub fn ahora_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Lo que trae el hilo de los precios: los datos, lo que falló y cuándo se pidió.
type Llegada = (Vec<Dato>, Vec<String>);

/// Los gráficos de línea: 0 Total, 1 CEDEARs, 2 Bitcoin.
#[derive(Default)]
struct Linea {
    pts: Vec<Punto>,
    nota: String,
    /// El ancho que tiene en la ventana (0 hasta que Slint lo avisa).
    ancho: f32,
}

pub struct Inversiones {
    pub cartera: Cartera,
    pub mercado: Mercado,
    cache: Option<CacheDb>,
    actualizando: bool,
    /// Lo que no se pudo traer la última vez.
    fallaron: Vec<String>,
    buzon: Arc<Mutex<Option<Llegada>>>,
    lineas: [Linea; 3],
    /// Ctrl+Z / Ctrl+Y de Inversiones (separado del de Gastos, decisión F4c-2).
    pub historial: HistorialInv,
    /// La ventana de cargar o editar operaciones, si está abierta.
    pub form: Option<operacion::Estado>,
    /// Lo que trae el hilo que completa la ventana de operaciones.
    buzon_form: Arc<Mutex<Option<Llegada>>>,
    splits: editar::EstadoSplits,
    /// El mes que la app propuso en "Meta mensual" (para no pisar uno escrito a mano).
    meta_propuesta: String,
    plan: plan::EstadoPlan,
}

impl Inversiones {
    /// Abre `cache.db` junto a la base (o en memoria si no hay carpeta) y lee los últimos precios.
    pub fn nueva(base: Option<&Base>) -> Inversiones {
        let cache = match base.and_then(Base::carpeta) {
            Some(carpeta) => CacheDb::abrir(carpeta),
            None => CacheDb::en_memoria(),
        }
        .ok();
        // Si la caché no se puede leer, se empieza sin precios: se vuelven a bajar.
        let mercado = cache
            .as_ref()
            .and_then(|c| c.leer().ok())
            .unwrap_or_default();
        Inversiones {
            cartera: Cartera::default(),
            mercado,
            cache,
            actualizando: false,
            fallaron: Vec::new(),
            buzon: Arc::default(),
            lineas: Default::default(),
            historial: HistorialInv::default(),
            form: None,
            buzon_form: Arc::default(),
            splits: Default::default(),
            meta_propuesta: String::new(),
            plan: Default::default(),
        }
    }

    /// Vuelve a abrir `cache.db` (cuando la base se recuperó de un backup con la app abierta).
    pub fn abrir_cache(&mut self, base: &Base) {
        let nueva = Inversiones::nueva(Some(base));
        self.mercado = nueva.mercado;
        self.cache = nueva.cache;
    }

    /// Al salir: que nadie tenga abierto `cache.db`.
    pub fn cerrar_cache(&mut self) {
        self.cache = None;
    }

    pub fn recargar(&mut self, base: &Base) -> gestion_core::Resultado<()> {
        self.cartera = Cartera::cargar(base)?;
        Ok(())
    }
}

/// Pide los precios que hagan falta en un hilo aparte. `forzar`: todos, sin mirar la caché (F5).
pub fn actualizar_precios(ventana: &VentanaPrincipal, app: &mut App, forzar: bool) {
    let inv = &mut app.inv;
    if inv.actualizando {
        return;
    }
    let ahora = ahora_ms();
    if !forzar && red::pendientes(&inv.cartera, &inv.mercado.cache, ahora, false).is_empty() {
        pintar_estado(ventana, inv);
        return;
    }
    inv.actualizando = true;
    pintar_estado(ventana, inv);
    let cartera = inv.cartera.clone();
    let mut mercado = inv.mercado.clone();
    let buzon = inv.buzon.clone();
    let v = ventana.as_weak();
    std::thread::spawn(move || {
        let resultado = red::actualizar(&mut mercado, &cartera, &Red::nueva(), ahora, forzar);
        if let Ok(mut b) = buzon.lock() {
            *b = Some(resultado);
        }
        // Avisa a la ventana (esto corre en el hilo de la ventana).
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ventana) = v.upgrade() {
                ventana.invoke_precios_llegaron();
            }
        });
    });
}

/// Guarda lo que trajo el hilo (vence los valores a mano que la API reemplazó, P13) y redibuja.
fn llegaron(ventana: &VentanaPrincipal, app: &mut App) {
    let inv = &mut app.inv;
    let Some((datos, fallaron)) = inv.buzon.lock().ok().and_then(|mut b| b.take()) else {
        return;
    };
    inv.actualizando = false;
    guardar_datos(inv, &datos);
    inv.fallaron = fallaron;
    pintar(ventana, app);
}

/// Después de importar o restaurar: lo que se podía deshacer apunta a datos que ya no están, y los objetivos
/// sin guardar del Plan eran de la cartera anterior.
pub fn olvidar_cambios(inv: &mut Inversiones) {
    inv.historial.vaciar();
    inv.plan.borrador = None;
}

/// Pone en memoria y en `cache.db` lo que llegó de internet.
fn guardar_datos(inv: &mut Inversiones, datos: &[Dato]) {
    for d in datos {
        red::guardar(&mut inv.mercado, d.clone());
    }
    if let Some(cache) = inv.cache.as_mut() {
        // Si no se puede guardar, igual se usan: solo no quedan para la próxima vez.
        let _ = cache.guardar(datos);
        let _ = cache.guardar_manual(&inv.mercado);
    }
}

/// La línea de estado (F4-3): de cuándo son los precios y qué no se pudo traer.
fn pintar_estado(ventana: &VentanaPrincipal, inv: &Inversiones) {
    ventana.set_precios_actualizando(inv.actualizando);
    let texto = if inv.actualizando {
        "Actualizando precios…".to_string()
    } else {
        let mut s = edad(&inv.mercado, ahora_ms());
        if !inv.fallaron.is_empty() {
            s += &format!(
                " No se pudo traer: {}. Los valores de hoy se pueden ingresar manualmente.",
                inv.fallaron.join(", ")
            );
        }
        s
    };
    ventana.set_precios_estado(texto.into());
}

/// "Precios de hace 3 min.": según el último precio de hoy que llegó (en vivo, CCL, BTC o dólar
/// cripto).
fn edad(m: &Mercado, ahora: i64) -> String {
    let c = &m.cache;
    let ultimo = [
        c.live.as_ref().map(|x| x.at),
        c.ccl_now.as_ref().map(|x| x.at),
        c.btc_now.as_ref().map(|x| x.at),
        c.cripto_now.as_ref().map(|x| x.at),
    ]
    .into_iter()
    .flatten()
    .max();
    let Some(at) = ultimo else {
        return "Precios: sin actualizar.".into();
    };
    let min = (ahora - at).max(0) / 60_000;
    if min < 1 {
        "Precios recién actualizados.".into()
    } else if min < 60 {
        format!("Precios de hace {min} min.")
    } else if min < 24 * 60 {
        format!("Precios de hace {} h.", min / 60)
    } else {
        format!("Precios del {}.", de_ms(at).map_or_else(String::new, fecha))
    }
}

/// Redibuja todas las pestañas de Inversiones.
pub fn pintar(ventana: &VentanaPrincipal, app: &mut App) {
    let m = Montos {
        ocultar: app.ocultar,
    };
    let hoy = app.hoy;
    let periodos = app.periodos();
    let inv = &mut app.inv;
    pintar_estado(ventana, inv);
    let h = Historia::nueva(&inv.cartera, &inv.mercado, hoy);

    let (pts, nota, d) = total::pintar(&inv.cartera, &inv.mercado, &h, hoy, m);
    inv.lineas[0] = Linea {
        pts,
        nota,
        ancho: inv.lineas[0].ancho,
    };
    let mut d = d;
    d.grafico = armar_linea(&inv.lineas[0], m);
    ventana.set_inv_total(d);

    let (pts, nota, mut d) = cedears::pintar(&inv.cartera, &inv.mercado, &h, hoy, m);
    inv.lineas[1] = Linea {
        pts,
        nota,
        ancho: inv.lineas[1].ancho,
    };
    d.grafico = armar_linea(&inv.lineas[1], m);
    ventana.set_inv_cedears(d);

    let (pts, nota, mut d) = bitcoin::pintar(&inv.cartera, &inv.mercado, &h, m);
    inv.lineas[2] = Linea {
        pts,
        nota,
        ancho: inv.lineas[2].ancho,
    };
    d.grafico = armar_linea(&inv.lineas[2], m);
    ventana.set_inv_bitcoin(d);

    ventana.set_inv_aportes(aportes::pintar(
        &inv.cartera,
        &inv.mercado,
        &periodos,
        hoy,
        m,
    ));
    editar::proponer_mes_meta(ventana, inv, periodos.mes_de(hoy));
    plan::pintar(ventana, app, true);
    editar::pintar_splits(ventana, app);
}

fn armar_linea(l: &Linea, m: Montos) -> crate::GraficoUi {
    if l.pts.is_empty() || l.ancho <= 0.0 {
        grafico::vacio(l.nota.clone())
    } else {
        grafico::armar(&l.pts, l.ancho, l.nota.clone(), m)
    }
}

/// Cambió el ancho de un gráfico: se arma de nuevo solo ese.
fn nuevo_ancho(ventana: &VentanaPrincipal, app: &mut App, cual: usize, ancho: f32) {
    let m = Montos {
        ocultar: app.ocultar,
    };
    let Some(l) = app.inv.lineas.get_mut(cual) else {
        return;
    };
    if (l.ancho - ancho).abs() < 0.5 {
        return;
    }
    l.ancho = ancho;
    let g = armar_linea(l, m);
    match cual {
        0 => {
            let mut d = ventana.get_inv_total();
            d.grafico = g;
            ventana.set_inv_total(d);
        }
        1 => {
            let mut d = ventana.get_inv_cedears();
            d.grafico = g;
            ventana.set_inv_cedears(d);
        }
        _ => {
            let mut d = ventana.get_inv_bitcoin();
            d.grafico = g;
            ventana.set_inv_bitcoin(d);
        }
    }
}

/// Un valor de hoy escrito a mano (`"ccl"`, `"btc"`, `"cripto"` o `"px:TICKER"`). Vacío o cero lo
/// borra y vuelve a usar el de la API.
fn valor_escrito(ventana: &VentanaPrincipal, app: &mut App, clave: &str, texto: &str) {
    let Some(clave) = ClaveManual::leer(clave) else {
        return;
    };
    let valor = leer_numero(texto).filter(|v| *v > 0.0);
    // El precio de un CEDEAR solo se escribe cuando no hay de la API (como la web).
    if matches!(clave, ClaveManual::Precio(_)) && valor.is_none() {
        return;
    }
    let inv = &mut app.inv;
    inv.mercado.manual.poner(&clave, valor, ahora_ms());
    if let Some(cache) = inv.cache.as_mut() {
        let _ = cache.guardar_manual(&inv.mercado);
    }
    pintar(ventana, app);
}

/// En qué dólar se mide BTC (se guarda en la base, como en el cartera.json de la web).
fn medir_btc(ventana: &VentanaPrincipal, app: &mut App, i: i32) {
    let r = if i == 1 {
        RefCripto::Ccl
    } else {
        RefCripto::Cripto
    };
    if app.inv.cartera.ref_cripto == r {
        return;
    }
    app.inv.cartera.ref_cripto = r;
    if let Some(base) = &app.base {
        let _ = base.guardar_config("cryptoRef", if i == 1 { "ccl" } else { "cripto" });
    }
    pintar(ventana, app);
}

/// Conecta los botones y recuadros de Inversiones.
pub fn conectar(ventana: &VentanaPrincipal, app: Rc<RefCell<App>>) {
    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_actualizar_precios(move || {
        actualizar_precios(&v.unwrap(), &mut a.borrow_mut(), true);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_precios_llegaron(move || {
        llegaron(&v.unwrap(), &mut a.borrow_mut());
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_ancho_grafico(move |cual, ancho| {
        // Puede llegar mientras otra cosa tiene la app tomada (al armar la ventana): se ignora y
        // llega de nuevo con el próximo cambio.
        if let Ok(mut app) = a.try_borrow_mut() {
            nuevo_ancho(&v.unwrap(), &mut app, cual as usize, ancho);
        }
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_valor_escrito(move |clave, texto| {
        valor_escrito(&v.unwrap(), &mut a.borrow_mut(), &clave, &texto);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_medir_btc(move |i| {
        medir_btc(&v.unwrap(), &mut a.borrow_mut(), i);
    });

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_inv_nueva(move || operacion::abrir_nueva(&v.unwrap(), &mut a.borrow_mut()));

    let v = ventana.as_weak();
    let a = app.clone();
    ventana.on_inv_editar(move |id| {
        operacion::abrir_editar(&v.unwrap(), &mut a.borrow_mut(), &id);
    });

    operacion::conectar(ventana, app.clone());
    editar::conectar(ventana, app.clone());
    plan::conectar(ventana, app);
}

/// Una vez por minuto: la edad de los precios ("de hace 3 min") avanza sola.
pub fn reloj(ventana: &VentanaPrincipal, app: &App) {
    pintar_estado(ventana, &app.inv);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_edad_de_los_precios() {
        let mut m = Mercado::default();
        assert_eq!(edad(&m, 0), "Precios: sin actualizar.");
        let at = 1_766_570_000_000; // 24/12/2025
        m.cache.ccl_now = Some(gestion_core::inversiones::precios::ValorHoy {
            at,
            v: 1.0,
            date: String::new(),
        });
        assert_eq!(edad(&m, at + 30_000), "Precios recién actualizados.");
        assert_eq!(edad(&m, at + 3 * 60_000), "Precios de hace 3 min.");
        assert_eq!(edad(&m, at + 5 * 3_600_000), "Precios de hace 5 h.");
        assert_eq!(edad(&m, at + 3 * 86_400_000), "Precios del 24/12/2025.");
    }
}
