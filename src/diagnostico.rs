//! Qué está frenando el PC, en palabras normales. Son reglas fijas sobre los últimos segundos: no adivina nada.

use crate::idiomas::{tr, trf};
use std::sync::Arc;

use crate::formato::{gigas, tanto};
use crate::muestreo::{Foto, Punto};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nivel {
    Grave,
    Atento,
    Consejo,
}

/// Adónde lleva el botón de cada aviso.
#[derive(Clone, Debug, PartialEq)]
pub enum Ir {
    Programa(String),
    Ordenar(usize),
    Inicio,
    Limpieza,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hallazgo {
    pub nivel: Nivel,
    pub titulo: String,
    pub detalle: String,
    pub boton: Option<(&'static str, Ir)>,
}

/// Lo que no sale en la foto.
#[derive(Default, Clone)]
pub struct Contexto {
    /// Libre y total del disco de Windows.
    pub espacio: (u64, u64),
    pub encendido_horas: u64,
    pub al_inicio: usize,
}

/// Cuántos segundos se miran: un pico suelto no es un problema.
pub const VENTANA: u64 = 12;

pub fn diagnosticar(f: &Foto, ultimos: &[Arc<Punto>], c: &Contexto) -> Vec<Hallazgo> {
    let mut v = vec![];
    if ultimos.is_empty() {
        return v;
    }
    let n = ultimos.len() as f32;
    let media = |i: usize| ultimos.iter().map(|p| p.v[i]).sum::<f32>() / n;
    // El que más gasta de media, no el del último segundo.
    let peor = |i: usize| {
        let mut m: Vec<(&str, f32)> = vec![];
        for (nombre, _, u) in ultimos.iter().flat_map(|p| &p.destacan) {
            match m.iter_mut().find(|x| x.0 == &**nombre) {
                Some(x) => x.1 += u[i] / n,
                None => m.push((nombre, u[i] / n)),
            }
        }
        m.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))
    };
    let clave = |nombre: &str| f.grupos.iter().find(|g| g.nombre == nombre).map(|g| g.clave.clone());
    let ver = |nombre: &str, i: usize| Some((tr("Ver"), clave(nombre).map_or(Ir::Ordenar(i), Ir::Programa)));

