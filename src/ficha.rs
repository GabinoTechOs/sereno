//! Nombre legible, fabricante e icono de cada programa. Se buscan en su propio hilo y se guardan mientras la app está abierta.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::SIZE;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Shell::{IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY, SIIGBF_ICONONLY};
use windows::core::{HSTRING, Interface};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows_sys::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;

use crate::sistema::nt::{Mango, ancha, texto};

pub const LADO: usize = 32;

#[derive(Default, Debug)]
pub struct Ficha {
    pub nombre: String,
    pub empresa: String,
    pub version: String,
    /// RGBA de 32×32.
    pub icono: Option<Vec<u8>>,
}

/// Aplicación de la Tienda a la que pertenece un proceso.
pub fn aplicacion(pid: u32) -> Option<String> {
    let h = Mango::proceso(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut b = [0u16; 512];
    let mut n = 512;
    (unsafe { GetApplicationUserModelId(h.0, &mut n, b.as_mut_ptr()) } == 0).then(|| texto(&b))
}

/// Primera aplicación de un paquete de la Tienda. `None` si ya no está instalado.
pub fn de_la_familia(familia: &str) -> Option<String> {
    use windows_sys::Win32::Storage::Packaging::Appx::*;
    unsafe {
        let f = ancha(familia);
        let (mut n, mut largo) = (0, 0);
        FindPackagesByPackageFamily(f.as_ptr(), PACKAGE_FILTER_HEAD, &mut n, std::ptr::null_mut(), &mut largo, std::ptr::null_mut(), std::ptr::null_mut());
        if n == 0 {
            return None;
        }
        let (mut nombres, mut letras) = (vec![std::ptr::null_mut(); n as usize], vec![0u16; largo as usize]);
        if FindPackagesByPackageFamily(f.as_ptr(), PACKAGE_FILTER_HEAD, &mut n, nombres.as_mut_ptr(), &mut largo, letras.as_mut_ptr(), std::ptr::null_mut()) != 0 {
            return None;
        }
        let mut p = std::ptr::null_mut();
        if OpenPackageInfoByFullName(nombres[0], 0, &mut p) != 0 {
            return None;
        }
        let (mut largo, mut n) = (0, 0);
        GetPackageApplicationIds(p, &mut largo, std::ptr::null_mut(), &mut n);
        let mut b = vec![0u64; largo as usize / 8 + 1];
        let r = GetPackageApplicationIds(p, &mut largo, b.as_mut_ptr().cast(), &mut n);
        ClosePackageInfo(p);
        // Una lista de punteros seguida de los textos.
        (r == 0 && n > 0).then(|| {
            let t = b[0] as *const u16;
            texto(std::slice::from_raw_parts(t, (b.as_ptr() as usize + largo as usize - t as usize) / 2))
        })
    }
}

#[derive(Clone)]
pub struct Fichas {
    hechas: Arc<Mutex<HashMap<String, Arc<Ficha>>>>,
    pedidas: Arc<Mutex<HashSet<String>>>,
    cola: Sender<String>,
}

impl Fichas {
    /// `aviso` se llama al terminar cada tanda.
    pub fn nuevas(aviso: impl Fn() + Send + 'static) -> Fichas {
        let (cola, pedidos) = channel::<String>();
        let hechas: Arc<Mutex<HashMap<String, Arc<Ficha>>>> = Default::default();
        let h = hechas.clone();
        std::thread::spawn(move || {
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
            while let Ok(mut clave) = pedidos.recv() {
                loop {
                    let f = Arc::new(leer(&clave));
                    h.lock().unwrap().insert(clave, f);
                    match pedidos.try_recv() {
                        Ok(c) => clave = c,
                        Err(_) => break,
                    }
                }
                aviso();
            }
        });
        Fichas { hechas, pedidas: Default::default(), cola }
    }

    /// La clave es la ruta del programa o, en las de la Tienda, `app:` y su identificador.
    pub fn de(&self, clave: &str) -> Option<Arc<Ficha>> {
        if clave.is_empty() {
            return None;
        }
        if let Some(f) = self.hechas.lock().unwrap().get(clave) {
            return Some(f.clone());
        }
        if self.pedidas.lock().unwrap().insert(clave.into()) {
            let _ = self.cola.send(clave.into());
        }
        None
    }
}

fn leer(clave: &str) -> Ficha {
    let mut f = Ficha::default();
    let destino = match clave.strip_prefix("app:") {
        Some(id) => format!("shell:AppsFolder\\{id}"),
        None => {
            (f.nombre, f.empresa, f.version) = datos(clave);
            clave.to_string()
        }
    };
    unsafe {
        if let Ok(x) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(destino.as_str()), None) {
            if clave.starts_with("app:")
                && let Ok(n) = x.GetDisplayName(SIGDN_NORMALDISPLAY)
            {
                f.nombre = n.to_string().unwrap_or_default();
                windows::Win32::System::Com::CoTaskMemFree(Some(n.0.cast()));
            }
            if let Ok(i) = x.cast::<IShellItemImageFactory>() {
                // Windows contesta a veces que todavía no lo tiene: se le vuelve a pedir.
                let imagen = (0..10).find_map(|vez| match i.GetImage(SIZE { cx: LADO as i32, cy: LADO as i32 }, SIIGBF_ICONONLY) {
                    Err(e) if e.code().0 as u32 == 0x8000_000A && vez < 9 => {
                        std::thread::sleep(std::time::Duration::from_millis(30));
                        None
                    }
                    r => Some(r),
                });
                if let Some(Ok(b)) = imagen {
                    f.icono = puntos(b.0);
                    DeleteObject(b.0);
                }
            }
        }
    }
    f
}

