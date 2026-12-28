//! El hilo que mira el equipo a cada paso y deja una foto lista para dibujar, más la última hora de historia.

use crate::idiomas::{tr, trf};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::acciones::Quien;
use crate::ficha::{Fichas, aplicacion};
use crate::sistema::equipo::*;
use crate::sistema::grupos::{Nodo, agrupar, es_de_windows, guion, prestado};
use crate::sistema::nt::{self, Crudo, Mango, Rutas};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Tipo {
    Abierta,
    Fondo,
    Windows,
}

#[derive(Clone, Debug, Default)]
pub struct Uso {
    pub cpu: f32,
    pub memoria: u64,
    pub disco: f64,
    /// `None` si Windows no deja verla sin permiso.
    pub red: Option<f64>,
    pub gpu: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Proceso {
    pub pid: u32,
    pub padre: u32,
    pub creado: i64,
    pub nombre: String,
    pub ruta: String,
    /// Clave para pedir nombre e icono.
    pub ficha: String,
    pub uso: Uso,
    pub reservada: u64,
    pub hilos: u32,
    pub identificadores: u32,
    pub congelado: bool,
    /// Lleva rato pidiendo memoria sin devolverla.
    pub crece: bool,
    pub servicios: Vec<(String, String)>,
    /// Lo que ejecuta, si es un programa que ejecuta cosas de otros.
    pub guion: Option<String>,
}

impl Proceso {
    pub fn quien(&self) -> Quien {
        (self.pid, self.creado)
    }
}

#[derive(Clone, Debug)]
pub struct Ventana {
    pub v: isize,
    pub titulo: String,
    pub colgada: bool,
}

#[derive(Clone, Debug)]
pub struct Grupo {
    pub clave: String,
    pub nombre: String,
    pub ficha: String,
    pub tipo: Tipo,
    /// Posiciones dentro de `Foto::procesos`; el primero es el principal.
    pub procesos: Vec<usize>,
    pub ventanas: Vec<Ventana>,
    pub uso: Uso,
}

#[derive(Clone, Default)]
pub struct Foto {
    pub numero: u64,
    pub cpu: f32,
    pub nucleos: Vec<f32>,
    pub mhz: f32,
    /// Del procesador. `None` si no está encendida.
    pub grados: Option<Result<f32, crate::termico::Falta>>,
    pub memoria: Memoria,
    pub discos: Vec<Disco>,
    pub tarjetas: Vec<Tarjeta>,
    pub graficas: Vec<Grafica>,
    pub procesos: Vec<Proceso>,
    pub grupos: Vec<Grupo>,
    pub coste: Duration,
}

/// Las cinco medidas de siempre, en este orden.
pub const MEDIDAS: [&str; 5] = ["Procesador", "Memoria", "Disco", "Red", "Gráfica"];

#[derive(Clone)]
pub struct Punto {
    pub hora: SystemTime,
    /// Tantos por ciento, salvo la red, en bytes por segundo.
    pub v: [f32; 5],
    pub nucleos: Box<[f32]>,
    pub discos: Box<[[f32; 3]]>,
    pub tarjetas: Box<[[f32; 2]]>,
    pub graficas: Box<[[f32; 2]]>,
    /// Los que más gastaban: nombre, clave del icono y uso (la memoria en bytes).
    pub destacan: Vec<(Arc<str>, Arc<str>, [f32; 5])>,
}

impl Default for Punto {
    fn default() -> Self {
        Punto { hora: SystemTime::UNIX_EPOCH, v: [0.0; 5], nucleos: [].into(), discos: [].into(), tarjetas: [].into(), graficas: [].into(), destacan: vec![] }
    }
}

const UNA_HORA: Duration = Duration::from_secs(3600);

pub struct Muestreo {
    foto: Mutex<Arc<Foto>>,
    pub historia: Mutex<VecDeque<Arc<Punto>>>,
    pub fijo: Fijo,
    pub fichas: Fichas,
    /// Milisegundos entre fotos. Cero, en pausa.
    pub ritmo: AtomicU32,
    pub oculta: AtomicBool,
    /// Si se va apuntando en disco un resumen de cada minuto.
    pub guardar: AtomicBool,
    ya: SyncSender<()>,
}

impl Muestreo {
    pub fn arrancar(ritmo: u32, guardar: bool, avisar: impl Fn() + Send + Clone + 'static) -> Arc<Muestreo> {
        let (ya, despierta) = sync_channel(1);
        let m = Arc::new(Muestreo { foto: Default::default(), historia: Default::default(), fijo: Fijo::leer(), fichas: Fichas::nuevas(avisar.clone()), ritmo: ritmo.into(), oculta: false.into(), guardar: guardar.into(), ya });
        let x = Arc::downgrade(&m);
        std::thread::Builder::new().name("muestreo".into()).spawn(move || correr(x, despierta, avisar)).unwrap();
        m
    }

