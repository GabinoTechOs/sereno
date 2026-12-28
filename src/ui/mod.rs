//! La ventana.

mod abrir;
mod bienvenida;
mod detalle;
mod estilo;
mod farol;
mod graficas;
mod historial;
mod listas;
mod mapa;
mod medir;
mod programas;
mod reglas;
mod rendimiento;
mod resumen;
mod termometro;
mod util;

use crate::traidos::Traido;
use crate::idiomas::{tr, trf};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::*;

use crate::acciones::{self, Fallo, Quien, Receta, Riesgo};
use crate::ajustes::Ajustes;
use crate::diagnostico::{Contexto, Hallazgo, Ir, VENTANA, diagnosticar};
use crate::muestreo::{Foto, Grupo, Muestreo, Punto};
use crate::{TITULO, inicio, servicios};
use estilo::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pagina {
    Resumen,
    Programas,
    Rendimiento,
    Historial,
    Herramientas,
    Inicio,
    Servicios,
    Mejoras,
    Ajustes,
}

const PAGINAS: [(Pagina, &str, &str); 9] = [
    (Pagina::Resumen, "\u{E80F}", "Resumen"),
    (Pagina::Programas, "\u{E71D}", "Programas"),
    (Pagina::Rendimiento, "\u{E9D9}", "Rendimiento"),
    (Pagina::Historial, "\u{E81C}", "Qué ha pasado"),
    (Pagina::Herramientas, "\u{E90F}", "Quién usa…"),
    (Pagina::Inicio, "\u{E7E8}", "Al encender"),
    (Pagina::Servicios, "\u{E912}", "Servicios"),
    (Pagina::Mejoras, "\u{E945}", "Mejoras"),
    (Pagina::Ajustes, "\u{E713}", "Ajustes"),
];

/// Las que hay en esta edición.
fn paginas() -> impl Iterator<Item = (Pagina, &'static str, &'static str)> {
    PAGINAS.into_iter().filter(|p| p.0 != Pagina::Mejoras || !crate::tienda::es())
}

#[cfg(test)]
pub fn textos() -> impl Iterator<Item = &'static str> {
    PAGINAS.iter().map(|p| p.2).chain(graficas::TRAMOS.iter().map(|t| t.0)).chain(acciones::PRIORIDADES.iter().map(|p| p.1))
}

