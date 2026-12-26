//! Los textos están escritos en español dentro del programa, y cada idioma tiene su tabla en esta carpeta.
//! Para añadir uno: copiar `en.rs`, traducir la segunda columna y ponerlo en `IDIOMAS`. Las pruebas avisan de lo que falte.
//! Lo que no esté en la tabla sale en español. El árabe y el hebreo todavía no: hay que girar la ventana entera.

mod bn;
mod de;
mod en;
mod fr;
mod hi;
mod id;
mod pt;
mod ru;
mod zh;

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub struct Idioma {
    pub codigo: &'static str,
    /// Cómo se llama a sí mismo. Con « · », delante va en letras latinas para cuando su letra no está cargada.
    pub nombre: &'static str,
    /// Número de Windows para la lengua, sin el país.
    windows: u16,
    textos: &'static [(&'static str, &'static str)],
    /// Escribe 1,5 y no 1.5.
    pub coma: bool,
    /// Escribe 5 % y no 5%.
    pub separa: bool,
    /// Letra de Windows que hace falta además de la normal: corriente y negrita.
    pub letra: [&'static str; 2],
}

const fn i(codigo: &'static str, nombre: &'static str, windows: u16, textos: &'static [(&'static str, &'static str)], coma: bool, letra: [&'static str; 2]) -> Idioma {
    Idioma { codigo, nombre, windows, textos, coma, separa: matches!(codigo.as_bytes(), b"es" | b"fr" | b"de" | b"ru"), letra }
}

const LATINA: [&str; 2] = ["", ""];
const INDIA: [&str; 2] = ["Nirmala.ttc", "Nirmala.ttc"];

pub static IDIOMAS: [Idioma; 10] = [
    i("es", "Español", 0x0A, &[], true, LATINA),
    i("en", "English", 0x09, en::TEXTOS, false, LATINA),
    i("zh", "Chinese · 中文", 0x04, zh::TEXTOS, false, ["msyh.ttc", "msyhbd.ttc"]),
    i("hi", "Hindi · हिन्दी", 0x39, hi::TEXTOS, false, INDIA),
    i("fr", "Français", 0x0C, fr::TEXTOS, true, LATINA),
    i("bn", "Bengali · বাংলা", 0x45, bn::TEXTOS, false, INDIA),
    i("pt", "Português", 0x16, pt::TEXTOS, true, LATINA),
    i("ru", "Русский", 0x19, ru::TEXTOS, true, LATINA),
    i("id", "Bahasa Indonesia", 0x21, id::TEXTOS, true, LATINA),
    i("de", "Deutsch", 0x07, de::TEXTOS, true, LATINA),
];

static ACTUAL: AtomicUsize = AtomicUsize::new(0);
static TABLAS: [OnceLock<HashMap<&'static str, &'static str>>; IDIOMAS.len()] = [const { OnceLock::new() }; IDIOMAS.len()];

/// El de Windows. Si no lo tenemos, inglés; si es otra lengua de España, español.
fn de_windows(id: u16) -> usize {
    let l = id & 0x3FF;
    let l = if [0x03, 0x2D, 0x56].contains(&l) { 0x0A } else { l };
    IDIOMAS.iter().position(|i| i.windows == l).unwrap_or(1)
}

/// `codigo` vacío es «como Windows».
pub fn poner(codigo: &str) {
    let i = IDIOMAS.iter().position(|i| i.codigo == codigo).unwrap_or_else(|| de_windows(unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }));
    ACTUAL.store(i, Relaxed);
}

pub fn actual() -> &'static Idioma {
    &IDIOMAS[ACTUAL.load(Relaxed)]
}

pub fn tr(x: &'static str) -> &'static str {
    let i = ACTUAL.load(Relaxed);
    if i == 0 { x } else { en_idioma(i, x) }
}

fn en_idioma(i: usize, x: &'static str) -> &'static str {
    TABLAS[i].get_or_init(|| IDIOMAS[i].textos.iter().copied().collect()).get(x).copied().unwrap_or(x)
}

/// Traduce la frase y pone cada dato en su hueco `{}`, por orden.
pub fn trf(x: &'static str, datos: &[&dyn Display]) -> String {
    rellenar(tr(x), datos)
}

fn rellenar(x: &str, datos: &[&dyn Display]) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let mut datos = datos.iter();
    for (i, t) in x.split("{}").enumerate() {
        if i > 0 && let Some(d) = datos.next() {
            let _ = write!(s, "{d}");
        }
        s.push_str(t);
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Todos los textos que pide el programa, sacados de su propio código.
    fn pedidos() -> Vec<String> {
        fn mirar(d: &std::path::Path, v: &mut Vec<String>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    mirar(&p, v);
                    continue;
                }
                let t = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
                let t = t.split("#[cfg(test)]\nmod").next().unwrap();
                for (i, _) in t.match_indices("tr(\"").filter(|(i, _)| !t[..*i].ends_with('s')).chain(t.match_indices("trf(\"")) {
                    let r = &t[i..][t[i..].find('"').unwrap() + 1..];
                    let mut fin = 0;
                    while r.as_bytes()[fin] != b'"' {
                        fin += if r.as_bytes()[fin] == b'\\' { 2 } else { 1 };
                    }
                    v.push(r[..fin].replace("\\n", "\n").replace("\\\"", "\""));
                }
            }
        }
        let mut v = vec![];
        mirar(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut v);
        v.extend(crate::muestreo::MEDIDAS.map(String::from));
        v.extend(crate::mejoras::MEJORAS.iter().flat_map(|m| [m.grupo, m.nombre, m.que]).map(String::from));
        v.extend(crate::saber::textos().map(String::from));
        v.extend(crate::ui::textos().map(String::from));
        v.sort();
        v.dedup();
        v
    }

    #[test]
    fn no_falta_ni_sobra_ninguno() {
        let p = pedidos();
        assert!(p.len() > 350, "{}", p.len());
        for i in IDIOMAS.iter().skip(1) {
            let tabla: HashMap<_, _> = i.textos.iter().copied().collect();
            assert_eq!(tabla.len(), i.textos.len(), "{}: hay repetidos", i.codigo);
            let faltan: Vec<_> = p.iter().filter(|x| !tabla.contains_key(x.as_str())).collect();
            assert!(faltan.is_empty(), "{}: faltan {} {faltan:#?}", i.codigo, faltan.len());
            let sobran: Vec<_> = tabla.keys().filter(|x| !p.iter().any(|y| y == *x)).collect();
            assert!(sobran.is_empty(), "{}: sobran {sobran:#?}", i.codigo);
            for (a, b) in i.textos {
                assert!(!b.is_empty() || a.is_empty());
                assert_eq!(a.matches("{}").count(), b.matches("{}").count(), "huecos en «{a}»");
            }
        }
    }

    #[test]
    fn el_de_windows() {
        assert_eq!([0x0C0A, 0x080A, 0x0409, 0x0403, 0x0407, 0x0416, 0x0804, 0x0411].map(|x| IDIOMAS[de_windows(x)].codigo), ["es", "es", "en", "es", "de", "pt", "zh", "en"]);
        assert_eq!(rellenar("a {} b {}", &[&1, &"{}"]), "a 1 b {}");
    }
}