    for g in f.grupos.iter().filter(|g| g.ventanas.iter().any(|v| v.colgada)) {
        v.push(Hallazgo { nivel: Nivel::Grave, titulo: trf("{} no responde", &[&g.nombre]), detalle: tr("Dale unos segundos: a veces vuelve. Si no, ciérralo desde aquí.").into(), boton: Some((tr("Ver"), Ir::Programa(g.clave.clone()))) });
    }
    let cpu = media(0);
    if let Some((nombre, x)) = peor(0) {
        if cpu > 85.0 {
            v.push(Hallazgo { nivel: Nivel::Grave, titulo: tr("El procesador va a tope").into(), detalle: trf("Está al {}. Lo que más usa: {}, con el {}.", &[&tanto(cpu), &nombre, &tanto(x)]), boton: ver(nombre, 0) });
        } else if x > 25.0 && peor(4).is_some_and(|g| g.0 == nombre && g.1 > 30.0) {
            // Mucho procesador y mucha gráfica a la vez: un juego o un programa de vídeo o 3D.
            v.push(Hallazgo { nivel: Nivel::Consejo, titulo: trf("{} es lo que más trabaja", &[&nombre]), detalle: trf("Usa el {} del procesador y el {} de la gráfica. En un juego o al crear vídeo es lo normal.", &[&tanto(x), &tanto(peor(4).unwrap().1)]), boton: ver(nombre, 0) });
        } else if x > 25.0 {
            v.push(Hallazgo { nivel: Nivel::Atento, titulo: trf("{} usa mucho procesador", &[&nombre]), detalle: trf("El {} de media en los últimos segundos. Si no le has pedido nada pesado, reiniciarlo suele arreglarlo.", &[&tanto(x)]), boton: ver(nombre, 0) });
        }
    }
    let m = &f.memoria;
    let lleno = media(1);
    if lleno > 88.0 || m.limite > 0 && m.comprometida as f32 / m.limite as f32 > 0.93 {
        let mut g: Vec<_> = f.grupos.iter().collect();
        g.sort_by_key(|g| std::cmp::Reverse(g.uso.memoria));
        let lista = g.iter().take(3).map(|g| format!("{} ({})", g.nombre, gigas(g.uso.memoria as f64))).collect::<Vec<_>>().join(", ");
        v.push(Hallazgo { nivel: if lleno > 93.0 { Nivel::Grave } else { Nivel::Atento }, titulo: tr("Queda poca memoria").into(), detalle: trf("Libre: {} de {}. Lo que más ocupa: {}.", &[&gigas(m.libre as f64), &gigas(m.total as f64), &lista]), boton: Some((tr("Ver"), Ir::Ordenar(1))) });
    }
    if media(2) > 85.0 {
        let quien = peor(2).filter(|x| x.1 > 1e6);
        let d = f.discos.iter().max_by(|a, b| a.activo.total_cmp(&b.activo));
        let cual = d.map(|d| if d.letras.is_empty() { d.nombre.clone() } else { d.letras.clone() }).unwrap_or_default();
        v.push(Hallazgo { nivel: Nivel::Atento, titulo: trf("El disco {} no da abasto", &[&cual]), detalle: quien.map_or(tr("Abrir programas y archivos irá más lento hasta que acabe.").into(), |q| trf("Lo que más lee y escribe: {}. Abrir programas irá más lento hasta que acabe.", &[&q.0])), boton: Some((tr("Ver"), Ir::Ordenar(2))) });
    }
    if media(4) > 90.0
        && let Some((nombre, _)) = peor(4)
    {
        v.push(Hallazgo { nivel: Nivel::Consejo, titulo: tr("La gráfica trabaja al máximo").into(), detalle: trf("La usa {}. En un juego o al crear vídeo es lo normal.", &[&nombre]), boton: ver(nombre, 4) });
    }
    for g in f.graficas.iter().filter(|g| g.grados.is_some_and(|x| x >= 85.0)) {
        v.push(Hallazgo { nivel: Nivel::Atento, titulo: tr("La gráfica está muy caliente").into(), detalle: trf("{} °C. Mira que los ventiladores giren y no haya polvo.", &[&format_args!("{:.0}", g.grados.unwrap())]), boton: None });
    }
    for d in f.discos.iter().filter(|d| d.grados.is_some_and(|x| x >= 72.0)) {
        v.push(Hallazgo { nivel: Nivel::Atento, titulo: trf("El disco {} está muy caliente", &[&d.letras]), detalle: trf("{} °C. Con calor va más lento para protegerse.", &[&format_args!("{:.0}", d.grados.unwrap())]), boton: None });
    }
    for d in &f.discos {
        let Some(s) = &d.salud else { continue };
        let cual = if d.letras.is_empty() { &d.nombre } else { &d.letras };
        if s.avisa {
            v.push(Hallazgo { nivel: Nivel::Grave, titulo: trf("El disco {} avisa de que puede fallar", &[cual]), detalle: tr("Copia ya lo importante a otro sitio, y cámbialo cuando puedas.").into(), boton: None });
        } else if s.gastado.is_some_and(|x| x >= 90) {
            v.push(Hallazgo { nivel: Nivel::Atento, titulo: trf("Al disco {} le queda poca vida", &[cual]), detalle: trf("Ha gastado el {} de lo que le calcula el fabricante. Puede durar más, pero ten copia de lo importante.", &[&tanto(s.gastado.unwrap() as f32)]), boton: None });
        }
    }
    let (libre, total) = c.espacio;
    if total > 0 && (libre as f64) < (total as f64 * 0.1).min(20e9) {
        v.push(Hallazgo { nivel: Nivel::Atento, titulo: tr("El disco de Windows está casi lleno").into(), detalle: trf("Quedan {}. Windows necesita sitio libre para actualizarse e ir rápido.", &[&gigas(libre as f64)]), boton: Some((tr("Liberar espacio"), Ir::Limpieza)) });
    }
    if c.encendido_horas >= 24 * 10 {
        v.push(Hallazgo { nivel: Nivel::Consejo, titulo: trf("Lleva {} días sin reiniciarse", &[&(c.encendido_horas / 24)]), detalle: tr("Usa «Reiniciar» y no «Apagar»: al apagar, Windows guarda parte de su estado y no empieza de cero.").into(), boton: None });
    }
    if c.al_inicio > 12 {
        v.push(Hallazgo { nivel: Nivel::Consejo, titulo: trf("{} programas se abren al encender", &[&c.al_inicio]), detalle: tr("Si el PC tarda en estar listo, quita los que no uses. Se puede volver atrás.").into(), boton: Some((tr("Elegir"), Ir::Inicio)) });
    }
    v.sort_by_key(|h| h.nivel);
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::muestreo::{Grupo, Tipo, Uso, Ventana};
    use crate::sistema::equipo::Memoria;

