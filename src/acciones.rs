//! Cerrar, reiniciar, congelar… Antes de tocar un proceso se comprueba que sigue siendo el mismo: Windows reutiliza los números.

use crate::idiomas::{tr, trf};
use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::sistema::grupos::es_de_windows;
use crate::sistema::nt::{Mango, ancha, orden};

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSuspendProcess(h: HANDLE) -> i32;
    fn NtResumeProcess(h: HANDLE) -> i32;
}

pub const SIN_PERMISO: u32 = ERROR_ACCESS_DENIED;

#[derive(Debug, Clone, PartialEq)]
pub enum Fallo {
    /// Con permiso de administrador sí se podría.
    SinPermiso,
    /// El usuario ha dicho que no en la ventana de permiso.
    Cancelado,
    YaNoEsta,
    /// Está hecho, pero falta reiniciar el PC.
    Reiniciar,
    Otro(String),
}

impl Fallo {
    pub fn de(e: u32) -> Fallo {
        match e {
            SIN_PERMISO => Fallo::SinPermiso,
            ERROR_CANCELLED => Fallo::Cancelado,
            ERROR_INVALID_PARAMETER | ERROR_NOT_FOUND => Fallo::YaNoEsta,
            ERROR_SUCCESS_REBOOT_REQUIRED => Fallo::Reiniciar,
            e => Fallo::Otro(std::io::Error::from_raw_os_error(e as i32).to_string()),
        }
    }

    pub fn ultimo() -> Fallo {
        Fallo::de(unsafe { GetLastError() })
    }

    fn codigo(&self) -> u32 {
        match self {
            Fallo::SinPermiso => SIN_PERMISO,
            Fallo::Cancelado => ERROR_CANCELLED,
            Fallo::YaNoEsta => ERROR_NOT_FOUND,
            Fallo::Reiniciar => ERROR_SUCCESS_REBOOT_REQUIRED,
            Fallo::Otro(_) => ERROR_GEN_FAILURE,
        }
    }
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Fallo::SinPermiso => tr("Hace falta permiso de administrador."),
            Fallo::Cancelado => tr("No se ha dado permiso; todo sigue igual."),
            Fallo::YaNoEsta => tr("Ya estaba cerrado."),
            Fallo::Reiniciar => tr("Hecho, pero hay que reiniciar el PC para terminar."),
            Fallo::Otro(t) => t,
        })
    }
}

