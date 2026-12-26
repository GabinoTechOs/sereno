//! Ajustes de Windows que se notan. Todo es del usuario: no pide administrador ni toca Defender, las actualizaciones o los servicios.
//! Antes de cambiar nada se apunta cómo estaba, y apagar la mejora lo deja exactamente igual.

use crate::idiomas::{tr, trf};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, LocalFree};
use windows_sys::Win32::System::Power::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Accessibility::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::GUID;

use crate::acciones::Fallo;
use crate::sistema::nt::ancha;

/// Un valor concreto de Windows. Se guarda como texto; `None` es que no existía.
#[derive(Clone, Copy)]
enum Valor {
    /// Ruta en el registro del usuario, nombre, lo que se quiere y lo que trae Windows.
    Registro(&'static str, &'static str, u32, Option<u32>),
    Raton,
    TeclasFijas,
    Animaciones,
    Energia,
}
use Valor::*;

pub struct Mejora {
    pub id: &'static str,
    pub grupo: &'static str,
    pub nombre: &'static str,
    pub que: &'static str,
    valores: &'static [Valor],
}

const CDM: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";
const AVANZADO: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";

pub const MEJORAS: &[Mejora] = &[
    Mejora { id: "energia", grupo: "Rendimiento y juegos", nombre: "Plan de energía de alto rendimiento", que: "El procesador no baja de ritmo para ahorrar. Se nota poco en un PC de mesa; gasta más luz y calienta más.", valores: &[Energia] },
    Mejora { id: "grabacion", grupo: "Rendimiento y juegos", nombre: "No grabar los juegos con Xbox", que: "Quita trabajo a la gráfica mientras juegas. No podrás grabar partidas con Windows + G.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", "AppCaptureEnabled", 0, Some(1)), Registro("System\\GameConfigStore", "GameDVR_Enabled", 0, Some(1))] },
    Mejora { id: "raton", grupo: "Rendimiento y juegos", nombre: "Ratón sin aceleración", que: "El puntero recorre siempre lo mismo que tu mano. Ayuda a apuntar en juegos; al principio se siente distinto.", valores: &[Raton] },
    Mejora { id: "teclas", grupo: "Rendimiento y juegos", nombre: "Que pulsar Mayús 5 veces no interrumpa", que: "Quita el aviso de las teclas especiales que salta en mitad de una partida.", valores: &[TeclasFijas] },
    Mejora { id: "transparencia", grupo: "Más ligero", nombre: "Sin transparencias", que: "La gráfica trabaja un poco menos. Se nota sobre todo en equipos modestos.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "EnableTransparency", 0, Some(1))] },
    Mejora { id: "animaciones", grupo: "Más ligero", nombre: "Sin animaciones", que: "Menús y ventanas aparecen al momento. El PC no va más rápido, pero lo parece.", valores: &[Animaciones] },
    Mejora { id: "sugerencias", grupo: "Menos anuncios", nombre: "Sin sugerencias ni programas recomendados", que: "Windows deja de proponerte aplicaciones en Inicio, en Configuración y en las notificaciones.", valores: &[
        Registro(CDM, "SilentInstalledAppsEnabled", 0, Some(1)),
        Registro(CDM, "SystemPaneSuggestionsEnabled", 0, Some(1)),
        Registro(CDM, "SoftLandingEnabled", 0, Some(1)),
        Registro(CDM, "SubscribedContent-338388Enabled", 0, Some(1)),
        Registro(CDM, "SubscribedContent-338389Enabled", 0, Some(1)),
        Registro(CDM, "SubscribedContent-338393Enabled", 0, Some(1)),
        Registro(CDM, "SubscribedContent-353694Enabled", 0, Some(1)),
        Registro(CDM, "SubscribedContent-353696Enabled", 0, Some(1)),
        Registro(AVANZADO, "Start_IrisRecommendations", 0, Some(1)),
    ] },
    Mejora { id: "publicidad", grupo: "Menos anuncios", nombre: "Sin identificador de publicidad", que: "Las aplicaciones no pueden usar tu número de publicidad para seguirte de una a otra.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled", 0, Some(1))] },
    Mejora { id: "finalizar", grupo: "Más cómodo", nombre: "«Finalizar tarea» en la barra de Windows", que: "Clic derecho en un programa de la barra para cerrarlo si se cuelga.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\TaskbarDeveloperSettings", "TaskbarEndTask", 1, None)] },
    Mejora { id: "extensiones", grupo: "Más cómodo", nombre: "Ver cómo acaba el nombre de los archivos", que: "Verás «foto.jpg.exe» en vez de «foto.jpg»: así se descubren muchos engaños.", valores: &[Registro(AVANZADO, "HideFileExt", 0, Some(1))] },
];

