//! Ventana con lo de dentro de un programa. Es para quien lo busca: se abre con «Más detalles» o con Intro.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::*;

use super::estilo::*;
use super::{App, Orden, Respuesta};
use crate::acciones::{PRIORIDADES, Quien, Riesgo};
use crate::formato::*;
use crate::idiomas::{tr, trf};
use crate::muestreo::Grupo;
use crate::sistema::detalle::{Detalle, detalle, nucleos, prioridad};

#[derive(Clone, Copy, PartialEq)]
enum Parte {
    Ritmo,
    Archivos,
    Piezas,
    Hilos,
}

pub struct Estado {
    quien: Quien,
    nombre: String,
    parte: Parte,
    buscar: String,
    datos: Option<Detalle>,
    /// Lo que gasta cada hilo, comparando con la vez anterior.
    gasto: HashMap<u32, f32>,
    llegada: Instant,
    pedido: Instant,
    /// Prioridad y núcleos, y cuándo se miraron.
    ritmo: (Option<u32>, Option<(u64, u64)>, Instant),
}

impl Estado {
    pub fn llega(&mut self, q: Quien, d: Detalle) {
        if q != self.quien {
            return;
        }
        let ms = self.llegada.elapsed().as_secs_f32() * 1000.0;
        if let Some(a) = &self.datos {
            // Cada unidad son 100 ns: 10 000 por milisegundo de un hilo entero.
            self.gasto = d.hilos.iter().map(|(h, _)| (h.tid, a.hilos.iter().find(|x| x.0.tid == h.tid).map_or(0.0, |x| h.cpu.saturating_sub(x.0.cpu) as f32 / 100.0 / ms).min(100.0))).collect();
        }
        self.llegada = Instant::now();
        self.datos = Some(d);
    }

    pub fn repasar(&mut self) {
        self.ritmo = (prioridad(self.quien.0), nucleos(self.quien.0), Instant::now());
    }
}

impl App {
    pub fn abrir_detalle(&mut self, ctx: &Context, g: &Grupo, pid: Option<u32>) {
        let foto = self.foto.clone();
        let Some(p) = pid.and_then(|x| foto.procesos.iter().find(|p| p.pid == x)).or(g.procesos.first().and_then(|i| foto.procesos.get(*i))) else { return };
        let parte = self.d.as_ref().map_or(Parte::Ritmo, |d| d.parte);
        let mut e = Estado { quien: p.quien(), nombre: format!("{} ({})", p.nombre, p.pid), parte, buscar: String::new(), datos: None, gasto: HashMap::new(), llegada: Instant::now(), pedido: Instant::now(), ritmo: (None, None, Instant::now()) };
        e.repasar();
        self.d = Some(e);
        self.pedir_detalle(ctx);
    }

    fn pedir_detalle(&mut self, ctx: &Context) {
        if let Some(d) = &mut self.d {
            d.pedido = Instant::now();
            let q = d.quien;
            self.en_segundo_plano(ctx, move || Respuesta::Detalle(q, detalle(q.0)));
        }
    }

