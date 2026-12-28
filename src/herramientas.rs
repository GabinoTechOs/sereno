//! Quién usa un archivo, quién ocupa un puerto y de quién es una ventana.

use crate::idiomas::tr;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::System::RestartManager::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::acciones::{Fallo, Quien};
use crate::sistema::nt::ancha;

/// Tope al mirar una carpeta entera.
const TOPE: usize = 3000;

/// Archivos que se van a mirar, y si se ha llegado al tope.
fn archivos(ruta: &Path) -> (Vec<PathBuf>, bool) {
    if ruta.is_file() {
        return (vec![ruta.into()], false);
    }
    let (mut v, mut cola) = (vec![], vec![ruta.to_path_buf()]);
    while let Some(c) = cola.pop() {
        for e in std::fs::read_dir(c).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => cola.push(e.path()),
                Ok(t) if t.is_file() => v.push(e.path()),
                _ => {}
            }
            if v.len() >= TOPE {
                return (v, true);
            }
        }
    }
    (v, false)
}

/// Programas que tienen abierto un archivo o algo de una carpeta. El segundo valor avisa de que la carpeta era demasiado grande.
pub fn quien_usa(ruta: &Path) -> Result<(Vec<Quien>, bool), Fallo> {
    if !ruta.exists() {
        return Err(Fallo::Otro(tr("No encuentro ese archivo.").into()));
    }
    let (v, cortado) = archivos(ruta);
    let anchas: Vec<Vec<u16>> = v.iter().map(|r| ancha(&r.display().to_string())).collect();
    let mut salida: Vec<Quien> = vec![];
    for trozo in anchas.chunks(500) {
        let punteros: Vec<*const u16> = trozo.iter().map(|x| x.as_ptr()).collect();
        unsafe {
            let (mut s, mut clave) = (0, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
            let e = RmStartSession(&mut s, 0, clave.as_mut_ptr());
            if e != 0 {
                return Err(Fallo::de(e));
            }
            let mut e = RmRegisterResources(s, punteros.len() as u32, punteros.as_ptr(), 0, std::ptr::null(), 0, std::ptr::null());
            let mut p: Vec<RM_PROCESS_INFO> = vec![std::mem::zeroed(); 64];
            if e == 0 {
                loop {
                    let (mut hay, mut caben, mut motivo) = (0, p.len() as u32, 0);
                    e = RmGetList(s, &mut hay, &mut caben, p.as_mut_ptr(), &mut motivo);
                    if e == 234 {
                        p.resize(hay as usize + 16, std::mem::zeroed());
                        continue;
                    }
                    p.truncate(caben as usize);
                    break;
                }
            }
            RmEndSession(s);
            if e != 0 {
                return Err(Fallo::de(e));
            }
            for x in p {
                let t = x.Process.ProcessStartTime;
                let q = (x.Process.dwProcessId, (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64);
                if !salida.contains(&q) {
                    salida.push(q);
                }
            }
        }
    }
    Ok((salida, cortado))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Puerto {
    pub puerto: u16,
    pub tipo: &'static str,
    pub pid: u32,
    /// Otros equipos pueden llegar a él, no solo este PC.
    pub abierto_fuera: bool,
}

/// Puertos en los que hay algún programa escuchando.
pub fn puertos() -> Vec<Puerto> {
    let tabla = |tcp: bool, familia: u32| -> Vec<u32> {
        let mut b: Vec<u32> = vec![0; 4096];
        loop {
            let mut n = (b.len() * 4) as u32;
            let r = unsafe {
                if tcp { GetExtendedTcpTable(b.as_mut_ptr().cast(), &mut n, 0, familia, TCP_TABLE_OWNER_PID_LISTENER, 0) } else { GetExtendedUdpTable(b.as_mut_ptr().cast(), &mut n, 0, familia, UDP_TABLE_OWNER_PID, 0) }
            };
            match r {
                0 => return b,
                122 => b.resize(n as usize / 4 + 1024, 0),
                _ => return vec![0],
            }
        }
    };
    let puerto = |x: u32| (x as u16).swap_bytes();
    let mut v = vec![];
    // Cada fila son números de 32 bits: (largo de la fila, dónde está el puerto, dónde el pid). La dirección va al principio.
    for (tcp, familia, largo, ip, donde, pid) in [(true, 2, 6, 1..2, 2, 5), (true, 23, 14, 0..4, 5, 13), (false, 2, 3, 0..1, 1, 2), (false, 23, 7, 0..4, 5, 6)] {
        let t = tabla(tcp, familia);
        for f in t[1..].chunks_exact(largo).take(t[0] as usize) {
            let ip = &f[ip.clone()];
            let local = if familia == 2 { ip[0] & 0xFF == 127 } else { ip == [0, 0, 0, 1u32.to_be()] };
            v.push(Puerto { puerto: puerto(f[donde]), tipo: if tcp { "TCP" } else { "UDP" }, pid: f[pid], abierto_fuera: !local });
        }
    }
    v.sort();
    // IPv4 e IPv6 suelen ser el mismo programa en el mismo puerto.
    v.dedup_by(|b, a| {
        let igual = (a.puerto, a.tipo, a.pid) == (b.puerto, b.tipo, b.pid);
        a.abierto_fuera |= igual && b.abierto_fuera;
        igual
    });
    v
}

/// Una conexión abierta con otro equipo.
#[derive(Clone, Debug, PartialEq)]
pub struct Conexion {
    pub pid: u32,
    pub con: std::net::SocketAddr,
    /// Lo que pide Windows para cortarla: las dos direcciones y los dos puertos. Con IPv6 no se puede.
    pub corte: Option<[u32; 4]>,
}

impl Conexion {
    pub fn fuera(&self) -> bool {
        !self.con.ip().is_loopback()
    }

    /// Para qué se usa normalmente ese puerto.
    pub fn para(&self) -> &'static str {
        match self.con.port() {
            443 => tr("web segura"),
            80 => tr("web"),
            53 | 853 => tr("nombres de internet"),
            25 | 465 | 587 | 110 | 143 | 993 | 995 => tr("correo"),
            22 => "SSH",
            139 | 445 => tr("archivos compartidos"),
            3389 => tr("escritorio remoto"),
            _ => "",
        }
    }
}

/// Conexiones en marcha. Windows no dice cuánto pasa por cada una sin permiso de administrador.
pub fn conexiones() -> Vec<Conexion> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
    const EN_MARCHA: u32 = 5;
    let mut v = vec![];
    for familia in [2, 23] {
        let mut b: Vec<u32> = vec![0; 8192];
        loop {
            let mut n = (b.len() * 4) as u32;
            match unsafe { GetExtendedTcpTable(b.as_mut_ptr().cast(), &mut n, 0, familia, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) } {
                0 => break,
                122 => b.resize(n as usize / 4 + 1024, 0),
                _ => {
                    b = vec![0];
                    break;
                }
            }
        }
        let puerto = |x: u32| (x as u16).swap_bytes();
        if familia == 2 {
            for f in b[1..].chunks_exact(6).take(b[0] as usize).filter(|f| f[0] == EN_MARCHA) {
                v.push(Conexion { pid: f[5], con: SocketAddr::new(IpAddr::V4(Ipv4Addr::from(f[3].to_ne_bytes())), puerto(f[4])), corte: Some([f[1], f[2], f[3], f[4]]) });
            }
        } else {
            for f in b[1..].chunks_exact(14).take(b[0] as usize).filter(|f| f[12] == EN_MARCHA) {
                let mut ip = [0u8; 16];
                for (i, x) in f[6..10].iter().enumerate() {
                    ip[i * 4..i * 4 + 4].copy_from_slice(&x.to_ne_bytes());
                }
                v.push(Conexion { pid: f[13], con: SocketAddr::new(Ipv6Addr::from(ip).to_canonical(), puerto(f[11])), corte: None });
            }
        }
    }
    v
}

/// Corta las que sigan abiertas. El programa puede volver a abrirlas.
pub fn cortar(v: &[[u32; 4]]) -> Result<(), Fallo> {
    let hay = conexiones();
    let r: Vec<_> = v.iter().filter(|c| hay.iter().any(|x| x.corte == Some(**c))).map(|c| cortar_una(*c)).collect();
    r.into_iter().reduce(|a, b| if a.is_ok() { b } else { a }).unwrap_or(Err(Fallo::YaNoEsta))
}

fn cortar_una(c: [u32; 4]) -> Result<(), Fallo> {
    let mut f: MIB_TCPROW_LH = unsafe { std::mem::zeroed() };
    f.Anonymous.dwState = MIB_TCP_STATE_DELETE_TCB as u32;
    (f.dwLocalAddr, f.dwLocalPort, f.dwRemoteAddr, f.dwRemotePort) = (c[0], c[1], c[2], c[3]);
    match unsafe { SetTcpEntry(&f) } {
        0 => Ok(()),
        // Sin permiso, según la versión de Windows, contesta también 317.
        317 if !crate::acciones::soy_administrador() => Err(Fallo::SinPermiso),
        e => Err(Fallo::de(e)),
    }
}

/// El proceso de la ventana que hay debajo del ratón.
pub fn bajo_el_raton() -> Option<u32> {
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let v = WindowFromPoint(p);
        if v.is_null() {
            return None;
        }
        let v = GetAncestor(v, GA_ROOT);
        Some(duena(v)).filter(|p| *p != 0)
    }
}