const EQUILIBRADO: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
const ALTO: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);

fn numero(g: &GUID) -> String {
    let x = g.data4.iter().fold(0u64, |a, b| a << 8 | *b as u64);
    format!("{:x}", (g.data1 as u128) << 96 | (g.data2 as u128) << 80 | (g.data3 as u128) << 64 | x as u128)
}

fn mal(e: u32) -> Fallo {
    if e == 5 { Fallo::Otro(tr("Quien administra este equipo no deja cambiarlo.").into()) } else { Fallo::Otro(trf("Windows no ha dejado cambiarlo (error {}).", &[&e])) }
}

fn teclas() -> Result<STICKYKEYS, Fallo> {
    let mut s = STICKYKEYS { cbSize: 8, dwFlags: 0 };
    if unsafe { SystemParametersInfoW(SPI_GETSTICKYKEYS, 8, (&raw mut s).cast(), 0) } == 0 { Err(Fallo::ultimo()) } else { Ok(s) }
}

impl Valor {
    fn leer(self) -> Result<Option<String>, Fallo> {
        let bien = |x: i32| if x == 0 { Err(Fallo::ultimo()) } else { Ok(()) };
        unsafe {
            Ok(Some(match self {
                Registro(ruta, nombre, ..) => {
                    let (mut x, mut n) = (0u32, 4);
                    match RegGetValueW(HKEY_CURRENT_USER, ancha(ruta).as_ptr(), ancha(nombre).as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut x).cast(), &mut n) {
                        0 => x.to_string(),
                        ERROR_FILE_NOT_FOUND => return Ok(None),
                        e => return Err(mal(e)),
                    }
                }
                Raton => {
                    let mut m = [0i32; 3];
                    bien(SystemParametersInfoW(SPI_GETMOUSE, 0, m.as_mut_ptr().cast(), 0))?;
                    format!("{},{},{}", m[0], m[1], m[2])
                }
                TeclasFijas => teclas()?.dwFlags.to_string(),
                Animaciones => {
                    let mut x = 0i32;
                    bien(SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut x).cast(), 0))?;
                    x.to_string()
                }
                Energia => {
                    let mut nada = 0u32;
                    let e = PowerReadFriendlyName(std::ptr::null_mut(), &ALTO, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), &mut nada);
                    if e != 0 {
                        return Err(Fallo::Otro(tr("Este equipo no trae ese plan de energía.").into()));
                    }
                    let mut p = std::ptr::null_mut();
                    match PowerGetActiveScheme(std::ptr::null_mut(), &mut p) {
                        0 => {}
                        e => return Err(mal(e)),
                    }
                    let t = numero(&*p);
                    LocalFree(p.cast());
                    t
                }
            }))
        }
    }

    fn puesta(self, ahora: &Option<String>) -> bool {
        match self {
            // Sin valor manda lo que trae Windows.
            Registro(_, _, quiero, fabrica) => ahora.as_ref().and_then(|x| x.parse().ok()).or(fabrica) == Some(quiero),
            Raton => ahora.as_ref().is_some_and(|x| x.ends_with(",0")),
            TeclasFijas => ahora.as_ref().and_then(|x| x.parse::<u32>().ok()).is_some_and(|x| x & SKF_HOTKEYACTIVE == 0),
            Animaciones => ahora.as_deref() == Some("0"),
            Energia => *ahora == Some(numero(&ALTO)),
        }
    }

    fn quiero(self, ahora: &Option<String>) -> Option<String> {
        Some(match self {
            Registro(_, _, q, _) => q.to_string(),
            Raton => "0,0,0".into(),
            TeclasFijas => (ahora.as_ref()?.parse::<u32>().ok()? & !SKF_HOTKEYACTIVE).to_string(),
            Animaciones => "0".into(),
            Energia => numero(&ALTO),
        })
    }

    /// Lo que trae Windows, para apagar algo que ya estaba puesto antes de abrir este programa.
    fn fabrica(self) -> Option<String> {
        match self {
            Registro(.., f) => f.map(|x| x.to_string()),
            Raton => Some("6,10,1".into()),
            TeclasFijas => Some("510".into()),
            Animaciones => Some("1".into()),
            Energia => Some(numero(&EQUILIBRADO)),
        }
    }

    fn poner(self, x: &Option<String>) -> Result<(), Fallo> {
        const AVISAR: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
        let raro = || Fallo::Otro(tr("Lo guardado no se entiende, así que no se ha tocado.").into());
        let bien = |x: i32| if x == 0 { Err(Fallo::ultimo()) } else { Ok(()) };
        unsafe {
            if let Registro(ruta, nombre, ..) = self {
                let (r, n) = (ancha(ruta), ancha(nombre));
                let e = match x {
                    Some(x) => {
                        let x: u32 = x.parse().map_err(|_| raro())?;
                        RegSetKeyValueW(HKEY_CURRENT_USER, r.as_ptr(), n.as_ptr(), REG_DWORD, (&raw const x).cast(), 4)
                    }
                    None => match RegDeleteKeyValueW(HKEY_CURRENT_USER, r.as_ptr(), n.as_ptr()) {
                        ERROR_FILE_NOT_FOUND => 0,
                        e => e,
                    },
                };
                return if e == 0 { Ok(()) } else { Err(mal(e)) };
            }
            let x = x.as_ref().ok_or_else(raro)?;
            match self {
                Raton => {
                    let mut m: Vec<i32> = x.split(',').filter_map(|x| x.parse().ok()).collect();
                    if m.len() != 3 {
                        return Err(raro());
                    }
                    bien(SystemParametersInfoW(SPI_SETMOUSE, 0, m.as_mut_ptr().cast(), AVISAR))
                }
                TeclasFijas => {
                    let mut s = STICKYKEYS { cbSize: 8, dwFlags: x.parse().map_err(|_| raro())? };
                    bien(SystemParametersInfoW(SPI_SETSTICKYKEYS, 8, (&raw mut s).cast(), AVISAR))
                }
                // El valor va en el propio puntero.
                Animaciones => bien(SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, x.parse::<usize>().map_err(|_| raro())? as *mut _, AVISAR)),
                _ => {
                    let g = GUID::from_u128(u128::from_str_radix(x, 16).map_err(|_| raro())?);
                    match PowerSetActiveScheme(std::ptr::null_mut(), &g) {
                        0 => Ok(()),
                        e => Err(mal(e)),
                    }
                }
            }
        }
    }
}

