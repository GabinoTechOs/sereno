//! Procesador, memoria, discos, red y gráfica. Todo se lee sin permiso de administrador.
//!
//! La temperatura del procesador va aparte, en `temperatura.rs`: Windows no la da. Tampoco se lee la
//! «zona térmica» de la placa, que en algunos equipos deja el procesador clavado a baja velocidad.

use crate::idiomas::{tr, trf};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::Properties::{DEVPKEY_Device_InstanceId, DEVPROPTYPE};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::*;
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::*;

use super::nt::{Mango, ancha, texto};

/// Falta en windows-sys. Sin esto las cifras se cortan en 100 y el turbo del procesador no se ve.
const PDH_FMT_NOCAP100: u32 = 0x8000;

#[derive(Clone, Default)]
pub struct Memoria {
    pub total: u64,
    pub libre: u64,
    pub comprometida: u64,
    pub limite: u64,
    pub cache: u64,
    pub nucleo: u64,
}

impl Memoria {
    pub fn usada(&self) -> u64 {
        self.total - self.libre
    }

    pub fn leer() -> Memoria {
        unsafe {
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = size_of_val(&m) as u32;
            GlobalMemoryStatusEx(&mut m);
            let mut p: PERFORMANCE_INFORMATION = std::mem::zeroed();
            K32GetPerformanceInfo(&mut p, size_of_val(&p) as u32);
            let t = p.PageSize as u64;
            Memoria { total: m.ullTotalPhys, libre: m.ullAvailPhys, comprometida: p.CommitTotal as u64 * t, limite: p.CommitLimit as u64 * t, cache: p.SystemCache as u64 * t, nucleo: (p.KernelPaged + p.KernelNonpaged) as u64 * t }
        }
    }
}

#[derive(Clone, Default)]
pub struct Disco {
    pub numero: u32,
    pub nombre: String,
    pub letras: String,
    pub ssd: bool,
    pub tamano: u64,
    /// Tanto por ciento del tiempo trabajando.
    pub activo: f32,
    pub lee: f64,
    pub escribe: f64,
    pub grados: Option<f32>,
    pub salud: Option<Salud>,
}

/// Lo que el propio disco cuenta de sí mismo. Lo que no da se queda sin poner.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Salud {
    /// El disco avisa de que puede fallar.
    pub avisa: bool,
    /// Tanto por ciento de su vida ya gastada. Puede pasar de 100 y seguir funcionando.
    pub gastado: Option<u8>,
    pub horas: Option<u64>,
    pub escrito: Option<u64>,
    /// Trozos estropeados o errores al leer.
    pub errores: Option<u64>,
}

impl Salud {
    /// El informe de un NVMe: 512 bytes con cada cosa en su sitio.
    fn de_nvme(b: &[u8]) -> Option<Salud> {
        let largo = |i: usize| Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?));
        // El bit 1 es solo que está caliente, y de eso ya se avisa aparte.
        Some(Salud { avisa: b.first()? & !2 != 0, gastado: Some(b[5]), escrito: Some(largo(48)?.saturating_mul(512_000)), horas: largo(128), errores: largo(160) })
            .filter(|_| b.iter().any(|x| *x != 0))
    }

    /// La tabla de los discos SATA. De ella solo se usa lo que significa lo mismo en todas las marcas.
    fn de_sata(avisa: bool, t: &[u8]) -> Salud {
        let de = |cual: u8| t.get(2..362)?.as_chunks::<12>().0.iter().find(|a| a[0] == cual).map(|a| u32::from_le_bytes([a[5], a[6], a[7], a[8]]) as u64);
        let malos = [de(5), de(197)];
        Salud { avisa, gastado: None, escrito: None, horas: de(9).map(|h| h & 0xFFFFFF), errores: malos.iter().any(|x| x.is_some()).then(|| malos.into_iter().flatten().sum()) }
    }
}

#[derive(Clone, Default)]
pub struct Tarjeta {
    pub nombre: String,
    pub tipo: &'static str,
    pub baja: f64,
    pub sube: f64,
    /// Bits por segundo.
    pub velocidad: u64,
}

