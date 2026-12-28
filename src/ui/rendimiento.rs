use crate::idiomas::{tr, trf};
use std::sync::Arc;
use std::time::SystemTime;

use eframe::egui::*;

use super::App;
use super::estilo::*;
use super::graficas::{Serie, TRAMOS, grande, leyenda, mini, tope};
use crate::formato::*;
use crate::muestreo::Punto;

#[derive(Clone, Copy, PartialEq, Default)]
enum Que {
    #[default]
    Procesador,
    Memoria,
    Disco(usize),
    Red(usize),
    Grafica(usize),
}

#[derive(Default)]
pub struct Estado {
    que: Que,
    tramo: usize,
    por_nucleo: bool,
}

fn sacar(h: &[Arc<Punto>], f: impl Fn(&Punto) -> Option<f32>) -> Vec<(SystemTime, f32)> {
    h.iter().filter_map(|p| Some((p.hora, f(p)?))).collect()
}

fn maximo(s: &[Serie], minimo: f32) -> f32 {
    tope(s.iter().flat_map(|s| s.puntos.iter().map(|p| p.1)).fold(0.0, f32::max), minimo)
}

/// Parejas de dato y valor, en columnas.
fn datos(ui: &mut Ui, v: &[(&str, String)]) {
    let k = colores(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 12.0);
        for (t, x) in v.iter().filter(|x| !x.1.is_empty()) {
            let ancho = (x.chars().count() as f32 * 9.0).clamp(130.0, 320.0);
            let (r, _) = ui.allocate_exact_size(vec2(ancho, 40.0), Sense::hover());
            escribir(ui, r.left_top(), Align2::LEFT_TOP, t, FontId::proportional(12.5), k.tenue, ancho);
            escribir(ui, r.left_bottom(), Align2::LEFT_BOTTOM, x, negrita(15.5), k.tinta, ancho);
        }
    });
}

