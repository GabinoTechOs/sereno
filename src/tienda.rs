//! Lo que cambia en la edición de Microsoft Store. Dentro de un paquete, lo que se escribe en el registro del usuario
//! queda en una copia que Windows no mira: por eso no trae Mejoras, ni pide permiso de administrador.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::ApplicationModel::Activation::ActivationKind;
use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};
use windows::Storage::ApplicationData;
use windows::core::h;

use crate::idiomas::tr;

/// Si este .exe está dentro del paquete. No basta con tener paquete: los programas abiertos desde otro que sí lo tiene heredan el suyo.
fn empaquetado() -> bool {
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackagePath;
    let (mut b, mut n) = ([0u16; 1024], 1024);
    if unsafe { GetCurrentPackagePath(&mut n, b.as_mut_ptr()) } != 0 {
        return false;
    }
    let raiz = String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]).to_lowercase();
    std::env::current_exe().is_ok_and(|e| !raiz.is_empty() && std::path::Path::new(&e.to_string_lossy().to_lowercase()).starts_with(raiz))
}

pub fn es() -> bool {
    static ES: OnceLock<bool> = OnceLock::new();
    // Para ver esta edición sin empaquetarla. En la que se publica no existe.
    *ES.get_or_init(|| empaquetado() || cfg!(debug_assertions) && std::env::var_os("SERENO_COMO_TIENDA").is_some())
}

/// Donde van los datos: Windows la borra al desinstalar. `None` si no viene de la Tienda.
pub fn carpeta() -> Option<PathBuf> {
    static CARPETA: OnceLock<Option<PathBuf>> = OnceLock::new();
    CARPETA.get_or_init(|| empaquetado().then(|| Some(ApplicationData::Current().ok()?.LocalFolder().ok()?.Path().ok()?.to_os_string().into())).flatten()).clone()
}

/// Si lo ha abierto Windows al encender: aquí no llegan argumentos.
pub fn al_encender() -> bool {
    empaquetado() && AppInstance::GetActivatedEventArgs().and_then(|a| a.Kind()).is_ok_and(|k| k == ActivationKind::StartupTask)
}

/// Las respuestas llegan de otro hilo; la ventana no puede esperarlas en el suyo.
fn tarea<T: Send + 'static>(que: impl FnOnce(StartupTask) -> windows::core::Result<T> + Send + 'static) -> Option<T> {
    std::thread::spawn(move || StartupTask::GetAsync(h!("Sereno"))?.join().and_then(que)).join().ok()?.ok()
}

fn activa(e: StartupTaskState) -> bool {
    e == StartupTaskState::Enabled || e == StartupTaskState::EnabledByPolicy
}

static VISTO: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

/// Se pregunta a cada dibujo de la ventana: vale la respuesta de hace un momento.
pub fn puesto() -> bool {
    let mut v = VISTO.lock().unwrap();
    match *v {
        Some((t, si)) if t.elapsed() < Duration::from_secs(2) => si,
        _ => v.insert((Instant::now(), tarea(|t| t.State()).is_some_and(activa))).1,
    }
}

pub fn poner(si: bool) -> Result<(), String> {
    let queda = tarea(move |t| {
        if si {
            t.RequestEnableAsync()?.join()
        } else {
            t.Disable()?;
            t.State()
        }
    });
    *VISTO.lock().unwrap() = None;
    match queda {
        Some(e) if activa(e) == si => Ok(()),
        Some(StartupTaskState::DisabledByUser) => Err(tr("Lo desactivaste en Windows. Actívalo en Configuración > Aplicaciones > Inicio.").into()),
        _ if si => Err(tr("Windows no ha dejado guardarlo.").into()),
        _ => Err(tr("Windows no ha dejado quitarlo.").into()),
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn suelto_no_usa_nada_de_la_tienda() {
        assert!(!super::empaquetado() && !super::al_encender());
        assert_eq!(super::carpeta(), None);
    }

    /// La lanza `pruebas/tienda.ps1` desde dentro del paquete, con esta prueba copiada en él.
    #[test]
    #[ignore]
    fn dentro_del_paquete() {
        let junto = std::env::current_exe().unwrap().with_file_name("resultado.txt");
        let mirar = |que: &str, si: bool| {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&junto).unwrap();
            writeln!(f, "{}: {que}", if si { "bien" } else { "MAL" }).unwrap();
        };
        mirar("sabe que es la de la Tienda", super::es());
        mirar("los datos van a la carpeta del paquete", crate::ajustes::carpeta().ends_with("LocalState"));
        mirar("guarda los ajustes", crate::ajustes::Ajustes::default().guardar().is_ok());
        mirar("no lo ha abierto el arranque", !super::al_encender());
        mirar("el arranque viene apagado", !super::puesto());
        mirar("se enciende", super::poner(true).is_ok() && super::puesto());
        mirar("se apaga", super::poner(false).is_ok() && !super::puesto());
        mirar("ve los programas de inicio", crate::inicio::lista().len() < 1000);
        mirar("ve los servicios", crate::servicios::lista(false).is_some_and(|v| v.len() > 50));
        mirar("fin", true);
    }
}
