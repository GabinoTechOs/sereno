//! La lista de programas y la ficha del elegido.

use crate::idiomas::{tr, trf};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

use eframe::egui::*;

use super::estilo::*;
use super::resumen::cifra_de_programa;
use super::{App, Conjunto, Dialogo, Orden, Respuesta};
use crate::acciones::{self, Quien, Receta, Riesgo};
use crate::ficha::Fichas;
use crate::formato::*;
use crate::muestreo::{Foto, Grupo, MEDIDAS, Tipo, Uso};
use crate::sistema::detalle::{Firma, de_32_bits, firma};
use crate::sistema::grupos::arbol;

const FILA: f32 = 34.0;
const COLUMNA: f32 = 88.0;

/// Una fila: el grupo y, si es un proceso suelto, su número.
type Clave = (String, Option<u32>);

/// Un proceso en el árbol. Las posiciones son las de la foto con la que se hizo.
struct Rama {
    proceso: usize,
    grupo: usize,
    nivel: usize,
    hijos: bool,
}

struct Datos {
    pid: u32,
    /// La orden completa con la que se abrió.
    orden: Option<String>,
    tranquilo: bool,
    de_32: bool,
    visto: Instant,
}

#[derive(Default)]
pub struct Estado {
    buscar: String,
    pub buscar_ya: bool,
    filtro: Option<Tipo>,
    abiertos: Conjunto,
    /// Grupo elegido y, dentro, un proceso suelto.
    elegido: Option<Clave>,
    /// Todos los elegidos, cuando hay más de uno; también está el de arriba.
    varios: Vec<Clave>,
    /// Claves en el orden en que se ven.
    lista: Vec<String>,
    ramas: Vec<Rama>,
    /// En qué orden estaban los procesos del árbol.
    antes: Vec<Quien>,
    plegados: HashSet<Quien>,
    /// Para no mover la lista bajo el ratón.
    raton: Option<(Pos2, Instant)>,
    quieta: bool,
    llevar: bool,
    /// Alguien pide ver un grupo: en el árbol no hay grupos.
    a_la_lista: bool,
    /// Cuánto se ha bajado la lista.
    altura: f32,
    menu: bool,
    diana: bool,
    /// Lo que hay que preguntar del proceso elegido: se pide una vez.
    datos: Option<Datos>,
    /// Firmas ya miradas. `None` dentro es que aún se está mirando o que no se puede.
    pub firmas: HashMap<String, Option<Firma>>,
}

pub fn medida(u: &Uso, i: usize) -> f64 {
    match i {
        0 => u.cpu as f64,
        1 => u.memoria as f64,
        2 => u.disco,
        3 => u.red.unwrap_or(-1.0),
        _ => u.gpu as f64,
    }
}

/// Orden de la lista. Con el nombre va por apartados; con una medida, todo junto de más a menos.
fn ordenada(f: &Foto, por: usize) -> Vec<String> {
    let mut v: Vec<&Grupo> = f.grupos.iter().collect();
    if por == 0 {
        v.sort_by_cached_key(|g| (g.tipo, llano(&g.nombre), g.clave.clone()));
    } else {
        // A igual gasto, por nombre: así los que no hacen nada no bailan.
        v.sort_by_cached_key(|g| llano(&g.nombre));
        let redondo = |g: &Grupo| (medida(&g.uso, por - 1) * if matches!(por, 1 | 5) { 10.0 } else { 1.0 / 1024.0 }).round() as i64;
        v.sort_by_key(|g| std::cmp::Reverse(redondo(g)));
    }
    v.into_iter().map(|g| g.clave.clone()).collect()
}

/// Todos los procesos, cada uno debajo del que lo abrió. Entre hermanos manda lo que gasta cada rama entera.
/// Con `plana`, nadie cuelga de nadie.
fn ramas(f: &Foto, por: usize, antes: &[Quien], plana: bool) -> Vec<Rama> {
    let donde: HashMap<u32, usize> = f.procesos.iter().enumerate().map(|(i, p)| (p.pid, i)).collect();
    let mut hijos: Vec<Vec<usize>> = vec![vec![]; f.procesos.len()];
    let mut raices = vec![];
    for (i, p) in f.procesos.iter().enumerate() {
        // Un hijo nunca es más viejo que su padre: si lo es, el número del padre se ha reutilizado.
        match donde.get(&p.padre).filter(|j| !plana && **j != i && (f.procesos[**j].creado, f.procesos[**j].pid) < (p.creado, p.pid)) {
            Some(j) => hijos[*j].push(i),
            None => raices.push(i),
        }
    }
    let mut suma: Vec<f64> = f.procesos.iter().map(|p| if por == 0 { 0.0 } else { medida(&p.uso, por - 1).max(0.0) }).collect();
    // Los padres nacen antes: de los más nuevos a los más viejos, cada uno se suma al suyo.
    let mut por_edad: Vec<usize> = (0..f.procesos.len()).collect();
    por_edad.sort_by_key(|i| std::cmp::Reverse((f.procesos[*i].creado, f.procesos[*i].pid)));
    for i in por_edad {
        suma[i] += hijos[i].iter().map(|h| suma[*h]).sum::<f64>();
    }
    let sitio: HashMap<Quien, usize> = antes.iter().enumerate().map(|(i, q)| (*q, i)).collect();
    let ordenar = |v: &mut Vec<usize>| {
        v.sort_by_cached_key(|i| {
            let p = &f.procesos[*i];
            let gasto = (suma[*i] * if matches!(por, 1 | 5) { 10.0 } else { 1.0 / 1024.0 }).round() as i64;
            (sitio.get(&p.quien()).copied().unwrap_or(usize::MAX), std::cmp::Reverse(gasto), llano(&p.nombre), p.pid)
        });
    };
    ordenar(&mut raices);
    hijos.iter_mut().for_each(ordenar);
    let mut de = vec![0; f.procesos.len()];
    for (g, x) in f.grupos.iter().enumerate() {
        x.procesos.iter().for_each(|i| de[*i] = g);
    }
    let mut salida = Vec::with_capacity(f.procesos.len());
    let mut cola: Vec<(usize, usize)> = raices.into_iter().rev().map(|i| (i, 0)).collect();
    while let Some((i, nivel)) = cola.pop() {
        salida.push(Rama { proceso: i, grupo: de[i], nivel, hijos: !hijos[i].is_empty() });
        cola.extend(hijos[i].iter().rev().map(|h| (*h, nivel + 1)));
    }
    salida
}

/// Con la lista quieta: los de antes siguen en su sitio, los nuevos van al final y los cerrados desaparecen.
fn sin_mover(antes: &[String], ahora: Vec<String>) -> Vec<String> {
    let mut v: Vec<String> = antes.iter().filter(|k| ahora.contains(k)).cloned().collect();
    v.extend(ahora.into_iter().filter(|k| !antes.contains(k)));
    v
}

