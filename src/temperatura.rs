//! La temperatura del procesador. Windows no la da: hace falta PawnIO, un controlador de otra gente. Apagada de fábrica,
//! y fuera de la edición de la Tienda.
//!
//! Sereno sigue sin permisos: pregunta a una pieza aparte (`src/bin/termometro.rs`), que es la que puede leerla. Todo lo
//! que se descarga es la versión que se ha revisado, con su huella escrita aquí: si cambia, no se instala.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Pipes::WaitNamedPipeW;
use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows_sys::Win32::System::Services::*;

use crate::acciones::{Fallo, con_permiso};
use crate::idiomas::{tr, trf};
use crate::servicios::{Llave, gestor};
use crate::sistema::detalle::{Firma, firma};
use crate::sistema::nt::{Mango, ancha};
use crate::termico::{self, Falta, SERVICIO};
use crate::version::{pedir, sha256};

pub const PAGINA_PAWNIO: &str = "https://pawnio.eu/";
pub const VERSION_PAWNIO: &str = "2.2.0";
const INSTALADOR: (&str, &str, &str) = ("PawnIO_setup.exe", "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe", "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032");
const MODULOS: (&str, &str, &str) = ("modulos.zip", "https://github.com/namazso/PawnIO.Modules/releases/download/0.2.12/release_0_2_12.zip", "09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d");
const TERMOMETRO: &str = "SerenoTermometro.exe";
/// Está si PawnIO lo puso Sereno: si ya estaba, no es suyo y no se ofrece quitarlo.
const MARCA: &str = "pawnio-lo-puso-sereno.txt";
/// El sistema y los administradores, todo; los demás solo pueden verlo y arrancarlo.
const QUIEN_ARRANCA: &str = "D:(A;;CCLCSWRPWPDTLOCRRC;;;SY)(A;;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;BA)(A;;CCLCRPRC;;;IU)";

/// Si este PC puede: ni la edición de la Tienda ni los procesadores que no se saben leer.
pub fn se_puede() -> bool {
    !crate::tienda::es() && termico::ajuste().is_some()
}

fn abrir(permiso: u32) -> Result<Llave, Fallo> {
    let g = gestor(SC_MANAGER_CONNECT).ok_or_else(Fallo::ultimo)?;
    let s = Llave(unsafe { OpenServiceW(g.0, ancha(SERVICIO).as_ptr(), permiso) });
    if s.0.is_null() { Err(Fallo::ultimo()) } else { Ok(s) }
}

pub fn puesta() -> bool {
    !crate::tienda::es() && abrir(SERVICE_QUERY_STATUS).is_ok()
}

/// Solo para administradores: nadie más puede cambiar lo que hay dentro.
fn carpeta() -> PathBuf {
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath};
    // Preguntando a Windows y no al entorno, que lo puede cambiar cualquiera.
    let mut p = std::ptr::null_mut();
    unsafe {
        SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut p);
        let n = (0..).take_while(|i| !p.is_null() && *p.add(*i) != 0).count();
        let t = if n == 0 { "C:\\Program Files".into() } else { String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) };
        windows_sys::Win32::System::Com::CoTaskMemFree(p.cast());
        Path::new(&t).join("Sereno Termometro")
    }
}

pub fn pawnio_es_nuestro() -> bool {
    carpeta().join(MARCA).exists()
}

/// Versión de PawnIO instalada.
fn pawnio() -> Option<Vec<u32>> {
    use crate::sistema::equipo::registro_texto;
    let v = ["SOFTWARE", "SOFTWARE\\WOW6432Node"].iter().find_map(|s| registro_texto(HKEY_LOCAL_MACHINE, &format!("{s}\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PawnIO"), "DisplayVersion"))?;
    Some(v.split('.').map(|x| x.parse().unwrap_or(0)).collect())
}

pub fn hay_pawnio() -> bool {
    pawnio().is_some()
}

// ---------------------------------------------------------------- Leer

