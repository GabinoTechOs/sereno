//! Tareas programadas que han puesto otros programas. Las de Windows ni se enseñan ni se tocan.

use windows::Win32::System::Com::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Interface, Result};

use crate::acciones::Fallo;
use crate::idiomas::tr;

#[derive(Clone, Debug)]
pub struct Tarea {
    pub ruta: String,
    /// Sin el código del usuario que algunos le pegan detrás.
    pub nombre: String,
    pub orden: String,
    /// Clave para buscar el icono.
    pub ficha: String,
    pub activa: bool,
    /// Se abre al encender o al entrar.
    pub al_encender: bool,
    pub cuando: String,
    pub falta: bool,
}

fn servicio() -> Result<ITaskService> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let nada = VARIANT::default();
        s.Connect(&nada, &nada, &nada, &nada)?;
        Ok(s)
    }
}

fn de_windows(ruta: &str) -> bool {
    ruta.to_lowercase().starts_with("\\microsoft\\")
}

fn cuando(t: TASK_TRIGGER_TYPE2) -> &'static str {
    match t {
        TASK_TRIGGER_BOOT => tr("Al encender"),
        TASK_TRIGGER_LOGON => tr("Al entrar en Windows"),
        TASK_TRIGGER_DAILY => tr("Cada día"),
        TASK_TRIGGER_WEEKLY => tr("Cada semana"),
        TASK_TRIGGER_MONTHLY | TASK_TRIGGER_MONTHLYDOW => tr("Cada mes"),
        TASK_TRIGGER_TIME => tr("A una hora"),
        TASK_TRIGGER_IDLE => tr("Cuando no usas el PC"),
        _ => tr("Cuando pasa algo"),
    }
}

fn una(t: &IRegisteredTask) -> Result<Option<Tarea>> {
    unsafe {
        let d = t.Definition()?;
        let (mut momentos, mut al_encender) = (vec![], false);
        let v = d.Triggers()?;
        let mut n = 0;
        v.Count(&mut n)?;
        for i in 1..=n {
            let mut tipo = TASK_TRIGGER_EVENT;
            v.get_Item(i)?.Type(&mut tipo)?;
            al_encender |= matches!(tipo, TASK_TRIGGER_BOOT | TASK_TRIGGER_LOGON);
            let c = cuando(tipo);
            if !momentos.contains(&c) {
                momentos.push(c);
            }
        }
        let mut orden = String::new();
        let a = d.Actions()?;
        a.Count(&mut n)?;
        if n > 0
            && let Ok(e) = a.get_Item(1)?.cast::<IExecAction>()
        {
            let (mut p, mut con) = (BSTR::new(), BSTR::new());
            e.Path(&mut p)?;
            e.Arguments(&mut con)?;
            orden = format!("{p} {con}").trim().into();
            // Sin comillas, una ruta con espacios no se distingue de lo que va detrás.
            if p.to_string().contains(' ') && !p.to_string().starts_with('"') {
                orden = format!("\"{p}\" {con}").trim().into();
            }
        }
        // Las que no abren un programa son cosas de Windows por dentro.
        if orden.is_empty() {
            return Ok(None);
        }
        let nombre = t.Name()?.to_string();
        let nombre = nombre.split("-S-1-5-").next().unwrap_or("").trim_end_matches(['-', '_', ' ']).to_string();
        let ficha = crate::inicio::programa(&orden);
        let falta = ficha.contains(":\\") && !std::path::Path::new(&ficha).exists();
        Ok(Some(Tarea { ruta: t.Path()?.to_string(), nombre, orden, ficha, activa: t.Enabled()?.as_bool(), al_encender, cuando: if momentos.is_empty() { tr("Solo si se le pide").into() } else { momentos.join(", ") }, falta }))
    }
}

fn recorrer(c: &ITaskFolder, v: &mut Vec<Tarea>) -> Result<()> {
    unsafe {
        if de_windows(&format!("{}\\", c.Path()?)) {
            return Ok(());
        }
        let t = c.GetTasks(TASK_ENUM_HIDDEN.0)?;
        for i in 1..=t.Count()? {
            // Una que no se pueda leer no estropea la lista.
            if let Ok(Some(x)) = t.get_Item(&VARIANT::from(i)).and_then(|t| una(&t)) {
                v.push(x);
            }
        }
        let f = c.GetFolders(0)?;
        for i in 1..=f.Count()? {
            if let Ok(f) = f.get_Item(&VARIANT::from(i)) {
                let _ = recorrer(&f, v);
            }
        }
    }
    Ok(())
}

pub fn lista() -> Vec<Tarea> {
    let mut v = vec![];
    if let Ok(s) = servicio()
        && let Ok(c) = unsafe { s.GetFolder(&BSTR::from("\\")) }
    {
        let _ = recorrer(&c, &mut v);
    }
    v.sort_by_cached_key(|t| (!t.al_encender, !t.activa, t.nombre.to_lowercase()));
    v
}

pub fn cambiar(ruta: &str, si: bool) -> std::result::Result<(), Fallo> {
    // También se llama con permiso de administrador: solo vale lo que saldría en la lista.
    if !ruta.starts_with('\\') || de_windows(ruta) {
        return Err(Fallo::Otro(tr("Esa tarea es de Windows y no se toca.").into()));
    }
    let r = servicio().and_then(|s| unsafe { s.GetFolder(&BSTR::from("\\"))?.GetTask(&BSTR::from(ruta))?.SetEnabled(si.into()) });
    r.map_err(|e| match e.code().0 as u32 {
        0x8007_0005 => Fallo::SinPermiso,
        0x8007_0002 | 0x8007_0003 => Fallo::YaNoEsta,
        _ => Fallo::Otro(e.message()),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_las_de_otros() {
        assert!(lista().iter().all(|t| !de_windows(&t.ruta) && !t.nombre.is_empty() && !t.cuando.is_empty()));
        assert!(matches!(cambiar("\\Microsoft\\Windows\\Defrag\\ScheduledDefrag", false), Err(Fallo::Otro(_))));
        assert!(matches!(cambiar("nada", false), Err(Fallo::Otro(_))));
        assert_eq!(cambiar("\\Sereno no existe, seguro", false), Err(Fallo::YaNoEsta));
    }
}
