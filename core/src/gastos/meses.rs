//! Totales de cada mes del resumen, el detalle de un mes y el gráfico de barras.
//! Portado de `byMonth()` (`web-legacy/js/model/gastos.js`) y de las cuentas de `monthDetail()`,
//! `catRows()` y `paintChart()` (`web-legacy/js/views/gastos.js`).
//!
//! Los montos se suman en centavos exactos; los promedios y porcentajes son `f64` (en pesos y en
//! fracción de 1) y se redondean recién al mostrarlos (decisión F2-2).

use std::collections::BTreeMap;

use chrono::NaiveDate;

use super::periodos::{Mes, Periodos};
use super::{Kind, Movimiento, Movimientos, Pozo};
use crate::dinero::Pesos;
use crate::fechas::entre;

/// Con cuántos meses anteriores se compara el detalle de un mes.
pub const MESES_PROMEDIO: usize = 6;

/// Los totales de un mes del resumen.
#[derive(Clone, Debug)]
pub struct FilaMes<'a> {
    pub mes: Mes,
    pub desde: NaiveDate,
    /// `None` si es el último mes de sueldo, que sigue abierto.
    pub hasta: Option<NaiveDate>,
    /// `false` si es un mes de calendario (antes del primer sueldo).
    pub de_sueldo: bool,
    pub ingresos: Pesos,
    pub egresos: Pesos,
    pub balance: Pesos,
    /// Egresos de cada tipo.
    pub gasto: Pesos,
    pub inversion: Pesos,
    pub impuesto: Pesos,
    /// Ingresos líquidos sin los rescates: lo que se cobró (sueldo, ganancias y otros).
    pub liquidos: Pesos,
    /// Gastos por categoría (`""` = sin categoría), en el orden en que aparecen.
    pub cats: Vec<(&'a str, Pesos)>,
    /// Los egresos de tipo Gasto, en el orden de la lista.
    pub gastos: Vec<&'a Movimiento>,
}

impl<'a> FilaMes<'a> {
    fn nueva(mes: Mes) -> FilaMes<'a> {
        FilaMes {
            mes,
            desde: mes.primer_dia(),
            hasta: None,
            de_sueldo: false,
            ingresos: Pesos::CERO,
            egresos: Pesos::CERO,
            balance: Pesos::CERO,
            gasto: Pesos::CERO,
            inversion: Pesos::CERO,
            impuesto: Pesos::CERO,
            liquidos: Pesos::CERO,
            cats: Vec::new(),
            gastos: Vec::new(),
        }
    }

    /// Lo gastado en una categoría (cero si no hay nada).
    pub fn cat(&self, k: &str) -> Pesos {
        self.cats
            .iter()
            .find(|(c, _)| *c == k)
            .map_or(Pesos::CERO, |(_, v)| *v)
    }

    fn sumar_cat(&mut self, k: &'a str, monto: Pesos) {
        match self.cats.iter_mut().find(|(c, _)| *c == k) {
            Some((_, v)) => *v += monto,
            None => self.cats.push((k, monto)),
        }
    }
}

/// Todos los meses del resumen.
#[derive(Clone, Debug)]
pub struct Resumen<'a> {
    pub periodos: Periodos,
    /// Del más nuevo al más viejo. Están todos los meses desde el primer movimiento hasta el
    /// actual, aunque no tengan nada (y los meses futuros que abre un sueldo con fecha futura).
    pub meses: Vec<FilaMes<'a>>,
    /// El mes en curso (el de hoy).
    pub actual: Mes,
}

/// Una categoría en el detalle de un mes.
#[derive(Clone, Debug, PartialEq)]
pub struct CatDelMes<'a> {
    pub k: &'a str,
    pub monto: Pesos,
    /// Promedio en los meses anteriores (en pesos).
    pub promedio: f64,
    /// Cuántos gastos de esa categoría hay en el mes.
    pub cantidad: usize,
}

/// Los números del detalle de un mes.
#[derive(Clone, Debug)]
pub struct DetalleMes<'a> {
    /// Los meses con que se compara (hasta 6 anteriores), del más nuevo al más viejo.
    pub previos: Vec<Mes>,
    /// Gasto promedio de esos meses (en pesos), 0 si no hay.
    pub promedio_gasto: f64,
    /// Días del mes: hasta su último día, o en el mes en curso hasta hoy (o hasta el último pendiente).
    pub dias: i64,
    /// Hasta qué día se cuentan esos días.
    pub hasta: NaiveDate,
    /// Gasto por día (en pesos).
    pub por_dia: f64,
    /// Qué parte de lo cobrado quedó después de los gastos; `None` si no hubo ingresos.
    pub te_quedo: Option<f64>,
    /// Los 5 gastos más grandes.
    pub mas_grandes: Vec<&'a Movimiento>,
    /// Las categorías, de la que más se gastó a la que menos.
    pub cats: Vec<CatDelMes<'a>>,
}

/// Gastos de cada mes (enero a diciembre) del año en curso y del anterior.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grafico {
    pub anio: i32,
    pub este: [Pesos; 12],
    pub anterior: [Pesos; 12],
}

