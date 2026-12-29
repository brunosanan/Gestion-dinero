//! "¿Qué compro este mes?": reparte un monto en pesos entre los activos para acercarse a los
//! objetivos de la cartera. Primero los mínimos obligatorios; nunca sugiere vender
//! (`web-legacy/js/model/plan.js`).

use super::cartera::{IBIT, ViaBtc};
use super::precios::{Cotizacion, Mercado};
use super::total::Total;
use crate::dinero::{a_centavos, numero};

/// Objetivos de la planilla de Excel, para cargarlos con un clic.
pub const OBJETIVOS_EXCEL: [(&str, f64); 5] = [
    ("SPY", 60.0),
    ("QQQ", 20.0),
    ("BTC", 13.0),
    ("GLD", 4.5),
    ("SLV", 2.5),
];

/// Nombre de un grupo: "BTC" es Bitcoin directo + IBIT.
pub fn nombre_grupo(k: &str) -> String {
    if k == "BTC" {
        "Bitcoin (BTC + IBIT)".into()
    } else {
        k.into()
    }
}

/// Valor de hoy por grupo (dólares CCL), con BTC = Bitcoin directo + IBIT.
#[derive(Debug, Clone, PartialEq)]
pub struct Grupos {
    /// En el orden en que aparecen.
    pub vals: Vec<(String, f64)>,
    /// Los grupos con valor y los que tienen objetivo, de mayor a menor valor.
    pub keys: Vec<String>,
}

impl Grupos {
    pub fn valor(&self, k: &str) -> f64 {
        self.vals.iter().find(|v| v.0 == k).map_or(0.0, |v| v.1)
    }
}

/// `planGroups()`.
pub fn grupos(t: &Total, objetivos: &[(String, f64)]) -> Grupos {
    let mut vals: Vec<(String, f64)> = Vec::new();
    for i in &t.items {
        let g = if i.key == IBIT { "BTC" } else { i.key.as_str() };
        match vals.iter_mut().find(|v| v.0 == g) {
            Some(v) => v.1 += i.usd,
            None => vals.push((g.to_string(), i.usd)),
        }
    }
    let mut keys: Vec<String> = vals.iter().map(|v| v.0.clone()).collect();
    for (k, _) in objetivos {
        if !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    let g = Grupos {
        vals,
        keys: Vec::new(),
    };
    keys.sort_by(|a, b| g.valor(b).total_cmp(&g.valor(a)));
    Grupos { keys, ..g }
}

/// Por qué no se puede calcular la compra.
#[derive(Debug, Clone, PartialEq)]
pub enum ErrorPlan {
    /// Los objetivos no suman 100.
    Objetivos {
        suman: f64,
    },
    SinObjetivos,
    SinMonto,
    /// Falta el CCL de hoy o el precio de algo que tenés.
    FaltanPrecios(Vec<String>),
    /// Falta el precio de hoy de algo con objetivo.
    FaltaPrecio(Vec<String>),
    /// Los mínimos cuestan más que el monto.
    Minimos {
        pesos: f64,
    },
}

impl ErrorPlan {
    /// El texto de la web.
    pub fn texto(&self) -> String {
        match self {
            ErrorPlan::Objetivos { suman } => format!(
                "Los objetivos tienen que sumar 100% (ahora suman {}%).",
                numero(*suman, 2)
            ),
            ErrorPlan::SinObjetivos => "Cargar los objetivos para ver qué comprar.".into(),
            ErrorPlan::SinMonto => "Ingresar cuántos pesos se van a invertir.".into(),
            ErrorPlan::FaltanPrecios(f) => format!(
                "Faltan precios de hoy{}. Presionar Actualizar precios.",
                if f.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", f.join(", "))
                }
            ),
            ErrorPlan::FaltaPrecio(f) => format!("Falta el precio de hoy de {}.", f.join(", ")),
            ErrorPlan::Minimos { pesos } => format!(
                "Los mínimos suman {}, más de lo que se va a invertir. Reducirlos o aumentar el importe.",
                a_centavos(pesos.round()).fmt_entero()
            ),
        }
    }
}

/// Qué comprar de un grupo.
#[derive(Debug, Clone, PartialEq)]
pub struct Compra {
    pub k: String,
    pub pesos: f64,
    /// Qué parte de la cartera queda después de comprar.
    pub despues: f64,
    /// Unidades de CEDEAR; `None` para BTC directo (se compra en pesos).
    pub unidades: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// De mayor a menor monto.
    pub filas: Vec<Compra>,
    pub usado: f64,
    pub sobra: f64,
    pub ccl: Cotizacion,
}

fn de(v: &[(String, f64)], k: &str) -> Option<f64> {
    v.iter().find(|p| p.0 == k).map(|p| p.1)
}

