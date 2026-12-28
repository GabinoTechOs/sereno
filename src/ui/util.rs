//! Quién usa este archivo y quién ocupa este puerto.

use crate::idiomas::{tr, trf};
use std::path::PathBuf;

use eframe::egui::*;

use super::estilo::*;
use super::{App, Orden, Respuesta, titulo};
use crate::acciones::{Fallo, Quien};
use crate::diagnostico::Ir;
use crate::formato::llano;
use crate::herramientas::{Conexion, Puerto, conexiones, puertos, quien_usa};

#[derive(Default)]
pub struct Estado {
    ruta: String,
    pub archivo: Option<(String, Result<(Vec<Quien>, bool), Fallo>)>,
    pub puertos: Option<Vec<Puerto>>,
    pub conexiones: Option<Vec<Conexion>>,
    /// Se ven las conexiones en vez de los puertos, y cuándo se pidieron.
    con: bool,
    pedido: Option<std::time::Instant>,
    buscar: String,
}

impl App {
    pub fn mirar_archivo(&mut self, ctx: &Context, r: PathBuf) {
        self.u.ruta = r.display().to_string();
        self.u.archivo = None;
        self.en_segundo_plano(ctx, move || Respuesta::Archivo(r.display().to_string(), quien_usa(&r)));
    }

