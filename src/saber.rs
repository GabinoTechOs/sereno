//! Qué es cada programa, dicho para cualquiera.

use crate::idiomas::{tr, trf};
/// (archivo, qué es, qué pasa si se cierra)
const FICHAS: &[(&str, &str, &str)] = &[
    ("system", "El núcleo de Windows: controla el disco, la memoria y los aparatos conectados.", ""),
    ("registry", "La memoria donde Windows guarda su configuración mientras está encendido.", ""),
    ("memory compression", "Memoria apretada para que quepa más. Que ocupe bastante es bueno: evita usar el disco.", ""),
    ("csrss.exe", "Una pieza básica de Windows que mantiene viva tu sesión.", ""),
    ("wininit.exe", "Pone en marcha los servicios de Windows al encender.", ""),
    ("winlogon.exe", "Se ocupa de entrar y salir de tu sesión, y de Ctrl + Alt + Supr.", ""),
    ("services.exe", "Arranca y vigila los servicios de Windows.", ""),
    ("lsass.exe", "Comprueba las contraseñas y los permisos.", ""),
    ("smss.exe", "Lo primero que arranca de Windows: prepara las sesiones.", ""),
    ("lsaiso.exe", "Guarda tus contraseñas en una zona aislada.", ""),
    ("svchost.exe", "Un contenedor donde Windows ejecuta sus servicios. Que haya muchos es normal.", "Se paran los servicios que lleva dentro."),
    ("dwm.exe", "Dibuja las ventanas, las transparencias y las animaciones. Usa la gráfica.", "La pantalla parpadea y Windows lo abre otra vez."),
    ("explorer.exe", "El escritorio, la barra de tareas y el Explorador de archivos.", "Desaparece la barra de tareas hasta que se abra otra vez."),
    ("sihost.exe", "Ayuda a mostrar el menú Inicio y las notificaciones.", ""),
    ("ctfmon.exe", "Se ocupa del teclado, los idiomas y el panel de emojis.", "Puede que no puedas escribir en algunos sitios."),
    ("taskhostw.exe", "Ejecuta tareas pequeñas de Windows.", ""),
    ("runtimebroker.exe", "Vigila los permisos de las aplicaciones de la Tienda, como la cámara o el micro.", ""),
    ("audiodg.exe", "Mezcla el sonido de todos los programas y le pone efectos.", "Se corta el sonido un momento."),
    ("fontdrvhost.exe", "Dibuja las letras de forma segura.", ""),
    ("conhost.exe", "La ventana negra donde se ejecutan los programas de texto.", ""),
    ("dllhost.exe", "Ejecuta piezas sueltas de Windows y de otros programas, como las miniaturas de las fotos.", ""),
    ("searchhost.exe", "La búsqueda del menú Inicio.", "Se abre sola cuando busques algo."),
    ("searchindexer.exe", "Lee tus archivos para que la búsqueda sea rápida. Trabaja más después de copiar muchos.", "La búsqueda irá más lenta."),
    ("startmenuexperiencehost.exe", "El menú Inicio.", "Se vuelve a abrir solo."),
    ("shellexperiencehost.exe", "El reloj, el calendario y otros paneles de la barra de tareas.", "Se vuelve a abrir solo."),
    ("textinputhost.exe", "El teclado en pantalla y el panel de emojis.", "Se vuelve a abrir solo."),
    ("applicationframehost.exe", "Pone el marco a las ventanas de las aplicaciones de la Tienda.", "Se cierran esas ventanas."),
    ("widgets.exe", "El panel de widgets: el tiempo y las noticias.", "Se vuelve a abrir solo."),
    ("lockapp.exe", "La pantalla de bloqueo.", ""),
    ("securityhealthservice.exe", "Avisa del estado de la seguridad de Windows.", ""),
    ("securityhealthsystray.exe", "El icono de Seguridad de Windows junto al reloj.", "Desaparece el icono; la protección sigue."),
    ("msmpeng.exe", "Microsoft Defender, el antivirus de Windows. Trabaja más cuando analiza archivos nuevos.", ""),
    ("nissrv.exe", "La parte de Defender que vigila la red.", ""),
    ("smartscreen.exe", "Comprueba si lo que abres o descargas es de fiar.", ""),
    ("spoolsv.exe", "La cola de la impresora.", "No podrás imprimir hasta que arranque otra vez."),
    ("wmiprvse.exe", "Responde a los programas que preguntan por el estado del equipo.", ""),
    ("tiworker.exe", "Está instalando actualizaciones de Windows. Gasta bastante y termina solo.", "Es mejor dejarlo acabar."),
    ("trustedinstaller.exe", "Instala actualizaciones de Windows.", "Es mejor dejarlo acabar."),
    ("mousocoreworker.exe", "Busca y descarga actualizaciones de Windows.", ""),
    ("compattelrunner.exe", "Manda a Microsoft datos sobre el uso y la compatibilidad del equipo.", "No pasa nada."),
    ("taskmgr.exe", "El Administrador de tareas de Windows.", "No pasa nada."),
    ("werfault.exe", "Recoge información de un programa que acaba de fallar.", "No pasa nada."),
    ("vmmem", "La memoria de Linux (WSL) o de una máquina virtual.", "Se apaga con «wsl --shutdown»."),
    ("vmmemwsl", "La memoria que está usando Linux dentro de Windows (WSL).", "Se apaga con «wsl --shutdown»."),
    ("msedgewebview2.exe", "Páginas web metidas dentro de otro programa. Es de quien lo abrió.", "Ese programa puede quedarse en blanco."),
    ("chrome.exe", "El navegador de Google. Abre un proceso por pestaña y extensión: por eso son tantos.", "Se cierran las pestañas; podrás recuperarlas al abrirlo."),
    ("msedge.exe", "El navegador de Microsoft. Puede quedarse en segundo plano aunque lo cierres.", "Se cierran las pestañas; podrás recuperarlas al abrirlo."),
    ("firefox.exe", "El navegador de Mozilla.", "Se cierran las pestañas; podrás recuperarlas al abrirlo."),
    ("brave.exe", "El navegador Brave.", "Se cierran las pestañas; podrás recuperarlas al abrirlo."),
    ("onedrive.exe", "Copia tus archivos a la nube de Microsoft.", "Deja de sincronizar hasta que lo abras."),
    ("discord.exe", "Discord, para hablar por voz y chat.", "Se corta la llamada si estás en una."),
    ("steam.exe", "La tienda y biblioteca de juegos de Valve.", "Puede cerrar el juego que tengas abierto."),
    ("steamwebhelper.exe", "Las páginas que se ven dentro de Steam.", ""),
    ("epicgameslauncher.exe", "La tienda y biblioteca de juegos de Epic.", "Se paran las descargas."),
    ("spotify.exe", "Spotify, música.", "Se para la música."),
    ("whatsapp.exe", "WhatsApp para el PC.", "No verás los avisos de mensajes."),
    ("telegram.exe", "Telegram para el PC.", "No verás los avisos de mensajes."),
    ("code.exe", "Visual Studio Code, para programar.", "Suele recordar lo que no has guardado."),
    ("obs64.exe", "OBS, para grabar la pantalla o emitir en directo.", "Se pierde la grabación en curso."),
    ("nvcontainer.exe", "Ayudante del controlador de tu gráfica NVIDIA.", "Se pierden extras como la grabación rápida."),
    ("nvdisplay.container.exe", "Parte del controlador de tu gráfica NVIDIA.", "Se pierde el panel de NVIDIA."),
    ("nvidia overlay.exe", "El panel de NVIDIA que sale encima de los juegos.", "No pasa nada."),
    ("rustyfiles.exe", "Veloz, un explorador de archivos con su propio Dock.", "Desaparece el Dock hasta que lo abras."),
    ("tintavoz.exe", "TintaVoz, dictado por voz.", "Deja de escribir lo que dictas."),
    ("parcela.exe", "Parcela, escritorios independientes en cada pantalla.", "Se paran los atajos de escritorio."),
];

