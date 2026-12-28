# Sereno y Argus

Diciembre de 2026. [Argus](https://github.com/Ray-lea/Argus) 0.10.0 es un administrador de tareas en Rust, con licencia AGPL-3.0. Aquí solo sirve de referencia: no hay código, textos, iconos ni diseño suyos en Sereno, que es MIT.

Las funciones de Argus salen de su página. Las cifras, de abrirlo en este PC con permiso del dueño, sin instalarlo ni darle permisos (al final). Lo de Sereno está comprobado en su código.

## Función por función

«Fase» es cuándo se hace en Sereno. Están hechas todas, salvo lo que se explica en la 4.

| | Argus | Sereno al empezar | Fase |
|---|---|---|---|
| Historial | 30 días en disco | La última hora, en memoria | 2 |
| Lista de programas | Árbol, lista y reparto | Agrupada por programa | 2: árbol. 3: lista y mapa |
| Elegir varios a la vez | Sí | No | 2 |
| Prioridad y núcleos | Sí | Solo «Modo tranquilo» | 2 |
| Módulos, hilos y archivos abiertos de un programa | Sí | No | 2 |
| Marcas: 32 bits, sin firmar, no responde, memoria que no para de crecer | Sí | Solo «No responde» y «En pausa» | 2 |
| Buscar por varios campos | Sí | Nombre, ventana, número y servicio | 2: también ruta y fabricante |
| Icono junto al reloj, con cifras | Sí | No | 2 |
| Atajos de teclado | Muchos | Ctrl+F, F5, Supr y flechas | 2 |
| Parar la lista con Ctrl | Sí | Se para sola al mover el ratón por ella | 2 |
| Reglas al abrirse un programa | Sí | No | 3 |
| Conexiones abiertas, y cortar una | Sí | Solo quién espera conexiones | 3 |
| Quién usa un archivo, arrastrándolo | Sí | **Sí** | Hecho |
| Salud de los discos | Sí | Solo la temperatura | 3 |
| Tareas programadas en el arranque | Sí | No | 3 |
| Monitor pequeño en el escritorio | Sí, y en la barra de tareas | No | 3 |
| Abrir una tarea nueva | Sí | No | 4: Ctrl+N |
| NPU, vatios y más datos de la gráfica | Sí | Uso, memoria, motores y temperatura | 4: velocidad, consumo, ventilador, controlador y NPU. Los vatios, solo en NVIDIA |
| Temperatura del procesador | Sí, instalando un controlador | No | 3: con PawnIO, opcional y apagada |
| Actualizarse solo | Sí | No | 3: apagado de fábrica, y nunca instala sin que lo pulses |
| ARM64 y Windows 10 | Sí | No | 4: preparado; falta probarlo en equipos de verdad |
| Preguntas desde una IA (MCP) | Sí, apagado de fábrica | No | No se hace: abre los datos del PC a otros programas y casi nadie lo usaría |
| Bienvenida la primera vez | Sí, varios pasos | No | 3 |
| Idiomas | 15 | 10 | — |

## En qué es mejor Sereno

- **Explica.** Dice con palabras sencillas qué frena el PC, qué es cada proceso y si se puede cerrar.
- **Avisa antes de cerrar.** Primero pide cerrar, para que el programa pregunte si guardas. Lo que apagaría Windows no se ofrece.
- **Mejoras de Windows que se deshacen.** Apunta cómo estaba cada cosa y lo devuelve igual.
- **Red de cada programa sin administrador.** Argus necesita permiso para verla.
- **Sin controladores de fábrica.** La temperatura del procesador es opcional y explica antes qué instala. La lee una pieza aparte que solo da la cifra; la ventana sigue sin permisos.

## En qué es mejor Argus

Más datos técnicos, monitor dentro de la barra de tareas y más idiomas.

## Rapidez, medida igual para los tres

28 de diciembre de 2026, Ryzen 7 5800X, RTX 3060, unos 290 procesos y el procesador ya ocupado en torno al 45 %. Argus 0.10.0 x64 sin instalar, comprobado con su SHA-256 y con Defender; Sereno en versión final. Los dos sin administrador, a 1240 × 800 y leyendo una vez por segundo. `pruebas/desde-fuera.ps1` manda el mismo clic y hace capturas cada 16 ms; `pruebas/consumo.ps1` mide abrir y gastar.

| | Sereno | Argus | El de Windows |
|---|---|---|---|
| Ventana a la vista | 443–487 ms | 690–943 ms | — |
| Lo mismo, en otra tanda | 678–878 ms | — | 1035–1100 ms |
| Clic → casi todo cambiado, lo normal | 20 ms | 231 ms | — |
| Clic → casi todo cambiado, lo peor | 621 ms | 653 ms | — |
| Procesador, a la vista | 0,10 % | 0,68 % | 2,25 % |
| Procesador, minimizado | 0,09 % | 0,04 % | 0,61 % |
| Memoria, a la vista | 63 MB | 63 MB | 81 MB |
| Memoria, minimizado | 55 MB | 51 MB | 81 MB |

Con cuidado:
- Son 14 y 15 cambios de página y de orden, no miles. Los peores casos incluyen que la lista se reordene sola mientras se mide.
- Argus hace una transición al cambiar de página: parte de esos 231 ms es diseño, no lentitud. En su página da 28–52 ms, con otro PC y otro método.
- Argus gasta algo menos minimizado. A cambio, al cerrar su ventana sigue en marcha; Sereno no, salvo que se encienda el icono.
- Una medida anterior daba 0,15 s para abrir Sereno. Estaba mal: contaba una ventana auxiliar que no se ve.

Al abrir Sereno, lo suyo son 2 ms. Lo demás es Windows lanzando el programa y preparando la tarjeta gráfica (unos 440 ms).

Argus no tocó tareas, servicios ni el registro. Dejó dos carpetas de datos de unos 100 KB, ya borradas con él. Al minuto de abrirse busca versiones nuevas en internet.

### Sereno antes y después de la fase 2

| Con `--medir`, desde dentro | Antes | Ahora |
|---|---|---|
| Primeros datos a la vista | 1350 ms | 658 ms |
| Cambiar de página, lo normal y lo peor | 4,3 y 10 ms | 4,2 y 10,6 ms |
| Cambiar el orden | 4,2 ms | 4,2 ms |

La página Rendimiento gasta 0,34 % con las gráficas deslizándose y 0,07 % sin ellas. El icono junto al reloj, 0,03 % y 16 MB.
