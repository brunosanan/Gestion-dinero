//! Textos con partes resaltadas (negrita o en color), como los `<b>` y `<span class="loss">` de la
//! web. Se arman en markdown para los `StyledText` de Slint.
//!
//! Los colores son los del tema (claro u oscuro): si Windows cambia de tema, se vuelve a pintar todo.

use slint::{Color, ComponentHandle, StyledText};

use crate::{Tema, VentanaPrincipal};

/// Los colores de los resaltados, en `#rrggbb`.
pub struct Colores {
    pub loss: String,
    pub gain: String,
    pub muted: String,
}

impl Colores {
    pub fn de(ventana: &VentanaPrincipal) -> Colores {
        let t = ventana.global::<Tema>();
        Colores {
            loss: hex(t.get_loss()),
            gain: hex(t.get_gain()),
            muted: hex(t.get_muted()),
        }
    }

    /// El color de un tono: 1 rojo (perdés), 2 verde (ganás), 3 gris; 0 sin color.
    pub fn tono(&self, tono: i32) -> Option<&str> {
        match tono {
            1 => Some(&self.loss),
            2 => Some(&self.gain),
            3 => Some(&self.muted),
            _ => None,
        }
    }
}

fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
}

/// Texto común: se escapan los caracteres que el markdown entiende como formato.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(
            c,
            '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>' | '#' | '~' | '|' | '!'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

pub fn negrita(s: &str) -> String {
    format!("**{}**", esc(s))
}

/// `s` en el color de `tono` (ver [`Colores::tono`]); sin color si el tono es 0.
pub fn color(colores: &Colores, tono: i32, s: &str) -> String {
    match colores.tono(tono) {
        Some(c) => format!("<font color=\"{c}\">{}</font>", esc(s)),
        None => esc(s),
    }
}

/// Negrita y en color.
pub fn negrita_color(colores: &Colores, tono: i32, s: &str) -> String {
    match colores.tono(tono) {
        Some(c) => format!("<font color=\"{c}\">**{}**</font>", esc(s)),
        None => negrita(s),
    }
}

/// Convierte el markdown armado con estas funciones. Si algo no se entiende, va como texto.
pub fn texto(markdown: &str) -> StyledText {
    StyledText::from_markdown(markdown).unwrap_or_else(|_| StyledText::from_plain_text(markdown))
}

/// Un texto sin resaltados.
pub fn plano(s: &str) -> StyledText {
    StyledText::from_plain_text(s)
}
