//! La temperatura del procesador: lo que se cuenta antes de instalar nada, y cómo se quita.

use eframe::egui::*;

use super::estilo::*;
use super::{App, Orden};
use crate::idiomas::{tr, trf};
use crate::temperatura::{self, PAGINA_PAWNIO, VERSION_PAWNIO};

#[derive(Clone, Copy, PartialEq)]
pub enum Pregunta {
    Poner,
    /// Si se quita también PawnIO.
    Quitar(bool),
}

impl App {
    /// Tarjeta de Ajustes.
    pub fn termometro(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        hoja(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(fuerte(tr("Temperatura del procesador"), 16.0));
            if !temperatura::se_puede() {
                ui.add(Label::new(RichText::new(tr("De momento solo sé leerla en procesadores AMD Ryzen, y este no lo es.")).color(k.tenue)).wrap());
                return;
            }
            // Se sabe por la última lectura: así no se pregunta a Windows en cada dibujo.
            let puesta = self.foto.grados.is_some();
            ui.horizontal(|ui| {
                if interruptor(ui, puesta, !self.termometro_ocupado, tr("Temperatura del procesador")).clicked() {
                    self.termometro = Some(if puesta { Pregunta::Quitar(temperatura::pawnio_es_nuestro()) } else { Pregunta::Poner });
                }
                match self.foto.grados {
                    Some(Ok(g)) => ui.label(format!("{g:.0} °C")),
                    Some(Err(f)) => ui.add(Label::new(temperatura::motivo(f)).wrap()),
                    None => ui.label(tr("Enseñarla en Rendimiento y en el monitor pequeño.")),
                };
                if self.termometro_ocupado {
                    ui.spinner();
                }
            });
            ui.add(Label::new(RichText::new(tr("Windows no la da. Hay que instalar PawnIO, un controlador de otra gente: antes de hacerlo te cuento qué es.")).color(k.tenue)).wrap());
        });
    }

    pub fn ventana_termometro(&mut self, ctx: &Context) {
        let Some(mut p) = self.termometro else { return };
        let k = colores(ctx);
        let (mut sigue, mut hacer) = (true, None);
        let m = Modal::new(Id::unique("termometro")).frame(Frame::popup(&ctx.global_style()).inner_margin(Margin::same(18))).show(ctx, |ui| {
            ui.set_width(540.0);
            let parrafo = |ui: &mut Ui, t: &str, que: &str| {
                ui.label(fuerte(t, 14.0));
                ui.add(Label::new(RichText::new(que).color(k.tenue)).wrap());
                ui.add_space(6.0);
            };
            match &mut p {
                Pregunta::Poner => {
                    ui.label(fuerte(tr("Antes de encender la temperatura"), 18.0));
                    ui.add_space(4.0);
                    let hay = temperatura::hay_pawnio();
                    parrafo(ui, tr("Qué se instala"), &if hay { tr("PawnIO ya está en este PC; solo se actualiza si es antiguo. Se añade una pieza pequeña de Sereno que lee la temperatura. Se abre sola cuando miras y se cierra al minuto.").to_string() } else { trf("Dos cosas: PawnIO {}, que deja leer los sensores, y una pieza pequeña de Sereno que solo lee la temperatura. La pieza se abre sola cuando miras y se cierra al minuto. PawnIO se queda cargado en Windows.", &[&VERSION_PAWNIO]) });
                    parrafo(ui, tr("Quién lo hace"), tr("PawnIO lo hace namazso, no nosotros. El controlador es de código abierto y va firmado. Se descarga de su página oficial de GitHub y compruebo que es justo la versión esperada."));
                    parrafo(ui, tr("Qué riesgo tiene"), tr("Un controlador tiene acceso profundo a Windows. Si tuviera un fallo, podría provocar un pantallazo azul o servir a un virus que ya tuviera permiso de administrador. Sereno sigue sin ese permiso."));
                    parrafo(ui, tr("Si juegas en línea"), tr("Algún sistema antitrampas puede bloquearlo: FACEIT lo hizo con versiones antiguas. De los demás no lo sé seguro. Si un juego se queja, quítalo."));
                    parrafo(ui, tr("Cómo se quita"), tr("En Ajustes, apagando el interruptor. PawnIO también sale en las aplicaciones de Windows. No desactives ninguna protección para que funcione."));
                }
                Pregunta::Quitar(todo) => {
                    ui.label(fuerte(tr("¿Quitar la temperatura del procesador?"), 18.0));
                    ui.add_space(4.0);
                    ui.add(Label::new(RichText::new(tr("Se quita la pieza que la lee.")).color(k.tenue)).wrap());
                    if temperatura::pawnio_es_nuestro() {
                        ui.checkbox(todo, tr("Quitar también PawnIO"));
                        ui.add(Label::new(RichText::new(tr("Déjalo si otro programa lo usa, como FanControl.")).small().color(k.tenue)).wrap());
                    } else if temperatura::hay_pawnio() {
                        ui.add(Label::new(RichText::new(tr("PawnIO ya estaba antes que yo, así que lo dejo.")).color(k.tenue)).wrap());
                    }
                    ui.add_space(8.0);
                }
            }
            ui.add(Label::new(RichText::new(tr("Windows te pedirá permiso de administrador una vez.")).small().color(k.tenue)).wrap());
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (boton, orden) = match p {
                    Pregunta::Poner => (tr("Descargar e instalar"), Orden::PonerTermometro),
                    Pregunta::Quitar(todo) => (tr("Quitar"), Orden::QuitarTermometro(todo)),
                };
                if principal(ui, boton, false).clicked() {
                    hacer = Some(orden);
                }
                sigue &= !ui.button(tr("Cancelar")).clicked();
                if p == Pregunta::Poner && ui.button(tr("Ver la página de PawnIO")).on_hover_text(PAGINA_PAWNIO).clicked() {
                    self.abrir_web(PAGINA_PAWNIO);
                }
            });
        });
        self.termometro = (sigue && hacer.is_none() && !m.should_close()).then_some(p);
        if let Some(o) = hacer {
            self.termometro_ocupado = true;
            self.mandar(ctx, o);
        }
    }
}
