use crate::idiomas::trf;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Tema {
    Sistema,
    Claro,
    Oscuro,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub tema: Tema,
    /// Código del idioma; vacío es el de Windows.
    pub idioma: String,
    /// Milisegundos entre lecturas; 0 es en pausa.
    pub ritmo: u32,
    pub encima: bool,
    /// Columna por la que se ordena: 0 el nombre, 1 a 5 las medidas.
    pub orden: usize,
    /// Cómo se ven los programas: 0 agrupados, 1 en árbol, 2 en lista y 3 en mapa.
    pub vista: usize,
    /// Ya se ha visto la bienvenida.
    pub bienvenida: bool,
    /// Guardar en disco un resumen de cada minuto durante 30 días.
    pub historial: bool,
    /// Que las gráficas se deslicen en vez de ir a saltos.
    pub suave: bool,
    /// Qué medida enseña el icono junto al reloj.
    pub cifra: usize,
    /// La ventanita con las cinco medidas. La lleva el proceso del icono.
    pub monitor: bool,
    /// Buscar versiones nuevas una vez al día, y cuándo se buscaron (segundos desde 1970).
    pub versiones: bool,
    pub mirado: u64,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes { tema: Tema::Sistema, idioma: String::new(), ritmo: 1000, encima: false, orden: 1, vista: 0, bienvenida: false, historial: true, suave: true, cifra: 0, monitor: false, versiones: false, mirado: 0 }
    }
}

/// Junto al programa; si ahí no se puede escribir, en la carpeta de datos del usuario.
pub fn carpeta() -> PathBuf {
    if let Some(c) = crate::tienda::carpeta() {
        return c;
    }
    let junto = std::env::current_exe().unwrap_or_default().with_file_name("datos");
    if std::fs::create_dir_all(&junto).is_ok() && std::fs::write(junto.join("prueba"), "").is_ok() {
        let _ = std::fs::remove_file(junto.join("prueba"));
        return junto;
    }
    let c = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("AdminTareas");
    let _ = std::fs::create_dir_all(&c);
    c
}

impl Ajustes {
    pub fn leer() -> Ajustes {
        std::fs::read(carpeta().join("ajustes.json")).ok().map(|t| Self::de(&t)).unwrap_or_default()
    }

    fn de(t: &[u8]) -> Ajustes {
        let mut a: Ajustes = serde_json::from_slice(t).unwrap_or_default();
        a.orden = a.orden.min(5);
        a.cifra = a.cifra.min(4);
        a.vista = a.vista.min(3);
        if a.ritmo != 0 {
            a.ritmo = a.ritmo.clamp(500, 10_000);
        }
        a
    }

    pub fn guardar(&self) -> Result<(), String> {
        let (r, n) = (carpeta().join("ajustes.json"), carpeta().join("ajustes.json.nuevo"));
        std::fs::write(&n, serde_json::to_string_pretty(self).unwrap()).and_then(|_| std::fs::rename(&n, &r)).map_err(|e| trf("No se pudieron guardar los ajustes: {}", &[&e]))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn valores() {
        let a = Ajustes::default();
        assert_eq!(Ajustes::de(&serde_json::to_vec(&a).unwrap()), a);
        assert_eq!(Ajustes::de(b"{}"), a);
        assert_eq!(Ajustes::de(b"roto"), a);
        assert_eq!(Ajustes::de(br#"{"ritmo":1,"orden":99}"#), Ajustes { ritmo: 500, orden: 5, ..a });
    }
}
