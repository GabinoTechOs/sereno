#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod acciones;
mod ajustes;
mod atajo;
mod bandeja;
mod diagnostico;
mod ficha;
mod formato;
mod herramientas;
mod historial;
mod icono;
mod idiomas;
mod inicio;
mod mejoras;
mod monitor;
mod muestreo;
mod reglas;
mod saber;
mod servicios;
mod sistema;
mod tareas;
mod temperatura;
#[allow(dead_code)]
mod termico;
mod tienda;
mod traidos;
mod ui;
mod version;
mod volcar;

/// Provisional: lo elige el usuario. Cambiarlo aquí, en `build.rs` y en `Cargo.toml`.
pub const NOMBRE: &str = "Sereno";
pub const TITULO: &str = "Sereno";

fn main() {
    idiomas::poner(&ajustes::Ajustes::leer().idioma);
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        // La copia que se abre con permiso para hacer una sola cosa y cerrarse.
        ["--permiso", ..] if !tienda::es() => std::process::exit(acciones::atender(&args[1..]) as i32),
        ["--atajo"] => atajo::escuchar(None),
        ["--bandeja"] => bandeja::correr(),
        [] if let Some(t) = tienda::al_encender() => if t == tienda::RELOJ { bandeja::correr() } else { atajo::escuchar(None) },
        // Estas las usa el instalador.
        ["--cerrar", ruta] => atajo::cerrar(ruta),
        ["--quitar-atajo"] => _ = (atajo::quitar_el_mio(), bandeja::quitar_el_mio()),
        ["--quitar-termometro"] => _ = temperatura::puesta() && temperatura::apagar(temperatura::pawnio_es_nuestro()).is_err(),
        ["--deshacer"] => std::process::exit(mejoras::deshacer().or_else(|e| if e == acciones::Fallo::SinPermiso { mejoras::deshacer_con_permiso() } else { Err(e) }).is_err() as i32),
        // Para probar el atajo con otra tecla, sin tocar la de verdad.
        ["--atajo", "--tecla", t] => atajo::escuchar(t.parse().ok()),
        // Cifras en un archivo, para compararlas con las de Windows.
        ["--volcar", archivo, segundos] => volcar::volcar(archivo, segundos.parse().unwrap_or(10)),
        ref x => {
            let delante = x.contains(&"--delante");
            let pagina = x.iter().position(|a| *a == "--pagina").and_then(|i| x.get(i + 1)).and_then(|p| {
                use ui::Pagina::*;
                [Resumen, Programas, Rendimiento, Historial, Herramientas, Inicio, Servicios, Mejoras, Ajustes].into_iter().find(|q| format!("{q:?}").eq_ignore_ascii_case(p))
            });
            let medir = x.iter().position(|a| *a == "--medir").and_then(|i| x.get(i + 1)).map(|a| a.to_string());
            // Con una ventana basta.
            if medir.is_none() && pagina.is_none() && atajo::traer() {
                return;
            }
            ui::abrir(delante, x.contains(&"--sin-foco"), pagina, medir);
        }
    }
}
