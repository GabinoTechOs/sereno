# Privacidad

Sereno no se conecta a internet, salvo que enciendas la búsqueda de versiones nuevas o la pidas. No tiene cuentas, estadísticas ni publicidad.

- **Versiones nuevas (apagado de fábrica):** si lo enciendes, una vez al día pregunta a GitHub cuál es la última versión. También cuando pulsas «Buscar ahora». GitHub ve tu dirección de internet, como cualquier página; Sereno no manda nada más. Solo descarga e instala si lo pulsas, desde las descargas oficiales del proyecto y comprobando su huella SHA-256. La edición de Microsoft Store no trae esta parte: la actualiza Windows.

- **En tu disco:** los ajustes, en `datos\ajustes.json`, y cómo tenías Windows antes de cada mejora, en `datos\mejoras.json`. Si quitas un programa de Windows, su nombre, en `datos\quitados.json`. La edición de Microsoft Store guarda los ajustes y el historial en su propia carpeta, y Windows los borra al desinstalarla.
- **Reglas, también en tu disco:** si pones alguna, la carpeta y el nombre de ese programa, en `datos\reglas.json`. La posición del monitor pequeño, en `datos\monitor.json`.
- **Conexiones abiertas:** se leen de Windows cuando abres esa lista. No se guardan ni se mandan.
- **Historial, también en tu disco:** qué programas gastaban más en cada minuto, con su nombre, su carpeta y cuánto usaban. No guarda títulos de ventanas, archivos ni páginas. Está en `datos\historial`, dura 30 días y nunca pasa de 64 MB. Solo apunta mientras Sereno está abierto o tiene su icono junto al reloj. En **Qué ha pasado** puedes apagarlo y borrarlo.
- **La Tienda:** «Volver a instalar» abre la Tienda de Microsoft en la página de ese programa. Lo demás lo hace ella.
- **Solo en memoria:** el detalle de la última hora, segundo a segundo. Se borra al cerrar.
- **Teclado:** nada, salvo que enciendas la opción de Ctrl + Mayús + Esc. Entonces una parte pequeña comprueba si cada tecla es esa combinación. No guarda ni manda ninguna.

## English

This program will not transfer any information to other networked systems unless specifically requested by the user. The only case is looking for new versions: it is off by default, asks GitHub once a day if you turn it on (GitHub sees your internet address, nothing else is sent), and downloads and installs only when you click, after checking the SHA-256. The Microsoft Store edition does not include it. The program has no accounts or telemetry. It stores its settings and the previous value of each tweak, plus the names of the Windows apps you removed and any rules you set for a program, on your PC. The Microsoft Store edition stores its settings and history, which Windows deletes when you uninstall it. The history records, per minute, which programs used the most resources: their name, folder and usage, never window titles, files or websites. It stays on your PC, lasts 30 days, never exceeds 64 MB, and can be turned off and deleted under “What happened”. “Install again” opens the Microsoft Store. Second-by-second detail for the last hour is kept in memory only. If you turn on the Ctrl + Shift + Esc option, a small listener checks for that combination and stores nothing.