    fn foto() -> Foto {
        let g = |n: &str| Grupo { clave: n.to_lowercase(), nombre: n.into(), ficha: String::new(), tipo: Tipo::Fondo, procesos: vec![], ventanas: vec![], uso: Uso { memoria: 1 << 30, ..Default::default() } };
        Foto { memoria: Memoria { total: 32 << 30, libre: 16 << 30, comprometida: 10, limite: 100, ..Default::default() }, grupos: vec![g("Uno"), g("Dos")], ..Default::default() }
    }

    fn puntos(v: [f32; 5], quien: [f32; 5]) -> Vec<Arc<Punto>> {
        let p = Punto { hora: std::time::SystemTime::now(), v, nucleos: [].into(), discos: [].into(), tarjetas: [].into(), graficas: [].into(), destacan: vec![("Uno".into(), "".into(), quien)] };
        vec![Arc::new(p); 5]
    }

    #[test]
    fn tranquilo() {
        assert!(diagnosticar(&foto(), &puntos([10.0, 50.0, 1.0, 0.0, 5.0], [5.0; 5]), &Contexto::default()).is_empty());
        assert!(diagnosticar(&foto(), &[], &Contexto::default()).is_empty());
    }

    #[test]
    fn avisa() {
        let c = Contexto { espacio: (1 << 30, 500 << 30), encendido_horas: 300, al_inicio: 20 };
        let mut f = foto();
        f.grupos[1].ventanas.push(Ventana { v: 0, titulo: "x".into(), colgada: true });
        f.memoria.libre = 1 << 30;
        let v = diagnosticar(&f, &puntos([95.0, 96.0, 90.0, 0.0, 99.0], [60.0, 0.0, 5e6, 0.0, 90.0]), &c);
        assert_eq!(v.len(), 8, "{v:#?}");
        assert!(v[0].titulo == "Dos no responde" && v.is_sorted_by_key(|h| h.nivel));
        assert_eq!(v[1].boton, Some(("Ver", Ir::Programa("uno".into()))));
    }

    #[test]
    fn un_disco_que_falla() {
        use crate::sistema::equipo::{Disco, Salud};
        let mut f = foto();
        f.discos = [(true, 3), (false, 95), (false, 20)].map(|(avisa, g)| Disco { letras: "D:".into(), salud: Some(Salud { avisa, gastado: Some(g), ..Default::default() }), ..Default::default() }).into();
        let v = diagnosticar(&f, &puntos([5.0; 5], [1.0; 5]), &Contexto::default());
        assert_eq!(v.iter().map(|h| h.nivel).collect::<Vec<_>>(), [Nivel::Grave, Nivel::Atento]);
    }

    #[test]
    fn un_juego_no_es_una_averia() {
        let v = diagnosticar(&foto(), &puntos([60.0, 50.0, 0.0, 0.0, 70.0], [45.0, 0.0, 0.0, 0.0, 70.0]), &Contexto::default());
        assert!(v.len() == 1 && v[0].nivel == Nivel::Consejo, "{v:?}");
    }

    #[test]
    fn un_pico_no_es_un_problema() {
        let mut p = puntos([5.0, 50.0, 0.0, 0.0, 0.0], [1.0; 5]);
        p.extend(puntos([100.0, 50.0, 0.0, 0.0, 0.0], [90.0, 0.0, 0.0, 0.0, 0.0]).into_iter().take(1));
        assert!(diagnosticar(&foto(), &p, &Contexto::default()).is_empty());
    }
}
