//! Gastos: arma lo que muestran el Resumen, las listas de Ingresos y Egresos y los Pendientes
//! (como paintResumen(), paintList() y paintPending() de web-legacy/js/views/gastos.js).
//!
//! Todo sale de los movimientos que ya están en memoria; esto solo da formato.

use gestion_core::dinero::{self, MASCARA, Pesos};
use gestion_core::fechas::{self, NaiveDate};
use gestion_core::gastos::{
    self, Busqueda, InfoMes, Kind, Mes, ModoMes, Movimiento, Periodos, Pozo, Resumen,
};
use slint::{ModelRc, SharedString, VecModel};

use crate::estado::App;
use crate::{BarraUi, FilaMesUi, ListaUi, MovUi, Stat, VentanaPrincipal};
use crate::{detalle_ui, mejoras_ui};

/// Los filtros y la búsqueda de una lista. Se guardan las claves (el mes, el tipo, la categoría) y
/// no la posición en el desplegable, así no se pierden cuando cambian las opciones.
#[derive(Default)]
pub struct Filtro {
    mes: Option<Mes>,
    tipo: Option<&'static str>,
    cat: Option<&'static str>,
    busqueda: Busqueda,
    /// Los meses del desplegable, en el orden en que se muestran (después de "Todos los meses").
    meses: Vec<Mes>,
}

/// Textos de cada lista.
struct Textos {
    singular: &'static str,
    plural: &'static str,
    auto: &'static str,
    tipo_auto: &'static str,
}

fn textos(kind: Kind) -> Textos {
    match kind {
        Kind::Ingreso => Textos {
            singular: "ingreso",
            plural: "ingresos",
            auto: "Las ventas",
            tipo_auto: "Rescate",
        },
        Kind::Egreso => Textos {
            singular: "egreso",
            plural: "egresos",
            auto: "Las compras",
            tipo_auto: "Inversión",
        },
    }
}

/// Como `money()` de la web: `$ 1.234` o `−$ 1.234`, tapado con "Ocultar importes".
pub fn plata(p: Pesos, ocultar: bool) -> String {
    if ocultar {
        MASCARA.into()
    } else {
        p.fmt_balance()
    }
}

/// Como `ars0` de la web: sin signo especial, tapado con "Ocultar importes".
pub fn entero(p: Pesos, ocultar: bool) -> String {
    if ocultar {
        MASCARA.into()
    } else {
        p.fmt_entero()
    }
}

/// Celda de la tabla de meses: "—" si es cero.
fn celda(p: Pesos, ocultar: bool) -> String {
    if p == Pesos::CERO {
        "—".into()
    } else {
        plata(p, ocultar)
    }
}

/// "3/11 – 2/12", o "desde 3/12" si el mes sigue abierto.
pub fn rango(desde: NaiveDate, hasta: Option<NaiveDate>) -> String {
    match hasta {
        Some(h) => format!("{} – {}", fechas::dia_mes(desde), fechas::dia_mes(h)),
        None => format!("desde {}", fechas::dia_mes(desde)),
    }
}

fn rango_info(i: &InfoMes) -> String {
    rango(i.desde, i.hasta)
}

fn suma<'a>(movs: impl IntoIterator<Item = &'a Movimiento>) -> Pesos {
    let mut total = Pesos::CERO;
    for m in movs {
        total += m.monto;
    }
    total
}

pub fn modelo<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn textos_modelo(v: Vec<String>) -> ModelRc<SharedString> {
    modelo(v.into_iter().map(SharedString::from).collect())
}

/* ---------- Resumen ---------- */

