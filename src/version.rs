//! Versiones nuevas. Apagado de fábrica: solo se pregunta si el usuario lo enciende o pulsa el botón.
//!
//! Se mira en las descargas oficiales del proyecto y nada más. Lo que se baja se comprueba con la huella SHA-256 que
//! publica GitHub, y solo se abre el instalador, a la vista, cuando el usuario lo pide. En la Tienda actualiza Windows.

use std::path::PathBuf;

use serde::Deserialize;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::*;

use crate::idiomas::{tr, trf};
use crate::sistema::nt::ancha;

const AQUI: &str = env!("CARGO_PKG_VERSION");
const LISTA: &str = "https://api.github.com/repos/GabinoTechOs/sereno/releases?per_page=10";
const DESCARGAS: &str = "https://github.com/GabinoTechOs/sereno/releases/download/";
/// El instalador ocupa 5 MB: algo mucho mayor no es el nuestro.
const TOPE: usize = 64 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Nueva {
    pub version: String,
    donde: String,
    huella: String,
}

impl Nueva {
    pub fn pagina(&self) -> String {
        format!("https://github.com/GabinoTechOs/sereno/releases/tag/v{}", self.version)
    }
}

#[derive(Deserialize)]
struct Entrega {
    tag_name: String,
    draft: bool,
    assets: Vec<Archivo>,
}