#[derive(Clone, Default)]
pub struct Grafica {
    pub nombre: String,
    /// El motor más ocupado, como hace Windows.
    pub uso: f32,
    pub motores: Vec<(&'static str, f32)>,
    pub memoria: u64,
    pub memoria_total: u64,
    /// La que toma de la RAM. Una NPU solo tiene de esta.
    pub prestada: u64,
    pub prestada_total: u64,
    pub grados: Option<f32>,
    /// Acelerador de inteligencia artificial, no una gráfica.
    pub npu: bool,
    pub mhz: Option<f32>,
    pub vatios: Option<f32>,
    /// Tanto por ciento de lo que puede gastar.
    pub gasto: Option<f32>,
    pub vueltas: Option<u32>,
    /// Versión y fecha del controlador.
    pub controlador: String,
}

/// Lo que no cambia mientras el PC está encendido.
#[derive(Clone, Default)]
pub struct Fijo {
    pub cpu: String,
    pub nucleos: u32,
    pub hilos: u32,
    pub base_mhz: u32,
    pub ram: String,
}

pub fn registro(raiz: HKEY, clave: &str, valor: &str) -> Option<Vec<u8>> {
    unsafe {
        let mut n = 0;
        let (c, v) = (ancha(clave), ancha(valor));
        if RegGetValueW(raiz, c.as_ptr(), v.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), std::ptr::null_mut(), &mut n) != 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize + 2];
        n = b.len() as u32;
        (RegGetValueW(raiz, c.as_ptr(), v.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) == 0).then(|| {
            b.truncate(n as usize);
            b
        })
    }
}

pub fn registro_texto(raiz: HKEY, clave: &str, valor: &str) -> Option<String> {
    let b = registro(raiz, clave, valor)?;
    Some(texto(&b.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect::<Vec<_>>()).trim().into())
}

impl Fijo {
    pub fn leer() -> Fijo {
        let clave = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0";
        let mhz = registro(HKEY_LOCAL_MACHINE, clave, "~MHz").and_then(|b| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?))).unwrap_or(0);
        let mut nucleos = 0;
        unsafe {
            let mut n = 0;
            GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut n);
            let mut b = vec![0u64; n as usize / 8 + 1];
            if GetLogicalProcessorInformationEx(RelationProcessorCore, b.as_mut_ptr().cast(), &mut n) != 0 {
                let (mut i, p) = (0usize, b.as_ptr().cast::<u8>());
                while i < n as usize {
                    nucleos += 1;
                    i += (*p.add(i).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>()).Size.max(8) as usize;
                }
            }
        }
        Fijo { cpu: registro_texto(HKEY_LOCAL_MACHINE, clave, "ProcessorNameString").unwrap_or_default(), nucleos, hilos: super::nt::nucleos().len() as u32, base_mhz: mhz, ram: ram() }
    }
}

/// Módulos de memoria puestos y a qué velocidad van, según la placa.
fn ram() -> String {
    let firma = u32::from_be_bytes(*b"RSMB");
    let mut b = unsafe { vec![0u8; GetSystemFirmwareTable(firma, 0, std::ptr::null_mut(), 0) as usize] };
    unsafe { GetSystemFirmwareTable(firma, 0, b.as_mut_ptr().cast(), b.len() as u32) };
    modulos(b.get(8..).unwrap_or_default())
}

fn modulos(mut t: &[u8]) -> String {
    let (mut puestos, mut huecos, mut velocidad) = (0, 0, 0);
    while t.len() > 4 {
        let largo = t[1] as usize;
        if largo < 4 || largo > t.len() {
            break;
        }
        let dos = |i: usize| if i + 1 < largo { u16::from_le_bytes([t[i], t[i + 1]]) } else { 0 };
        if t[0] == 17 {
            huecos += 1;
            if dos(0x0C) != 0 {
                puestos += 1;
                velocidad = velocidad.max(if dos(0x20) != 0 { dos(0x20) } else { dos(0x15) });
            }
        }
        if t[0] == 127 {
            break;
        }
        let Some(fin) = t[largo..].windows(2).position(|x| x == [0, 0]) else { break };
        t = &t[largo + fin + 2..];
    }
    match (puestos, velocidad) {
        (0, _) => String::new(),
        (_, 0) => trf("{} de {} ranuras ocupadas", &[&puestos, &huecos]),
        _ => trf("{} MT/s · {} de {} ranuras ocupadas", &[&velocidad, &puestos, &huecos]),
    }
}

// ---------------------------------------------------------------- Discos

