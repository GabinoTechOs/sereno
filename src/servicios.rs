//! Servicios de Windows: verlos no pide permiso; iniciarlos o pararlos, casi siempre sí.

use crate::idiomas::tr;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::Services::*;

use crate::acciones::Fallo;
use crate::sistema::nt::ancha;

#[derive(Clone, Debug, Default)]
pub struct Servicio {
    pub id: String,
    pub nombre: String,
    pub pid: u32,
    pub estado: u32,
    pub se_puede_parar: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Detalle {
    pub descripcion: String,
    pub arranque: &'static str,
    pub orden: String,
    pub dependen: Vec<String>,
}

/// Pararlos deja Windows inservible o sin protección. Muchos ni lo permiten.
const INTOCABLES: [&str; 20] = ["rpcss", "dcomlaunch", "rpceptmapper", "lsm", "samss", "power", "plugplay", "brokerinfrastructure", "systemeventsbroker", "coremessagingregistrar", "profsvc", "gpsvc", "schedule", "eventlog", "windefend", "mpssvc", "bfe", "securityhealthservice", "wscsvc", "usermanager"];

pub fn intocable(id: &str) -> bool {
    INTOCABLES.contains(&id.to_lowercase().as_str())
}

pub fn estado(e: u32) -> &'static str {
    match e {
        SERVICE_RUNNING => tr("En marcha"),
        SERVICE_STOPPED => tr("Parado"),
        SERVICE_START_PENDING => tr("Arrancando…"),
        SERVICE_STOP_PENDING => tr("Parando…"),
        SERVICE_PAUSED => tr("En pausa"),
        _ => tr("Cambiando…"),
    }
}

pub struct Llave(pub SC_HANDLE);
impl Drop for Llave {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseServiceHandle(self.0) };
        }
    }
}

pub fn gestor(permiso: u32) -> Option<Llave> {
    let h = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), permiso) };
    (!h.is_null()).then_some(Llave(h))
}

unsafe fn cadena(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    unsafe {
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

pub fn lista(solo_en_marcha: bool) -> Option<Vec<Servicio>> {
    let g = gestor(SC_MANAGER_ENUMERATE_SERVICE)?;
    let cuales = if solo_en_marcha { SERVICE_ACTIVE } else { SERVICE_STATE_ALL };
    let mut b = vec![0u64; 32 * 1024];
    let (mut falta, mut n, mut desde) = (0, 0, 0);
    let mut v = vec![];
    loop {
        let r = unsafe { EnumServicesStatusExW(g.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, cuales, b.as_mut_ptr().cast(), b.len() as u32 * 8, &mut falta, &mut n, &mut desde, std::ptr::null()) };
        if r == 0 && unsafe { GetLastError() } != 234 {
            return None;
        }
        for s in unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), n as usize) } {
            let e = &s.ServiceStatusProcess;
            v.push(unsafe { Servicio { id: cadena(s.lpServiceName), nombre: cadena(s.lpDisplayName), pid: e.dwProcessId, estado: e.dwCurrentState, se_puede_parar: e.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0 } });
        }
        if r != 0 {
            return Some(v);
        }
    }
}

pub fn detalle(id: &str) -> Detalle {
    let mut d = Detalle::default();
    let Some(g) = gestor(SC_MANAGER_CONNECT) else { return d };
    unsafe {
        // Por separado: hay servicios que dejan ver su ficha pero no quién depende de ellos.
        let (s, dep) = (Llave(OpenServiceW(g.0, ancha(id).as_ptr(), SERVICE_QUERY_CONFIG)), Llave(OpenServiceW(g.0, ancha(id).as_ptr(), SERVICE_ENUMERATE_DEPENDENTS)));
        let mut b = vec![0u64; 1024];
        let mut n = 0;
        if QueryServiceConfigW(s.0, b.as_mut_ptr().cast(), 8192, &mut n) != 0 {
            let c = &*b.as_ptr().cast::<QUERY_SERVICE_CONFIGW>();
            d.orden = cadena(c.lpBinaryPathName);
            d.arranque = match c.dwStartType {
                SERVICE_AUTO_START => tr("Automático"),
                SERVICE_DEMAND_START => tr("Cuando hace falta"),
                SERVICE_DISABLED => tr("Desactivado"),
                _ => tr("Con Windows"),
            };
        }
        if QueryServiceConfig2W(s.0, SERVICE_CONFIG_DESCRIPTION, b.as_mut_ptr().cast(), 8192, &mut n) != 0 {
            d.descripcion = cadena((*b.as_ptr().cast::<SERVICE_DESCRIPTIONW>()).lpDescription);
        }
        let mut cuantos = 0;
        if EnumDependentServicesW(dep.0, SERVICE_ACTIVE, b.as_mut_ptr().cast(), 8192, &mut n, &mut cuantos) != 0 {
            d.dependen = std::slice::from_raw_parts(b.as_ptr().cast::<ENUM_SERVICE_STATUSW>(), cuantos as usize).iter().map(|x| cadena(x.lpDisplayName)).collect();
        }
    }
    d
}