#[derive(Deserialize)]
struct Archivo {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

fn numeros(v: &str) -> Option<[u32; 3]> {
    let v: Vec<u32> = v.trim_start_matches('v').split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    v.try_into().ok()
}

/// La más nueva de la lista, si es posterior a esta y tiene instalador con su huella.
fn elegir(lista: &[u8], esta: &str) -> Result<Option<Nueva>, String> {
    let v: Vec<Entrega> = serde_json::from_slice(lista).map_err(|_| tr("GitHub ha contestado algo que no entiendo.").to_string())?;
    let mejor = v.into_iter().filter(|e| !e.draft).filter_map(|e| Some((numeros(&e.tag_name)?, e))).max_by_key(|e| e.0);
    Ok(mejor.filter(|m| Some(m.0) > numeros(esta)).and_then(|(n, e)| {
        let version = format!("{}.{}.{}", n[0], n[1], n[2]);
        let nombre = format!("Sereno-{version}-instalador.exe");
        let a = e.assets.into_iter().find(|a| a.name == nombre && a.browser_download_url.starts_with(DESCARGAS))?;
        let huella = a.digest?.strip_prefix("sha256:")?.to_lowercase();
        (huella.len() == 64).then_some(Nueva { version, donde: a.browser_download_url, huella })
    }))
}

struct Red(*mut std::ffi::c_void);
impl Drop for Red {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Pide una dirección https y devuelve lo que contesta. No manda nada del PC ni del usuario.
pub fn pedir(url: &str) -> Result<Vec<u8>, String> {
    let resto = url.strip_prefix("https://").ok_or("https")?;
    let (equipo, ruta) = resto.split_at(resto.find('/').unwrap_or(resto.len()));
    let mal = || trf("No he podido conectar con GitHub ({}).", &[&unsafe { GetLastError() }]);
    let abrir = |h: *mut std::ffi::c_void| if h.is_null() { Err(mal()) } else { Ok(Red(h)) };
    unsafe {
        let nada = std::ptr::null();
        let s = abrir(WinHttpOpen(ancha("Sereno").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, nada, nada, 0))?;
        WinHttpSetTimeouts(s.0, 10_000, 10_000, 15_000, 30_000);
        let c = abrir(WinHttpConnect(s.0, ancha(equipo).as_ptr(), 443, 0))?;
        let p = abrir(WinHttpOpenRequest(c.0, ancha("GET").as_ptr(), ancha(ruta).as_ptr(), nada, nada, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        if WinHttpSendRequest(p.0, nada, 0, std::ptr::null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(p.0, std::ptr::null_mut()) == 0 {
            return Err(mal());
        }
        let (mut estado, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(p.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, nada, (&raw mut estado).cast(), &mut n, std::ptr::null_mut());
        if estado != 200 {
            return Err(trf("No he podido conectar con GitHub ({}).", &[&estado]));
        }
        let (mut v, mut b) = (vec![], vec![0u8; 64 << 10]);
        loop {
            let mut n = 0;
            if WinHttpReadData(p.0, b.as_mut_ptr().cast(), b.len() as u32, &mut n) == 0 {
                return Err(mal());
            }
            if n == 0 {
                return Ok(v);
            }
            v.extend_from_slice(&b[..n as usize]);
            if v.len() > TOPE {
                return Err(tr("Lo que hay para descargar es demasiado grande. No lo toco.").into());
            }
        }
    }
}

pub fn sha256(b: &[u8]) -> String {
    let mut h = [0u8; 32];
    let r = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, b.as_ptr(), b.len() as u32, h.as_mut_ptr(), 32) };
    if r != 0 { String::new() } else { h.iter().map(|x| format!("{x:02x}")).collect() }
}

pub fn buscar() -> Result<Option<Nueva>, String> {
    elegir(&pedir(LISTA)?, AQUI)
}

/// Esta copia la puso el instalador: las demás se actualizan a mano.
pub fn instalada() -> bool {
    std::env::current_exe().is_ok_and(|r| r.with_file_name("unins000.exe").exists())
}

/// Baja el instalador, comprueba que es el que se publicó y lo abre.
pub fn instalar(n: &Nueva) -> Result<(), String> {
    let b = pedir(&n.donde)?;
    if sha256(&b) != n.huella {
        return Err(tr("Lo descargado no coincide con lo publicado. No lo abro.").into());
    }
    let c: PathBuf = crate::ajustes::carpeta().join("version");
    let r = c.join(format!("Sereno-{}-instalador.exe", n.version));
    std::fs::create_dir_all(&c).and_then(|_| std::fs::write(&r, &b)).map_err(|e| e.to_string())?;
    crate::acciones::ejecutar(&r.display().to_string(), "", "open").map_err(|f| f.to_string())
}

/// Al abrir ya no hace falta el instalador de la vez anterior.
pub fn limpiar() {
    let _ = std::fs::remove_dir_all(crate::ajustes::carpeta().join("version"));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lista(v: &[(&str, bool, &str, &str)]) -> Vec<u8> {
        let v: Vec<_> = v.iter().map(|(t, borrador, url, huella)| serde_json::json!({"tag_name": t, "draft": borrador, "assets": [{"name": format!("Sereno-{}-instalador.exe", &t[1..]), "browser_download_url": url, "digest": huella}]})).collect();
        serde_json::to_vec(&v).unwrap()
    }

    #[test]
    fn solo_la_buena() {
        let h = format!("sha256:{}", "A".repeat(64));
        let url = format!("{DESCARGAS}v0.10.0/x.exe");
        let n = elegir(&lista(&[("v0.9.0", false, &url, &h), ("v0.10.0", false, &url, &h), ("v2.0.0", true, &url, &h)]), "0.9.5").unwrap().unwrap();
        assert_eq!((n.version.as_str(), n.huella), ("0.10.0", "a".repeat(64)), "los borradores no cuentan y 10 es más que 9");
        for (l, esta) in [(lista(&[("v0.10.0", false, &url, &h)]), "0.10.0"), (lista(&[("v0.10.0", false, "https://otro.sitio/x.exe", &h)]), "0.1.0"), (lista(&[("v0.10.0", false, &url, "sha256:corta")]), "0.1.0"), (lista(&[("vieja", false, &url, &h)]), "0.1.0")] {
            assert_eq!(elegir(&l, esta), Ok(None));
        }
        assert!(elegir(b"<html>", "0.1.0").is_err());
    }

    #[test]
    fn huellas() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    /// Con las descargas de verdad: baja el instalador publicado y comprueba su huella, sin abrirlo.
    #[test]
    #[ignore = "se conecta a GitHub"]
    fn de_verdad() {
        let n = elegir(&pedir(LISTA).unwrap(), "0.0.1").unwrap().unwrap();
        assert_eq!(sha256(&pedir(&n.donde).unwrap()), n.huella);
        println!("{n:?}");
    }
}
