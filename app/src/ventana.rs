//! Lo que hay que pedirle a Windows sobre la ventana, porque Slint no lo trae.

use std::time::Duration;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{ComponentHandle, Timer, Weak};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER,
    SetForegroundWindow, SetWindowPos, ShowWindow,
};

use crate::VentanaPrincipal;

/// El identificador de la ventana para Windows. None si todavía no se mostró.
fn hwnd(ventana: &VentanaPrincipal) -> Option<HWND> {
    let manija = ventana.window().window_handle();
    match manija.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
        _ => None,
    }
}

/// Trae la ventana adelante de las demás, también si está minimizada.
pub fn al_frente(ventana: &VentanaPrincipal) {
    let Some(h) = hwnd(ventana) else {
        return;
    };
    // SAFETY: `h` es la ventana de esta app, que está abierta (la tenemos en `ventana`).
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}

/// Espera a que la ventana se vea (Slint la crea un rato después de `run`) y la encaja en la pantalla.
/// Se fija cada 10 ms, hasta `intentos` veces.
pub fn encajar_al_abrir(ventana: Weak<VentanaPrincipal>, intentos: u32) {
    Timer::single_shot(Duration::from_millis(10), move || {
        let Some(v) = ventana.upgrade() else {
            return;
        };
        // SAFETY: solo pregunta por la ventana de esta app.
        match hwnd(&v).filter(|h| unsafe { IsWindowVisible(*h) } != 0) {
            Some(h) => encajar_en_pantalla(h),
            None if intentos > 0 => encajar_al_abrir(ventana, intentos - 1),
            None => {}
        }
    });
}

/// Si una parte quedó fuera de la pantalla o detrás de la barra de tareas, la corre, y si no
/// entra (una notebook chica), la achica. Windows abre cada ventana un poco más abajo que la anterior,
/// sin fijarse si entra.
fn encajar_en_pantalla(h: HWND) {
    let mut actual = RECT::default();
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `h` es la ventana de esta app, y las dos estructuras viven durante las llamadas.
    unsafe {
        if IsIconic(h) != 0
            || IsZoomed(h) != 0
            || GetWindowRect(h, &mut actual) == 0
            || GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut monitor) == 0
        {
            return;
        }
        // `rcWork` es la pantalla sin la barra de tareas.
        let area = monitor.rcWork;
        let (x, ancho) = encajar(actual.left, actual.right, area.left, area.right);
        let (y, alto) = encajar(actual.top, actual.bottom, area.top, area.bottom);
        if (x, y) != (actual.left, actual.top)
            || (ancho, alto) != (actual.right - actual.left, actual.bottom - actual.top)
        {
            let modo = SWP_NOACTIVATE | SWP_NOZORDER;
            SetWindowPos(h, std::ptr::null_mut(), x, y, ancho, alto, modo);
        }
    }
}

/// En una dirección: dónde tiene que empezar y cuánto medir lo que va de `desde` a `hasta` para entrar
/// entre `min` y `max`, moviéndolo lo menos posible.
fn encajar(desde: i32, hasta: i32, min: i32, max: i32) -> (i32, i32) {
    let largo = (hasta - desde).min(max - min);
    (desde.clamp(min, max - largo), largo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_ventana_entra_en_la_pantalla() {
        // Ya entra: no cambia.
        assert_eq!(encajar(100, 979, 0, 1040), (100, 879));
        // Se pasa por abajo: sube lo justo.
        assert_eq!(encajar(234, 1113, 0, 1040), (161, 879));
        // Más alta que la pantalla: se achica.
        assert_eq!(encajar(52, 931, 0, 728), (0, 728));
        // Un monitor a la izquierda del principal (coordenadas negativas).
        assert_eq!(encajar(-2000, -744, -1920, 0), (-1920, 1256));
    }
}