/// Calcula la compra (`computePlan()`). `objetivos` en %, `minimos` en nominales (o pesos para BTC
/// directo), `ars` el monto a invertir.
pub fn calcular(
    g: &Grupos,
    t: &Total,
    m: &Mercado,
    objetivos: &[(String, f64)],
    minimos: &[(String, f64)],
    ars: f64,
    via: ViaBtc,
) -> Result<Plan, ErrorPlan> {
    let suma = objetivos.iter().fold(0.0, |a, x| a + x.1);
    if (suma - 100.0).abs() > 0.01 {
        return Err(if suma != 0.0 {
            ErrorPlan::Objetivos { suman: suma }
        } else {
            ErrorPlan::SinObjetivos
        });
    }
    if ars.is_nan() || ars <= 0.0 {
        return Err(ErrorPlan::SinMonto);
    }
    let ccl = match &t.ccl {
        Some(c) if t.faltan.is_empty() => c.clone(),
        _ => return Err(ErrorPlan::FaltanPrecios(t.faltan.clone())),
    };
    let cv = ccl.v;
    let keys: Vec<&str> = objetivos.iter().map(|x| x.0.as_str()).collect();
    let tg = |k: &str| de(objetivos, k).unwrap_or(0.0);
    // Precio de compra en pesos de cada grupo; BTC directo no tiene unidad (se compra fraccionado).
    let mut unidad: Vec<(String, f64)> = Vec::new();
    let mut sin_precio = Vec::new();
    for &k in &keys {
        if k == "BTC" && via == ViaBtc::Btc {
            continue;
        }
        let t = if k == "BTC" { IBIT } else { k };
        match m.precio_hoy(t) {
            Some(px) => unidad.push((k.to_string(), px.v)),
            None => sin_precio.push(t.to_string()),
        }
    }
    if !sin_precio.is_empty() {
        return Err(ErrorPlan::FaltaPrecio(sin_precio));
    }
    let u = |k: &str| de(&unidad, k);

    // 0) Primero los mínimos obligatorios (nominales, o pesos para BTC directo).
    let mut min_compra: Vec<f64> = Vec::new();
    let mut min_ars = 0.0;
    for &k in &keys {
        let mn = de(minimos, k).unwrap_or(0.0);
        let q = if u(k).is_some() {
            mn.ceil()
        } else {
            mn.round()
        };
        min_compra.push(q);
        min_ars += match u(k) {
            Some(p) => q * p,
            None => q,
        };
    }
    if min_ars > ars {
        return Err(ErrorPlan::Minimos { pesos: min_ars });
    }
    let pesos_de = |k: &str, q: f64| u(k).map_or(q, |p| q * p);

    // 1) El resto se reparte en dólares: primero a lo que más lejos quedó de su objetivo.
    let base: Vec<f64> = keys
        .iter()
        .zip(&min_compra)
        .map(|(&k, &q)| g.valor(k) + pesos_de(k, q) / cv)
        .collect();
    let a = (ars - min_ars) / cv;
    let total = t.valor + ars / cv;
    let falta: Vec<f64> = keys
        .iter()
        .zip(&base)
        .map(|(&k, &b)| (total * tg(k) / 100.0 - b).max(0.0))
        .collect();
    let suma_falta = falta.iter().fold(0.0, |x, y| x + y);
    let reparto: Vec<f64> = keys
        .iter()
        .zip(&falta)
        .map(|(&k, &f)| {
            if suma_falta >= a {
                if suma_falta > 0.0 {
                    a * f / suma_falta
                } else {
                    0.0
                }
            } else {
                f + (a - suma_falta) * tg(k) / 100.0
            }
        })
        .collect();

    // 2) A unidades enteras de CEDEAR; lo que sobra va de a uno a lo que más le falta.
    let mut compra: Vec<f64> = Vec::new();
    let mut gastado = min_ars;
    for (i, &k) in keys.iter().enumerate() {
        match u(k) {
            Some(p) => {
                let n = (reparto[i] * cv / p).floor();
                compra.push(min_compra[i] + n);
                gastado += n * p;
            }
            None => {
                let p2 = (reparto[i] * cv).floor();
                compra.push(min_compra[i] + p2);
                gastado += p2;
            }
        }
    }
    let mut sobra = ars - gastado;
    for _ in 0..2000 {
        let mut mejor: Option<usize> = None;
        let mut mejor_falta = f64::NEG_INFINITY;
        for (i, &k) in keys.iter().enumerate() {
            let Some(p) = u(k).filter(|p| *p <= sobra) else {
                continue;
            };
            let falta = total * tg(k) / 100.0 - (g.valor(k) + compra[i] * p / cv);
            if falta > mejor_falta {
                mejor_falta = falta;
                mejor = Some(i);
            }
        }
        let Some(i) = mejor else { break };
        compra[i] += 1.0;
        sobra -= u(keys[i]).expect("tiene precio");
    }
    // BTC directo se lleva lo que sobra.
    if via == ViaBtc::Btc
        && sobra > 0.0
        && let Some(i) = keys.iter().position(|k| *k == "BTC")
    {
        compra[i] += sobra.floor();
        sobra -= sobra.floor();
    }
    let mut filas: Vec<Compra> = keys
        .iter()
        .enumerate()
        .map(|(i, &k)| {
            let pesos = pesos_de(k, compra[i]);
            Compra {
                k: k.to_string(),
                pesos,
                despues: (g.valor(k) + pesos / cv) / total,
                unidades: u(k).map(|_| compra[i]),
            }
        })
        .collect();
    filas.sort_by(|a, b| b.pesos.total_cmp(&a.pesos));
    Ok(Plan {
        filas,
        usado: ars - sobra,
        sobra,
        ccl,
    })
}