// ---------------------------------------------------------------- Qué se puede cerrar

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Riesgo {
    Libre,
    /// Se puede, pero se nota. Se avisa antes.
    Cuidado(&'static str),
    /// Apagaría o bloquearía el equipo. No se ofrece.
    Vital(&'static str),
}

const VITALES: [&str; 14] = ["system", "registry", "memory compression", "secure system", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "ntoskrnl.exe", "system idle process", "vmmemsec"];

pub fn riesgo(pid: u32, nombre: &str, ruta: &str) -> Riesgo {
    let n = nombre.to_lowercase();
    // Un programa que se llama igual pero vive en otra carpeta no es el de Windows.
    if pid <= 4 || VITALES.contains(&n.as_str()) && (!ruta.contains(":\\") || es_de_windows(ruta)) {
        return Riesgo::Vital(tr("Es parte del corazón de Windows. Cerrarlo apagaría el equipo de golpe."));
    }
    if critico(pid) {
        return Riesgo::Vital(tr("Windows lo marca como imprescindible. Cerrarlo provocaría un pantallazo azul."));
    }
    if pid == std::process::id() {
        return Riesgo::Cuidado(tr("Soy yo: se cerrará esta ventana."));
    }
    match n.as_str() {
        "dwm.exe" => Riesgo::Cuidado(tr("Dibuja las ventanas. La pantalla se quedará en negro un momento.")),
        "explorer.exe" => Riesgo::Cuidado(tr("Es el escritorio y la barra de tareas. Desaparecerán hasta que vuelva a abrirse.")),
        "svchost.exe" => Riesgo::Cuidado(tr("Lleva dentro servicios de Windows. Algo puede dejar de funcionar hasta reiniciar.")),
        "audiodg.exe" => Riesgo::Cuidado(tr("Se cortará el sonido un momento.")),
        "fontdrvhost.exe" | "sihost.exe" | "ctfmon.exe" | "taskhostw.exe" | "runtimebroker.exe" => Riesgo::Cuidado(tr("Es una pieza de Windows. Puede que algo deje de funcionar hasta reiniciar.")),
        "msmpeng.exe" | "mssense.exe" | "nissrv.exe" | "securityhealthservice.exe" => Riesgo::Cuidado(tr("Es la protección contra virus de Windows.")),
        // Lo que abre una persona, aunque venga con Windows.
        "cmd.exe" | "powershell.exe" | "notepad.exe" | "mspaint.exe" | "taskmgr.exe" | "conhost.exe" | "mmc.exe" | "regedit.exe" | "charmap.exe" | "control.exe" | "ping.exe" | "werfault.exe" => Riesgo::Libre,
        _ if es_de_windows(ruta) || ruta.is_empty() => Riesgo::Cuidado(tr("Viene con Windows. Puede que algo deje de funcionar hasta reiniciar.")),
        _ => Riesgo::Libre,
    }
}

fn critico(pid: u32) -> bool {
    let mut si = 0;
    Mango::proceso(pid, PROCESS_QUERY_LIMITED_INFORMATION).is_some_and(|h| unsafe { IsProcessCritical(h.0, &mut si) != 0 && si != 0 })
}

// ---------------------------------------------------------------- Procesos

/// Un proceso y la hora a la que nació.
pub type Quien = (u32, i64);

fn abrir(q: Quien, permiso: u32) -> Result<Mango, Fallo> {
    let h = Mango::proceso(q.0, permiso | PROCESS_QUERY_LIMITED_INFORMATION).ok_or_else(Fallo::ultimo)?;
    if nacio(&h) == Some(q.1) { Ok(h) } else { Err(Fallo::YaNoEsta) }
}

fn nacio(h: &Mango) -> Option<i64> {
    unsafe {
        let (mut c, mut s, mut n, mut u): (FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
        (GetProcessTimes(h.0, &mut c, &mut s, &mut n, &mut u) != 0).then_some((c.dwHighDateTime as i64) << 32 | c.dwLowDateTime as i64)
    }
}

pub fn vive(q: Quien) -> bool {
    Mango::proceso(q.0, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE).is_some_and(|h| nacio(&h) == Some(q.1) && unsafe { WaitForSingleObject(h.0, 0) } == WAIT_TIMEOUT)
}

fn no_vital(q: Quien) -> Result<(), Fallo> {
    let ruta = crate::sistema::nt::Rutas::nuevas().de(q.0).unwrap_or_default();
    match riesgo(q.0, ruta.rsplit('\\').next().unwrap_or(""), &ruta) {
        Riesgo::Vital(t) => Err(Fallo::Otro(t.into())),
        _ => Ok(()),
    }
}

/// Cierre a la fuerza: lo que no esté guardado se pierde. Lo vital se rechaza aquí también, venga de donde venga la orden.
pub fn finalizar(q: Quien) -> Result<(), Fallo> {
    no_vital(q)?;
    let h = abrir(q, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE)?;
    unsafe {
        if TerminateProcess(h.0, 1) == 0 {
            return if WaitForSingleObject(h.0, 0) == WAIT_OBJECT_0 { Ok(()) } else { Err(Fallo::ultimo()) };
        }
        if WaitForSingleObject(h.0, 3000) != WAIT_OBJECT_0 {
            return Err(Fallo::Otro(tr("Windows no termina de cerrarlo.").into()));
        }
    }
    Ok(())
}

/// Los cierra todos. Si alguno no se deja sigue con los demás y cuenta el primer problema; que ya no esté no es un problema.
pub fn finalizar_todos(v: &[Quien]) -> Result<(), Fallo> {
    let mut mal = None;
    for q in v {
        match finalizar(*q) {
            Ok(()) | Err(Fallo::YaNoEsta) => {}
            Err(e) => mal = mal.or(Some(e)),
        }
    }
    mal.map_or(Ok(()), Err)
}

/// Pide a las ventanas que se cierren, como al pulsar la X: el programa puede preguntar si guardar. `true` si se han cerrado.
pub fn cerrar(ventanas: &[isize], espera: Duration) -> bool {
    let quedan = || ventanas.iter().any(|v| unsafe { IsWindow(*v as HWND) != 0 && IsWindowVisible(*v as HWND) != 0 });
    for v in ventanas {
        unsafe { PostMessageW(*v as HWND, WM_CLOSE, 0, 0) };
    }
    let t = Instant::now();
    while quedan() {
        if t.elapsed() > espera {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Lo necesario para volver a abrir un programa igual que estaba.
#[derive(Clone, Debug, PartialEq)]
pub enum Receta {
    Orden { ruta: String, orden: String },
    Tienda(String),
}

impl Receta {
    pub fn de(pid: u32, ruta: &str) -> Option<Receta> {
        if let Some(a) = crate::ficha::aplicacion(pid) {
            return Some(Receta::Tienda(a));
        }
        Some(Receta::Orden { orden: orden(pid)?, ruta: ruta.into() })
    }

    pub fn abrir(&self) -> Result<(), Fallo> {
        match self {
            Receta::Tienda(a) => ejecutar(&format!("shell:AppsFolder\\{a}"), "", "open"),
            Receta::Orden { ruta, orden } => {
                // Con la orden tal cual, sin volver a interpretarla.
                let resto = sin_programa(orden);
                std::process::Command::new(ruta)
                    .raw_arg(resto)
                    .current_dir(std::path::Path::new(ruta).parent().unwrap_or(std::path::Path::new("C:\\")))
                    .spawn()
                    .map(drop)
                    .map_err(|e| Fallo::Otro(trf("Se cerró, pero no se ha podido volver a abrir: {}", &[&e])))
            }
        }
    }
}

/// Abre lo que se escribe a mano: programa con sus parámetros, carpeta, documento o web.
pub fn abrir_escrito(que: &str, permiso: bool) -> Result<(), Fallo> {
    let que = expandir(que.trim());
    let (programa, resto) = partir(&que, |r| std::path::Path::new(r).exists());
    let casa = std::env::var("USERPROFILE").unwrap_or_default();
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), if permiso { ancha("runas").as_ptr() } else { std::ptr::null() }, ancha(programa).as_ptr(), ancha(resto).as_ptr(), ancha(&casa).as_ptr(), SW_SHOWNORMAL) };
    match unsafe { GetLastError() } {
        _ if r as usize > 32 => Ok(()),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Err(Fallo::Otro(trf("No encuentro «{}».", &[&programa]))),
        e => Err(Fallo::de(e)),
    }
}

fn expandir(x: &str) -> String {
    let (x, mut b) = (ancha(x), vec![0u16; 4096]);
    let n = unsafe { windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW(x.as_ptr(), b.as_mut_ptr(), b.len() as u32) } as usize;
    crate::sistema::nt::texto(if (1..=b.len()).contains(&n) { &b } else { &x })
}

/// Separa el programa de lo que se le pasa. Una ruta con espacios que existe vale entera aunque no lleve comillas.
fn partir(que: &str, existe: impl Fn(&str) -> bool) -> (&str, &str) {
    if let Some(r) = que.strip_prefix('"') {
        return r.split_once('"').map_or((r, ""), |(a, b)| (a, b.trim_start()));
    }
    let cortes = que.match_indices(' ').map(|x| x.0).chain([que.len()]);
    let i = cortes.rev().find(|i| existe(&que[..*i])).or(que.find(' ')).unwrap_or(que.len());
    (&que[..i], que[i..].trim_start())
}

/// La ventana de Windows para elegir un archivo. Hay que llamarla desde un hilo suyo.
pub fn elegir_archivo() -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.Show(Some(windows::Win32::Foundation::HWND(GetForegroundWindow()))).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let r = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        r
    }
}

/// Quita el primer trozo de una orden, con o sin comillas.
fn sin_programa(orden: &str) -> &str {
    let o = orden.trim_start();
    match o.strip_prefix('"') {
        Some(r) => r.find('"').map_or("", |i| &r[i + 1..]),
        None => o.find(' ').map_or("", |i| &o[i..]),
    }
    .trim_start()
}

/// Cierra con cuidado y vuelve a abrir. Si no se cierra a tiempo (puede estar preguntando si guardar) no se fuerza nada.
pub fn reiniciar(receta: &Receta, ventanas: &[isize], procesos: &[Quien], espera: Duration) -> Result<(), Fallo> {
    if soy_administrador() {
        return Err(Fallo::Otro(tr("Ahora mismo tengo permiso de administrador y el programa se abriría también con él. Ábreme de forma normal para reiniciarlo.").into()));
    }
    if ventanas.is_empty() {
        finalizar_todos(procesos)?;
    } else if !cerrar(ventanas, espera) {
        return Err(Fallo::Otro(tr("No se ha cerrado todavía: mira si te pregunta algo. No lo he forzado.").into()));
    }
    // Al cerrar la ventana, el programa puede tardar un poco en irse, o quedarse en segundo plano.
    let t = Instant::now();
    while procesos.iter().any(|q| vive(*q)) && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
    }
    if procesos.iter().any(|q| vive(*q)) {
        return Err(Fallo::Otro(tr("Ha cerrado la ventana pero sigue en segundo plano. Finalízalo si quieres empezar de cero.").into()));
    }
    receta.abrir()
}

