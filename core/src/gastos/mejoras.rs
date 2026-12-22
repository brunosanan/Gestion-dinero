//! Pestaña Mejoras: en qué estás gastando de más en los últimos 12 meses.
//! Portado de `analyze()` de `web-legacy/js/model/mejoras.js`.
//!
//! Se miran los últimos 12 meses cerrados del resumen (de sueldo a sueldo, sin el mes en curso,
//! incluidos los meses sin gastos) y se comparan los últimos 3 con los anteriores. Las
//! comparaciones usan el PORCENTAJE DE LO QUE COBRÁS (sueldo, ganancias y otros ingresos) que se
//! fue en cada categoría, no los pesos: así la inflación no hace parecer que todo sube. Si en
//! alguno de los dos tramos no hay ingresos cargados, se compara contra el total de gastos.
//! Los montos de "cuánto ahorrarías" son por mes, a valores de hoy.

use super::meses::{FilaMes, Resumen};
use super::periodos::Mes;
use crate::dinero::Pesos;

/// Cuántos meses cerrados se miran.
pub const VENTANA: usize = 12;
/// Cuántos de esos (los últimos) se comparan con los anteriores.
pub const RECIENTES: usize = 3;
/// Lo que se paga sin elegir en el momento: no cuenta como "gasto chico".
const NO_CHICOS: [&str; 3] = ["tarjetas", "deudas", "casa"];
/// Una categoría "subió" si ahora se lleva al menos 1,5 puntos más de lo que cobrás y un 25% más que antes.
const SUBE_PUNTOS: f64 = 0.015;
const SUBE_PROPORCION: f64 = 1.25;

/// El resultado de la pestaña: el análisis, o cuántos meses faltan para poder hacerlo.
#[derive(Clone, Debug)]
pub enum Mejoras<'r> {
    Faltan { tiene: usize, necesita: usize },
    Listo(Analisis<'r>),
}

/// Una categoría en los 12 meses.
#[derive(Clone, Debug, PartialEq)]
pub struct CatAnalisis<'r> {
    pub k: &'r str,
    /// Lo gastado cada mes de la ventana, del más viejo al más nuevo.
    pub serie: Vec<Pesos>,
    pub total: Pesos,
    /// Promedio por mes (en pesos).
    pub promedio: f64,
    /// Parte del total de gastos.
    pub parte_gastos: f64,
    /// Parte de lo cobrado.
    pub parte_ingresos: f64,
    /// Parte de lo cobrado (o de los gastos) antes y en los últimos 3 meses.
    pub antes: f64,
    pub ahora: f64,
    pub promedio_reciente: f64,
    pub promedio_base: f64,
    /// Cuántos gastos tuvo en la ventana.
    pub cantidad: usize,
    /// El mes que más se gastó (el primero, si hay empate).
    pub pico: (Mes, Pesos),
    /// El mes que más pesó de los últimos 3 y qué parte de esos 3 meses fue,
    /// por si una sola compra explica la suba.
    pub pico_reciente: (Mes, Pesos, f64),
}

/// Un consejo. Los que tienen `impacto` dicen cuánto ahorrarías por mes (en pesos).
#[derive(Clone, Debug, PartialEq)]
pub enum Consejo<'r> {
    /// Una categoría se lleva cada vez más de lo que cobrás.
    Sube { k: &'r str, impacto: f64 },
    /// Ahorrás menos que antes (`antes` y `ahora` son la parte de lo cobrado que quedó).
    Ahorro {
        impacto: f64,
        antes: f64,
        ahora: f64,
    },
    /// Gastos chicos (menos del 2% de lo que cobrás por mes) que suman.
    Chicos {
        impacto: f64,
        cantidad: usize,
        total: Pesos,
        por_mes: f64,
        limite: f64,
        /// Las 3 categorías con más gastos chicos.
        top: Vec<&'r str>,
    },
    /// Meses en que los gastos superaron lo que cobraste.
    EnRojo { meses: Vec<Mes> },
    /// Categorías con un mes de 3 veces lo normal (conviene apartar un poco todos los meses).
    DeGolpe { cats: Vec<&'r str>, por_mes: f64 },
    /// Los pagos de tarjeta son una parte grande de los gastos y esconden en qué se gastó.
    Tarjetas { parte: f64 },
}

impl Consejo<'_> {
    pub fn impacto(&self) -> f64 {
        match self {
            Consejo::Sube { impacto, .. }
            | Consejo::Ahorro { impacto, .. }
            | Consejo::Chicos { impacto, .. } => *impacto,
            _ => 0.0,
        }
    }

    /// Primero lo que más plata te ahorraría por mes; después los avisos sin monto.
    fn orden(&self) -> u8 {
        match self {
            Consejo::Sube { .. } | Consejo::Ahorro { .. } | Consejo::Chicos { .. } => 0,
            Consejo::EnRojo { .. } => 1,
            Consejo::DeGolpe { .. } => 2,
            Consejo::Tarjetas { .. } => 3,
        }
    }
}

