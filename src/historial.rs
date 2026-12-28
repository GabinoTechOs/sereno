//! El historial en disco: un resumen por minuto durante 30 días, solo en este PC. Se puede apagar y borrar.
//!
//! Un archivo por día, que solo crece por el final. Dentro hay tres clases de anotación: «empiezo» (vacía la lista de
//! nombres), «este nombre es el número tal» y «en este minuto se usó esto». Si se corta a medias, se tira el final.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::muestreo::{Punto, destacados};

pub const DIAS: u64 = 30;
/// Ni en el peor caso pasa de aquí. Un día entero son unos 0,3 MB.
const TOPE: u64 = 64 << 20;
const DIA: u64 = 86_400;

const EMPIEZO: u8 = 0;
const NOMBRE: u8 = 1;
const MINUTO: u8 = 2;

pub fn carpeta() -> PathBuf {
    crate::ajustes::carpeta().join("historial")
}

fn segundos(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Con dos bytes basta para dibujar: guarda la cifra con un error menor del 0,1 %.
fn encoger(x: f32) -> u16 {
    if x < 0.01 { 0 } else { (((x as f64 / 0.01).log2() * 1300.0) + 1.0).round().clamp(1.0, 65535.0) as u16 }
}

fn agrandar(x: u16) -> f32 {
    if x == 0 { 0.0 } else { (0.01 * ((x - 1) as f64 / 1300.0).exp2()) as f32 }
}

/// Los archivos de días, del más antiguo al más nuevo.
fn dias(c: &Path) -> Vec<(u64, PathBuf, u64)> {
    let mut v: Vec<_> = std::fs::read_dir(c).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().to_str()?.strip_suffix(".dia")?.parse().ok()?, e.path(), e.metadata().ok()?.len()))).collect();
    v.sort();
    v
}

pub fn ocupa() -> u64 {
    dias(&carpeta()).iter().map(|d| d.2).sum()
}

/// Borra todo lo guardado.
pub fn borrar() -> std::io::Result<()> {
    for (_, r, _) in dias(&carpeta()) {
        std::fs::remove_file(r)?;
    }
    Ok(())
}

/// Lee anotaciones hasta el final o hasta la primera que esté a medias. Devuelve cuánto era bueno.
fn repasar(b: &[u8], mut cada: impl FnMut(Punto)) -> usize {
    let mut nombres: Vec<(Arc<str>, Arc<str>)> = vec![];
    let mut i = 0;
    let corto = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?));
    let cinco = |i: usize| -> Option<[f32; 5]> {
        let mut v = [0.0; 5];
        for (n, x) in v.iter_mut().enumerate() {
            *x = agrandar(corto(i + n * 2)?);
        }
        Some(v)
    };
    loop {
        let una = |nombres: &mut Vec<(Arc<str>, Arc<str>)>, cada: &mut dyn FnMut(Punto)| -> Option<usize> {
            match *b.get(i)? {
                EMPIEZO => {
                    nombres.clear();
                    Some(i + 1)
                }
                NOMBRE => {
                    let (n, f) = (corto(i + 1)? as usize, corto(i + 3)? as usize);
                    let texto = |a: usize, n: usize| Some(Arc::from(std::str::from_utf8(b.get(a..a + n)?).ok()?));
                    nombres.push((texto(i + 5, n)?, texto(i + 5 + n, f)?));
                    Some(i + 5 + n + f)
                }
                MINUTO => {
                    let hora = u32::from_le_bytes(b.get(i + 1..i + 5)?.try_into().ok()?) as u64 * 60;
                    let (v, n) = (cinco(i + 5)?, *b.get(i + 15)? as usize);
                    let mut destacan = Vec::with_capacity(n);
                    for k in 0..n {
                        let j = i + 16 + k * 12;
                        let (nombre, ficha) = nombres.get(corto(j)? as usize)?.clone();
                        destacan.push((nombre, ficha, cinco(j + 2)?));
                    }
                    cada(Punto { hora: SystemTime::UNIX_EPOCH + Duration::from_secs(hora), v, destacan, ..Default::default() });
                    Some(i + 16 + n * 12)
                }
                _ => None,
            }
        };
        match una(&mut nombres, &mut cada) {
            Some(j) => i = j,
            None => return i,
        }
    }
}

/// Lo guardado desde hace `s` segundos.
pub fn leer(s: u64) -> Vec<Arc<Punto>> {
    leer_de(&carpeta(), s)
}