fn abrir(ruta: &str) -> Option<Mango> {
    // Sin pedir permiso de lectura: basta para preguntar por los contadores.
    let h = unsafe { CreateFileW(ancha(ruta).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()) };
    (h != INVALID_HANDLE_VALUE).then_some(Mango(h))
}

fn pedir<S: Default + Clone>(h: &Mango, orden: u32, entrada: &[u8], n: usize) -> Option<Vec<S>> {
    let mut s = vec![S::default(); n];
    let mut hechos = 0;
    let ok = unsafe { DeviceIoControl(h.0, orden, entrada.as_ptr().cast(), entrada.len() as u32, s.as_mut_ptr().cast(), (n * size_of::<S>()) as u32, &mut hechos, std::ptr::null_mut()) };
    (ok != 0 && hechos > 0).then_some(s)
}

fn propiedad(h: &Mango, cual: i32, n: usize) -> Option<Vec<u8>> {
    let mut e = [0u8; 12];
    e[..4].copy_from_slice(&cual.to_le_bytes());
    pedir::<u8>(h, IOCTL_STORAGE_QUERY_PROPERTY, &e, n)
}

/// Lee la temperatura solo con los controladores de disco de Windows: los de algunos fabricantes se cuelgan al preguntarles.
fn grados(h: &Mango) -> Option<f32> {
    let b = propiedad(h, StorageDeviceTemperatureProperty, 512)?;
    let (cuantos, info) = (std::mem::offset_of!(STORAGE_TEMPERATURE_DATA_DESCRIPTOR, InfoCount), std::mem::offset_of!(STORAGE_TEMPERATURE_DATA_DESCRIPTOR, TemperatureInfo));
    if b[cuantos..cuantos + 2] == [0, 0] {
        return None;
    }
    let t = i16::from_le_bytes(b[info + std::mem::offset_of!(STORAGE_TEMPERATURE_INFO, Temperature)..][..2].try_into().ok()?);
    (1..120).contains(&t).then_some(t as f32)
}