fn preguntar() -> Result<f32, Falta> {
    let tubo = ancha(termico::TUBO);
    let mut arrancado = false;
    for _ in 0..20 {
        unsafe {
            // Anónimo: si otro programa se hiciera pasar por el termómetro, no podría hacer nada en nombre del usuario.
            let h = CreateFileW(tubo.as_ptr(), GENERIC_READ, 0, std::ptr::null(), OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS, std::ptr::null_mut());
            if h != INVALID_HANDLE_VALUE {
                let h = Mango(h);
                let (mut b, mut n) = ([0u8; 8], 0);
                ReadFile(h.0, b.as_mut_ptr(), 8, &mut n, std::ptr::null_mut());
                return termico::leer(&b[..n as usize]);
            }
            if GetLastError() == ERROR_PIPE_BUSY {
                WaitNamedPipeW(tubo.as_ptr(), 300);
                continue;
            }
            if !arrancado {
                arrancado = true;
                let s = abrir(SERVICE_START).map_err(|_| Falta::Termometro)?;
                if StartServiceW(s.0, 0, std::ptr::null()) == 0 && GetLastError() != ERROR_SERVICE_ALREADY_RUNNING {
                    return Err(Falta::Termometro);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(Falta::Termometro)
}

/// Si hay alguien viendo la cifra. Si no, no se pregunta, y el termómetro se cierra al minuto.
static A_LA_VISTA: AtomicBool = AtomicBool::new(true);

pub fn a_la_vista(si: bool) {
    A_LA_VISTA.store(si, Relaxed);
}

/// Pregunta en su propio hilo, para no parar nada más. `None` mientras esté apagada.
pub fn vigilar() -> Receiver<Option<Result<f32, Falta>>> {
    let (di, oir) = channel();
    if se_puede() {
        std::thread::spawn(move || {
            loop {
                if !A_LA_VISTA.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
                let x = puesta().then(preguntar);
                let espera = if matches!(x, Some(Ok(_))) { 2 } else { 5 };
                if di.send(x).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_secs(espera));
            }
        });
    }
    oir
}

pub fn motivo(f: Falta) -> &'static str {
    match f {
        Falta::Controlador => tr("PawnIO no contesta. Puede que otro programa lo haya quitado, que un juego lo bloquee o que falte reiniciar el PC."),
        Falta::Modulo => tr("PawnIO no acepta la pieza que lee este procesador."),
        Falta::Lectura => tr("El procesador no ha dado una cifra de fiar."),
        Falta::Termometro => tr("La pieza que lee la temperatura no arranca."),
    }
}

// ---------------------------------------------------------------- Poner

fn otro(e: impl ToString) -> Fallo {
    Fallo::Otro(e.to_string())
}

fn no_coincide() -> Fallo {
    otro(tr("Lo descargado no es la versión que esperaba. No lo instalo."))
}

/// Lo que se instala tiene que ser justo lo que se revisó, y PawnIO, además, ir firmado por su autor.
fn comprobar(b: &[u8], huella: &str) -> Result<(), Fallo> {
    if sha256(b) == huella { Ok(()) } else { Err(no_coincide()) }
}

fn firmado(r: &Path) -> Result<(), Fallo> {
    match firma(&r.display().to_string()) {
        Some(Firma::De(n)) if n.to_lowercase().contains("namazso") => Ok(()),
        _ => Err(otro(tr("El instalador de PawnIO no lleva la firma de su autor. No lo abro."))),
    }
}

/// Descarga, comprueba y pide permiso una vez. Se llama cuando el usuario ya ha leído qué se instala.
pub fn encender() -> Result<String, Fallo> {
    let pieza = std::env::current_exe().map_err(otro)?.with_file_name(TERMOMETRO);
    if !pieza.exists() {
        return Err(otro(trf("Falta «{}» junto a Sereno. Viene en la descarga: ponlo en la misma carpeta.", &[&TERMOMETRO])));
    }
    let c = crate::ajustes::carpeta().join("termometro");
    let r = (|| {
        std::fs::create_dir_all(&c).map_err(otro)?;
        for (nombre, url, huella) in [INSTALADOR, MODULOS] {
            let b = pedir(url).map_err(Fallo::Otro)?;
            comprobar(&b, huella)?;
            std::fs::write(c.join(nombre), &b).map_err(otro)?;
        }
        firmado(&c.join(INSTALADOR.0))?;
        con_permiso(&["termometro", "poner", &c.display().to_string()])
    })();
    let _ = std::fs::remove_dir_all(&c);
    r.map(|_| tr("Hecho. La temperatura sale en Rendimiento.").into())
}

/// `todo`: también PawnIO.
pub fn apagar(todo: bool) -> Result<String, Fallo> {
    con_permiso(&["termometro", "quitar", if todo { "todo" } else { "solo" }]).map(|_| tr("Quitado.").into())
}

/// Ejecuta algo sin ventana y devuelve con qué código acaba.
fn correr(que: &Path, con: &[&str]) -> Result<u32, Fallo> {
    use std::os::windows::process::CommandExt;
    const SIN_VENTANA: u32 = 0x0800_0000;
    Command::new(que).args(con).creation_flags(SIN_VENTANA).status().map(|s| s.code().unwrap_or(-1) as u32).map_err(otro)
}

/// 3010: hecho, pero hay que reiniciar.
fn setup(que: &Path, orden: &str) -> Result<bool, Fallo> {
    match correr(que, &[orden, "-silent"])? {
        0 => Ok(false),
        ERROR_SUCCESS_REBOOT_REQUIRED => Ok(true),
        c => Err(otro(c)),
    }
}

/// Lo que hace la copia con permiso. Vuelve a comprobarlo todo ya dentro de la carpeta protegida, donde nadie puede cambiarlo.
pub fn poner(desde: &str) -> Result<(), Fallo> {
    let c = carpeta();
    let mut pusimos = false;
    let r = (|| {
        if puesta() {
            quitar_servicio()?;
        }
        std::fs::create_dir_all(&c).map_err(otro)?;
        for (nombre, _, huella) in [INSTALADOR, MODULOS] {
            let b = std::fs::read(Path::new(desde).join(nombre)).map_err(otro)?;
            comprobar(&b, huella)?;
            std::fs::write(c.join(nombre), &b).map_err(otro)?;
        }
        let exe = std::env::current_exe().map_err(otro)?.with_file_name(TERMOMETRO);
        std::fs::copy(exe, c.join(TERMOMETRO)).map_err(otro)?;
        desempaquetar(&c)?;
        let antes = pawnio();
        let mut reiniciar = false;
        if antes.as_ref().is_none_or(|v| *v < vec![2, 2, 0]) {
            let i = c.join(INSTALADOR.0);
            firmado(&i)?;
            reiniciar = setup(&i, "-install")?;
            pusimos = antes.is_none();
            if pusimos {
                std::fs::write(c.join(MARCA), VERSION_PAWNIO).map_err(otro)?;
            }
        }
        crear_servicio(&c.join(TERMOMETRO))?;
        Ok(reiniciar)
    })();
    match r {
        Ok(false) => Ok(()),
        Ok(true) => Err(Fallo::Reiniciar),
        Err(e) => {
            // A medias no se deja nada.
            let _ = quitar(pusimos);
            Err(e)
        }
    }
}

/// Saca de los módulos oficiales el único que hace falta.
fn desempaquetar(c: &Path) -> Result<(), Fallo> {
    let (zip, sitio) = (c.join(MODULOS.0), c.join("modulos"));
    std::fs::create_dir_all(&sitio).map_err(otro)?;
    let mut b = [0u16; 260];
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(b.as_mut_ptr(), 260) } as usize;
    let r = correr(&Path::new(&String::from_utf16_lossy(&b[..n.min(260)])).join("tar.exe"), &["-xf", &zip.display().to_string(), "-C", &sitio.display().to_string()])?;
    let modulo = buscar(&sitio, termico::MODULO, 3).filter(|_| r == 0).ok_or_else(no_coincide)?;
    std::fs::copy(modulo, c.join(termico::MODULO)).map_err(otro)?;
    let _ = (std::fs::remove_dir_all(sitio), std::fs::remove_file(zip));
    Ok(())
}

fn buscar(donde: &Path, nombre: &str, hondo: u32) -> Option<PathBuf> {
    let v: Vec<_> = std::fs::read_dir(donde).ok()?.flatten().map(|e| e.path()).collect();
    v.iter().find(|r| r.is_file() && r.file_name().is_some_and(|n| n.eq_ignore_ascii_case(nombre))).cloned().or_else(|| if hondo == 0 { None } else { v.iter().filter(|r| r.is_dir()).find_map(|r| buscar(r, nombre, hondo - 1)) })
}

fn crear_servicio(exe: &Path) -> Result<(), Fallo> {
    let g = gestor(SC_MANAGER_CREATE_SERVICE).ok_or_else(Fallo::ultimo)?;
    let nada = std::ptr::null();
    let orden = ancha(&format!("\"{}\"", exe.display()));
    unsafe {
        // Cuando hace falta, no al encender.
        let s = Llave(CreateServiceW(g.0, ancha(SERVICIO).as_ptr(), ancha("Sereno: temperatura del procesador").as_ptr(), SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, orden.as_ptr(), nada, std::ptr::null_mut(), nada, nada, nada));
        if s.0.is_null() {
            return Err(Fallo::ultimo());
        }
        let mut texto = ancha("Lee la temperatura del procesador con PawnIO mientras Sereno está abierto. Se quita desde Sereno, en Ajustes.");
        let d = SERVICE_DESCRIPTIONW { lpDescription: texto.as_mut_ptr() };
        // Sin ninguno de los privilegios que trae el sistema: no le hacen falta.
        let mut pocos: Vec<u16> = "SeChangeNotifyPrivilege\0\0".encode_utf16().collect();
        let p = SERVICE_REQUIRED_PRIVILEGES_INFOW { pmszRequiredPrivileges: pocos.as_mut_ptr() };
        let mut permisos = std::ptr::null_mut();
        let bien = ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DESCRIPTION, (&raw const d).cast()) != 0
            && ChangeServiceConfig2W(s.0, SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO, (&raw const p).cast()) != 0
            && ConvertStringSecurityDescriptorToSecurityDescriptorW(ancha(QUIEN_ARRANCA).as_ptr(), SDDL_REVISION_1, &mut permisos, std::ptr::null_mut()) != 0
            && SetServiceObjectSecurity(s.0, DACL_SECURITY_INFORMATION, permisos) != 0;
        let e = Fallo::ultimo();
        LocalFree(permisos);
        if bien { Ok(()) } else { Err(e) }
    }
}