fn leer_de(c: &Path, s: u64) -> Vec<Arc<Punto>> {
    let desde = SystemTime::now() - Duration::from_secs(s);
    let mut v = vec![];
    for (d, r, _) in dias(c) {
        if (d + 1) * DIA > segundos(desde)
            && let Ok(b) = std::fs::read(r)
        {
            repasar(&b, |p| {
                if p.hora >= desde {
                    v.push(Arc::new(p));
                }
            });
        }
    }
    // Si se cambia la hora del equipo puede haber anotaciones desordenadas.
    v.sort_by_key(|p| p.hora);
    v
}

/// Junta las lecturas de cada minuto y las va apuntando.
pub struct Apunte {
    carpeta: PathBuf,
    minuto: u64,
    cuantas: f32,
    v: [f32; 5],
    programas: HashMap<Arc<str>, (Arc<str>, [f32; 5])>,
    abierto: Option<(u64, File, HashMap<Arc<str>, u16>)>,
}

impl Apunte {
    pub fn nuevo() -> Apunte {
        Apunte::en(carpeta())
    }

    fn en(carpeta: PathBuf) -> Apunte {
        Apunte { carpeta, minuto: 0, cuantas: 0.0, v: [0.0; 5], programas: HashMap::new(), abierto: None }
    }

    pub fn anotar(&mut self, p: &Punto) {
        let m = segundos(p.hora) / 60;
        if m != self.minuto {
            self.cerrar();
            self.minuto = m;
        }
        self.cuantas += 1.0;
        for i in 0..5 {
            self.v[i] += p.v[i];
        }
        for (n, f, u) in &p.destacan {
            let x = self.programas.entry(n.clone()).or_insert_with(|| (f.clone(), [0.0; 5]));
            for i in 0..5 {
                x.1[i] += u[i];
            }
        }
    }

    /// Suelta el archivo, por ejemplo porque se ha apagado el historial.
    pub fn soltar(&mut self) {
        self.abierto = None;
        self.cuantas = 0.0;
        self.v = [0.0; 5];
        self.programas.clear();
    }

    /// Escribe el minuto que se estaba juntando. Si otra copia ya está guardando, no hace nada.
    pub fn cerrar(&mut self) {
        let n = std::mem::take(&mut self.cuantas);
        let (v, programas) = (std::mem::take(&mut self.v).map(|x| x / n), std::mem::take(&mut self.programas));
        if n == 0.0 {
            return;
        }
        let programas: Vec<_> = programas.into_iter().map(|(k, (f, u))| (k, f, u.map(|x| x / n))).collect();
        let usos: Vec<[f32; 5]> = programas.iter().map(|p| p.2).collect();
        let _ = self.escribir(v, destacados(&usos).into_iter().map(|i| &programas[i]).collect());
    }

    fn escribir(&mut self, v: [f32; 5], programas: Vec<&(Arc<str>, Arc<str>, [f32; 5])>) -> std::io::Result<()> {
        let dia = self.minuto * 60 / DIA;
        let mut b = vec![];
        let ruta = self.carpeta.join(format!("{dia}.dia"));
        // Si lo han borrado mientras tanto, se empieza otro.
        if self.abierto.as_ref().is_none_or(|a| a.0 != dia) || !ruta.exists() {
            self.abierto = None;
            std::fs::create_dir_all(&self.carpeta)?;
            self.limpiar(dia);
            // Los demás pueden leer y borrar, pero no escribir a la vez.
            let mut f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(1 | 4).open(&ruta)?;
            let mut antes = vec![];
            f.read_to_end(&mut antes)?;
            let bueno = repasar(&antes, |_| {}) as u64;
            f.set_len(bueno)?;
            b.push(EMPIEZO);
            self.abierto = Some((dia, f, HashMap::new()));
        }
        let (_, f, nombres) = self.abierto.as_mut().unwrap();
        let mut filas = vec![];
        for (n, ficha, u) in programas {
            let k = match nombres.get(n) {
                Some(k) => *k,
                None => {
                    let k = nombres.len() as u16;
                    let (n1, f1) = (recortar(n), recortar(ficha));
                    b.push(NOMBRE);
                    b.extend((n1.len() as u16).to_le_bytes());
                    b.extend((f1.len() as u16).to_le_bytes());
                    b.extend(n1.as_bytes());
                    b.extend(f1.as_bytes());
                    nombres.insert(n.clone(), k);
                    k
                }
            };
            filas.extend(k.to_le_bytes());
            u.iter().for_each(|x| filas.extend(encoger(*x).to_le_bytes()));
        }
        b.push(MINUTO);
        b.extend((self.minuto as u32).to_le_bytes());
        v.iter().for_each(|x| b.extend(encoger(*x).to_le_bytes()));
        b.push((filas.len() / 12) as u8);
        b.extend(filas);
        let bien = f.seek(SeekFrom::End(0)).and_then(|_| f.write_all(&b));
        // Borrado o lleno: la próxima vez se abre de nuevo.
        if bien.is_err() || nombres.len() > 60_000 {
            self.abierto = None;
        }
        bien
    }

