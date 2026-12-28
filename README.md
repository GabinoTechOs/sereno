# Sereno

Un administrador de tareas para Windows 11 que se entiende. Te dice qué frena el PC, qué es cada cosa y si puedes cerrarla.

Gratis, en diez idiomas, sin cuenta, sin permisos de administrador y sin conectarse a internet.

*[English below](#english)*

![Resumen: el farol dice que todo va bien, y debajo quién usa el PC](docs/resumen.png)

> **Versión de prueba.** Funciona en el PC donde se ha hecho (Windows 11, Ryzen 7 5800X, gráfica NVIDIA). Falta probar a fondo lo que pide administrador y quitar programas. Si algo falla en el tuyo, [cuéntalo](https://github.com/GabinoTechOs/sereno/issues).

## Descargar

**[Descargar Sereno para Windows 11 (x64)](https://github.com/GabinoTechOs/sereno/releases)**

- **Con instalador:** abre `Sereno-…-instalador.exe`. Se instala solo para ti y aparece en Inicio.
- **Sin instalar nada:** descomprime el ZIP en una carpeta fija, por ejemplo `C:\Sereno`, y abre `Sereno.exe`.

No está firmado, así que Windows puede avisar de que el editor es desconocido. En la página de descarga está el SHA-256 para comprobar el archivo.

## Qué hace

- **Resumen.** Un farol te dice si todo va bien. Si algo va mal, dice qué es y qué hacer.
- **Programas.** Agrupados por aplicación o en árbol, con procesador, memoria, disco, red y gráfica. La lista no salta mientras mueves el ratón. Cada proceso conocido trae su explicación.
- **Cerrar con cuidado.** Primero pide cerrar, y el programa puede preguntarte si guardas. Forzar va aparte y avisa. Lo que apagaría Windows no se puede cerrar. También reinicia, pausa y pone en modo tranquilo, a uno o a varios a la vez.
- **Qué ha pasado.** Hasta 30 días atrás: si el PC se atascó, ves quién era. Se guarda solo en tu PC, y se puede apagar y borrar.
- **Más detalles.** Prioridad, núcleos, archivos abiertos, piezas, hilos y quién firma cada programa.
- **Icono junto al reloj.** Con la cifra que elijas. Viene apagado.
- **Quién usa…** Qué programa tiene abierto un archivo o un puerto de red.
- **Al encender** y **Servicios.** Se apagan y se vuelven a encender; no se borra nada.
- **Mejoras.** 28 cambios de Windows que se notan, apagados hasta que los enciendas. Apunta cómo lo tenías y lo devuelve igual. También apaga diez servicios que casi nadie usa y quita programas que trae Windows; esos se recuperan instalándolos otra vez desde la Tienda, sin lo que tuvieran guardado.

| Rendimiento | Mejoras | Servicios que casi nadie usa |
|---|---|---|
| ![Gráfica del procesador](docs/rendimiento.png) | ![Cambios de Windows con su interruptor](docs/mejoras.png) | ![Servicios que se pueden apagar, cada uno con su explicación](docs/servicios.png) |

## Usar

Abre `Sereno.exe`. Sale en el idioma de Windows; se cambia en **Ajustes**: español, inglés, chino, hindi, francés, bengalí, portugués, ruso, indonesio y alemán. Los nombres de los programas y servicios los pone Windows, en su idioma.

| Teclas | Qué hacen |
|---|---|
| Ctrl + F | Buscar |
| F5 | Mirar ahora |
| Supr | Cerrar los elegidos |
| Intro | Más detalles |
| Ctrl + clic, Mayús + clic | Elegir varios |
| Ctrl (pulsado) | Que las filas no cambien de sitio |
| Ctrl + 1 a 9, Ctrl + Tab | Cambiar de página |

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

No se conecta a internet. El historial se queda en tu PC. Más en [PRIVACIDAD.md](PRIVACIDAD.md).

## Quitarlo

Con instalador: desinstálalo desde la Configuración de Windows. Quita lo de Ctrl + Mayús + Esc y, si encendiste mejoras, te pregunta si deja Windows como estaba.

Con el ZIP: en **Ajustes**, pulsa **Dejarlo todo como estaba**; en **Mejoras**, lo mismo si encendiste alguna. Después borra la carpeta.

## Compilar

Con Rust 1.100.1: `cargo test` y `cargo build --release`. Para añadir un idioma, mira `src/idiomas/mod.rs`.

Licencia [MIT](LICENSE).

## English

A task manager for Windows 11 that explains itself: what is slowing your PC down, what each process is and whether it is safe to close. Ten languages, following Windows. No admin rights, drivers, services or internet connection. Tweaks and the Ctrl + Shift + Esc option are off by default and fully reversible. CPU temperature is not shown because Windows does not provide it without a driver. You can also turn off rarely used services and remove apps that come with Windows (those have to be reinstalled from the Store). Unsigned test release: [download](https://github.com/GabinoTechOs/sereno/releases).