    pub fn foto(&self) -> Arc<Foto> {
        self.foto.lock().unwrap().clone()
    }

    /// Mira otra vez sin esperar al siguiente turno.
    pub fn ahora(&self) {
        let _ = self.ya.try_send(());
    }
}

fn correr(m: std::sync::Weak<Muestreo>, despierta: Receiver<()>, avisar: impl Fn()) {
    let mut o = Ojo::nuevo();
    let mut apunte = crate::historial::Apunte::nuevo();
    let mut vigia = crate::reglas::Vigia::nuevo();
    // Lo de antes de abrir la ventana también cuenta.
    if let Some(x) = m.upgrade().filter(|x| x.guardar.load(Relaxed)) {
        *x.historia.lock().unwrap() = crate::historial::leer(3600).into();
    }
    loop {
        let Some(x) = m.upgrade() else { return };
        let t = Instant::now();
        let mut f = o.mirar(&x.fichas);
        f.coste = t.elapsed();
        vigia.repasar(&f.procesos);
        if f.numero > 0 {
            let p = Arc::new(punto(&f));
            if x.guardar.load(Relaxed) { apunte.anotar(&p) } else { apunte.soltar() }
            let mut h = x.historia.lock().unwrap();
            h.push_back(p);
            while h.front().is_some_and(|p| p.hora.elapsed().unwrap_or_default() > UNA_HORA) {
                h.pop_front();
            }
            drop(h);
            *x.foto.lock().unwrap() = Arc::new(f);
        }
        let oculta = x.oculta.load(Relaxed);
        if !oculta {
            avisar();
        }
        // La primera foto solo sirve para tener con qué comparar: la segunda va enseguida. Escondida, sin prisa.
        let espera = match (o.numero, x.ritmo.load(Relaxed)) {
            (1, _) => 120,
            (_, 0) => u64::MAX / 2,
            (_, r) if oculta => r.max(5000) as u64,
            (_, r) => r as u64,
        };
        drop(x);
        let _ = despierta.recv_timeout(Duration::from_millis(espera).min(Duration::from_secs(1 << 30)).saturating_sub(t.elapsed()));
    }
}

/// Los cuatro que más gastan de cada medida.
pub fn destacados(usos: &[[f32; 5]]) -> Vec<usize> {
    let mut elegidos: Vec<usize> = vec![];
    for i in 0..5 {
        let mut v: Vec<(usize, f32)> = usos.iter().enumerate().map(|(n, u)| (n, u[i])).filter(|x| x.1 > 0.05).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (n, _) in v.into_iter().take(4) {
            if !elegidos.contains(&n) {
                elegidos.push(n);
            }
        }
    }
    elegidos
}

fn punto(f: &Foto) -> Punto {
    let como = |u: &Uso| [u.cpu, u.memoria as f32, u.disco as f32, u.red.unwrap_or(0.0) as f32, u.gpu];
    let elegidos = destacados(&f.grupos.iter().map(|g| como(&g.uso)).collect::<Vec<_>>());
    let disco = f.discos.iter().map(|d| d.activo).fold(0.0, f32::max);
    let red = f.tarjetas.iter().map(|t| t.baja + t.sube).sum::<f64>() as f32;
    let gpu = f.graficas.iter().filter(|g| !g.npu).map(|g| g.uso).fold(0.0, f32::max);
    Punto {
        hora: SystemTime::now(),
        v: [f.cpu, f.memoria.usada() as f32 / f.memoria.total.max(1) as f32 * 100.0, disco, red, gpu],
        nucleos: f.nucleos.clone().into(),
        discos: f.discos.iter().map(|d| [d.activo, d.lee as f32, d.escribe as f32]).collect(),
        tarjetas: f.tarjetas.iter().map(|t| [t.baja as f32, t.sube as f32]).collect(),
        graficas: f.graficas.iter().map(|g| [g.uso, if g.npu { g.prestada } else { g.memoria } as f32]).collect(),
        destacan: elegidos.into_iter().map(|n| (f.grupos[n].nombre.as_str().into(), f.grupos[n].ficha.as_str().into(), como(&f.grupos[n].uso))).collect(),
    }
}

struct Conocido {
    ruta: String,
    ficha: String,
    se_deja: bool,
    guion: Option<String>,
    antes: Option<(u64, u64, Option<u64>)>,
    /// Memoria reservada, una vez por minuto durante la última media hora.
    memorias: (Option<Instant>, VecDeque<u64>),
    crece: bool,
}

/// Media hora subiendo sin parar, y bastante. No prueba que sea un fallo: también puede estar trabajando.
fn no_para_de_crecer(v: &VecDeque<u64>) -> bool {
    if v.len() < 30 {
        return false;
    }
    let trozo = v.len() / 6;
    let medias: Vec<u64> = (0..6).map(|i| v.range(i * trozo..(i + 1) * trozo).sum::<u64>() / trozo as u64).collect();
    medias.windows(2).all(|m| m[1] > m[0] + m[0] / 50) && medias[5] > medias[0] + (300 << 20) && medias[5] > medias[0] / 2 * 3
}

struct Ojo {
    numero: u64,
    bloque: Vec<u64>,
    rutas: Rutas,
    conocidos: HashMap<Quien, Conocido>,
    nucleos: Vec<(u64, u64)>,
    antes: Instant,
    servicios: (HashMap<u32, Vec<(String, String)>>, Instant),
    discos: Discos,
    red: Red,
    grados: Option<Result<f32, crate::termico::Falta>>,
    termometro: Receiver<Option<Result<f32, crate::termico::Falta>>>,
    /// Windows tarda medio segundo en prepararlos: mientras, se enseña lo demás.
    contadores: Result<Contadores, Receiver<Contadores>>,
    base: f32,
}

impl Ojo {
    fn nuevo() -> Ojo {
        let (listo, contadores) = sync_channel(1);
        std::thread::spawn(move || _ = listo.send(Contadores::nuevos()));
        Ojo { numero: 0, bloque: vec![], rutas: Rutas::nuevas(), conocidos: HashMap::new(), nucleos: vec![], antes: Instant::now(), servicios: (nt::servicios_por_pid(), Instant::now()), discos: Discos::nuevos(), red: Red::nueva(), grados: None, termometro: crate::temperatura::vigilar(), contadores: Err(contadores), base: Fijo::leer().base_mhz as f32 }
    }