/// Las dos preguntas valen sin permiso de administrador. Solo se hacen a los controladores de Windows.
fn salud(h: &Mango) -> Option<Salud> {
    // Informe de salud de un NVMe: propiedad 50, protocolo 3, página 2; los datos van a 40 bytes.
    let e: Vec<u8> = [50u32, 0, 3, 2, 2, 0, 40, 512, 0, 0, 0, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
    if let Some(b) = pedir::<u8>(h, IOCTL_STORAGE_QUERY_PROPERTY, &[&e[..], &[0u8; 512]].concat(), 48 + 512)
        && let Some(s) = Salud::de_nvme(&b[48..])
    {
        return Some(s);
    }
    let b = pedir::<u8>(h, IOCTL_STORAGE_PREDICT_FAILURE, &[], 516)?;
    Some(Salud::de_sata(b[..4] != [0; 4], &b[4..]))
}

/// Número de disco → si su controlador es de Windows.
fn controladores() -> HashMap<u32, bool> {
    let mut m = HashMap::new();
    unsafe {
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &GUID_DEVINTERFACE_DISK, std::ptr::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != 0 {
            return m;
        }
        let mut b = vec![0u16; n as usize];
        CM_Get_Device_Interface_ListW(&GUID_DEVINTERFACE_DISK, std::ptr::null(), b.as_mut_ptr(), n, CM_GET_DEVICE_INTERFACE_LIST_PRESENT);
        for r in b.split(|c| *c == 0).filter(|r| !r.is_empty()) {
            let r = String::from_utf16_lossy(r);
            let Some(num) = abrir(&r).and_then(|h| numero(&h)) else { continue };
            let (mut id, mut tam, mut tipo): ([u16; 512], u32, DEVPROPTYPE) = ([0; 512], 1024, 0);
            if CM_Get_Device_Interface_PropertyW(ancha(&r).as_ptr(), &DEVPKEY_Device_InstanceId, &mut tipo, id.as_mut_ptr().cast(), &mut tam, 0) != 0 {
                continue;
            }
            let (mut nodo, mut padre) = (0, 0);
            let mut s = [0u16; 128];
            let mut tam = 256;
            if CM_Locate_DevNodeW(&mut nodo, id.as_ptr(), 0) == 0 && CM_Get_Parent(&mut padre, nodo, 0) == 0 && CM_Get_DevNode_Registry_PropertyW(padre, CM_DRP_SERVICE, std::ptr::null_mut(), s.as_mut_ptr().cast(), &mut tam, 0) == 0 {
                m.insert(num, ["stornvme", "storahci"].contains(&texto(&s).to_lowercase().as_str()));
            }
        }
    }
    m
}

fn numero(h: &Mango) -> Option<u32> {
    // Tipo de dispositivo, número y partición.
    let x = pedir::<u32>(h, IOCTL_STORAGE_GET_DEVICE_NUMBER, &[], 3)?;
    (x[0] == FILE_DEVICE_DISK).then_some(x[1])
}

struct Unidad {
    h: Mango,
    d: Disco,
    antes: Option<[i64; 5]>,
}

pub struct Discos {
    v: Vec<Unidad>,
    grados: Receiver<Vec<(u32, Option<f32>, Option<Salud>)>>,
}

impl Discos {
    pub fn nuevos() -> Discos {
        let mut letras: HashMap<u32, String> = HashMap::new();
        let hay = unsafe { GetLogicalDrives() };
        for i in (0..26u8).filter(|i| hay >> i & 1 == 1) {
            let l = (b'A' + i) as char;
            // Solo discos fijos y extraíbles: preguntar por una unidad de red puede tardar mucho.
            if ![2, 3].contains(&unsafe { GetDriveTypeW(ancha(&format!("{l}:\\")).as_ptr()) }) {
                continue;
            }
            if let Some(n) = abrir(&format!("\\\\.\\{l}:")).and_then(|h| numero(&h)) {
                let e = letras.entry(n).or_default();
                *e += &format!("{}{l}:", if e.is_empty() { "" } else { " " });
            }
        }
        let v = (0..32)
            .filter_map(|n| {
                let h = abrir(&format!("\\\\.\\PhysicalDrive{n}"))?;
                let mut d = Disco { numero: n, letras: letras.remove(&n).unwrap_or_default(), ..Default::default() };
                if let Some(b) = propiedad(&h, StorageDeviceProperty, 1024) {
                    let i = u32::from_le_bytes(b[16..20].try_into().unwrap()) as usize;
                    if i > 0 && i < b.len() {
                        d.nombre = b[i..].iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>().trim().into();
                    }
                }
                // Sin penalización por buscar en el plato: es un SSD.
                d.ssd = propiedad(&h, StorageDeviceSeekPenaltyProperty, 12).is_some_and(|b| b[8] == 0);
                d.tamano = pedir::<i64>(&h, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[], 32).map_or(0, |g| g[3] as u64);
                Some(Unidad { h, d, antes: None })
            })
            .collect();
        let (di, grados_rx) = channel();
        // En su propio hilo: si un disco tarda en contestar no se para nada más.
        std::thread::spawn(move || {
            let buenos: Vec<_> = controladores().into_iter().filter(|x| x.1).filter_map(|(n, _)| Some((n, abrir(&format!("\\\\.\\PhysicalDrive{n}"))?))).collect();
            // La salud no cambia de un minuto a otro.
            let (mut salud_de, mut vuelta) = (vec![], 0);
            while {
                if vuelta % 240 == 0 {
                    salud_de = buenos.iter().map(|x| salud(&x.1)).collect();
                }
                vuelta += 1;
                di.send(buenos.iter().zip(&salud_de).map(|((n, h), s)| (*n, grados(h), s.clone())).collect()).is_ok()
            } {
                std::thread::sleep(Duration::from_secs(15));
            }
        });
        Discos { v, grados: grados_rx }
    }

    pub fn leer(&mut self) -> Vec<Disco> {
        for t in self.grados.try_iter() {
            for u in &mut self.v {
                if let Some(x) = t.iter().find(|x| x.0 == u.d.numero) {
                    u.d.grados = x.1;
                    u.d.salud = x.2.clone();
                }
            }
        }
        for u in &mut self.v {
            // Leído, escrito, tiempo leyendo, escribiendo, parado, … y la hora del contador.
            let Some(p) = pedir::<DISK_PERFORMANCE>(&u.h, IOCTL_DISK_PERFORMANCE, &[], 1) else { continue };
            let ahora = [p[0].BytesRead, p[0].BytesWritten, p[0].IdleTime, p[0].QueryTime, 0];
            if let Some(a) = u.antes {
                let t = (ahora[3] - a[3]) as f64 / 1e7;
                if t > 0.0 {
                    u.d.lee = (ahora[0] - a[0]).max(0) as f64 / t;
                    u.d.escribe = (ahora[1] - a[1]).max(0) as f64 / t;
                    u.d.activo = (100.0 - (ahora[2] - a[2]) as f64 / t / 1e5).clamp(0.0, 100.0) as f32;
                }
            }
            u.antes = Some(ahora);
        }
        self.v.iter().map(|u| u.d.clone()).collect()
    }
}

/// Libre y total de la unidad de Windows.
pub fn espacio(letra: &str) -> (u64, u64) {
    let (mut libre, mut total) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(ancha(letra).as_ptr(), &mut libre, &mut total, std::ptr::null_mut()) };
    (libre, total)
}