pub fn congelar(q: Quien, si: bool) -> Result<(), Fallo> {
    let h = abrir(q, PROCESS_SUSPEND_RESUME)?;
    let r = unsafe { if si { NtSuspendProcess(h.0) } else { NtResumeProcess(h.0) } };
    if r >= 0 { Ok(()) } else { Err(Fallo::SinPermiso) }
}

/// Modo tranquilo: solo usa lo que sobra del procesador, y gastando poco.
pub fn calmar(q: Quien, si: bool) -> Result<(), Fallo> {
    let h = abrir(q, PROCESS_SET_INFORMATION)?;
    let e = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 1, StateMask: si as u32 };
    unsafe {
        if SetPriorityClass(h.0, if si { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }) == 0 {
            return Err(Fallo::ultimo());
        }
        SetProcessInformation(h.0, ProcessPowerThrottling, (&raw const e).cast(), size_of_val(&e) as u32);
    }
    Ok(())
}

/// Prioridades que se ofrecen, de menos a más. «Tiempo real» no está: puede dejar el equipo sin ratón ni teclado.
pub const PRIORIDADES: [(u32, &str); 5] = [(IDLE_PRIORITY_CLASS, "Mínima"), (BELOW_NORMAL_PRIORITY_CLASS, "Reducida"), (NORMAL_PRIORITY_CLASS, "Normal"), (ABOVE_NORMAL_PRIORITY_CLASS, "Alta"), (HIGH_PRIORITY_CLASS, "Muy alta")];