impl App {
    pub fn rendimiento(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        let f = self.foto.clone();
        let minuto = self.ultimos(64);
        let suave = self.suave(ui.ctx());
        // Nombre, segunda línea, valores y techo de cada aparato.
        let mut v = vec![
            (Que::Procesador, tr("Procesador").to_string(), format!("{} · {} GHz{}", tanto(f.cpu), coma(format!("{:.2}", f.mhz / 1000.0)), f.grados.and_then(|g| g.ok()).map_or(String::new(), |g| format!(" · {g:.0} °C"))), 0, sacar(&minuto, |p| Some(p.v[0])), 100.0),
            (Que::Memoria, tr("Memoria").into(), trf("{} de {}", &[&gigas(f.memoria.usada() as f64), &gigas(f.memoria.total as f64)]), 1, sacar(&minuto, |p| Some(p.v[1])), 100.0),
        ];
        for (i, d) in f.discos.iter().enumerate() {
            let grados = d.grados.map_or(String::new(), |g| format!(" · {g:.0} °C"));
            v.push((Que::Disco(i), trf("Disco {}", &[&(if d.letras.is_empty() { d.numero.to_string() } else { d.letras.clone() })]), tanto(d.activo) + &grados, 2, sacar(&minuto, |p| p.discos.get(i).map(|x| x[0])), 100.0));
        }
        for (i, t) in f.tarjetas.iter().enumerate() {
            let s = sacar(&minuto, |p| p.tarjetas.get(i).map(|x| x[0] + x[1]));
            let m = tope(s.iter().map(|x| x.1).fold(0.0, f32::max), 125_000.0);
            v.push((Que::Red(i), t.tipo.into(), format!("↓ {}  ↑ {}", bits(t.baja), bits(t.sube)), 3, s, m));
        }
        for (i, g) in f.graficas.iter().enumerate() {
            let grados = g.grados.map_or(String::new(), |g| format!(" · {g:.0} °C"));
            v.push((Que::Grafica(i), if g.npu { "NPU" } else { tr("Gráfica") }.into(), tanto(g.uso) + &grados, 4, sacar(&minuto, |p| p.graficas.get(i).map(|x| x[0])), 100.0));
        }
        if !v.iter().any(|x| x.0 == self.r.que) {
            self.r.que = Que::Procesador;
        }
        Panel::left("aparatos").exact_size(228.0).resizable(false).show_separator_line(false).frame(Frame::new().inner_margin(Margin { right: 8, ..Default::default() })).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (que, t, x, c, s, m) in v {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
                    let aqui = que == self.r.que;
                    resp.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, aqui, format!("{t}: {x}")));
                    ui.painter().rect(r, 10.0, if aqui { k.hoja } else if resp.hovered() { k.realce } else { k.fondo }, Stroke::new(if aqui { 2.0 } else { 0.0 }, k.medidas[c]), StrokeKind::Inside);
                    let g = Rect::from_min_size(r.min + vec2(10.0, 11.0), vec2(58.0, 36.0));
                    ui.painter().rect(g, 4.0, k.hoja, Stroke::new(1.0, k.linea), StrokeKind::Outside);
                    mini(ui, g, s, k.medidas[c], m, suave);
                    escribir(ui, pos2(g.right() + 12.0, r.top() + 20.0), Align2::LEFT_CENTER, &t, negrita(14.0), k.tinta, 140.0);
                    escribir(ui, pos2(g.right() + 12.0, r.top() + 39.0), Align2::LEFT_CENTER, &x, FontId::proportional(12.5), k.tenue, 138.0);
                    if resp.clicked() {
                        self.r.que = que;
                    }
                }
            });
        });
        CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
            hoja(ui, |ui| {
                ui.set_min_height(ui.available_height());
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 6.0);
                    self.aparato(ui);
                });
            });
        });
    }

    fn aparato(&mut self, ui: &mut Ui) {
        let k = colores(ui.ctx());
        let f = self.foto.clone();
        let fijo = self.m.fijo.clone();
        let tramo = TRAMOS[self.r.tramo].1;
        let h = self.ultimos(tramo as u64 + 5);
        // En una hora entera no se nota.
        let suave = self.suave(ui.ctx()).filter(|_| tramo <= 300.0);
        let (nombre, detalle) = match self.r.que {
            Que::Procesador => (tr("Procesador").into(), fijo.cpu.clone()),
            Que::Memoria => (tr("Memoria").into(), fijo.ram.clone()),
            Que::Disco(i) => (trf("Disco {}", &[&(f.discos[i].letras)]), format!("{} · {}", f.discos[i].nombre, if f.discos[i].ssd { "SSD" } else { tr("Disco duro") })),
            Que::Red(i) => (f.tarjetas[i].tipo.into(), f.tarjetas[i].nombre.clone()),
            Que::Grafica(i) => (if f.graficas[i].npu { "NPU" } else { tr("Gráfica") }.into(), f.graficas[i].nombre.clone()),
        };
        let botones = |ui: &mut Ui, elegido: &mut usize| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, t) in TRAMOS.iter().take(4).enumerate() {
                if ui.add(Button::new(tr(t.0)).selected(*elegido == i)).clicked() {
                    *elegido = i;
                }
            }
        };
        // Los botones van al lado del nombre si hay sitio, y si no, debajo.
        let hueco = ui.available_width() - 290.0;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(if hueco > 200.0 { hueco } else { ui.available_width() });
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(fuerte(nombre, 20.0));
                ui.add(Label::new(RichText::new(detalle).color(k.tenue)).truncate());
            });
            if hueco > 200.0 {
                botones(ui, &mut self.r.tramo);
            }
        });
        if hueco <= 200.0 {
            ui.horizontal(|ui| botones(ui, &mut self.r.tramo));
        }
        ui.add_space(6.0);
        let uno = |nombre, c: usize, puntos| Serie { nombre, color: k.medidas[c], puntos };
        let alto = (ui.available_height() - 190.0).clamp(200.0, 460.0);
        let porciento = |x: f32| tanto(x);
        let velocidad = |x: f32| por_segundo(x as f64);
        let red = |x: f32| bits(x as f64);
        let bytes = |x: f32| gigas(x as f64);
        match self.r.que {
            Que::Procesador => {
                if ui.add(Button::new(if self.r.por_nucleo { tr("Ver todo junto") } else { tr("Ver cada hilo") })).clicked() {
                    self.r.por_nucleo = !self.r.por_nucleo;
                }
                if self.r.por_nucleo {
                    let n = f.nucleos.len();
                    let columnas = if n > 32 { 8 } else { 4 };
                    let an = (ui.available_width() - 8.0 * (columnas - 1) as f32) / columnas as f32;
                    Grid::new("nucleos").spacing(vec2(8.0, 8.0)).show(ui, |ui| {
                        for i in 0..n {
                            let (r, _) = ui.allocate_exact_size(vec2(an, 58.0), Sense::hover());
                            ui.painter().rect(r, 5.0, k.hoja, Stroke::new(1.0, k.linea), StrokeKind::Inside);
                            mini(ui, Rect::from_min_max(r.min + vec2(2.0, 22.0), r.max - vec2(2.0, 2.0)), sacar(&h, |p| p.nucleos.get(i).copied()), k.medidas[0], 100.0, suave);
                            escribir(ui, r.left_top() + vec2(7.0, 5.0), Align2::LEFT_TOP, &trf("Hilo {}", &[&(i + 1)]), FontId::proportional(11.5), k.tenue, 60.0);
                            escribir(ui, r.right_top() + vec2(-7.0, 5.0), Align2::RIGHT_TOP, &tanto(f.nucleos[i]), negrita(11.5), k.tinta, 60.0);
                            if i % columnas == columnas - 1 {
                                ui.end_row();
                            }
                        }
                    });
                } else {
                    grande(ui, alto, &[uno(tr("Uso"), 0, sacar(&h, |p| Some(p.v[0])))], tramo, 100.0, suave, &porciento);
                }
                ui.add_space(10.0);
                let encendido = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() } / 1000;
                let mut v = vec![
                    (tr("Uso"), tanto(f.cpu)),
                    (tr("Velocidad"), coma(format!("{:.2} GHz", f.mhz / 1000.0))),
                    (tr("Velocidad base"), coma(format!("{:.2} GHz", fijo.base_mhz as f32 / 1000.0))),
                    (tr("Núcleos e hilos"), format!("{} / {}", fijo.nucleos, fijo.hilos)),
                    (tr("Procesos"), f.procesos.len().to_string()),
                    (tr("Hilos abiertos"), f.procesos.iter().map(|p| p.hilos).sum::<u32>().to_string()),
                    (tr("Encendido desde hace"), duracion(encendido)),
                ];
                if let Some(g) = f.grados {
                    v.push((tr("Temperatura"), g.map_or("—".into(), |g| format!("{g:.0} °C"))));
                }
                datos(ui, &v);
                ui.add_space(8.0);
                match f.grados {
                    Some(Err(x)) => _ = ui.label(RichText::new(crate::temperatura::motivo(x)).small().color(k.tenue)),
                    None if crate::temperatura::se_puede() => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr("Windows no da la temperatura del procesador.")).small().color(k.tenue));
                            if ui.add_enabled(!self.termometro_ocupado, Button::new(tr("Cómo verla…")).small()).clicked() {
                                self.termometro = Some(super::termometro::Pregunta::Poner);
                            }
                        });
                    }
                    None => _ = ui.label(RichText::new(tr("La temperatura del procesador no sale: Windows no la da.")).small().color(k.tenue)),
                    _ => {}
                }
            }
            Que::Memoria => {
                let t = f.memoria.total as f32;
                grande(ui, alto - 30.0, &[uno(tr("En uso"), 1, sacar(&h, |p| Some(p.v[1] / 100.0 * t)))], tramo, t, suave, &bytes);
                ui.add_space(12.0);
                let m = &f.memoria;
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
                let usada = m.usada() as f32 / t * r.width();
                ui.painter().rect_filled(r, 5.0, k.linea);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(usada, 18.0)), 5.0, k.medidas[1]);
                ui.add_space(6.0);
                datos(ui, &[(tr("En uso"), gigas(m.usada() as f64)), (tr("Libre"), gigas(m.libre as f64)), (tr("Total"), gigas(m.total as f64)), (tr("Prometida a los programas"), trf("{} de {}", &[&gigas(m.comprometida as f64), &gigas(m.limite as f64)])), (tr("Guardada por si acaso"), gigas(m.cache as f64)), (tr("Del núcleo de Windows"), gigas(m.nucleo as f64))]);
                ui.add_space(8.0);
                ui.label(RichText::new(tr("Windows guarda archivos en la memoria que sobra para ir más rápido, y la suelta en cuanto hace falta. Los «limpiadores» de memoria solo consiguen que tenga que volver a leerlos.")).small().color(k.tenue));
            }
            Que::Disco(i) => {
                let d = &f.discos[i];
                ui.label(RichText::new(tr("Tiempo trabajando")).small().color(k.tenue));
                grande(ui, 170.0, &[uno(tr("Trabajando"), 2, sacar(&h, |p| p.discos.get(i).map(|x| x[0])))], tramo, 100.0, suave, &porciento);
                let s = [uno(tr("Lee"), 2, sacar(&h, |p| p.discos.get(i).map(|x| x[1]))), uno(tr("Escribe"), 0, sacar(&h, |p| p.discos.get(i).map(|x| x[2])))];
                ui.add_space(8.0);
                leyenda(ui, &s);
                grande(ui, 150.0, &s, tramo, maximo(&s, 1048576.0), suave, &velocidad);
                ui.add_space(10.0);
                datos(ui, &[(tr("Trabajando"), tanto(d.activo)), (tr("Lee"), por_segundo(d.lee)), (tr("Escribe"), por_segundo(d.escribe)), (tr("Tamaño"), gigas(d.tamano as f64)), (tr("Temperatura"), d.grados.map_or(tr("No la da").into(), |g| format!("{g:.0} °C")))]);
                if let Some(s) = &d.salud {
                    ui.add_space(6.0);
                    let mal = s.avisa || s.gastado.is_some_and(|x| x >= 100);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(if mal { "\u{E7BA}" } else { "\u{E73E}" }).font(simbolo(14.0)).color(if mal { k.mal } else { k.bien }));
                        ui.label(fuerte(if s.avisa { tr("El disco avisa de que puede fallar: copia ya lo importante a otro sitio.") } else if mal { tr("Ha pasado la vida que le calcula el fabricante. Ten copia de lo importante.") } else { tr("El disco dice que está bien") }, 13.5));
                    });
                    let mut v = vec![];
                    v.extend(s.gastado.map(|x| (tr("Vida gastada"), tanto(x as f32))));
                    v.extend(s.escrito.map(|x| (tr("Escrito en total"), gigas(x as f64))));
                    v.extend(s.horas.map(|x| (tr("Encendido en total"), trf("{} horas", &[&x]))));
                    v.extend(s.errores.map(|x| (tr("Errores"), x.to_string())));
                    datos(ui, &v);
                }
                for l in d.letras.split_whitespace() {
                    let (libre, total) = crate::sistema::equipo::espacio(&format!("{l}\\"));
                    if total > 0 {
                        ui.add_space(8.0);
                        ui.label(trf("{}  {} libres de {}", &[&l, &gigas(libre as f64), &gigas(total as f64)]));
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                        ui.painter().rect_filled(r, 4.0, k.linea);
                        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * (1.0 - libre as f32 / total as f32), 10.0)), 4.0, k.medidas[2]);
                    }
                }
            }
            Que::Red(i) => {
                let t = &f.tarjetas[i];
                let s = [uno(tr("Baja"), 3, sacar(&h, |p| p.tarjetas.get(i).map(|x| x[0]))), uno(tr("Sube"), 0, sacar(&h, |p| p.tarjetas.get(i).map(|x| x[1])))];
                leyenda(ui, &s);
                grande(ui, alto, &s, tramo, maximo(&s, 125_000.0), suave, &red);
                ui.add_space(10.0);
                datos(ui, &[(tr("Baja"), bits(t.baja)), (tr("Sube"), bits(t.sube)), (tr("Velocidad de la conexión"), bits(t.velocidad as f64 / 8.0))]);
            }
            Que::Grafica(i) => {
                let g = &f.graficas[i];
                ui.label(RichText::new(tr("Uso")).small().color(k.tenue));
                grande(ui, 170.0, &[uno(tr("Uso"), 4, sacar(&h, |p| p.graficas.get(i).map(|x| x[0])))], tramo, 100.0, suave, &porciento);
                ui.add_space(8.0);
                let (memoria, usada, total) = if g.npu { (tr("Memoria que toma de la RAM"), g.prestada, g.prestada_total) } else { (tr("Memoria propia"), g.memoria, g.memoria_total) };
                ui.label(RichText::new(memoria).small().color(k.tenue));
                grande(ui, 140.0, &[uno(tr("Memoria"), 4, sacar(&h, |p| p.graficas.get(i).map(|x| x[1])))], tramo, (total as f32).max(1.0), suave, &bytes);
                ui.add_space(10.0);
                let mut v = vec![(tr("Uso"), tanto(g.uso)), (memoria, trf("{} de {}", &[&gigas(usada as f64), &gigas(total as f64)])), (tr("Temperatura"), g.grados.map_or(tr("No la da").into(), |x| format!("{x:.0} °C")))];
                // Lo que este aparato no da, no se enseña.
                v.extend(g.mhz.map(|x| (tr("Velocidad"), format!("{x:.0} MHz"))));
                v.extend(g.vatios.map(|x| format!("{x:.0} W")).or(g.gasto.map(|x| trf("{} de su máximo", &[&tanto(x)]))).map(|x| (tr("Consumo"), x)));
                v.extend(g.vueltas.map(|x| (tr("Ventilador"), trf("{} vueltas por minuto", &[&x]))));
                if !g.npu && g.prestada_total > 0 {
                    v.push((tr("Memoria que toma de la RAM"), gigas(g.prestada as f64)));
                }
                let mut m = g.motores.clone();
                m.sort_by_key(|x| x.0);
                v.extend(m.into_iter().map(|(t, x)| (t, tanto(x))));
                datos(ui, &v);
                if !g.controlador.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(trf("Controlador: {}", &[&g.controlador])).small().color(k.tenue));
                }
            }
        }
    }

    /// Si se está viendo una gráfica: lo que solo se pregunta entonces.
    pub fn mira_grafica(&self) -> bool {
        matches!(self.r.que, Que::Grafica(_))
    }
}
