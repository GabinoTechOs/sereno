//! Quién usa este archivo y quién ocupa este puerto.

use crate::idiomas::{tr, trf};
use std::path::PathBuf;

use eframe::egui::*;

use super::estilo::*;
use super::{App, Respuesta, titulo};
use crate::acciones::{Fallo, Quien};
use crate::diagnostico::Ir;
use crate::formato::llano;
use crate::herramientas::{Puerto, puertos, quien_usa};

#[derive(Default)]
pub struct Estado {
    ruta: String,
    pub archivo: Option<(String, Result<(Vec<Quien>, bool), Fallo>)>,
    pub puertos: Option<Vec<Puerto>>,
    buscar: String,
}

impl App {
    pub fn mirar_archivo(&mut self, ctx: &Context, r: PathBuf) {
        self.u.ruta = r.display().to_string();
        self.u.archivo = None;
        self.en_segundo_plano(ctx, move || Respuesta::Archivo(r.display().to_string(), quien_usa(&r)));
    }

    /// Fila con el programa de un proceso. Devuelve si se ha pulsado cerrar.
    fn dueno(&mut self, ui: &mut Ui, pid: u32, texto: &str) {
        let k = colores(ui.ctx());
        let foto = self.foto.clone();
        let g = foto.grupos.iter().find(|g| g.procesos.iter().any(|i| foto.procesos[*i].pid == pid));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 34.0), Sense::hover());
        if let Some(g) = g {
            self.icono(ui, &g.ficha, Rect::from_center_size(pos2(r.left() + 10.0, r.center().y), vec2(18.0, 18.0)));
        }
        let nombre = g.map_or(trf("Proceso {}", &[&pid]), |g| g.nombre.clone());
        let z = escribir(ui, pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, &nombre, FontId::proportional(14.0), k.tinta, r.width() * 0.45);
        escribir(ui, pos2(z.right() + 10.0, r.center().y), Align2::LEFT_CENTER, texto, FontId::proportional(12.5), k.tenue, r.right() - z.right() - 100.0);
        if let Some(g) = g
            && ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.right() - 64.0, r.top() + 2.0), r.max - vec2(0.0, 2.0))).id_salt(pid)).button(tr("Ver")).clicked()
        {
            self.ir(ui.ctx(), Ir::Programa(g.clave.clone()));
        }
    }

    pub fn herramientas(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        titulo(ui, tr("Quién usa…"), tr("Para cuando Windows dice «está en uso» y no dice por quién."));
        hoja(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(fuerte(tr("Este archivo o carpeta"), 16.0));
            ui.label(RichText::new(tr("Arrástralo a esta ventana, o pega aquí su ruta.")).color(k.tenue));
            ui.horizontal(|ui| {
                let r = ui.add(TextEdit::singleline(&mut self.u.ruta).hint_text("C:\\…\\foto.jpg").desired_width(ui.available_width() - 90.0).margin(Margin::symmetric(10, 7)));
                let ya = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let ruta = self.u.ruta.trim().trim_matches('"').to_string();
                if (ui.add_enabled(!ruta.is_empty(), Button::new(tr("Mirar"))).clicked() || ya) && !ruta.is_empty() {
                    self.mirar_archivo(ui.ctx(), ruta.into());
                }
            });
            if let Some((_, r)) = self.u.archivo.take() {
                match &r {
                    Err(f) => _ = ui.label(RichText::new(f.to_string()).color(k.mal)),
                    Ok((v, cortado)) => {
                        if v.is_empty() {
                            ui.label(tr("Nadie lo tiene abierto ahora mismo."));
                        }
                        for q in v {
                            self.dueno(ui, q.0, tr("lo tiene abierto"));
                        }
                        if *cortado {
                            ui.label(RichText::new(tr("Es una carpeta muy grande: he mirado los primeros 3000 archivos.")).small().color(k.tenue));
                        }
                    }
                }
                self.u.archivo = Some((String::new(), r));
            }
        });
        ui.add_space(4.0);
        hoja(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(ui.available_height());
            ui.horizontal(|ui| {
                ui.label(fuerte(tr("Este puerto de red"), 16.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("Actualizar")).clicked() || self.u.puertos.is_none() {
                        self.u.puertos.get_or_insert_default();
                        self.en_segundo_plano(ui.ctx(), || Respuesta::Puertos(puertos()));
                    }
                });
            });
            ui.label(RichText::new(tr("Programas que esperan conexiones, por ejemplo un servidor en el puerto 8080.")).color(k.tenue));
            ui.add(TextEdit::singleline(&mut self.u.buscar).hint_text(tr("Número de puerto o programa")).desired_width(270.0).margin(Margin::symmetric(10, 7)));
            let busca = llano(self.u.buscar.trim());
            let foto = self.foto.clone();
            let nombre = |pid: u32| foto.grupos.iter().find(|g| g.procesos.iter().any(|i| foto.procesos[*i].pid == pid)).map_or("", |g| &g.nombre);
            let v: Vec<Puerto> = self.u.puertos.iter().flatten().filter(|p| if busca.is_empty() { p.tipo == "TCP" } else if busca.bytes().all(|b| b.is_ascii_digit()) { p.puerto.to_string().starts_with(&busca) } else { llano(nombre(p.pid)).contains(&busca) }).cloned().collect();
            ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 34.0, v.len(), |ui, rango| {
                for p in &v[rango] {
                    ui.push_id((p.puerto, p.tipo, p.pid), |ui| self.dueno(ui, p.pid, &trf("puerto {} {} · {}", &[&p.puerto, &p.tipo, &(if p.abierto_fuera { tr("admite otros equipos") } else { tr("solo este PC") })])));
                }
            });
        });
    }
}
