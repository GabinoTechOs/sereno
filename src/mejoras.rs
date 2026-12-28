//! Ajustes de Windows que se notan. No tocan Defender ni las actualizaciones, y de los servicios solo los de una lista corta.
//! Casi todos son del usuario; los pocos que piden administrador los escribe la copia con permiso y solo esos.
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
    /// Milisegundos que tarda en salir un menú.
    Menus,
    /// Espera y rapidez con que se repite una tecla pulsada.
    Teclado,
    /// Juegos en ventana. Es un trozo de un texto con más cosas: solo se lee y se escribe ese trozo.
    JuegosEnVentana(&'static str),
    /// El menú del botón derecho de siempre: una clave vacía tapa el nuevo.
    MenuDeAntes(&'static str),
    /// Norma que solo escribe un administrador; por defecto no existe. Si es de todo el equipo, ruta, nombre y lo que se quiere.
    Norma(bool, &'static str, &'static str, u32),
    Hibernar,
    /// Un servicio que se deja sin arrancar, y cómo arranca de serie.
    Servicio(&'static str, u32),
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
const DIRECTX: &str = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
const GLOBAL: &str = "DirectXUserGlobalSettings";
const VENTANA: &str = "SwapEffectUpgradeEnable";
const MENU: &str = "Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";
const AVANZADO: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";

/// Este grupo se ve aparte y al revés: encendido es que el servicio puede trabajar.
pub const SERVICIOS: &str = "Servicios que casi nadie usa";

pub const MEJORAS: &[Mejora] = &[
    Mejora { id: "energia", grupo: "Rendimiento y juegos", nombre: "Plan de energía de alto rendimiento", que: "El procesador no baja de ritmo para ahorrar. Se nota poco en un PC de mesa; gasta más luz y calienta más.", valores: &[Energia] },
    Mejora { id: "grabacion", grupo: "Rendimiento y juegos", nombre: "No grabar los juegos con Xbox", que: "Quita trabajo a la gráfica mientras juegas. No podrás grabar partidas con Windows + G.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", "AppCaptureEnabled", 0, Some(1)), Registro("System\\GameConfigStore", "GameDVR_Enabled", 0, Some(1))] },
    Mejora { id: "raton", grupo: "Rendimiento y juegos", nombre: "Ratón sin aceleración", que: "El puntero recorre siempre lo mismo que tu mano. Ayuda a apuntar en juegos; al principio se siente distinto.", valores: &[Raton] },
    Mejora { id: "teclas", grupo: "Rendimiento y juegos", nombre: "Que pulsar Mayús 5 veces no interrumpa", que: "Quita el aviso de las teclas especiales que salta en mitad de una partida.", valores: &[TeclasFijas] },
    Mejora { id: "ventana", grupo: "Rendimiento y juegos", nombre: "Juegos en ventana más fluidos", que: "Menos retraso en los juegos que no van a pantalla completa. Se nota al abrir el juego otra vez.", valores: &[JuegosEnVentana(DIRECTX)] },
    Mejora { id: "transparencia", grupo: "Más ligero", nombre: "Sin transparencias", que: "La gráfica trabaja un poco menos. Se nota sobre todo en equipos modestos.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "EnableTransparency", 0, Some(1))] },
    Mejora { id: "animaciones", grupo: "Más ligero", nombre: "Sin animaciones", que: "Menús y ventanas aparecen al momento. El PC no va más rápido, pero lo parece.", valores: &[Animaciones] },
    Mejora { id: "menus", grupo: "Más ligero", nombre: "Menús sin espera", que: "Windows espera un poco antes de abrir cada submenú. Así salen casi al momento.", valores: &[Menus] },
    Mejora { id: "repetir", grupo: "Más ligero", nombre: "Teclas que responden antes", que: "Al dejar pulsada una tecla, por ejemplo Borrar, empieza a repetirse antes.", valores: &[Teclado] },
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
    Mejora { id: "terminar", grupo: "Menos anuncios", nombre: "Sin «Termina de configurar tu PC»", que: "Quita la pantalla que aparece a veces al encender para ofrecerte servicios de Microsoft.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement", "ScoobeSystemSettingEnabled", 0, Some(1))] },
    Mejora { id: "explorador", grupo: "Menos anuncios", nombre: "Sin anuncios en el Explorador", que: "Las carpetas dejan de recomendarte OneDrive y otros servicios.", valores: &[Registro(AVANZADO, "ShowSyncProviderNotifications", 0, Some(1))] },
    Mejora { id: "bloqueo", grupo: "Menos anuncios", nombre: "Sin consejos en la pantalla de bloqueo", que: "Quita los textos y sugerencias que Windows pone encima de la foto.", valores: &[Registro(CDM, "RotatingLockScreenOverlayEnabled", 0, Some(1)), Registro(CDM, "SubscribedContent-338387Enabled", 0, Some(1))] },
    Mejora { id: "buscador", grupo: "Menos anuncios", nombre: "Buscador sin dibujos ni noticias", que: "Quita los dibujos del día y los temas de moda del cuadro de búsqueda.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\SearchSettings", "IsDynamicSearchBoxEnabled", 0, Some(1))] },
    Mejora { id: "publicidad", grupo: "Menos anuncios", nombre: "Sin identificador de publicidad", que: "Las aplicaciones no pueden usar tu número de publicidad para seguirte de una a otra.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled", 0, Some(1))] },
    Mejora { id: "oscuro", grupo: "Aspecto", nombre: "Windows en oscuro", que: "Barra, menús y aplicaciones en tonos oscuros. Descansa la vista de noche.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme", 0, Some(1)), Registro("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "SystemUsesLightTheme", 0, Some(1))] },
    Mejora { id: "izquierda", grupo: "Aspecto", nombre: "Inicio a la izquierda", que: "El botón Inicio y los iconos vuelven a la esquina, como en Windows 10.", valores: &[Registro(AVANZADO, "TaskbarAl", 0, Some(1))] },
    Mejora { id: "limpia", grupo: "Aspecto", nombre: "Barra de tareas limpia", que: "Esconde el cuadro de búsqueda y el botón de vista de tareas. Para buscar, abre Inicio y escribe.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\Search", "SearchboxTaskbarMode", 0, Some(2)), Registro(AVANZADO, "ShowTaskViewButton", 0, Some(1))] },
    Mejora { id: "segundos", grupo: "Aspecto", nombre: "Reloj con segundos", que: "El reloj de la barra también cuenta los segundos.", valores: &[Registro(AVANZADO, "ShowSecondsInSystemClock", 1, None)] },
    Mejora { id: "finalizar", grupo: "Más cómodo", nombre: "«Finalizar tarea» en la barra de Windows", que: "Clic derecho en un programa de la barra para cerrarlo si se cuelga.", valores: &[Registro("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\TaskbarDeveloperSettings", "TaskbarEndTask", 1, None)] },
    Mejora { id: "extensiones", grupo: "Más cómodo", nombre: "Ver cómo acaba el nombre de los archivos", que: "Verás «foto.jpg.exe» en vez de «foto.jpg»: así se descubren muchos engaños.", valores: &[Registro(AVANZADO, "HideFileExt", 0, Some(1))] },
    Mejora { id: "menu", grupo: "Más cómodo", nombre: "Menú del botón derecho completo", que: "Todas las opciones a la primera, sin «Mostrar más opciones». Se nota al reiniciar el PC.", valores: &[MenuDeAntes(MENU)] },
    Mejora { id: "equipo", grupo: "Más cómodo", nombre: "El Explorador empieza en «Este equipo»", que: "Verás tus discos nada más abrirlo, en vez de la página de inicio.", valores: &[Registro(AVANZADO, "LaunchTo", 1, None)] },
    Mejora { id: "ocultos", grupo: "Más cómodo", nombre: "Ver los archivos ocultos", que: "Salen un poco más claros. Útil para encontrar carpetas de juegos y programas.", valores: &[Registro(AVANZADO, "Hidden", 1, Some(2))] },
    Mejora { id: "recientes", grupo: "Más cómodo", nombre: "No recordar los archivos que abres", que: "Inicio y las carpetas dejan de enseñar tus archivos recientes.", valores: &[Registro(AVANZADO, "Start_TrackDocs", 0, Some(1))] },
    Mejora { id: "internet", grupo: "Piden permiso de administrador", nombre: "Inicio sin resultados de internet", que: "Al buscar en Inicio salen solo tus programas y archivos, sin Bing. Se nota al reiniciar el PC.", valores: &[Norma(false, "Software\\Policies\\Microsoft\\Windows\\Explorer", "DisableSearchBoxSuggestions", 1)] },
    Mejora { id: "widgets", grupo: "Piden permiso de administrador", nombre: "Sin widgets", que: "Quita el panel del tiempo y las noticias, y deja de gastar memoria. Se nota al reiniciar el PC.", valores: &[Norma(true, "SOFTWARE\\Policies\\Microsoft\\Dsh", "AllowNewsAndInterests", 0)] },
    Mejora { id: "hibernar", grupo: "Piden permiso de administrador", nombre: "Sin hibernación", que: "Libera varios gigas del disco. No podrás hibernar y el PC puede tardar algo más en encender. En un portátil, mejor déjala.", valores: &[Hibernar] },
    Mejora { id: "s-diag", grupo: SERVICIOS, nombre: "Datos de uso para Microsoft", que: "Manda a Microsoft cómo usas Windows. Es el que más trabaja de todos. Si estás en el programa Insider, déjalo encendido.", valores: &[Servicio("DiagTrack", 2)] },
    Mejora { id: "s-mapas", grupo: SERVICIOS, nombre: "Mapas sin conexión", que: "Actualiza los mapas descargados. Sin ellos no hace nada.", valores: &[Servicio("MapsBroker", 2)] },
    Mejora { id: "s-vinculos", grupo: SERVICIOS, nombre: "Seguir archivos movidos", que: "Arregla accesos directos cuando mueves un archivo entre discos o equipos de una red.", valores: &[Servicio("TrkWks", 2)] },
    Mejora { id: "s-errores", grupo: SERVICIOS, nombre: "Informes de errores", que: "Avisa a Microsoft cuando un programa falla.", valores: &[Servicio("WerSvc", 3)] },
    Mejora { id: "s-fax", grupo: SERVICIOS, nombre: "Fax", que: "Para enviar y recibir faxes.", valores: &[Servicio("Fax", 3)] },
    Mejora { id: "s-tienda", grupo: SERVICIOS, nombre: "Modo de tienda", que: "Para los PC de exposición de las tiendas.", valores: &[Servicio("RetailDemo", 3)] },
    Mejora { id: "s-media", grupo: SERVICIOS, nombre: "Compartir música y vídeo", que: "Comparte la biblioteca del antiguo Reproductor de Windows Media con otros aparatos de casa.", valores: &[Servicio("WMPNetworkSvc", 3)] },
    Mejora { id: "s-nfc", grupo: SERVICIOS, nombre: "Pagos acercando el PC", que: "Para pagar con el chip NFC, que casi ningún PC tiene.", valores: &[Servicio("SEMgrSvc", 3)] },
    Mejora { id: "s-iscsi", grupo: SERVICIOS, nombre: "Discos de empresa por red", que: "Conecta discos iSCSI, que solo se ven en empresas.", valores: &[Servicio("MSiSCSI", 3)] },
    Mejora { id: "s-carpetas", grupo: SERVICIOS, nombre: "Carpetas de trabajo", que: "Sincroniza archivos con el servidor de una empresa.", valores: &[Servicio("workfolderssvc", 3)] },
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