unsafe extern "system" fn otra(v: HWND, l: isize) -> i32 {
    let (marco, dentro) = unsafe { &mut *(l as *mut (u32, u32)) };
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(v, &mut p) };
    if p != 0 && p != *marco {
        *dentro = p;
        return 0;
    }
    1
}

/// De quién es una ventana. Las aplicaciones de la Tienda van dentro de un marco de Windows: interesa la de dentro.
pub fn duena(v: HWND) -> u32 {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(v, &mut pid);
        let mut c = [0u16; 64];
        let n = GetClassNameW(v, c.as_mut_ptr(), 64).max(0) as usize;
        if String::from_utf16_lossy(&c[..n]) == "ApplicationFrameWindow" {
            let mut x = (pid, 0u32);
            EnumChildWindows(v, Some(otra), (&raw mut x) as isize);
            if x.1 != 0 {
                return x.1;
            }
        }
        pid
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn encuentra_quien_bloquea() {
        let c = std::env::temp_dir().join(format!("admintareas-{}", std::process::id()));
        std::fs::create_dir_all(c.join("dentro")).unwrap();
        let r = c.join("dentro/ñandú.txt");
        std::fs::write(&r, "x").unwrap();
        assert_eq!(quien_usa(&r).unwrap(), (vec![], false));
        let f = std::fs::File::open(&r).unwrap();
        for x in [&r, &c] {
            let v = quien_usa(x).unwrap().0;
            assert!(v.iter().any(|q| q.0 == std::process::id()), "{v:?}");
            assert!(crate::acciones::vive(v[0]), "la hora de nacimiento coincide");
        }
        drop(f);
        std::fs::remove_dir_all(&c).unwrap();
        assert!(quien_usa(&c).is_err());
    }

    #[test]
    fn encuentra_el_puerto() {
        let (a, b) = (std::net::TcpListener::bind("127.0.0.1:0").unwrap(), std::net::UdpSocket::bind("0.0.0.0:0").unwrap());
        let c = std::net::TcpListener::bind("[::1]:0").unwrap();
        let v = puertos();
        let yo = std::process::id();
        for (p, tipo, fuera) in [(a.local_addr(), "TCP", false), (b.local_addr(), "UDP", true), (c.local_addr(), "TCP", false)] {
            assert!(v.contains(&Puerto { puerto: p.unwrap().port(), tipo, pid: yo, abierto_fuera: fuera }));
        }
    }
}