pub fn pintar_resumen(ventana: &VentanaPrincipal, app: &App) {
    let Some(movs) = &app.movs else { return };
    let ocultar = app.ocultar;
    let hoy = app.hoy;
    let b = gastos::balances(movs);
    let hay = b.cantidad > 0;
    let r = Resumen::calcular(movs, hoy);

    let v = |p: Pesos| if hay { plata(p, ocultar) } else { "—".into() };
    let stat = |k: &str, valor: String, s: String, rojo: bool| Stat {
        k: k.into(),
        v: valor.into(),
        s: s.into(),
        rojo,
        verde: false,
        editable: false,
    };

    // Los pendientes que salen del balance líquido (los impuestos salen del reservado).
    let pendientes = movs.pendientes(hoy);
    let pt = suma(
        pendientes
            .iter()
            .copied()
            .filter(|m| m.tipo.pozo == Pozo::Liquido),
    );
    let sub_liquido = if !hay {
        "Cargar ingresos y egresos para ver los balances".to_string()
    } else if pt > Pesos::CERO {
        format!("Ya descuenta {} de egresos pendientes", entero(pt, ocultar))
    } else {
        "Sueldo, ganancias, otros ingresos y rescates, menos gastos e inversiones".to_string()
    };

    // El mes en curso es el que empezó con el último sueldo cobrado; el anterior, el de la fila siguiente.
    let pos = r.posicion(r.actual);
    let actual = pos.map(|i| &r.meses[i]);
    let anterior = pos.and_then(|i| r.meses.get(i + 1));
    let sub_mes = match actual {
        Some(c) if hay => {
            let mut s = if c.de_sueldo {
                format!(
                    "Desde el {}, cuando se cobró el sueldo",
                    fechas::dia_mes(c.desde)
                )
            } else {
                c.mes.etiqueta(true)
            };
            if let Some(p) = anterior.filter(|p| p.gasto > Pesos::CERO) {
                s.push_str(&format!(
                    " · {}: {}",
                    p.mes.etiqueta(true),
                    entero(p.gasto, ocultar)
                ));
            }
            s
        }
        _ => String::new(),
    };

    let stats = vec![
        stat(
            "Balance líquido",
            v(b.liquido),
            sub_liquido,
            b.liquido < Pesos::CERO,
        ),
        stat(
            "Reservado para impuestos",
            v(b.reservado),
            if hay {
                "Apartado para impuestos, menos lo ya pagado".into()
            } else {
                String::new()
            },
            b.reservado < Pesos::CERO,
        ),
        stat(
            "Balance total",
            v(b.total),
            if hay {
                format!(
                    "{} de ingresos − {} de egresos",
                    entero(b.ingresos, ocultar),
                    entero(b.egresos, ocultar)
                )
            } else {
                String::new()
            },
            b.total < Pesos::CERO,
        ),
        stat(
            "Gastos de este mes",
            v(actual.map_or(Pesos::CERO, |c| c.gasto)),
            sub_mes,
            false,
        ),
    ];
    ventana.set_stats(modelo(stats));

    let calendario = movs.modo_mes() == ModoMes::Calendario;
    ventana.set_nota_meses(
        if calendario {
            "En pesos. Cada mes va del 1 al último día."
        } else {
            "En pesos. Cada mes empieza el día que se cobra el sueldo."
        }
        .into(),
    );
    pintar_grafico(ventana, &r, calendario, ocultar);
    pintar_meses(ventana, &r, ocultar, app.mes_abierto);
    detalle_ui::pintar(ventana, app, &r);
    mejoras_ui::pintar(ventana, app, &r, &b, calendario);
}