fn cambiar(id: &str, permiso: u32, pedir: impl Fn(SC_HANDLE) -> i32, meta: u32) -> Result<(), Fallo> {
    let g = gestor(SC_MANAGER_CONNECT).ok_or_else(Fallo::ultimo)?;
    unsafe {
        let s = Llave(OpenServiceW(g.0, ancha(id).as_ptr(), permiso | SERVICE_QUERY_STATUS));
        if s.0.is_null() || pedir(s.0) == 0 {
            return Err(Fallo::ultimo());
        }
        for _ in 0..100 {
            let mut e: SERVICE_STATUS = std::mem::zeroed();
            if QueryServiceStatus(s.0, &mut e) == 0 {
                return Err(Fallo::ultimo());
            }
            if e.dwCurrentState == meta {
                return Ok(());
            }
            if meta == SERVICE_RUNNING && e.dwCurrentState == SERVICE_STOPPED {
                return Err(Fallo::Otro(tr("El servicio arrancó y se paró solo.").into()));
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
    Err(Fallo::Otro(tr("El servicio está tardando mucho en contestar.").into()))
}

/// Cómo arranca un servicio (2 solo, 3 cuando hace falta, 4 nunca) y, de paso, lo para o lo pone en marcha.
pub fn arranque(id: &str, tipo: u32) -> Result<(), Fallo> {
    if intocable(id) || !(SERVICE_AUTO_START..=SERVICE_DISABLED).contains(&tipo) {
        return Err(Fallo::YaNoEsta);
    }
    let g = gestor(SC_MANAGER_CONNECT).ok_or_else(Fallo::ultimo)?;
    unsafe {
        let s = Llave(OpenServiceW(g.0, ancha(id).as_ptr(), SERVICE_CHANGE_CONFIG | SERVICE_START | SERVICE_STOP));
        let nada = std::ptr::null();
        if s.0.is_null() || ChangeServiceConfigW(s.0, SERVICE_NO_CHANGE, tipo, SERVICE_NO_CHANGE, nada, nada, std::ptr::null_mut(), nada, nada, nada, nada) == 0 {
            return Err(Fallo::ultimo());
        }
        // Si ahora mismo no puede, lo hará al reiniciar.
        match tipo {
            SERVICE_DISABLED => _ = ControlService(s.0, SERVICE_CONTROL_STOP, &mut std::mem::zeroed()),
            SERVICE_AUTO_START => _ = StartServiceW(s.0, 0, std::ptr::null()),
            _ => {}
        }
    }
    Ok(())
}

pub fn iniciar(id: &str) -> Result<(), Fallo> {
    cambiar(id, SERVICE_START, |s| unsafe { StartServiceW(s, 0, std::ptr::null()) }, SERVICE_RUNNING)
}

pub fn parar(id: &str) -> Result<(), Fallo> {
    if intocable(id) {
        return Err(Fallo::Otro(tr("Windows necesita este servicio para funcionar.").into()));
    }
    cambiar(id, SERVICE_STOP, |s| unsafe { ControlService(s, SERVICE_CONTROL_STOP, &mut std::mem::zeroed()) }, SERVICE_STOPPED)
}

pub fn reiniciar(id: &str) -> Result<(), Fallo> {
    parar(id)?;
    iniciar(id)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lista_y_detalle() {
        let v = lista(false).unwrap();
        let s = v.iter().find(|s| s.id.eq_ignore_ascii_case("RpcSs")).unwrap();
        assert!(s.estado == SERVICE_RUNNING && s.pid > 0);
        assert!(lista(true).unwrap().len() < v.len());
        let d = detalle("RpcSs");
        assert!(d.arranque == "Automático" && d.orden.contains("svchost") && !d.descripcion.is_empty(), "{d:?}");
    }

    #[test]
    fn lo_vital_no_se_para() {
        assert!(matches!(parar("RpcSs"), Err(Fallo::Otro(_))));
        assert!(matches!(parar("WinDefend"), Err(Fallo::Otro(_))));
    }
}
