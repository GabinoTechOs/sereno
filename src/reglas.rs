//! Lo que hay que hacerle a un programa cada vez que se abre. Se cumple mientras Sereno está abierto o tiene su
//! icono junto al reloj: no hay ningún servicio detrás.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::acciones::{self, Quien, Riesgo};
use crate::idiomas::trf;
use crate::muestreo::Proceso;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Regla {
    pub ruta: String,
    pub nombre: String,
    pub tranquilo: bool,
    pub prioridad: Option<u32>,
    /// Cuántos núcleos como mucho. Se guarda el número y no cuáles, por si se cambia de PC.
    pub nucleos: Option<u32>,
    /// No dejar que se quede abierto.
    pub cerrar: bool,
}

impl Regla {
    pub fn hace_algo(&self) -> bool {
        self.tranquilo || self.cerrar || self.prioridad.is_some() || self.nucleos.is_some()
    }
}

/// La carpeta de muchos programas lleva la versión y cambia al actualizarse: se compara sin esas cifras.
fn molde(ruta: &str) -> String {
    let trozos: Vec<&str> = ruta.split('\\').collect();
    let ultimo = trozos.len() - 1;
    let sin = |t: &str| if t.split(|c: char| !c.is_ascii_digit() && c != '.').any(|x| x.trim_matches('.').contains('.')) { t.chars().filter(|c| !c.is_ascii_digit() && *c != '.').collect() } else { t.to_string() };
    trozos.iter().enumerate().map(|(i, t)| if i == ultimo { t.to_string() } else { sin(t) }).collect::<Vec<_>>().join("\\").to_lowercase()
}

pub fn misma(a: &str, b: &str) -> bool {
    !a.is_empty() && molde(a) == molde(b)
}

fn archivo() -> PathBuf {
    crate::ajustes::carpeta().join("reglas.json")
}

