//! Lista de procesos en una sola llamada a Windows. Nada de aquí necesita permiso de administrador.

use std::collections::HashMap;
use std::ffi::c_void;

use windows_sys::Wdk::System::SystemInformation::NtQuerySystemInformation;
use windows_sys::Wdk::System::Threading::NtQueryInformationProcess;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Storage::FileSystem::{GetLogicalDrives, QueryDosDeviceW};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

pub fn ancha(x: &str) -> Vec<u16> {
    x.encode_utf16().chain([0]).collect()
}

pub fn texto(x: &[u16]) -> String {
    String::from_utf16_lossy(&x[..x.iter().position(|c| *c == 0).unwrap_or(x.len())])
}

/// Se cierra solo.
pub struct Mango(pub HANDLE);

impl Mango {
    pub fn proceso(pid: u32, permiso: u32) -> Option<Mango> {
        let h = unsafe { OpenProcess(permiso, 0, pid) };
        (!h.is_null()).then_some(Mango(h))
    }
}

impl Drop for Mango {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Lo que Windows cuenta de cada proceso, con contadores desde que se abrió.
#[derive(Clone, Debug, Default)]
pub struct Crudo {
    pub pid: u32,
    pub padre: u32,
    pub nombre: String,
    /// Junto con el pid identifica al proceso: Windows reutiliza los números.
    pub creado: i64,
    /// En centésimas de microsegundo.
    pub cpu: u64,
    /// La que solo usa él: la misma cifra que la columna «Memoria» de Windows.
    pub memoria: u64,
    pub reservada: u64,
    pub hilos: u32,
    pub identificadores: u32,
    pub leido: u64,
    pub escrito: u64,
    pub suspendido: bool,
}

#[repr(C)]
struct Cadena {
    largo: u16,
    maximo: u16,
    datos: *const u16,
}

#[repr(C)]
struct Entrada {
    siguiente: u32,
    hilos: u32,
    privada: i64,
    fallos: u32,
    hilos_max: u32,
    ciclos: u64,
    creado: i64,
    usuario: i64,
    nucleo: i64,
    nombre: Cadena,
    prioridad: i32,
    pid: usize,
    padre: usize,
    identificadores: u32,
    sesion: u32,
    clave: usize,
    virtual_max: usize,
    virtual_: usize,
    fallos_pagina: u32,
    conjunto_max: usize,
    conjunto: usize,
    cuotas: [usize; 4],
    paginacion: usize,
    paginacion_max: usize,
    privadas: usize,
    operaciones: [i64; 3],
    leido: i64,
    escrito: i64,
    otros: i64,
}

#[repr(C)]
struct Hilo {
    tiempos: [i64; 3],
    espera: u32,
    direccion: usize,
    cliente: [usize; 2],
    prioridades: [i32; 2],
    cambios: u32,
    estado: u32,
    motivo: u32,
}

const _: () = assert!(size_of::<Entrada>() == 256 && size_of::<Hilo>() == 80);

/// Un hilo de un programa, con su tiempo de procesador desde que nació.
#[derive(Clone, Debug)]
pub struct DeHilo {
    pub tid: u32,
    /// En centésimas de microsegundo.
    pub cpu: u64,
    pub prioridad: i32,
    /// Trabajando o a punto; si no, espera algo.
    pub activo: bool,
    pub parado: bool,
}

pub fn hilos(pid: u32) -> Vec<DeHilo> {
    let (mut b, mut v) = (vec![], vec![]);
    recorrer(&mut b, |e, h| {
        if e.pid as u32 == pid {
            v = h.iter().map(|h| DeHilo { tid: h.cliente[1] as u32, cpu: (h.tiempos[0] + h.tiempos[1]) as u64, prioridad: h.prioridades[0], activo: h.estado != 5, parado: h.estado == 5 && h.motivo == 5 }).collect();
        }
    });
    v
}

pub fn procesos(bloque: &mut Vec<u64>) -> Vec<Crudo> {
    let mut v = Vec::with_capacity(400);
    recorrer(bloque, |e, hilos| {
        let nombre = if e.nombre.datos.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(e.nombre.datos, e.nombre.largo as usize / 2) }) };
        v.push(Crudo {
            pid: e.pid as u32,
            padre: e.padre as u32,
            nombre,
            creado: e.creado,
            cpu: (e.usuario + e.nucleo) as u64,
            memoria: e.privada as u64,
            reservada: e.privadas as u64,
            hilos: e.hilos,
            identificadores: e.identificadores,
            leido: e.leido as u64,
            escrito: e.escrito as u64,
            suspendido: !hilos.is_empty() && hilos.iter().all(|h| h.estado == 5 && h.motivo == 5),
        });
    });
    v
}

/// `u64` para que el bloque quede alineado.
fn recorrer(bloque: &mut Vec<u64>, mut cada: impl FnMut(&Entrada, &[Hilo])) {
    if bloque.is_empty() {
        bloque.resize(64 * 1024, 0);
    }
    unsafe {
        loop {
            let mut hace_falta = 0;
            let r = NtQuerySystemInformation(5, bloque.as_mut_ptr().cast(), bloque.len() as u32 * 8, &mut hace_falta);
            if r == 0 {
                break;
            }
            if r != 0xC0000004u32 as i32 || bloque.len() > 32 << 20 {
                return;
            }
            bloque.resize((hace_falta as usize / 8 + 8192).max(bloque.len() * 5 / 4), 0);
        }
        let mut p = bloque.as_ptr().cast::<u8>();
        loop {
            let e = &*p.cast::<Entrada>();
            cada(e, std::slice::from_raw_parts(p.add(256).cast::<Hilo>(), e.hilos as usize));
            if e.siguiente == 0 {
                return;
            }
            p = p.add(e.siguiente as usize);
        }
    }
}

