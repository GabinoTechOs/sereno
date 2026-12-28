//! Lo que hay dentro de un programa: piezas, hilos, archivos abiertos, prioridad, núcleos y firma. Solo se mira al pedirlo.

use std::os::windows::io::AsRawHandle;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use windows_sys::Wdk::System::Threading::NtQueryInformationProcess;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Cryptography::Catalog::*;
use windows_sys::Win32::Security::Cryptography::CertGetNameStringW;
use windows_sys::Win32::Security::WinTrust::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::System::Threading::*;

use super::nt::{DeHilo, Mango, ancha, texto};

/// `None` si Windows no deja mirarlo sin permiso de administrador.
#[derive(Default, Clone, Debug)]
pub struct Detalle {
    /// Nombre, ruta y tamaño en memoria de cada pieza cargada.
    pub piezas: Option<Vec<(String, String, u64)>>,
    pub archivos: Option<Vec<String>>,
    /// Con el nombre que le puso el programa, si le puso.
    pub hilos: Vec<(DeHilo, String)>,
}

pub fn detalle(pid: u32) -> Detalle {
    Detalle { piezas: piezas(pid), archivos: archivos(pid), hilos: super::nt::hilos(pid).into_iter().map(|h| { let n = nombre_de_hilo(h.tid); (h, n) }).collect() }
}

fn nombre_de_hilo(tid: u32) -> String {
    unsafe {
        let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, tid);
        if h.is_null() {
            return String::new();
        }
        let h = Mango(h);
        let mut p = std::ptr::null_mut();
        if GetThreadDescription(h.0, &mut p) < 0 || p.is_null() {
            return String::new();
        }
        let n = (0..256).take_while(|i| *p.add(*i) != 0).count();
        let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        LocalFree(p.cast());
        t
    }
}

fn piezas(pid: u32) -> Option<Vec<(String, String, u64)>> {
    let h = Mango::proceso(pid, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ)?;
    unsafe {
        let mut m: Vec<HMODULE> = vec![std::ptr::null_mut(); 1024];
        loop {
            let (caben, mut hay) = ((m.len() * size_of::<HMODULE>()) as u32, 0);
            if K32EnumProcessModulesEx(h.0, m.as_mut_ptr(), caben, &mut hay, LIST_MODULES_ALL) == 0 {
                return None;
            }
            let n = hay as usize / size_of::<HMODULE>();
            if n <= m.len() {
                m.truncate(n);
                break;
            }
            m.resize(n + 64, std::ptr::null_mut());
        }
        let mut v: Vec<_> = m
            .into_iter()
            .filter_map(|x| {
                let mut b = [0u16; 1024];
                if K32GetModuleFileNameExW(h.0, x, b.as_mut_ptr(), 1024) == 0 {
                    return None;
                }
                let mut i: MODULEINFO = std::mem::zeroed();
                K32GetModuleInformation(h.0, x, &mut i, size_of::<MODULEINFO>() as u32);
                let r = texto(&b);
                Some((r.rsplit('\\').next().unwrap_or("").to_string(), r, i.SizeOfImage as u64))
            })
            .collect();
        v.sort_by_cached_key(|x| x.0.to_lowercase());
        Some(v)
    }
}

/// Los recursos que tiene abiertos un proceso: su número dentro de él y de qué clase es.
fn mangos(h: HANDLE) -> Option<Vec<(usize, u32)>> {
    let mut b = vec![0u64; 8192];
    loop {
        let mut n = 0;
        let r = unsafe { NtQueryInformationProcess(h, 51, b.as_mut_ptr().cast(), b.len() as u32 * 8, &mut n) };
        match r as u32 {
            0 => break,
            0xC0000004 if b.len() < 8 << 20 => b.resize((n as usize / 8 + 1024).max(b.len() * 2), 0),
            _ => return None,
        }
    }
    // Dos números de cabecera y, por cada uno, cinco: mango, cuántos, referencias, permiso y clase, y atributos.
    Some(b[2..].chunks_exact(5).take(b[0] as usize).map(|x| (x[0] as usize, (x[3] >> 32) as u32)).collect())
}

