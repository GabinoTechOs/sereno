//! Icono junto al reloj con una cifra. Apagado mientras el usuario no lo encienda.
//!
//! Va en un proceso aparte y sin ventana, que gasta mucho menos que tener la aplicación abierta. Mientras está,
//! también sigue apuntando el historial. Se quita desde Ajustes o desde su propio menú.

use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::ajustes::Ajustes;
use crate::atajo::{abrir_o_traer, arranque};
use crate::formato::{bits, tanto};
use crate::idiomas::{tr, trf};
use crate::muestreo::{MEDIDAS, Muestreo};
use crate::sistema::equipo::registro;
use crate::sistema::nt::ancha;
use crate::{NOMBRE, tienda};

const CLASE: &str = "AdminTareas.Bandeja";
const VALOR: &str = "Sereno junto al reloj";
const HAY_LECTURA: u32 = WM_APP + 1;
const PULSADO: u32 = WM_APP + 2;
/// Han cambiado los ajustes.
const REPASA: u32 = WM_APP + 3;
/// Cada cuánto se mira el equipo desde aquí.
const RITMO: u32 = 2000;

pub fn ventana() -> HWND {
    unsafe { FindWindowW(ancha(CLASE).as_ptr(), std::ptr::null()) }
}

/// Lo enciende ahora y con Windows.
pub fn poner() -> Result<(), String> {
    if tienda::es() { tienda::poner(tienda::RELOJ, true)? } else { arranque(VALOR, Some("--bandeja"))? }
    if ventana().is_null() {
        std::process::Command::new(std::env::current_exe().unwrap_or_default()).arg("--bandeja").spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn quitar() -> Result<(), String> {
    let r = if tienda::es() { tienda::poner(tienda::RELOJ, false) } else { arranque(VALOR, None) };
    let v = ventana();
    if !v.is_null() {
        unsafe { PostMessageW(v, WM_CLOSE, 0, 0) };
    }
    r
}

/// Al desinstalar: si el icono es de otra copia, no se toca.
pub fn quitar_el_mio() -> Result<(), String> {
    if crate::atajo::es_mio(VALOR, "--bandeja") { quitar() } else { Ok(()) }
}

pub fn repasar() {
    let v = ventana();
    if !v.is_null() {
        unsafe { PostMessageW(v, REPASA, 0, 0) };
    }
}

/// La última lectura.
pub fn foto() -> Arc<crate::muestreo::Foto> {
    M.get().map(|m| m.foto()).unwrap_or_default()
}

static M: OnceLock<Arc<Muestreo>> = OnceLock::new();
static CIFRA: AtomicU32 = AtomicU32::new(0);
static ICONO: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
/// Windows lo avisa cuando la barra de tareas se reinicia: hay que volver a poner el icono.
static BARRA_NUEVA: AtomicU32 = AtomicU32::new(0);

/// La barra de tareas puede ir clara aunque los programas vayan oscuros.
fn barra_clara() -> bool {
    registro(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "SystemUsesLightTheme").is_some_and(|b| b.first() == Some(&1))
}

/// Cuadrado transparente con la cifra. Devuelve los puntos en BGRA, de arriba abajo.
fn dibujar(texto: &str, lado: i32, color: [u8; 3]) -> Vec<u8> {
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut i: BITMAPINFO = std::mem::zeroed();
        i.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: lado, biHeight: -lado, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut puntos = std::ptr::null_mut();
        let b = CreateDIBSection(dc, &i, DIB_RGB_COLORS, &mut puntos, std::ptr::null_mut(), 0);
        let antes = SelectObject(dc, b);
        // Tres cifras no caben tan grandes como dos.
        let alto = if texto.len() > 2 { lado * 11 / 16 } else { lado * 15 / 16 };
        let f = CreateFontW(-alto, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, ANTIALIASED_QUALITY as u32, 0, ancha("Segoe UI").as_ptr());
        let letra = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xFFFFFF);
        let mut r = RECT { left: -4, top: 0, right: lado + 4, bottom: lado };
        let t = ancha(texto);
        DrawTextW(dc, t.as_ptr(), t.len() as i32 - 1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP);
        GdiFlush();
        let mut v = std::slice::from_raw_parts(puntos.cast::<u8>(), (lado * lado * 4) as usize).to_vec();
        SelectObject(dc, letra);
        SelectObject(dc, antes);
        DeleteObject(f);
        DeleteObject(b);
        DeleteDC(dc);
        // Escrito en blanco sobre negro: lo blanco que sea cada punto es lo opaco que tiene que ser.
        for p in v.chunks_exact_mut(4) {
            let a = p[1];
            p.copy_from_slice(&[color[2], color[1], color[0], a]);
        }
        v
    }
}

