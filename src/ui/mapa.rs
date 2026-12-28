//! El mapa: cada programa ocupa tanto sitio como gasta.

use eframe::egui::*;

use super::App;
use super::estilo::*;
use super::resumen::cifra_de_programa;
use crate::idiomas::{tr, trf};
use crate::muestreo::{Grupo, MEDIDAS};

/// Reparte `z` entre valores ya ordenados de más a menos, procurando que salgan cuadrados y no tiras.
fn repartir(valores: &[f64], z: Rect) -> Vec<Rect> {
    let total: f64 = valores.iter().sum();
    if total <= 0.0 || z.width() <= 0.0 || z.height() <= 0.0 {
        return vec![Rect::NOTHING; valores.len()];
    }
    let escala = z.width() as f64 * z.height() as f64 / total;
    let v: Vec<f64> = valores.iter().map(|x| x * escala).collect();
    let (mut salida, mut hueco, mut i) = (Vec::with_capacity(v.len()), z, 0);
    while i < v.len() {
        let lado = hueco.width().min(hueco.height()).max(0.01) as f64;
        // Lo alargado que sale el peor de una fila con esta suma.
        let peor = |suma: f64, x: f64| {
            let grueso = suma / lado;
            let largo = x / grueso;
            (grueso / largo).max(largo / grueso)
        };
        let (mut n, mut suma) = (1, v[i]);
        while i + n < v.len() {
            let s = suma + v[i + n];
            if peor(s, v[i]).max(peor(s, v[i + n])) > peor(suma, v[i]).max(peor(suma, v[i + n - 1])) {
                break;
            }
            suma = s;
            n += 1;
        }
        let grueso = (suma / lado) as f32;
        let mut paso = 0.0;
        for x in &v[i..i + n] {
            let largo = (x / suma * lado) as f32;
            salida.push(if hueco.width() >= hueco.height() { Rect::from_min_size(hueco.min + vec2(0.0, paso), vec2(grueso, largo)) } else { Rect::from_min_size(hueco.min + vec2(paso, 0.0), vec2(largo, grueso)) });
            paso += largo;
        }
        if hueco.width() >= hueco.height() { hueco.min.x += grueso } else { hueco.min.y += grueso }
        i += n;
    }
    salida
}

impl App {
    pub fn mapa(&mut self, ui: &mut Ui, medida: usize, grupos: Vec<&Grupo>) {
        let k = colores(ui.ctx());
        ui.label(RichText::new(trf("Cuanto más grande, más usa: {}. Cambia de medida con las tarjetas de arriba.", &[&tr(MEDIDAS[medida])])).small().color(k.tenue));
        let (z, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let mut v: Vec<(&Grupo, f64)> = grupos.into_iter().map(|g| (g, super::programas::medida(&g.uso, medida))).filter(|x| x.1 > 0.0).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.clave.cmp(&b.0.clave)));
        let total: f64 = v.iter().map(|x| x.1).sum();
        if total <= 0.0 {
            ui.painter().text(z.center(), Align2::CENTER_CENTER, tr("Ahora mismo nadie lo usa."), FontId::proportional(14.0), k.tenue);
            return;
        }
        // Los muy pequeños no se verían: van juntos en uno solo.
        let corte = v.iter().position(|x| x.1 / total * (z.area() as f64) < 260.0).unwrap_or(v.len()).min(60);
        let resto: Vec<_> = v.split_off(corte);
        let mut valores: Vec<f64> = v.iter().map(|x| x.1).collect();
        let sobra: f64 = resto.iter().map(|x| x.1).sum();
        if !resto.is_empty() {
            // Con un mínimo para que quepa el dedo, y siempre el último.
            valores.push(sobra.max(total * 0.004));
        }
        let mayor = valores[0];
        for (n, (r, valor)) in repartir(&valores, z).into_iter().zip(&valores).enumerate() {
            let r = r.shrink(1.0);
            let g = v.get(n).map(|x| x.0);
            let clave = g.map(|g| (g.clave.clone(), None));
            let s = ui.interact(r, ui.scope_id().with(("mapa", g.map_or("", |g| &g.clave))), Sense::click());
            let aqui = clave.as_ref().is_some_and(|c| self.p.esta(c));
            let nombre = g.map_or_else(|| trf("Otros {}", &[&resto.len()]), |g| g.nombre.clone());
            let cifra = cifra_de_programa(medida, *valor as f32);
            s.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, aqui, format!("{nombre}: {cifra}")));
            let fondo = if g.is_some() { mezcla(k.hoja, k.medidas[medida], 0.16 + 0.34 * (valor / mayor) as f32) } else { k.realce };
            ui.painter().rect(r, 5.0, fondo, Stroke::new(if aqui { 2.5 } else if s.hovered() { 1.5 } else { 0.0 }, k.tinta), StrokeKind::Inside);
            let dentro = r.shrink(8.0);
            if let Some(g) = g
                && dentro.width() > 18.0
                && dentro.height() > 18.0
            {
                let lado = if dentro.width() > 90.0 && dentro.height() > 80.0 { 28.0 } else { 18.0 };
                self.icono(ui, &g.ficha, Rect::from_min_size(dentro.min, vec2(lado, lado)));
                if dentro.width() > 60.0 && dentro.height() > lado + 20.0 {
                    escribir(ui, pos2(dentro.left(), dentro.top() + lado + 12.0), Align2::LEFT_CENTER, &nombre, negrita(13.0), k.tinta, dentro.width());
                    if dentro.height() > lado + 38.0 {
                        escribir(ui, pos2(dentro.left(), dentro.top() + lado + 30.0), Align2::LEFT_CENTER, &cifra, FontId::proportional(13.0), k.tinta, dentro.width());
                    }
                }
            } else if g.is_none() && dentro.width() > 50.0 && dentro.height() > 14.0 {
                escribir(ui, dentro.left_top(), Align2::LEFT_TOP, &nombre, FontId::proportional(12.5), k.tenue, dentro.width());
            }
            let Some((g, clave)) = g.zip(clave) else {
                s.on_hover_text(format!("{nombre}\n{}", cifra_de_programa(medida, sobra as f32)));
                continue;
            };
            let s = s.on_hover_text(format!("{nombre}\n{cifra}"));
            if s.clicked() || s.secondary_clicked() && !aqui {
                self.p.elegir_en_el_mapa(clave);
            }
            s.context_menu(|ui| {
                ui.set_min_width(190.0);
                self.botones(ui, g, None, true);
            });
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reparte_todo_sin_pisarse() {
        let z = Rect::from_min_size(pos2(10.0, 20.0), vec2(600.0, 400.0));
        for v in [vec![1.0], vec![6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0], (1..60).rev().map(|x| (x * x) as f64).collect()] {
            let r = repartir(&v, z);
            let total: f64 = v.iter().sum();
            for (i, (a, x)) in r.iter().zip(&v).enumerate() {
                assert!((a.area() as f64 - x / total * 240_000.0).abs() < 30.0, "{a:?}");
                assert!(z.expand(0.5).contains_rect(*a), "{a:?}");
                assert!(r[..i].iter().all(|b| a.shrink(0.1).intersect(b.shrink(0.1)).area() <= 0.0 || !a.shrink(0.1).intersects(b.shrink(0.1))));
            }
        }
        assert_eq!(repartir(&[0.0, 0.0], z).len(), 2);
    }
}