/// Bytes enviados y recibidos por un proceso desde que se abrió. Windows lleva la cuenta para calcular el gasto
/// de energía; no está documentado, así que `pruebas/comparar.ps1` lo contrasta con descargas de tamaño conocido.
pub fn red(h: &Mango) -> Option<u64> {
    let mut b = [0u64; 64];
    let mut n = 0;
    let r = unsafe { NtQueryInformationProcess(h.0, 76, b.as_mut_ptr().cast(), 0x110, &mut n) };
    (r == 0).then_some(b[11])
}

/// La orden completa con la que se abrió.
pub fn orden(pid: u32) -> Option<String> {
    let h = Mango::proceso(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut n = 0;
    unsafe {
        NtQueryInformationProcess(h.0, 60, std::ptr::null_mut(), 0, &mut n);
        let mut b = vec![0u64; n as usize / 8 + 2];
        if n == 0 || NtQueryInformationProcess(h.0, 60, b.as_mut_ptr().cast(), b.len() as u32 * 8, &mut n) != 0 {
            return None;
        }
        let c = &*b.as_ptr().cast::<Cadena>();
        Some(if c.datos.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(c.datos, c.largo as usize / 2)) })
    }
}

/// Traduce las rutas internas de Windows (`\Device\HarddiskVolume3\…`) a letras de unidad.
pub struct Rutas(Vec<(String, String)>);

impl Rutas {
    pub fn nuevas() -> Rutas {
        let letras = unsafe { GetLogicalDrives() };
        Rutas(
            (0..26u8)
                .filter(|i| letras >> i & 1 == 1)
                .filter_map(|i| {
                    let letra = format!("{}:", (b'A' + i) as char);
                    let mut b = [0u16; 512];
                    let n = unsafe { QueryDosDeviceW(ancha(&letra).as_ptr(), b.as_mut_ptr(), 512) };
                    (n > 0).then(|| (texto(&b) + "\\", letra + "\\"))
                })
                .collect(),
        )
    }

    fn traducir(&self, interna: &str) -> String {
        self.0.iter().find_map(|(d, l)| interna.strip_prefix(d.as_str()).map(|r| format!("{l}{r}"))).unwrap_or_else(|| interna.into())
    }

    /// Funciona con todos los procesos, incluidos los protegidos, porque no hace falta abrirlos.
    pub fn de(&self, pid: u32) -> Option<String> {
        #[repr(C)]
        struct Pedido {
            pid: usize,
            nombre: [usize; 2],
        }
        let mut b = vec![0u16; 1024];
        for _ in 0..2 {
            let mut p = Pedido { pid: pid as usize, nombre: [(b.len() * 2).min(65534) << 16, b.as_mut_ptr() as usize] };
            let r = unsafe { NtQuerySystemInformation(88, (&mut p as *mut Pedido).cast::<c_void>(), size_of::<Pedido>() as u32, std::ptr::null_mut()) };
            if r == 0 {
                let n = (p.nombre[0] & 0xFFFF) / 2;
                return (n > 0).then(|| self.traducir(&String::from_utf16_lossy(&b[..n])));
            }
            b.resize(32767, 0);
        }
        None
    }
}

/// Tiempo parado y total de cada hilo del procesador.
pub fn nucleos() -> Vec<(u64, u64)> {
    let mut b = vec![[0i64; 6]; 256];
    let mut n = 0;
    let r = unsafe { NtQuerySystemInformation(8, b.as_mut_ptr().cast(), (b.len() * 48) as u32, &mut n) };
    b.truncate(if r == 0 { n as usize / 48 } else { 0 });
    // Windows ya mete el tiempo parado dentro del tiempo de núcleo.
    b.iter().map(|x| (x[0] as u64, (x[1] + x[2]) as u64)).collect()
}

/// pid → servicios que lleva dentro.
pub fn servicios_por_pid() -> HashMap<u32, Vec<(String, String)>> {
    let mut m: HashMap<u32, Vec<_>> = HashMap::new();
    for s in crate::servicios::lista(true).unwrap_or_default() {
        if s.pid > 0 {
            m.entry(s.pid).or_default().push((s.id, s.nombre));
        }
    }
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn me_encuentro_en_la_lista() {
        let yo = std::process::id();
        let v = procesos(&mut vec![]);
        let p = v.iter().find(|p| p.pid == yo).unwrap();
        let exe = std::env::current_exe().unwrap();
        assert_eq!(p.nombre, exe.file_name().unwrap().to_string_lossy());
        assert!(p.memoria > 100_000 && p.hilos > 0 && !p.suspendido);
        assert_eq!(Rutas::nuevas().de(yo).unwrap().to_lowercase(), exe.to_string_lossy().to_lowercase());
        assert!(orden(yo).unwrap().contains("admintareas"));
        assert!(v.iter().any(|p| p.pid == 4 && p.nombre == "System"));
    }

    #[test]
    fn un_nucleo_por_hilo() {
        assert_eq!(nucleos().len(), std::thread::available_parallelism().unwrap().get());
    }
}