pub fn leer() -> Vec<Regla> {
    std::fs::read(archivo()).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

fn guardar(v: &[Regla]) -> Result<(), String> {
    let (r, n) = (archivo(), archivo().with_extension("nuevo"));
    std::fs::write(&n, serde_json::to_string_pretty(v).unwrap()).and_then(|_| std::fs::rename(&n, &r)).map_err(|e| trf("No se pudieron guardar los ajustes: {}", &[&e]))
}

/// Pone la regla de ese programa, o la quita si no hace nada.
pub fn poner(r: Regla) -> Result<Vec<Regla>, String> {
    let mut v = leer();
    v.retain(|x| !misma(&x.ruta, &r.ruta));
    if r.hace_algo() {
        v.push(r);
    }
    v.sort_by_key(|r| r.nombre.to_lowercase());
    guardar(&v)?;
    Ok(v)
}

/// A este programa no se le ponen reglas: podría cerrarse a sí mismo.
pub fn es_mio(ruta: &str) -> bool {
    std::env::current_exe().is_ok_and(|r| misma(&r.display().to_string(), ruta))
}

/// Programas con los que Windows no ha dejado, para contarlo en la lista.
pub static SIN_PODER: Mutex<Vec<String>> = Mutex::new(vec![]);

#[derive(Default)]
pub struct Vigia {
    archivo: PathBuf,
    cambio: Option<SystemTime>,
    reglas: Vec<(String, Regla)>,
    vistos: HashSet<Quien>,
    /// Cierres seguidos de cada uno: si algo lo vuelve a abrir sin parar, se deja.
    cierres: HashMap<String, Vec<Instant>>,
    empezado: bool,
}

impl Vigia {
    pub fn nuevo() -> Vigia {
        Vigia { archivo: archivo(), ..Default::default() }
    }

    pub fn repasar(&mut self, procesos: &[Proceso]) {
        let cambio = std::fs::metadata(&self.archivo).and_then(|m| m.modified()).ok();
        let otras = cambio != self.cambio;
        if otras {
            self.cambio = cambio;
            self.reglas = leer().into_iter().map(|r| (molde(&r.ruta), r)).collect();
            SIN_PODER.lock().unwrap().clear();
        }
        self.mirar(procesos, otras);
    }

    fn mirar(&mut self, procesos: &[Proceso], otras: bool) {
        let hay = !self.reglas.is_empty();
        for p in procesos.iter().filter(|p| hay && !p.ruta.is_empty()) {
            let nuevo = !self.vistos.contains(&p.quien());
            if !nuevo && !otras {
                continue;
            }
            let suya = molde(&p.ruta);
            let Some((_, r)) = self.reglas.iter().find(|r| r.0 == suya) else { continue };
            // Lo que ya estaba abierto no se cierra: puede tener algo sin guardar.
            let r = r.clone();
            self.cumplir(&r, &suya, p, nuevo && self.empezado);
        }
        self.vistos = procesos.iter().map(|p| p.quien()).collect();
        self.empezado = true;
    }

    fn cumplir(&mut self, r: &Regla, suya: &str, p: &Proceso, recien: bool) {
        let riesgo = acciones::riesgo(p.pid, &p.nombre, &p.ruta);
        if matches!(riesgo, Riesgo::Vital(_)) || es_mio(&p.ruta) {
            return;
        }
        let mut hecho = vec![];
        if r.cerrar {
            let v = self.cierres.entry(suya.into()).or_default();
            v.retain(|t| t.elapsed() < Duration::from_secs(60));
            if recien && riesgo == Riesgo::Libre && v.len() < 5 {
                v.push(Instant::now());
                hecho.push(acciones::finalizar(p.quien()));
            }
        } else {
            if r.tranquilo {
                hecho.push(acciones::calmar(p.quien(), true));
            } else if let Some(cual) = r.prioridad {
                hecho.push(acciones::priorizar(p.quien(), cual));
            }
            if let Some((n, (_, todos))) = r.nucleos.zip(crate::sistema::detalle::nucleos(p.pid)) {
                hecho.push(acciones::repartir(p.quien(), primeros(todos, n)));
            }
        }
        if hecho.contains(&Err(acciones::Fallo::SinPermiso)) {
            let mut v = SIN_PODER.lock().unwrap();
            if !v.contains(&r.ruta) {
                v.push(r.ruta.clone());
            }
        }
    }
}

/// Los `n` últimos núcleos de los que hay: los primeros son los que más usa Windows.
fn primeros(todos: u64, n: u32) -> u64 {
    let mut m = todos;
    while m.count_ones() > n.max(1) {
        m &= m - 1;
    }
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::process::{Child, Command, Stdio};

    #[test]
    fn la_misma_aunque_se_actualice() {
        assert!(misma("C:\\X\\app-1.2.3\\x.exe", "c:\\x\\APP-1.10.0\\X.exe"));
        assert!(misma("C:\\WindowsApps\\Uno_1.2.3.0_x64__8we\\a.exe", "C:\\WindowsApps\\Uno_2.0.0.1_x64__8we\\a.exe"));
        assert!(!misma("C:\\Python311\\python.exe", "C:\\Python312\\python.exe"));
        assert!(!misma("C:\\a\\7z.exe", "C:\\a\\8z.exe") && !misma("", ""));
        assert_eq!((primeros(0xFF, 2), primeros(0b101, 9), primeros(0b100, 1)), (0xC0, 0b101, 0b100));
    }

    fn victima() -> (Child, Proceso) {
        let h = Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        let ruta = crate::sistema::nt::Rutas::nuevas().de(h.id()).unwrap();
        let c = crate::sistema::nt::procesos(&mut vec![]).into_iter().find(|c| c.pid == h.id()).unwrap();
        (h, Proceso { pid: c.pid, creado: c.creado, nombre: c.nombre, ruta, ..Default::default() })
    }

    /// Con programas propios: el que ya estaba se respeta y el que se abre después, no.
    #[test]
    fn cumple_las_reglas() {
        let (mut a, pa) = victima();
        let mut v = Vigia { reglas: vec![(molde(&pa.ruta), Regla { ruta: pa.ruta.clone(), cerrar: true, ..Default::default() })], ..Default::default() };
        v.mirar(std::slice::from_ref(&pa), true);
        assert!(a.try_wait().unwrap().is_none(), "el que ya estaba abierto sigue");
        let (mut b, pb) = victima();
        v.mirar(&[pa.clone(), pb], false);
        assert!(b.try_wait().unwrap().is_some(), "el nuevo se cierra");
        assert!(a.try_wait().unwrap().is_none());
        v.reglas[0].1 = Regla { ruta: pa.ruta.clone(), tranquilo: true, nucleos: Some(1), ..Default::default() };
        v.mirar(std::slice::from_ref(&pa), true);
        let n = crate::sistema::detalle::nucleos(pa.pid).unwrap().0.count_ones();
        let calma = acciones::tranquilo(pa.pid);
        a.kill().unwrap();
        a.wait().unwrap();
        assert!(calma && n == 1);
    }
}