/// Gastos de cada mes de este año contra el anterior (paintChart() y drawBarChart() de la web).
fn pintar_grafico(ventana: &VentanaPrincipal, r: &Resumen, calendario: bool, ocultar: bool) {
    let g = r.grafico();
    let alguno = |v: &[Pesos; 12]| v.iter().any(|p| *p > Pesos::CERO);
    let (hay_este, hay_anterior) = (alguno(&g.este), alguno(&g.anterior));
    let anio = g.anio;

    if !hay_este && !hay_anterior {
        ventana.set_barras(modelo(vec![]));
        ventana.set_eje(modelo(vec![]));
        ventana.set_dos_series(false);
        ventana.set_leyenda_anterior("".into());
        ventana.set_leyenda_este("".into());
        ventana.set_nota_grafico(
            "Al cargar gastos, aquí se va a ver cuánto se gastó cada mes.".into(),
        );
        return;
    }

    let dos = hay_anterior;
    let mut nota = "Solo egresos de tipo Gasto.".to_string();
    if !calendario {
        nota.push_str(" Cada mes va desde que se cobra el sueldo hasta el cobro siguiente.");
    }
    if dos {
        nota.push_str(&format!(" Compara {anio} con {} mes a mes.", anio - 1));
    }

    // El máximo, con un 8% de aire arriba (como la web).
    let mut hi = 0.0_f64;
    for p in g
        .este
        .iter()
        .chain(if dos { g.anterior.iter() } else { [].iter() })
    {
        hi = hi.max(p.en_pesos());
    }
    hi *= 1.08;
    if hi == 0.0 {
        hi = 1.0;
    }

    let barras = (0..12)
        .map(|i| {
            let (a, c) = (g.anterior[i], g.este[i]);
            let valor = |p: Pesos| {
                if ocultar {
                    String::new()
                } else {
                    format!(" {}", p.fmt_entero())
                }
            };
            let mut tip = String::new();
            if dos {
                tip.push_str(&format!("· {}{} ", anio - 1, valor(a)));
            }
            tip.push_str(&format!("· {anio}{}", valor(c)));
            if dos && a > Pesos::CERO && c > Pesos::CERO {
                tip.push_str(&format!(
                    " · {} vs. {}",
                    dinero::porcentaje(c.en_pesos() / a.en_pesos() - 1.0),
                    anio - 1
                ));
            }
            BarraUi {
                etiqueta: gastos::MESES[i].into(),
                anterior: if dos { (a.en_pesos() / hi) as f32 } else { 0.0 },
                este: (c.en_pesos() / hi) as f32,
                tip_titulo: gastos::MESES[i].into(),
                tip: tip.into(),
            }
        })
        .collect();

    // Las 5 líneas del eje, de abajo hacia arriba. Con "Ocultar importes" quedan sin número.
    let eje = (0..5)
        .map(|i| {
            if ocultar {
                String::new()
            } else {
                Pesos::desde_centavos((hi * i as f64 / 4.0 * 100.0).round() as i64).fmt_entero()
            }
        })
        .collect();

    ventana.set_barras(modelo(barras));
    ventana.set_eje(textos_modelo(eje));
    ventana.set_dos_series(dos);
    ventana.set_leyenda_anterior(if dos {
        (anio - 1).to_string().into()
    } else {
        "".into()
    });
    ventana.set_leyenda_este(anio.to_string().into());
    ventana.set_nota_grafico(nota.into());
}

/// La tabla de meses, del más nuevo al más viejo, y el total.
fn pintar_meses(ventana: &VentanaPrincipal, r: &Resumen, ocultar: bool, abierto: Option<Mes>) {
    let filas: Vec<FilaMesUi> = r
        .meses
        .iter()
        .map(|f| {
            let mut rango = rango(f.desde, f.hasta);
            if f.mes == r.actual {
                rango.push_str(" · en curso");
            }
            FilaMesUi {
                mes: f.mes.etiqueta(true).into(),
                rango: rango.into(),
                ingresos: celda(f.ingresos, ocultar).into(),
                gastos: celda(f.gasto, ocultar).into(),
                inversiones: celda(f.inversion, ocultar).into(),
                impuestos: celda(f.impuesto, ocultar).into(),
                balance: plata(f.balance, ocultar).into(),
                rojo: f.balance < Pesos::CERO,
                abierto: abierto == Some(f.mes),
            }
        })
        .collect();

    let mut t = [Pesos::CERO; 5];
    for f in &r.meses {
        t[0] += f.ingresos;
        t[1] += f.gasto;
        t[2] += f.inversion;
        t[3] += f.impuesto;
        t[4] += f.balance;
    }
    let total = FilaMesUi {
        mes: "Total".into(),
        rango: format!("{} meses", r.meses.len()).into(),
        ingresos: plata(t[0], ocultar).into(),
        gastos: plata(t[1], ocultar).into(),
        inversiones: plata(t[2], ocultar).into(),
        impuestos: plata(t[3], ocultar).into(),
        balance: plata(t[4], ocultar).into(),
        rojo: t[4] < Pesos::CERO,
        abierto: false,
    };
    ventana.set_meses(modelo(filas));
    ventana.set_total_meses(total);
}