pub fn priorizar(q: Quien, cual: u32) -> Result<(), Fallo> {
    if !PRIORIDADES.iter().any(|p| p.0 == cual) {
        return Err(Fallo::Otro("Prioridad desconocida".into()));
    }
    no_vital(q)?;
    let h = abrir(q, PROCESS_SET_INFORMATION)?;
    if unsafe { SetPriorityClass(h.0, cual) } == 0 { Err(Fallo::ultimo()) } else { Ok(()) }
}

/// En qué núcleos puede trabajar, un bit por cada uno.
pub fn repartir(q: Quien, nucleos: u64) -> Result<(), Fallo> {
    no_vital(q)?;
    let h = abrir(q, PROCESS_SET_INFORMATION)?;
    if nucleos == 0 || unsafe { SetProcessAffinityMask(h.0, nucleos as usize) } == 0 { Err(Fallo::ultimo()) } else { Ok(()) }
}

pub fn tranquilo(pid: u32) -> bool {
    Mango::proceso(pid, PROCESS_QUERY_LIMITED_INFORMATION).is_some_and(|h| unsafe { GetPriorityClass(h.0) } == IDLE_PRIORITY_CLASS)
}

// ---------------------------------------------------------------- Abrir cosas y pedir permiso

pub fn ejecutar(que: &str, con: &str, verbo: &str) -> Result<(), Fallo> {
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), ancha(verbo).as_ptr(), ancha(que).as_ptr(), ancha(con).as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
    if r as usize > 32 { Ok(()) } else { Err(Fallo::ultimo()) }
}

pub fn ubicacion(ruta: &str) -> Result<(), Fallo> {
    if !std::path::Path::new(ruta).exists() {
        return Err(Fallo::Otro(tr("El archivo ya no está en su sitio.").into()));
    }
    ejecutar("explorer.exe", &format!("/select,\"{ruta}\""), "open")
}

pub fn soy_administrador() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// Entrecomilla como espera Windows, también si dentro hay comillas o acaba en barra.
fn entre_comillas(x: &str) -> String {
    let (mut s, mut barras) = (String::from("\""), 0);
    for c in x.chars() {
        match c {
            '\\' => barras += 1,
            '"' => {
                s.extend(std::iter::repeat_n('\\', barras + 1));
                barras = 0;
            }
            _ => barras = 0,
        }
        s.push(c);
    }
    s.extend(std::iter::repeat_n('\\', barras));
    s + "\""
}