/// Nombre de un archivo a partir de su mango. Con las tuberías puede quedarse esperando para siempre: por eso va en otro hilo.
fn nombre(proceso: HANDLE, m: usize) -> Option<String> {
    unsafe {
        let mut c = std::ptr::null_mut();
        if DuplicateHandle(proceso, m as HANDLE, GetCurrentProcess(), &mut c, 0, 0, DUPLICATE_SAME_ACCESS) == 0 {
            return None;
        }
        let c = Mango(c);
        if GetFileType(c.0) != FILE_TYPE_DISK {
            return None;
        }
        let mut b = vec![0u16; 2048];
        let n = GetFinalPathNameByHandleW(c.0, b.as_mut_ptr(), 2048, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS) as usize;
        (n > 0 && n < b.len()).then(|| String::from_utf16_lossy(&b[..n])).map(|t| t.strip_prefix(r"\\?\UNC\").map(|r| format!(r"\\{r}")).unwrap_or_else(|| t.trim_start_matches(r"\\?\").to_string()))
    }
}

fn archivos(pid: u32) -> Option<Vec<String>> {
    let abrir = || Mango::proceso(pid, PROCESS_QUERY_INFORMATION | PROCESS_DUP_HANDLE);
    // La clase «archivo» cambia de número con cada Windows: se averigua con uno propio.
    let mio = std::fs::File::open(std::env::current_exe().ok()?).ok()?;
    let clase = mangos(unsafe { GetCurrentProcess() })?.into_iter().find(|m| m.0 == mio.as_raw_handle() as usize)?.1;
    let mut cola: Vec<usize> = mangos(abrir()?.0)?.into_iter().filter(|m| m.1 == clase).map(|m| m.0).collect();
    let mut v = vec![];
    let mut atascos = 0;
    while !cola.is_empty() && atascos < 6 {
        let (tx, rx) = channel();
        let (h, suyos) = (abrir()?, std::mem::take(&mut cola));
        let quedan = suyos.clone();
        let suelto = h.0 as usize;
        std::mem::forget(h);
        std::thread::spawn(move || {
            let h = Mango(suelto as HANDLE);
            for m in suyos {
                if tx.send(nombre(h.0, m)).is_err() {
                    return;
                }
            }
        });
        let mut hechos = 0;
        loop {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(n) => {
                    hechos += 1;
                    v.extend(n);
                }
                Err(RecvTimeoutError::Disconnected) => break,
                // Ese se ha atascado: se salta y se sigue con los demás en otro hilo.
                Err(RecvTimeoutError::Timeout) => {
                    atascos += 1;
                    cola = quedan[(hechos + 1).min(quedan.len())..].to_vec();
                    break;
                }
            }
        }
    }
    v.sort_by_cached_key(|x| x.to_lowercase());
    v.dedup();
    Some(v)
}

// ---------------------------------------------------------------- Clase de programa y firma

/// Si es de 32 bits. `None` si no se deja mirar.
pub fn de_32_bits(pid: u32) -> Option<bool> {
    let h = Mango::proceso(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let (mut suya, mut maquina) = (0, 0);
    // Solo dice algo si el programa es de otra clase que el equipo: 0x14C son 32 bits.
    (unsafe { IsWow64Process2(h.0, &mut suya, &mut maquina) } != 0).then_some(suya == 0x14C || suya == 0x1C4)
}

/// Núcleos en los que puede trabajar y los que hay, un bit por cada uno.
pub fn nucleos(pid: u32) -> Option<(u64, u64)> {
    let h = Mango::proceso(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let (mut suyos, mut todos) = (0, 0);
    (unsafe { GetProcessAffinityMask(h.0, &mut suyos, &mut todos) } != 0 && todos != 0).then_some((suyos as u64, todos as u64))
}

pub fn prioridad(pid: u32) -> Option<u32> {
    let h = Mango::proceso(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    Some(unsafe { GetPriorityClass(h.0) }).filter(|p| *p != 0)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Firma {
    /// Quién lo firma.
    De(String),
    Sin,
    /// Lleva firma, pero no vale: ha caducado, no es de fiar o el archivo ha cambiado.
    Mala,
}

/// Comprueba la firma sin conectarse a internet.
pub fn firma(ruta: &str) -> Option<Firma> {
    let f = std::fs::File::open(ruta).ok()?;
    let r = ancha(ruta);
    unsafe {
        let mut a: WINTRUST_FILE_INFO = std::mem::zeroed();
        a.cbStruct = size_of_val(&a) as u32;
        a.pcwszFilePath = r.as_ptr();
        a.hFile = f.as_raw_handle();
        let mut d = datos(WTD_CHOICE_FILE);
        d.Anonymous.pFile = &mut a;
        match comprobar(&mut d) {
            // TRUST_E_NOSIGNATURE y las dos formas de «esto no se firma por dentro».
            Err(0x800B0100 | 0x800B0003 | 0x800B0001) => Some(en_catalogo(&f, &r).unwrap_or(Firma::Sin)),
            Err(_) => Some(Firma::Mala),
            Ok(n) => Some(Firma::De(n)),
        }
    }
}

fn datos(que: u32) -> WINTRUST_DATA {
    let mut d: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    d.cbStruct = size_of_val(&d) as u32;
    d.dwUIChoice = WTD_UI_NONE;
    d.fdwRevocationChecks = WTD_REVOKE_NONE;
    d.dwUnionChoice = que;
    d.dwStateAction = WTD_STATEACTION_VERIFY;
    d.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE;
    d
}

unsafe fn comprobar(d: &mut WINTRUST_DATA) -> Result<String, u32> {
    let mut accion = windows_sys::core::GUID::from_u128(0x00AAC56B_CD44_11D0_8CC2_00C04FC295EE);
    unsafe {
        let r = WinVerifyTrust(INVALID_HANDLE_VALUE, &mut accion, (&raw mut *d).cast()) as u32;
        let mut quien = String::new();
        if r == 0 {
            let p = WTHelperProvDataFromStateData(d.hWVTStateData);
            let s = if p.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(p, 0, 0, 0) };
            let c = if s.is_null() { std::ptr::null_mut() } else { WTHelperGetProvCertFromChain(s, 0) };
            if !c.is_null() {
                let mut b = [0u16; 256];
                // 4: el nombre que se enseña a las personas.
                CertGetNameStringW((*c).pCert, 4, 0, std::ptr::null(), b.as_mut_ptr(), 256);
                quien = texto(&b);
            }
        }
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(INVALID_HANDLE_VALUE, &mut accion, (&raw mut *d).cast());
        if r == 0 { Ok(quien) } else { Err(r) }
    }
}

/// Casi todo lo de Windows no va firmado por dentro: su huella está en una lista firmada.
unsafe fn en_catalogo(f: &std::fs::File, ruta: &[u16]) -> Option<Firma> {
    unsafe {
        let mut admin = 0;
        if CryptCATAdminAcquireContext2(&mut admin, std::ptr::null(), ancha("SHA256").as_ptr(), std::ptr::null(), 0) == 0 {
            return None;
        }
        let (mut huella, mut n) = ([0u8; 64], 64);
        let mut salida = None;
        if CryptCATAdminCalcHashFromFileHandle2(admin, f.as_raw_handle(), &mut n, huella.as_mut_ptr(), 0) != 0 {
            let c = CryptCATAdminEnumCatalogFromHash(admin, huella.as_ptr(), n, 0, std::ptr::null_mut());
            let mut i: CATALOG_INFO = std::mem::zeroed();
            i.cbStruct = size_of_val(&i) as u32;
            if c != 0 && CryptCATCatalogInfoFromContext(c, &mut i, 0) != 0 {
                let etiqueta = ancha(&huella[..n as usize].iter().map(|x| format!("{x:02X}")).collect::<String>());
                let mut k: WINTRUST_CATALOG_INFO = std::mem::zeroed();
                k.cbStruct = size_of_val(&k) as u32;
                k.pcwszCatalogFilePath = i.wszCatalogFile.as_ptr();
                k.pcwszMemberTag = etiqueta.as_ptr();
                k.pcwszMemberFilePath = ruta.as_ptr();
                k.hMemberFile = f.as_raw_handle();
                (k.pbCalculatedFileHash, k.cbCalculatedFileHash) = (huella.as_mut_ptr(), n);
                k.hCatAdmin = admin;
                let mut d = datos(WTD_CHOICE_CATALOG);
                d.Anonymous.pCatalog = &mut k;
                salida = Some(comprobar(&mut d).map_or(Firma::Mala, Firma::De));
            }
            if c != 0 {
                CryptCATAdminReleaseCatalogContext(admin, c, 0);
            }
        }
        CryptCATAdminReleaseContext(admin, 0);
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn por_dentro() {
        let r = std::env::temp_dir().join(format!("sereno-abierto-{}.txt", std::process::id()));
        let _f = std::fs::File::create(&r).unwrap();
        // Una tubería en la que nadie escribe: preguntar por ella no debe dejarlo colgado.
        let mut hijo = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let t = std::time::Instant::now();
        let d = detalle(std::process::id());
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
        let n = r.file_name().unwrap().to_string_lossy().to_string();
        assert!(d.archivos.as_ref().unwrap().iter().any(|x| x.ends_with(&n)), "{:?}", d.archivos);
        assert!(d.piezas.unwrap().iter().any(|x| x.0.eq_ignore_ascii_case("ntdll.dll") && x.2 > 100_000));
        assert!(!d.hilos.is_empty() && d.hilos.iter().any(|h| h.0.activo));
        let d = detalle(hijo.id());
        assert!(d.archivos.is_some() && d.piezas.is_some());
        hijo.kill().unwrap();
        hijo.wait().unwrap();
        drop(_f);
        std::fs::remove_file(r).unwrap();
        assert!(detalle(4).archivos.is_none(), "el núcleo no se deja mirar");
    }

    #[test]
    fn clase_y_firma() {
        let yo = std::process::id();
        assert_eq!(de_32_bits(yo), Some(cfg!(target_pointer_width = "32")));
        assert_eq!(prioridad(yo), prioridad(yo).filter(|p| [0x20, 0x40, 0x80, 0x100, 0x4000, 0x8000].contains(p)));
        assert!(nucleos(yo).unwrap().1.count_ones() > 0);
        // Notepad va en una lista; el Explorador lleva la firma dentro. Esta prueba no lleva ninguna.
        for r in ["C:\\Windows\\System32\\cmd.exe", "C:\\Windows\\explorer.exe"] {
            let Some(Firma::De(n)) = firma(r) else { panic!("{r}: {:?}", firma(r)) };
            assert!(n.contains("Microsoft"), "{n}");
        }
        assert_eq!(firma(&std::env::current_exe().unwrap().display().to_string()), Some(Firma::Sin));
        assert_eq!(firma("C:\\no\\existe.exe"), None);
    }
}
