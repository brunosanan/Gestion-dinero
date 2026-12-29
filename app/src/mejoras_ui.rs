//! Gastos → Mejoras: "Este mes" arriba (decisión F3c-3) y el análisis de los últimos 12 meses.
//! Como paint(), paintMonth(), tipHtml() y spark() de web-legacy/js/views/mejoras.js; las cuentas
//! están en `gastos::este_mes` y `gastos::analizar`.
//!
//! Se arman cada vez que se rehacen las cuentas, aunque la pestaña no esté a la vista: con los
//! movimientos en memoria lleva menos de un milisegundo (decisión F3c-5).

use std::collections::HashSet;

use gestion_core::dinero::{self, Pesos, a_centavos};
use gestion_core::fechas::{self, NaiveDate};
use gestion_core::gastos::{
    self, Analisis, Balances, Consejo, EsteMes, FilaMes, Mejora, Mejoras, RECIENTES, Resumen,
};
use slint::{ModelRc, StyledText};

use crate::estado::App;
use crate::gastos_ui::{entero, modelo};
use crate::md::{self, Colores};
use crate::{CatMejUi, ConsejoUi, EsteMesUi, MejorasUi, SparkUi, Stat, VentanaPrincipal};

/// Alto de los mini-gráficos, en px (para la barra mínima de 2 px, como la web).
const ALTO_SPARK: f64 = 26.0;

/// `calendario`: los meses van del 1 al 1, y "Este mes" habla de fin de mes y no del sueldo (M-3).
pub fn pintar(ventana: &VentanaPrincipal, app: &App, r: &Resumen, b: &Balances, calendario: bool) {
    let c = Colores::de(ventana);
    let ocultar = app.ocultar;
    ventana.set_este_mes(este_mes(r, b, app.hoy, calendario, ocultar, &c));
    ventana.set_mejoras(mejoras(r, ocultar, &c));
}

/// Pesos con decimales (promedios), redondeados y tapados con "Ocultar importes".
fn pesos(x: f64, ocultar: bool) -> String {
    entero(a_centavos(x), ocultar)
}

/// Como `pctOf()` de la web: "23,5%" (hasta un decimal).
fn parte(x: f64) -> String {
    format!("{}%", dinero::numero(x * 100.0, 1))
}

/// "ene 2026".
fn ml(f: &FilaMes) -> String {
    f.mes.etiqueta(true)
}

fn dm(f: NaiveDate) -> String {
    fechas::dia_mes(f)
}

/// "a, b y c".
fn lista(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [uno] => uno.clone(),
        [resto @ .., ultimo] => format!("{} y {ultimo}", resto.join(", ")),
    }
}

fn stat(k: &str, v: String, s: String, rojo: bool, verde: bool) -> Stat {
    Stat {
        k: k.into(),
        v: v.into(),
        s: s.into(),
        rojo,
        verde,
        editable: false,
    }
}

fn textos(v: Vec<String>) -> ModelRc<StyledText> {
    modelo(v.iter().map(|s| md::texto(s)).collect())
}

/* ---------- Este mes ---------- */