type Apuntes = BTreeMap<String, Vec<Option<String>>>;
static TURNO: Mutex<()> = Mutex::new(());

fn apuntes(r: &Path) -> Result<Apuntes, Fallo> {
    match std::fs::read(r) {
        Ok(t) => serde_json::from_slice(&t).map_err(|_| Fallo::Otro(trf("No se entiende {}. No se ha cambiado nada.", &[&r.display()]))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Apuntes::new()),
        Err(e) => Err(Fallo::Otro(trf("No se pudo leer {}: {}", &[&r.display(), &e]))),
    }
}

fn guardar(r: &Path, a: &Apuntes) -> Result<(), Fallo> {
    let n = r.with_extension("nuevo");
    std::fs::write(&n, serde_json::to_string_pretty(a).unwrap()).and_then(|_| std::fs::rename(&n, r)).map_err(|e| Fallo::Otro(trf("No se pudo apuntar cómo estaba, así que no se ha tocado: {}", &[&e])))
}

impl Mejora {
    /// `None` si este equipo no la admite.
    pub fn puesta(&self) -> Option<bool> {
        self.valores.iter().map(|v| v.leer().ok().map(|x| v.puesta(&x))).try_fold(true, |a, b| Some(a & b?))
    }

    fn cambiar(&self, si: bool, r: &Path) -> Result<(), Fallo> {
        let _turno = TURNO.lock().unwrap_or_else(|e| e.into_inner());
        let mut a = apuntes(r)?;
        let ahora = self.valores.iter().map(|v| v.leer()).collect::<Result<Vec<_>, _>>()?;
        let nuevos: Vec<_> = if si {
            a.entry(self.id.into()).or_insert_with(|| ahora.clone());
            guardar(r, &a)?;
            self.valores.iter().zip(&ahora).map(|(v, x)| v.quiero(x)).collect()
        } else {
            a.remove(self.id).filter(|x| x.len() == ahora.len()).unwrap_or_else(|| self.valores.iter().map(|v| v.fabrica()).collect())
        };
        for (i, v) in self.valores.iter().enumerate() {
            if let Err(e) = v.poner(&nuevos[i]) {
                // A medias no se queda.
                self.valores.iter().zip(&ahora).take(i).for_each(|(v, x)| _ = v.poner(x));
                return Err(e);
            }
        }
        if !si {
            guardar(r, &a)?;
        }
        Ok(())
    }
}

