//! Programa de prueba para practicar cierres. `victima [pregunta|cuelga|hijos|gasta]`
//! - pregunta: la primera vez que se le pide cerrar no hace caso, como quien pregunta si guardar.
//! - cuelga: deja de responder a los 2 segundos.
//! - hijos: abre dos copias más. - gasta: ocupa un hilo del procesador.
//!
//! La ventana sale fuera de la pantalla, para no molestar ni que nadie la cierre sin querer.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static QUEDAN: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn mensajes(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CLOSE if QUEDAN.load(Relaxed) > 0 => _ = QUEDAN.fetch_sub(1, Relaxed),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        WM_TIMER => std::thread::sleep(std::time::Duration::from_secs(120)),
        _ => return unsafe { DefWindowProcW(v, m, w, l) },
    }
    0
}

fn main() {
    let modo = std::env::args().nth(1).unwrap_or_default();
    let ancha = |x: &str| x.encode_utf16().chain([0]).collect::<Vec<u16>>();
    if modo == "pregunta" {
        QUEDAN.store(1, Relaxed);
    }
    if modo == "hijos" {
        (0..2).for_each(|_| drop(std::process::Command::new(std::env::current_exe().unwrap()).arg("hijo").spawn()));
    }
    if modo == "gasta" {
        std::thread::spawn(|| loop { std::hint::spin_loop() });
    }
    if modo == "hijo" {
        return std::thread::sleep(std::time::Duration::from_secs(600));
    }
    unsafe {
        let (c, t) = (ancha("Victima"), ancha(&format!("Víctima de prueba {modo}")));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(mensajes), lpszClassName: c.as_ptr(), ..std::mem::zeroed() });
        let v = CreateWindowExW(WS_EX_NOACTIVATE, c.as_ptr(), t.as_ptr(), WS_OVERLAPPEDWINDOW, -9000, 60, 260, 120, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        ShowWindow(v, SW_SHOWNOACTIVATE);
        if modo == "cuelga" {
            SetTimer(v, 1, 2000, None);
        }
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }
}