    /// Fila con el programa de un proceso. Devuelve si se ha pulsado el botón de más.
    fn dueno(&mut self, ui: &mut Ui, pid: u32, texto: &str, boton: Option<&str>) -> bool {
        let k = colores(ui.ctx());
        let foto = self.foto.clone();
        let g = foto.grupos.iter().find(|g| g.procesos.iter().any(|i| foto.procesos[*i].pid == pid));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 34.0), Sense::hover());
        if let Some(g) = g {
            self.icono(ui, &g.ficha, Rect::from_center_size(pos2(r.left() + 10.0, r.center().y), vec2(18.0, 18.0)));
        }
        let nombre = g.map_or(trf("Proceso {}", &[&pid]), |g| g.nombre.clone());
        let z = escribir(ui, pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, &nombre, FontId::proportional(14.0), k.tinta, r.width() * 0.45);
        escribir(ui, pos2(z.right() + 10.0, r.center().y), Align2::LEFT_CENTER, texto, FontId::proportional(12.5), k.tenue, r.right() - z.right() - if boton.is_some() { 190.0 } else { 100.0 });
        let mut b = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(0.0, 2.0))).layout(Layout::right_to_left(Align::Center)).id_salt(pid));
        if let Some(g) = g
            && b.button(tr("Ver")).clicked()
        {
            self.ir(ui.ctx(), Ir::Programa(g.clave.clone()));
        }
        boton.is_some_and(|t| b.button(t).clicked())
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
                            self.dueno(ui, q.0, tr("lo tiene abierto"), None);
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
                ui.spacing_mut().item_spacing.x = 4.0;
                for (con, t) in [(false, tr("Puertos de red")), (true, tr("Conexiones abiertas"))] {
                    if ui.add(Button::new(t).selected(self.u.con == con)).clicked() {
                        self.u.con = con;
                    }
                }
                if self.u.con {
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("Actualizar")).clicked() || self.u.puertos.is_none() {
                        self.u.puertos.get_or_insert_default();
                        self.en_segundo_plano(ui.ctx(), || Respuesta::Puertos(puertos()));
                    }
                });
            });
            if self.u.con {
                return self.conexiones(ui);
            }
            ui.label(RichText::new(tr("Programas que esperan conexiones, por ejemplo un servidor en el puerto 8080.")).color(k.tenue));
            ui.add(TextEdit::singleline(&mut self.u.buscar).hint_text(tr("Número de puerto o programa")).desired_width(270.0).margin(Margin::symmetric(10, 7)));
            let busca = llano(self.u.buscar.trim());
            let foto = self.foto.clone();
            let nombre = |pid: u32| foto.grupos.iter().find(|g| g.procesos.iter().any(|i| foto.procesos[*i].pid == pid)).map_or("", |g| &g.nombre);
            let v: Vec<Puerto> = self.u.puertos.iter().flatten().filter(|p| if busca.is_empty() { p.tipo == "TCP" } else if busca.bytes().all(|b| b.is_ascii_digit()) { p.puerto.to_string().starts_with(&busca) } else { llano(nombre(p.pid)).contains(&busca) }).cloned().collect();
            ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 34.0, v.len(), |ui, rango| {
                for p in &v[rango] {
                    ui.push_id((p.puerto, p.tipo, p.pid), |ui| self.dueno(ui, p.pid, &trf("puerto {} {} · {}", &[&p.puerto, &p.tipo, &(if p.abierto_fuera { tr("admite otros equipos") } else { tr("solo este PC") })]), None));
                }
            });
        });
    }

    fn conexiones(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        if self.u.pedido.is_none_or(|t| t.elapsed().as_secs() >= 3) {
            self.u.pedido = Some(std::time::Instant::now());
            self.en_segundo_plano(ui.ctx(), || Respuesta::Conexiones(conexiones()));
        }
        ui.label(RichText::new(tr("Con qué equipos de internet está hablando cada programa ahora mismo.")).color(k.tenue));
        ui.add(TextEdit::singleline(&mut self.u.buscar).hint_text(tr("Programa, dirección o puerto")).desired_width(270.0).margin(Margin::symmetric(10, 7)));
        let busca = llano(self.u.buscar.trim());
        let foto = self.foto.clone();
        let de: std::collections::HashMap<u32, &str> = foto.grupos.iter().flat_map(|g| g.procesos.iter().map(|i| (foto.procesos[*i].pid, g.nombre.as_str()))).collect();
        let v: Vec<(String, Conexion)> = self.u.conexiones.iter().flatten().filter(|c| c.fuera()).map(|c| (de.get(&c.pid).map_or_else(|| trf("Proceso {}", &[&c.pid]), |n| n.to_string()), c.clone())).filter(|(n, c)| busca.is_empty() || llano(n).contains(&busca) || c.con.to_string().contains(&busca)).collect();
        // Un programa suele tener varias con el mismo sitio: van en una fila.
        let mut juntas: Vec<(String, Conexion, Vec<[u32; 4]>, usize)> = vec![];
        for (n, c) in v {
            match juntas.iter_mut().find(|j| j.0 == n && j.1.con == c.con) {
                Some(j) => {
                    j.2.extend(c.corte);
                    j.3 += 1;
                }
                None => juntas.push((n, c.clone(), c.corte.into_iter().collect(), 1)),
            }
        }
        let mut v = juntas;
        v.sort_by_cached_key(|(n, c, ..)| (llano(n), c.con));
        if v.is_empty() && self.u.conexiones.is_some() {
            ui.label(tr("Ninguna ahora mismo."));
        }
        let mut corta = None;
        ScrollArea::vertical().id_salt("conexiones").auto_shrink([false, false]).show_rows(ui, 34.0, v.len(), |ui, rango| {
            for (n, c, cuales, veces) in &v[rango] {
                let para = c.para();
                let t = format!("{} · {}{}", c.con.ip(), trf("puerto {}", &[&c.con.port()]), if para.is_empty() { String::new() } else { format!(" · {para}") }) + &if *veces > 1 { format!(" · ×{veces}") } else { String::new() };
                // Cortarla pide permiso, y la edición de la Tienda no puede pedirlo.
                let boton = (!cuales.is_empty() && !crate::tienda::es()).then(|| tr("Cortar"));
                if ui.push_id((c.con, n), |ui| self.dueno(ui, c.pid, &t, boton)).inner {
                    corta = Some(Orden::Cortar { nombre: n.clone(), cuales: cuales.clone() });
                }
            }
        });
        if let Some(o) = corta {
            self.mandar(ui.ctx(), o);
        }
    }
}