fn libreta() -> std::path::PathBuf {
    crate::ajustes::carpeta().join("mejoras.json")
}

/// Avisa al escritorio para que se vea sin reiniciar.
fn refrescar() {
    let t = ancha("ImmersiveColorSet");
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, t.as_ptr() as isize, SMTO_ABORTIFHUNG, 200, std::ptr::null_mut());
        windows_sys::Win32::UI::Shell::SHChangeNotify(windows_sys::Win32::UI::Shell::SHCNE_ASSOCCHANGED as i32, 0, std::ptr::null(), std::ptr::null());
    }
}

pub fn cambiar(id: &str, si: bool) -> Result<(), Fallo> {
    let m = MEJORAS.iter().find(|m| m.id == id).ok_or(Fallo::YaNoEsta)?;
    m.cambiar(si, &libreta())?;
    refrescar();
    Ok(())
}

/// Cuántas ha cambiado este programa.
pub fn cambiadas() -> usize {
    apuntes(&libreta()).map_or(0, |a| a.len())
}

/// Deja como estaba todo lo que ha cambiado este programa, y nada más.
pub fn deshacer() -> Result<(), Fallo> {
    let mut mal = None;
    for id in apuntes(&libreta())?.keys() {
        if let Some(m) = MEJORAS.iter().find(|m| m.id == id)
            && let Err(e) = m.cambiar(false, &libreta())
        {
            mal = mal.or(Some(e));
        }
    }
    refrescar();
    mal.map_or(Ok(()), Err)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const R: &str = "Software\\AdminTareasPrueba";
    const A: Valor = Registro(R, "habia", 0, Some(1));
    const B: Valor = Registro(R, "no_habia", 1, None);

    #[test]
    fn vuelve_a_como_estaba() {
        let f = std::env::temp_dir().join(format!("mejoras-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&f);
        A.poner(&Some("7".into())).unwrap();
        B.poner(&None).unwrap();
        let m = Mejora { id: "x", grupo: "", nombre: "", que: "", valores: &[A, B] };
        assert_eq!(m.puesta(), Some(false));
        m.cambiar(true, &f).unwrap();
        // Encenderla dos veces no pierde lo que había al principio.
        m.cambiar(true, &f).unwrap();
        assert_eq!(m.puesta(), Some(true));
        assert_eq!(apuntes(&f).unwrap()["x"], [Some("7".into()), None]);
        m.cambiar(false, &f).unwrap();
        assert_eq!((A.leer().unwrap(), B.leer().unwrap()), (Some("7".into()), None));
        assert!(apuntes(&f).unwrap().is_empty());
        // Si ya estaba puesta de antes, apagarla deja lo que trae Windows.
        A.poner(&Some("0".into())).unwrap();
        B.poner(&Some("1".into())).unwrap();
        m.cambiar(false, &f).unwrap();
        assert_eq!((A.leer().unwrap(), B.leer().unwrap()), (Some("1".into()), None));
        // Con la libreta rota no se toca nada.
        std::fs::write(&f, "roto").unwrap();
        assert!(m.cambiar(true, &f).is_err());
        assert_eq!(m.puesta(), Some(false));
        std::fs::remove_file(&f).unwrap();
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, ancha(R).as_ptr()) };
    }

    /// Solo lee: las de verdad no se cambian en las pruebas.
    #[test]
    fn se_leen_las_de_verdad() {
        for m in MEJORAS {
            println!("{}: {:?} {:?}", m.id, m.puesta(), m.valores.iter().map(|v| v.leer().ok().flatten()).collect::<Vec<_>>());
            assert!(m.puesta().is_some() || m.id == "energia", "{}", m.id);
            for v in m.valores {
                assert!(v.puesta(&v.quiero(&v.leer().unwrap_or(Some("510".into())))), "{}", m.id);
                assert!(!v.puesta(&v.fabrica()), "{}", m.id);
            }
        }
        assert_eq!(numero(&ALTO).parse::<String>().unwrap().len(), 32);
        assert_eq!(numero(&GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e)), "381b4222f69441f09685ff5bb260df2e");
    }
}