/// Repite una sola acción con permiso de administrador. Windows pregunta; la ventana principal sigue sin permiso.
pub fn con_permiso(args: &[&str]) -> Result<(), Fallo> {
    let exe = std::env::current_exe().unwrap_or_default().display().to_string();
    let linea = std::iter::once("--permiso").chain(args.iter().copied()).map(entre_comillas).collect::<Vec<_>>().join(" ");
    let (verbo, exe, linea) = (ancha("runas"), ancha(&exe), ancha(&linea));
    unsafe {
        let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        i.cbSize = size_of_val(&i) as u32;
        i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        (i.lpVerb, i.lpFile, i.lpParameters) = (verbo.as_ptr(), exe.as_ptr(), linea.as_ptr());
        if ShellExecuteExW(&mut i) == 0 {
            return Err(Fallo::ultimo());
        }
        let h = Mango(i.hProcess);
        // Instalar un controlador puede tardar.
        WaitForSingleObject(h.0, if args.first() == Some(&"termometro") { 300_000 } else { 60_000 });
        let mut c = 0;
        GetExitCodeProcess(h.0, &mut c);
        match c {
            0 => Ok(()),
            SIN_PERMISO => Err(Fallo::Otro(tr("Windows lo protege y no deja ni con permiso de administrador.").into())),
            ERROR_GEN_FAILURE => Err(Fallo::Otro(tr("Windows no ha dejado hacerlo.").into())),
            c => Err(Fallo::de(c)),
        }
    }
}

fn un_quien(x: &str) -> Option<Quien> {
    let (p, c) = x.split_once(':')?;
    Some((p.parse().ok()?, c.parse().ok()?))
}

