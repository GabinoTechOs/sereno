//! Monitor pequeño: una ventanita siempre a la vista con las cinco medidas. La lleva el proceso del icono, y se dibuja
//! con lo más básico de Windows para que no gaste.

use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::formato::{bits, tanto};
use crate::idiomas::{tr, trf};
use crate::muestreo::{Foto, MEDIDAS};
use crate::sistema::nt::ancha;

const CLASE: &str = "AdminTareas.Monitor";
const ANCHO: i32 = 188;
const FILA: i32 = 24;
const MARGEN: i32 = 9;
/// Los colores van al revés que en el resto: azul, verde, rojo.
const NOCHE: u32 = 0x3A2216;
const CANAL: u32 = 0x5A3626;
const METAL: u32 = 0xF4E9E2;
const TENUE: u32 = 0xCCB6A9;
const COLORES: [u32; 5] = [0xED8C33, 0x2466E7, 0x88A800, 0x058ED2, 0x8B4DE2];

static V: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

/// La que haya, sea de este proceso o de otro.
pub fn ventana() -> HWND {
    unsafe { FindWindowW(ancha(CLASE).as_ptr(), std::ptr::null()) }
}

fn sitio() -> std::path::PathBuf {
    crate::ajustes::carpeta().join("monitor.json")
}

/// Donde se dejó la última vez, si sigue habiendo una pantalla ahí; si no, abajo a la derecha.
fn donde(ancho: i32, alto: i32) -> (i32, i32) {
    let guardado = std::fs::read(sitio()).ok().and_then(|t| serde_json::from_slice::<(i32, i32)>(&t).ok());
    unsafe {
        if let Some((x, y)) = guardado
            && !MonitorFromPoint(POINT { x: x + ancho / 2, y: y + alto / 2 }, MONITOR_DEFAULTTONULL).is_null()
        {
            return (x, y);
        }
        let mut r = std::mem::zeroed::<RECT>();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0);
        (r.right - ancho - 16, r.bottom - alto - 16)
    }
}

fn cifra(f: &Foto, i: usize) -> (String, f32) {
    let g = f.graficas.iter().filter(|g| !g.npu).max_by(|a, b| a.uso.total_cmp(&b.uso));
    match i {
        0 => (format!("{}{}", tanto(f.cpu), f.grados.and_then(|g| g.ok()).map_or(String::new(), |t| format!(" · {t:.0} °C"))), f.cpu),
        1 => {
            let x = f.memoria.usada() as f32 / f.memoria.total.max(1) as f32 * 100.0;
            (tanto(x), x)
        }
        2 => {
            let x = f.discos.iter().map(|d| d.activo).fold(0.0, f32::max);
            (tanto(x), x)
        }
        3 => {
            let (x, tope) = f.tarjetas.iter().fold((0.0, 0u64), |a, t| (a.0 + t.baja + t.sube, a.1.max(t.velocidad)));
            (bits(x), if tope > 0 { (x * 800.0 / tope as f64) as f32 } else { 0.0 })
        }
        _ => {
            let x = g.map_or(0.0, |g| g.uso);
            (format!("{}{}", tanto(x), g.and_then(|g| g.grados).map_or(String::new(), |t| format!(" · {t:.0} °C"))), x)
        }
    }
}

