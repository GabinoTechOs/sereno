# Sereno

Un administrador de tareas para Windows 11 que se entiende. Te dice qué frena el PC, qué es cada cosa y si puedes cerrarla.

Gratis, en diez idiomas, sin cuenta, sin instalar nada y sin conectarse a internet.

*[English below](#english)*

> **Versión de prueba.** El nombre es provisional. Funciona en el PC donde se ha hecho (Windows 11, Ryzen 7 5800X, gráfica NVIDIA).

## Qué hace

- **Resumen.** Un farol te dice si todo va bien. Si algo va mal, dice qué es y qué hacer.
- **Programas.** Agrupados por aplicación, con procesador, memoria, disco, red y gráfica. La lista no salta mientras mueves el ratón. Cada proceso conocido trae su explicación.
- **Cerrar con cuidado.** Primero pide cerrar, y el programa puede preguntarte si guardas. Forzar va aparte y avisa. Lo que apagaría Windows no se puede cerrar. También reinicia, pausa y pone en modo tranquilo.
- **Qué ha pasado.** La última hora: si el PC se atascó, ves quién era.
- **Quién usa…** Qué programa tiene abierto un archivo o un puerto de red.
- **Al encender** y **Servicios.** Se apagan y se vuelven a encender; no se borra nada.
- **Mejoras.** 28 cambios de Windows que se notan, apagados hasta que los enciendas. Apunta cómo lo tenías y lo devuelve igual. También apaga diez servicios que casi nadie usa y quita programas que trae Windows.

## Usar

Abre `Sereno.exe`. Sale en el idioma de Windows; se cambia en **Ajustes**: español, inglés, chino, hindi, francés, bengalí, portugués, ruso, indonesio y alemán. Los nombres de los programas y servicios los pone Windows, en su idioma.

| Teclas | Qué hacen |
|---|---|
| Ctrl + F | Buscar |
| F5 | Mirar ahora |
| Supr | Cerrar el elegido |

En **Ajustes** puedes hacer que Ctrl + Mayús + Esc abra este programa. Viene apagado: [qué cambia y cómo se quita](docs/sustituir.md).

## Permisos

Funciona sin administrador. Si una acción lo necesita, Windows te lo pide solo para esa. Lo que Windows no deja ver sale como «—».

## Límites

- La temperatura del procesador no sale: Windows no la da sin instalar un controlador.
- Sin administrador, la cifra de disco de cada programa puede contar algo de más, porque Windows no separa los archivos de lo que los programas se pasan entre ellos.
- La red de cada programa sale de un dato que Windows no documenta. Comparado con una descarga de 20 MB, vio 19,3.
- El árabe falta: hay que girar toda la ventana de derecha a izquierda.
- Las traducciones no las ha revisado todavía nadie que hable esos idiomas.

Las cifras comparadas con las de Windows están en [docs/estudio.md](docs/estudio.md).

## Privacidad

No se conecta a internet ni guarda lo que haces. Más en [PRIVACIDAD.md](PRIVACIDAD.md).

## Quitarlo

En **Ajustes**, pulsa **Dejarlo todo como estaba**; en **Mejoras**, lo mismo si encendiste alguna. Después borra la carpeta.

## Compilar

Con Rust 1.100.1: `cargo test` y `cargo build --release`. Para añadir un idioma, mira `src/idiomas/mod.rs`.

Licencia [MIT](LICENSE).

## English

A task manager for Windows 11 that explains itself: what is slowing your PC down, what each process is and whether it is safe to close. Ten languages, following Windows. No admin rights, drivers, services or internet connection. Tweaks and the Ctrl + Shift + Esc option are off by default and fully reversible. CPU temperature is not shown because Windows does not provide it without a driver. Test release; the name is provisional.