/// Algo que se hace fuera del hilo de la ventana.
#[derive(Clone, Debug)]
pub enum Orden {
    Cerrar { nombre: String, ventanas: Vec<isize>, procesos: Vec<Quien>, sueltos: Vec<Quien> },
    Finalizar { nombre: String, procesos: Vec<Quien> },
    Reiniciar { nombre: String, receta: Receta, ventanas: Vec<isize>, procesos: Vec<Quien> },
    Congelar { nombre: String, procesos: Vec<Quien>, si: bool },
    Calmar { nombre: String, procesos: Vec<Quien>, si: bool },
    Priorizar { nombre: String, quien: Quien, cual: u32 },
    Repartir { nombre: String, quien: Quien, nucleos: u64 },
    Servicio { nombre: String, id: String, que: &'static str },
    Inicio { nombre: String, sitio: inicio::Sitio, id: String, si: bool },
    Tarea { nombre: String, ruta: String, si: bool },
    /// Conexiones con otro equipo.
    Cortar { nombre: String, cuales: Vec<[u32; 4]> },
    Ubicacion(String),
    Mejora { nombre: &'static str, id: &'static str, si: bool },
    /// Todas las de un grupo.
    Mejoras(&'static str),
    DeshacerMejoras,
    Quitar(Traido),
    Volver(Traido),
    BorrarHistorial,
    Abrir { que: String, permiso: bool },
    PonerTermometro,
    /// Si también se quita PawnIO.
    QuitarTermometro(bool),
}

impl Orden {
    fn hacer(&self) -> Result<String, Fallo> {
        let todos = |v: &[Quien], f: &dyn Fn(Quien) -> Result<(), Fallo>| {
            let r: Vec<_> = v.iter().map(|q| f(*q)).collect();
            if r.iter().any(|r| r.is_ok()) { Ok(()) } else { r.into_iter().next().unwrap_or(Err(Fallo::YaNoEsta)) }
        };
        match self {
            Orden::Cerrar { nombre, ventanas, sueltos, .. } => {
                if acciones::cerrar(ventanas, Duration::from_secs(6)) {
                    acciones::finalizar_todos(sueltos)?;
                    Ok(trf("{} se ha cerrado.", &[&nombre]))
                } else {
                    Err(Fallo::Otro(trf("{} sigue abierto. Mira si te pregunta si guardar.", &[&nombre])))
                }
            }
            Orden::Finalizar { nombre, procesos } => acciones::finalizar_todos(procesos).map(|_| trf("{} se ha cerrado.", &[&nombre])),
            Orden::Reiniciar { nombre, receta, ventanas, procesos } => acciones::reiniciar(receta, ventanas, procesos, Duration::from_secs(20)).map(|_| trf("{} se está abriendo de nuevo.", &[&nombre])),
            Orden::Congelar { nombre, procesos, si } => todos(procesos, &|q| acciones::congelar(q, *si)).map(|_| if *si { trf("{} está en pausa. No gasta procesador hasta que lo reanudes.", &[&nombre]) } else { trf("{} sigue por donde iba.", &[&nombre]) }),
            Orden::Calmar { nombre, procesos, si } => todos(procesos, &|q| acciones::calmar(q, *si)).map(|_| if *si { trf("{} solo usará lo que les sobre a los demás.", &[&nombre]) } else { trf("{} vuelve a ir a su ritmo.", &[&nombre]) }),
            Orden::Priorizar { nombre, quien, cual } => acciones::priorizar(*quien, *cual).map(|_| trf("{}: hecho.", &[&nombre])),
            Orden::Repartir { nombre, quien, nucleos } => acciones::repartir(*quien, *nucleos).map(|_| trf("{}: hecho.", &[&nombre])),
            Orden::Servicio { nombre, id, que } => match *que {
                "iniciar" => servicios::iniciar(id),
                "parar" => servicios::parar(id),
                _ => servicios::reiniciar(id),
            }
            .map(|_| trf("{}: hecho.", &[&nombre])),
            Orden::Inicio { nombre, sitio, id, si } => inicio::cambiar(*sitio, id, *si).map(|_| if *si { trf("{} se abrirá al encender el PC.", &[nombre]) } else { trf("{} ya no se abrirá al encender el PC.", &[nombre]) }),
            Orden::Tarea { nombre, ruta, si } => crate::tareas::cambiar(ruta, *si).map(|_| trf("{}: hecho.", &[nombre])),
            Orden::Cortar { nombre, cuales } => crate::herramientas::cortar(cuales).map(|_| trf("Conexión de {} cortada. Puede volver a abrirla.", &[nombre])),
            Orden::Mejora { nombre, id, si } => crate::mejoras::cambiar(id, *si).map(|_| if *si { trf("Hecho: {}.", &[&nombre]) } else { tr("Como estaba antes.").into() }),
            Orden::Mejoras(g) => crate::mejoras::encender(g).map(|_| trf("Hecho: {}.", &[&tr(g)])),
            Orden::DeshacerMejoras => crate::mejoras::deshacer().map(|_| tr("Todo como estaba antes de que yo lo tocara.").into()),
            Orden::Quitar(t) => crate::traidos::quitar(t).map(|_| trf("{} ya no está.", &[&t.nombre])),
            Orden::Volver(t) => crate::traidos::volver(t).map(|_| String::new()),
            Orden::BorrarHistorial => crate::historial::borrar().map(|_| tr("Historial borrado.").into()).map_err(|e| Fallo::Otro(e.to_string())),
            // Piden permiso ellas: la explicación ya se ha dado.
            Orden::PonerTermometro | Orden::QuitarTermometro(_) => {
                let r = if let Orden::QuitarTermometro(todo) = self { crate::temperatura::apagar(*todo) } else { crate::temperatura::encender() };
                r.or_else(|f| if f == Fallo::Reiniciar { Ok(f.to_string()) } else { Err(f) })
            }
            // Si pide permiso, lo pregunta Windows para ese programa.
            Orden::Abrir { que, permiso } => acciones::abrir_escrito(que, *permiso).map(|_| String::new()),
            Orden::Ubicacion(r) => acciones::ubicacion(r).map(|_| String::new()),
        }
    }

    fn puede_pedir_permiso(&self) -> bool {
        !crate::tienda::es() && (matches!(self, Orden::Mejora { .. } | Orden::Mejoras(_) | Orden::DeshacerMejoras) || self.con_permiso().is_some())
    }

    fn hacer_con_permiso(&self) -> Result<(), Fallo> {
        match self {
            // Estas apuntan antes cómo estaba.
            Orden::Mejora { id, si, .. } => crate::mejoras::cambiar_con_permiso(id, *si),
            Orden::Mejoras(g) => crate::mejoras::encender_con_permiso(g),
            Orden::DeshacerMejoras => crate::mejoras::deshacer_con_permiso(),
            o => acciones::con_permiso(&o.con_permiso().unwrap_or_default().iter().map(|x| x.as_str()).collect::<Vec<_>>()),
        }
    }

    /// La misma orden para la copia con permiso de administrador, si tiene sentido pedirlo.
    fn con_permiso(&self) -> Option<Vec<String>> {
        match self {
            Orden::Cerrar { procesos, .. } | Orden::Finalizar { procesos, .. } => Some(std::iter::once("finalizar".into()).chain(procesos.iter().map(|q| format!("{}:{}", q.0, q.1))).collect()),
            Orden::Priorizar { quien: q, cual, .. } => Some(vec!["priorizar".into(), cual.to_string(), format!("{}:{}", q.0, q.1)]),
            Orden::Repartir { quien: q, nucleos, .. } => Some(vec!["repartir".into(), nucleos.to_string(), format!("{}:{}", q.0, q.1)]),
            Orden::Servicio { id, que, .. } => Some(vec!["servicio".into(), que.to_string(), id.clone()]),
            Orden::Inicio { sitio, id, si, .. } => Some(vec!["inicio".into(), sitio.clave().into(), if *si { "si" } else { "no" }.into(), id.clone()]),
            Orden::Tarea { ruta, si, .. } => Some(vec!["tarea".into(), if *si { "si" } else { "no" }.into(), ruta.clone()]),
            Orden::Cortar { cuales, .. } => Some(std::iter::once("cortar".into()).chain(cuales.iter().flatten().map(|x| x.to_string())).collect()),
            _ => None,
        }
    }
}

pub enum Respuesta {
    Hecho(String),
    Mal(Orden, Fallo),
    Entradas(Vec<inicio::Entrada>),
    Servicios(Vec<servicios::Servicio>),
    Archivo(String, Result<(Vec<Quien>, bool), Fallo>),
    Puertos(Vec<crate::herramientas::Puerto>),
    Conexiones(Vec<crate::herramientas::Conexion>),
    Tareas(Vec<crate::tareas::Tarea>),
    Traidos(Vec<Traido>),
    Instalador(Result<(), String>),
    /// Si la búsqueda la ha pedido el usuario, y lo que hay.
    Version(bool, Result<Option<crate::version::Nueva>, String>),
    Detalle(Quien, crate::sistema::detalle::Detalle),
    Firma(String, Option<crate::sistema::detalle::Firma>),
    Historial(u64, Arc<Vec<Arc<Punto>>>),
}

enum Dialogo {
    /// Título, explicación, texto del botón, orden y si se pierde algo.
    Seguro { titulo: String, texto: String, boton: String, orden: Orden },
    /// Una app con ventana: cerrar bien o a la fuerza.
    Cierre { nombre: String, aviso: Option<&'static str>, ventanas: Vec<isize>, procesos: Vec<Quien>, sueltos: Vec<Quien> },
    Permiso(Orden),
    Vital { nombre: String, texto: &'static str },
}

pub struct App {
    m: Arc<Muestreo>,
    aj: Ajustes,
    foto: Arc<Foto>,
    /// Cuándo llegó esa foto.
    vista: Instant,
    pagina: Pagina,
    iconos: HashMap<String, Option<TextureHandle>>,
    tx: Sender<Respuesta>,
    rx: Receiver<Respuesta>,
    dialogo: Option<Dialogo>,
    avisos: Vec<(String, bool, Instant, Option<Orden>)>,
    hallazgos: Vec<Hallazgo>,
    contexto: (Contexto, Option<Instant>),
    ocupado: usize,
    d: Option<detalle::Estado>,
    p: programas::Estado,
    r: rendimiento::Estado,
    h: historial::Estado,
    u: util::Estado,
    l: listas::Estado,
    delante: u8,
    /// Por qué paso va la bienvenida.
    bienvenida: Option<u8>,
    /// Las reglas, y la que se está cambiando.
    reglas: Vec<crate::reglas::Regla>,
    regla: Option<crate::reglas::Regla>,
    termometro: Option<termometro::Pregunta>,
    termometro_ocupado: bool,
    nuevo: Option<abrir::Nuevo>,
    /// La última búsqueda de versiones, y si hay algo en marcha.
    version: Option<Result<Option<crate::version::Nueva>, String>>,
    buscando: bool,
    medida: Option<medir::Medida>,
    /// Al medir se cambian ajustes que no son del usuario: no se guardan.
    midiendo: bool,
}

impl App {
    pub fn nueva(cc: &eframe::CreationContext, aj: Ajustes, delante: bool, pagina: Option<Pagina>, medir: Option<String>) -> App {
        vestir(&cc.egui_ctx);
        poner_tema(&cc.egui_ctx, aj.tema);
        let ctx = cc.egui_ctx.clone();
        let m = Muestreo::arrancar(aj.ritmo, aj.historial && medir.is_none(), move || ctx.request_repaint());
        let (tx, rx) = channel();
        let bienvenida = (!aj.bienvenida && pagina.is_none() && medir.is_none()).then_some(0);
        let mut a = App { bienvenida, reglas: crate::reglas::leer(), regla: None, termometro: None, termometro_ocupado: false, nuevo: None, version: None, buscando: false, m, aj, foto: Default::default(), vista: Instant::now(), pagina: pagina.filter(|p| *p != Pagina::Mejoras || !crate::tienda::es()).unwrap_or(Pagina::Resumen), iconos: HashMap::new(), tx, rx, dialogo: None, avisos: vec![], hallazgos: vec![], contexto: Default::default(), ocupado: 0, d: None, p: Default::default(), r: Default::default(), h: Default::default(), u: Default::default(), l: Default::default(), delante: if delante { 3 } else { 0 }, midiendo: medir.is_some(), medida: medir.map(medir::Medida::nueva) };
        a.pedir_listas(&cc.egui_ctx);
        std::thread::spawn(crate::version::limpiar);
        if a.aj.versiones && !crate::tienda::es() && !a.midiendo && ahora().saturating_sub(a.aj.mirado) > 24 * 3600 {
            a.buscar_version(&cc.egui_ctx, false);
        }
        a
    }

    fn buscar_version(&mut self, ctx: &Context, pedida: bool) {
        self.buscando = true;
        self.aj.mirado = ahora();
        let _ = self.aj.guardar();
        self.en_segundo_plano(ctx, move || Respuesta::Version(pedida, crate::version::buscar()));
    }

    fn en_segundo_plano(&mut self, ctx: &Context, f: impl FnOnce() -> Respuesta + Send + 'static) {
        self.ocupado += 1;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }

    fn pedir_listas(&mut self, ctx: &Context) {
        self.en_segundo_plano(ctx, || Respuesta::Entradas(inicio::lista()));
        self.en_segundo_plano(ctx, || Respuesta::Servicios(servicios::lista(false).unwrap_or_default()));
    }

    fn mandar(&mut self, ctx: &Context, o: Orden) {
        self.en_segundo_plano(ctx, move || match o.hacer() {
            Ok(t) => Respuesta::Hecho(t),
            Err(f) => Respuesta::Mal(o, f),
        });
    }

    fn avisar(&mut self, texto: impl Into<String>, mal: bool, orden: Option<Orden>) {
        let texto = texto.into();
        if !texto.is_empty() {
            self.avisos.retain(|a| a.0 != texto);
            self.avisos.push((texto, mal, Instant::now(), orden));
        }
    }

    fn atender(&mut self, ctx: &Context) {
        while let Ok(r) = self.rx.try_recv() {
            self.ocupado -= 1;
            if let Respuesta::Mal(Orden::PonerTermometro | Orden::QuitarTermometro(_), _) | Respuesta::Hecho(_) = r {
                self.termometro_ocupado = false;
            }
            match r {
                Respuesta::Hecho(t) => {
                    self.l.repasar();
                    self.h.olvidar();
                    if let Some(d) = &mut self.d {
                        d.repasar();
                    }
                    self.avisar(t, false, None);
                    self.m.ahora();
                    self.pedir_listas(ctx);
                }
                Respuesta::Mal(o, Fallo::SinPermiso) if o.puede_pedir_permiso() => {
                    self.l.repasar();
                    self.dialogo = Some(Dialogo::Permiso(o));
                }
                // No se ha querido cerrar por las buenas: se ofrece la fuerza, pero la decide la persona.
                Respuesta::Mal(Orden::Cerrar { nombre, procesos, .. }, f) => self.avisar(f.to_string(), true, Some(Orden::Finalizar { nombre, procesos })),
                Respuesta::Mal(_, f) => {
                    self.l.repasar();
                    self.avisar(f.to_string(), true, None);
                    self.m.ahora();
                }
                Respuesta::Entradas(v) => self.l.entradas = Some(v),
                Respuesta::Servicios(v) => self.l.servicios = v,
                Respuesta::Archivo(r, x) => self.u.archivo = Some((r, x)),
                Respuesta::Puertos(v) => self.u.puertos = Some(v),
                Respuesta::Conexiones(v) => self.u.conexiones = Some(v),
                Respuesta::Tareas(v) => self.l.tareas = Some(v),
                Respuesta::Detalle(q, d) => {
                    if let Some(x) = &mut self.d {
                        x.llega(q, d);
                    }
                }
                Respuesta::Firma(r, f) => _ = self.p.firmas.insert(r, f),
                Respuesta::Historial(s, v) => {
                    if let Some(l) = self.h.largo.as_mut().filter(|l| l.0 == s) {
                        l.2 = v;
                    }
                }
                Respuesta::Instalador(r) => {
                    self.buscando = false;
                    match r {
                        Ok(()) => self.avisar(tr("El instalador está abierto: sigue sus pasos."), false, None),
                        Err(e) => self.avisar(e, true, None),
                    }
                }
                Respuesta::Version(pedida, r) => {
                    self.buscando = false;
                    // Si nadie la ha pedido y falla, no se molesta: ya se mirará mañana.
                    match &r {
                        Ok(Some(n)) if !pedida => self.avisar(trf("Hay una versión nueva, la {}. La tienes en Ajustes.", &[&n.version]), false, None),
                        Err(e) if pedida => self.avisar(e.clone(), true, None),
                        _ => {}
                    }
                    self.version = Some(r);
                }
                Respuesta::Traidos(v) => self.l.traidos = Some(v),
            }
        }
    }

    /// Las gráficas se deslizan si alguien las está mirando. Devuelve cuánto tarda en entrar una lectura.
    fn suave(&self, ctx: &Context) -> Option<Duration> {
        let r = self.aj.ritmo;
        (self.aj.suave && (1..=2000).contains(&r) && ctx.input(|i| i.focused)).then(|| {
            ctx.request_repaint_after(Duration::from_millis(33));
            Duration::from_millis(r as u64)
        })
    }

    fn ultimos(&self, s: u64) -> Vec<Arc<Punto>> {
        let h = self.m.historia.lock().unwrap();
        let desde = h.partition_point(|p| p.hora.elapsed().unwrap_or_default().as_secs() > s);
        h.range(desde..).cloned().collect()
    }

    fn icono(&mut self, ui: &Ui, clave: &str, r: Rect) {
        if !self.iconos.contains_key(clave)
            && let Some(f) = self.m.fichas.de(clave)
        {
            let t = f.icono.as_ref().map(|i| ui.ctx().load_texture(clave, ColorImage::from_rgba_premultiplied([crate::ficha::LADO; 2], i), TextureOptions::LINEAR));
            self.iconos.insert(clave.into(), t);
        }
        match self.iconos.get(clave) {
            Some(Some(t)) => _ = ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE),
            _ => _ = ui.painter().text(r.center(), Align2::CENTER_CENTER, "\u{E756}", simbolo(r.height() * 0.8), colores(ui.ctx()).tenue),
        }
    }

    fn quienes(&self, g: &Grupo) -> Vec<Quien> {
        g.procesos.iter().filter_map(|i| self.foto.procesos.get(*i)).map(|p| p.quien()).collect()
    }

    /// El mayor riesgo de todo lo que se cerraría.
    fn riesgo(&self, procesos: &[Quien]) -> Riesgo {
        procesos.iter().filter_map(|q| self.foto.procesos.iter().find(|p| p.quien() == *q)).map(|p| acciones::riesgo(p.pid, &p.nombre, &p.ruta)).max().unwrap_or(Riesgo::Libre)
    }

    /// El único camino para cerrar algo desde la ventana: siempre pasa por una pregunta.
    fn preguntar_cierre(&mut self, nombre: String, ventanas: Vec<isize>, procesos: Vec<Quien>) {
        self.preguntar_cierre_de(nombre, ventanas, procesos, vec![]);
    }

    /// `sueltos` son los que no tienen ventana: se cortan después de que las demás se hayan cerrado bien.
    fn preguntar_cierre_de(&mut self, nombre: String, ventanas: Vec<isize>, procesos: Vec<Quien>, sueltos: Vec<Quien>) {
        self.dialogo = Some(match self.riesgo(&procesos) {
            Riesgo::Vital(texto) => Dialogo::Vital { nombre, texto },
            r => {
                let aviso = if let Riesgo::Cuidado(t) = r { Some(t) } else { None };
                if ventanas.is_empty() {
                    let cuantos = if procesos.len() > 1 { trf(" Son {} procesos.", &[&procesos.len()]) } else { String::new() };
                    Dialogo::Seguro { titulo: trf("¿Cerrar {}?", &[&nombre]), texto: format!("{}{cuantos}", aviso.unwrap_or(tr("Trabaja en segundo plano. Si estaba haciendo algo, se quedará a medias."))), boton: tr("Cerrar").into(), orden: Orden::Finalizar { nombre, procesos } }
                } else {
                    Dialogo::Cierre { nombre, aviso, ventanas, procesos, sueltos }
                }
            }
        });
    }

    fn ir(&mut self, ctx: &Context, a: Ir) {
        match a {
            Ir::Programa(clave) => {
                self.pagina = Pagina::Programas;
                self.p.elegir(clave);
            }
            Ir::Ordenar(i) => {
                self.pagina = Pagina::Programas;
                self.aj.orden = i + 1;
                self.p.rehacer();
            }
            Ir::Inicio => self.pagina = Pagina::Inicio,
            Ir::Limpieza => {
                if let Err(f) = acciones::ejecutar("ms-settings:storagesense", "", "open") {
                    self.avisar(f.to_string(), true, None);
                }
            }
        }
        ctx.request_repaint();
    }

    fn mirar(&mut self) {
        let f = self.m.foto();
        if f.numero == self.foto.numero {
            return;
        }
        self.foto = f;
        self.vista = Instant::now();
        if self.contexto.1.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            let raiz = std::env::var("SystemDrive").unwrap_or("C:".into()) + "\\";
            let horas = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() } / 3_600_000;
            self.contexto = (Contexto { espacio: crate::sistema::equipo::espacio(&raiz), encendido_horas: horas, al_inicio: 0 }, Some(Instant::now()));
        }
        self.contexto.0.al_inicio = self.l.entradas.iter().flatten().filter(|e| e.activa).count();
        self.hallazgos = diagnosticar(&self.foto, &self.ultimos(VENTANA), &self.contexto.0);
        self.p.ordenar(&self.foto, self.aj.orden, self.aj.vista);
    }

    fn abrir_pagina(&mut self, ctx: &Context, p: Pagina) {
        self.pagina = p;
        self.d = None;
        // También se cambia desde el menú del icono.
        self.aj.cifra = Ajustes::leer().cifra;
        self.l.repasar();
        if matches!(p, Pagina::Inicio | Pagina::Servicios) {
            self.pedir_listas(ctx);
        }
    }

    /// Ctrl + 1 a 9 va a cada página, y Ctrl + Tab a la siguiente.
    fn atajos(&mut self, ctx: &Context) {
        const CIFRAS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        let hay: Vec<Pagina> = paginas().map(|p| p.0).collect();
        let aqui = hay.iter().position(|p| *p == self.pagina).unwrap_or(0);
        let a = ctx.input_mut(|i| {
            let atras = i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab);
            let delante = i.consume_key(Modifiers::CTRL, Key::Tab);
            CIFRAS.iter().position(|k| i.consume_key(Modifiers::CTRL, *k)).or(atras.then_some((aqui + hay.len() - 1) % hay.len())).or(delante.then_some((aqui + 1) % hay.len()))
        });
        if let Some(p) = a.and_then(|n| hay.get(n)) {
            self.abrir_pagina(ctx, *p);
        }
    }