// ---------------------------------------------------------------- Red

pub struct Red {
    v: Vec<(u64, Tarjeta, Option<(u64, u64)>)>,
    mirado: Option<Instant>,
    antes: Instant,
}

impl Red {
    pub fn nueva() -> Red {
        Red { v: vec![], mirado: None, antes: Instant::now() }
    }

    fn buscar(&mut self) {
        let mut vieja = std::mem::take(&mut self.v);
        unsafe {
            let mut t = std::ptr::null_mut();
            if GetIfTable2(&mut t) != 0 {
                return;
            }
            let filas = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
            for f in filas {
                // Bit 0: es una tarjeta de verdad. Las virtuales repetirían el mismo tráfico.
                if f.InterfaceAndOperStatusFlags._bitfield & 1 == 0 || f.OperStatus != 1 {
                    continue;
                }
                let id = f.InterfaceLuid.Value;
                let antes = vieja.iter_mut().find(|x| x.0 == id).and_then(|x| x.2.take());
                let tipo = match f.Type {
                    71 => "Wi-Fi",
                    6 => tr("Cable"),
                    243 | 244 => tr("Móvil"),
                    _ => tr("Red"),
                };
                self.v.push((id, Tarjeta { nombre: texto(&f.Description), tipo, velocidad: f.ReceiveLinkSpeed, ..Default::default() }, antes));
            }
            FreeMibTable(t.cast());
        }
    }

    pub fn leer(&mut self) -> Vec<Tarjeta> {
        if self.mirado.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            self.buscar();
            self.mirado = Some(Instant::now());
        }
        let t = self.antes.elapsed().as_secs_f64();
        self.antes = Instant::now();
        for (id, tarjeta, antes) in &mut self.v {
            unsafe {
                let mut f: MIB_IF_ROW2 = std::mem::zeroed();
                f.InterfaceLuid.Value = *id;
                if GetIfEntry2(&mut f) != 0 {
                    continue;
                }
                if let Some((b, s)) = *antes {
                    tarjeta.baja = f.InOctets.saturating_sub(b) as f64 / t;
                    tarjeta.sube = f.OutOctets.saturating_sub(s) as f64 / t;
                }
                *antes = Some((f.InOctets, f.OutOctets));
            }
        }
        self.v.iter().map(|x| x.1.clone()).collect()
    }
}

// ---------------------------------------------------------------- Contadores de Windows: gráfica y velocidad del procesador

struct Adaptador {
    h: u32,
    luid: LUID,
    nombre: String,
    segmentos: u32,
    motores: u32,
    npu: bool,
    controlador: String,
}

pub struct Contadores {
    consulta: PDH_HQUERY,
    motores: PDH_HCOUNTER,
    velocidad: PDH_HCOUNTER,
    graficas: Vec<Adaptador>,
    bloque: Vec<u64>,
}

// Los números que guarda son de Windows y valen en cualquier hilo.
unsafe impl Send for Contadores {}

#[derive(Default)]
pub struct Lectura {
    /// Tanto por ciento de la velocidad base.
    pub velocidad: f64,
    pub graficas: Vec<Grafica>,
    pub por_pid: HashMap<u32, f32>,
}

fn preguntar<T>(h: u32, tipo: i32, x: &mut T) -> bool {
    let q = D3DKMT_QUERYADAPTERINFO { hAdapter: h, Type: tipo, pPrivateDriverData: (x as *mut T).cast::<c_void>(), PrivateDriverDataSize: size_of::<T>() as u32 };
    unsafe { D3DKMTQueryAdapterInfo((&raw const q).cast_mut()) == 0 }
}

