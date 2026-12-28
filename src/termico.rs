//! Lo que comparten Sereno y el termómetro: de qué procesador se fía, qué significa lo que lee y cómo se lo cuentan.

pub const SERVICIO: &str = "SerenoTermometro";
pub const TUBO: &str = r"\\.\pipe\Sereno.Termometro";
pub const MODULO: &str = "AMDFamily17.bin";

/// Por qué no hay cifra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Falta {
    /// PawnIO no está, o no se deja abrir.
    Controlador = 1,
    /// PawnIO no ha aceptado el módulo que lee el procesador.
    Modulo = 2,
    /// Ha contestado algo que no es de fiar.
    Lectura = 3,
    /// El termómetro no contesta.
    Termometro = 4,
}

pub fn escribir(x: Result<f32, Falta>) -> [u8; 8] {
    let (que, decimas) = match x {
        Ok(g) => (0, (g * 10.0).round() as i16),
        Err(f) => (f as u8, 0),
    };
    let d = decimas.to_le_bytes();
    [b'S', b'R', b'T', 1, que, 0, d[0], d[1]]
}

pub fn leer(b: &[u8]) -> Result<f32, Falta> {
    match b {
        [b'S', b'R', b'T', 1, que, _, a, c] => match que {
            0 => fiable(i16::from_le_bytes([*a, *c]) as f32 / 10.0).ok_or(Falta::Lectura),
            1 => Err(Falta::Controlador),
            2 => Err(Falta::Modulo),
            _ => Err(Falta::Lectura),
        },
        _ => Err(Falta::Termometro),
    }
}

/// Fuera de aquí no es una temperatura de verdad: mejor no enseñar nada.
fn fiable(g: f32) -> Option<f32> {
    (g > 0.0 && g < 120.0).then_some(g)
}

/// Lo que hay que restar en cada procesador, o `None` si no se sabe leer. Solo los AMD Ryzen, EPYC y Threadripper
/// (familias 17h, 19h y 1Ah): todos dan la temperatura en el mismo sitio.
fn ajuste_de(fabricante: &str, familia: u32, nombre: &str) -> Option<f32> {
    if fabricante != "AuthenticAMD" || ![0x17, 0x19, 0x1A].contains(&familia) {
        return None;
    }
    // Los primeros Ryzen con X dan de más a propósito, para que el ventilador corra antes.
    let suma = [("1600X", 20.0), ("1700X", 20.0), ("1800X", 20.0), ("2700X", 10.0), ("Threadripper 19", 27.0), ("Threadripper 29", 27.0)];
    Some(if familia == 0x17 { suma.iter().find(|s| nombre.contains(s.0)).map_or(0.0, |s| s.1) } else { 0.0 })
}

#[cfg(target_arch = "x86_64")]
pub fn ajuste() -> Option<f32> {
    use std::arch::x86_64::__cpuid;
    let texto = |v: &[u32]| String::from_utf8_lossy(&v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>()).trim_matches('\0').trim().to_string();
    let (c, f) = (__cpuid(0), __cpuid(1).eax);
    let familia = (f >> 8 & 0xF) + if f >> 8 & 0xF == 0xF { f >> 20 & 0xFF } else { 0 };
    let nombre: Vec<u32> = (0x8000_0002..=0x8000_0004u32).flat_map(|n| if __cpuid(0x8000_0000).eax >= n { let c = __cpuid(n); [c.eax, c.ebx, c.ecx, c.edx] } else { [0; 4] }).collect();
    ajuste_de(&texto(&[c.ebx, c.edx, c.ecx]), familia, &texto(&nombre))
}

#[cfg(not(target_arch = "x86_64"))]
pub fn ajuste() -> Option<f32> {
    None
}

/// Dónde está la temperatura dentro del procesador.
pub const SITIO: u64 = 0x0005_9800;

/// De lo que hay en ese sitio a grados: van en octavos desde el bit 21, y a veces contados desde 49 bajo cero.
pub fn grados(v: u32, ajuste: f32) -> Option<f32> {
    if v == 0 || v == u32::MAX {
        return None;
    }
    let baja = v >> 19 & 1 == 1 || v >> 16 & 3 == 3;
    fiable((v >> 21) as f32 / 8.0 - if baja { 49.0 } else { 0.0 } - ajuste)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_bits_a_grados() {
        assert_eq!(grados(500 << 21, 0.0), Some(62.5));
        assert_eq!(grados(892 << 21 | 1 << 19, 0.0), Some(62.5), "contada desde -49");
        assert_eq!(grados(892 << 21 | 3 << 16, 0.0), Some(62.5));
        assert_eq!(grados(660 << 21, 20.0), Some(62.5));
        for raro in [0, u32::MAX, 0x7FF << 21, 10 << 21 | 1 << 19] {
            assert_eq!(grados(raro, 0.0), None, "{raro:x}");
        }
    }

    #[test]
    fn procesadores() {
        assert_eq!(ajuste_de("AuthenticAMD", 0x19, "AMD Ryzen 7 5800X 8-Core Processor"), Some(0.0));
        assert_eq!(ajuste_de("AuthenticAMD", 0x17, "AMD Ryzen 7 2700X Eight-Core Processor"), Some(10.0));
        assert_eq!(ajuste_de("AuthenticAMD", 0x15, "AMD FX-8350"), None);
        assert_eq!(ajuste_de("GenuineIntel", 6, "Intel Core i7"), None);
    }

    #[test]
    fn mensaje() {
        assert_eq!(leer(&escribir(Ok(62.54))), Ok(62.5));
        for f in [Falta::Controlador, Falta::Modulo, Falta::Lectura] {
            assert_eq!(leer(&escribir(Err(f))), Err(f));
        }
        assert_eq!(leer(b"otracosa"), Err(Falta::Termometro));
        assert_eq!(leer(&[]), Err(Falta::Termometro));
        assert_eq!(leer(&escribir(Ok(900.0))), Err(Falta::Lectura));
    }
}
