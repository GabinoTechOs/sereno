//! Lo primero que se ve: si va todo bien y, si no, por qué.

use crate::idiomas::{tr, trf};
use eframe::egui::*;

use super::estilo::*;
use super::farol::Animo;
use super::graficas::mini;
use super::{App, Pagina};
use crate::diagnostico::Nivel;
use crate::formato::*;
use crate::muestreo::{MEDIDAS, Punto};

/// Valor de una medida, tal y como se lee.
pub fn cifra(i: usize, x: f32) -> String {
    match i {
        3 => bits(x as f64),
        _ => tanto(x),
    }
}

/// Lo que gasta un programa. La memoria y el disco van en bytes.
pub fn cifra_de_programa(i: usize, x: f32) -> String {
    match i {
        1 => gigas(x as f64),
        2 => por_segundo(x as f64),
        3 => bits(x as f64),
        _ => tanto(x),
    }
}

pub fn techo(i: usize, ultimos: &[std::sync::Arc<Punto>]) -> f32 {
    if i == 3 { super::graficas::tope(ultimos.iter().map(|p| p.v[3]).fold(0.0, f32::max), 125_000.0) } else { 100.0 }
}

impl App {
    /// Las cinco medidas, siempre a la vista. Al pulsar una se ordena la lista por ella.
    pub fn tira(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        let ultimos = self.ultimos(62);
        let Some(u) = ultimos.last().cloned() else { return };
        let ancho = (ui.available_width() - 4.0 * 8.0) / 5.0;
        let mut elegida = None;
        ui.horizontal(|ui| {
            for i in 0..5 {
                let (r, s) = ui.allocate_exact_size(vec2(ancho, 74.0), Sense::click());
                let aqui = self.pagina == Pagina::Programas && self.aj.orden == i + 1;
                let valor = cifra(i, u.v[i]);
                s.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}: {valor}", tr(MEDIDAS[i]))));
                let p = ui.painter();
                p.rect(r, 10.0, if s.hovered() { k.realce } else { k.hoja }, Stroke::new(if aqui { 2.0 } else { 1.0 }, if aqui { k.medidas[i] } else { k.linea }), StrokeKind::Inside);
                // Si no caben en una línea, la cifra baja debajo del nombre.
                let junto = ancho > 172.0;
                let izq = if junto { r.left() + 3.0 } else { r.left() + ancho * 0.55 };
                mini(ui, Rect::from_min_max(pos2(izq, r.top() + 42.0), r.max - vec2(3.0, 4.0)), ultimos.iter().map(|p| (p.hora, p.v[i])).collect(), k.medidas[i], techo(i, &ultimos), None);
                ui.painter().circle_filled(pos2(r.left() + 14.0, r.top() + 18.0), 4.0, k.medidas[i]);
                escribir(ui, pos2(r.left() + 24.0, r.top() + 18.0), Align2::LEFT_CENTER, tr(MEDIDAS[i]), FontId::proportional(13.0), k.tenue, if junto { ancho - 100.0 } else { ancho - 30.0 });
                let (donde, lado) = if junto { (pos2(r.right() - 11.0, r.top() + 18.0), Align2::RIGHT_CENTER) } else { (pos2(r.left() + 10.0, r.top() + 46.0), Align2::LEFT_CENTER) };
                escribir(ui, donde, lado, &valor, negrita(if junto { 17.0 } else { 15.0 }), k.tinta, 90.0);
                if s.on_hover_text(trf("Ver quién usa más: {}", &[&(tr(MEDIDAS[i]).to_lowercase())])).clicked() {
                    elegida = Some(i);
                }
            }
        });
        if let Some(i) = elegida {
            self.ir(ui.ctx(), crate::diagnostico::Ir::Ordenar(i));
        }
    }

    pub fn resumen(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        let animo = self.animo();
        let hora = super::graficas::hora_local(std::time::SystemTime::now());
        let hora = hora.rsplit_once(':').map_or("", |h| h.0);
        let canto = if hora.starts_with("1:") { trf("La {} y todo sereno", &[&hora]) } else { trf("Las {} y todo sereno", &[&hora]) };
        let (t, frase) = match animo {
            Animo::Dormido => (tr("He parado la ronda").to_string(), tr("No miro el equipo hasta que me despiertes en Ajustes.")),
            // Como cantaban los serenos al dar la hora.
            Animo::Tranquilo => (canto.clone(), tr("Tu PC descansa. No hay nada que hacer.")),
            Animo::Ocupado => (canto.clone(), tr("Hay faena, pero tu PC va sobrado.")),
            Animo::Atento => (tr("He visto algo").into(), tr("No es grave, pero échale un ojo.")),
            Animo::Alarmado => (tr("Algo está frenando tu PC").into(), tr("Yo empezaría por lo primero de la lista.")),
        };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(62.0, 62.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 31.0, NOCHE);
            super::farol::farol(ui.painter(), r.shrink(8.0), animo, METAL, self.parpadea(ui.ctx()));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.add_space(5.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(fuerte(t, 25.0));
                ui.label(RichText::new(frase).size(14.5).color(k.tenue));
            });
        });
        ui.add_space(6.0);
        self.tira(ui);
        ui.add_space(6.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut ir = None;
            for h in self.hallazgos.clone() {
                hoja(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (s, c) = match h.nivel {
                            Nivel::Grave => ("\u{E783}", k.mal),
                            Nivel::Atento => ("\u{E7BA}", k.aviso),
                            Nivel::Consejo => ("\u{E946}", k.tenue),
                        };
                        ui.label(RichText::new(s).font(simbolo(20.0)).color(c));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some((t, a)) = &h.boton
                                && ui.button(*t).clicked()
                            {
                                ir = Some(a.clone());
                            }
                            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(fuerte(&h.titulo, 14.5));
                                ui.add(Label::new(RichText::new(&h.detalle).color(k.tenue)).wrap());
                            });
                        });
                    });
                });
            }
            ui.add_space(4.0);
            ui.label(fuerte(tr("Quién está usando el PC"), 16.0));
            self.los_que_mas(ui, &mut ir);
            if let Some(a) = ir {
                self.ir(ui.ctx(), a);
            }
        });
    }

    fn los_que_mas(&mut self, ui: &mut Ui, ir: &mut Option<crate::diagnostico::Ir>) {
        let k = colores(ui.ctx());
        let foto = self.foto.clone();
        let ancho = (ui.available_width() - 2.0 * 8.0) / 3.0;
        ui.horizontal_top(|ui| {
            for i in [0usize, 1, 4] {
                ui.allocate_ui_with_layout(vec2(ancho, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    hoja(ui, |ui| {
                        ui.set_width(ancho - 30.0);
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(RichText::new(tr(MEDIDAS[i])).color(k.tenue));
                        let valor = |g: &crate::muestreo::Grupo| [g.uso.cpu, g.uso.memoria as f32, 0.0, 0.0, g.uso.gpu][i];
                        let mut v: Vec<_> = foto.grupos.iter().collect();
                        v.sort_by(|a, b| valor(b).total_cmp(&valor(a)));
                        let maximo = if i == 1 { foto.memoria.total as f32 } else { 100.0 };
                        for g in v.iter().take(5) {
                            let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                            s.widget_info(|| WidgetInfo::labeled(Role::Button, true, &g.nombre));
                            if s.hovered() {
                                ui.painter().rect_filled(r.expand2(vec2(6.0, 0.0)), 6.0, k.realce);
                            }
                            self.icono(ui, &g.ficha, Rect::from_center_size(pos2(r.left() + 9.0, r.center().y - 2.0), vec2(18.0, 18.0)));
                            let c = escribir(ui, pos2(r.right(), r.top() + 14.0), Align2::RIGHT_CENTER, &cifra_de_programa(i, valor(g)), negrita(13.5), k.tinta, 90.0);
                            escribir(ui, pos2(r.left() + 26.0, r.top() + 14.0), Align2::LEFT_CENTER, &g.nombre, FontId::proportional(13.5), k.tinta, c.left() - r.left() - 34.0);
                            let b = Rect::from_min_max(pos2(r.left() + 26.0, r.bottom() - 7.0), pos2(r.right(), r.bottom() - 4.0));
                            ui.painter().rect_filled(b, 1.5, k.linea);
                            ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(b.width() * (valor(g) / maximo).clamp(0.0, 1.0), 3.0)), 1.5, k.medidas[i]);
                            if s.clicked() {
                                *ir = Some(crate::diagnostico::Ir::Programa(g.clave.clone()));
                            }
                        }
                    });
                });
            }
        });
    }
}