fn este_mes(
    r: &Resumen,
    b: &Balances,
    hoy: NaiveDate,
    calendario: bool,
    ocultar: bool,
    c: &Colores,
) -> EsteMesUi {
    let Some(t) = gastos::este_mes(r, b, hoy) else {
        return EsteMesUi::default();
    };
    let m = |x: f64| pesos(x, ocultar);
    let p = |x: Pesos| entero(x, ocultar);
    let n = t.previos.len();

    let rango_previos = if n == 1 {
        ml(t.previos[0])
    } else {
        format!("{} a {}", ml(t.previos[n - 1]), ml(t.previos[0]))
    };
    let hasta = format!(
        "{}{}",
        if t.estimado { "cerca del " } else { "el " },
        dm(t.fin)
    );
    let sub = format!(
        "Mes de {}, desde el {}. Hoy es el día {}; {} {hasta} ({}).",
        t.mes.etiqueta(true),
        dm(t.desde),
        t.dia,
        if calendario {
            "el mes siguiente empieza"
        } else {
            "el próximo sueldo llegaría"
        },
        if t.faltan == 1 {
            "falta 1 día".to_string()
        } else {
            format!("faltan {} días", t.faltan)
        }
    );

    let tiene = t.tiene.en_pesos();
    let necesita_max = t.necesita_max.en_pesos();
    let (sobra, sobra_max) = (tiene - t.necesita, tiene - necesita_max);
    let (tiene_sub, tiene_tono) = if sobra < 0.0 {
        (format!("Faltan ≈ {} para un mes normal", m(-sobra)), 1)
    } else if sobra_max < 0.0 {
        (
            format!(
                "Alcanza para un mes normal (sobran ≈ {}); para ir con margen faltan ≈ {}",
                m(sobra),
                m(-sobra_max)
            ),
            0,
        )
    } else {
        (
            format!("Sobran ≈ {} (≈ {} aun con margen)", m(sobra), m(sobra_max)),
            2,
        )
    };
    let tiene_rojo = t.tiene < Pesos::CERO || tiene_tono == 1;

    let mut gastaste = String::new();
    if t.pendiente > Pesos::CERO {
        gastaste.push_str(&format!("Con {} pendientes. ", p(t.pendiente)));
    }
    gastaste.push_str(&format!("A esta altura, lo habitual es {}", m(t.ritmo)));
    let stats = vec![
        stat("Gastado", p(t.gastado), gastaste, false, false),
        stat(
            "Un mes normal",
            m(t.normal),
            format!(
                "Promedio de {rango_previos}{}",
                if n > 1 {
                    format!(" ({n} meses)")
                } else {
                    String::new()
                }
            ),
            false,
            false,
        ),
        stat(
            "Lo ideal en la cuenta",
            m(t.necesita),
            format!(
                "Para llegar al {} gastando como siempre · con margen: {}",
                dm(t.fin),
                p(t.necesita_max)
            ),
            false,
            false,
        ),
        stat(
            "Disponible",
            p(t.tiene),
            format!("Balance líquido. {tiene_sub}"),
            tiene_rojo,
            !tiene_rojo && tiene_tono == 2,
        ),
    ];

    // La barra: lo gastado + lo que suele faltar, contra un mes normal.
    let gastado = t.gastado.en_pesos();
    let proyectado = gastado + t.necesita;
    let hi = proyectado.max(t.normal).max(gastado + necesita_max);
    let hi = if hi > 0.0 { hi } else { 1.0 };
    let vs = if t.normal > 0.0 {
        proyectado / t.normal - 1.0
    } else {
        0.0
    };
    let mut proyeccion = format!(
        "Con el ritmo de siempre, el mes cierra en ≈ {}",
        md::negrita(&m(proyectado))
    );
    if t.normal > 0.0 {
        let tono = if vs > 0.05 {
            1
        } else if vs < -0.05 {
            2
        } else {
            3
        };
        proyeccion.push(' ');
        proyeccion.push_str(&md::color(
            c,
            tono,
            &format!("({} vs. un mes normal)", dinero::porcentaje(vs)),
        ));
    }
    proyeccion.push('.');

    EsteMesUi {
        ok: true,
        titulo: if calendario {
            "Este mes: cuánto hace falta para llegar a fin de mes"
        } else {
            "Este mes: cuánto hace falta para llegar al sueldo"
        }
        .into(),
        sub: sub.into(),
        stats: modelo(stats),
        gastado: (gastado / hi) as f32,
        falta: (t.necesita / hi) as f32,
        normal: (t.normal / hi) as f32,
        tip_gastado: format!("Gastado: {}", p(t.gastado)).into(),
        tip_falta: format!("Lo que suele faltar: {}", m(t.necesita)).into(),
        tip_normal: format!("Un mes normal: {}", m(t.normal)).into(),
        proyeccion: md::texto(&proyeccion),
        items: textos(de_donde_sale(&t, calendario, ocultar, c)),
        nota: format!(
            "Se compara con los últimos {}, en pesos de esos meses: con la inflación, lo que \
             falta puede ser algo más. \"Con margen\" es como el mes que más se gastó. Las \
             inversiones no se cuentan: si se piensa invertir antes {}, hay que sumarlo.",
            if n == 1 {
                "mes cerrado".to_string()
            } else {
                format!("{n} meses cerrados")
            },
            if calendario {
                "de fin de mes"
            } else {
                "del sueldo"
            }
        )
        .into(),
    }
}

