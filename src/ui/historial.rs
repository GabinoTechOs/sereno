//! Qué ha pasado: la última hora con detalle, los últimos 30 días por minutos, y quién gastaba en cada momento.

use crate::idiomas::{tr, trf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::*;

use super::estilo::*;
use super::graficas::{Serie, TRAMOS, dia_y_hora, grande, hora_local, tope};
use super::resumen::{cifra, cifra_de_programa};
use super::{App, Dialogo, Orden, Respuesta, titulo};
use crate::formato::gigas;
use crate::muestreo::{MEDIDAS, Punto};

pub struct Estado {
    medida: usize,
    tramo: usize,
    fijada: Option<SystemTime>,
    ultima: Option<SystemTime>,
    /// Lo leído del disco: de cuántos segundos es, cuándo se pidió, y las lecturas cuando llegan.
    pub largo: Option<(u64, Instant, Arc<Vec<Arc<Punto>>>)>,
    ocupa: Option<(Instant, u64)>,
}

impl Estado {
    pub fn olvidar(&mut self) {
        (self.largo, self.ocupa, self.fijada, self.ultima) = (None, None, None, None);
    }
}

impl Default for Estado {
    fn default() -> Self {
        Estado { medida: 0, tramo: 2, fijada: None, ultima: None, largo: None, ocupa: None }
    }
}

impl App {
    pub fn historial(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        titulo(ui, tr("Qué ha pasado"), tr("¿El PC se ha atascado hace un rato? Pasa el ratón por la gráfica y mira quién era. Pulsa para dejarlo fijo."));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, m) in MEDIDAS.iter().enumerate() {
                if ui.add(Button::new(tr(m)).selected(self.h.medida == i)).clicked() {
                    self.h.medida = i;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (i, t) in TRAMOS.iter().enumerate().skip(1).rev() {
                    if ui.add(Button::new(tr(t.0)).selected(self.h.tramo == i)).clicked() {
                        self.h.tramo = i;
                    }
                }
            });
        });
        let i = self.h.medida;
        let tramo = TRAMOS[self.h.tramo].1;
        let largo = tramo > 3600.0;
        let h = if largo { self.guardadas(ui.ctx(), tramo as u64) } else { Arc::new(self.ultimos(tramo as u64 + 5)) };
        let techo = if i == 3 { tope(h.iter().map(|p| p.v[3]).fold(0.0, f32::max), 125_000.0) } else { 100.0 };
        let (r, t) = hoja(ui, |ui| grande(ui, 230.0, &[Serie { nombre: tr(MEDIDAS[i]), color: k.medidas[i], puntos: h.iter().map(|p| (p.hora, p.v[i])).collect() }], tramo, techo, None, &|x| cifra(i, x)));
        if r.clicked() {
            self.h.fijada = if self.h.fijada.is_some() { None } else { t };
        }
        if let Some(t) = t {
            self.h.ultima = Some(t);
        }
        ui.add_space(4.0);
        // Se junta lo de unos segundos alrededor: en una sola lectura puede faltar alguien.
        let cuando = self.h.fijada.or(t).or(self.h.ultima);
        let mirar = cuando.unwrap_or(h.last().map_or(SystemTime::now(), |p| p.hora));
        let lejos = |a: SystemTime| a.duration_since(mirar).unwrap_or_else(|e| e.duration());
        let cerca: Vec<_> = h.iter().filter(|p| lejos(p.hora) <= Duration::from_secs(if largo { 30 } else { 3 })).collect();
        let mut v: Vec<(&str, &str, f32)> = vec![];
        for p in &cerca {
            for (n, f, u) in &p.destacan {
                match v.iter_mut().find(|x| x.0 == &**n) {
                    Some(x) => x.2 += u[i] / cerca.len() as f32,
                    None => v.push((n, f, u[i] / cerca.len() as f32)),
                }
            }
        }
        v.retain(|x| x.2 > 0.05);
        v.sort_by(|a, b| b.2.total_cmp(&a.2));
        hoja(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.horizontal(|ui| {
                ui.label(fuerte(if largo { dia_y_hora(mirar) } else { trf("A las {}", &[&hora_local(mirar)]) }, 16.0));
                if self.h.fijada.is_some() && ui.button(tr("Soltar")).clicked() {
                    self.h.fijada = None;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.guardar_historial(ui));
            });
            ui.add_space(4.0);
            if v.is_empty() {
                ui.label(RichText::new(tr("En ese momento nadie gastaba nada que destacar.")).color(k.tenue));
            }
            let mayor = v.first().map_or(1.0, |x| x.2).max(0.001);
            for (n, f, x) in v.into_iter().take(8) {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                self.icono(ui, f, Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), vec2(18.0, 18.0)));
                escribir(ui, pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, n, FontId::proportional(14.0), k.tinta, 230.0);
                let b = Rect::from_min_max(pos2(r.left() + 270.0, r.center().y - 5.0), pos2(r.right() - 90.0, r.center().y + 5.0));
                ui.painter().rect_filled(Rect::from_min_size(b.min, vec2((b.width() * x / mayor).max(2.0), 10.0)), 3.0, k.medidas[i]);
                escribir(ui, pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, &cifra_de_programa(i, x), negrita(13.5), k.tinta, 85.0);
            }
        });
    }

    /// Lo del disco más lo último de la memoria, que todavía no se ha escrito. Se vuelve a leer cada minuto.
    fn guardadas(&mut self, ctx: &Context, s: u64) -> Arc<Vec<Arc<Punto>>> {
        if self.h.largo.as_ref().is_none_or(|l| l.0 != s || l.1.elapsed() > Duration::from_secs(60)) {
            let antes = self.h.largo.take().filter(|l| l.0 == s).map(|l| l.2).unwrap_or_default();
            self.h.largo = Some((s, Instant::now(), antes));
            let ultimos = self.ultimos(3600);
            self.en_segundo_plano(ctx, move || {
                let mut v = crate::historial::leer(s);
                let hasta = v.last().map(|p| p.hora + Duration::from_secs(60));
                v.extend(ultimos.into_iter().filter(|p| hasta.is_none_or(|h| p.hora > h)));
                Respuesta::Historial(s, Arc::new(v))
            });
        }
        self.h.largo.as_ref().unwrap().2.clone()
    }

    fn guardar_historial(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        if self.h.ocupa.is_none_or(|o| o.0.elapsed() > Duration::from_secs(20)) {
            self.h.ocupa = Some((Instant::now(), crate::historial::ocupa()));
        }
        let (si, ocupa) = (self.aj.historial, self.h.ocupa.map_or(0, |o| o.1));
        if interruptor(ui, si, true, tr("Guardar 30 días")).on_hover_text(tr("Apunta en este PC, y en ningún otro sitio, qué programas gastaban más en cada minuto. Solo mientras Sereno está abierto o junto al reloj.")).clicked() {
            self.aj.historial = !si;
            self.m.guardar.store(!si, Relaxed);
            self.h.ocupa = None;
            if let Err(e) = self.aj.guardar() {
                self.avisar(e, true, None);
            }
            crate::bandeja::repasar();
        }
        ui.label(RichText::new(tr("Guardar 30 días")).small());
        if ocupa > 0 {
            if ui.button(RichText::new(tr("Borrar")).small()).on_hover_text(tr("Borra del disco todo el historial guardado")).clicked() {
                self.dialogo = Some(Dialogo::Seguro { titulo: tr("¿Borrar el historial?").into(), texto: tr("Se borra lo que hay guardado en este PC. No se puede recuperar.").into(), boton: tr("Borrar").into(), orden: Orden::BorrarHistorial });
            }
            ui.label(RichText::new(trf("Ocupa {}", &[&gigas(ocupa as f64)])).small().color(k.tenue));
        }
    }
}
