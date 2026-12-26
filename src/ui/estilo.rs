//! Colores, letras y piezas que se repiten. El color queda para los datos: cada medida tiene el suyo y no cambia nunca.

use std::sync::Arc;

use eframe::egui::*;

use crate::ajustes::Tema;

#[derive(Clone, Copy)]
pub struct Colores {
    pub fondo: Color32,
    pub hoja: Color32,
    pub realce: Color32,
    pub elegido: Color32,
    pub linea: Color32,
    pub tinta: Color32,
    pub tenue: Color32,
    /// La luz del farol: lo encendido y lo elegido.
    pub marca: Color32,
    pub medidas: [Color32; 5],
    pub bien: Color32,
    pub aviso: Color32,
    pub mal: Color32,
}

/// El lateral es de noche en los dos temas: es la calle del sereno.
pub const NOCHE: Color32 = c(0x16223A);
pub const NOCHE_CLARA: Color32 = c(0x26365A);
pub const METAL: Color32 = c(0xE2E9F4);
pub const METAL_TENUE: Color32 = c(0xA9B6CC);

const fn c(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

// Las cinco medidas están comprobadas para distinguirse también con daltonismo.
const CLARO: Colores = Colores { fondo: c(0xF1F3F6), hoja: c(0xFFFFFF), realce: c(0xF3F5F9), elegido: c(0xFFEFC9), linea: c(0xE0E4EB), tinta: c(0x181C25), tenue: c(0x596274), marca: c(0xD98A00), medidas: [c(0x257DE0), c(0xF47230), c(0x00B894), c(0xF2A600), c(0xEE7FAC)], bien: c(0x0AAC23), aviso: c(0xFBB315), mal: c(0xDC3C3D) };
const OSCURO: Colores = Colores { fondo: c(0x11151D), hoja: c(0x1B1F28), realce: c(0x262B37), elegido: c(0x413722), linea: c(0x2E333F), tinta: c(0xEEF1F6), tenue: c(0xA0A8B8), marca: c(0xE5A52E), medidas: [c(0x338CED), c(0xE76624), c(0x00A888), c(0xD28E05), c(0xE24D8B)], bien: c(0x0AAC23), aviso: c(0xFBB315), mal: c(0xF06263) };

pub fn colores(ctx: &Context) -> Colores {
    if ctx.global_style().visuals.dark_mode { OSCURO } else { CLARO }
}

pub fn mezcla(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

pub fn vestir(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let carpeta = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    for (nombre, archivos) in [("texto", ["segoeui.ttf", "segoeui.ttf"]), ("negrita", ["seguisb.ttf", "segoeuib.ttf"]), ("iconos", ["SegoeIcons.ttf", "segmdl2.ttf"])] {
        let mut lista = base.clone();
        if let Some(datos) = archivos.iter().find_map(|a| std::fs::read(carpeta.join(a)).ok()) {
            f.font_data.insert(nombre.into(), Arc::new(FontData::from_owned(datos)));
            lista.insert(0, nombre.into());
        }
        let extra = crate::idiomas::actual().letra[(nombre == "negrita") as usize];
        if !extra.is_empty()
            && let Ok(datos) = std::fs::read(carpeta.join(extra))
        {
            // Nirmala trae la negrita en el mismo archivo.
            let cual = (nombre == "negrita" && extra.starts_with("Nirmala")) as u32;
            f.font_data.insert(format!("{nombre}+"), Arc::new(FontData { index: cual, ..FontData::from_owned(datos) }));
            lista.insert(1, format!("{nombre}+"));
        }
        f.families.insert(if nombre == "texto" { FontFamily::Proportional } else { FontFamily::Name(nombre.into()) }, lista);
    }
    ctx.set_fonts(f);
    for (tema, k) in [(Theme::Light, CLARO), (Theme::Dark, OSCURO)] {
        ctx.style_mut_of(tema, |s| {
            for (e, t) in [(TextStyle::Body, 14.0), (TextStyle::Button, 14.0), (TextStyle::Small, 12.5)] {
                s.text_styles.insert(e, FontId::proportional(t));
            }
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(12.0, 5.0);
            s.spacing.interact_size.y = 30.0;
            s.spacing.menu_margin = Margin::same(6);
            s.interaction.selectable_labels = false;
            s.interaction.tooltip_delay = 0.35;
            let v = &mut s.visuals;
            v.panel_fill = k.fondo;
            v.window_fill = k.hoja;
            v.window_stroke = Stroke::new(1.0, k.linea);
            v.window_corner_radius = CornerRadius::same(12);
            v.menu_corner_radius = CornerRadius::same(8);
            v.extreme_bg_color = k.hoja;
            v.selection.bg_fill = k.elegido;
            v.selection.stroke = Stroke::new(1.0, k.tinta);
            v.hyperlink_color = k.marca;
            let w = &mut v.widgets;
            w.noninteractive.bg_stroke = Stroke::new(1.0, k.linea);
            w.noninteractive.fg_stroke = Stroke::new(1.0, k.tinta);
            let borde = mezcla(k.linea, k.tenue, 0.35);
            for (e, fondo, b) in [(&mut w.inactive, k.hoja, borde), (&mut w.hovered, k.realce, k.tenue), (&mut w.active, k.elegido, k.tinta), (&mut w.open, k.realce, k.tenue)] {
                e.bg_fill = fondo;
                e.weak_bg_fill = fondo;
                e.bg_stroke = Stroke::new(1.0, b);
                e.fg_stroke = Stroke::new(1.0, k.tinta);
                e.corner_radius = CornerRadius::same(7);
                e.expansion = 0.0;
            }
        });
    }
}

pub fn poner_tema(ctx: &Context, t: Tema) {
    ctx.set_theme(match t {
        Tema::Sistema => ThemePreference::System,
        Tema::Claro => ThemePreference::Light,
        Tema::Oscuro => ThemePreference::Dark,
    });
}

pub fn negrita(t: f32) -> FontId {
    FontId::new(t, FontFamily::Name("negrita".into()))
}

pub fn fuerte(x: impl Into<String>, t: f32) -> RichText {
    RichText::new(x).font(negrita(t))
}

pub fn simbolo(t: f32) -> FontId {
    FontId::new(t, FontFamily::Name("iconos".into()))
}

pub fn hoja<R>(ui: &mut Ui, dentro: impl FnOnce(&mut Ui) -> R) -> R {
    let k = colores(ui.ctx());
    Frame::new().fill(k.hoja).stroke(Stroke::new(1.0, k.linea)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(14)).show(ui, dentro).inner
}

/// Botón que destaca. Con `peligro`, en rojo.
pub fn principal(ui: &mut Ui, texto: &str, peligro: bool) -> Response {
    let k = colores(ui.ctx());
    let (fondo, letra) = if peligro { (Color32::from_rgb(0xC4, 0x2B, 0x2C), Color32::WHITE) } else { (k.tinta, k.hoja) };
    ui.add(Button::new(RichText::new(texto).color(letra).font(negrita(14.0))).fill(fondo).stroke(Stroke::NONE))
}

/// Interruptor de sí o no.
pub fn interruptor(ui: &mut Ui, si: bool, puede: bool, nombre: &str) -> Response {
    let k = colores(ui.ctx());
    let (r, s) = ui.allocate_exact_size(vec2(40.0, 22.0), if puede { Sense::click() } else { Sense::hover() });
    s.widget_info(|| WidgetInfo::selected(Role::CheckBox, puede, si, nombre));
    let t = ui.ctx().animate_bool_with_time(s.id, si, 0.12);
    let fondo = mezcla(mezcla(k.linea, k.tenue, 0.4), k.marca, t);
    let p = ui.painter();
    p.rect_filled(r, 11.0, if puede { fondo } else { mezcla(fondo, k.hoja, 0.55) });
    p.circle_filled(pos2(lerp(r.left() + 11.0..=r.right() - 11.0, t), r.center().y), 7.5, Color32::WHITE);
    if s.has_focus() {
        p.rect_stroke(r.expand(2.0), 13.0, Stroke::new(1.5, k.tinta), StrokeKind::Outside);
    }
    s
}

/// Texto que no se sale de su sitio: si no cabe, acaba en puntos suspensivos.
pub fn escribir(ui: &Ui, donde: Pos2, alinea: Align2, texto: &str, letra: FontId, color: Color32, ancho: f32) -> Rect {
    let mut j = text::LayoutJob::simple_singleline(texto.into(), letra, color);
    j.wrap = text::TextWrapping::truncate_at_width(ancho.max(0.0));
    let g = ui.painter().layout_job(j);
    // La letra deja hueco para los rabos de la «g» y parece caída junto a un icono.
    let sube = if alinea.y() == Align::Center { 1.0 } else { 0.0 };
    let r = alinea.anchor_size(donde - vec2(0.0, sube), g.size());
    ui.painter().galley(r.min, g, color);
    r
}