/// Si un proceso tiene esa palabra en su nombre, su carpeta, sus servicios o su fabricante.
fn de_proceso(foto: &Foto, fichas: &Fichas, i: usize, b: &str) -> bool {
    let Some(p) = foto.procesos.get(i) else { return false };
    let dentro = |x: &str| llano(x).contains(b);
    p.pid.to_string() == b || dentro(&p.nombre) || dentro(&p.ruta) || p.guion.as_deref().is_some_and(dentro) || p.servicios.iter().any(|s| dentro(&s.0) || dentro(&s.1)) || fichas.de(&p.ruta).is_some_and(|f| dentro(&f.nombre) || dentro(&f.empresa))
}

fn de_grupo(g: &Grupo, b: &str) -> bool {
    llano(&g.nombre).contains(b) || g.ventanas.iter().any(|v| llano(&v.titulo).contains(b))
}

/// Cada palabra puede estar en un sitio distinto: «google 4120» busca por fabricante y número.
fn vale(foto: &Foto, fichas: &Fichas, g: &Grupo, busca: &[String]) -> bool {
    busca.iter().all(|b| de_grupo(g, b) || g.procesos.iter().any(|i| de_proceso(foto, fichas, *i, b)))
}

impl Estado {
    pub fn elegir(&mut self, clave: String) {
        self.elegido = Some((clave, None));
        self.varios.clear();
        self.a_la_lista = true;
        self.buscar.clear();
        self.filtro = None;
        self.llevar = true;
    }

    /// La próxima foto se ordena entera, esté donde esté el ratón.
    pub fn rehacer(&mut self) {
        self.lista.clear();
        self.antes.clear();
    }

    pub fn elegir_en_el_mapa(&mut self, c: Clave) {
        self.varios.clear();
        self.elegido = Some(c);
    }

    pub fn esta(&self, c: &Clave) -> bool {
        self.elegido.as_ref() == Some(c) || self.varios.contains(c)
    }

    /// Un clic en una fila. Con Ctrl añade o quita; con Mayús, coge hasta ella.
    fn pulsar(&mut self, c: Clave, con: Modifiers, filas: &[Option<Clave>]) {
        if con.command || con.shift {
            if self.varios.is_empty() {
                self.varios.extend(self.elegido.clone());
            }
        } else {
            self.varios.clear();
        }
        let desde = self.elegido.as_ref().and_then(|e| filas.iter().position(|f| f.as_ref() == Some(e)));
        if con.shift
            && let (Some(a), Some(b)) = (desde, filas.iter().position(|f| f.as_ref() == Some(&c)))
        {
            self.varios = filas[a.min(b)..=a.max(b)].iter().flatten().cloned().collect();
            return;
        }
        if con.command {
            if let Some(i) = self.varios.iter().position(|x| *x == c) {
                self.varios.remove(i);
                self.elegido = self.varios.last().cloned();
                return;
            }
            self.varios.push(c.clone());
        }
        self.elegido = Some(c);
    }

    pub fn ordenar(&mut self, f: &Foto, por: usize, vista: usize) {
        let nueva = ordenada(f, por);
        self.lista = if self.quieta && !self.lista.is_empty() { sin_mover(&self.lista, nueva) } else { nueva };
        if !self.quieta {
            self.antes.clear();
        }
        self.ramas = ramas(f, por, &self.antes, vista == 2);
        self.antes = self.ramas.iter().map(|r| f.procesos[r.proceso].quien()).collect();
        // Los que ya no están dejan de estar elegidos.
        self.varios.retain(|c| f.grupos.iter().any(|g| g.clave == c.0 && c.1.is_none_or(|p| g.procesos.iter().any(|i| f.procesos[*i].pid == p))));
        if self.varios.len() == 1 {
            self.elegido = self.varios.pop();
        }
    }
}

impl App {
    pub fn programas(&mut self, ui: &mut Ui) {
        if self.p.lista.is_empty() {
            self.p.ordenar(&self.foto, self.aj.orden, self.aj.vista);
        }
        if std::mem::take(&mut self.p.a_la_lista) {
            self.aj.vista = 0;
        }
        self.tira(ui);
        ui.add_space(6.0);
        self.barra(ui);
        let foto = self.foto.clone();
        // Para ver la selección de varios sin teclado. En la copia que se publica no existe.
        if cfg!(debug_assertions) && self.p.varios.is_empty() && std::env::var_os("SERENO_VARIOS").is_some() {
            self.p.varios = self.p.lista.iter().take(4).map(|c| (c.clone(), None)).collect();
            self.p.elegido = self.p.varios.last().cloned();
        }
        let elegido = self.p.elegido.clone().and_then(|(c, p)| Some((foto.grupos.iter().find(|g| g.clave == c)?, p)));
        if let Some((g, pid)) = elegido {
            Panel::right("ficha").exact_size(324.0).resizable(false).show_separator_line(false).frame(Frame::new().inner_margin(Margin { left: 8, ..Default::default() })).show(ui, |ui| if self.p.varios.len() > 1 { self.varios(ui) } else { self.ficha(ui, g, pid) });
        }
        CentralPanel::default().frame(Frame::new()).show(ui, |ui| self.tabla(ui, &foto));
    }