/// Versión y fecha del controlador de la gráfica o la NPU que se llama así.
fn controlador(nombre: &str) -> String {
    for clase in ["{4d36e968-e325-11ce-bfc1-08002be10318}", "{f01a9d53-3ff6-48d2-9f97-c8a7004be10c}"] {
        for i in 0..32 {
            let c = format!("SYSTEM\\CurrentControlSet\\Control\\Class\\{clase}\\{i:04}");
            let dato = |v: &str| registro_texto(HKEY_LOCAL_MACHINE, &c, v);
            if !nombre.is_empty() && dato("DriverDesc").is_some_and(|d| d == nombre) {
                return [dato("DriverVersion"), dato("DriverDate").map(|f| fecha(&f))].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            }
        }
    }
    String::new()
}

/// De `7-22-2026`, mes primero, a `2026-07-22`, que no se confunde en ningún idioma.
fn fecha(x: &str) -> String {
    match x.split('-').map(|n| n.parse::<u32>()).collect::<Result<Vec<_>, _>>().as_deref() {
        Ok([m, d, a]) => format!("{a}-{m:02}-{d:02}"),
        _ => x.into(),
    }
}

/// De `pid_123_luid_0x0_0xBB37_phys_0_eng_3_engtype_3D` saca el pid, la gráfica, el motor y su tipo.
fn partir(x: &str) -> Option<(u32, u32, u32, &str)> {
    let despues = |k: &str| x.find(k).map(|i| &x[i + k.len()..]);
    let hasta = |s: &str| s.split('_').next().unwrap_or("").to_string();
    let pid = hasta(despues("pid_")?).parse().ok()?;
    let luid = u32::from_str_radix(despues("luid_0x")?.split('_').nth(1)?.trim_start_matches("0x"), 16).ok()?;
    let motor = hasta(despues("_eng_")?).parse().ok()?;
    Some((pid, luid, motor, despues("engtype_")?))
}

fn motor(x: &str) -> &'static str {
    match x {
        "3D" => "3D",
        "Copy" => tr("Copia"),
        "VideoDecode" => tr("Ver vídeo"),
        "VideoEncode" => tr("Crear vídeo"),
        "VideoProcessing" => tr("Procesar vídeo"),
        x if x.starts_with("Compute") || x.starts_with("Cuda") => tr("Cálculo"),
        _ => tr("Otros"),
    }
}

