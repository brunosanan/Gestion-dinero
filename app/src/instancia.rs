//! Una sola ventana a la vez (decisiones P6 y F6-6).
//!
//! La primera app que se abre crea un "evento" de Windows con un nombre. Si al abrir otra ese evento ya
//! existe, la segunda lo dispara y se cierra; la primera lo está esperando y se trae al frente.
//! El nombre cambia entre la app instalada y la de desarrollo: usan datos distintos y son independientes.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::ComponentHandle;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
};

use crate::{VentanaPrincipal, rutas};

/// El evento de esta app. Windows lo borra solo cuando el programa termina, también si se cuelga.
pub struct Instancia(HANDLE);

/// None si ya hay otra ventana abierta: a esa se le pidió que venga al frente y esta tiene que salir.
pub fn tomar() -> Option<Instancia> {
    let nombre: Vec<u16> = format!("Local\\{}-ventana\0", rutas::nombre_app())
        .encode_utf16()
        .collect();
    // SAFETY: `nombre` termina en cero y vive durante la llamada. GetLastError se lee enseguida.
    let (evento, ya_estaba) = unsafe {
        let e = CreateEventW(std::ptr::null(), 0, 0, nombre.as_ptr());
        (e, !e.is_null() && GetLastError() == ERROR_ALREADY_EXISTS)
    };
    if ya_estaba {
        // SAFETY: `evento` es válido. Windows solo deja pasar al frente a quien tenga permiso, y lo tiene
        // esta app, recién abierta por el usuario: se lo pasa a la otra.
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(evento);
        }
        return None;
    }
    // Si no se pudo crear el evento, la app abre igual.
    Some(Instancia(evento))
}

impl Instancia {
    /// Espera en un hilo a que se abra otra app, y trae esta ventana al frente cada vez.
    pub fn escuchar(&self, ventana: &VentanaPrincipal) {
        if self.0.is_null() {
            return;
        }
        // Un HANDLE no se puede pasar a otro hilo; el número, sí. No se cierra mientras la app viva.
        let evento = self.0 as isize;
        let v = ventana.as_weak();
        std::thread::spawn(move || {
            // SAFETY: el evento sigue abierto hasta que termina el programa.
            while unsafe { WaitForSingleObject(evento as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
                let v = v.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ventana) = v.upgrade() {
                        al_frente(&ventana);
                    }
                });
            }
        });
    }
}

fn al_frente(ventana: &VentanaPrincipal) {
    let manija = ventana.window().window_handle();
    let Ok(RawWindowHandle::Win32(h)) = manija.window_handle().map(|h| h.as_raw()) else {
        return;
    };
    let hwnd = h.hwnd.get() as *mut core::ffi::c_void;
    // SAFETY: `hwnd` es la ventana de esta app, que está abierta (la tenemos en `ventana`).
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}
