//! La primera vez: tres pasos cortos que se pueda saltar. Se vuelve a ver desde Ajustes.

use eframe::egui::*;

use super::App;
use super::estilo::*;
use super::farol::{Animo, farol};
use crate::acciones;
use crate::ajustes::Tema;
use crate::idiomas::{tr, trf};

pub const PAGINA_DEL_PROYECTO: &str = "https://github.com/GabinoTechOs/sereno";
const PASOS: u8 = 3;

impl App {
    pub fn elegir_idioma(ui: &mut Ui, idioma: &mut String) {
        ui.horizontal_wrapped(|ui| {
            use crate::idiomas::{IDIOMAS, actual};
            ui.selectable_value(idioma, String::new(), tr("Como Windows"));
            for i in &IDIOMAS {
                // Las letras de otras escrituras solo se cargan al usarlas.
                let nombre = if i.codigo == actual().codigo { i.nombre } else { i.nombre.split(" · ").next().unwrap_or("") };
                ui.selectable_value(idioma, i.codigo.to_string(), nombre);
            }
        });
    }

    pub fn elegir_tema(ui: &mut Ui, tema: &mut Tema) {
        ui.horizontal(|ui| {
            for (t, n) in [(Tema::Sistema, tr("Como Windows")), (Tema::Claro, tr("Claro")), (Tema::Oscuro, tr("Oscuro"))] {
                ui.selectable_value(tema, t, n);
            }
        });
    }

    pub fn abrir_web(&mut self, donde: &str) {
        if let Err(f) = acciones::ejecutar(donde, "", "open") {
            self.avisar(f.to_string(), true, None);
        }
    }