    fn mirar(&mut self, fichas: &Fichas) -> Foto {
        let crudos = nt::procesos(&mut self.bloque);
        let segundos = self.antes.elapsed().as_secs_f64().max(0.001);
        self.antes = Instant::now();
        let nucleos = nt::nucleos();
        let cuanto = |a: &(u64, u64), b: &(u64, u64)| {
            let total = b.1.saturating_sub(a.1).max(1) as f32;
            (100.0 - b.0.saturating_sub(a.0) as f32 / total * 100.0).clamp(0.0, 100.0)
        };
        let por_nucleo: Vec<f32> = self.nucleos.iter().zip(&nucleos).map(|(a, b)| cuanto(a, b)).collect();
        let cpu = por_nucleo.iter().sum::<f32>() / por_nucleo.len().max(1) as f32;
        let hilos = nucleos.len().max(1) as f64;
        self.nucleos = nucleos;
        if let Err(r) = &self.contadores
            && let Ok(c) = r.try_recv()
        {
            self.contadores = Ok(c);
        }
        let contadores = self.contadores.as_mut().map_or_else(|_| Lectura { velocidad: 100.0, ..Default::default() }, |c| c.leer());

        if self.servicios.1.elapsed() > Duration::from_secs(10) {
            self.servicios = (nt::servicios_por_pid(), Instant::now());
        }
        let vivos: HashSet<Quien> = crudos.iter().map(|c| (c.pid, c.creado)).collect();
        self.conocidos.retain(|q, _| vivos.contains(q));
        let procesos: Vec<Proceso> = crudos.into_iter().filter(|c| c.pid != 0).map(|c| self.proceso(c, segundos, hilos, &contadores.por_pid)).collect();
        let grupos = juntar(&procesos, ventanas(), fichas);
        self.grados = self.termometro.try_iter().last().unwrap_or(self.grados);
        let f = Foto {
            numero: self.numero,
            cpu,
            grados: self.grados,
            nucleos: por_nucleo,
            mhz: self.base * contadores.velocidad as f32 / 100.0,
            memoria: Memoria::leer(),
            discos: self.discos.leer(),
            tarjetas: self.red.leer(),
            graficas: contadores.graficas,
            procesos,
            grupos,
            coste: Duration::ZERO,
        };
        self.numero += 1;
        f
    }

