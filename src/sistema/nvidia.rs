//! Vatios de las gráficas NVIDIA. Windows solo da el tanto por ciento; la cifra la da la biblioteca que instala el propio
//! controlador. Solo se pregunta mientras se mira la gráfica, para no despertarla en un portátil.

use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows_sys::Win32::System::LibraryLoader::*;

use super::nt::ancha;

pub static MIRAN: AtomicBool = AtomicBool::new(false);

type Cual = *mut c_void;

struct Nvml {
    placas: Vec<(String, usize)>,
    vatios: unsafe extern "C" fn(Cual, *mut u32) -> i32,
}

static NVML: OnceLock<Option<Nvml>> = OnceLock::new();

impl Nvml {
    fn nueva() -> Option<Nvml> {
        unsafe {
            // Solo la de Windows, no una que haya en otra carpeta.
            let m = LoadLibraryExW(ancha("nvml.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if m.is_null() {
                return None;
            }
            let f = |n: &CStr| GetProcAddress(m, n.as_ptr().cast());
            let empezar: unsafe extern "C" fn() -> i32 = std::mem::transmute(f(c"nvmlInit_v2")?);
            let cuantas: unsafe extern "C" fn(*mut u32) -> i32 = std::mem::transmute(f(c"nvmlDeviceGetCount_v2")?);
            let una: unsafe extern "C" fn(u32, *mut Cual) -> i32 = std::mem::transmute(f(c"nvmlDeviceGetHandleByIndex_v2")?);
            let nombre: unsafe extern "C" fn(Cual, *mut c_char, u32) -> i32 = std::mem::transmute(f(c"nvmlDeviceGetName")?);
            let vatios: unsafe extern "C" fn(Cual, *mut u32) -> i32 = std::mem::transmute(f(c"nvmlDeviceGetPowerUsage")?);
            let mut n = 0;
            if empezar() != 0 || cuantas(&mut n) != 0 {
                return None;
            }
            let placas = (0..n)
                .filter_map(|i| {
                    let (mut h, mut b) = (std::ptr::null_mut(), [0 as c_char; 96]);
                    let bien = una(i, &mut h) == 0 && nombre(h, b.as_mut_ptr(), 95) == 0;
                    bien.then(|| (CStr::from_ptr(b.as_ptr()).to_string_lossy().into_owned(), h as usize))
                })
                .collect();
            Some(Nvml { placas, vatios })
        }
    }
}

pub fn vatios(nombre: &str) -> Option<f32> {
    if !MIRAN.load(Relaxed) || !nombre.to_uppercase().contains("NVIDIA") {
        return None;
    }
    let n = NVML.get_or_init(Nvml::nueva).as_ref()?;
    // Con dos iguales no se sabe cuál es cuál: mejor callar.
    let mut v = n.placas.iter().filter(|p| p.0 == nombre);
    let (h, None) = (v.next()?.1, v.next()) else { return None };
    let mut mw = 0;
    (unsafe { (n.vatios)(h as Cual, &mut mw) } == 0 && (1..2_000_000).contains(&mw)).then(|| mw as f32 / 1000.0)
}
