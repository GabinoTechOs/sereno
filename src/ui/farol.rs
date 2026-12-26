//! El personaje: un farol de sereno. Su luz y su mirada dicen cómo va el PC desde cualquier página.

use crate::idiomas::tr;
use eframe::egui::*;

use super::App;
use crate::diagnostico::Nivel;
use crate::icono::{BASE, CAPERUZA, CRISTAL, OJO};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Animo {
    Tranquilo,
    /// Hay trabajo de verdad, pero nada va mal.
    Ocupado,
    Atento,
    Alarmado,
    Dormido,
}

impl Animo {
    pub fn luz(self) -> Color32 {
        match self {
            Animo::Tranquilo | Animo::Ocupado => Color32::from_rgb(0xFF, 0xD5, 0x6B),
            Animo::Atento => Color32::from_rgb(0xFF, 0x9D, 0x3D),
            Animo::Alarmado => Color32::from_rgb(0xFF, 0x6B, 0x62),
            Animo::Dormido => Color32::from_rgb(0x66, 0x75, 0x8D),
        }
    }

    pub fn dice(self) -> &'static str {
        match self {
            Animo::Tranquilo => tr("Todo sereno"),
            Animo::Ocupado => tr("Hay faena, todo bien"),
            Animo::Atento => tr("He visto algo"),
            Animo::Alarmado => tr("¡Mira esto!"),
            Animo::Dormido => tr("Echando una siesta"),
        }
    }
}

impl App {
    pub fn animo(&self) -> Animo {
        match self.hallazgos.first().map(|h| h.nivel) {
            _ if self.aj.ritmo == 0 => Animo::Dormido,
            Some(Nivel::Grave) => Animo::Alarmado,
            Some(Nivel::Atento) => Animo::Atento,
            _ if self.foto.cpu > 40.0 || self.foto.graficas.iter().any(|g| g.uso > 50.0) => Animo::Ocupado,
            _ => Animo::Tranquilo,
        }
    }

    /// Cada pocas miradas parpadea. Va con la lectura del equipo para no gastar nada de más.
    pub fn parpadea(&self, ctx: &Context) -> bool {
        let t = self.vista.elapsed().as_secs_f32();
        let toca = self.foto.numero % 6 == 2 && t < 0.13;
        if toca {
            ctx.request_repaint_after(std::time::Duration::from_millis(140));
        }
        toca
    }
}

/// `metal` es el color del armazón: claro sobre la noche, oscuro sobre papel.
pub fn farol(p: &Painter, r: Rect, a: Animo, metal: Color32, cierra: bool) {
    let (c, m) = (r.center(), r.height().min(r.width()) / 2.0);
    let en = |x: f32, y: f32| c + vec2(x, y) * m;
    let luz = a.luz();
    if a != Animo::Dormido {
        for i in 1..=5 {
            p.circle_filled(en(0.0, 0.12), m * (0.55 + i as f32 * 0.11), luz.gamma_multiply(0.045));
        }
    }
    let pieza = |t: &[(f32, f32)], color: Color32| {
        // El borde del mismo color y con esquinas redondas suaviza la figura.
        p.add(Shape::convex_polygon(t.iter().map(|t| en(t.0, t.1)).collect(), color, Stroke::new(m * 0.06, color)));
    };
    p.circle_stroke(en(0.0, -0.79), m * 0.12, Stroke::new((m * 0.07).max(1.0), metal));
    pieza(&CRISTAL, luz);
    pieza(&CAPERUZA, metal);
    pieza(&BASE, metal);
    let tinta = Color32::from_rgb(0x14, 0x1D, 0x2E);
    let trazo = Stroke::new((m * 0.085).max(1.2), tinta);
    for lado in [-1.0f32, 1.0] {
        let (x, y) = (OJO.0 * lado, OJO.1);
        match a {
            _ if cierra => _ = p.line_segment([en(x - 0.09, y + 0.02), en(x + 0.09, y + 0.02)], trazo),
            Animo::Dormido => _ = p.line_segment([en(x - 0.10, y + 0.06), en(x + 0.10, y + 0.06)], trazo),
            Animo::Tranquilo => _ = p.rect_filled(Rect::from_center_size(en(x, y), vec2(OJO.2, OJO.3) * 2.0 * m), OJO.2 * m, tinta),
            Animo::Ocupado => {
                // Mira de lado: está pendiente de algo.
                p.rect_filled(Rect::from_center_size(en(x + 0.07, y), vec2(OJO.2, OJO.3) * 2.0 * m), OJO.2 * m, tinta);
            }
            Animo::Atento => {
                p.circle_filled(en(x, y + 0.03), m * 0.105, tinta);
                let alza = if lado > 0.0 { 0.09 } else { 0.0 };
                p.line_segment([en(x - 0.10, y - 0.15 - alza * 0.4), en(x + 0.10, y - 0.15 - alza)], Stroke::new(trazo.width * 0.7, tinta));
            }
            Animo::Alarmado => {
                p.circle_filled(en(x, y + 0.05), m * 0.115, tinta);
                p.line_segment([en(x - 0.11 * lado, y - 0.10), en(x + 0.11 * lado, y - 0.20)], trazo);
            }
        }
    }
    if matches!(a, Animo::Tranquilo | Animo::Ocupado) {
        let x = if a == Animo::Ocupado { 0.07 } else { 0.0 };
        p.add(Shape::line((0..=8).map(|i| i as f32 / 4.0 - 1.0).map(|t| en(x + t * 0.13, 0.36 - t * t * 0.07)).collect(), Stroke::new(trazo.width * 0.75, tinta)));
    }
}