    fn lateral(&mut self, ui: &mut Ui) {
        let animo = self.animo();
        let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click());
        s.widget_info(|| WidgetInfo::labeled(Role::Button, true, animo.dice()));
        farol::farol(ui.painter(), Rect::from_min_size(r.min + vec2(2.0, 5.0), vec2(48.0, 52.0)), animo, METAL, self.parpadea(ui.ctx()));
        escribir(ui, pos2(r.left() + 55.0, r.top() + 23.0), Align2::LEFT_CENTER, crate::NOMBRE, negrita(18.0), METAL, 110.0);
        escribir(ui, pos2(r.left() + 55.0, r.top() + 42.0), Align2::LEFT_CENTER, animo.dice(), FontId::proportional(12.0), if matches!(animo, farol::Animo::Atento | farol::Animo::Alarmado) { animo.luz() } else { METAL_TENUE }, 112.0);
        if s.clicked() {
            self.pagina = Pagina::Resumen;
        }
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for (p, i, nombre) in paginas() {
            let nombre = tr(nombre);
            if p == Pagina::Ajustes {
                ui.add_space((ui.available_height() - 38.0).max(0.0));
            }
            let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
            let aqui = self.pagina == p;
            s.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, aqui, nombre));
            if aqui || s.hovered() || s.has_focus() {
                ui.painter().rect_filled(r, 9.0, if aqui { NOCHE_CLARA } else { NOCHE_CLARA.gamma_multiply(0.5) });
            }
            let luz = farol::Animo::Tranquilo.luz();
            ui.painter().text(pos2(r.left() + 20.0, r.center().y), Align2::CENTER_CENTER, i, simbolo(16.0), if aqui { luz } else { METAL_TENUE });
            ui.painter().text(pos2(r.left() + 40.0, r.center().y - 1.0), Align2::LEFT_CENTER, nombre, if aqui { negrita(14.0) } else { FontId::proportional(14.0) }, METAL);
            if s.clicked() {
                self.abrir_pagina(ui.ctx(), p);
            }
        }
    }

    fn dialogos(&mut self, ctx: &Context) {
        let Some(d) = self.dialogo.take() else { return };
        let k = colores(ctx);
        let mut sigue = true;
        let mut orden = None;
        let m = Modal::new(Id::unique("dialogo")).frame(Frame::popup(&ctx.global_style()).inner_margin(Margin::same(18))).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            let (titulo, texto) = match &d {
                Dialogo::Seguro { titulo, texto, .. } => (titulo.clone(), texto.clone()),
                Dialogo::Cierre { nombre, aviso, ventanas, .. } => (trf("¿Cerrar {}?", &[&nombre]), aviso.map_or(String::new(), |a| format!("{a}\n\n")) + &(if ventanas.len() > 1 { trf("Tiene {} ventanas abiertas y se cerrarán todas.\n\n", &[&ventanas.len()]) } else { String::new() }) + tr("«Cerrar» es como pulsar la X: si hay algo sin guardar, el programa te preguntará. «Forzar» lo corta de golpe y lo que no hayas guardado se pierde.")),
                Dialogo::Permiso(_) => (tr("Hace falta permiso de administrador").into(), tr("Windows te lo preguntará ahora. El permiso vale solo para esta acción: esta ventana sigue sin él.").into()),
                Dialogo::Vital { nombre, texto } => (trf("{} no se puede cerrar", &[&nombre]), texto.to_string()),
            };
            ui.label(fuerte(titulo, 18.0));
            ui.label(RichText::new(texto).color(k.tenue));
            ui.add_space(4.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match &d {
                Dialogo::Vital { .. } => sigue &= !principal(ui, tr("Entendido"), false).clicked(),
                Dialogo::Seguro { boton, orden: o, .. } => {
                    if principal(ui, boton, true).clicked() {
                        orden = Some((o.clone(), false));
                    }
                    sigue &= !ui.button(tr("Cancelar")).clicked();
                }
                Dialogo::Permiso(o) => {
                    if principal(ui, tr("Continuar"), false).clicked() {
                        orden = Some((o.clone(), true));
                    }
                    sigue &= !ui.button(tr("Cancelar")).clicked();
                }
                Dialogo::Cierre { nombre, ventanas, procesos, sueltos, .. } => {
                    let (nombre, procesos) = (nombre.clone(), procesos.clone());
                    if principal(ui, tr("Cerrar"), false).clicked() {
                        orden = Some((Orden::Cerrar { nombre: nombre.clone(), ventanas: ventanas.clone(), procesos: procesos.clone(), sueltos: sueltos.clone() }, false));
                    }
                    if ui.add(Button::new(RichText::new(tr("Forzar")).color(k.mal))).clicked() {
                        orden = Some((Orden::Finalizar { nombre, procesos }, false));
                    }
                    sigue &= !ui.button(tr("Cancelar")).clicked();
                }
            });
        });
        match orden {
            Some((o, false)) => self.mandar(ctx, o),
            Some((o, true)) => self.en_segundo_plano(ctx, move || match o.hacer_con_permiso() {
                Ok(()) => Respuesta::Hecho(tr("Hecho, con permiso de administrador.").into()),
                Err(f) => Respuesta::Mal(o, if f == Fallo::SinPermiso { Fallo::Otro(f.to_string()) } else { f }),
            }),
            None if sigue && !m.should_close() => self.dialogo = Some(d),
            None => {}
        }
    }

    fn avisos(&mut self, ctx: &Context) {
        self.avisos.retain(|a| a.2.elapsed() < Duration::from_secs(if a.3.is_some() { 20 } else if a.1 { 9 } else { 5 }));
        if self.avisos.is_empty() {
            return;
        }
        let k = colores(ctx);
        let (mut fuera, mut orden) = (None, None);
        Area::new(Id::unique("avisos")).anchor(Align2::RIGHT_BOTTOM, vec2(-18.0, -18.0)).order(Order::Foreground).show(ctx, |ui| {
            for (i, (t, mal, _, o)) in self.avisos.iter().enumerate() {
                Frame::new().fill(k.tinta).corner_radius(CornerRadius::same(9)).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                    ui.set_max_width(380.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if *mal { "\u{E7BA}" } else { "\u{E73E}" }).font(simbolo(15.0)).color(if *mal { k.aviso } else { k.bien }));
                        ui.add(Label::new(RichText::new(t).color(k.hoja)).wrap());
                    });
                    if let Some(o) = o {
                        ui.horizontal(|ui| {
                            if ui.button(tr("Forzar el cierre")).on_hover_text(tr("Lo que no hayas guardado se pierde")).clicked() {
                                orden = Some(o.clone());
                                fuera = Some(i);
                            }
                            if ui.button(tr("Dejarlo")).clicked() {
                                fuera = Some(i);
                            }
                        });
                    }
                });
            }
        });
        if let Some(i) = fuera {
            self.avisos.remove(i);
        }
        if let Some(o) = orden {
            self.mandar(ctx, o);
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn cambiar_ajustes(&mut self, ctx: &Context, mut a: Ajustes) {
        if a == self.aj {
            return;
        }
        // El menú del icono también cambia estos dos.
        let d = Ajustes::leer();
        if a.cifra == self.aj.cifra {
            a.cifra = d.cifra;
        }
        if a.monitor == self.aj.monitor {
            a.monitor = d.monitor;
        }
        if a.tema != self.aj.tema {
            poner_tema(ctx, a.tema);
        }
        if a.idioma != self.aj.idioma {
            crate::idiomas::poner(&a.idioma);
            vestir(ctx);
        }
        if a.encima != self.aj.encima {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if a.encima { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }));
        }
        self.m.ritmo.store(a.ritmo, Relaxed);
        self.m.ahora();
        self.aj = a;
        if let Err(e) = self.aj.guardar() {
            self.avisar(e, true, None);
        }
        crate::bandeja::repasar();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, marco: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.delante > 0 {
            self.delante -= 1;
            crate::atajo::traer();
            ctx.request_repaint();
        }
        let oculta = ctx.input(|i| i.viewport().minimized == Some(true));
        crate::temperatura::a_la_vista(!oculta);
        crate::sistema::nvidia::MIRAN.store(!oculta && self.pagina == Pagina::Rendimiento && self.mira_grafica(), Relaxed);
        if self.m.oculta.swap(oculta, Relaxed) && !oculta {
            self.m.ahora();
        }
        self.atender(&ctx);
        self.mirar();
        self.medir(&ctx, marco);
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)) {
            self.m.ahora();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)) {
            self.pagina = Pagina::Programas;
            self.p.buscar_ya = true;
        }
        self.atajos(&ctx);
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            self.pagina = Pagina::Herramientas;
            self.mirar_archivo(&ctx, f.path().to_path_buf());
        }
        let k = colores(&ctx);
        Panel::left("lateral").exact_size(180.0).resizable(false).show_separator_line(false).frame(Frame::new().fill(NOCHE).inner_margin(Margin::same(8))).show(ui, |ui| self.lateral(ui));
        CentralPanel::default().frame(Frame::new().fill(k.fondo).inner_margin(Margin { left: 14, right: 14, top: 14, bottom: 12 })).show(ui, |ui| {
            if self.foto.numero == 0 {
                ui.centered_and_justified(|ui| ui.label(RichText::new(tr("Encendiendo el farol…")).color(k.tenue)));
                return;
            }
            match self.pagina {
                Pagina::Resumen => self.resumen(ui),
                Pagina::Programas => self.programas(ui),
                Pagina::Rendimiento => self.rendimiento(ui),
                Pagina::Historial => self.historial(ui),
                Pagina::Herramientas => self.herramientas(ui),
                Pagina::Inicio => self.al_encender(ui),
                Pagina::Servicios => self.servicios(ui),
                Pagina::Mejoras => self.mejoras(ui),
                Pagina::Ajustes => self.ajustes(ui),
            }
        });
        self.ventana_detalle(&ctx);
        self.ventana_regla(&ctx);
        self.ventana_termometro(&ctx);
        self.ventana_abrir(&ctx);
        self.bienvenida(&ctx);
        self.dialogos(&ctx);
        self.avisos(&ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if !self.midiendo {
            let d = Ajustes::leer();
            (self.aj.cifra, self.aj.monitor) = (d.cifra, d.monitor);
            let _ = self.aj.guardar();
        }
    }
}

fn ahora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Título de página con su frase.
fn titulo(ui: &mut Ui, t: &str, frase: &str) {
    let k = colores(ui.ctx());
    ui.label(fuerte(t, 22.0));
    if !frase.is_empty() {
        ui.label(RichText::new(frase).color(k.tenue));
    }
    ui.add_space(6.0);
}

pub fn abrir(delante: bool, sin_foco: bool, pagina: Option<Pagina>, medir: Option<String>) {
    let aj = Ajustes::leer();
    let opciones = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(TITULO)
            .with_app_id("AdminTareas")
            .with_icon(IconData { rgba: crate::icono::icono(256), width: 256, height: 256 })
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([820.0, 520.0])
            .with_active(!sin_foco)
            .with_window_level(if aj.encima { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }),
        centered: true,
        ..Default::default()
    };
    let _ = eframe::run_native(crate::NOMBRE, opciones, Box::new(move |cc| Ok(Box::new(App::nueva(cc, aj, delante, pagina, medir)))));
}

type Conjunto = HashSet<String>;
