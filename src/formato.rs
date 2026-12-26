//! Cifras como se escriben en cada idioma.

use crate::idiomas::trf;

pub fn coma(x: String) -> String {
    if crate::idiomas::actual().coma { x.replace('.', ",") } else { x }
}

pub fn tanto(x: f32) -> String {
    let n = if x < 0.05 { "0".into() } else if x < 10.0 { coma(format!("{x:.1}")) } else { format!("{x:.0}") };
    if crate::idiomas::actual().separa { format!("{n} %") } else { n + "%" }
}

/// Con las mismas unidades que Windows: 1 KB son 1024 bytes.
pub fn gigas(x: f64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut x, mut i) = (x, 0);
    while x >= 999.5 && i < 4 {
        x /= 1024.0;
        i += 1;
    }
    let d = if i == 0 || x >= 99.95 || i == 1 { 0 } else { 1 };
    coma(format!("{x:.d$} {}", U[i]))
}

pub fn por_segundo(x: f64) -> String {
    if x < 1.0 { "0".into() } else { gigas(x) + "/s" }
}

/// La red se mide en bits, como la anuncian las compañías.
pub fn bits(bytes: f64) -> String {
    let b = bytes * 8.0;
    if b >= 1e9 { coma(format!("{:.1} Gb/s", b / 1e9)) } else if b >= 9.95e6 { format!("{:.0} Mb/s", b / 1e6) } else if b >= 1e6 { coma(format!("{:.1} Mb/s", b / 1e6)) } else if b >= 1e3 { format!("{:.0} kb/s", b / 1e3) } else { "0".into() }
}

pub fn duracion(s: u64) -> String {
    let (d, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    match (d, h) {
        (0, 0) => trf("{} min", &[&m]),
        (0, _) => trf("{} h {} min", &[&h, &m]),
        (1, _) => trf("1 día y {} h", &[&h]),
        _ => trf("{} días y {} h", &[&d, &h]),
    }
}

/// Para buscar sin fijarse en mayúsculas ni tildes.
pub fn llano(x: &str) -> String {
    x.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cifras() {
        assert_eq!((tanto(0.01), tanto(3.14), tanto(42.4)), ("0 %".into(), "3,1 %".into(), "42 %".into()));
        assert_eq!((gigas(0.0), gigas(1023.0), gigas(1536.0 * 1024.0), gigas(300.0 * 1048576.0)), ("0 B".into(), "1 KB".into(), "1,5 MB".into(), "300 MB".into()));
        assert_eq!(gigas(31.9 * 1073741824.0), "31,9 GB");
        assert_eq!((bits(125000.0), bits(125e6), bits(10.0)), ("1,0 Mb/s".into(), "1,0 Gb/s".into(), "0".into()));
        assert_eq!((duracion(59), duracion(3700), duracion(90000)), ("0 min".into(), "1 h 1 min".into(), "1 día y 1 h".into()));
        assert_eq!(llano("Gestión ÑU"), "gestion ñu");
    }
}
