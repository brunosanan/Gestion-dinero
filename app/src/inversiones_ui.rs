//! Inversiones: hasta F4, solo lo que hay importado del cartera.json.

use gestion_core::db::Base;

use crate::estado::App;
use crate::importar_ui::{linea, modelo};
use crate::{Linea, VentanaPrincipal};

pub fn pintar(ventana: &VentanaPrincipal, app: &App) {
    let Some(base) = app.base.as_ref() else {
        return;
    };
    let lineas =
        resumen(base).unwrap_or_else(|e| vec![linea("No se pudo leer la base", &e.to_string())]);
    ventana.set_resumen_inversiones(modelo(lineas));
}

fn resumen(base: &Base) -> gestion_core::Resultado<Vec<Linea>> {
    let contar = |tabla: &str| -> gestion_core::Resultado<String> {
        let n: i64 =
            base.conexion()
                .query_row(&format!("SELECT COUNT(*) FROM {tabla}"), [], |f| f.get(0))?;
        Ok(n.to_string())
    };
    Ok(vec![
        linea("Registros", ""),
        linea("Operaciones de CEDEARs", &contar("cedear_op")?),
        linea("Operaciones de Bitcoin", &contar("cripto_op")?),
        linea("Splits", &contar("split")?),
        linea(
            "Sugerencias de split descartadas",
            &contar("split_descartado")?,
        ),
        linea("Metas de aportes", &contar("meta_aporte")?),
        linea("Objetivos", &contar("objetivo")?),
        linea("Compras mínimas", &contar("compra_minima")?),
        linea("Preferencias", ""),
        linea(
            "Dólar para medir BTC",
            &base.config("cryptoRef")?.unwrap_or_else(|| "—".into()),
        ),
        linea(
            "Cómo se compra BTC",
            &base.config("btcVia")?.unwrap_or_else(|| "—".into()),
        ),
    ])
}