/* ---------- Listas ---------- */

/// Una fila de una lista. `sub`: texto debajo de la fecha (en los pendientes).
pub fn fila(m: &Movimiento, sub: String, ocultar: bool) -> MovUi {
    MovUi {
        id: m.id.as_str().into(),
        fecha: fechas::fecha_ar(m.fecha).into(),
        sub_fecha: sub.into(),
        tipo: m.tipo.label.into(),
        tono: match m.tipo.k {
            "gasto" => 1,
            "impuesto" => 2,
            "inversion" => 3,
            _ => 0,
        },
        cat: m
            .cat
            .as_deref()
            .and_then(gastos::categoria)
            .map_or("", |c| c.label)
            .into(),
        descr: m.descr.as_str().into(),
        auto: m.origen.is_some(),
        monto: if ocultar {
            MASCARA.into()
        } else {
            m.monto.fmt_monto().into()
        },
        calc: match (&m.calc, ocultar) {
            (Some(c), false) => c.as_str().into(),
            _ => "".into(),
        },
    }
}

/// Lee de la ventana lo que eligió el usuario en los filtros y la búsqueda de una lista.
pub fn leer_filtro(ventana: &VentanaPrincipal, app: &mut App, kind: Kind) {
    let (mes, tipo, cat, buscar, aproximado) = match kind {
        Kind::Ingreso => (
            ventana.get_ingresos_mes(),
            ventana.get_ingresos_tipo(),
            0,
            ventana.get_ingresos_buscar(),
            ventana.get_ingresos_aproximado(),
        ),
        Kind::Egreso => (
            ventana.get_egresos_mes(),
            ventana.get_egresos_tipo(),
            ventana.get_egresos_cat(),
            ventana.get_egresos_buscar(),
            ventana.get_egresos_aproximado(),
        ),
    };
    // La posición 0 de cada desplegable es "Todos".
    let elegido = |i: i32| usize::try_from(i - 1).ok();
    let f = &mut app.filtros[indice(kind)];
    f.mes = elegido(mes).and_then(|i| f.meses.get(i).copied());
    f.tipo = elegido(tipo).and_then(|i| kind.tipos().get(i)).map(|t| t.k);
    f.cat = elegido(cat)
        .and_then(|i| gastos::CATEGORIAS.get(i))
        .map(|c| c.k);
    f.busqueda = Busqueda::nueva(&buscar, aproximado);
}

/// Egresos con solo los gastos de un mes y una categoría (desde el detalle de un mes, F3c-2).
pub fn filtrar_mes_y_categoria(app: &mut App, mes: Mes, cat: &'static str) {
    app.filtros[indice(Kind::Egreso)] = Filtro {
        mes: Some(mes),
        cat: Some(cat),
        ..Default::default()
    };
}

fn indice(kind: Kind) -> usize {
    match kind {
        Kind::Ingreso => 0,
        Kind::Egreso => 1,
    }
}

/// Posición en el desplegable (0 = "Todos").
fn posicion<T: PartialEq>(opciones: impl IntoIterator<Item = T>, elegido: Option<T>) -> i32 {
    elegido
        .and_then(|e| opciones.into_iter().position(|o| o == e))
        .map_or(0, |i| i as i32 + 1)
}

