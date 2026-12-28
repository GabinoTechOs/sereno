# Estudio y medidas

Diciembre de 2026. Los demás programas se han mirado solo como referencia: no hay código suyo aquí.

## Lo que hay

| Programa | Bueno | Lo que le falla |
|---|---|---|
| Administrador de Windows | Viene puesto | Cifras de [uso](https://pcgamer.com/software/windows/after-years-of-complaints-about-windows-task-manager-displaying-cpu-utilization-incorrectly-a-fix-is-finally-on-its-way) y [velocidad](https://wccftech.com/windows-11-task-manager-bug-displays-underclocked-cpu-speeds/) mal en algunos equipos; no explica nada |
| System Informer | El más completo | Usa un controlador, [choca con antivirus y juegos](https://github.com/winsiderss/systeminformer/issues), sin traducir, para expertos |
| Process Explorer | Fiable y detallado | Para expertos, solo en inglés |
| [Argus](https://github.com/Ray-lea/Argus) (Rust) | 30 días de historial, puertos, archivos en uso | Red por programa solo con permisos; [quejas de agrupación y memoria](https://github.com/Ray-lea/Argus/blob/main/docs-en/known-issues.md); lo marcan algunos antivirus al sustituir al de Windows |
| [rtm](https://github.com/dofastted/rtm), bottom (Rust) | Ligeros | rtm está poco probado; bottom es de terminal y no agrupa por aplicación |
| [AppControl](https://www.windowscentral.com/software-apps/appcontrol-replacing-task-manager) | Historial de 72 horas | No lo he probado |

## En qué es mejor este

- Dice en palabras sencillas qué frena el PC y qué es cada proceso.
- Muestra la red de cada programa sin administrador.
- La lista no se mueve bajo el ratón, y cerrar deja guardar antes.
- Sin controladores, servicios ni instalación, salvo que se encienda la [temperatura del procesador](temperatura.md).

En qué no: Argus tiene más funciones técnicas. La comparación completa está en [argus.md](argus.md).

## Cifras comparadas con las de Windows

Medias de 30 s a la vez, con el PC cargado por un juego. Ryzen 7 5800X, 32 GB. Se repite con `pruebas/comparar.ps1`.

| Medida | Sereno | Windows | Diferencia |
|---|---|---|---|
| Procesador | 54,17 % | 54,21 % | 0,04 puntos (0,14 en otra pasada) |
| Memoria | 25,14 GB | 25,14 GB | 0 |
| Disco D, ocupado | 7,30 % | 7,14 % | 0,17 puntos |
| Disco D, escritura | 12,7 MB/s | 12,41 MB/s | 0,29 MB/s |
| Gráfica | 76,37 % | 76,38 % | 0,01 puntos |
| Red | 0,61 MB/s | 0,60 MB/s | 0,01 MB/s |
| Procesador por programa | | | 0,05 puntos el peor de 10 |
| Memoria por programa | | | 0,14 % el peor de 10 |

Red por programa: de una descarga de 20 MB vio 19,27. El último segundo antes de cerrarse el programa se pierde.

## Lo que gasta

Versión final, tres aperturas de cada uno. Se repite con `pruebas/consumo.ps1`.

| | Sereno | El de Windows |
|---|---|---|
| Hasta que sale la ventana | 0,68–0,88 s | 1,04–1,10 s |
| Procesador, a la vista | 0,75 % | 1,11 % |
| Procesador, minimizado | 0,08 % | 0,49 % |
| Memoria | 61 MB | 81–83 MB |

Cambia según lo ocupado que esté el PC: con un juego en marcha, a la vista fueron 0,83 % y 2,95 %. La primera apertura tras copiar el programa tardó 1,2 s.

## Sin probar

- Las acciones que piden administrador: el permiso solo lo puede aceptar una persona.
- Quitar un programa de Windows de verdad.
- Otros equipos, gráficas AMD o Intel, y portátiles.
- Lectores de pantalla.