const ENERGIA: &str = "SYSTEM\\CurrentControlSet\\Control\\Power";

fn entero(raiz: HKEY, ruta: &str, nombre: &str) -> Result<Option<String>, Fallo> {
    let (mut x, mut n) = (0u32, 4);
    match unsafe { RegGetValueW(raiz, ancha(ruta).as_ptr(), ancha(nombre).as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut x).cast(), &mut n) } {
        0 => Ok(Some(x.to_string())),
        ERROR_FILE_NOT_FOUND => Ok(None),
        e => Err(mal(e)),
    }
}

fn poner_entero(raiz: HKEY, ruta: &str, nombre: &str, x: Option<u32>) -> u32 {
    let (r, n) = (ancha(ruta), ancha(nombre));
    match x {
        Some(x) => unsafe { RegSetKeyValueW(raiz, r.as_ptr(), n.as_ptr(), REG_DWORD, (&raw const x).cast(), 4) },
        None => match unsafe { RegDeleteKeyValueW(raiz, r.as_ptr(), n.as_ptr()) } {
            ERROR_FILE_NOT_FOUND => 0,
            e => e,
        },
    }
}

/// El identificador del usuario: la copia con permiso puede ser de otra cuenta y su registro no es el mismo.
fn quien_soy() -> Result<String, Fallo> {
    use windows_sys::Win32::Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut t = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 {
            return Err(Fallo::ultimo());
        }
        let (mut b, mut n) = ([0u64; 32], 0);
        let si = GetTokenInformation(t, TokenUser, b.as_mut_ptr().cast(), size_of_val(&b) as u32, &mut n);
        windows_sys::Win32::Foundation::CloseHandle(t);
        let mut p = std::ptr::null_mut();
        if si == 0 || ConvertSidToStringSidW((*b.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut p) == 0 {
            return Err(Fallo::ultimo());
        }
        let l = (0..).take_while(|i| *p.add(*i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, l));
        LocalFree(p.cast());
        Ok(s)
    }
}