    fn proceso(&mut self, c: Crudo, segundos: f64, hilos: f64, gpu: &HashMap<u32, f32>) -> Proceso {
        let rutas = &self.rutas;
        let k = self.conocidos.entry((c.pid, c.creado)).or_insert_with(|| {
            let ruta = rutas.de(c.pid).filter(|r| r.contains('\\')).unwrap_or_default();
            // Las de la Tienda guardan el nombre y el icono aparte.
            let m = ruta.to_lowercase();
            let app = if m.contains("\\windowsapps\\") || m.contains("\\systemapps\\") { aplicacion(c.pid) } else { None };
            Conocido { ficha: app.map_or_else(|| ruta.clone(), |a| format!("app:{a}")), ruta, se_deja: true, guion: if prestado(&c.nombre) { nt::orden(c.pid).and_then(|o| guion(&o)) } else { None }, antes: None, memorias: Default::default(), crece: false }
        });
        let red = if k.se_deja { Mango::proceso(c.pid, PROCESS_QUERY_LIMITED_INFORMATION).and_then(|h| nt::red(&h)) } else { None };
        k.se_deja &= red.is_some();
        let es = c.leido + c.escrito;
        let (a_cpu, a_es, a_red) = k.antes.unwrap_or(if self.numero == 0 { (c.cpu, es, red) } else { (0, 0, Some(0)) });
        k.antes = Some((c.cpu, es, red));
        if k.memorias.0.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) {
            k.memorias.0 = Some(Instant::now());
            k.memorias.1.push_back(c.reservada);
            if k.memorias.1.len() > 30 {
                k.memorias.1.pop_front();
            }
            k.crece = no_para_de_crecer(&k.memorias.1);
        }
        let uso = Uso {
            cpu: (c.cpu.saturating_sub(a_cpu) as f64 / 1e5 / segundos / hilos).min(100.0) as f32,
            memoria: c.memoria,
            disco: es.saturating_sub(a_es) as f64 / segundos,
            red: red.map(|r| r.saturating_sub(a_red.unwrap_or(r)) as f64 / segundos),
            gpu: gpu.get(&c.pid).copied().unwrap_or(0.0),
        };
        let servicios = self.servicios.0.get(&c.pid).cloned().unwrap_or_default();
        Proceso { pid: c.pid, padre: c.padre, creado: c.creado, nombre: c.nombre, ruta: k.ruta.clone(), ficha: k.ficha.clone(), uso, reservada: c.reservada, hilos: c.hilos, identificadores: c.identificadores, congelado: c.suspendido, crece: k.crece, servicios, guion: k.guion.clone() }
    }
}

