//! Abrir algo nuevo: un programa, una carpeta, un documento o una web.

use std::sync::Mutex;

use eframe::egui::*;

use super::estilo::*;
use super::{App, Orden};
use crate::idiomas::tr;

/// Lo que se ha escrito y si va con permiso de administrador.
#[derive(Default)]
pub struct Nuevo {
    que: String,
    permiso: bool,
    /// Recién abierta: falta llevar el teclado a la caja.
    con_foco: bool,
}

/// Lo que se elige en la ventana de Windows, que va en su propio hilo.
static ELEGIDO: Mutex<Option<String>> = Mutex::new(None);

impl App {
    pub fn ventana_abrir(&mut self, ctx: &Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::N)) && self.dialogo.is_none() && self.regla.is_none() && self.termometro.is_none() {
            self.nuevo.get_or_insert_default();
        }
        let Some(mut n) = self.nuevo.take() else { return };
        if let Some(r) = ELEGIDO.lock().unwrap().take() {
            // Entre comillas, para que un espacio no lo parta.
            n.que = format!("\"{r}\"");
        }
        let k = colores(ctx);
        let (mut sigue, mut ya) = (true, false);
        let m = Modal::new(Id::unique("abrir")).frame(Frame::popup(&ctx.global_style()).inner_margin(Margin::same(18))).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(fuerte(tr("Abrir algo"), 18.0));
            ui.add(Label::new(RichText::new(tr("Escribe el nombre de un programa, una carpeta, un documento o una web.")).color(k.tenue)).wrap());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("Buscarlo…")).clicked() {
                        let c = ui.ctx().clone();
                        std::thread::spawn(move || {
                            if let Some(r) = crate::acciones::elegir_archivo() {
                                *ELEGIDO.lock().unwrap() = Some(r);
                                c.request_repaint();
                            }
                        });
                    }
                    let r = ui.add(TextEdit::singleline(&mut n.que).hint_text("notepad").desired_width(ui.available_width()).margin(Margin::symmetric(10, 7)));
                    if !std::mem::replace(&mut n.con_foco, true) {
                        r.request_focus();
                    }
                    ya = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                });
            });
            if !crate::tienda::es() {
                ui.add_space(4.0);
                ui.checkbox(&mut n.permiso, tr("Con permiso de administrador"));
                if n.permiso {
                    ui.add(Label::new(RichText::new(tr("Podrá cambiar cualquier cosa del PC. Úsalo solo si sabes que lo necesita.")).small().color(k.tenue)).wrap());
                }
            }
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!n.que.trim().is_empty(), |ui| ya |= principal(ui, tr("Abrir"), false).clicked());
                sigue &= !ui.button(tr("Cancelar")).clicked();
            });
        });
        if ya && !n.que.trim().is_empty() {
            self.mandar(ctx, Orden::Abrir { que: n.que, permiso: n.permiso });
        } else if sigue && !m.should_close() {
            self.nuevo = Some(n);
        }
    }
}