    pub fn bienvenida(&mut self, ctx: &Context) {
        let Some(paso) = self.bienvenida else { return };
        let k = colores(ctx);
        let mut a = self.aj.clone();
        let mut va = Some(paso);
        let ancho = (ctx.content_rect().width() - 60.0).min(560.0);
        Modal::new(Id::unique("bienvenida")).frame(Frame::new().fill(k.hoja).stroke(Stroke::new(1.0, k.linea)).corner_radius(CornerRadius::same(14))).show(ctx, |ui| {
            ui.set_width(ancho);
            // El farol, de noche y con su luz, manda en los tres pasos.
            let (r, _) = ui.allocate_exact_size(vec2(ancho, 128.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 }, NOCHE);
            let z = Rect::from_min_size(r.min + vec2(28.0, 18.0), vec2(82.0, 92.0));
            for (radio, fuerza) in [(80.0, 0.05), (58.0, 0.07), (38.0, 0.10)] {
                ui.painter().with_clip_rect(r).circle_filled(z.center(), radio, Animo::Tranquilo.luz().gamma_multiply(fuerza));
            }
            farol(ui.painter(), z, Animo::Tranquilo, METAL, self.parpadea(ctx));
            let (titulo, frase) = match paso {
                0 => (trf("Hola, soy {}", &[&crate::NOMBRE]), tr("Vigilo tu PC y te lo cuento con palabras normales.")),
                1 => (tr("Tú decides").to_string(), tr("Todo esto se cambia cuando quieras en Ajustes.")),
                _ => (tr("Listo").to_string(), tr("Soy gratis, sin anuncios y sin cuenta.")),
            };
            let x = z.right() + 26.0;
            escribir(ui, pos2(x, r.center().y - 14.0), Align2::LEFT_CENTER, &titulo, negrita(25.0), METAL, r.right() - x - 20.0);
            let g = ui.painter().layout(frase.to_string(), FontId::proportional(14.0), METAL_TENUE, r.right() - x - 20.0);
            ui.painter().galley(pos2(x, r.center().y + 8.0), g, METAL_TENUE);
            Frame::new().inner_margin(Margin { left: 28, right: 28, top: 18, bottom: 20 }).show(ui, |ui| {
                ui.set_width(ancho - 56.0);
                ScrollArea::vertical().max_height((ctx.content_rect().height() - 290.0).max(140.0)).min_scrolled_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.set_min_height(220.0);
                    match paso {
                        0 => {
                            ui.label(fuerte(tr("Idioma"), 14.5));
                            Self::elegir_idioma(ui, &mut a.idioma);
                            ui.add_space(10.0);
                            ui.label(fuerte(tr("Aspecto"), 14.5));
                            Self::elegir_tema(ui, &mut a.tema);
                        }
                        1 => self.decisiones(ui, &mut a),
                        _ => {
                            for (s, t) in [("\u{E80F}", tr("En Resumen te digo cómo va el PC y, si algo va mal, qué hacer.")), ("\u{E71D}", tr("En Programas pulsa uno: te cuento qué es y si se puede cerrar.")), ("\u{E81C}", tr("¿Se atascó hace un rato? Mira Qué ha pasado."))] {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(s).font(simbolo(18.0)).color(k.marca));
                                    ui.add_space(4.0);
                                    ui.add(Label::new(t).wrap());
                                });
                                ui.add_space(4.0);
                            }
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(4.0);
                            ui.add(Label::new(RichText::new(tr("El código es abierto. Si te sirvo, una estrella en GitHub ayuda a que otros me encuentren.")).color(k.tenue)).wrap());
                            ui.horizontal_wrapped(|ui| {
                                if ui.button((RichText::new("\u{E734}").font(simbolo(14.0)), tr("Seguir el proyecto en GitHub"))).on_hover_text(PAGINA_DEL_PROYECTO).clicked() {
                                    self.abrir_web(PAGINA_DEL_PROYECTO);
                                }
                                if ui.button(tr("Contar un fallo o una idea")).clicked() {
                                    self.abrir_web(&format!("{PAGINA_DEL_PROYECTO}/issues"));
                                }
                            });
                            ui.label(RichText::new(tr("Se abren en tu navegador, solo si las pulsas.")).small().color(k.tenue));
                        }
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    for i in 0..PASOS {
                        let (r, _) = ui.allocate_exact_size(vec2(if i == paso { 22.0 } else { 8.0 }, 8.0), Sense::hover());
                        ui.painter().rect_filled(r, 4.0, if i == paso { k.marca } else { mezcla(k.linea, k.tenue, 0.4) });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if paso + 1 < PASOS {
                            if principal(ui, tr("Siguiente"), false).clicked() {
                                va = Some(paso + 1);
                            }
                            if ui.button(tr("Saltar")).clicked() {
                                va = None;
                            }
                        } else if principal(ui, tr("Empezar"), false).clicked() {
                            va = None;
                        }
                        if paso > 0 && ui.button(tr("Atrás")).clicked() {
                            va = Some(paso - 1);
                        }
                    });
                });
            });
        });
        if self.dialogo.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            va = None;
        }
        self.bienvenida = va;
        a.bienvenida |= va.is_none();
        self.m.guardar.store(a.historial, std::sync::atomic::Ordering::Relaxed);
        self.cambiar_ajustes(ctx, a);
    }

    fn decisiones(&mut self, ui: &mut Ui, a: &mut crate::ajustes::Ajustes) {
        let k = colores(ui.ctx());
        let fila = |ui: &mut Ui, si: bool, t: &str, que: &str| {
            let mut s = false;
            ui.horizontal(|ui| {
                s = interruptor(ui, si, true, t).clicked();
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(fuerte(t, 14.0));
                    ui.add(Label::new(RichText::new(que).small().color(k.tenue)).wrap());
                });
            });
            ui.add_space(8.0);
            s
        };
        let puesto = crate::atajo::puesto();
        if fila(ui, puesto, tr("Que Ctrl + Mayús + Esc abra este programa"), tr("En vez del de Windows, que sigue a mano. Una parte pequeña se queda escuchando esas teclas."))
            && let Err(e) = if puesto { crate::atajo::quitar() } else { crate::atajo::poner() }
        {
            self.avisar(e, true, None);
        }
        let puesto = !crate::bandeja::ventana().is_null();
        if fila(ui, puesto, tr("Icono junto al reloj"), tr("Enseña siempre una cifra. Se abre con Windows."))
            && let Err(e) = if puesto { crate::bandeja::quitar() } else { crate::bandeja::poner() }
        {
            self.avisar(e, true, None);
        }
        if fila(ui, a.historial, tr("Guardar 30 días"), tr("Qué programas gastaban más en cada minuto. Se queda en este PC.")) {
            a.historial = !a.historial;
        }
        if !crate::tienda::es() && fila(ui, a.versiones, tr("Avisarme de versiones nuevas"), tr("Pregunta a GitHub una vez al día. No instala nada sin que lo pulses.")) {
            a.versiones = !a.versiones;
        }
    }
}
