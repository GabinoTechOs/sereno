# Publicar en Microsoft Store

La Store firma gratis el paquete MSIX al publicarlo. Esa firma no vale para el instalador ni para el ZIP de GitHub.

## Qué cambia en esta edición

Lo decide `src/tienda.rs` al ver que el programa está dentro de un paquete.

- **Sin Mejoras.** Dentro de un MSIX, lo que se escribe en el registro del usuario queda en una copia privada y Windows no lo ve. Evitarlo pide `unvirtualizedResources`, pensado sobre todo para juegos.
- **Sin administrador.** Los servicios se ven, pero no se paran. Un programa abierto como administrador no se puede cerrar desde aquí.
- **Al encender:** se ve la lista; los cambios se hacen en la Configuración de Windows.
- **Ctrl + Mayús + Esc:** usa el arranque de la Store en vez del registro. Viene apagado.

## Pasos

1. En [Partner Center](https://partner.microsoft.com/dashboard), **Aplicaciones y juegos > Nuevo producto > MSIX o PWA**, y reserva el nombre. Si **Sereno** está cogido, prueba **Sereno, administrador de tareas**: `tienda.ps1` lo pone en el paquete con el dato `titulo`.
2. En **Identidad del producto**, copia los tres datos en `identidad.local.json`, con la forma de `identidad.json`. Ese archivo no se sube a GitHub:
   - `nombre`: Package/Identity/Name
   - `editor`: Package/Identity/Publisher (empieza por `CN=`)
   - `editorVisible`: Package/Properties/PublisherDisplayName
   - `titulo`: el nombre reservado, si no es «Sereno»
3. Ejecuta `cargo build --release` y `paquete\tienda.ps1`. Deja el `.msix` en `target\tienda`. El que crea GitHub, **Sereno-Store**, lleva una identidad de prueba y no se puede subir.
4. Sube el `.msix`, pega los textos de abajo, contesta la clasificación por edades y envía.

La Store no admite versiones que empiecen por 0, así que el paquete suma 1 a la primera cifra: la 0.1.2 es la 1.1.2.0.

GitHub instala el paquete en un Windows de usar y tirar y lo prueba en cada cambio (`pruebas/tienda.ps1`). Lo que no puede probar es la ventana ni que se abra al encender.

## Ficha

- **Precio:** gratis. **Categoría:** Utilidades y herramientas. **Idiomas de la ficha:** español (España) e inglés (Estados Unidos).
- **Política de privacidad:** https://github.com/GabinoTechOs/sereno/blob/main/PRIVACIDAD.md
- **Sitio web:** https://github.com/GabinoTechOs/sereno
- **Soporte:** https://github.com/GabinoTechOs/sereno/issues
- **Imágenes:** en `imagenes`, las capturas `es-` y `en-`, e `icono-300.png` como icono 1:1.

### Español

**Términos de búsqueda:** administrador de tareas, procesos, rendimiento, procesador, memoria, PC lento, cerrar programa

**Descripción**

Sereno es un administrador de tareas que se entiende. Te dice qué está frenando el PC, qué programa lo causa y para qué sirve cada uno.

• Resumen: cómo va el equipo de un vistazo y, si algo va mal, qué es y qué hacer.
• Programas agrupados, con procesador, memoria, disco, red y gráfica, y una explicación de cada uno.
• Avisa antes de cerrar algo que Windows necesita o que puede tener trabajo sin guardar.
• Pausar un programa, o hacer que solo use lo que les sobre a los demás.
• Qué ha pasado en los últimos 30 días. Se guarda solo en tu PC y se puede apagar.
• Quién usa un archivo o un puerto.
• Qué programas se abren al encender y qué servicios hay en marcha.
• Si quieres, Ctrl + Mayús + Esc abre Sereno. Viene apagado.

Sin cuenta, sin anuncios y sin conectarse a internet. En diez idiomas. Código abierto (MIT).

No pide permiso de administrador: los programas abiertos como administrador no se pueden cerrar desde Sereno, y los servicios se ven pero no se cambian.

### English

**Search terms:** task manager, processes, performance, CPU, memory, slow PC, end task

**Description**

Sereno is a task manager you can understand. It tells you what is slowing your PC down, which program is causing it and what each one is for.

• Overview: how your PC is doing at a glance and, if something is wrong, what it is and what to do.
• Programs grouped together, with CPU, memory, disk, network and GPU use, and an explanation of each one.
• Warns you before closing something Windows needs or that may have unsaved work.
• Pause a program, or let it use only what the others leave free.
• What happened over the last 30 days. It is saved only on your PC and can be turned off.
• Which program is using a file or a port.
• Which programs open at startup and which services are running.
• If you want, Ctrl + Shift + Esc opens Sereno. It is off by default.

No account, no ads and no internet connection. In ten languages. Open source (MIT).

It never asks for administrator permission: programs running as administrator cannot be closed from Sereno, and services are shown but not changed.

### Por qué usa `runFullTrust`

Para el cuadro de opciones de envío:

> Sereno is a Win32 desktop task manager (Rust). It needs full trust to list processes, services and performance counters and to close, pause or lower the priority of programs when the user asks. It does not install drivers or services, never asks for elevation, does not change Windows settings and does not connect to the internet.

### Notas para la certificación

> No account or internet connection is needed. The interface follows the Windows display language (10 languages; it can be changed in the last page, Settings). To test closing a program: open Notepad, go to "Programs", select it and press "Close". Critical Windows processes cannot be closed from the app, and a warning is shown for sensitive ones. The Ctrl+Shift+Esc option in Settings is off by default. When the user turns it on, a startup task listens for that single combination with a low-level keyboard hook; no other key is examined further, stored or sent. The icon next to the clock, also off by default, uses a second startup task. Windows Task Manager is not modified and stays available from Settings, Start and Ctrl+Alt+Del. Turning the option off, or uninstalling, restores the default behavior.