fn icono(texto: &str, apurado: bool) -> HICON {
    unsafe {
        let lado = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).max(16);
        let color = match (barra_clara(), apurado) {
            (true, false) => [0x18, 0x1C, 0x25],
            (false, false) => [0xFF, 0xFF, 0xFF],
            (true, true) => [0xC4, 0x2B, 0x2C],
            (false, true) => [0xFF, 0xB0, 0x4A],
        };
        let v = dibujar(texto, lado, color);
        let nada = vec![0u8; (lado * lado) as usize];
        let c = CreateBitmap(lado, lado, 1, 32, v.as_ptr().cast());
        let m = CreateBitmap(lado, lado, 1, 1, nada.as_ptr().cast());
        let h = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: m, hbmColor: c });
        DeleteObject(c);
        DeleteObject(m);
        h
    }
}

/// La cifra del icono: el tanto por ciento, o los megabits por segundo de la red.
fn corta(i: usize, v: f32) -> String {
    match i {
        3 => format!("{:.0}", (v * 8.0 / 1e6).min(999.0)),
        _ => format!("{:.0}", v.min(100.0)),
    }
}

fn pintar(v: HWND, orden: u32) {
    unsafe {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        n.cbSize = size_of_val(&n) as u32;
        n.hWnd = v;
        n.uID = 1;
        if orden == NIM_DELETE {
            Shell_NotifyIconW(orden, &n);
            return;
        }
        let i = CIFRA.load(Relaxed) as usize;
        let punto = M.get().and_then(|m| m.historia.lock().unwrap().back().cloned()).unwrap_or_default();
        let nuevo = icono(&corta(i, punto.v[i]), i != 3 && punto.v[i] >= 90.0);
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        n.uCallbackMessage = PULSADO;
        n.hIcon = nuevo;
        let texto = std::iter::once(NOMBRE.to_string()).chain(MEDIDAS.iter().enumerate().map(|(i, m)| format!("{}: {}", tr(m), if i == 3 { bits(punto.v[3] as f64) } else { tanto(punto.v[i]) }))).collect::<Vec<_>>().join("\n");
        let t = ancha(&texto);
        // Caben 127 letras y el cero del final.
        let largo = (t.len() - 1).min(127);
        n.szTip[..largo].copy_from_slice(&t[..largo]);
        // Al encender el PC la barra puede no estar todavía: se vuelve a intentar con cada lectura.
        if Shell_NotifyIconW(orden, &n) == 0 && orden == NIM_MODIFY {
            Shell_NotifyIconW(NIM_ADD, &n);
        }
        let viejo = ICONO.swap(nuevo, Relaxed);
        if !viejo.is_null() {
            DestroyIcon(viejo);
        }
    }
}

