//! Dibujo de las gráficas de tiempo.

use crate::idiomas::{tr, trf};
use std::time::{Duration, SystemTime};

use eframe::egui::*;

use super::estilo::{colores, escribir, mezcla};

pub struct Serie<'a> {
    pub nombre: &'a str,
    pub color: Color32,
    /// Hora y valor, de más antiguo a más nuevo.
    pub puntos: Vec<(SystemTime, f32)>,
}

/// Si entre dos lecturas pasa más de esto, es que nadie miraba: la línea se corta.
const HUECO: f32 = 150.0;

/// Segundos de `t` a `fin`. Sale negativo si `t` es posterior.
fn hace(t: SystemTime, fin: SystemTime) -> f32 {
    fin.duration_since(t).map_or_else(|e| -e.duration().as_secs_f32(), |d| d.as_secs_f32())
}

/// Dónde acaba la gráfica por la derecha. Con `retraso`, la lectura nueva entra deslizándose en vez de a saltos.
fn final_de<'a>(ultimos: impl Iterator<Item = &'a (SystemTime, f32)>, retraso: Option<Duration>) -> SystemTime {
    let u = ultimos.map(|x| x.0).max().unwrap_or(SystemTime::now());
    // Si las lecturas se retrasan, la gráfica no se escapa.
    retraso.map_or(u, |r| (SystemTime::now() - r).clamp(u - r, u))
}

/// Un tope redondo por encima del máximo, para que la escala no baile.
pub fn tope(maximo: f32, minimo: f32) -> f32 {
    let mut t = minimo;
    while t < maximo {
        for x in [2.0, 2.5, 2.0] {
            t *= x;
            if t >= maximo {
                break;
            }
        }
    }
    t
}

fn linea(ui: &Ui, r: Rect, s: &Serie, tramo: f32, maximo: f32, fin: SystemTime, relleno: bool) {
    let p = ui.painter().with_clip_rect(r.expand(1.0));
    let en = |t: SystemTime, v: f32| pos2(r.right() - hace(t, fin) / tramo * r.width(), r.bottom() - (v / maximo).clamp(0.0, 1.0) * r.height());
    // Con una hora entera hay más puntos que píxeles: de cada píxel se dibuja el más alto.
    let mut tiras: Vec<Vec<Pos2>> = vec![];
    let desde = s.puntos.partition_point(|x| hace(x.0, fin) > tramo).saturating_sub(1);
    let mut antes = None;
    for x in &s.puntos[desde..] {
        let q = en(x.0, x.1);
        let cortada = antes.is_none_or(|a| hace(a, x.0) > HUECO);
        antes = Some(x.0);
        match tiras.last_mut().and_then(|t| t.last_mut()) {
            Some(u) if q.x - u.x < 0.75 => u.y = u.y.min(q.y),
            None => tiras.push(vec![q]),
            _ if cortada => tiras.push(vec![q]),
            _ => tiras.last_mut().unwrap().push(q),
        }
    }
    for mut v in tiras {
        // Una lectura suelta también se tiene que ver.
        if v.len() == 1 {
            v.push(v[0] + vec2(1.0, 0.0));
        }
        if relleno {
            let mut m = Mesh::default();
            let color = s.color.gamma_multiply(0.13);
            for q in &v {
                m.colored_vertex(*q, color);
                m.colored_vertex(pos2(q.x, r.bottom()), color);
            }
            for i in 0..v.len() as u32 - 1 {
                let a = i * 2;
                m.add_triangle(a, a + 1, a + 2);
                m.add_triangle(a + 1, a + 2, a + 3);
            }
            p.add(m);
        }
        p.add(Shape::line(v, Stroke::new(if r.height() < 60.0 { 1.5 } else { 2.0 }, s.color)));
    }
}

/// Gráfica pequeña, sin números.
pub fn mini(ui: &Ui, r: Rect, puntos: Vec<(SystemTime, f32)>, color: Color32, maximo: f32, retraso: Option<Duration>) {
    let fin = final_de(puntos.last().into_iter(), retraso);
    linea(ui, r, &Serie { nombre: "", color, puntos }, 60.0, maximo, fin, true);
}

pub fn hora_local(t: SystemTime) -> String {
    let (_, _, h, m, s) = local(t);
    format!("{h}:{m:02}:{s:02}")
}

/// Con el día y el mes, y sin segundos: para lo de hace más de una hora.
pub fn dia_y_hora(t: SystemTime) -> String {
    let (d, mes, h, m, _) = local(t);
    trf("{}/{}, {}", &[&d, &mes, &format_args!("{h}:{m:02}")])
}

/// Día, mes, hora, minuto y segundo.
fn local(t: SystemTime) -> (u16, u16, u16, u16, u16) {
    // Segundos desde 1601 en el reloj de Windows, para pasar a la hora de aquí con sus cambios de verano.
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    let x = t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 / 100 + 116_444_736_000_000_000;
    unsafe {
        let f = FILETIME { dwLowDateTime: x as u32, dwHighDateTime: (x >> 32) as u32 };
        let (mut u, mut l): (SYSTEMTIME, SYSTEMTIME) = std::mem::zeroed();
        windows_sys::Win32::System::Time::FileTimeToSystemTime(&f, &mut u);
        windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l);
        (l.wDay, l.wMonth, l.wHour, l.wMinute, l.wSecond)
    }
}