/// Algo que mejoró.
#[derive(Clone, Debug, PartialEq)]
pub enum Mejora<'r> {
    /// Una categoría se lleva menos que antes; `ahorro` es cuánto menos por mes (en pesos).
    Categoria { k: &'r str, ahorro: f64 },
    /// Te queda una parte mayor de lo que cobrás.
    Ahorro { antes: f64, ahora: f64 },
}

impl Mejora<'_> {
    fn ahorro(&self) -> f64 {
        match self {
            Mejora::Categoria { ahorro, .. } => *ahorro,
            Mejora::Ahorro { .. } => 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Analisis<'r> {
    /// Los meses cerrados que se miran, del más viejo al más nuevo.
    pub ventana: Vec<&'r FilaMes<'r>>,
    /// `true` si se compara contra lo cobrado; `false` si contra el total de gastos.
    pub por_ingresos: bool,
    pub gasto: Pesos,
    pub liquidos: Pesos,
    pub promedio: f64,
    pub promedio_reciente: f64,
    pub promedio_base: f64,
    /// Qué parte de lo cobrado quedó después de los gastos (`None` si no hubo ingresos).
    pub ahorro: Option<f64>,
    pub ahorro_reciente: Option<f64>,
    pub ahorro_base: Option<f64>,
    /// Meses en que se gastó más de lo que se cobró.
    pub en_rojo: Vec<&'r FilaMes<'r>>,
    /// Las categorías, de la que más se llevó a la que menos.
    pub cats: Vec<CatAnalisis<'r>>,
    pub consejos: Vec<Consejo<'r>>,
    pub mejoras: Vec<Mejora<'r>>,
}

impl<'r> Analisis<'r> {
    /// Los últimos 3 meses.
    pub fn recientes(&self) -> &[&'r FilaMes<'r>] {
        &self.ventana[self.ventana.len() - RECIENTES..]
    }

    /// Los meses anteriores a esos 3.
    pub fn base(&self) -> &[&'r FilaMes<'r>] {
        &self.ventana[..self.ventana.len() - RECIENTES]
    }

    pub fn cat(&self, k: &str) -> Option<&CatAnalisis<'r>> {
        self.cats.iter().find(|c| c.k == k)
    }
}

fn suma(filas: &[&FilaMes], f: impl Fn(&FilaMes) -> Pesos) -> Pesos {
    filas.iter().map(|r| f(r)).sum()
}

/// `x / total`, o 0 si el total no es positivo.
fn parte(x: Pesos, total: Pesos) -> f64 {
    if total > Pesos::CERO {
        x.en_pesos() / total.en_pesos()
    } else {
        0.0
    }
}

/// La posición del mayor valor (la primera, si hay empate).
fn pos_max(v: &[Pesos]) -> usize {
    (0..v.len()).fold(0, |mejor, i| if v[i] > v[mejor] { i } else { mejor })
}