pub fn menu(v: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        let poner = |id: usize, t: &str, marca: bool| _ = AppendMenuW(m, MF_STRING | if marca { MF_CHECKED } else { 0 }, id, ancha(t).as_ptr());
        poner(1, &trf("Abrir {}", &[&NOMBRE]), false);
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        for (i, x) in MEDIDAS.iter().enumerate() {
            poner(10 + i, tr(x), CIFRA.load(Relaxed) as usize == i);
        }
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        let hay = !crate::monitor::ventana().is_null();
        poner(3, tr("Monitor pequeño"), hay);
        poner(2, tr("Quitar este icono"), false);
        SetMenuDefaultItem(m, 1, 0);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        // Sin ponerse delante, el menú no se cierra al pulsar fuera.
        SetForegroundWindow(v);
        let que = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, v, std::ptr::null());
        PostMessageW(v, WM_NULL, 0, 0);
        DestroyMenu(m);
        match que {
            1 => abrir_o_traer(),
            2 => {
                let _ = quitar();
            }
            3 => {
                let _ = Ajustes { monitor: !hay, ..Ajustes::leer() }.guardar();
                crate::monitor::poner(!hay);
            }
            10..15 => {
                CIFRA.store(que as u32 - 10, Relaxed);
                let _ = Ajustes { cifra: que as usize - 10, ..Ajustes::leer() }.guardar();
                // El menú también sale desde el monitor, que no es la ventana del icono.
                pintar(ventana(), NIM_MODIFY);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn mensajes(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        HAY_LECTURA => {
            pintar(v, NIM_MODIFY);
            crate::monitor::avisar();
        }
        PULSADO => match l as u32 {
            WM_LBUTTONUP => abrir_o_traer(),
            WM_RBUTTONUP => menu(v),
            _ => {}
        },
        REPASA => {
            let a = Ajustes::leer();
            crate::idiomas::poner(&a.idioma);
            CIFRA.store(a.cifra as u32, Relaxed);
            if let Some(m) = M.get() {
                m.guardar.store(a.historial, Relaxed);
            }
            pintar(v, NIM_MODIFY);
            crate::monitor::poner(a.monitor);
            crate::monitor::avisar();
        }
        WM_DESTROY => {
            pintar(v, NIM_DELETE);
            unsafe { PostQuitMessage(0) };
        }
        x if x == BARRA_NUEVA.load(Relaxed) && x != 0 => pintar(v, NIM_ADD),
        _ => return unsafe { DefWindowProcW(v, m, w, l) },
    }
    0
}

/// El proceso del icono.
pub fn correr() {
    if !ventana().is_null() {
        return;
    }
    let a = Ajustes::leer();
    CIFRA.store(a.cifra as u32, Relaxed);
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        BARRA_NUEVA.store(RegisterWindowMessageW(ancha("TaskbarCreated").as_ptr()), Relaxed);
        let clase = ancha(CLASE);
        let yo = GetModuleHandleW(std::ptr::null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(mensajes), hInstance: yo, lpszClassName: clase.as_ptr(), ..std::mem::zeroed() });
        // De las normales, no de las de solo mensajes: a esas no les llega el aviso de la barra nueva.
        let v = CreateWindowExW(WS_EX_TOOLWINDOW, clase.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), yo, std::ptr::null());
        if v.is_null() {
            return;
        }
        pintar(v, NIM_ADD);
        let aviso = v as isize;
        crate::temperatura::a_la_vista(a.monitor);
        let _ = M.set(Muestreo::arrancar(RITMO, a.historial, move || _ = PostMessageW(aviso as HWND, HAY_LECTURA, 0, 0)));
        crate::monitor::poner(a.monitor);
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_cifra_se_ve() {
        for (t, lado) in [("7", 16), ("42", 16), ("100", 16), ("88", 32)] {
            let v = dibujar(t, lado, [255, 255, 255]);
            let tinta = v.chunks(4).filter(|p| p[3] > 128).count();
            assert!(tinta > 8 && tinta < v.len() / 8, "{t}: {tinta}");
            // No se corta por los lados.
            let borde = v.chunks((lado * 4) as usize).filter(|f| f[3] > 200 || f[f.len() - 1] > 200).count();
            assert!(borde <= lado as usize / 2, "{t}: {borde}");
        }
        assert_eq!((corta(0, 99.7), corta(3, 12_500_000.0), corta(3, 9e12)), ("100".into(), "100".into(), "999".into()));
        let i = icono("42", true);
        assert!(!i.is_null());
        unsafe { DestroyIcon(i) };
    }
}
