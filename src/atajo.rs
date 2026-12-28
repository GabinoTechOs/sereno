//! Que Ctrl + Mayús + Esc abra este programa. Apagado mientras el usuario no lo encienda.
//!
//! Cómo: un proceso pequeño escucha el teclado y, solo con esa combinación, abre esta ventana y no la deja pasar.
//! No toca `taskmgr.exe` ni el registro del equipo, y no pide permiso de administrador. Si el proceso no está
//! (se cierra, falla o se desinstala) Windows vuelve a abrir el suyo sin hacer nada. Ctrl + Alt + Supr lo abre siempre.
//! El porqué, frente a «Image File Execution Options», está en docs/sustituir.md.

use crate::idiomas::tr;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::sistema::equipo::registro_texto;
use crate::sistema::nt::ancha;
use crate::{NOMBRE, TITULO, tienda};

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const CLASE: &str = "AdminTareas.Atajo";
const PULSADO: u32 = WM_APP + 1;

fn linea(con: &str) -> String {
    format!("\"{}\" {con}", std::env::current_exe().unwrap_or_default().display())
}

/// Pone o quita algo del arranque del usuario.
pub fn arranque(nombre: &str, con: Option<&str>) -> Result<(), String> {
    match con {
        Some(c) => {
            let v = ancha(&linea(c));
            match unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ancha(RUN).as_ptr(), ancha(nombre).as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2) } {
                0 => Ok(()),
                _ => Err(tr("Windows no ha dejado guardarlo.").into()),
            }
        }
        None => match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, ancha(RUN).as_ptr(), ancha(nombre).as_ptr()) } {
            0 | ERROR_FILE_NOT_FOUND => Ok(()),
            _ => Err(tr("Windows no ha dejado quitarlo.").into()),
        },
    }
}

/// Si lo que hay en el arranque abre esta copia y no otra.
pub fn es_mio(nombre: &str, con: &str) -> bool {
    registro_texto(HKEY_CURRENT_USER, RUN, nombre).is_some_and(|t| t.eq_ignore_ascii_case(&linea(con)))
}

fn escuchando() -> HWND {
    unsafe { FindWindowExW(HWND_MESSAGE, std::ptr::null_mut(), ancha(CLASE).as_ptr(), std::ptr::null()) }
}

pub fn puesto() -> bool {
    if tienda::es() {
        return tienda::puesto(tienda::ATAJO);
    }
    registro_texto(HKEY_CURRENT_USER, RUN, NOMBRE).is_some_and(|t| t.ends_with("--atajo"))
}

/// Puesto y además funcionando ahora mismo.
pub fn funciona() -> bool {
    puesto() && !escuchando().is_null()
}

