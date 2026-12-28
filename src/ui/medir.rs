//! Mide lo que tarda la ventana en responder: cambiar de página, ordenar la lista y dibujar. Solo con `--medir <archivo>`.

use std::time::{Duration, Instant};

use eframe::egui::*;

use super::{App, paginas};

pub struct Medida {
    archivo: String,
    paso: usize,
    /// Cuándo se pidió el cambio que se está esperando ver.
    desde: Option<Instant>,
    descanso: Instant,
    paginas: Vec<(String, f32)>,
    ordenes: Vec<f32>,
    trabajo: Vec<f32>,
    primera: Option<f32>,
}

/// Milisegundos desde que Windows creó este proceso.
fn desde_que_nacio() -> f32 {
    use windows_sys::Win32::Foundation::FILETIME;
    unsafe {
        let (mut c, mut s, mut n, mut u, mut a): (FILETIME, FILETIME, FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
        windows_sys::Win32::System::Threading::GetProcessTimes(windows_sys::Win32::System::Threading::GetCurrentProcess(), &mut c, &mut s, &mut n, &mut u);
        windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime(&mut a);
        let x = |f: FILETIME| (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64;
        (x(a) - x(c)) as f32 / 1e4
    }
}

fn resumen(v: &[f32]) -> String {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    if v.is_empty() { "—".into() } else { format!("mediana {:.1} · peor {:.1}", v[v.len() / 2], v[v.len() - 1]) }
}

impl Medida {
    pub fn nueva(archivo: String) -> Medida {
        Medida { archivo, paso: 0, desde: None, descanso: Instant::now(), paginas: vec![], ordenes: vec![], trabajo: vec![], primera: None }
    }
}

impl App {
    /// Va una vez por fotograma, antes de dibujar. Cada medida es de un fotograma al siguiente: incluye esperar a la pantalla.
    pub fn medir(&mut self, ctx: &Context, marco: &eframe::Frame) {
        const VUELTAS: usize = 5;
        let paginas: Vec<_> = paginas().collect();
        let Some(mut m) = self.medida.take() else { return };
        ctx.request_repaint();
        let n = paginas.len() * VUELTAS;
        if self.foto.numero < 4 {
            if self.foto.numero > 0 && m.primera.is_none() {
                m.primera = Some(desde_que_nacio());
            }
            m.descanso = Instant::now();
        } else if let Some(t) = m.desde.take() {
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            m.trabajo.extend(marco.info().cpu_usage.map(|x| x * 1000.0));
            if m.paso <= n { m.paginas.push((format!("{:?}", self.pagina), ms)) } else { m.ordenes.push(ms) }
            m.descanso = Instant::now();
        } else if m.descanso.elapsed() > Duration::from_millis(120) {
            if m.paso < n {
                self.pagina = paginas[m.paso % paginas.len()].0;
            } else if m.paso < n + 30 {
                self.pagina = super::Pagina::Programas;
                self.aj.orden = m.paso % 6;
                self.p.rehacer();
            } else {
                let mut t = format!("Primeros datos a la vista: {:.0} ms\nCambiar de página: {}\n", m.primera.unwrap_or(0.0), resumen(&m.paginas.iter().map(|x| x.1).collect::<Vec<_>>()));
                for p in &paginas {
                    let p = format!("{:?}", p.0);
                    t += &format!("  {p}: {}\n", resumen(&m.paginas.iter().filter(|x| x.0 == p).map(|x| x.1).collect::<Vec<_>>()));
                }
                t += &format!("Ordenar: {}\nTrabajo por fotograma: {}\nLeer el equipo: {:.0} ms, {} procesos\n", resumen(&m.ordenes), resumen(&m.trabajo), self.foto.coste.as_secs_f32() * 1000.0, self.foto.procesos.len());
                let _ = std::fs::write(&m.archivo, t);
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            m.paso += 1;
            m.desde = Some(Instant::now());
        }
        self.medida = Some(m);
    }
}
