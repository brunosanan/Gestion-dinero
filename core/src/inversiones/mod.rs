//! Inversiones: CEDEARs, BTC directo e IBIT, splits, total, aportes y el plan de compras.
//!
//! Son las mismas cuentas que la versión web (`web-legacy/js/lib/calc.js`, `data/quotes.js`,
//! `data/history.js` y `model/*.js`), probadas contra ella en `tests/golden_inversiones.rs`.
//! Todo se calcula en memoria a partir de la [`Cartera`] (de la base) y del [`Mercado`] (la caché
//! de precios y los valores escritos a mano).

pub mod aportes;
pub mod bitcoin;
pub mod cache_db;
pub mod calculo;
pub mod cambios;
pub mod cartera;
pub mod cedears;
pub mod formulario;
pub mod historia;
pub mod plan;
pub mod precios;
pub mod red;
pub mod splits;
pub mod total;

pub use cartera::{Cartera, IBIT, Meta, OpCedear, OpCripto, RefCripto, Split, ViaBtc};
pub use historia::Historia;
pub use precios::{Cache, Cotizacion, Fuente, Manual, Mercado};