/// De dónde sale "Lo ideal en la cuenta": el día a día, cada pago del mes y cuánto por día.
fn de_donde_sale(t: &EsteMes, calendario: bool, ocultar: bool, c: &Colores) -> Vec<String> {
    let m = |x: f64| md::esc(&pesos(x, ocultar));
    let p = |x: Pesos| md::esc(&entero(x, ocultar));
    let mut items = Vec::new();

    let mut dia_a_dia = format!(
        "{} · del día {} {} se suele gastar ≈ {} en todo lo que no son pagos del mes",
        md::negrita("Día a día"),
        t.dia,
        if calendario {
            "a fin de mes"
        } else {
            "al sueldo"
        },
        m(t.dia_a_dia.promedio)
    );
    if t.faltan > 0 {
        dia_a_dia.push_str(&format!(" (≈ {} por día)", m(t.por_dia_habitual)));
    }
    dia_a_dia.push_str(&format!(". En el mes que más, {}.", p(t.dia_a_dia.maximo)));
    items.push(dia_a_dia);

    for pago in &t.pagos {
        let ya = if pago.pagado > Pesos::CERO {
            format!("este mes ya se cargó {}", p(pago.pagado))
        } else {
            "este mes todavía no se cargó nada".to_string()
        };
        let falta = if pago.falta > 0.0 {
            format!("Faltarían ≈ {}.", m(pago.falta))
        } else if pago.falta_max > Pesos::CERO {
            format!(
                "No debería faltar nada (con margen, {}).",
                p(pago.falta_max)
            )
        } else {
            "No debería faltar nada.".to_string()
        };
        items.push(format!(
            "{} · {ya}; en un mes normal, {}. {falta}",
            md::negrita(gastos::etiqueta_categoria(pago.k)),
            m(pago.promedio)
        ));
    }

    let mut por_dia = format!("{} · con lo disponible", md::negrita("Por día"));
    if t.pagos_faltan > 0.0 {
        por_dia.push_str(&format!(
            ", después de apartar {} de pagos que faltan,",
            m(t.pagos_faltan)
        ));
    }
    let tono = i32::from(t.por_dia < t.por_dia_habitual);
    por_dia.push_str(&format!(
        " se puede gastar ≈ {} por día hasta el {} (lo habitual es ≈ {}).",
        md::negrita_color(c, tono, &pesos(t.por_dia, ocultar)),
        dm(t.fin),
        m(t.por_dia_habitual)
    ));
    items.push(por_dia);
    items
}

/* ---------- Mejoras ---------- */