    /// Quita los días que ya no tocan y, si aun así ocupa demasiado, los más antiguos.
    fn limpiar(&self, hoy: u64) {
        let v = dias(&self.carpeta);
        let mut total: u64 = v.iter().map(|d| d.2).sum();
        for (d, r, n) in v {
            if d + DIAS < hoy || total > TOPE && d < hoy {
                let _ = std::fs::remove_file(r);
                total -= n;
            }
        }
    }
}

fn recortar(x: &str) -> &str {
    &x[..x.floor_char_boundary(1000)]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(n: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("sereno-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        c
    }

    fn punto(hace: u64, cpu: f32, quien: &str) -> Punto {
        Punto { hora: SystemTime::UNIX_EPOCH + Duration::from_secs((segundos(SystemTime::now()) / 60 - hace) * 60), v: [cpu, 50.0, 0.0, 2e6, 0.0], destacan: vec![(quien.into(), "C:\\ñ.exe".into(), [cpu, 3e9, 0.0, 0.0, 0.0])], ..Default::default() }
    }

    #[test]
    fn dos_bytes_bastan() {
        for x in [0.0f32, 0.05, 1.0, 99.9, 1234.0, 3.2e9, 6e10] {
            assert!((agrandar(encoger(x)) - x).abs() <= x * 0.001, "{x} {}", agrandar(encoger(x)));
        }
    }

    #[test]
    fn va_y_vuelve() {
        let c = carpeta("hist");
        let mut a = Apunte::en(c.clone());
        a.anotar(&punto(3, 10.0, "uno"));
        a.anotar(&punto(3, 30.0, "uno"));
        a.anotar(&punto(2, 50.0, "dós"));
        // Mientras alguien escribe, otra copia no puede, pero sí leer.
        let mut otra = Apunte::en(c.clone());
        a.cerrar();
        otra.anotar(&punto(1, 99.0, "otra"));
        otra.cerrar();
        let v = leer_de(&c, 86_400);
        assert_eq!(v.len(), 2);
        assert!((v[0].v[0] - 20.0).abs() < 0.1 && (v[0].v[3] - 2e6).abs() < 3e3);
        assert_eq!((&*v[1].destacan[0].0, &*v[1].destacan[0].1), ("dós", "C:\\ñ.exe"));
        drop(a);
        // Un corte a medias no estropea lo anterior ni lo que viene después.
        let d = dias(&c).pop().unwrap().1;
        std::fs::OpenOptions::new().append(true).open(&d).unwrap().write_all(&[MINUTO, 1, 2]).unwrap();
        let mut b = Apunte::en(c.clone());
        b.anotar(&punto(1, 70.0, "tres"));
        b.cerrar();
        let v = leer_de(&c, 86_400);
        assert_eq!(v.len(), 3);
        assert_eq!(&*v[2].destacan[0].0, "tres");
        drop(b);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn se_borra_aunque_se_este_escribiendo() {
        let c = carpeta("borra");
        let mut a = Apunte::en(c.clone());
        a.anotar(&punto(2, 10.0, "uno"));
        a.cerrar();
        std::fs::remove_file(&dias(&c)[0].1).unwrap();
        assert!(leer_de(&c, 86_400).is_empty());
        a.anotar(&punto(1, 20.0, "uno"));
        a.cerrar();
        let v = leer_de(&c, 86_400);
        assert_eq!((v.len(), &*v[0].destacan[0].0), (1, "uno"));
        drop(a);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn solo_treinta_dias() {
        let c = carpeta("dias");
        std::fs::create_dir_all(&c).unwrap();
        let hoy = segundos(SystemTime::now()) / DIA;
        for d in [hoy - 31, hoy - 30, hoy - 1] {
            std::fs::write(c.join(format!("{d}.dia")), [EMPIEZO]).unwrap();
        }
        std::fs::write(c.join("ajeno.txt"), "x").unwrap();
        let mut a = Apunte::en(c.clone());
        a.anotar(&punto(0, 1.0, "x"));
        a.cerrar();
        drop(a);
        assert_eq!(dias(&c).iter().map(|d| d.0).collect::<Vec<_>>(), [hoy - 30, hoy - 1, hoy]);
        assert!(c.join("ajeno.txt").exists());
        std::fs::remove_dir_all(&c).unwrap();
    }
}