    fn barra(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        let ancha = ui.available_width() > 960.0;
        ui.horizontal(|ui| {
            let r = ui.add(TextEdit::singleline(&mut self.p.buscar).hint_text(tr("Buscar por nombre, ventana, fabricante, carpeta o número")).desired_width(270.0).margin(Margin::symmetric(10, 7)));
            if std::mem::take(&mut self.p.buscar_ya) {
                r.request_focus();
            }
            if !self.p.buscar.is_empty() && ui.button(RichText::new("\u{E711}").font(simbolo(12.0))).on_hover_text(tr("Borrar la búsqueda (Esc)")).clicked() {
                self.p.buscar.clear();
            }
            if ancha {
                self.filtros(ui);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let b = ui.add(Button::new((RichText::new("\u{E81D}").font(simbolo(15.0)), tr("Señalar"))).sense(Sense::drag()));
                let b = b.on_hover_text(tr("Arrástralo hasta una ventana y suéltalo: te digo de qué programa es."));
                if b.dragged() {
                    self.p.diana = true;
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                }
                if b.drag_stopped() && std::mem::take(&mut self.p.diana) {
                    self.senalar(ui.ctx());
                }
                let b = ui.add(Button::new(RichText::new("\u{E710}").font(simbolo(14.0))).min_size(vec2(34.0, 30.0)));
                b.widget_info(|| WidgetInfo::labeled(Role::Button, true, tr("Abrir algo")));
                if b.on_hover_text(tr("Abrir algo (Ctrl+N)")).clicked() {
                    self.nuevo.get_or_insert_default();
                }
                if self.p.quieta {
                    ui.label(RichText::new(tr("Lista quieta")).small().color(k.tenue)).on_hover_text(tr("Mientras mueves el ratón por la lista, las filas no cambian de sitio. Las cifras sí."));
                }
            });
        });
        if !ancha {
            ui.horizontal(|ui| self.filtros(ui));
        }
        ui.add_space(4.0);
    }

    fn filtros(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (f, t) in [(None, tr("Todo")), (Some(Tipo::Abierta), tr("Abiertos")), (Some(Tipo::Fondo), tr("En segundo plano")), (Some(Tipo::Windows), tr("De Windows"))] {
            if ui.add(Button::new(t).selected(self.p.filtro == f)).clicked() {
                self.p.filtro = f;
            }
        }
        ui.add_space(6.0);
        for (i, (s, t, que)) in [("\u{E71D}", tr("Agrupados"), tr("Cada programa con todos sus procesos")), ("\u{E8A4}", tr("Árbol"), tr("Cada proceso debajo del que lo abrió")), ("\u{EA37}", tr("Lista"), tr("Todos los procesos sueltos")), ("\u{E80A}", tr("Mapa"), tr("Cuanto más usa, más grande"))].into_iter().enumerate() {
            let b = ui.add(Button::new(RichText::new(s).font(simbolo(14.0))).selected(self.aj.vista == i).min_size(vec2(34.0, 30.0)));
            b.widget_info(|| WidgetInfo::selected(Role::Button, true, self.aj.vista == i, t));
            if b.on_hover_text(format!("{t}\n{que}")).clicked() {
                self.aj.vista = i;
                self.p.llevar = true;
                self.p.rehacer();
                self.p.ordenar(&self.foto, self.aj.orden, i);
                let _ = self.aj.guardar();
            }
        }
    }

    fn senalar(&mut self, ctx: &Context) {
        let Some(pid) = crate::herramientas::bajo_el_raton() else { return };
        let g = self.foto.grupos.iter().find(|g| g.procesos.iter().any(|i| self.foto.procesos[*i].pid == pid));
        match g.map(|g| g.clave.clone()) {
            Some(c) => self.ir(ctx, crate::diagnostico::Ir::Programa(c)),
            None => self.avisar(tr("No reconozco esa ventana."), true, None),
        }
    }

    fn tabla(&mut self, ui: &mut Ui, foto: &Foto) {
        let k = colores(ui.ctx());
        let busca: Vec<String> = llano(&self.p.buscar).split_whitespace().map(|x| x.into()).collect();
        if self.aj.vista == 3 {
            // Con el nombre no hay mapa que valga: entonces, la memoria.
            let medida = self.aj.orden.checked_sub(1).unwrap_or(1);
            let fichas = self.m.fichas.clone();
            let v: Vec<&Grupo> = foto.grupos.iter().filter(|g| self.p.filtro.is_none_or(|t| t == g.tipo) && vale(foto, &fichas, g, &busca)).collect();
            self.p.quieta = false;
            return self.mapa(ui, medida, v);
        }
        Frame::new().fill(k.hoja).stroke(Stroke::new(1.0, k.linea)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(1)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Cabecera
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            // Con poco sitio se quitan columnas por la derecha del nombre, pero nunca la que ordena.
            let caben = (((r.width() - 235.0) / COLUMNA) as usize).clamp(1, 5);
            let mut columnas: Vec<usize> = (0..5).collect();
            for quitar in [2, 4, 3, 1, 0] {
                if columnas.len() > caben && self.aj.orden != quitar + 1 {
                    columnas.retain(|c| *c != quitar);
                }
            }
            let fin = r.right() - 14.0;
            let x = |n: usize| fin - COLUMNA * (columnas.len() - 1 - n) as f32;
            let nombre = Rect::from_min_max(r.min, pos2(fin - COLUMNA * columnas.len() as f32, r.max.y));
            let mut nuevo = None;
            for (c, zona) in std::iter::once((0, nombre)).chain(columnas.iter().enumerate().map(|(n, c)| (c + 1, Rect::from_min_max(pos2(x(n) - COLUMNA + 6.0, r.top()), pos2(x(n) + 6.0, r.bottom()))))) {
                let s = ui.interact(zona, ui.scope_id().with(("col", c)), Sense::click());
                let t = if c == 0 { tr("Nombre") } else { tr(MEDIDAS[c - 1]) };
                s.widget_info(|| WidgetInfo::labeled(Role::Button, true, trf("Ordenar por {}", &[&t])));
                let aqui = self.aj.orden == c;
                let letra = if aqui { negrita(13.0) } else { FontId::proportional(13.0) };
                let color = if aqui || s.hovered() { k.tinta } else { k.tenue };
                if c == 0 {
                    escribir(ui, pos2(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, t, letra, color, 200.0);
                } else {
                    escribir(ui, pos2(zona.right() - 6.0, r.center().y), Align2::RIGHT_CENTER, t, letra, color, COLUMNA);
                    if aqui {
                        ui.painter().hline(zona.right() - 60.0..=zona.right() - 6.0, r.bottom() - 2.0, Stroke::new(2.0, k.medidas[c - 1]));
                    }
                }
                let ayuda = ["", tr("Parte del procesador que usa."), tr("La memoria que solo usa él."), tr("Lo que lee y escribe por segundo. Sin permiso de administrador Windows no separa los archivos de lo que se pasan los programas entre sí, así que puede salir algo de más."), tr("Lo que envía y recibe por segundo. «—» es que Windows no deja verlo sin permiso."), tr("Parte de la gráfica que usa.")][c];
                let s = if ayuda.is_empty() { s } else { s.on_hover_text(ayuda) };
                if s.clicked() {
                    nuevo = Some(c);
                }
            }
            ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, k.linea));
            if let Some(c) = nuevo {
                self.aj.orden = c;
                self.p.rehacer();
                self.p.ordenar(foto, c, self.aj.vista);
                let _ = self.aj.guardar();
            }

            // Qué se ve
            let fichas = self.m.fichas.clone();
            let vale = |g: &Grupo| self.p.filtro.is_none_or(|t| t == g.tipo) && vale(foto, &fichas, g, &busca);
            enum F<'a> {
                Apartado(Tipo, usize),
                Grupo(&'a Grupo),
                Proceso(&'a Grupo, usize),
                Rama(&'a Grupo, usize, usize, bool),
            }
            let en_arbol = matches!(self.aj.vista, 1 | 2);
            let grupos: Vec<&Grupo> = if en_arbol { vec![] } else { self.p.lista.iter().filter_map(|c| foto.grupos.iter().find(|g| g.clave == *c)).filter(|g| vale(g)).collect() };
            let mut filas = vec![];
            let mut antes = None;
            for g in &grupos {
                if self.aj.orden == 0 && self.p.filtro.is_none() && antes != Some(g.tipo) {
                    antes = Some(g.tipo);
                    filas.push(F::Apartado(g.tipo, grupos.iter().filter(|x| x.tipo == g.tipo).count()));
                }
                filas.push(F::Grupo(g));
                if self.p.abiertos.contains(&g.clave) {
                    filas.extend(g.procesos.iter().map(|i| F::Proceso(g, *i)));
                }
            }
            if en_arbol {
                // De abajo arriba: si sale un hijo, salen también los de encima, para que se vea de dónde cuelga.
                let (mut subir, todo) = (0, busca.is_empty() && self.p.filtro.is_none());
                let mut v = vec![];
                for r in self.p.ramas.iter().rev() {
                    let g = &foto.grupos[r.grupo];
                    if todo || r.nivel < subir || self.p.filtro.is_none_or(|t| t == g.tipo) && busca.iter().all(|b| de_grupo(g, b) || de_proceso(foto, &fichas, r.proceso, b)) {
                        subir = r.nivel;
                        v.push(r);
                    }
                }
                let mut tapa = usize::MAX;
                for r in v.into_iter().rev() {
                    if r.nivel > tapa {
                        continue;
                    }
                    let plegado = todo && r.hijos && self.p.plegados.contains(&foto.procesos[r.proceso].quien());
                    tapa = if plegado { r.nivel } else { usize::MAX };
                    filas.push(F::Rama(&foto.grupos[r.grupo], r.proceso, r.nivel, r.hijos && todo));
                }
            }
            if filas.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(tr("No hay nada con ese nombre.")).color(k.tenue)));
                ui.allocate_space(ui.available_size());
                return;
            }

            // Teclado: arriba, abajo, abrir y cerrar grupos, y Supr.
            let libre = ui.ctx().memory(|m| m.focused().is_none()) && self.dialogo.is_none();
            let (mut mover, mut supr, mut abrir, mut plegar, mut detalle) = (0i32, false, false, false, false);
            if libre {
                ui.input_mut(|i| {
                    mover = i.consume_key(Modifiers::NONE, Key::ArrowDown) as i32 - i.consume_key(Modifiers::NONE, Key::ArrowUp) as i32;
                    supr = i.consume_key(Modifiers::NONE, Key::Delete);
                    abrir = i.consume_key(Modifiers::NONE, Key::ArrowRight);
                    plegar = i.consume_key(Modifiers::NONE, Key::ArrowLeft);
                    detalle = i.consume_key(Modifiers::NONE, Key::Enter);
                    if i.consume_key(Modifiers::NONE, Key::Escape) {
                        self.p.varios.clear();
                        self.p.elegido = None;
                    }
                });
            }
            let clave = |f: &F| match f {
                F::Apartado(..) => None,
                F::Grupo(g) => Some((g.clave.clone(), None)),
                F::Proceso(g, i) | F::Rama(g, i, ..) => Some((g.clave.clone(), Some(foto.procesos[*i].pid))),
            };
            let quien = |f: &F| if let F::Rama(_, i, _, true) = f { Some(foto.procesos[*i].quien()) } else { None };
            if mover != 0 {
                let n = filas.iter().position(|f| self.p.elegido.is_some() && clave(f) == self.p.elegido);
                let mut j = n.map_or(0, |n| (n as i32 + mover).clamp(0, filas.len() as i32 - 1) as usize);
                if clave(&filas[j]).is_none() {
                    j = (j as i32 + if j == 0 { 1 } else { mover }).clamp(0, filas.len() as i32 - 1) as usize;
                }
                self.p.varios.clear();
                self.p.elegido = clave(&filas[j]).or(self.p.elegido.take());
                self.p.llevar = true;
            }
            if (abrir || plegar)
                && let Some(q) = filas.iter().find(|f| self.p.elegido.is_some() && clave(f) == self.p.elegido).and_then(quien)
            {
                if abrir { self.p.plegados.remove(&q) } else { self.p.plegados.insert(q) };
            }
            if let Some((c, _)) = &self.p.elegido {
                if abrir {
                    self.p.abiertos.insert(c.clone());
                }
                if plegar {
                    self.p.abiertos.remove(c);
                }
            }

            let mut zona = ScrollArea::vertical().auto_shrink([false, false]);
            if std::mem::take(&mut self.p.llevar)
                && let Some(n) = filas.iter().position(|f| clave(f) == self.p.elegido)
            {
                let alto = ui.available_height();
                let ahora = self.p.altura;
                let y = n as f32 * FILA;
                if y < ahora || y + FILA > ahora + alto {
                    zona = zona.vertical_scroll_offset((y - alto / 2.0).max(0.0));
                }
            }
            self.p.menu = false;
            let mut pulsada = None;
            let s = zona.show_rows(ui, FILA, filas.len(), |ui, rango| {
                for f in &filas[rango] {
                    let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), FILA), Sense::click());
                    let medio = r.center().y;
                    let mut nivel = 0;
                    let (g, uso, hijo) = match f {
                        F::Apartado(t, n) => {
                            let t = match t {
                                Tipo::Abierta => tr("Abiertos"),
                                Tipo::Fondo => tr("En segundo plano"),
                                Tipo::Windows => tr("De Windows"),
                            };
                            escribir(ui, pos2(r.left() + 14.0, medio + 3.0), Align2::LEFT_CENTER, &format!("{t} · {n}"), negrita(13.0), k.tenue, 300.0);
                            continue;
                        }
                        F::Grupo(g) => (*g, &g.uso, None),
                        F::Proceso(g, i) => (*g, &foto.procesos[*i].uso, Some(&foto.procesos[*i])),
                        F::Rama(g, i, n, _) => {
                            nivel = *n;
                            (*g, &foto.procesos[*i].uso, Some(&foto.procesos[*i]))
                        }
                    };
                    let suya = clave(f).unwrap();
                    let aqui = self.p.esta(&suya);
                    let nombre = hijo.map_or(&g.nombre, |p| &p.nombre);
                    s.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, aqui, nombre));
                    if aqui || s.hovered() {
                        ui.painter().rect_filled(r, 0.0, if aqui { k.elegido } else { k.realce });
                    }
                    // Las cifras, con un fondo más fuerte cuanto más gasta.
                    for (n, c) in columnas.iter().enumerate() {
                        let v = medida(uso, *c);
                        let parte = match c {
                            1 => v / foto.memoria.total as f64 * 5.0,
                            2 => v / 50e6,
                            3 => v / 6e6,
                            _ => v / 50.0,
                        };
                        if parte > 0.02 {
                            let z = Rect::from_min_max(pos2(x(n) - COLUMNA + 14.0, r.top() + 4.0), pos2(x(n) + 6.0, r.bottom() - 4.0));
                            ui.painter().rect_filled(z, 5.0, k.medidas[*c].gamma_multiply(0.08 + 0.34 * (parte as f32).clamp(0.0, 1.0)));
                        }
                        let t = if v < 0.0 { "—".into() } else { cifra_de_programa(*c, v as f32) };
                        escribir(ui, pos2(x(n), medio), Align2::RIGHT_CENTER, &t, FontId::proportional(13.5), if v < 0.05 { k.tenue } else { k.tinta }, COLUMNA);
                    }
                    let mut izq = r.left() + 12.0;
                    if hijo.is_none() && g.procesos.len() > 1 {
                        let z = Rect::from_center_size(pos2(izq + 5.0, medio), vec2(22.0, FILA));
                        let b = ui.interact(z, ui.scope_id().with(("abre", &g.clave)), Sense::click());
                        let abierto = self.p.abiertos.contains(&g.clave);
                        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, if abierto { tr("Plegar") } else { tr("Desplegar") }));
                        ui.painter().text(z.center(), Align2::CENTER_CENTER, if abierto { "\u{E70D}" } else { "\u{E76C}" }, simbolo(10.0), if b.hovered() { k.tinta } else { k.tenue });
                        if b.clicked() || s.double_clicked() {
                            if abierto { self.p.abiertos.remove(&g.clave) } else { self.p.abiertos.insert(g.clave.clone()) };
                        }
                    }
                    if en_arbol {
                        // Muy adentro ya no se aparta más: se comería el nombre.
                        izq += nivel.min(8) as f32 * 18.0;
                        if let Some(q) = quien(f) {
                            let z = Rect::from_center_size(pos2(izq + 5.0, medio), vec2(20.0, FILA));
                            let b = ui.interact(z, ui.scope_id().with(("rama", q)), Sense::click());
                            let plegado = self.p.plegados.contains(&q);
                            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, if plegado { tr("Desplegar") } else { tr("Plegar") }));
                            ui.painter().text(z.center(), Align2::CENTER_CENTER, if plegado { "\u{E76C}" } else { "\u{E70D}" }, simbolo(10.0), if b.hovered() { k.tinta } else { k.tenue });
                            if b.clicked() || s.double_clicked() {
                                if plegado { self.p.plegados.remove(&q) } else { self.p.plegados.insert(q) };
                            }
                        }
                    }
                    izq += if hijo.is_some() && !en_arbol { 40.0 } else { 16.0 };
                    self.icono(ui, hijo.map_or(&g.ficha, |p| &p.ficha), Rect::from_center_size(pos2(izq + 9.0, medio), vec2(18.0, 18.0)));
                    izq += 26.0;
                    let hueco = x(0) - COLUMNA - izq;
                    let colgada = hijo.is_none() && g.ventanas.iter().any(|v| v.colgada);
                    let congelado = hijo.map_or_else(|| g.procesos.iter().all(|i| foto.procesos[*i].congelado), |p| p.congelado);
                    let z = escribir(ui, pos2(izq, medio), Align2::LEFT_CENTER, nombre, FontId::proportional(14.0), k.tinta, hueco);
                    let crece = hijo.map_or_else(|| g.procesos.iter().any(|i| foto.procesos[*i].crece), |p| p.crece);
                    let extra = match hijo {
                        _ if colgada => tr("No responde").into(),
                        _ if congelado => tr("En pausa").into(),
                        _ if crece => tr("Su memoria no para de subir").into(),
                        Some(p) => p.pid.to_string(),
                        None if g.procesos.len() > 1 => format!("{}", g.procesos.len()),
                        None => String::new(),
                    };
                    if !extra.is_empty() && hueco - z.width() > 40.0 {
                        escribir(ui, pos2(z.right() + 8.0, medio), Align2::LEFT_CENTER, &extra, FontId::proportional(12.5), if colgada { k.mal } else if crece && !congelado { k.aviso } else { k.tenue }, hueco - z.width() - 10.0);
                    }
                    if s.clicked() || s.secondary_clicked() && !aqui {
                        pulsada = Some((suya, if s.clicked() { ui.input(|i| i.modifiers) } else { Modifiers::NONE }));
                    }
                    let pid = hijo.map(|p| p.pid);
                    let menu = s.context_menu(|ui| {
                        ui.set_min_width(190.0);
                        if aqui && self.p.varios.len() > 1 { self.botones_de_varios(ui, true) } else { self.botones(ui, g, pid, true) }
                    });
                    self.p.menu |= menu.is_some();
                }
            });
            if let Some((c, con)) = pulsada {
                let claves: Vec<_> = filas.iter().map(clave).collect();
                self.p.pulsar(c, con, &claves);
            }
            self.p.altura = s.state.clamped_offset().y;
            // La lista se queda quieta si el ratón se está moviendo por ella o hay un menú abierto.
            let raton = ui.input(|i| i.pointer.hover_pos()).filter(|p| s.inner_rect.contains(*p));
            match (raton, self.p.raton) {
                (Some(p), Some((q, _))) if p == q => {}
                (Some(p), _) => self.p.raton = Some((p, Instant::now())),
                (None, _) => self.p.raton = None,
            }
            self.p.quieta = self.p.menu || self.p.varios.len() > 1 || ui.input(|i| i.modifiers.command) || self.dialogo.is_some() || self.p.raton.is_some_and(|x| x.1.elapsed().as_secs_f32() < 4.0);
            let elegido = self.p.elegido.clone().and_then(|(c, pid)| Some((foto.grupos.iter().find(|g| g.clave == c)?, pid)));
            if supr && self.p.varios.len() > 1 {
                self.cerrar_varios();
            } else if let Some((g, pid)) = elegido {
                if supr {
                    self.pedir_cierre(g, pid);
                }
                if detalle {
                    self.abrir_detalle(ui.ctx(), g, pid);
                }
            }
        });
    }

    /// Los procesos de todo lo elegido, sin repetir, y los de los grupos que tienen ventana aparte.
    fn de_varios(&self) -> (Vec<isize>, Vec<Quien>, Vec<Quien>) {
        let (mut ventanas, mut todos, mut sueltos) = (vec![], vec![], vec![]);
        for (c, pid) in &self.p.varios {
            let Some(g) = self.foto.grupos.iter().find(|g| g.clave == *c) else { continue };
            for i in &g.procesos {
                let p = &self.foto.procesos[*i];
                if pid.is_none_or(|x| x == p.pid) && !todos.contains(&p.quien()) {
                    todos.push(p.quien());
                    if pid.is_some() || g.ventanas.is_empty() {
                        sueltos.push(p.quien());
                    }
                }
            }
            if pid.is_none() {
                ventanas.extend(g.ventanas.iter().map(|v| v.v));
            }
        }
        (ventanas, todos, sueltos)
    }

    fn cerrar_varios(&mut self) {
        let (ventanas, todos, sueltos) = self.de_varios();
        self.preguntar_cierre_de(trf("{} programas", &[&self.p.varios.len()]), ventanas, todos, sueltos);
    }

    fn botones_de_varios(&mut self, ui: &mut Ui, menu: bool) {
        let (_, todos, _) = self.de_varios();
        let riesgo = self.riesgo(&todos);
        let nombre = trf("{} programas", &[&self.p.varios.len()]);
        let congelado = todos.iter().all(|q| self.foto.procesos.iter().any(|p| p.quien() == *q && p.congelado));
        let ancho = if menu { 200.0 } else { ui.available_width() };
        let boton = |ui: &mut Ui, simb: &str, t: &str, puede: bool, ayuda: &str| {
            let b = ui.add_enabled(puede, Button::new((RichText::new(simb).font(simbolo(14.0)), t)).min_size(vec2(ancho, 30.0)).frame_when_inactive(!menu));
            let b = if ayuda.is_empty() { b } else { b.on_disabled_hover_text(ayuda) };
            if b.clicked() && menu {
                ui.close();
            }
            b.clicked()
        };
        let freno = if let Riesgo::Vital(t) = riesgo { t } else { "" };
        let algo_de_windows = tr("Entre los elegidos hay alguna pieza de Windows.");
        if boton(ui, "\u{E711}", tr("Cerrar todos"), !matches!(riesgo, Riesgo::Vital(_)), freno) {
            self.cerrar_varios();
        }
        if boton(ui, if congelado { "\u{E768}" } else { "\u{E769}" }, if congelado { tr("Reanudar") } else { tr("Poner en pausa") }, congelado || riesgo == Riesgo::Libre, algo_de_windows) {
            self.mandar(ui.ctx(), Orden::Congelar { nombre: nombre.clone(), procesos: todos.clone(), si: !congelado });
        }
        for (si, s, t) in [(true, "\u{EC0A}", tr("Modo tranquilo")), (false, "\u{E945}", tr("Modo normal"))] {
            if boton(ui, s, t, riesgo == Riesgo::Libre, algo_de_windows) {
                self.mandar(ui.ctx(), Orden::Calmar { nombre: nombre.clone(), procesos: todos.clone(), si });
            }
        }
    }

    /// La ficha cuando hay más de uno elegido: lo que suman y lo que se puede hacer con todos.
    fn varios(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        let foto = self.foto.clone();
        hoja(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 6.0);
                ui.label(fuerte(trf("{} elegidos", &[&self.p.varios.len()]), 15.5));
                let (_, todos, _) = self.de_varios();
                let suyos: Vec<_> = foto.procesos.iter().filter(|p| todos.contains(&p.quien())).collect();
                for (i, m) in MEDIDAS.iter().enumerate() {
                    let v: f64 = suyos.iter().map(|p| medida(&p.uso, i).max(0.0)).sum();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr(m)).color(k.tenue));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(fuerte(cifra_de_programa(i, v as f32), 14.0)));
                    });
                }
                ui.add_space(4.0);
                self.botones_de_varios(ui, false);
                ui.separator();
                for (c, pid) in &self.p.varios {
                    let Some(g) = foto.grupos.iter().find(|g| g.clave == *c) else { continue };
                    let n = pid.and_then(|x| foto.procesos.iter().find(|p| p.pid == x)).map_or(g.nombre.clone(), |p| format!("{} ({})", p.nombre, p.pid));
                    ui.add(Label::new(RichText::new(n).small()).truncate());
                }
                ui.add_space(4.0);
                ui.add(Label::new(RichText::new(tr("Ctrl + clic añade o quita uno. Mayús + clic coge todos hasta ese.")).small().color(k.tenue)).wrap());
            });
        });
    }

    fn pedir_cierre(&mut self, g: &Grupo, pid: Option<u32>) {
        match pid.and_then(|p| self.foto.procesos.iter().find(|x| x.pid == p)) {
            Some(p) => self.preguntar_cierre(format!("{} ({})", p.nombre, p.pid), vec![], vec![p.quien()]),
            // Las ventanas del escritorio no cuentan: pedirle al Explorador que se cierre saca el menú de apagar.
            None => self.preguntar_cierre(g.nombre.clone(), g.ventanas.iter().map(|v| v.v).collect(), self.quienes(g)),
        }
    }

    /// Todo lo que se puede hacer con un programa o con uno de sus procesos.
    pub fn botones(&mut self, ui: &mut Ui, g: &Grupo, pid: Option<u32>, menu: bool) {
        let foto = self.foto.clone();
        let Some(p) = pid.and_then(|x| foto.procesos.iter().find(|p| p.pid == x)).or(g.procesos.first().and_then(|i| foto.procesos.get(*i))) else { return };
        let quienes = if pid.is_some() { vec![p.quien()] } else { self.quienes(g) };
        let nombre = if pid.is_some() { format!("{} ({})", p.nombre, p.pid) } else { g.nombre.clone() };
        let riesgo = self.riesgo(&quienes);
        let vital = matches!(riesgo, Riesgo::Vital(_));
        let congelado = quienes.iter().all(|q| foto.procesos.iter().any(|p| p.quien() == *q && p.congelado));
        let boton = |ui: &mut Ui, simb: &str, t: &str, puede: bool, ayuda: &str| {
            if !menu {
                ui.spacing_mut().button_padding.x = 6.0;
            }
            let b = Button::new((RichText::new(simb).font(simbolo(14.0)), t));
            let b = if menu { b.min_size(vec2(180.0, 30.0)).frame_when_inactive(false) } else { b.min_size(vec2(((ui.max_rect().width() - 7.0) / 2.0).floor(), 30.0)) };
            let r = ui.add_enabled(puede, b);
            let r = if ayuda.is_empty() { r } else { r.on_hover_text(ayuda).on_disabled_hover_text(ayuda) };
            if r.clicked() && menu {
                ui.close();
            }
            r.clicked()
        };
        let freno = if let Riesgo::Vital(t) = riesgo { t } else { "" };
        let cuadro = |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| if menu { f(ui) } else { _ = ui.horizontal_wrapped(|ui| f(ui)) };
        cuadro(ui, &mut |ui| {
            if boton(ui, "\u{E711}", tr("Cerrar"), !vital, if vital { freno } else { tr("También con la tecla Supr") }) {
                self.pedir_cierre(g, pid);
            }
            let lista: Vec<_> = foto.procesos.iter().map(|p| (p.pid, p.padre, p.creado)).collect();
            let hijos = arbol(p.pid, &lista);
            if hijos.len() > 1 && (pid.is_some() || menu) && boton(ui, "\u{E8FD}", tr("Cerrar con sus hijos"), !vital, tr("Este y todo lo que ha abierto, sean o no del mismo programa.")) {
                let v: Vec<_> = hijos.iter().filter_map(|h| foto.procesos.iter().find(|p| p.pid == *h)).collect();
                let q: Vec<_> = v.iter().map(|p| p.quien()).collect();
                self.dialogo = Some(match self.riesgo(&q) {
                    Riesgo::Vital(texto) => Dialogo::Vital { nombre: p.nombre.clone(), texto },
                    r => {
                        let mut nombres: Vec<&str> = v.iter().map(|p| p.nombre.as_str()).collect();
                        nombres.sort();
                        nombres.dedup();
                        let mas = if nombres.len() > 8 { trf(" y {} más", &[&(nombres.len() - 8)]) } else { String::new() };
                        nombres.truncate(8);
                        let aviso = if let Riesgo::Cuidado(t) = r { format!("{t}\n\n") } else { String::new() };
                        Dialogo::Seguro { titulo: trf("¿Cerrar {} procesos?", &[&q.len()]), texto: trf("{}Se cortan de golpe y lo que no esté guardado se pierde: {}{}.", &[&aviso, &nombres.join(", "), &mas]), boton: tr("Cerrar todos").into(), orden: Orden::Finalizar { nombre: p.nombre.clone(), procesos: q } }
                    }
                });
            }
            if pid.is_none() && g.tipo != Tipo::Windows && boton(ui, "\u{E72C}", tr("Reiniciar"), riesgo == Riesgo::Libre && !p.ruta.is_empty(), tr("Lo cierra con cuidado y lo abre otra vez.")) {
                match Receta::de(p.pid, &p.ruta) {
                    Some(receta) => {
                        let orden = Orden::Reiniciar { nombre: g.nombre.clone(), receta, ventanas: g.ventanas.iter().map(|v| v.v).collect(), procesos: quienes.clone() };
                        let texto = if g.ventanas.is_empty() { tr("Trabaja en segundo plano: se corta y se vuelve a abrir.") } else { tr("Si tienes algo sin guardar te preguntará antes de cerrarse. No lo fuerzo.") };
                        self.dialogo = Some(Dialogo::Seguro { titulo: trf("¿Reiniciar {}?", &[&g.nombre]), texto: texto.into(), boton: tr("Reiniciar").into(), orden });
                    }
                    None => self.avisar(tr("Windows no deja ver cómo se abrió, así que no podría volver a abrirlo."), true, None),
                }
            }
            if boton(ui, if congelado { "\u{E768}" } else { "\u{E769}" }, if congelado { tr("Reanudar") } else { tr("Poner en pausa") }, congelado || riesgo == Riesgo::Libre, tr("Se queda congelado tal como está y deja de gastar procesador. La memoria no se libera.")) {
                self.mandar(ui.ctx(), Orden::Congelar { nombre: nombre.clone(), procesos: quienes.clone(), si: !congelado });
            }
            let calma = self.p.datos.as_ref().is_some_and(|d| d.pid == p.pid && d.tranquilo);
            if boton(ui, "\u{EC0A}", if calma { tr("Modo normal") } else { tr("Modo tranquilo") }, calma || riesgo == Riesgo::Libre, tr("Solo usa lo que les sobra a los demás. Sirve para que algo pesado no moleste.")) {
                self.mandar(ui.ctx(), Orden::Calmar { nombre: nombre.clone(), procesos: quienes.clone(), si: !calma });
                self.p.datos = None;
            }
            if boton(ui, "\u{E838}", tr("Abrir carpeta"), !p.ruta.is_empty(), "") {
                self.mandar(ui.ctx(), Orden::Ubicacion(p.ruta.clone()));
            }
            if boton(ui, "\u{E946}", tr("Más detalles"), true, tr("Prioridad, núcleos, archivos abiertos, piezas e hilos. También con Intro.")) {
                self.abrir_detalle(ui.ctx(), g, pid);
            }
            if menu && boton(ui, "\u{E8C8}", tr("Copiar ruta"), !p.ruta.is_empty(), "") {
                ui.ctx().copy_text(p.ruta.clone());
            }
        });
    }

    fn ficha(&mut self, ui: &mut Ui, g: &Grupo, pid: Option<u32>) {
        let k = colores(ui.ctx());
        let foto = self.foto.clone();
        let Some(p) = pid.and_then(|x| foto.procesos.iter().find(|p| p.pid == x)).or(g.procesos.first().and_then(|i| foto.procesos.get(*i))) else { return };
        if self.p.datos.as_ref().is_none_or(|d| d.pid != p.pid || d.visto.elapsed().as_secs() > 4) {
            self.p.datos = Some(Datos { pid: p.pid, orden: crate::sistema::nt::orden(p.pid), tranquilo: acciones::tranquilo(p.pid), de_32: de_32_bits(p.pid) == Some(true), visto: Instant::now() });
        }
        if !p.ruta.is_empty() && !self.p.firmas.contains_key(&p.ruta) {
            self.p.firmas.insert(p.ruta.clone(), None);
            let r = p.ruta.clone();
            self.en_segundo_plano(ui.ctx(), move || {
                let f = firma(&r);
                Respuesta::Firma(r, f)
            });
        }
        hoja(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 6.0);
                // El fabricante y la versión están en el propio archivo, también en las de la Tienda.
                let f = self.m.fichas.de(&p.ruta);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                    self.icono(ui, &p.ficha, r);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(Label::new(fuerte(if pid.is_some() { &p.nombre } else { &g.nombre }, 15.5)).wrap());
                        let empresa = f.as_ref().map(|f| f.empresa.clone()).unwrap_or_default();
                        if !empresa.is_empty() {
                            ui.add(Label::new(RichText::new(empresa).small().color(k.tenue)).truncate());
                        }
                    });
                });
                ui.add_space(2.0);
                let sabe = crate::saber::de(&p.nombre, &p.ruta, if pid.is_none() && p.ficha.starts_with("app:") { &g.nombre } else { f.as_ref().map_or("", |f| &f.nombre) }, f.as_ref().map_or("", |f| &f.empresa));
                ui.add(Label::new(&sabe.que).wrap());
                let consejo = match self.riesgo(&if pid.is_some() { vec![p.quien()] } else { self.quienes(g) }) {
                    Riesgo::Vital(t) => ("\u{E72E}", k.mal, t),
                    Riesgo::Cuidado(t) => ("\u{E7BA}", k.aviso, if sabe.si_se_cierra.is_empty() { t } else { sabe.si_se_cierra }),
                    Riesgo::Libre => ("\u{E73E}", k.bien, if sabe.si_se_cierra.is_empty() { tr("Se puede cerrar sin problema para Windows.") } else { sabe.si_se_cierra }),
                };
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new(consejo.0).font(simbolo(14.0)).color(consejo.1));
                    ui.add(Label::new(RichText::new(consejo.2).color(k.tenue)).wrap());
                });
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                self.botones(ui, g, pid, false);
                if !p.ruta.is_empty() && !crate::reglas::es_mio(&p.ruta) && !matches!(self.riesgo(&[p.quien()]), Riesgo::Vital(_)) {
                    let tiene = self.reglas.iter().any(|r| crate::reglas::misma(&r.ruta, &p.ruta));
                    let b = Button::new((RichText::new("\u{E8F4}").font(simbolo(14.0)), tr("Siempre que se abra…"))).selected(tiene).min_size(vec2(ui.available_width(), 30.0));
                    if ui.add(b).on_hover_text(tr("Ponle calma, prioridad o núcleos sin tener que acordarte cada vez.")).clicked() {
                        self.abrir_regla(&p.ruta, if pid.is_some() { &p.nombre } else { &g.nombre });
                    }
                }
                ui.add_space(4.0);
                if pid.is_none() && !g.ventanas.is_empty() {
                    ui.separator();
                    ui.label(fuerte(tr("Ventanas"), 13.0));
                    for v in g.ventanas.iter().take(12) {
                        let t = if v.colgada { trf("{} (no responde)", &[&v.titulo]) } else { v.titulo.clone() };
                        if ui.add(Button::new(t).truncate().frame_when_inactive(false)).on_hover_text(tr("Ir a esta ventana")).clicked() {
                            crate::atajo::delante(v.v as _);
                        }
                    }
                }
                ui.separator();
                let mut dato = |t: &str, v: String| {
                    if !v.is_empty() {
                        ui.horizontal_top(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(86.0, 17.0), Sense::hover());
                            escribir(ui, r.left_top(), Align2::LEFT_TOP, t, FontId::proportional(12.5), k.tenue, 86.0);
                            ui.add(Label::new(RichText::new(v).small()).wrap().selectable(true));
                        });
                    }
                };
                dato(tr("Número"), p.pid.to_string());
                dato(tr("Versión"), f.map(|f| f.version.clone()).unwrap_or_default());
                dato(tr("Abierto hace"), {
                    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
                    duracion((ahora - (p.creado / 10_000_000 - 11_644_473_600)).max(0) as u64)
                });
                dato(tr("Lo abrió"), foto.procesos.iter().find(|x| x.pid == p.padre && x.creado <= p.creado).map(|x| x.nombre.clone()).unwrap_or(tr("Ya está cerrado").into()));
                dato(tr("Reservada"), gigas(p.reservada as f64));
                dato(tr("Hilos"), p.hilos.to_string());
                dato(tr("Recursos"), p.identificadores.to_string());
                dato(tr("Servicios"), p.servicios.iter().map(|s| s.1.clone()).collect::<Vec<_>>().join(", "));
                dato(tr("Memoria"), if p.crece { tr("Lleva media hora subiendo sin parar. Puede ser un fallo del programa: si va lento, reinícialo.").into() } else { String::new() });
                dato(tr("Clase"), if self.p.datos.as_ref().is_some_and(|d| d.de_32) { tr("De 32 bits: un programa antiguo").into() } else { String::new() });
                dato(tr("Firmado por"), match self.p.firmas.get(&p.ruta) {
                    Some(Some(Firma::De(n))) => n.clone(),
                    Some(Some(Firma::Sin)) => tr("Nadie. Pasa con muchos programas pequeños; desconfía si no sabes de dónde ha salido.").into(),
                    Some(Some(Firma::Mala)) => tr("La firma no vale: ha caducado o han cambiado el archivo.").into(),
                    _ => String::new(),
                });
                dato(tr("Archivo"), p.ruta.clone());
                let orden = self.p.datos.as_ref().and_then(|d| d.orden.clone());
                dato(tr("Se abrió con"), orden.clone().unwrap_or(tr("Hace falta permiso de administrador para verlo.").into()));
                if let Some(o) = orden.filter(|o| !o.is_empty())
                    && ui.button(tr("Copiar cómo se abrió")).clicked()
                {
                    ui.ctx().copy_text(o);
                }
            });
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn foto(v: &[(&str, f32, Tipo)]) -> Foto {
        Foto { grupos: v.iter().map(|(n, cpu, tipo)| Grupo { clave: n.to_string(), nombre: n.to_string(), ficha: String::new(), tipo: *tipo, procesos: vec![], ventanas: vec![], uso: Uso { cpu: *cpu, ..Default::default() } }).collect(), ..Default::default() }
    }

    #[test]
    fn orden_de_la_lista() {
        let f = foto(&[("b", 0.01, Tipo::Fondo), ("a", 0.02, Tipo::Windows), ("Á1", 9.0, Tipo::Abierta), ("z", 50.0, Tipo::Fondo)]);
        assert_eq!(ordenada(&f, 1), ["z", "Á1", "a", "b"], "los parados, por nombre");
        assert_eq!(ordenada(&f, 0), ["Á1", "b", "z", "a"]);
    }

    #[test]
    fn el_arbol() {
        let p = |pid: u32, padre: u32, cpu: f32| crate::muestreo::Proceso { pid, padre, creado: pid as i64, nombre: format!("p{pid}"), uso: Uso { cpu, ..Default::default() }, ..Default::default() };
        // El 9 dice ser hijo del 20, que es más nuevo: el número se ha reutilizado. El 7 es hijo de uno que ya no está.
        let mut f = Foto { procesos: vec![p(1, 0, 1.0), p(2, 1, 0.0), p(3, 2, 50.0), p(4, 1, 20.0), p(7, 999, 9.0), p(9, 20, 0.0), p(20, 20, 0.0)], ..Default::default() };
        let ver = |f: &Foto, antes: &[Quien]| ramas(f, 1, antes, false).iter().map(|r| (f.procesos[r.proceso].pid, r.nivel)).collect::<Vec<_>>();
        let v = ver(&f, &[]);
        assert_eq!(v, [(1, 0), (2, 1), (3, 2), (4, 1), (7, 0), (20, 0), (9, 0)], "manda lo que suma la rama");
        let antes: Vec<Quien> = v.iter().map(|x| (x.0, x.0 as i64)).collect();
        f.procesos[4].uso.cpu = 99.0;
        assert_eq!(ver(&f, &antes), v, "quieta");
        assert_eq!(ver(&f, &[])[0], (7, 0));
        let lista = ramas(&f, 1, &[], true);
        assert!(lista.iter().all(|r| r.nivel == 0 && !r.hijos) && lista.len() == 7);
        assert_eq!(f.procesos[lista[1].proceso].pid, 3, "en la lista cuenta lo suyo");
    }

    #[test]
    fn elegir_varios() {
        let c = |n: &str| (n.to_string(), None);
        let filas: Vec<Option<Clave>> = vec![Some(c("a")), None, Some(c("b")), Some(c("d"))];
        let mut e = Estado::default();
        e.pulsar(c("a"), Modifiers::NONE, &filas);
        assert!(e.varios.is_empty() && e.esta(&c("a")));
        e.pulsar(c("d"), Modifiers::COMMAND, &filas);
        assert_eq!(e.varios, [c("a"), c("d")]);
        e.pulsar(c("a"), Modifiers::COMMAND, &filas);
        assert_eq!((e.varios.clone(), e.elegido.clone()), (vec![c("d")], Some(c("d"))));
        e.pulsar(c("a"), Modifiers::SHIFT, &filas);
        assert_eq!(e.varios, [c("a"), c("b"), c("d")]);
        e.pulsar(c("b"), Modifiers::NONE, &filas);
        assert!(e.varios.is_empty() && e.esta(&c("b")) && !e.esta(&c("a")));
    }

    #[test]
    fn la_lista_no_salta() {
        let mut e = Estado::default();
        e.ordenar(&foto(&[("a", 9.0, Tipo::Fondo), ("b", 5.0, Tipo::Fondo), ("c", 1.0, Tipo::Fondo)]), 1, 0);
        e.quieta = true;
        e.ordenar(&foto(&[("d", 99.0, Tipo::Fondo), ("b", 50.0, Tipo::Fondo), ("a", 0.0, Tipo::Fondo)]), 1, 0);
        assert_eq!(e.lista, ["a", "b", "d"]);
        e.quieta = false;
        e.ordenar(&foto(&[("d", 99.0, Tipo::Fondo), ("b", 50.0, Tipo::Fondo), ("a", 0.0, Tipo::Fondo)]), 1, 0);
        assert_eq!(e.lista, ["d", "b", "a"]);
    }
}