pub fn analizar<'r>(resumen: &'r Resumen<'r>) -> Mejoras<'r> {
    let mut ventana: Vec<&'r FilaMes<'r>> = resumen
        .meses
        .iter()
        .filter(|f| f.mes < resumen.actual)
        .take(VENTANA)
        .collect();
    ventana.reverse();
    if ventana.len() < RECIENTES + 1 {
        return Mejoras::Faltan {
            tiene: ventana.len(),
            necesita: RECIENTES + 1,
        };
    }
    let n = ventana.len();
    let nf = n as f64;
    let (base, recientes) = ventana.split_at(n - RECIENTES);
    let (nb, nr) = (base.len() as f64, recientes.len() as f64);
    let gasto_de = |f: &FilaMes| f.gasto;
    let liquidos_de = |f: &FilaMes| f.liquidos;

    let gasto = suma(&ventana, gasto_de);
    let liquidos = suma(&ventana, liquidos_de);
    let (g_r, g_b) = (suma(recientes, gasto_de), suma(base, gasto_de));
    let (l_r, l_b) = (suma(recientes, liquidos_de), suma(base, liquidos_de));
    // Contra qué se compara: lo cobrado; si en algún tramo no hay ingresos cargados, el total de gastos.
    let por_ingresos = l_r > Pesos::CERO && l_b > Pesos::CERO;
    let (ref_r, ref_b) = if por_ingresos { (l_r, l_b) } else { (g_r, g_b) };
    let ingreso_reciente = ref_r.en_pesos() / nr;

    // Categorías, en el orden en que aparecen, y después de la que más se llevó a la que menos.
    let mut claves: Vec<&'r str> = Vec::new();
    for f in &ventana {
        for &(k, _) in &f.cats {
            if !claves.contains(&k) {
                claves.push(k);
            }
        }
    }
    let mut cats: Vec<CatAnalisis<'r>> = claves
        .into_iter()
        .map(|k| {
            let serie: Vec<Pesos> = ventana.iter().map(|f| f.cat(k)).collect();
            let total: Pesos = serie.iter().copied().sum();
            let c_r: Pesos = serie[n - RECIENTES..].iter().copied().sum();
            let c_b: Pesos = serie[..n - RECIENTES].iter().copied().sum();
            let pico = pos_max(&serie);
            let rs = &serie[n - RECIENTES..];
            let top = pos_max(rs);
            CatAnalisis {
                k,
                total,
                promedio: total.en_pesos() / nf,
                parte_gastos: parte(total, gasto),
                parte_ingresos: parte(total, liquidos),
                antes: parte(c_b, ref_b),
                ahora: parte(c_r, ref_r),
                promedio_reciente: c_r.en_pesos() / nr,
                promedio_base: c_b.en_pesos() / nb,
                cantidad: ventana
                    .iter()
                    .map(|f| f.gastos.iter().filter(|m| m.cat_o_vacia() == k).count())
                    .sum(),
                pico: (ventana[pico].mes, serie[pico]),
                pico_reciente: (recientes[top].mes, rs[top], parte(rs[top], c_r)),
                serie,
            }
        })
        .collect();
    cats.sort_by_key(|c| std::cmp::Reverse(c.total));

    let mut consejos = Vec::new();
    let mut mejoras = Vec::new();
    let ingreso_mensual = liquidos.en_pesos() / nf;

    // 1) Categorías que se llevan cada vez más de lo que cobrás.
    for c in &cats {
        if c.k == "tarjetas" {
            continue;
        }
        let dif = c.ahora - c.antes;
        if dif >= SUBE_PUNTOS && c.ahora >= c.antes * SUBE_PROPORCION {
            consejos.push(Consejo::Sube {
                k: c.k,
                impacto: dif * ingreso_reciente,
            });
        } else if -dif >= SUBE_PUNTOS && c.ahora <= c.antes / SUBE_PROPORCION {
            mejoras.push(Mejora::Categoria {
                k: c.k,
                ahorro: -dif * ingreso_reciente,
            });
        }
    }
    let suben: Vec<&str> = consejos
        .iter()
        .filter_map(|t| match t {
            Consejo::Sube { k, .. } => Some(*k),
            _ => None,
        })
        .collect();

    // 2) Ahorrás menos que antes (o más: va a lo que mejoraste).
    let ahorro_de =
        |g: Pesos, l: Pesos| (l > Pesos::CERO).then(|| 1.0 - g.en_pesos() / l.en_pesos());
    let ahorro_reciente = ahorro_de(g_r, l_r);
    let ahorro_base = ahorro_de(g_b, l_b);
    if let (Some(ahora), Some(antes)) = (ahorro_reciente, ahorro_base) {
        if antes - ahora >= 0.05 {
            consejos.push(Consejo::Ahorro {
                impacto: (antes - ahora) * l_r.en_pesos() / nr,
                antes,
                ahora,
            });
        } else if ahora - antes >= 0.05 {
            mejoras.push(Mejora::Ahorro { antes, ahora });
        }
    }

    // 3) Gastos chicos que suman: los de menos del 2% de lo que cobrás por mes.
    if ingreso_mensual > 0.0 {
        let limite = ingreso_mensual * 0.02;
        let mut cantidad = 0;
        let mut total = Pesos::CERO;
        let mut por_cat: Vec<(&str, Pesos)> = Vec::new();
        for f in &ventana {
            for m in &f.gastos {
                let k = m.cat_o_vacia();
                if NO_CHICOS.contains(&k) || m.monto.en_pesos() >= limite {
                    continue;
                }
                cantidad += 1;
                total += m.monto;
                match por_cat.iter_mut().find(|(c, _)| *c == k) {
                    Some((_, v)) => *v += m.monto,
                    None => por_cat.push((k, m.monto)),
                }
            }
        }
        let por_mes = total.en_pesos() / nf;
        if cantidad >= n * 3 && por_mes >= ingreso_mensual * 0.03 {
            por_cat.sort_by_key(|c| std::cmp::Reverse(c.1));
            consejos.push(Consejo::Chicos {
                impacto: por_mes / 3.0,
                cantidad,
                total,
                por_mes,
                limite,
                top: por_cat.iter().take(3).map(|&(k, _)| k).collect(),
            });
        }
    }

    // 4) Meses en que los gastos superaron lo que cobraste.
    let en_rojo: Vec<&'r FilaMes<'r>> = ventana
        .iter()
        .copied()
        .filter(|f| f.liquidos > Pesos::CERO && f.gasto > f.liquidos)
        .collect();
    if !en_rojo.is_empty() {
        consejos.push(Consejo::EnRojo {
            meses: en_rojo.iter().map(|f| f.mes).collect(),
        });
    }

    // 5) Gastos que llegan de golpe: un mes con 3 veces lo normal.
    let de_golpe: Vec<&CatAnalisis> = cats
        .iter()
        .filter(|c| {
            c.k != "tarjetas"
                && c.k != "deudas"
                && !suben.contains(&c.k)
                && c.pico.1.en_pesos() >= c.promedio * 3.0
                && c.pico.1.en_pesos() >= ingreso_mensual * 0.1
        })
        .collect();
    if !de_golpe.is_empty() {
        consejos.push(Consejo::DeGolpe {
            cats: de_golpe.iter().map(|c| c.k).collect(),
            por_mes: de_golpe.iter().map(|c| c.promedio).sum(),
        });
    }

    // 6) Pagos de tarjeta: esconden en qué se gastó.
    if let Some(tj) = cats.iter().find(|c| c.k == "tarjetas")
        && tj.parte_gastos >= 0.2
    {
        consejos.push(Consejo::Tarjetas {
            parte: tj.parte_gastos,
        });
    }

    // Ordenamientos estables, como en la web: a igualdad queda el orden en que se agregaron.
    consejos.sort_by(|a, b| {
        a.orden().cmp(&b.orden()).then(
            b.impacto()
                .partial_cmp(&a.impacto())
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    mejoras.sort_by(|a, b| {
        b.ahorro()
            .partial_cmp(&a.ahorro())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Mejoras::Listo(Analisis {
        por_ingresos,
        gasto,
        liquidos,
        promedio: gasto.en_pesos() / nf,
        promedio_reciente: g_r.en_pesos() / nr,
        promedio_base: g_b.en_pesos() / nb,
        ahorro: ahorro_de(gasto, liquidos),
        ahorro_reciente,
        ahorro_base,
        en_rojo,
        cats,
        consejos,
        mejoras,
        ventana,
    })
}