fn mejoras(r: &Resumen, ocultar: bool, c: &Colores) -> MejorasUi {
    let a = match gastos::analizar(r) {
        Mejoras::Faltan { tiene, necesita } => {
            return MejorasUi {
                vacio: format!(
                    "Para comparar hacen falta al menos {necesita} meses cerrados con \
                     movimientos (hay {tiene}). Cuando haya más, aquí se va a ver dónde se \
                     pueden reducir gastos."
                )
                .into(),
                ..Default::default()
            };
        }
        Mejoras::Listo(a) => a,
    };
    let m = |x: f64| pesos(x, ocultar);
    let n = a.ventana.len();
    let base = a.base().len();
    let (primero, ultimo) = (ml(a.ventana[0]), ml(a.ventana[n - 1]));
    let referencia = if a.por_ingresos {
        "de lo cobrado"
    } else {
        "de los gastos"
    };

    let cambio = if a.promedio_base > 0.0 {
        format!(
            "{} vs. los {base} meses anteriores (en pesos, sin descontar la inflación)",
            dinero::porcentaje(a.promedio_reciente / a.promedio_base - 1.0)
        )
    } else {
        String::new()
    };
    let stats = vec![
        stat(
            "Gasto por mes",
            m(a.promedio),
            if a.liquidos > Pesos::CERO {
                format!(
                    "El {} de lo cobrado",
                    parte(a.gasto.en_pesos() / a.liquidos.en_pesos())
                )
            } else {
                format!("Promedio de {n} meses")
            },
            false,
            false,
        ),
        stat(
            "Últimos 3 meses",
            m(a.promedio_reciente),
            cambio,
            false,
            false,
        ),
        stat(
            "Ahorro",
            a.ahorro_reciente.map_or("—".to_string(), parte),
            match a.ahorro_reciente {
                None => "No hay ingresos cargados".to_string(),
                Some(_) => format!(
                    "De lo cobrado en los últimos 3 meses{}",
                    a.ahorro_base
                        .map_or(String::new(), |x| format!(" · antes {}", parte(x)))
                ),
            },
            a.ahorro_reciente.is_some_and(|x| x < 0.0),
            false,
        ),
        stat(
            "Meses con déficit",
            format!("{} de {n}", a.en_rojo.len()),
            "Meses en que se gastó más de lo que se cobró".to_string(),
            !a.en_rojo.is_empty(),
            false,
        ),
    ];

    let consejos: Vec<ConsejoUi> = a
        .consejos
        .iter()
        .map(|t| consejo(t, &a, r, referencia, ocultar))
        .collect();

    let mejoras: Vec<String> = a
        .mejoras
        .iter()
        .map(|b| match b {
            Mejora::Ahorro { antes, ahora } => format!(
                "{} · antes se ahorraba el {} de lo cobrado, ahora el {}.",
                md::negrita("Ahorro"),
                parte(*antes),
                parte(*ahora)
            ),
            Mejora::Categoria { k, ahorro } => {
                let (antes, ahora) = a.cat(k).map_or((0.0, 0.0), |c| (c.antes, c.ahora));
                format!(
                    "{} · antes se llevaba el {} {referencia}, ahora el {} {}.",
                    md::negrita(gastos::etiqueta_categoria(k)),
                    parte(antes),
                    parte(ahora),
                    md::color(c, 3, &format!("(≈ {} menos por mes)", m(*ahorro)))
                )
            }
        })
        .collect();

    // La tabla de categorías: en rojo las que subieron, en verde las que bajaron.
    let suben: HashSet<&str> = a
        .consejos
        .iter()
        .filter_map(|t| match t {
            Consejo::Sube { k, .. } => Some(*k),
            _ => None,
        })
        .collect();
    let bajan: HashSet<&str> = a
        .mejoras
        .iter()
        .filter_map(|b| match b {
            Mejora::Categoria { k, .. } => Some(*k),
            Mejora::Ahorro { .. } => None,
        })
        .collect();
    let cats = a
        .cats
        .iter()
        .map(|cat| CatMejUi {
            nombre: gastos::etiqueta_categoria(cat.k).into(),
            cantidad: format!(
                "{} {}",
                cat.cantidad,
                if cat.cantidad == 1 { "gasto" } else { "gastos" }
            )
            .into(),
            spark: spark(&a, &cat.serie, ocultar),
            total: entero(cat.total, ocultar).into(),
            promedio: m(cat.promedio).into(),
            parte: parte(if a.por_ingresos {
                cat.parte_ingresos
            } else {
                cat.parte_gastos
            })
            .into(),
            cambio: format!("{} → {}", parte(cat.antes), parte(cat.ahora)).into(),
            tono: if suben.contains(cat.k) {
                1
            } else if bajan.contains(cat.k) {
                2
            } else {
                0
            },
        })
        .collect();

    MejorasUi {
        ok: true,
        vacio: "".into(),
        rango: format!(
            "De {primero} a {ultimo} ({n} meses, sin contar el mes en curso). Los últimos 3 meses \
             se comparan con los {base} anteriores."
        )
        .into(),
        stats: modelo(stats),
        consejos: modelo(consejos),
        mejoras: textos(mejoras),
        cats_sub: format!(
            "Las barras son cada mes, de {primero} a {ultimo}; en azul, los últimos 3."
        )
        .into(),
        cats_ref: if a.por_ingresos {
            "% de lo cobrado"
        } else {
            "% de los gastos"
        }
        .into(),
        cats: modelo(cats),
    }
}

/// Las barras de los 12 meses de una categoría; los últimos 3 (los que se comparan) en azul.
fn spark(a: &Analisis, serie: &[Pesos], ocultar: bool) -> ModelRc<SparkUi> {
    let n = serie.len();
    let hi = serie.iter().map(|p| p.en_pesos()).fold(0.0, f64::max);
    let hi = if hi > 0.0 { hi } else { 1.0 };
    let barras = serie
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let hay = v > Pesos::CERO;
            let alto = if hay {
                (v.en_pesos() / hi * (ALTO_SPARK - 1.0)).max(2.0)
            } else {
                1.0
            };
            SparkUi {
                alto: (alto / ALTO_SPARK) as f32,
                tono: match (hay, i + RECIENTES >= n) {
                    (false, _) => 0,
                    (true, false) => 1,
                    (true, true) => 2,
                },
                tip: format!("{}: {}", ml(a.ventana[i]), entero(v, ocultar)).into(),
            }
        })
        .collect();
    modelo(barras)
}