/// El otro lado: lo que hace la copia con permiso. Solo entiende estas órdenes y vuelve a comprobarlo todo.
pub fn atender(args: &[String]) -> u32 {
    let a: Vec<&str> = args.iter().map(|x| x.as_str()).collect();
    let r = match a[..] {
        ["finalizar", ref v @ ..] => v.iter().map(|x| un_quien(x)).collect::<Option<Vec<Quien>>>().ok_or(Fallo::YaNoEsta).and_then(|v| finalizar_todos(&v)),
        ["priorizar", cual, q] => cual.parse().ok().zip(un_quien(q)).ok_or(Fallo::YaNoEsta).and_then(|(c, q)| priorizar(q, c)),
        ["repartir", nucleos, q] => nucleos.parse().ok().zip(un_quien(q)).ok_or(Fallo::YaNoEsta).and_then(|(n, q)| repartir(q, n)),
        ["servicio", "iniciar", id] => crate::servicios::iniciar(id),
        ["servicio", "parar", id] => crate::servicios::parar(id),
        ["servicio", "reiniciar", id] => crate::servicios::reiniciar(id),
        ["inicio", sitio, si @ ("si" | "no"), id] => crate::inicio::Sitio::de(sitio).ok_or(Fallo::YaNoEsta).and_then(|s| crate::inicio::cambiar(s, id, si == "si")),
        ["tarea", si @ ("si" | "no"), ruta] => crate::tareas::cambiar(ruta, si == "si"),
        ["cortar", ref v @ ..] => v.iter().map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>().ok_or(Fallo::YaNoEsta).and_then(|v| crate::herramientas::cortar(v.as_chunks().0)),
        ["termometro", "poner", desde] => crate::temperatura::poner(desde),
        ["termometro", "quitar", que @ ("todo" | "solo")] => crate::temperatura::quitar(que == "todo"),
        ["mejoras", sid, ref v @ ..] => crate::mejoras::atender(sid, v),
        _ => Err(Fallo::Otro("Orden desconocida".into())),
    };
    r.map_or_else(|e| e.codigo(), |_| 0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_escrito_a_mano() {
        let nada = |_: &str| false;
        assert_eq!(partir("notepad", nada), ("notepad", ""));
        assert_eq!(partir("ping -t 1.1.1.1", nada), ("ping", "-t 1.1.1.1"));
        assert_eq!(partir("\"C:\\A b\\c.exe\"  /x", nada), ("C:\\A b\\c.exe", "/x"));
        let hay = |r: &str| r == "C:\\A b\\c.exe" || r == "C:\\A b";
        assert_eq!(partir("C:\\A b\\c.exe /x y", hay), ("C:\\A b\\c.exe", "/x y"));
        assert_eq!(partir("C:\\A b", hay), ("C:\\A b", ""));
        assert_eq!(partir("", nada), ("", ""));
        assert!(!expandir("%windir%\\system32").contains('%'));
    }
    use std::process::Command;

    #[test]
    fn lo_vital() {
        assert!(matches!(riesgo(4, "System", ""), Riesgo::Vital(_)));
        assert!(matches!(riesgo(99999999, "lsass.exe", "C:\\Windows\\System32\\lsass.exe"), Riesgo::Vital(_)));
        assert!(matches!(riesgo(99999999, "csrss.exe", ""), Riesgo::Vital(_)), "sin ruta, por si acaso");
        assert_eq!(riesgo(99999999, "csrss.exe", "D:\\falso\\csrss.exe"), Riesgo::Libre, "un impostor sí se puede cerrar");
        assert!(matches!(riesgo(99999999, "explorer.exe", "C:\\Windows\\explorer.exe"), Riesgo::Cuidado(_)));
        assert!(matches!(riesgo(99999999, "raro.exe", "C:\\Windows\\raro.exe"), Riesgo::Cuidado(_)));
        assert_eq!(riesgo(99999999, "chrome.exe", "C:\\Program Files\\Google\\chrome.exe"), Riesgo::Libre);
        // Aunque alguien lo pida directamente. Se piden sin hora válida: si fallara el freno, tampoco se cerraría nada.
        assert!(matches!(finalizar((4, 0)), Err(Fallo::Otro(_))));
        for p in crate::sistema::nt::procesos(&mut vec![]).iter().filter(|p| ["csrss.exe", "wininit.exe", "lsass.exe"].contains(&p.nombre.as_str())) {
            assert!(matches!(finalizar((p.pid, 0)), Err(Fallo::Otro(_))), "{}", p.nombre);
        }
    }

    fn victima() -> (std::process::Child, Quien) {
        let h = Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let q = (h.id(), nacio(&Mango::proceso(h.id(), PROCESS_QUERY_LIMITED_INFORMATION).unwrap()).unwrap());
        (h, q)
    }

    #[test]
    fn cierra_solo_el_que_es() {
        let (mut h, q) = victima();
        assert_eq!(finalizar((q.0, q.1 - 1)), Err(Fallo::YaNoEsta), "otro proceso con el mismo número");
        assert!(vive(q));
        congelar(q, true).unwrap();
        // Los hilos no se paran en el mismo instante en que se pide.
        let parado = || crate::sistema::nt::procesos(&mut vec![]).iter().any(|p| p.pid == q.0 && p.suspendido);
        assert!((0..40).any(|_| parado() || {
            std::thread::sleep(Duration::from_millis(50));
            false
        }));
        congelar(q, false).unwrap();
        calmar(q, true).unwrap();
        assert!(tranquilo(q.0));
        calmar(q, false).unwrap();
        assert!(!tranquilo(q.0));
        priorizar(q, BELOW_NORMAL_PRIORITY_CLASS).unwrap();
        assert_eq!(crate::sistema::detalle::prioridad(q.0), Some(BELOW_NORMAL_PRIORITY_CLASS));
        assert!(priorizar(q, REALTIME_PRIORITY_CLASS).is_err());
        let todos = crate::sistema::detalle::nucleos(q.0).unwrap().1;
        repartir(q, 1).unwrap();
        assert_eq!(crate::sistema::detalle::nucleos(q.0), Some((1, todos)));
        assert!(repartir(q, 0).is_err());
        assert_eq!(finalizar(q), Ok(()));
        assert!(!vive(q));
        h.wait().unwrap();
        assert_eq!(finalizar_todos(&[q]), Ok(()));
    }

    #[test]
    fn copia_con_permiso() {
        let (mut h, q) = victima();
        assert_ne!(atender(&["finalizar".into(), "x".into()]), 0);
        assert_ne!(atender(&["borrar".into()]), 0);
        assert_eq!(atender(&["finalizar".into(), format!("{}:{}", q.0, q.1)]), 0);
        h.wait().unwrap();
    }

    #[test]
    fn comillas() {
        assert_eq!(entre_comillas("a b"), "\"a b\"");
        assert_eq!(entre_comillas("a\"b\\"), "\"a\\\"b\\\\\"");
        assert_eq!(sin_programa("\"C:\\a b\\x.exe\" /q \"z\""), "/q \"z\"");
        assert_eq!(sin_programa("x.exe  -a"), "-a");
        assert_eq!(sin_programa("x.exe"), "");
    }

    #[test]
    fn receta() {
        let (mut h, q) = victima();
        let Some(Receta::Orden { orden, .. }) = Receta::de(q.0, "C:\\Windows\\System32\\PING.EXE") else { panic!() };
        assert_eq!(sin_programa(&orden), "-n 60 127.0.0.1");
        h.kill().unwrap();
        h.wait().unwrap();
    }
}
