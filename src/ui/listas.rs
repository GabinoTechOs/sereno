//! Al encender, servicios y ajustes.

use crate::idiomas::{tr, trf};
use eframe::egui::*;

use super::estilo::*;
use super::{App, Dialogo, Orden, Respuesta, titulo};
use crate::acciones;
use crate::ajustes::Tema;
use crate::atajo;
use crate::formato::llano;
use crate::inicio::Entrada;
use crate::traidos::Traido;
use crate::servicios::{self, Detalle, Servicio, estado, intocable};

#[derive(Default)]
pub struct Estado {
    pub entradas: Option<Vec<Entrada>>,
    pub servicios: Vec<Servicio>,
    /// Cada mejora, si está puesta; y cuántas se han cambiado desde aquí.
    pub mejoras: Option<(Vec<Option<bool>>, usize)>,
    /// Los programas que trae Windows, y si ya se han pedido.
    pub traidos: Option<Vec<Traido>>,
    pedidos: bool,
    /// Pestaña de Mejoras: cambios, servicios o programas.
    parte: u8,
    buscar: String,
    en_marcha: bool,
    elegido: Option<(String, Detalle)>,
}

impl Estado {
    /// Algo ha cambiado: la próxima vez que se vea Mejoras se vuelve a mirar.
    pub fn repasar(&mut self) {
        self.mejoras = None;
        self.pedidos = false;
    }
}

