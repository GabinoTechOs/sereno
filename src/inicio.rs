//! Lo que se abre al encender el PC. Desactivar no borra nada: escribe la misma marca que usa Windows, y se puede volver atrás.

use crate::idiomas::tr;
use std::path::PathBuf;

use windows_sys::Win32::Foundation::{GetLastError, SetLastError};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;

use crate::acciones::Fallo;
use crate::sistema::equipo::{registro, registro_texto};
use crate::sistema::nt::{ancha, texto};

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
const MARCAS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\";
const TIENDA: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\SystemAppData";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sitio {
    Usuario,
    Todos,
    Todos32,
    Carpeta,
    CarpetaTodos,
    Tienda,
}

#[derive(Clone, Debug)]
pub struct Entrada {
    pub sitio: Sitio,
    /// Nombre del valor, del acceso directo o `familia\tarea` en las de la Tienda.
    pub id: String,
    pub orden: String,
    /// Clave para buscar nombre e icono.
    pub ficha: String,
    pub activa: bool,
    /// La empresa o el administrador del equipo lo ha fijado.
    pub fija: bool,
    /// El programa ya no existe. Se mira aquí y no al dibujar: preguntar al disco puede tardar.
    pub falta: bool,
}

impl Sitio {
    fn marca(self) -> (HKEY, String) {
        let (raiz, x) = match self {
            Sitio::Usuario => (HKEY_CURRENT_USER, "Run"),
            Sitio::Todos => (HKEY_LOCAL_MACHINE, "Run"),
            Sitio::Todos32 => (HKEY_LOCAL_MACHINE, "Run32"),
            Sitio::Carpeta => (HKEY_CURRENT_USER, "StartupFolder"),
            Sitio::CarpetaTodos => (HKEY_LOCAL_MACHINE, "StartupFolder"),
            Sitio::Tienda => (HKEY_CURRENT_USER, ""),
        };
        (raiz, format!("{MARCAS}{x}"))
    }

    pub fn clave(self) -> &'static str {
        ["usuario", "todos", "todos32", "carpeta", "carpetatodos", "tienda"][self as usize]
    }

    pub fn de(x: &str) -> Option<Sitio> {
        [Sitio::Usuario, Sitio::Todos, Sitio::Todos32, Sitio::Carpeta, Sitio::CarpetaTodos, Sitio::Tienda].into_iter().find(|s| s.clave() == x)
    }

    pub fn pide_permiso(self) -> bool {
        matches!(self, Sitio::Todos | Sitio::Todos32 | Sitio::CarpetaTodos)
    }
}