/// De la imagen de Windows (color ya multiplicado por la transparencia) a RGBA igual de multiplicado, que es lo que usa egui.
fn puntos(b: HBITMAP) -> Option<Vec<u8>> {
    unsafe {
        let mut i: BITMAPINFO = std::mem::zeroed();
        i.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: LADO as i32, biHeight: -(LADO as i32), biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut v = vec![0u8; LADO * LADO * 4];
        let dc = GetDC(std::ptr::null_mut());
        let n = GetDIBits(dc, b, 0, LADO as u32, v.as_mut_ptr().cast(), &mut i, DIB_RGB_COLORS);
        ReleaseDC(std::ptr::null_mut(), dc);
        if n == 0 {
            return None;
        }
        // Algunos iconos antiguos vienen sin transparencia: todo a cero significa opaco.
        let opaco = v.chunks(4).all(|p| p[3] == 0);
        v.chunks_mut(4).for_each(|p| {
            p.swap(0, 2);
            if opaco {
                p[3] = 255;
            }
        });
        Some(v)
    }
}

/// Descripción, empresa y versión que el fabricante escribió en el archivo.
fn datos(ruta: &str) -> (String, String, String) {
    unsafe {
        let r = ancha(ruta);
        let n = GetFileVersionInfoSizeW(r.as_ptr(), std::ptr::null_mut());
        let mut b = vec![0u8; n as usize];
        if n == 0 || GetFileVersionInfoW(r.as_ptr(), 0, n, b.as_mut_ptr().cast()) == 0 {
            return Default::default();
        }
        let valor = |k: &str| {
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            (VerQueryValueW(b.as_ptr().cast(), ancha(k).as_ptr(), &mut p, &mut n) != 0 && n > 0).then(|| (p, n as usize))
        };
        let (idioma, pagina) = match valor("\\VarFileInfo\\Translation") {
            Some((p, n)) if n >= 4 => (*p.cast::<u16>(), *p.cast::<u16>().add(1)),
            _ => (0x409, 0x4B0),
        };
        let campo = |k: &str| {
            for (i, p) in [(idioma, pagina), (0x409, 0x4B0), (0x409, 0x4E4)] {
                if let Some((p, n)) = valor(&format!("\\StringFileInfo\\{i:04x}{p:04x}\\{k}")) {
                    let t = texto(std::slice::from_raw_parts(p.cast::<u16>(), n)).trim().to_string();
                    if !t.is_empty() {
                        return t;
                    }
                }
            }
            String::new()
        };
        (campo("FileDescription"), campo("CompanyName"), campo("FileVersion"))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_bloc_de_notas_tiene_cara() {
        let f = std::thread::spawn(|| {
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
            leer("C:\\Windows\\System32\\cmd.exe")
        })
        .join()
        .unwrap();
        assert!(f.empresa.contains("Microsoft") && !f.nombre.is_empty(), "{f:?}");
        assert!(f.icono.unwrap().chunks(4).any(|p| p[3] > 0));
        assert_eq!(datos("C:\\no\\existe.exe").0, "");
    }
}