impl<'a> Resumen<'a> {
    pub fn calcular(movs: &'a Movimientos, hoy: NaiveDate) -> Resumen<'a> {
        let periodos = Periodos::calcular(movs);
        let actual = periodos.mes_de(hoy);
        let mut filas: BTreeMap<Mes, FilaMes<'a>> = BTreeMap::new();

        for m in movs.todos(Kind::Ingreso) {
            let mes = periodos.mes_de(m.fecha);
            let f = filas.entry(mes).or_insert_with(|| FilaMes::nueva(mes));
            f.ingresos += m.monto;
            if m.tipo.k != "rescate" && m.tipo.pozo == Pozo::Liquido {
                f.liquidos += m.monto;
            }
        }
        for m in movs.todos(Kind::Egreso) {
            let mes = periodos.mes_de(m.fecha);
            let f = filas.entry(mes).or_insert_with(|| FilaMes::nueva(mes));
            f.egresos += m.monto;
            match m.tipo.k {
                "gasto" => {
                    f.gasto += m.monto;
                    f.sumar_cat(m.cat_o_vacia(), m.monto);
                    f.gastos.push(m);
                }
                "inversion" => f.inversion += m.monto,
                _ => f.impuesto += m.monto,
            }
        }

        if let Some(&primero) = filas.keys().next() {
            // Meses sin movimientos: los de calendario que falten antes del primer sueldo, y los de cada sueldo.
            let fin_calendario = periodos.inicios().first().map_or(actual, |s| s.mes);
            let mut mes = primero;
            while mes < fin_calendario {
                filas.entry(mes).or_insert_with(|| FilaMes::nueva(mes));
                mes = mes.siguiente();
            }
            for s in periodos.inicios() {
                if s.mes >= primero {
                    filas.entry(s.mes).or_insert_with(|| FilaMes::nueva(s.mes));
                }
            }
            filas
                .entry(actual)
                .or_insert_with(|| FilaMes::nueva(actual));
        }

        let meses = filas
            .into_values()
            .rev()
            .map(|mut f| {
                let info = periodos.info(f.mes);
                f.balance = f.ingresos - f.egresos;
                f.desde = info.desde;
                f.hasta = info.hasta;
                f.de_sueldo = info.de_sueldo;
                f
            })
            .collect();
        Resumen {
            periodos,
            meses,
            actual,
        }
    }

    /// La posición de un mes en `meses`.
    pub fn posicion(&self, mes: Mes) -> Option<usize> {
        // `meses` está ordenado del más nuevo al más viejo.
        self.meses.binary_search_by(|f| mes.cmp(&f.mes)).ok()
    }

    pub fn fila(&self, mes: Mes) -> Option<&FilaMes<'a>> {
        self.posicion(mes).map(|i| &self.meses[i])
    }

    /// Los meses anteriores al de la posición `i` con los que se compara (hasta 6).
    pub fn previos(&self, i: usize) -> &[FilaMes<'a>] {
        let desde = (i + 1).min(self.meses.len());
        let hasta = (i + 1 + MESES_PROMEDIO).min(self.meses.len());
        &self.meses[desde..hasta]
    }

    /// El detalle del mes en la posición `i` de `meses`.
    pub fn detalle(&self, i: usize, hoy: NaiveDate) -> DetalleMes<'a> {
        let f = &self.meses[i];
        let previos = self.previos(i);
        let n = previos.len() as f64;
        let promedio = |v: Pesos| {
            if previos.is_empty() {
                0.0
            } else {
                v.en_pesos() / n
            }
        };

        let mut cats: Vec<CatDelMes<'a>> = f
            .cats
            .iter()
            .map(|&(k, monto)| CatDelMes {
                k,
                monto,
                promedio: promedio(previos.iter().map(|p| p.cat(k)).sum()),
                cantidad: f.gastos.iter().filter(|m| m.cat_o_vacia() == k).count(),
            })
            .collect();
        cats.sort_by_key(|c| std::cmp::Reverse(c.monto));

        // En el mes en curso se cuenta hasta hoy, o hasta el último pendiente si hay alguno más adelante.
        let ultimo = f.gastos.iter().map(|m| m.fecha).fold(hoy, Ord::max);
        let hasta = f.hasta.unwrap_or(ultimo);
        let dias = entre(f.desde, hasta.max(f.desde)) + 1;

        let mut mas_grandes = f.gastos.clone();
        mas_grandes.sort_by_key(|m| std::cmp::Reverse(m.monto));
        mas_grandes.truncate(5);

        DetalleMes {
            previos: previos.iter().map(|p| p.mes).collect(),
            promedio_gasto: promedio(previos.iter().map(|p| p.gasto).sum()),
            dias,
            hasta,
            por_dia: f.gasto.en_pesos() / dias as f64,
            te_quedo: (f.liquidos > Pesos::CERO)
                .then(|| (f.liquidos - f.gasto).en_pesos() / f.liquidos.en_pesos()),
            mas_grandes,
            cats,
        }
    }

    /// Gastos de cada mes del año en curso contra el anterior (como "Gastos históricos" de la planilla).
    pub fn grafico(&self) -> Grafico {
        let anio = self.actual.anio;
        let valores = |anio: i32| {
            std::array::from_fn(|i| {
                self.fila(Mes {
                    anio,
                    mes: i as u32 + 1,
                })
                .map_or(Pesos::CERO, |f| f.gasto)
            })
        };
        Grafico {
            anio,
            este: valores(anio),
            anterior: valores(anio - 1),
        }
    }
}