struct Clave(HKEY);
impl Drop for Clave {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn abrir(raiz: HKEY, ruta: &str) -> Option<Clave> {
    let mut h = std::ptr::null_mut();
    (unsafe { RegOpenKeyExW(raiz, ancha(ruta).as_ptr(), 0, KEY_READ, &mut h) } == 0).then_some(Clave(h))
}

fn valores(raiz: HKEY, ruta: &str) -> Vec<String> {
    let Some(k) = abrir(raiz, ruta) else { return vec![] };
    (0..)
        .map_while(|i| {
            let mut b = [0u16; 512];
            let mut n = 512;
            (unsafe { RegEnumValueW(k.0, i, b.as_mut_ptr(), &mut n, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) } == 0).then(|| texto(&b))
        })
        .collect()
}

fn claves(raiz: HKEY, ruta: &str) -> Vec<String> {
    let Some(k) = abrir(raiz, ruta) else { return vec![] };
    (0..)
        .map_while(|i| {
            let mut b = [0u16; 512];
            let mut n = 512;
            (unsafe { RegEnumKeyExW(k.0, i, b.as_mut_ptr(), &mut n, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) } == 0).then(|| texto(&b))
        })
        .collect()
}

/// Sin marca está activa; con marca, el primer número par es «sí» e impar es «no».
fn activa(marca: Option<Vec<u8>>) -> bool {
    marca.is_none_or(|m| m.first().is_none_or(|x| x & 1 == 0))
}

/// El programa que hay dentro de una orden: `"C:\Program Files\X\x.exe" /auto` → la ruta.
pub fn programa(orden: &str) -> String {
    let o = expandir(orden.trim());
    if let Some(r) = o.strip_prefix('"') {
        return r.split('"').next().unwrap_or("").into();
    }
    let m = o.to_lowercase();
    // Sin comillas la ruta puede llevar espacios: vale el primer trozo que acabe en .exe.
    let fin = m.match_indices(".exe").map(|(i, _)| i + 4).find(|f| matches!(m.as_bytes().get(*f), None | Some(b' ')));
    fin.and_then(|f| o.get(..f)).unwrap_or_else(|| o.split(' ').next().unwrap_or("")).into()
}

fn expandir(x: &str) -> String {
    let mut b = vec![0u16; 4096];
    let n = unsafe { windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW(ancha(x).as_ptr(), b.as_mut_ptr(), 4096) };
    if n == 0 || n > 4096 { x.into() } else { texto(&b) }
}

fn carpeta(todos: bool) -> PathBuf {
    let base = std::env::var_os(if todos { "ProgramData" } else { "APPDATA" }).unwrap_or_default();
    PathBuf::from(base).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")
}

pub fn lista() -> Vec<Entrada> {
    let mut v = vec![];
    for (sitio, raiz, ruta) in [(Sitio::Usuario, HKEY_CURRENT_USER, RUN), (Sitio::Todos, HKEY_LOCAL_MACHINE, RUN), (Sitio::Todos32, HKEY_LOCAL_MACHINE, RUN32)] {
        let (mr, mk) = sitio.marca();
        for id in valores(raiz, ruta) {
            let orden = registro_texto(raiz, ruta, &id).unwrap_or_default();
            if !orden.is_empty() {
                v.push(Entrada { sitio, ficha: programa(&orden), orden, activa: activa(registro(mr, &mk, &id)), id, fija: false, falta: false });
            }
        }
    }
    for sitio in [Sitio::Carpeta, Sitio::CarpetaTodos] {
        let (mr, mk) = sitio.marca();
        for f in std::fs::read_dir(carpeta(sitio == Sitio::CarpetaTodos)).into_iter().flatten().flatten() {
            let id = f.file_name().to_string_lossy().into_owned();
            if !id.eq_ignore_ascii_case("desktop.ini") {
                let ruta = f.path().display().to_string();
                v.push(Entrada { sitio, activa: activa(registro(mr, &mk, &id)), id, ficha: ruta.clone(), orden: ruta, fija: false, falta: false });
            }
        }
    }
    for familia in claves(HKEY_CURRENT_USER, TIENDA) {
        let mut app = None;
        for tarea in claves(HKEY_CURRENT_USER, &format!("{TIENDA}\\{familia}")) {
            let Some(e) = registro(HKEY_CURRENT_USER, &format!("{TIENDA}\\{familia}\\{tarea}"), "State").and_then(|b| b.first().copied()) else { continue };
            // Las claves de otras cosas también viven aquí; las de arranque llevan además esta fecha o el «una vez activada».
            if registro(HKEY_CURRENT_USER, &format!("{TIENDA}\\{familia}\\{tarea}"), "UserEnabledStartupOnce").is_none() && registro(HKEY_CURRENT_USER, &format!("{TIENDA}\\{familia}\\{tarea}"), "LastDisabledTime").is_none() {
                continue;
            }
            // Al desinstalar, Windows deja aquí restos.
            let Some(app) = app.get_or_insert_with(|| crate::ficha::de_la_familia(&familia)) else { break };
            v.push(Entrada { sitio: Sitio::Tienda, id: format!("{familia}\\{tarea}"), orden: tr("Aplicación de Microsoft Store").into(), ficha: format!("app:{app}"), activa: matches!(e, 2 | 4), fija: matches!(e, 3 | 4), falta: false });
        }
    }
    for e in &mut v {
        e.falta = !e.ficha.starts_with("app:") && e.ficha.contains(":\\") && !std::path::Path::new(&e.ficha).exists();
    }
    v
}

fn poner(raiz: HKEY, ruta: &str, valor: &str, tipo: u32, datos: &[u8]) -> Result<(), Fallo> {
    let r = unsafe { RegSetKeyValueW(raiz, ancha(ruta).as_ptr(), ancha(valor).as_ptr(), tipo, datos.as_ptr().cast(), datos.len() as u32) };
    unsafe { SetLastError(r) };
    if r == 0 { Ok(()) } else { Err(Fallo::de(unsafe { GetLastError() })) }
}

/// La marca de Windows: 2 activa, 3 desactivada, y cuándo se desactivó.
fn marca(si: bool) -> [u8; 12] {
    let mut m = [0u8; 12];
    m[0] = if si { 2 } else { 3 };
    if !si {
        let mut t = unsafe { std::mem::zeroed() };
        unsafe { GetSystemTimeAsFileTime(&mut t) };
        m[4..8].copy_from_slice(&t.dwLowDateTime.to_le_bytes());
        m[8..].copy_from_slice(&t.dwHighDateTime.to_le_bytes());
    }
    m
}

pub fn cambiar(sitio: Sitio, id: &str, si: bool) -> Result<(), Fallo> {
    // Solo se toca algo que esté en la lista: esta función también se llama con permiso de administrador.
    let e = lista().into_iter().find(|e| e.sitio == sitio && e.id == id).ok_or_else(|| Fallo::Otro(tr("Ya no está en la lista de inicio.").into()))?;
    if e.fija {
        return Err(Fallo::Otro(tr("Lo ha fijado quien administra este equipo.").into()));
    }
    if sitio == Sitio::Tienda {
        return poner(HKEY_CURRENT_USER, &format!("{TIENDA}\\{id}"), "State", REG_DWORD, &(if si { 2u32 } else { 1 }).to_le_bytes());
    }
    let (raiz, ruta) = sitio.marca();
    poner(raiz, &ruta, id, REG_BINARY, &marca(si))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ordenes() {
        assert_eq!(programa("\"C:\\Program Files\\X\\x.exe\" /auto"), "C:\\Program Files\\X\\x.exe");
        assert_eq!(programa("C:\\Program Files\\X\\x.exe /auto"), "C:\\Program Files\\X\\x.exe");
        assert_eq!(programa("C:\\X.exe.d\\y.exe -a"), "C:\\X.exe.d\\y.exe");
        assert_eq!(programa("rundll32 a.dll,b"), "rundll32");
        assert!(programa("%windir%\\a.exe").to_lowercase().ends_with(":\\windows\\a.exe"));
        assert_eq!(programa(""), "");
    }

    #[test]
    fn marcas() {
        assert!(activa(None) && activa(Some(vec![2, 0])) && activa(Some(vec![6])) && !activa(Some(vec![3])) && !activa(Some(vec![7])));
        assert!(activa(Some(marca(true).into())) && !activa(Some(marca(false).into())));
        for s in ["usuario", "todos", "todos32", "carpeta", "carpetatodos", "tienda"] {
            assert_eq!(Sitio::de(s).unwrap().clave(), s);
        }
        assert!(matches!(cambiar(Sitio::Usuario, "no existe, seguro", false), Err(Fallo::Otro(_))));
    }

    /// Ida y vuelta con una entrada propia, que se borra al acabar.
    #[test]
    fn ida_y_vuelta() {
        let id = format!("AdminTareas prueba {}", std::process::id());
        let datos: Vec<u8> = ancha("C:\\no\\existe.exe").iter().flat_map(|x| x.to_le_bytes()).collect();
        poner(HKEY_CURRENT_USER, RUN, &id, REG_SZ, &datos).unwrap();
        let esta = || lista().into_iter().find(|e| e.id == id).unwrap().activa;
        let r = std::panic::catch_unwind(|| {
            assert!(esta());
            cambiar(Sitio::Usuario, &id, false).unwrap();
            assert!(!esta());
            cambiar(Sitio::Usuario, &id, true).unwrap();
            assert!(esta());
        });
        unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, ancha(RUN).as_ptr(), ancha(&id).as_ptr());
            RegDeleteKeyValueW(HKEY_CURRENT_USER, ancha(&Sitio::Usuario.marca().1).as_ptr(), ancha(&id).as_ptr());
        }
        r.unwrap();
    }
}