impl App {
    pub fn al_encender(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        let v = self.l.entradas.clone().unwrap_or_default();
        let (cuantos, tienda) = (v.iter().filter(|e| e.activa).count(), crate::tienda::es());
        if tienda {
            titulo(ui, tr("Al encender el PC"), &trf("{} programas se abren solos. Para encender o apagar alguno, abre la lista de Windows.", &[&cuantos]));
            if ui.button(tr("Abrir la lista de Windows")).clicked()
                && let Err(f) = acciones::ejecutar("ms-settings:startupapps", "", "open")
            {
                self.avisar(f.to_string(), true, None);
            }
            ui.add_space(4.0);
        } else {
            titulo(ui, tr("Al encender el PC"), &trf("{} programas se abren solos. Apaga los que no uses: no se borra nada y puedes volver a encenderlos.", &[&cuantos]));
        }
        let mut v: Vec<(String, Entrada)> = v
            .into_iter()
            .map(|e| {
                let f = self.m.fichas.de(&e.ficha).map(|f| f.nombre.clone()).filter(|n| !n.is_empty());
                let suelto = e.id.rsplit('\\').next().unwrap_or(&e.id).trim_end_matches(".lnk").to_string();
                (f.unwrap_or(suelto), e)
            })
            .collect();
        v.sort_by_cached_key(|(n, e)| (!e.activa, llano(n)));
        hoja(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (nombre, e) in v {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 48.0), Sense::hover());
                    self.icono(ui, &e.ficha, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(24.0, 24.0)));
                    escribir(ui, pos2(r.left() + 40.0, r.top() + 15.0), Align2::LEFT_CENTER, &nombre, negrita(14.0), k.tinta, r.width() - 200.0);
                    let abajo = if e.falta { tr("El programa ya no está: puedes apagarlo sin miedo.").into() } else { format!("{}{}", e.orden, if e.sitio.pide_permiso() { tr(" · para todos los usuarios") } else { "" }) };
                    escribir(ui, pos2(r.left() + 40.0, r.top() + 34.0), Align2::LEFT_CENTER, &abajo, FontId::proportional(12.5), k.tenue, r.width() - 130.0);
                    let z = Rect::from_center_size(pos2(r.right() - 24.0, r.center().y), vec2(40.0, 22.0));
                    let s = interruptor(&mut ui.new_child(UiBuilder::new().max_rect(z).id_salt((e.sitio.clave(), &e.id))), e.activa, !e.fija && !tienda, &nombre);
                    let s = if e.fija { s.on_hover_text(tr("Lo ha fijado quien administra este equipo")) } else if !tienda && e.sitio.pide_permiso() { s.on_hover_text(tr("Windows pedirá permiso de administrador")) } else { s };
                    if s.clicked() {
                        self.mandar(ui.ctx(), Orden::Inicio { nombre: nombre.clone(), sitio: e.sitio, id: e.id.clone(), si: !e.activa });
                    }
                    ui.painter().hline(r.left() + 40.0..=r.right(), r.bottom() + 3.0, Stroke::new(1.0, k.linea));
                }
            });
        });
    }

    pub fn mejoras(&mut self, ui: &mut Ui) {
        use crate::mejoras::{MEJORAS, SERVICIOS, cambiadas};
        let k = colores(ui.ctx());
        let (v, tocadas) = self.l.mejoras.get_or_insert_with(|| (MEJORAS.iter().map(|m| m.puesta()).collect(), cambiadas())).clone();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - 200.0);
                titulo(ui, tr("Mejoras"), tr("Cambios de Windows que se notan. Apunto cómo lo tenías: al apagarlos vuelve igual."));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(tocadas > 0, Button::new(tr("Dejarlo todo como estaba"))).on_disabled_hover_text(tr("Todavía no he cambiado nada")).clicked() {
                    self.mandar(ui.ctx(), Orden::DeshacerMejoras);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (i, n) in [tr("Cambios de Windows"), tr(SERVICIOS), tr("Programas que trae Windows")].into_iter().enumerate() {
                ui.selectable_value(&mut self.l.parte, i as u8, n);
            }
        });
        ui.add_space(4.0);
        if self.l.parte == 2 {
            return self.traidos(ui);
        }
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut grupo = "";
            let servicios = self.l.parte == 1;
            if servicios {
                ui.add(Label::new(RichText::new(tr("Apaga los que no uses: no se borran y puedes volver a encenderlos. Los que ya están parados casi no gastan, así que el PC no irá mucho más rápido.")).color(k.tenue)).wrap());
                ui.add_space(4.0);
            }
            for (m, si) in MEJORAS.iter().zip(v.iter().copied()) {
                let Some(si) = si.filter(|_| (m.grupo == SERVICIOS) == servicios) else { continue };
                if m.grupo != grupo {
                    ui.add_space(if grupo.is_empty() { 0.0 } else { 8.0 });
                    grupo = m.grupo;
                    let suyas = || MEJORAS.iter().zip(&v).filter(|(m, _)| m.grupo == grupo).filter_map(|(_, si)| *si);
                    let (hay, puestas) = (suyas().count(), suyas().filter(|si| *si).count());
                    ui.horizontal(|ui| {
                        ui.label(fuerte(tr(grupo), 14.5));
                        ui.label(RichText::new(trf("{} de {}", &[&if servicios { hay - puestas } else { puestas }, &hay])).color(k.tenue));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            // En lo que es cuestión de gusto, una a una.
                            if puestas < hay && !matches!(grupo, "Aspecto" | "Más cómodo" | "Piden permiso de administrador") && ui.button(if servicios { tr("Apagar todos") } else { tr("Encender todas") }).clicked() {
                                self.mandar(ui.ctx(), Orden::Mejoras(grupo));
                            }
                        });
                    });
                }
                hoja(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if interruptor(ui, si != servicios, true, tr(m.nombre)).clicked() {
                                self.mandar(ui.ctx(), Orden::Mejora { nombre: tr(m.nombre), id: m.id, si: !si });
                            }
                            ui.add_space(8.0);
                            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(fuerte(tr(m.nombre), 14.0));
                                ui.add(Label::new(RichText::new(tr(m.que)).color(k.tenue)).wrap());
                            });
                        });
                    });
                });
            }
            if servicios {
                return;
            }
            ui.add_space(8.0);
            ui.label(fuerte(tr("Lo que no te voy a ofrecer"), 14.5));
            ui.add(Label::new(RichText::new(tr("«Liberar memoria», limpiar el registro, o apagar Defender, las actualizaciones y servicios al azar. No aceleran el PC y pueden estropearlo. Si va lento al arrancar, lo que de verdad ayuda está en «Al encender».")).color(k.tenue)).wrap());
        });
    }

    fn traidos(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        if !std::mem::replace(&mut self.l.pedidos, true) {
            self.en_segundo_plano(ui.ctx(), || Respuesta::Traidos(crate::traidos::lista()));
        }
        ui.add(Label::new(RichText::new(tr("Quita los que no uses. Se van solo para tu usuario y casi todos se pueden volver a instalar desde la Tienda.")).color(k.tenue)).wrap());
        ui.add_space(4.0);
        let Some(v) = self.l.traidos.clone() else {
            ui.spinner();
            return;
        };
        hoja(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if v.is_empty() {
                    ui.label(tr("No queda ninguno por quitar."));
                }
                for t in v {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 44.0), Sense::hover());
                    self.icono(ui, &t.ficha, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(24.0, 24.0)));
                    let donde = Rect::from_min_max(pos2(r.right() - 200.0, r.top()), r.max);
                    let mut b = ui.new_child(UiBuilder::new().max_rect(donde).layout(Layout::right_to_left(Align::Center)).id_salt(&t.familia));
                    let texto = if t.quitado { tr("Volver a instalar") } else { tr("Quitar") };
                    let s = b.button(texto);
                    s.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{texto}: {}", t.nombre)));
                    escribir(ui, pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, &t.nombre, negrita(14.0), if t.quitado { k.tenue } else { k.tinta }, s.rect.left() - r.left() - 52.0);
                    if s.clicked() {
                        if t.quitado {
                            self.mandar(ui.ctx(), Orden::Volver(t));
                        } else {
                            self.dialogo = Some(Dialogo::Seguro { titulo: trf("¿Quitar {}?", &[&t.nombre]), texto: tr("Se borra también lo que tengas guardado dentro del programa. Para recuperarlo hay que instalarlo otra vez desde la Tienda.").into(), boton: tr("Quitar").into(), orden: Orden::Quitar(t) });
                        }
                    }
                    ui.painter().hline(r.left() + 40.0..=r.right(), r.bottom() + 3.0, Stroke::new(1.0, k.linea));
                }
            });
        });
    }

    pub fn servicios(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        titulo(ui, tr("Servicios"), tr("Programas sin ventana que Windows y otras aplicaciones tienen trabajando por detrás."));
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.l.buscar).hint_text(tr("Buscar servicio")).desired_width(270.0).margin(Margin::symmetric(10, 7)));
            ui.checkbox(&mut self.l.en_marcha, tr("Solo los que están en marcha"));
        });
        ui.add_space(4.0);
        let busca = llano(self.l.buscar.trim());
        let mut v: Vec<Servicio> = self.l.servicios.iter().filter(|s| (!self.l.en_marcha || s.estado != 1) && (busca.is_empty() || llano(&s.nombre).contains(&busca) || llano(&s.id).contains(&busca))).cloned().collect();
        v.sort_by_cached_key(|s| llano(&s.nombre));
        if let Some((id, d)) = self.l.elegido.clone()
            && let Some(s) = self.l.servicios.iter().find(|s| s.id == id).cloned()
        {
            Panel::right("servicio").exact_size(300.0).resizable(false).show_separator_line(false).frame(Frame::new().inner_margin(Margin { left: 8, ..Default::default() })).show(ui, |ui| self.servicio(ui, &s, &d));
        }
        CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
            Frame::new().fill(k.hoja).stroke(Stroke::new(1.0, k.linea)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(4)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 34.0, v.len(), |ui, rango| {
                    for s in &v[rango] {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                        let aqui = self.l.elegido.as_ref().is_some_and(|x| x.0 == s.id);
                        resp.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, aqui, format!("{}: {}", s.nombre, estado(s.estado))));
                        if aqui || resp.hovered() {
                            ui.painter().rect_filled(r, 6.0, if aqui { k.elegido } else { k.realce });
                        }
                        let c = if s.estado == 4 { k.bien } else if s.estado == 1 { k.linea } else { k.aviso };
                        ui.painter().circle_filled(pos2(r.left() + 14.0, r.center().y), 4.0, c);
                        escribir(ui, pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, &s.nombre, FontId::proportional(14.0), k.tinta, r.width() - 150.0);
                        escribir(ui, pos2(r.right() - 14.0, r.center().y), Align2::RIGHT_CENTER, estado(s.estado), FontId::proportional(13.0), k.tenue, 100.0);
                        if resp.clicked() {
                            self.l.elegido = Some((s.id.clone(), servicios::detalle(&s.id)));
                        }
                    }
                });
            });
        });
    }

    fn servicio(&mut self, ui: &mut Ui, s: &Servicio, d: &Detalle) {
        let k = colores(ui.ctx());
        hoja(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 6.0);
                ui.add(Label::new(fuerte(&s.nombre, 16.0)).wrap());
                ui.label(RichText::new(format!("{} · {}", estado(s.estado), d.arranque)).color(k.tenue));
                ui.add(Label::new(if d.descripcion.is_empty() { tr("No trae descripción.") } else { &d.descripcion }).wrap());
                ui.add_space(4.0);
                let vital = intocable(&s.id);
                let orden = |que| Orden::Servicio { nombre: s.nombre.clone(), id: s.id.clone(), que };
                // La de la Tienda solo los enseña: cambiarlos pide permiso de administrador.
                ui.horizontal(|ui| {
                    if crate::tienda::es() {
                        return;
                    }
                    if s.estado == 1 {
                        if ui.add_enabled(d.arranque != tr("Desactivado"), Button::new(tr("Iniciar"))).on_disabled_hover_text(tr("Está desactivado en Windows.")).clicked() {
                            self.mandar(ui.ctx(), orden("iniciar"));
                        }
                        return;
                    }
                    let puede = !vital && s.se_puede_parar && s.estado == 4;
                    for (t, que) in [(tr("Parar"), "parar"), (tr("Reiniciar"), "reiniciar")] {
                        if ui.add_enabled(puede, Button::new(t)).on_disabled_hover_text(if vital { tr("Windows lo necesita para funcionar o para protegerte.") } else { tr("Este servicio no admite pararse.") }).clicked() {
                            let dep = if d.dependen.is_empty() { String::new() } else { trf("\n\nOtros dependen de él y puede que no se deje: {}.", &[&d.dependen.join(", ")]) };
                            self.dialogo = Some(Dialogo::Seguro { titulo: format!("¿{t} «{}»?", s.nombre), texto: trf("Lo que lo use dejará de funcionar mientras esté parado. Al reiniciar el PC vuelve a su estado normal.{}", &[&dep]), boton: t.into(), orden: orden(que) });
                        }
                    }
                });
                if vital && !crate::tienda::es() {
                    ui.add(Label::new(RichText::new(tr("Windows lo necesita para funcionar o para protegerte. Por eso no se ofrece pararlo.")).small().color(k.tenue)).wrap());
                }
                ui.separator();
                for (t, v) in [(tr("Nombre interno"), &s.id), (tr("Se abre con"), &d.orden)] {
                    ui.label(RichText::new(t).small().color(k.tenue));
                    ui.add(Label::new(RichText::new(v).small()).wrap().selectable(true));
                }
                if s.pid > 0 && ui.button(tr("Ver su proceso")).clicked() {
                    let g = self.foto.grupos.iter().find(|g| g.procesos.iter().any(|i| self.foto.procesos[*i].pid == s.pid)).map(|g| g.clave.clone());
                    if let Some(c) = g {
                        self.ir(ui.ctx(), crate::diagnostico::Ir::Programa(c));
                    }
                }
            });
        });
    }

    pub fn ajustes(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        titulo(ui, tr("Ajustes"), "");
        let mut a = self.aj.clone();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(680.0));
            hoja(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(fuerte(tr("Que Ctrl + Mayús + Esc abra este programa"), 16.0));
                let puesto = atajo::puesto();
                let estado = match (puesto, atajo::funciona()) {
                    (false, _) => tr("Ahora abre el de Windows."),
                    (true, true) => tr("Puesto: ahora abre este programa."),
                    (true, false) => tr("Puesto, pero no está escuchando. Vuelve a encenderlo."),
                };
                ui.horizontal(|ui| {
                    if interruptor(ui, puesto, true, tr("Que Ctrl + Mayús + Esc abra este programa")).clicked() {
                        match if puesto { atajo::quitar() } else { atajo::poner() } {
                            Ok(()) => self.avisar(if puesto { tr("Ctrl + Mayús + Esc vuelve a abrir el de Windows.") } else { tr("Listo. Pruébalo: Ctrl + Mayús + Esc.") }, false, None),
                            Err(e) => self.avisar(e, true, None),
                        }
                    }
                    ui.label(estado);
                });
                ui.add(Label::new(RichText::new(tr("Al encenderlo, una parte pequeña de este programa se abre con Windows y escucha solo esa combinación. No toca nada de Windows ni pide permiso de administrador.")).color(k.tenue)).wrap());
                ui.add(Label::new(RichText::new(tr("El de Windows sigue siempre a mano: con el botón de abajo, con Ctrl + Alt + Supr, o buscándolo en Inicio. Si la ventana que usas es de administrador, la combinación abrirá el de Windows.")).color(k.tenue)).wrap());
                ui.horizontal(|ui| {
                    if ui.button(tr("Abrir el de Windows")).clicked()
                        && let Err(f) = acciones::ejecutar("taskmgr.exe", "", "open")
                    {
                        self.avisar(f.to_string(), true, None);
                    }
                    if ui.button(tr("Dejarlo todo como estaba")).on_hover_text(tr("Quita la combinación y el arranque con Windows")).clicked() {
                        match atajo::quitar() {
                            Ok(()) => self.avisar(tr("Todo como estaba: manda el de Windows."), false, None),
                            Err(e) => self.avisar(e, true, None),
                        }
                    }
                });
            });
            hoja(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(fuerte(tr("Icono junto al reloj"), 16.0));
                let puesto = !crate::bandeja::ventana().is_null();
                ui.horizontal(|ui| {
                    if interruptor(ui, puesto, true, tr("Icono junto al reloj")).clicked() {
                        match if puesto { crate::bandeja::quitar() } else { crate::bandeja::poner() } {
                            Ok(()) => self.avisar(if puesto { tr("Icono quitado.") } else { tr("Listo. Si no lo ves, está en la flecha que hay junto al reloj: arrástralo fuera.") }, false, None),
                            Err(e) => self.avisar(e, true, None),
                        }
                    }
                    ui.label(tr("Enseña siempre una cifra. Púlsalo para abrir este programa."));
                });
                ui.horizontal_wrapped(|ui| {
                    for (i, m) in crate::muestreo::MEDIDAS.iter().enumerate() {
                        ui.selectable_value(&mut a.cifra, i, tr(m));
                    }
                });
                ui.add(Label::new(RichText::new(tr("Al encenderlo se abre con Windows y sigue apuntando el historial aunque cierres esta ventana. Si no lo enciendes, al cerrar no queda nada en marcha.")).color(k.tenue)).wrap());
            });
            hoja(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(fuerte(tr("Aspecto"), 16.0));
                ui.horizontal(|ui| {
                    for (t, n) in [(Tema::Sistema, tr("Como Windows")), (Tema::Claro, tr("Claro")), (Tema::Oscuro, tr("Oscuro"))] {
                        ui.selectable_value(&mut a.tema, t, n);
                    }
                });
                ui.add_space(6.0);
                ui.label(tr("Idioma"));
                ui.horizontal_wrapped(|ui| {
                    use crate::idiomas::{IDIOMAS, actual};
                    ui.selectable_value(&mut a.idioma, String::new(), tr("Como Windows"));
                    for i in &IDIOMAS {
                        // Las letras de otras escrituras solo se cargan al usarlas.
                        let nombre = if i.codigo == actual().codigo { i.nombre } else { i.nombre.split(" · ").next().unwrap_or("") };
                        ui.selectable_value(&mut a.idioma, i.codigo.to_string(), nombre);
                    }
                });
                ui.add_space(6.0);
                ui.checkbox(&mut a.encima, tr("Dejar esta ventana siempre encima"));
                ui.checkbox(&mut a.suave, tr("Gráficas que se deslizan")).on_hover_text(tr("Se ven mejor y gastan un poco más, solo mientras miras Rendimiento."));
            });
            hoja(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(fuerte(tr("Cada cuánto se mira el equipo"), 16.0));
                ui.horizontal(|ui| {
                    for (ms, n) in [(500, tr("Medio segundo")), (1000, tr("1 segundo")), (2000, tr("2 segundos")), (4000, tr("4 segundos")), (0, tr("En pausa"))] {
                        ui.selectable_value(&mut a.ritmo, ms, n);
                    }
                });
                let yo = std::process::id();
                if let Some(p) = self.foto.procesos.iter().find(|p| p.pid == yo) {
                    ui.label(RichText::new(trf("Este programa usa ahora {} de procesador y {} de memoria. Cada mirada cuesta {} ms.", &[&(crate::formato::tanto(p.uso.cpu)), &(crate::formato::gigas(p.uso.memoria as f64)), &format_args!("{:.0}", self.foto.coste.as_secs_f64() * 1000.0)])).color(k.tenue));
                }
            });
            ui.label(RichText::new(trf("{} {} · Software libre (MIT) · No se conecta a internet.", &[&(crate::NOMBRE), &(env!("CARGO_PKG_VERSION"))])).small().color(k.tenue));
        });
        self.cambiar_ajustes(ui.ctx(), a);
    }
}