pub fn poner() -> Result<(), String> {
    if tienda::es() { tienda::poner(tienda::ATAJO, true)? } else { arranque(NOMBRE, Some("--atajo"))? }
    if escuchando().is_null() {
        std::process::Command::new(std::env::current_exe().unwrap_or_default()).arg("--atajo").spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn quitar() -> Result<(), String> {
    let r = if tienda::es() { tienda::poner(tienda::ATAJO, false) } else { arranque(NOMBRE, None) };
    let v = escuchando();
    if !v.is_null() {
        unsafe { PostMessageW(v, WM_CLOSE, 0, 0) };
    }
    r
}

/// Al desinstalar: si la combinación abre otra copia, no se toca.
pub fn quitar_el_mio() -> Result<(), String> {
    if es_mio(NOMBRE, "--atajo") { quitar() } else { Ok(()) }
}

/// Pide que se cierren la ventana, el que escucha y el icono de la copia que hay en `ruta`, y espera a que lo hagan.
pub fn cerrar(ruta: &str) {
    let ruta = ruta.to_lowercase();
    let rutas = crate::sistema::nt::Rutas::nuevas();
    let suyas = || {
        let ventana = unsafe { FindWindowW(ancha("Window Class").as_ptr(), ancha(TITULO).as_ptr()) };
        let de_ahi = |v: &HWND| {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(*v, &mut pid) };
            pid != 0 && rutas.de(pid).is_some_and(|r| r.to_lowercase() == ruta)
        };
        [escuchando(), ventana, crate::bandeja::ventana()].into_iter().filter(|v| !v.is_null()).filter(de_ahi).collect::<Vec<_>>()
    };
    for _ in 0..50 {
        let v = suyas();
        if v.is_empty() {
            break;
        }
        v.into_iter().for_each(|v| _ = unsafe { PostMessageW(v, WM_CLOSE, 0, 0) });
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    // Entre cerrar la ventana y soltar el archivo pasa un momento.
    std::thread::sleep(std::time::Duration::from_millis(500));
}

/// Qué hacer con cada tecla: dejarla pasar, quedársela, o quedársela y abrir.
#[derive(Debug, PartialEq)]
enum Tecla {
    Pasa,
    Nuestra,
    Abre,
}

/// `tragada` recuerda que la bajada fue nuestra: hay que quedarse también la subida y las repeticiones.
fn decidir(es_ella: bool, baja: bool, con: [bool; 4], tragada: &mut bool) -> Tecla {
    if !es_ella {
        return Tecla::Pasa;
    }
    if !baja {
        return if std::mem::take(tragada) { Tecla::Nuestra } else { Tecla::Pasa };
    }
    if *tragada {
        return Tecla::Nuestra;
    }
    // Ctrl y Mayús, sin Alt ni Windows.
    if con == [true, true, false, false] {
        *tragada = true;
        return Tecla::Abre;
    }
    Tecla::Pasa
}

static TRAGADA: AtomicBool = AtomicBool::new(false);
static VENTANA: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// Escape, salvo en las pruebas.
static CUAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(VK_ESCAPE as u32);

unsafe extern "system" fn teclado(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n == HC_ACTION as i32 {
        let k = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        // Las demás teclas salen de aquí sin mirarse ni guardarse.
        if k.vkCode == CUAL.load(Relaxed) {
            let abajo = |t: u16| unsafe { GetAsyncKeyState(t as i32) < 0 };
            let mut t = TRAGADA.load(Relaxed);
            let d = decidir(true, w as u32 == WM_KEYDOWN || w as u32 == WM_SYSKEYDOWN, [abajo(VK_CONTROL), abajo(VK_SHIFT), abajo(VK_MENU), abajo(VK_LWIN) || abajo(VK_RWIN)], &mut t);
            TRAGADA.store(t, Relaxed);
            if d == Tecla::Abre {
                unsafe { PostMessageW(VENTANA.load(Relaxed) as HWND, PULSADO, 0, 0) };
            }
            if d != Tecla::Pasa {
                return 1;
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), n, w, l) }
}

unsafe extern "system" fn mensajes(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        PULSADO => {
            abrir_o_traer();
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(v, m, w, l) },
    }
}

/// El proceso que escucha. `tecla` solo se cambia para probarlo sin tocar la combinación de verdad.
pub fn escuchar(tecla: Option<u32>) {
    if !escuchando().is_null() {
        return;
    }
    if let Some(t) = tecla {
        CUAL.store(t, Relaxed);
    }
    unsafe {
        let clase = ancha(CLASE);
        let yo = GetModuleHandleW(std::ptr::null());
        let c = WNDCLASSW { lpfnWndProc: Some(mensajes), hInstance: yo, lpszClassName: clase.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&c);
        let v = CreateWindowExW(0, clase.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), yo, std::ptr::null());
        VENTANA.store(v as isize, Relaxed);
        let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(teclado), yo, 0);
        if v.is_null() || h.is_null() {
            return;
        }
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
        UnhookWindowsHookEx(h);
    }
}

/// Si la ventana ya existe la pone delante; si no, abre el programa.
pub fn abrir_o_traer() {
    if !traer() {
        let _ = std::process::Command::new(std::env::current_exe().unwrap_or_default()).arg("--delante").spawn();
    }
}

pub fn traer() -> bool {
    // Con la clase, para no confundirla con una carpeta que se llame igual.
    let v = unsafe { FindWindowW(ancha("Window Class").as_ptr(), ancha(TITULO).as_ptr()) };
    if v.is_null() {
        return false;
    }
    delante(v);
    true
}

/// Windows no deja que un programa en segundo plano se ponga delante; uniéndose un momento a la ventana activa, sí.
pub fn delante(v: HWND) {
    unsafe {
        ShowWindow(v, if IsIconic(v) != 0 { SW_RESTORE } else { SW_SHOW });
        if SetForegroundWindow(v) != 0 && GetForegroundWindow() == v {
            return;
        }
        let otro = GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut());
        let yo = GetCurrentThreadId();
        windows_sys::Win32::System::Threading::AttachThreadInput(yo, otro, 1);
        BringWindowToTop(v);
        SetForegroundWindow(v);
        windows_sys::Win32::System::Threading::AttachThreadInput(yo, otro, 0);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_esa_combinacion() {
        let mut t = false;
        let si = [true, true, false, false];
        assert_eq!(decidir(false, true, si, &mut t), Tecla::Pasa);
        for con in [[false; 4], [true, false, false, false], [false, true, false, false], [true, true, true, false], [true, true, false, true]] {
            assert_eq!(decidir(true, true, con, &mut t), Tecla::Pasa);
            assert_eq!(decidir(true, false, con, &mut t), Tecla::Pasa);
        }
        assert_eq!(decidir(true, true, si, &mut t), Tecla::Abre);
        assert_eq!(decidir(true, true, si, &mut t), Tecla::Nuestra, "se queda pulsada");
        assert_eq!(decidir(true, false, [false; 4], &mut t), Tecla::Nuestra, "se suelta antes lo demás");
        assert_eq!(decidir(true, true, [false; 4], &mut t), Tecla::Pasa, "el siguiente Escape es normal");
    }
}