fn dibujar(dc: HDC, r: RECT, e: f32, f: &Foto) {
    unsafe {
        let p = |x: i32| (x as f32 * e).round() as i32;
        let llenar = |r: RECT, c: u32| {
            let b = CreateSolidBrush(c);
            FillRect(dc, &r, b);
            DeleteObject(b);
        };
        llenar(r, NOCHE);
        SetBkMode(dc, TRANSPARENT as i32);
        let letra = |peso| CreateFontW(-p(12), 0, 0, 0, peso, 0, 0, 0, 0, 0, 0, CLEARTYPE_QUALITY as u32, 0, ancha("Segoe UI").as_ptr());
        let (fina, gorda) = (letra(400), letra(600));
        let antes = SelectObject(dc, fina);
        for (i, m) in MEDIDAS.iter().enumerate() {
            let y = p(MARGEN + FILA * i as i32);
            let (t, parte) = cifra(f, i);
            let mut z = RECT { left: p(12), top: y, right: r.right - p(12), bottom: y + p(18) };
            for (fuente, color, texto, lado) in [(fina, TENUE, ancha(tr(m)), DT_LEFT), (gorda, METAL, ancha(&t), DT_RIGHT)] {
                SelectObject(dc, fuente);
                SetTextColor(dc, color);
                DrawTextW(dc, texto.as_ptr(), texto.len() as i32 - 1, &mut z, lado | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
            }
            let barra = RECT { left: p(12), top: y + p(18), right: r.right - p(12), bottom: y + p(20) };
            llenar(barra, CANAL);
            let largo = (barra.right - barra.left) as f32 * (parte / 100.0).clamp(0.0, 1.0);
            llenar(RECT { right: barra.left + largo.round() as i32, ..barra }, COLORES[i]);
        }
        SelectObject(dc, antes);
        DeleteObject(fina);
        DeleteObject(gorda);
    }
}

fn pintar(v: HWND) {
    unsafe {
        let mut ps = std::mem::zeroed();
        let dc = BeginPaint(v, &mut ps);
        let mut r = std::mem::zeroed();
        GetClientRect(v, &mut r);
        // Primero aparte y luego de golpe, para que no parpadee.
        let m = CreateCompatibleDC(dc);
        let b = CreateCompatibleBitmap(dc, r.right, r.bottom);
        let antes = SelectObject(m, b);
        dibujar(m, r, GetDpiForWindow(v) as f32 / 96.0, &crate::bandeja::foto());
        BitBlt(dc, 0, 0, r.right, r.bottom, m, 0, 0, SRCCOPY);
        SelectObject(m, antes);
        DeleteObject(b);
        DeleteDC(m);
        EndPaint(v, &ps);
    }
}

unsafe extern "system" fn mensajes(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => pintar(v),
            WM_ERASEBKGND => return 1,
            // Toda ella sirve para arrastrarla.
            WM_NCHITTEST => return HTCAPTION as LRESULT,
            WM_NCLBUTTONDBLCLK => crate::atajo::abrir_o_traer(),
            WM_NCRBUTTONUP => crate::bandeja::menu(v),
            WM_EXITSIZEMOVE => {
                let mut r: RECT = std::mem::zeroed();
                GetWindowRect(v, &mut r);
                let _ = std::fs::write(sitio(), serde_json::to_string(&(r.left, r.top)).unwrap());
            }
            WM_DPICHANGED => {
                let r = &*(l as *const RECT);
                SetWindowPos(v, std::ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                InvalidateRect(v, std::ptr::null(), 0);
            }
            WM_DESTROY => V.store(std::ptr::null_mut(), Relaxed),
            _ => return DefWindowProcW(v, m, w, l),
        }
        0
    }
}

/// Hay lectura nueva.
pub fn avisar() {
    let v = V.load(Relaxed);
    if !v.is_null() {
        unsafe { InvalidateRect(v, std::ptr::null(), 0) };
    }
}

/// Desde el proceso del icono: que esté o no esté.
pub fn poner(si: bool) {
    crate::temperatura::a_la_vista(si);
    unsafe {
        let v = V.load(Relaxed);
        if si == !v.is_null() {
            return;
        }
        if !si {
            DestroyWindow(v);
            return;
        }
        let (clase, yo) = (ancha(CLASE), GetModuleHandleW(std::ptr::null()));
        // Si ya está registrada, falla sin más consecuencias.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(mensajes), hInstance: yo, lpszClassName: clase.as_ptr(), hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() });
        let titulo = ancha(&trf("{} · monitor pequeño", &[&crate::NOMBRE]));
        let v = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_NOACTIVATE, clase.as_ptr(), titulo.as_ptr(), WS_POPUP, 0, 0, ANCHO, 100, std::ptr::null_mut(), std::ptr::null_mut(), yo, std::ptr::null());
        if v.is_null() {
            return;
        }
        SetLayeredWindowAttributes(v, 0, 236, LWA_ALPHA);
        let redonda = DWMWCP_ROUND;
        DwmSetWindowAttribute(v, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const redonda).cast(), 4);
        // La escala depende de la pantalla: primero se lleva a su sitio y luego se le da el tamaño.
        let (x, y) = donde(ANCHO, FILA * 5);
        SetWindowPos(v, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        let e = GetDpiForWindow(v) as f32 / 96.0;
        let (an, al) = ((ANCHO as f32 * e) as i32, ((FILA * 5 + MARGEN * 2 - 4) as f32 * e) as i32);
        let (x, y) = donde(an, al);
        SetWindowPos(v, HWND_TOPMOST, x, y, an, al, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        V.store(v, Relaxed);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sistema::equipo::{Grafica, Memoria, Tarjeta};

    #[test]
    fn cifras() {
        let f = Foto { cpu: 12.0, memoria: Memoria { total: 100, libre: 25, ..Default::default() }, tarjetas: vec![Tarjeta { baja: 5e6, sube: 0.0, velocidad: 100_000_000, ..Default::default() }], graficas: vec![Grafica { uso: 40.0, grados: Some(61.4), ..Default::default() }], ..Default::default() };
        assert_eq!(cifra(&f, 1).1, 75.0);
        assert_eq!(cifra(&f, 3).1, 40.0, "de lo que da la conexión");
        assert!(cifra(&f, 4).0.ends_with("61 °C"));
        assert_eq!(cifra(&Foto::default(), 3).1, 0.0);
    }
}