    pub fn ventana_detalle(&mut self, ctx: &Context) {
        let Some(mut d) = self.d.take() else { return };
        let k = colores(ctx);
        if !self.foto.procesos.iter().any(|p| p.quien() == d.quien) {
            self.avisar(trf("{} se ha cerrado.", &[&d.nombre]), false, None);
            return;
        }
        if d.datos.is_some() && d.parte != Parte::Ritmo && d.pedido.elapsed() > Duration::from_secs(if d.parte == Parte::Hilos { 2 } else { 5 }) {
            self.d = Some(d);
            self.pedir_detalle(ctx);
            d = self.d.take().unwrap();
        }
        if d.ritmo.2.elapsed() > Duration::from_secs(3) {
            d.repasar();
        }
        let mut abierta = true;
        let mut orden = None;
        let riesgo = self.riesgo(&[d.quien]);
        Window::new(fuerte(&d.nombre, 15.0)).id(Id::unique("detalle")).open(&mut abierta).collapsible(false).default_size([620.0, 440.0]).pivot(Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (p, t) in [(Parte::Ritmo, tr("Prioridad y núcleos")), (Parte::Archivos, tr("Archivos abiertos")), (Parte::Piezas, tr("Piezas")), (Parte::Hilos, tr("Hilos"))] {
                    if ui.add(Button::new(t).selected(d.parte == p)).clicked() {
                        d.parte = p;
                        d.buscar.clear();
                    }
                }
            });
            ui.add_space(4.0);
            if d.parte == Parte::Ritmo {
                self.ritmo(ui, &d, riesgo, &mut orden);
                ui.allocate_space(ui.available_size());
                return;
            }
            let frase = match d.parte {
                Parte::Archivos => tr("Lo que tiene abierto ahora mismo. Por eso Windows no deja borrarlo o moverlo."),
                Parte::Piezas => tr("Archivos de programa que ha cargado para funcionar: suyos, de Windows y de otros, como antivirus o controladores."),
                _ => tr("Las tareas que lleva a la vez. El gasto es de un hilo del procesador."),
            };
            ui.add(Label::new(RichText::new(frase).small().color(k.tenue)).wrap());
            let Some(x) = &d.datos else {
                ui.spinner();
                ui.allocate_space(ui.available_size());
                return;
            };
            // Cada fila: texto, segunda parte a la derecha, y lo que se copia.
            let filas: Option<Vec<(String, String, String)>> = match d.parte {
                Parte::Archivos => x.archivos.as_ref().map(|v| v.iter().map(|r| (r.rsplit_once('\\').map_or(r.clone(), |(carpeta, n)| if n.is_empty() { r.clone() } else { format!("{n}  ·  {carpeta}") }), String::new(), r.clone())).collect()),
                Parte::Piezas => x.piezas.as_ref().map(|v| v.iter().map(|(n, r, t)| (format!("{n}  ·  {r}"), gigas(*t as f64), r.clone())).collect()),
                _ => {
                    let mut v: Vec<_> = x.hilos.iter().map(|(h, n)| (d.gasto.get(&h.tid).copied().unwrap_or(0.0), h, n)).collect();
                    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cpu.cmp(&a.1.cpu)));
                    Some(v.into_iter().map(|(g, h, n)| (format!("{}{}  ·  {}", h.tid, if n.is_empty() { String::new() } else { format!("  ·  {n}") }, if h.parado { tr("En pausa") } else if h.activo { tr("Trabajando") } else { tr("Esperando") }), format!("{}  ·  {}", trf("prioridad {}", &[&h.prioridad]), tanto(g)), h.tid.to_string())).collect())
                }
            };
            let Some(filas) = filas else {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(tr("Hace falta permiso de administrador para verlo.")).color(k.tenue)));
                ui.allocate_space(ui.available_size());
                return;
            };
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut d.buscar).hint_text(tr("Buscar")).desired_width(240.0).margin(Margin::symmetric(10, 6)));
                ui.label(RichText::new(filas.len().to_string()).color(k.tenue));
            });
            let busca = llano(d.buscar.trim());
            let v: Vec<_> = filas.into_iter().filter(|f| busca.is_empty() || llano(&f.0).contains(&busca)).collect();
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 26.0, v.len(), |ui, rango| {
                for (t, der, copia) in &v[rango] {
                    let (r, s) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 26.0), Sense::click());
                    s.widget_info(|| WidgetInfo::labeled(Role::Button, true, t));
                    if s.hovered() {
                        ui.painter().rect_filled(r, 4.0, k.realce);
                    }
                    let z = escribir(ui, pos2(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, der, FontId::proportional(12.5), k.tenue, 200.0);
                    escribir(ui, pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, t, FontId::proportional(13.0), k.tinta, z.left() - r.left() - 16.0);
                    if s.on_hover_text(format!("{t}\n{}", tr("Pulsa para copiarlo"))).clicked() {
                        ui.ctx().copy_text(copia.clone());
                        self.avisar(tr("Copiado."), false, None);
                    }
                }
            });
        });
        if let Some(o) = orden {
            self.mandar(ctx, o);
        }
        if abierta && !(self.dialogo.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))) {
            self.d = Some(d);
        }
    }

    fn ritmo(&self, ui: &mut Ui, d: &Estado, riesgo: Riesgo, orden: &mut Option<Orden>) {
        let k = colores(ui.ctx());
        let explica = |ui: &mut Ui, t: &str| _ = ui.add(Label::new(RichText::new(t).color(k.tenue)).wrap());
        let puede = !matches!(riesgo, Riesgo::Vital(_));
        if let Riesgo::Vital(t) | Riesgo::Cuidado(t) = riesgo {
            explica(ui, t);
        }
        ui.label(fuerte(tr("Prioridad"), 14.5));
        explica(ui, tr("Quién pasa primero cuando hay cola. Súbela solo si algo va a tirones, y bájala a lo que moleste. Al cerrar el programa vuelve a lo normal."));
        ui.horizontal_wrapped(|ui| {
            for (cual, n) in PRIORIDADES {
                let n = tr(n);
                if ui.add_enabled(puede, Button::new(n).selected(d.ritmo.0 == Some(cual))).clicked() && d.ritmo.0 != Some(cual) {
                    *orden = Some(Orden::Priorizar { nombre: d.nombre.clone(), quien: d.quien, cual });
                }
            }
        });
        ui.add_space(8.0);
        ui.label(fuerte(tr("Núcleos que puede usar"), 14.5));
        let Some((suyos, todos)) = d.ritmo.1 else {
            explica(ui, tr("Hace falta permiso de administrador para verlo."));
            return;
        };
        explica(ui, tr("Quítale algunos para que no acapare el equipo. Casi siempre lo mejor es dejarlos todos."));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for i in (0..64).filter(|i| todos >> i & 1 == 1) {
                let si = suyos >> i & 1 == 1;
                let nuevo = suyos ^ 1 << i;
                // El último no se puede quitar.
                if ui.add_enabled(puede && nuevo != 0, Button::new((i + 1).to_string()).selected(si).min_size(vec2(38.0, 28.0))).clicked() {
                    *orden = Some(Orden::Repartir { nombre: d.nombre.clone(), quien: d.quien, nucleos: nuevo });
                }
            }
        });
        if ui.add_enabled(puede && suyos != todos, Button::new(tr("Todos"))).clicked() {
            *orden = Some(Orden::Repartir { nombre: d.nombre.clone(), quien: d.quien, nucleos: todos });
        }
    }
}