/// Un consejo: etiqueta, título, explicación y (si se puede) cuánto ahorrarías por mes.
fn consejo(t: &Consejo, a: &Analisis, r: &Resumen, referencia: &str, ocultar: bool) -> ConsejoUi {
    let m = |x: f64| pesos(x, ocultar);
    let p = |x: Pesos| entero(x, ocultar);
    let etiqueta_cat = |k: &str| gastos::etiqueta_categoria(k).to_string();
    let gana = |k: &str, impacto: f64| (k.to_string(), format!("≈ {}", m(impacto)));
    let sin_spark = || modelo(vec![]);

    let (tono, etiqueta, titulo, cuerpo, spark_ui, (gana_k, gana_v)) = match t {
        Consejo::Sube { k, impacto } => {
            let cat = a
                .cat(k)
                .expect("el consejo viene de una categoría del análisis");
            let mut cuerpo = format!(
                "En los últimos 3 meses se llevó el {} {referencia}; en los {} meses anteriores, el {}.",
                parte(cat.ahora),
                a.base().len(),
                parte(cat.antes)
            );
            let (mes, v, peso) = cat.pico_reciente;
            if peso >= 0.5 {
                cuerpo.push_str(&format!(
                    " Sobre todo en {} ({}).",
                    mes.etiqueta(true),
                    p(v)
                ));
            }
            (
                4,
                "Subió",
                format!("{} está subiendo", etiqueta_cat(k)),
                cuerpo,
                spark(a, &cat.serie, ocultar),
                gana("Volviendo a lo de antes", *impacto),
            )
        }
        Consejo::Ahorro {
            impacto,
            antes,
            ahora,
        } => (
            4,
            "Ahorro",
            "El ahorro bajó".to_string(),
            format!(
                "En los últimos 3 meses se ahorró el {} de lo cobrado; antes, el {}.",
                parte(*ahora),
                parte(*antes)
            ),
            sin_spark(),
            gana("Volviendo a lo de antes", *impacto),
        ),
        Consejo::Chicos {
            impacto,
            cantidad,
            total,
            por_mes,
            limite,
            top,
        } => {
            let top: Vec<String> = top.iter().map(|k| etiqueta_cat(k)).collect();
            (
                4,
                "Gastos chicos",
                "Gastos chicos que suman".to_string(),
                format!(
                    "{cantidad} gastos de menos de {} (sobre todo en {}) suman {} en {} meses: \
                     {} por mes. Por separado pasan desapercibidos.",
                    m(*limite),
                    lista(&top),
                    p(*total),
                    a.ventana.len(),
                    m(*por_mes)
                ),
                sin_spark(),
                gana("Recortando un tercio", *impacto),
            )
        }
        Consejo::EnRojo { meses } => {
            let textos: Vec<String> = meses
                .iter()
                .filter_map(|mes| r.fila(*mes))
                .map(|f| {
                    format!(
                        "{} (gastado {}, cobrado {})",
                        ml(f),
                        p(f.gasto),
                        p(f.liquidos)
                    )
                })
                .collect();
            (
                2,
                "Déficit",
                if meses.len() == 1 {
                    "En 1 mes se gastó más de lo que se cobró".to_string()
                } else {
                    format!("En {} meses se gastó más de lo que se cobró", meses.len())
                },
                format!("{}.", lista(&textos)),
                sin_spark(),
                (String::new(), String::new()),
            )
        }
        Consejo::DeGolpe { cats, por_mes } => {
            let textos: Vec<String> = cats
                .iter()
                .filter_map(|k| a.cat(k))
                .map(|cat| {
                    format!(
                        "{} ({}: {})",
                        etiqueta_cat(cat.k),
                        cat.pico.0.etiqueta(true),
                        p(cat.pico.1)
                    )
                })
                .collect();
            (
                0,
                "Extraordinario",
                "Gastos extraordinarios".to_string(),
                format!(
                    "{}{} con más de 3 veces lo normal. Apartar unos {} por mes (su promedio) \
                     ayuda a cubrir un mes así.",
                    lista(&textos),
                    if cats.len() == 1 {
                        " tuvo un mes"
                    } else {
                        " tuvieron meses"
                    },
                    m(*por_mes)
                ),
                sin_spark(),
                (String::new(), String::new()),
            )
        }
        Consejo::Tarjetas { parte: p_tarjetas } => (
            0,
            "Tarjetas",
            format!(
                "El {}% de los gastos son pagos de tarjeta",
                (p_tarjetas * 100.0).round() as i64
            ),
            "Ahí no se ve en qué se gastó: puede esconder comida, compras o suscripciones. Al \
             cargar las compras de la tarjeta con su categoría, en vez del pago total, este \
             análisis va a ser mucho más preciso."
                .to_string(),
            sin_spark(),
            (String::new(), String::new()),
        ),
    };
    ConsejoUi {
        etiqueta: etiqueta.into(),
        tono,
        titulo: titulo.into(),
        cuerpo: cuerpo.into(),
        spark: spark_ui,
        gana_k: gana_k.into(),
        gana_v: gana_v.into(),
    }
}