impl Contadores {
    pub fn nuevos() -> Contadores {
        unsafe {
            let (mut consulta, mut motores, mut velocidad) = Default::default();
            PdhOpenQueryW(std::ptr::null(), 0, &mut consulta);
            PdhAddEnglishCounterW(consulta, ancha("\\GPU Engine(*)\\Utilization Percentage").as_ptr(), 0, &mut motores);
            PdhAddEnglishCounterW(consulta, ancha("\\Processor Information(_Total)\\% Processor Performance").as_ptr(), 0, &mut velocidad);
            PdhCollectQueryData(consulta);
            let mut lista: Vec<D3DKMT_ADAPTERINFO> = vec![std::mem::zeroed(); 16];
            let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: lista.as_mut_ptr() };
            let n = if D3DKMTEnumAdapters2(&mut e) == 0 { e.NumAdapters as usize } else { 0 };
            let graficas = lista[..n]
                .iter()
                .filter_map(|a| {
                    let mut tipo = 0u32;
                    // Bit 2: gráfica simulada por software, que siempre está y no interesa.
                    if preguntar(a.hAdapter, KMTQAITYPE_ADAPTERTYPE, &mut tipo) && tipo >> 2 & 1 == 1 {
                        return None;
                    }
                    let mut r: D3DKMT_ADAPTERREGISTRYINFO = std::mem::zeroed();
                    preguntar(a.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut r);
                    let mut s: D3DKMT_QUERYSTATISTICS = std::mem::zeroed();
                    s.Type = D3DKMT_QUERYSTATISTICS_ADAPTER;
                    s.AdapterLuid = a.AdapterLuid;
                    let (segmentos, motores) = if D3DKMTQueryStatistics(&s) == 0 { (s.QueryResult.AdapterInformation.NbSegments, s.QueryResult.AdapterInformation.NodeCount) } else { (0, 0) };
                    let nombre = texto(&r.AdapterString);
                    // Bit 11: solo calcula, no dibuja. Así se presentan las NPU.
                    Some(Adaptador { h: a.hAdapter, luid: a.AdapterLuid, controlador: controlador(&nombre), nombre, segmentos, motores, npu: tipo >> 11 & 1 == 1 })
                })
                .collect();
            Contadores { consulta, motores, velocidad, graficas, bloque: vec![] }
        }
    }

    pub fn leer(&mut self) -> Lectura {
        let mut l = Lectura::default();
        // (gráfica, motor) → tipo y uso; y lo mismo por proceso.
        let mut motores: HashMap<(u32, u32), (&'static str, f32)> = HashMap::new();
        let mut procesos: HashMap<(u32, u32, u32), f32> = HashMap::new();
        unsafe {
            PdhCollectQueryData(self.consulta);
            let mut x: PDH_FMT_COUNTERVALUE = std::mem::zeroed();
            if PdhGetFormattedCounterValue(self.velocidad, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, std::ptr::null_mut(), &mut x) == 0 {
                l.velocidad = x.Anonymous.doubleValue;
            }
            let (mut tam, mut n) = ((self.bloque.len() * 8) as u32, 0);
            let mut r = PdhGetFormattedCounterArrayW(self.motores, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, &mut tam, &mut n, self.bloque.as_mut_ptr().cast());
            if r == PDH_MORE_DATA {
                self.bloque.resize(tam as usize / 8 + 2048, 0);
                tam = (self.bloque.len() * 8) as u32;
                r = PdhGetFormattedCounterArrayW(self.motores, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100, &mut tam, &mut n, self.bloque.as_mut_ptr().cast());
            }
            if r == 0 {
                for i in std::slice::from_raw_parts(self.bloque.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(), n as usize) {
                    let v = i.FmtValue.Anonymous.doubleValue as f32;
                    if v <= 0.0 || i.FmtValue.CStatus > 1 {
                        continue;
                    }
                    let mut largo = 0;
                    while *i.szName.add(largo) != 0 {
                        largo += 1;
                    }
                    let nombre = String::from_utf16_lossy(std::slice::from_raw_parts(i.szName, largo));
                    if let Some((pid, luid, m, tipo)) = partir(&nombre) {
                        motores.entry((luid, m)).or_insert((motor(tipo), 0.0)).1 += v;
                        *procesos.entry((pid, luid, m)).or_default() += v;
                    }
                }
            }
            for ((pid, _, _), v) in procesos {
                let x = l.por_pid.entry(pid).or_default();
                *x = x.max(v.min(100.0));
            }
            for a in &self.graficas {
                let mut g = Grafica { nombre: a.nombre.clone(), npu: a.npu, controlador: a.controlador.clone(), vatios: super::nvidia::vatios(&a.nombre), ..Default::default() };
                for ((_, _), (tipo, v)) in motores.iter().filter(|x| x.0.0 == a.luid.LowPart) {
                    let v = v.min(100.0);
                    match g.motores.iter_mut().find(|m| m.0 == *tipo) {
                        Some(m) => m.1 = m.1.max(v),
                        None => g.motores.push((tipo, v)),
                    }
                    g.uso = g.uso.max(v);
                }
                let mut p: D3DKMT_ADAPTER_PERFDATA = std::mem::zeroed();
                if preguntar(a.h, KMTQAITYPE_ADAPTERPERFDATA, &mut p) {
                    g.grados = (10..1300).contains(&{ p.Temperature }).then_some(p.Temperature as f32 / 10.0);
                    g.gasto = (1..2000).contains(&{ p.Power }).then_some(p.Power as f32 / 10.0);
                    g.vueltas = (1..20_000).contains(&{ p.FanRPM }).then_some(p.FanRPM);
                }
                // La velocidad del motor que va más deprisa.
                let hz = (0..a.motores.min(64)).filter_map(|i| {
                    let mut n = D3DKMT_NODE_PERFDATA { NodeOrdinal: i, ..Default::default() };
                    preguntar(a.h, KMTQAITYPE_NODEPERFDATA, &mut n).then_some(n.Frequency)
                });
                g.mhz = hz.max().filter(|x| (1_000_000..10_000_000_000).contains(x)).map(|x| x as f32 / 1e6);
                for i in 0..a.segmentos {
                    let mut s: D3DKMT_QUERYSTATISTICS = std::mem::zeroed();
                    s.Type = D3DKMT_QUERYSTATISTICS_SEGMENT;
                    s.AdapterLuid = a.luid;
                    s.Anonymous.QuerySegment.SegmentId = i;
                    if D3DKMTQueryStatistics(&s) == 0 {
                        let x = s.QueryResult.SegmentInformation;
                        // La que toma prestada de la RAM no es suya.
                        if x.Aperture == 0 {
                            g.memoria += x.BytesResident;
                            g.memoria_total += x.CommitLimit;
                        } else {
                            g.prestada += x.BytesResident;
                            if x.CommitLimit < u64::MAX {
                                g.prestada_total = g.prestada_total.max(x.CommitLimit);
                            }
                        }
                    }
                }
                l.graficas.push(g);
            }
        }
        l
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_de_motor() {
        assert_eq!(partir("pid_123_luid_0x00000000_0x0000BB37_phys_0_eng_3_engtype_VideoDecode"), Some((123, 0xBB37, 3, "VideoDecode")));
        assert_eq!(partir("pid_x_luid_"), None);
        assert_eq!(motor("Compute_0"), "Cálculo");
    }

    #[test]
    fn fecha_del_controlador() {
        assert_eq!(fecha("7-2-2026"), "2026-07-02");
        assert_eq!(fecha("ayer"), "ayer");
    }

    #[test]
    #[ignore = "enseña lo que da cada gráfica de este equipo"]
    fn ver_graficas() {
        super::super::nvidia::MIRAN.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut c = Contadores::nuevos();
        std::thread::sleep(Duration::from_secs(1));
        for g in c.leer().graficas {
            println!("{} npu={} {:?} °C {:?} MHz {:?} W {:?} % {:?} rpm, {} / {}, prestada {} / {}, {}", g.nombre, g.npu, g.grados, g.mhz, g.vatios, g.gasto, g.vueltas, g.memoria, g.memoria_total, g.prestada, g.prestada_total, g.controlador);
        }
    }

    #[test]
    fn memoria_de_la_placa() {
        let mut m = vec![17u8, 0x22, 0, 0];
        m.resize(0x22, 0);
        m[0x0C] = 0;
        m[0x0D] = 0x20;
        (m[0x20], m[0x21]) = (0x80, 0x0C);
        let mut t = m.clone();
        t.extend(b"DIMM\0\0");
        m[0x0D] = 0;
        t.extend(m);
        t.extend([0, 0, 127, 4, 0, 0, 0, 0]);
        assert_eq!(modulos(&t), "3200 MT/s · 1 de 2 ranuras ocupadas");
        assert_eq!(modulos(&[17, 200, 0, 0, 0, 0]), "");
    }

    #[test]
    fn salud_de_los_discos() {
        let mut b = [0u8; 512];
        assert_eq!(Salud::de_nvme(&b), None, "todo a cero es que no contesta");
        (b[0], b[5], b[48], b[128], b[160]) = (2, 7, 10, 100, 3);
        assert_eq!(Salud::de_nvme(&b), Some(Salud { avisa: false, gastado: Some(7), escrito: Some(5_120_000), horas: Some(100), errores: Some(3) }), "caliente no es averiado");
        b[0] = 4;
        assert!(Salud::de_nvme(&b).unwrap().avisa);
        let mut t = [0u8; 512];
        (t[2], t[7]) = (5, 2);
        (t[14], t[19], t[20]) = (9, 1, 1);
        assert_eq!(Salud::de_sata(true, &t), Salud { avisa: true, gastado: None, escrito: None, horas: Some(257), errores: Some(2) });
        assert_eq!(Salud::de_sata(false, &[]), Salud::default());
    }

    #[test]
    #[ignore = "enseña lo que da cada disco de este equipo"]
    fn ver_salud() {
        for (n, bueno) in controladores() {
            println!("{n} {bueno} {:?}", abrir(&format!("\\\\.\\PhysicalDrive{n}")).filter(|_| bueno).map(|h| salud(&h)));
        }
    }

    #[test]
    fn cifras_con_sentido() {
        let m = Memoria::leer();
        assert!(m.libre < m.total && m.comprometida < m.limite);
        let f = Fijo::leer();
        assert!(f.nucleos > 0 && f.nucleos <= f.hilos && !f.cpu.is_empty());
        assert!(espacio("C:\\").1 > 0);
    }
}