// ---------------------------------------------------------------- Quitar

fn quitar_servicio() -> Result<(), Fallo> {
    let s = abrir(SERVICE_STOP | SERVICE_QUERY_STATUS | DELETE)?;
    unsafe {
        let mut e: SERVICE_STATUS = std::mem::zeroed();
        ControlService(s.0, SERVICE_CONTROL_STOP, &mut e);
        for _ in 0..50 {
            if QueryServiceStatus(s.0, &mut e) == 0 || e.dwCurrentState == SERVICE_STOPPED {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if DeleteService(s.0) == 0 { Err(Fallo::ultimo()) } else { Ok(()) }
    }
}

pub fn quitar(todo: bool) -> Result<(), Fallo> {
    let c = carpeta();
    if puesta() {
        quitar_servicio()?;
    }
    let mut reiniciar = false;
    if todo && hay_pawnio() {
        let i = c.join(INSTALADOR.0);
        comprobar(&std::fs::read(&i).map_err(otro)?, INSTALADOR.2)?;
        reiniciar = setup(&i, "-uninstall")?;
    }
    // El .exe puede tardar un momento en soltarse.
    for _ in 0..30 {
        if !c.exists() || std::fs::remove_dir_all(&c).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if reiniciar { Err(Fallo::Reiniciar) } else { Ok(()) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_lo_revisado() {
        assert!(comprobar(b"otra cosa", INSTALADOR.2).is_err());
        assert!(comprobar(b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
        for (_, url, huella) in [INSTALADOR, MODULOS] {
            assert!(url.starts_with("https://github.com/namazso/PawnIO.") && huella.len() == 64);
        }
        assert!(firmado(Path::new("C:\\Windows\\explorer.exe")).is_err(), "firmado, pero por otro");
        assert!(firmado(&std::env::current_exe().unwrap()).is_err());
    }

    #[test]
    fn encuentra_el_modulo() {
        let c = std::env::temp_dir().join(format!("sereno-modulo-{}", std::process::id()));
        std::fs::create_dir_all(c.join("a\\b")).unwrap();
        std::fs::write(c.join("a\\b\\amdfamily17.bin"), "x").unwrap();
        assert!(buscar(&c, termico::MODULO, 3).is_some());
        assert!(buscar(&c, "otro.bin", 3).is_none());
        std::fs::remove_dir_all(c).unwrap();
    }

    /// De verdad: descarga, instala, pregunta y lo quita todo. Solo en un equipo de usar y tirar, como los de GitHub.
    #[test]
    #[ignore = "instala PawnIO"]
    fn termometro_de_verdad() {
        assert!(std::env::var_os("CI").is_some() && crate::acciones::soy_administrador() && !hay_pawnio());
        let c = std::env::temp_dir().join("sereno-termometro");
        std::fs::create_dir_all(&c).unwrap();
        for (nombre, url, huella) in [INSTALADOR, MODULOS] {
            let b = pedir(url).unwrap();
            comprobar(&b, huella).unwrap();
            std::fs::write(c.join(nombre), &b).unwrap();
        }
        println!("firma: {:?}", firma(&c.join(INSTALADOR.0).display().to_string()));
        let pieza = Path::new(env!("CARGO_MANIFEST_DIR")).join("target\\release").join(TERMOMETRO);
        std::fs::copy(pieza, std::env::current_exe().unwrap().with_file_name(TERMOMETRO)).unwrap();
        poner(&c.display().to_string()).unwrap();
        assert!(puesta() && hay_pawnio() && pawnio_es_nuestro());
        // En una máquina virtual no hay sensor: vale cualquier respuesta, menos que no conteste.
        let x = preguntar();
        println!("temperatura: {x:?}");
        assert_ne!(x, Err(Falta::Termometro));
        assert_ne!(x, Err(Falta::Controlador));
        quitar(true).unwrap();
        assert!(!puesta() && !hay_pawnio() && !carpeta().exists());
    }

    #[test]
    fn carpeta_protegida() {
        assert!(carpeta().is_absolute() && carpeta().ends_with("Sereno Termometro"));
    }
}
