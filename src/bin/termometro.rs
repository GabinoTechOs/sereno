//! El termómetro: la única pieza de Sereno que habla con PawnIO. Es un servicio de Windows que solo se abre mientras
//! Sereno mira la temperatura, y se cierra solo al minuto de que nadie pregunte.
//!
//! Quien puede usar PawnIO puede hacer casi de todo con el equipo. Por eso esta pieza no recibe órdenes: entrega la
//! temperatura del procesador y nada más. Lo que lee está escrito aquí y no se puede cambiar desde fuera.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../termico.rs"]
#[allow(dead_code)]
mod termico;

use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::*;
use windows_sys::Win32::System::Pipes::*;
use windows_sys::Win32::System::Services::*;
use windows_sys::Win32::System::Threading::*;

use termico::Falta;

const SIN_NADIE: u32 = 60_000;
/// Solo el sistema lo maneja; quien haya iniciado sesión solo puede leer.
const QUIEN_LEE: &str = "D:P(A;;GA;;;SY)(A;;GR;;;IU)";
/// Las demás herramientas de este tipo se turnan con esta misma señal.
const TURNO: &str = "Global\\Access_PCI";
const CARGAR: u32 = 41394 << 16 | 0x821 << 2;
const LLAMAR: u32 = 41394 << 16 | 0x841 << 2;

fn ancha(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}

struct Mango(HANDLE);
impl Mango {
    fn de(h: HANDLE) -> Option<Mango> {
        (!h.is_null() && h != INVALID_HANDLE_VALUE).then_some(Mango(h))
    }
}
impl Drop for Mango {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Permisos escritos como los entiende Windows. No se liberan: hay dos y duran lo que el programa.
fn permisos(t: &str) -> Option<SECURITY_ATTRIBUTES> {
    let mut d = null_mut();
    let bien = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(ancha(t).as_ptr(), SDDL_REVISION_1, &mut d, null_mut()) } != 0;
    bien.then_some(SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d, bInheritHandle: 0 })
}

struct Lector {
    h: Mango,
    turno: Mango,
    ajuste: f32,
}

impl Lector {
    fn abrir() -> Result<Lector, Falta> {
        let ajuste = termico::ajuste().ok_or(Falta::Lectura)?;
        let modulo = std::env::current_exe().ok().and_then(|r| std::fs::read(r.with_file_name(termico::MODULO)).ok()).ok_or(Falta::Modulo)?;
        unsafe {
            let h = Mango::de(CreateFileW(ancha(r"\\?\GLOBALROOT\Device\PawnIO").as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut())).ok_or(Falta::Controlador)?;
            let mut n = 0;
            // PawnIO comprueba la firma del módulo antes de aceptarlo.
            if DeviceIoControl(h.0, CARGAR, modulo.as_ptr().cast(), modulo.len() as u32, null_mut(), 0, &mut n, null_mut()) == 0 {
                return Err(Falta::Modulo);
            }
            let quien = permisos("D:(A;;GA;;;SY)(A;;GA;;;BA)").ok_or(Falta::Lectura)?;
            let turno = Mango::de(CreateMutexW(&quien, 0, ancha(TURNO).as_ptr())).ok_or(Falta::Lectura)?;
            Ok(Lector { h, turno, ajuste })
        }
    }

    fn una(&self) -> Option<f32> {
        let mut pregunta = [0u64; 5];
        let nombre = b"ioctl_read_smn";
        unsafe { std::ptr::copy_nonoverlapping(nombre.as_ptr(), pregunta.as_mut_ptr().cast(), nombre.len()) };
        pregunta[4] = termico::SITIO;
        let (mut v, mut n) = (0u64, 0);
        let bien = unsafe { DeviceIoControl(self.h.0, LLAMAR, pregunta.as_ptr().cast(), 40, (&raw mut v).cast(), 8, &mut n, null_mut()) } != 0;
        if bien && n == 8 { termico::grados(v as u32, self.ajuste) } else { None }
    }

    /// Dos lecturas seguidas que se parezcan: si otra herramienta se cruza por medio, sale un número cualquiera.
    fn leer(&self) -> Result<f32, Falta> {
        unsafe {
            if ![WAIT_OBJECT_0, WAIT_ABANDONED].contains(&WaitForSingleObject(self.turno.0, 100)) {
                return Err(Falta::Lectura);
            }
            let v = (self.una(), self.una());
            ReleaseMutex(self.turno.0);
            match v {
                (Some(a), Some(b)) if (a - b).abs() < 10.0 => Ok(b),
                _ => Err(Falta::Lectura),
            }
        }
    }
}

/// Espera a que acabe algo que va por su cuenta en el tubo. `false` si se pasa el tiempo o hay que parar.
unsafe fn acaba(t: &Mango, o: &OVERLAPPED, parar: HANDLE, espera: u32) -> bool {
    unsafe {
        let r = WaitForMultipleObjects(2, [parar, o.hEvent].as_ptr(), 0, espera);
        if r != WAIT_OBJECT_0 + 1 {
            CancelIoEx(t.0, o);
        }
        let mut n = 0;
        GetOverlappedResult(t.0, o, &mut n, 1);
        r == WAIT_OBJECT_0 + 1
    }
}

