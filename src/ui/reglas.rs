//! Lo que se le hace a un programa siempre que se abre: la pregunta y la lista de Ajustes.

use eframe::egui::*;

use super::App;
use super::estilo::*;
use crate::acciones::PRIORIDADES;
use crate::idiomas::{tr, trf};
use crate::reglas::{self, Regla, SIN_PODER, misma};

impl App {
    pub fn abrir_regla(&mut self, ruta: &str, nombre: &str) {
        self.reglas = reglas::leer();
        self.regla = Some(self.reglas.iter().find(|r| misma(&r.ruta, ruta)).cloned().unwrap_or(Regla { ruta: ruta.into(), nombre: nombre.into(), ..Default::default() }));
    }

    pub fn ventana_regla(&mut self, ctx: &Context) {
        let Some(mut r) = self.regla.take() else { return };
        let k = colores(ctx);
        let hilos = self.m.fijo.hilos;
        let habia = self.reglas.iter().any(|x| misma(&x.ruta, &r.ruta));
        // Una pieza de Windows se puede calmar, pero no cerrar cada vez que salga.
        let libre = crate::acciones::riesgo(u32::MAX - 1, r.ruta.rsplit('\\').next().unwrap_or(""), &r.ruta) == crate::acciones::Riesgo::Libre;
        let (mut sigue, mut poner) = (true, None);
        let m = Modal::new(Id::unique("regla")).frame(Frame::popup(&ctx.global_style()).inner_margin(Margin::same(18))).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(fuerte(trf("Siempre que se abra {}", &[&r.nombre]), 18.0));
            ui.add(Label::new(RichText::new(tr("Se cumple mientras este programa esté abierto o tenga su icono junto al reloj.")).color(k.tenue)).wrap());
            ui.add_space(6.0);
            let fila = |ui: &mut Ui, si: &mut bool, puede: bool, t: &str, que: &str| {
                ui.horizontal(|ui| {
                    if interruptor(ui, *si, puede, t).clicked() {
                        *si = !*si;
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(fuerte(t, 14.0));
                        ui.add(Label::new(RichText::new(que).small().color(k.tenue)).wrap());
                    });
                });
                ui.add_space(6.0);
            };
            fila(ui, &mut r.tranquilo, !r.cerrar, tr("Modo tranquilo"), tr("Solo usa lo que les sobra a los demás. Sirve para que algo pesado no moleste."));
            fila(ui, &mut r.cerrar, libre, tr("No dejar que se abra"), tr("Lo cierra en cuanto aparece. Si ya está abierto, no lo toca."));
            ui.add_enabled_ui(!r.cerrar, |ui| {
                ui.add_enabled_ui(!r.tranquilo, |ui| {
                    ui.label(fuerte(tr("Prioridad"), 14.0));
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut r.prioridad, None, tr("La suya"));
                        for (cual, n) in PRIORIDADES {
                            ui.selectable_value(&mut r.prioridad, Some(cual), tr(n));
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(fuerte(tr("Núcleos que puede usar"), 14.0));
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut r.nucleos, None, tr("Todos"));
                    for (parte, n) in [(2, tr("La mitad")), (4, tr("Un cuarto"))] {
                        if hilos >= parte * 2 {
                            ui.selectable_value(&mut r.nucleos, Some(hilos / parte), n);
                        }
                    }
                });
            });
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if principal(ui, tr("Guardar"), false).clicked() {
                    poner = Some(r.clone());
                }
                if habia && ui.button(tr("Quitar la regla")).clicked() {
                    poner = Some(Regla { ruta: r.ruta.clone(), ..Default::default() });
                }
                sigue &= !ui.button(tr("Cancelar")).clicked();
            });
        });
        if let Some(r) = poner {
            self.guardar_regla(r);
        } else if sigue && !m.should_close() {
            self.regla = Some(r);
        }
    }

    fn guardar_regla(&mut self, r: Regla) {
        match reglas::poner(r) {
            Ok(v) => {
                self.reglas = v;
                self.m.ahora();
                self.avisar(tr("Guardado."), false, None);
            }
            Err(e) => self.avisar(e, true, None),
        }
    }

    pub fn lista_de_reglas(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        hoja(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(fuerte(tr("Reglas"), 16.0));
            ui.add(Label::new(RichText::new(tr("Lo que hago cada vez que se abre un programa. Se ponen en Programas: pulsa uno y elige «Siempre que se abra…».")).color(k.tenue)).wrap());
            let sin = SIN_PODER.lock().unwrap().clone();
            let (mut abrir, mut quitar) = (None, None);
            for r in &self.reglas {
                ui.push_id(&r.ruta, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(tr("Quitar")).clicked() {
                                quitar = Some(Regla { ruta: r.ruta.clone(), ..Default::default() });
                            }
                            if ui.button(tr("Cambiar")).clicked() {
                                abrir = Some(r.clone());
                            }
                            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(fuerte(&r.nombre, 14.0));
                                let mut v = vec![];
                                if r.cerrar {
                                    v.push(tr("No dejar que se abra").to_string());
                                } else {
                                    if r.tranquilo {
                                        v.push(tr("Modo tranquilo").into());
                                    } else if let Some(p) = r.prioridad.and_then(|p| PRIORIDADES.iter().find(|x| x.0 == p)) {
                                        v.push(format!("{}: {}", tr("Prioridad"), tr(p.1)));
                                    }
                                    v.extend(r.nucleos.map(|n| trf("{} núcleos como mucho", &[&n])));
                                }
                                if sin.contains(&r.ruta) {
                                    v.push(tr("Windows no me deja: funciona con permiso de administrador.").into());
                                }
                                ui.add(Label::new(RichText::new(v.join(" · ")).small().color(k.tenue)).wrap());
                            });
                        });
                    });
                });
            }
            if let Some(r) = quitar {
                self.guardar_regla(r);
            }
            if abrir.is_some() {
                self.regla = abrir;
            }
        });
    }
}