fn nombre_de(p: &Proceso, fichas: &Fichas) -> String {
    let claro = match p.nombre.as_str() {
        "System" => tr("Núcleo de Windows"),
        "Registry" => tr("Registro de Windows"),
        "Memory Compression" => tr("Memoria comprimida"),
        "Secure System" => tr("Sistema seguro"),
        _ => "",
    };
    if !claro.is_empty() {
        return claro.into();
    }
    if p.nombre.eq_ignore_ascii_case("svchost.exe") && !p.servicios.is_empty() {
        let n = &p.servicios[0].1;
        let n = if n.starts_with("Servicio") { n.clone() } else { trf("Servicio: {}", &[&n]) };
        return format!("{n}{}", if p.servicios.len() > 1 { trf(" y {} más", &[&(p.servicios.len() - 1)]) } else { String::new() });
    }
    let sin = p.nombre.strip_suffix(".exe").or_else(|| p.nombre.strip_suffix(".EXE")).unwrap_or(&p.nombre);
    let n = fichas.de(&p.ficha).map(|f| f.nombre.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| sin.into());
    p.guion.as_ref().map_or(n.clone(), |g| format!("{n} · {g}"))
}

fn juntar(procesos: &[Proceso], ventanas: Vec<(u32, Ventana)>, fichas: &Fichas) -> Vec<Grupo> {
    let nodos: Vec<Nodo> = procesos.iter().map(|p| Nodo { pid: p.pid, padre: p.padre, creado: p.creado, nombre: &p.nombre, ruta: &p.ruta }).collect();
    let claves = agrupar(&nodos);
    let mut grupos: Vec<Grupo> = vec![];
    let mut donde: HashMap<&str, usize> = HashMap::new();
    for (i, k) in claves.iter().enumerate() {
        let g = *donde.entry(k).or_insert_with(|| {
            grupos.push(Grupo { clave: k.clone(), nombre: String::new(), ficha: String::new(), tipo: Tipo::Fondo, procesos: vec![], ventanas: vec![], uso: Uso::default() });
            grupos.len() - 1
        });
        let (g, u) = (&mut grupos[g], &procesos[i].uso);
        g.procesos.push(i);
        g.uso.cpu += u.cpu;
        g.uso.memoria += u.memoria;
        g.uso.disco += u.disco;
        g.uso.gpu = (g.uso.gpu + u.gpu).min(100.0);
        if let Some(r) = u.red {
            *g.uso.red.get_or_insert(0.0) += r;
        }
    }
    let grupo_de: HashMap<u32, usize> = procesos.iter().zip(&claves).map(|(p, k)| (p.pid, donde[k.as_str()])).collect();
    for (pid, v) in ventanas {
        if let Some(g) = grupo_de.get(&pid) {
            grupos[*g].ventanas.push(v);
        }
    }
    for g in &mut grupos {
        // El principal es el del programa que da nombre al grupo y, de esos, el más antiguo.
        g.procesos.sort_by_key(|i| (!procesos[*i].ruta.eq_ignore_ascii_case(&g.clave), procesos[*i].creado));
        let p = &procesos[g.procesos[0]];
        g.nombre = nombre_de(p, fichas);
        g.ficha = p.ficha.clone();
        g.tipo = match () {
            _ if !g.ventanas.is_empty() => Tipo::Abierta,
            _ if p.ruta.is_empty() || es_de_windows(&p.ruta) => Tipo::Windows,
            _ => Tipo::Fondo,
        };
    }
    grupos
}