/// Entrega la temperatura a quien se conecte, hasta que se pida parar o nadie pregunte en un rato.
fn servir(tubo: &str, parar: HANDLE, sin_nadie: u32, mut leer: impl FnMut() -> Result<f32, Falta>) -> Option<()> {
    let quien = permisos(QUIEN_LEE)?;
    unsafe {
        let t = Mango::de(CreateNamedPipeW(ancha(tubo).as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 64, 64, 0, &quien))?;
        let aviso = Mango::de(CreateEventW(null(), 1, 0, null()))?;
        let nuevo = || {
            ResetEvent(aviso.0);
            OVERLAPPED { hEvent: aviso.0, ..std::mem::zeroed() }
        };
        loop {
            let mut o = nuevo();
            if ConnectNamedPipe(t.0, &mut o) == 0 {
                match GetLastError() {
                    ERROR_PIPE_CONNECTED => {}
                    ERROR_IO_PENDING if acaba(&t, &o, parar, sin_nadie) => {}
                    // Se fue antes de atenderle.
                    ERROR_NO_DATA => {}
                    _ => return Some(()),
                }
            }
            let dato = termico::escribir(leer());
            let mut o = nuevo();
            if WriteFile(t.0, dato.as_ptr(), 8, null_mut(), &mut o) != 0 || GetLastError() == ERROR_IO_PENDING && acaba(&t, &o, parar, 300) {
                // No espera que le digan nada: así se entera de que ya lo ha leído y se ha ido.
                let mut o = nuevo();
                let mut nada = 0u8;
                if ReadFile(t.0, &mut nada, 1, null_mut(), &mut o) == 0 && GetLastError() == ERROR_IO_PENDING {
                    acaba(&t, &o, parar, 500);
                }
            }
            DisconnectNamedPipe(t.0);
            if WaitForSingleObject(parar, 0) == WAIT_OBJECT_0 {
                return Some(());
            }
        }
    }
}

static PARAR: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(null_mut());

unsafe extern "system" fn mandos(que: u32, _: u32, _: *mut std::ffi::c_void, _: *mut std::ffi::c_void) -> u32 {
    match que {
        SERVICE_CONTROL_STOP => {
            unsafe { SetEvent(PARAR.load(Relaxed)) };
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => ERROR_CALL_NOT_IMPLEMENTED,
    }
}

unsafe extern "system" fn servicio(_: u32, _: *mut *mut u16) {
    unsafe {
        PARAR.store(CreateEventW(null(), 1, 0, null()), Relaxed);
        let h = RegisterServiceCtrlHandlerExW(ancha(termico::SERVICIO).as_ptr(), Some(mandos), null());
        if h.is_null() {
            return;
        }
        let decir = |estado: u32| {
            let e = SERVICE_STATUS { dwServiceType: SERVICE_WIN32_OWN_PROCESS, dwCurrentState: estado, dwControlsAccepted: if estado == SERVICE_RUNNING { SERVICE_ACCEPT_STOP } else { 0 }, dwWin32ExitCode: 0, dwServiceSpecificExitCode: 0, dwCheckPoint: 0, dwWaitHint: 0 };
            SetServiceStatus(h, &e);
        };
        decir(SERVICE_RUNNING);
        let mut lector = None;
        servir(termico::TUBO, PARAR.load(Relaxed), SIN_NADIE, || {
            if lector.is_none() {
                lector = Some(Lector::abrir()?);
            }
            lector.as_ref().unwrap().leer()
        });
        drop(lector);
        decir(SERVICE_STOPPED);
    }
}

fn main() {
    let mut nombre = ancha(termico::SERVICIO);
    let tabla = [SERVICE_TABLE_ENTRYW { lpServiceName: nombre.as_mut_ptr(), lpServiceProc: Some(servicio) }, unsafe { std::mem::zeroed() }];
    // Abierto a mano no hace nada: solo lo puede arrancar Windows.
    unsafe { StartServiceCtrlDispatcherW(tabla.as_ptr()) };
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn solo_entrega() {
        let tubo = format!(r"\\.\pipe\Sereno.Prueba.{}", std::process::id());
        let (parar, t) = (unsafe { CreateEventW(null(), 1, 0, null()) } as usize, tubo.clone());
        let h = std::thread::spawn(move || {
            let mut n = 0;
            servir(&t, parar as HANDLE, 1500, || {
                n += 1;
                if n == 2 { Err(Falta::Controlador) } else { Ok(50.0 + n as f32) }
            })
        });
        let pedir = || {
            for _ in 0..100 {
                if let Ok(mut f) = std::fs::File::open(&tubo) {
                    let mut b = [0u8; 8];
                    f.read_exact(&mut b).unwrap();
                    return termico::leer(&b);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("no abre")
        };
        assert_eq!(pedir(), Ok(51.0));
        assert_eq!(pedir(), Err(Falta::Controlador));
        // Quien se queda enganchado no deja fuera a los demás.
        let pesado = loop {
            if let Ok(f) = std::fs::File::open(&tubo) {
                break f;
            }
        };
        std::thread::sleep(std::time::Duration::from_millis(700));
        assert_eq!(pedir(), Ok(54.0));
        drop(pesado);
        // Nadie sin permiso puede mandarle nada.
        for _ in 0..20 {
            match std::fs::OpenOptions::new().read(true).write(true).open(&tubo) {
                Ok(mut f) => assert!(f.write(b"x").is_err() || unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() } != 0),
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    continue;
                }
                Err(e) => assert_eq!(e.raw_os_error(), Some(ERROR_ACCESS_DENIED as i32)),
            }
            break;
        }
        assert_eq!(h.join().unwrap(), Some(()), "se cierra solo cuando nadie pregunta");
    }

    #[test]
    fn sin_pawnio_lo_dice() {
        if !std::path::Path::new(r"C:\Windows\System32\drivers\PawnIO.sys").exists() {
            assert!(Lector::abrir().is_err());
        }
    }
}