#[cfg(test)]
pub fn textos() -> impl Iterator<Item = &'static str> {
    FICHAS.iter().flat_map(|f| [f.1, f.2]).filter(|x| !x.is_empty())
}

pub struct Saber {
    pub que: String,
    pub si_se_cierra: &'static str,
}

/// `empresa` y `descripcion` son las que lleva escritas el propio archivo.
pub fn de(archivo: &str, ruta: &str, descripcion: &str, empresa: &str) -> Saber {
    let a = archivo.to_lowercase();
    let falso = !ruta.is_empty() && crate::sistema::grupos::es_de_windows(ruta);
    if let Some(f) = FICHAS.iter().find(|f| f.0 == a) {
        // Con nombre de pieza de Windows pero en otra carpeta: no se cuenta como si lo fuera.
        if SOLO_WINDOWS.contains(&f.0) && !ruta.is_empty() && !falso {
            return Saber { que: trf("Ojo: se llama como una pieza de Windows, pero está en {}. Comprueba de dónde ha salido.", &[&carpeta(ruta)]), si_se_cierra: "" };
        }
        return Saber { que: tr(f.1).into(), si_se_cierra: if f.2.is_empty() { "" } else { tr(f.2) } };
    }
    let que = match (descripcion.is_empty(), empresa.is_empty()) {
        (false, false) => trf("«{}», de {}.", &[&descripcion, &empresa]),
        (false, true) => trf("«{}». No dice quién lo hizo.", &[&descripcion]),
        (true, false) => trf("Un programa de {}.", &[&empresa]),
        _ if ruta.is_empty() => tr("Una pieza protegida de Windows: no deja ver más datos.").into(),
        _ => trf("No dice qué es ni quién lo hizo. Está en {}.", &[&carpeta(ruta)]),
    };
    Saber { que, si_se_cierra: "" }
}

const SOLO_WINDOWS: [&str; 12] = ["csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "smss.exe", "svchost.exe", "dwm.exe", "explorer.exe", "taskhostw.exe", "conhost.exe", "sihost.exe"];

fn carpeta(ruta: &str) -> &str {
    ruta.rfind('\\').map_or(ruta, |i| &ruta[..i])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn explica() {
        assert!(de("DWM.exe", "C:\\Windows\\System32\\dwm.exe", "", "").que.starts_with("Dibuja"));
        assert!(de("svchost.exe", "C:\\Users\\a\\svchost.exe", "", "").que.starts_with("Ojo"));
        assert!(!de("svchost.exe", "", "", "").que.starts_with("Ojo"));
        assert_eq!(de("x.exe", "D:\\x\\x.exe", "Equis", "ACME").que, "«Equis», de ACME.");
        for (i, f) in FICHAS.iter().enumerate() {
            assert!(f.0 == f.0.to_lowercase() && FICHAS[..i].iter().all(|g| g.0 != f.0), "{}", f.0);
        }
    }
}