/// La lista de Ingresos o Egresos, con sus filtros.
pub fn pintar_lista(ventana: &VentanaPrincipal, app: &mut App, kind: Kind) {
    let Some(movs) = &app.movs else { return };
    let ocultar = app.ocultar;
    let t = textos(kind);
    let todos = movs.ordenados(kind, app.hoy);
    let p = Periodos::calcular(movs);

    // Los meses del filtro: los mismos del resumen, el más nuevo primero.
    let mut meses: Vec<Mes> = todos.iter().map(|m| p.mes_de(m.fecha)).collect();
    meses.sort_unstable_by(|a, b| b.cmp(a));
    meses.dedup();

    let f = &mut app.filtros[indice(kind)];
    // Si el mes elegido ya no está (por ejemplo, se borró su último movimiento), vuelve a "Todos".
    if f.mes.is_some_and(|m| !meses.contains(&m)) {
        f.mes = None;
    }
    let lista: Vec<&Movimiento> = todos
        .iter()
        .copied()
        .filter(|m| {
            f.mes.is_none_or(|mes| p.mes_de(m.fecha) == mes)
                && f.tipo.is_none_or(|k| m.tipo.k == k)
                && f.cat.is_none_or(|c| m.cat.as_deref() == Some(c))
                && f.busqueda.coincide(m)
        })
        .collect();

    let cuenta = if todos.is_empty() {
        String::new()
    } else {
        let n = lista.len();
        let mut s = format!("{n} {}", if n == 1 { t.singular } else { t.plural });
        if n != todos.len() {
            s.push_str(&format!(" de {}", todos.len()));
        }
        s
    };

    let mut opciones_mes = vec!["Todos los meses".to_string()];
    opciones_mes.extend(
        meses
            .iter()
            .map(|m| format!("{} ({})", m.etiqueta(true), rango_info(&p.info(*m)))),
    );
    let mut opciones_tipo = vec!["Todos los tipos".to_string()];
    opciones_tipo.extend(kind.tipos().iter().map(|t| t.label.to_string()));
    let mut opciones_cat = vec!["Todas las categorías".to_string()];
    opciones_cat.extend(gastos::CATEGORIAS.iter().map(|c| c.label.to_string()));

    let datos = ListaUi {
        cuenta: cuenta.into(),
        filas: modelo(
            lista
                .iter()
                .map(|m| fila(m, String::new(), ocultar))
                .collect(),
        ),
        total: plata(suma(lista.iter().copied()), ocultar).into(),
        vacia: todos.is_empty(),
        nota: format!(
            "{} cargadas en Inversiones con fecha desde el {} aparecen aquí solas, como {}. Se \
             cambian o se borran desde Inversiones.",
            t.auto,
            fechas::fecha_ar(movs.auto_desde()),
            t.tipo_auto
        )
        .into(),
        meses: textos_modelo(opciones_mes),
        tipos: textos_modelo(opciones_tipo),
        cats: textos_modelo(opciones_cat),
    };

    let mes = posicion(meses.iter().copied(), f.mes);
    let tipo = posicion(kind.tipos().iter().map(|t| t.k), f.tipo);
    let cat = posicion(gastos::CATEGORIAS.iter().map(|c| c.k), f.cat);
    f.meses = meses;
    match kind {
        Kind::Ingreso => {
            ventana.set_ingresos(datos);
            ventana.set_ingresos_mes(mes);
            ventana.set_ingresos_tipo(tipo);
        }
        Kind::Egreso => {
            ventana.set_egresos(datos);
            ventana.set_egresos_mes(mes);
            ventana.set_egresos_tipo(tipo);
            ventana.set_egresos_cat(cat);
        }
    }
}

/// Egresos con fecha posterior a hoy, el más próximo primero.
pub fn pintar_pendientes(ventana: &VentanaPrincipal, app: &App) {
    let Some(movs) = &app.movs else { return };
    let lista = movs.pendientes(app.hoy);
    let n = lista.len();
    let filas = lista
        .iter()
        .map(|m| {
            let d = fechas::entre(app.hoy, m.fecha);
            let sub = if d == 1 {
                "mañana".to_string()
            } else {
                format!("en {d} días")
            };
            fila(m, sub, app.ocultar)
        })
        .collect();
    ventana.set_pendientes_cuenta(
        format!("{n} {}", if n == 1 { "pendiente" } else { "pendientes" }).into(),
    );
    ventana.set_pendientes(modelo(filas));
    ventana.set_pendientes_total(plata(suma(lista.iter().copied()), app.ocultar).into());
}