/// Gráfica grande con escala y lectura al pasar el ratón. Devuelve la hora señalada.
pub fn grande(ui: &mut Ui, alto: f32, series: &[Serie], tramo: f32, maximo: f32, retraso: Option<Duration>, cifra: &dyn Fn(f32) -> String) -> (Response, Option<SystemTime>) {
    let k = colores(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::click());
    let dentro = Rect::from_min_max(r.min + vec2(0.0, 8.0), r.max - vec2(66.0, 20.0));
    let p = ui.painter();
    for i in 0..=2 {
        let y = lerp(dentro.bottom()..=dentro.top(), i as f32 / 2.0);
        p.hline(dentro.x_range(), y, Stroke::new(1.0, if i == 0 { mezcla(k.linea, k.tenue, 0.4) } else { k.linea }));
        p.text(pos2(dentro.right() + 8.0, y), Align2::LEFT_CENTER, cifra(maximo * i as f32 / 2.0), FontId::proportional(12.0), k.tenue);
    }
    let texto = |s: f32| if s > 3600.0 { trf("hace {}", &[&tr(TRAMOS.iter().find(|t| t.1 == s).map_or("", |t| t.0))]) } else if s >= 60.0 { trf("hace {} min", &[&format_args!("{:.0}", s / 60.0)]) } else { trf("hace {} s", &[&format_args!("{:.0}", s)]) };
    p.text(pos2(dentro.left(), r.bottom()), Align2::LEFT_BOTTOM, texto(tramo), FontId::proportional(12.0), k.tenue);
    p.text(pos2(dentro.right(), r.bottom()), Align2::RIGHT_BOTTOM, tr("ahora"), FontId::proportional(12.0), k.tenue);
    let fin = final_de(series.iter().filter_map(|s| s.puntos.last()), retraso);
    for s in series {
        linea(ui, dentro, s, tramo, maximo, fin, series.len() == 1);
    }
    let mut senalada = None;
    if let Some(m) = resp.hover_pos().filter(|m| dentro.expand2(vec2(4.0, 20.0)).contains(*m)) {
        let quiero = (dentro.right() - m.x).max(0.0) / dentro.width() * tramo;
        let cerca = |s: &Serie| s.puntos.iter().min_by(|a, b| (hace(a.0, fin) - quiero).abs().total_cmp(&(hace(b.0, fin) - quiero).abs())).copied();
        if let Some((t, _)) = series.first().and_then(cerca).filter(|x| hace(x.0, fin) <= tramo && (hace(x.0, fin) - quiero).abs() < (tramo * 0.02).max(5.0)) {
            senalada = Some(t);
            let x = dentro.right() - hace(t, fin) / tramo * dentro.width();
            p.vline(x, dentro.y_range(), Stroke::new(1.0, k.tenue));
            let filas: Vec<_> = series.iter().filter_map(|s| cerca(s).map(|c| (s, c.1))).collect();
            for (s, v) in &filas {
                let y = dentro.bottom() - (v / maximo).clamp(0.0, 1.0) * dentro.height();
                p.circle(pos2(x, y), 4.5, s.color, Stroke::new(2.0, k.hoja));
            }
            let (an, al) = (168.0, 26.0 + 18.0 * filas.len() as f32);
            let izq = if x + an + 14.0 > dentro.right() { x - an - 10.0 } else { x + 10.0 };
            let caja = Rect::from_min_size(pos2(izq.max(r.left()), dentro.top() + 6.0), vec2(an, al));
            p.rect(caja, 7.0, k.hoja, Stroke::new(1.0, mezcla(k.linea, k.tenue, 0.4)), StrokeKind::Inside);
            escribir(ui, caja.min + vec2(10.0, 5.0), Align2::LEFT_TOP, &if tramo > 3600.0 { dia_y_hora(t) } else { hora_local(t) }, FontId::proportional(12.0), k.tenue, an);
            for (i, (s, v)) in filas.iter().enumerate() {
                let y = caja.top() + 31.0 + 18.0 * i as f32;
                p.rect_filled(Rect::from_center_size(pos2(caja.left() + 15.0, y), vec2(10.0, 3.0)), 1.5, s.color);
                escribir(ui, pos2(caja.left() + 26.0, y), Align2::LEFT_CENTER, s.nombre, FontId::proportional(12.5), k.tenue, 70.0);
                escribir(ui, pos2(caja.right() - 10.0, y), Align2::RIGHT_CENTER, &cifra(*v), super::estilo::negrita(12.5), k.tinta, 90.0);
            }
        }
    }
    (resp, senalada)
}

/// Qué color es cada línea, cuando hay más de una.
pub fn leyenda(ui: &mut Ui, series: &[Serie]) {
    let k = colores(ui.ctx());
    ui.horizontal(|ui| {
        for s in series {
            let (r, _) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
            ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(12.0, 3.0)), 1.5, s.color);
            ui.label(RichText::new(s.nombre).small().color(k.tenue));
            ui.add_space(6.0);
        }
    });
}

/// Los cuatro primeros están en memoria. Los demás salen del disco y solo los tiene «Qué ha pasado».
pub const TRAMOS: [(&str, f32); 7] = [("1 min", 60.0), ("5 min", 300.0), ("15 min", 900.0), ("1 hora", 3600.0), ("1 día", 86_400.0), ("7 días", 604_800.0), ("30 días", 2_592_000.0)];


#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn topes() {
        assert_eq!(tope(0.0, 100.0), 100.0);
        assert_eq!(tope(150.0, 100.0), 200.0);
        assert_eq!(tope(450.0, 100.0), 500.0);
        assert_eq!(tope(1500.0, 100.0), 2000.0);
    }

    #[test]
    fn la_hora_tiene_forma() {
        assert_eq!(hora_local(SystemTime::now()).matches(':').count(), 2);
    }
}