fn teclas() -> Result<STICKYKEYS, Fallo> {
    let mut s = STICKYKEYS { cbSize: 8, dwFlags: 0 };
    if unsafe { SystemParametersInfoW(SPI_GETSTICKYKEYS, 8, (&raw mut s).cast(), 0) } == 0 { Err(Fallo::ultimo()) } else { Ok(s) }
}

/// Un texto del registro del usuario; `None` si no existe.
fn texto(ruta: &str, nombre: &str) -> Result<Option<String>, Fallo> {
    let (r, n) = (ancha(ruta), ancha(nombre));
    let mut b = vec![0u16; 2048];
    let mut l = b.len() as u32 * 2;
    match unsafe { RegGetValueW(HKEY_CURRENT_USER, r.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut l) } {
        0 => Ok(Some(String::from_utf16_lossy(&b[..l as usize / 2]).trim_end_matches('\0').into())),
        ERROR_FILE_NOT_FOUND => Ok(None),
        e => Err(mal(e)),
    }
}

fn poner_texto(ruta: &str, nombre: &str, x: &str) -> Result<(), Fallo> {
    let v = ancha(x);
    match unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ancha(ruta).as_ptr(), ancha(nombre).as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2) } {
        0 => Ok(()),
        e => Err(mal(e)),
    }
}