unsafe extern "system" fn una(v: HWND, l: isize) -> i32 {
    unsafe {
        let lista = &mut *(l as *mut Vec<(u32, Ventana)>);
        let estilo = GetWindowLongPtrW(v, GWL_EXSTYLE) as u32;
        if IsWindowVisible(v) == 0 || !GetWindow(v, GW_OWNER).is_null() || estilo & WS_EX_TOOLWINDOW != 0 {
            return 1;
        }
        let mut tapada = 0u32;
        DwmGetWindowAttribute(v, DWMWA_CLOAKED as u32, (&raw mut tapada).cast(), 4);
        let mut b = [0u16; 256];
        // No pregunta al programa, así que no se atasca si está colgado.
        let n = InternalGetWindowText(v, b.as_mut_ptr(), 256).max(0) as usize;
        // 2: la ha tapado Windows porque está en otro escritorio. Sigue siendo una ventana abierta.
        if n == 0 || tapada & !2 != 0 {
            return 1;
        }
        // «Ghost» es la copia que pone Windows encima de una ventana colgada: no es de quien parece.
        let mut c = [0u16; 32];
        let k = GetClassNameW(v, c.as_mut_ptr(), 32).max(0) as usize;
        if ["Progman", "Shell_TrayWnd", "WorkerW", "Ghost"].contains(&String::from_utf16_lossy(&c[..k]).as_str()) {
            return 1;
        }
        lista.push((crate::herramientas::duena(v), Ventana { v: v as isize, titulo: String::from_utf16_lossy(&b[..n]), colgada: IsHungAppWindow(v) != 0 }));
    }
    1
}

fn ventanas() -> Vec<(u32, Ventana)> {
    let mut v = vec![];
    unsafe { EnumWindows(Some(una), (&raw mut v) as isize) };
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn memoria_que_no_para() {
        const MB: u64 = 1 << 20;
        let v = |f: &dyn Fn(u64) -> u64| (0..30).map(f).collect::<VecDeque<_>>();
        assert!(no_para_de_crecer(&v(&|i| (200 + i * 20) * MB)));
        assert!(!no_para_de_crecer(&v(&|_| 900 * MB)), "quieta");
        assert!(!no_para_de_crecer(&v(&|i| if i < 5 { 100 * MB } else { 900 * MB })), "un salto y ya");
        assert!(!no_para_de_crecer(&v(&|i| (200 + i % 10 * 90) * MB)), "sube y baja");
        assert!(!no_para_de_crecer(&v(&|i| (10 + i) * MB)), "poca cosa");
        assert!(!no_para_de_crecer(&(0..10).map(|i| i * 500 * MB).collect()), "aún es pronto");
    }

    /// Gasta un hilo entero durante un rato y mira si sale en la foto.
    #[test]
    fn se_ve_lo_que_gasta() {
        let m = Muestreo::arrancar(300, false, || {});
        let fin = Instant::now() + Duration::from_secs(3);
        let t = std::thread::spawn(move || while Instant::now() < fin { std::hint::spin_loop() });
        std::thread::sleep(Duration::from_millis(1700));
        let f = m.foto();
        let p = f.procesos.iter().find(|p| p.pid == std::process::id()).unwrap();
        let un_hilo = 100.0 / f.nucleos.len() as f32;
        assert!(p.uso.cpu > un_hilo * 0.6, "{} de {un_hilo}", p.uso.cpu);
        assert!(p.uso.red.is_some() && f.cpu > 0.0 && f.memoria.total > 0 && f.mhz > 100.0);
        assert!(f.grupos.iter().map(|g| g.procesos.len()).sum::<usize>() == f.procesos.len());
        t.join().unwrap();
        assert!(!f.discos.is_empty() && m.historia.lock().unwrap().len() > 2);
    }
}