/// De «A=1;B=0;», lo que vale A.
fn trozo(t: &str, nombre: &str) -> Option<String> {
    t.split(';').find_map(|x| x.split_once('=').filter(|x| x.0 == nombre)).map(|x| x.1.into())
}

/// Cambia o quita solo ese trozo y deja los demás como están.
fn con_trozo(t: &str, nombre: &str, x: Option<&str>) -> String {
    let mut v: Vec<String> = t.split(';').filter(|p| !p.is_empty() && p.split_once('=').is_none_or(|p| p.0 != nombre)).map(String::from).collect();
    v.extend(x.map(|x| format!("{nombre}={x}")));
    v.into_iter().map(|p| p + ";").collect()
}

impl Valor {
    fn leer(self) -> Result<Option<String>, Fallo> {
        let bien = |x: i32| if x == 0 { Err(Fallo::ultimo()) } else { Ok(()) };
        unsafe {
            Ok(Some(match self {
                Registro(ruta, nombre, ..) => return entero(HKEY_CURRENT_USER, ruta, nombre),
                Norma(todos, ruta, nombre, _) => return entero(if todos { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }, ruta, nombre),
                // Sin él no hay nada que apagar.
                Servicio(id, _) => return entero(HKEY_LOCAL_MACHINE, &format!("SYSTEM\\CurrentControlSet\\Services\\{id}"), "Start")?.map(Some).ok_or(Fallo::YaNoEsta),
                Hibernar => match entero(HKEY_LOCAL_MACHINE, ENERGIA, "HibernateEnabled")? {
                    None => return entero(HKEY_LOCAL_MACHINE, ENERGIA, "HibernateEnabledDefault"),
                    x => return Ok(x),
                },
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
                Menus => {
                    let mut x = 0u32;
                    bien(SystemParametersInfoW(SPI_GETMENUSHOWDELAY, 0, (&raw mut x).cast(), 0))?;
                    x.to_string()
                }
                Teclado => {
                    let (mut espera, mut rapidez) = (0u32, 0u32);
                    bien(SystemParametersInfoW(SPI_GETKEYBOARDDELAY, 0, (&raw mut espera).cast(), 0))?;
                    bien(SystemParametersInfoW(SPI_GETKEYBOARDSPEED, 0, (&raw mut rapidez).cast(), 0))?;
                    format!("{espera},{rapidez}")
                }
                JuegosEnVentana(r) => return Ok(texto(r, GLOBAL)?.and_then(|t| trozo(&t, VENTANA))),
                MenuDeAntes(r) => return texto(&format!("{r}\\InprocServer32"), ""),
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
            Menus => ahora.as_ref().and_then(|x| x.parse::<u32>().ok()).is_some_and(|x| x <= 50),
            Teclado => ahora.as_deref() == Some("0,31"),
            JuegosEnVentana(_) => ahora.as_deref() == Some("1"),
            MenuDeAntes(_) => ahora.as_deref() == Some(""),
            Norma(.., quiero) => ahora.as_ref().and_then(|x| x.parse().ok()) == Some(quiero),
            Hibernar => ahora.as_deref() == Some("0"),
            Servicio(..) => ahora.as_deref() == Some("4"),
        }
    }

    fn quiero(self, ahora: &Option<String>) -> Option<String> {
        Some(match self {
            Registro(_, _, q, _) => q.to_string(),
            Raton => "0,0,0".into(),
            TeclasFijas => (ahora.as_ref()?.parse::<u32>().ok()? & !SKF_HOTKEYACTIVE).to_string(),
            Animaciones => "0".into(),
            Energia => numero(&ALTO),
            Menus => "50".into(),
            Teclado => "0,31".into(),
            JuegosEnVentana(_) => "1".into(),
            MenuDeAntes(_) => String::new(),
            Norma(.., q) => q.to_string(),
            Hibernar => "0".into(),
            Servicio(..) => "4".into(),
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
            Menus => Some("400".into()),
            Teclado => Some("1,31".into()),
            JuegosEnVentana(_) => Some("0".into()),
            MenuDeAntes(_) | Norma(..) => None,
            Hibernar => Some("1".into()),
            Servicio(_, f) => Some(f.to_string()),
        }
    }

    fn poner(self, x: &Option<String>) -> Result<(), Fallo> {
        const AVISAR: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
        let raro = || Fallo::Otro(tr("Lo guardado no se entiende, así que no se ha tocado.").into());
        let bien = |x: i32| if x == 0 { Err(Fallo::ultimo()) } else { Ok(()) };
        unsafe {
            if let Registro(ruta, nombre, ..) = self {
                let x = x.as_ref().map(|x| x.parse()).transpose().map_err(|_| raro())?;
                let e = poner_entero(HKEY_CURRENT_USER, ruta, nombre, x);
                return if e == 0 { Ok(()) } else { Err(mal(e)) };
            }
            match self {
                JuegosEnVentana(r) => {
                    let t = con_trozo(&texto(r, GLOBAL)?.unwrap_or_default(), VENTANA, x.as_deref());
                    return poner_texto(r, GLOBAL, &t);
                }
                MenuDeAntes(r) => {
                    let dentro = format!("{r}\\InprocServer32");
                    if let Some(x) = x {
                        return poner_texto(&dentro, "", x);
                    }
                    let e = RegDeleteKeyW(HKEY_CURRENT_USER, ancha(&dentro).as_ptr());
                    // La de fuera solo se va si no le queda nada más.
                    RegDeleteKeyW(HKEY_CURRENT_USER, ancha(r).as_ptr());
                    return if e == 0 || e == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(mal(e)) };
                }
                Norma(..) | Hibernar | Servicio(..) => return Err(Fallo::SinPermiso),
                _ => {}
            }
            let x = x.as_ref().ok_or_else(raro)?;
            match self {
                Menus => bien(SystemParametersInfoW(SPI_SETMENUSHOWDELAY, x.parse().map_err(|_| raro())?, std::ptr::null_mut(), AVISAR)),
                Teclado => {
                    let (espera, rapidez) = x.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).ok_or_else(raro)?;
                    bien(SystemParametersInfoW(SPI_SETKEYBOARDDELAY, espera, std::ptr::null_mut(), AVISAR))?;
                    bien(SystemParametersInfoW(SPI_SETKEYBOARDSPEED, rapidez, std::ptr::null_mut(), AVISAR))
                }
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

impl Valor {
    fn pide_permiso(self) -> bool {
        matches!(self, Norma(..) | Hibernar | Servicio(..))
    }

    /// Lo único que hace la copia con permiso.
    fn poner_con_permiso(self, sid: &str, x: Option<u32>) -> Result<(), Fallo> {
        match self {
            Norma(todos, ruta, nombre, _) => match if todos { poner_entero(HKEY_LOCAL_MACHINE, ruta, nombre, x) } else { poner_entero(HKEY_USERS, &format!("{sid}\\{ruta}"), nombre, x) } {
                0 => Ok(()),
                e => Err(Fallo::de(e)),
            },
            Hibernar => {
                use std::os::windows::process::CommandExt;
                let s = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("System32\\powercfg.exe");
                let e = std::process::Command::new(s).args(["/hibernate", if x == Some(0) { "off" } else { "on" }]).creation_flags(0x0800_0000).status();
                if e.is_ok_and(|e| e.success()) { Ok(()) } else { Err(Fallo::Otro(String::new())) }
            }
            Servicio(id, _) => crate::servicios::arranque(id, x.ok_or(Fallo::YaNoEsta)?),
            _ => Err(Fallo::YaNoEsta),
        }
    }
}

/// Órdenes para la copia con permiso: `id=valor`, y `id=-` para borrarlo. Solo acepta mejoras de la lista que pidan permiso.
pub fn atender(sid: &str, v: &[&str]) -> Result<(), Fallo> {
    if !sid.starts_with("S-1-") || !sid[4..].bytes().all(|c| c.is_ascii_digit() || c == b'-') || v.is_empty() {
        return Err(Fallo::YaNoEsta);
    }
    let v = v.iter().map(|o| {
        let (id, x) = o.split_once('=')?;
        let m = MEJORAS.iter().find(|m| m.id == id && m.pide_permiso())?;
        Some((m.valores[0], if x == "-" { None } else { Some(x.parse().ok()?) }))
    });
    // Primero se entienden todas; si una no, no se hace ninguna.
    v.collect::<Option<Vec<_>>>().ok_or(Fallo::YaNoEsta)?.into_iter().try_for_each(|(v, x)| v.poner_con_permiso(sid, x))
}

/// Enciende o apaga las que piden permiso. Windows pregunta una sola vez para todas.
fn con_permiso(que: &[(&Mejora, bool)], r: &Path, pedir: impl FnOnce(&[&str]) -> Result<(), Fallo>) -> Result<(), Fallo> {
    let _turno = TURNO.lock().unwrap_or_else(|e| e.into_inner());
    let antes = apuntes(r)?;
    let mut luego = antes.clone();
    let mut args = vec!["mejoras".to_string(), quien_soy()?];
    for (m, si) in que {
        let ahora = m.valores[0].leer()?;
        let nuevo = if *si {
            luego.entry(m.id.into()).or_insert_with(|| vec![ahora.clone()]);
            m.valores[0].quiero(&ahora)
        } else {
            luego.remove(m.id).and_then(|x| x.into_iter().next()).unwrap_or_else(|| m.valores[0].fabrica())
        };
        args.push(format!("{}={}", m.id, nuevo.as_deref().unwrap_or("-")));
    }
    // Al encender se apunta antes; al apagar, el apunte se borra solo si ha salido bien.
    if que.iter().any(|(_, si)| *si) {
        guardar(r, &luego)?;
    }
    match pedir(&args.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
        Ok(()) => guardar(r, &luego),
        Err(e) => {
            // Puede haberse quedado a medias: lo que no haya cambiado conserva su apunte de antes.
            for (m, si) in que {
                if m.puesta() != Some(*si) {
                    match antes.get(m.id) {
                        Some(x) => _ = luego.insert(m.id.into(), x.clone()),
                        None => _ = luego.remove(m.id),
                    }
                }
            }
            guardar(r, &luego)?;
            Err(e)
        }
    }
}

pub fn cambiar_con_permiso(id: &str, si: bool) -> Result<(), Fallo> {
    let m = MEJORAS.iter().find(|m| m.id == id && m.pide_permiso()).ok_or(Fallo::YaNoEsta)?;
    con_permiso(&[(m, si)], &libreta(), crate::acciones::con_permiso)?;
    refrescar();
    Ok(())
}

pub fn encender_con_permiso(grupo: &str) -> Result<(), Fallo> {
    let v: Vec<_> = MEJORAS.iter().filter(|m| m.grupo == grupo && m.pide_permiso() && m.puesta() == Some(false)).map(|m| (m, true)).collect();
    if !v.is_empty() {
        con_permiso(&v, &libreta(), crate::acciones::con_permiso)?;
        refrescar();
    }
    Ok(())
}

/// Las que `deshacer` no puede devolver sola.
pub fn deshacer_con_permiso() -> Result<(), Fallo> {
    let a = apuntes(&libreta())?;
    let v: Vec<_> = MEJORAS.iter().filter(|m| m.pide_permiso() && a.contains_key(m.id)).map(|m| (m, false)).collect();
    if !v.is_empty() {
        con_permiso(&v, &libreta(), crate::acciones::con_permiso)?;
        refrescar();
    }
    Ok(())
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

/// En Windows 10 no hacen nada: se tocaría el registro para nada.
const SOLO_11: [&str; 5] = ["ventana", "izquierda", "finalizar", "menu", "widgets"];

fn es_11() -> bool {
    static ES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ES.get_or_init(|| crate::sistema::equipo::registro_texto(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuildNumber").and_then(|x| x.parse().ok()).is_none_or(|x: u32| x >= 22000))
}

impl Mejora {
    /// `None` si este equipo no la admite.
    pub fn puesta(&self) -> Option<bool> {
        if SOLO_11.contains(&self.id) && !es_11() {
            return None;
        }
        self.valores.iter().map(|v| v.leer().ok().map(|x| v.puesta(&x))).try_fold(true, |a, b| Some(a & b?))
    }

    pub fn pide_permiso(&self) -> bool {
        self.valores.iter().any(|v| v.pide_permiso())
    }

    fn cambiar(&self, si: bool, r: &Path) -> Result<(), Fallo> {
        if self.pide_permiso() {
            return Err(Fallo::SinPermiso);
        }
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

/// Enciende las que falten de un grupo. Devuelve cuántas ha encendido.
pub fn encender(grupo: &str) -> Result<usize, Fallo> {
    let faltan: Vec<_> = MEJORAS.iter().filter(|m| m.grupo == grupo && m.puesta() == Some(false)).collect();
    let r = faltan.iter().try_for_each(|m| m.cambiar(true, &libreta()));
    refrescar();
    r.map(|_| faltan.len())
}

/// Cuántas ha cambiado este programa.
pub fn cambiadas() -> usize {
    apuntes(&libreta()).map_or(0, |a| a.len())
}

/// Deja como estaba todo lo que ha cambiado este programa, y nada más. `SinPermiso` si queda alguna que lo pide.
pub fn deshacer() -> Result<(), Fallo> {
    let mut mal = None;
    for id in apuntes(&libreta())?.keys() {
        if let Some(m) = MEJORAS.iter().find(|m| m.id == id)
            && let Err(e) = m.cambiar(false, &libreta())
        {
            // Un fallo de verdad pesa más que el permiso que falta.
            mal = mal.filter(|m| *m != Fallo::SinPermiso).or(Some(e));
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
    fn solo_su_trozo() {
        let t = "VRROptimizeEnable=0;SwapEffectUpgradeEnable=0;";
        assert_eq!((trozo(t, VENTANA), trozo("", VENTANA)), (Some("0".into()), None));
        assert_eq!(con_trozo(t, VENTANA, Some("1")), "VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;");
        assert_eq!(con_trozo(t, VENTANA, None), "VRROptimizeEnable=0;");
        assert_eq!(con_trozo("", VENTANA, Some("1")), "SwapEffectUpgradeEnable=1;");
    }

    #[test]
    fn las_de_administrador() {
        for m in MEJORAS.iter().filter(|m| m.pide_permiso()) {
            assert_eq!(m.valores.len(), 1, "{}: el permiso lleva un valor por mejora", m.id);
        }
        for m in MEJORAS.iter().filter(|m| m.grupo == SERVICIOS) {
            let Servicio(id, f) = m.valores[0] else { panic!("{}", m.id) };
            assert!(!crate::servicios::intocable(id) && (2..4).contains(&f));
        }
        assert_eq!(crate::servicios::arranque("windefend", 4), Err(Fallo::YaNoEsta));
        assert_eq!(crate::servicios::arranque("Fax", 0), Err(Fallo::YaNoEsta));
        // Lo que no se entiende entero no se hace.
        let yo = quien_soy().unwrap();
        assert!(yo.starts_with("S-1-"));
        for v in [&["widgets=x"][..], &["s-fax=4", "s-nada=4"], &["oscuro=0"], &["widgets"], &[]] {
            assert_eq!(atender(&yo, v), Err(Fallo::YaNoEsta), "{v:?}");
        }
        assert_eq!(atender("S-1-5\\Software", &["internet=1"]), Err(Fallo::YaNoEsta));

        const N: Valor = Norma(false, "Software\\AdminTareasPruebaNorma", "x", 1);
        let m = Mejora { id: "n", grupo: "", nombre: "", que: "", valores: &[N] };
        let f = std::env::temp_dir().join(format!("mejoras-norma-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&f);
        assert_eq!(m.cambiar(true, &f), Err(Fallo::SinPermiso));
        // Hace de copia con permiso.
        let copia = |a: &[&str]| N.poner_con_permiso(a[1], a[2].strip_prefix("n=").unwrap().parse().ok());
        assert_eq!(con_permiso(&[(&m, true)], &f, |_| Err(Fallo::Cancelado)), Err(Fallo::Cancelado));
        assert!(apuntes(&f).unwrap().is_empty() && m.puesta() == Some(false));
        con_permiso(&[(&m, true)], &f, copia).unwrap();
        assert_eq!((m.puesta(), apuntes(&f).unwrap()["n"].clone()), (Some(true), vec![None]));
        assert_eq!(con_permiso(&[(&m, false)], &f, |_| Err(Fallo::Cancelado)), Err(Fallo::Cancelado));
        assert!(apuntes(&f).unwrap().contains_key("n"));
        // A medias: una cambia y la otra no. La que cambió conserva cómo estaba.
        const O: Valor = Norma(false, "Software\\AdminTareasPruebaNorma", "y", 1);
        let o = Mejora { id: "o", grupo: "", nombre: "", que: "", valores: &[O] };
        con_permiso(&[(&m, false)], &f, copia).unwrap();
        assert!(con_permiso(&[(&m, true), (&o, true)], &f, |a| copia(a).and(Err(Fallo::YaNoEsta))).is_err());
        assert_eq!(apuntes(&f).unwrap().keys().collect::<Vec<_>>(), ["n"]);
        con_permiso(&[(&m, false)], &f, copia).unwrap();
        assert_eq!((N.leer().unwrap(), apuntes(&f).unwrap().len()), (None, 0));
        std::fs::remove_file(&f).unwrap();
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, ancha("Software\\AdminTareasPruebaNorma").as_ptr()) };
    }

    #[test]
    fn las_de_texto_vuelven() {
        const D: &str = "Software\\AdminTareasPruebaTexto\\d";
        const M: &str = "Software\\AdminTareasPruebaTexto\\m";
        let f = std::env::temp_dir().join(format!("mejoras-texto-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&f);
        let otra = "VRROptimizeEnable=0;";
        poner_texto(D, GLOBAL, otra).unwrap();
        let m = Mejora { id: "x", grupo: "", nombre: "", que: "", valores: &[JuegosEnVentana(D), MenuDeAntes(M)] };
        assert_eq!(m.puesta(), Some(false));
        m.cambiar(true, &f).unwrap();
        assert_eq!(m.puesta(), Some(true));
        assert_eq!(texto(D, GLOBAL).unwrap().unwrap(), format!("{otra}{VENTANA}=1;"));
        m.cambiar(false, &f).unwrap();
        assert_eq!(m.puesta(), Some(false));
        assert_eq!(texto(D, GLOBAL).unwrap().unwrap(), otra);
        // No queda ni la clave.
        let mut k = std::ptr::null_mut();
        assert_eq!(unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, ancha(M).as_ptr(), 0, KEY_READ, &mut k) }, ERROR_FILE_NOT_FOUND);
        std::fs::remove_file(&f).unwrap();
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, ancha("Software\\AdminTareasPruebaTexto").as_ptr()) };
    }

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

    /// Enciende y apaga cada mejora de verdad. Solo en un equipo de usar y tirar: lo pide GitHub con permiso de administrador.
    #[test]
    #[ignore]
    fn de_ida_y_vuelta() {
        assert!(std::env::var("GITHUB_ACTIONS").is_ok(), "cambia Windows de verdad");
        let f = std::env::temp_dir().join("mejoras-ida-y-vuelta.json");
        let _ = std::fs::remove_file(&f);
        let mut mal = vec![];
        for m in MEJORAS {
            let leer = || m.valores.iter().map(|v| v.leer().ok()).collect::<Vec<_>>();
            let antes = leer();
            if m.puesta().is_none() {
                println!("{}: aquí no existe", m.id);
                continue;
            }
            let cambiar = |si| if m.pide_permiso() { con_permiso(&[(m, si)], &f, |a| atender(a[1], &a[2..])) } else { m.cambiar(si, &f) };
            let (si, puesta) = (cambiar(true), m.puesta());
            let (no, luego) = (cambiar(false), leer());
            let bien = si.is_ok() && no.is_ok() && puesta == Some(true) && luego == antes;
            println!("{}: {}", m.id, if bien { "bien" } else { "MAL" });
            // La hibernación depende de la máquina, y las virtuales no suelen tenerla.
            if !bien && m.id != "hibernar" {
                mal.push(format!("{}: {si:?} {puesta:?} {no:?} {antes:?} {luego:?}", m.id));
            }
        }
        assert!(mal.is_empty(), "{mal:#?}");
        assert!(apuntes(&f).unwrap().is_empty());
    }

    /// Solo lee: las de verdad no se cambian en las pruebas.
    #[test]
    fn se_leen_las_de_verdad() {
        for m in MEJORAS {
            println!("{}: {:?} {:?}", m.id, m.puesta(), m.valores.iter().map(|v| v.leer().ok().flatten()).collect::<Vec<_>>());
            let sobra = SOLO_11.contains(&m.id) && !es_11();
            assert!(m.puesta().is_some() != sobra || m.id == "energia" || m.grupo == SERVICIOS, "{}", m.id);
            assert_eq!(MEJORAS.iter().filter(|x| x.id == m.id).count(), 1);
            assert!(SOLO_11.iter().all(|i| MEJORAS.iter().any(|m| m.id == *i)));
            for v in m.valores {
                assert!(v.puesta(&v.quiero(&v.leer().unwrap_or(Some("510".into())))), "{}", m.id);
                assert!(!v.puesta(&v.fabrica()), "{}", m.id);
            }
        }
        assert_eq!(numero(&ALTO).parse::<String>().unwrap().len(), 32);
        assert_eq!(numero(&GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e)), "381b4222f69441f09685ff5bb260df2e");
    }
}
