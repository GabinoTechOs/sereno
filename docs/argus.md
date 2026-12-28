# Sereno y Argus

Diciembre de 2026. [Argus](https://github.com/Ray-lea/Argus) 0.10.0 es un administrador de tareas en Rust, con licencia AGPL-3.0. Aquí solo sirve de referencia: no hay código, textos, iconos ni diseño suyos en Sereno, que es MIT.

Lo de Argus sale de su página. **No lo he instalado ni medido en este PC.** Lo de Sereno está comprobado en su código.

## Función por función

«Fase» es cuándo se hace en Sereno. Las fases 1 y 2 están hechas.

| | Argus | Sereno al empezar | Fase |
|---|---|---|---|
| Historial | 30 días en disco | La última hora, en memoria | 2 |
| Lista de programas | Árbol, lista y reparto | Agrupada por programa | 2: árbol |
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
| Abrir una tarea nueva | Sí | No | 4 |
| NPU, vatios y más datos de la gráfica | Sí | Uso, memoria, motores y temperatura | 4 |
| Temperatura del procesador | Sí, instalando un controlador | No | Lo decide el dueño |
| Actualizarse solo | Sí | No: promete no conectarse a internet | Lo decide el dueño |
| ARM64 y Windows 10 | Sí | No | 4 |
| Preguntas desde una IA (MCP) | Sí, apagado de fábrica | No | 4 |
| Idiomas | 15 | 10 | — |

## En qué es mejor Sereno

- **Explica.** Dice con palabras sencillas qué frena el PC, qué es cada proceso y si se puede cerrar.
- **Avisa antes de cerrar.** Primero pide cerrar, para que el programa pregunte si guardas. Lo que apagaría Windows no se ofrece.
- **Mejoras de Windows que se deshacen.** Apunta cómo estaba cada cosa y lo devuelve igual.
- **Red de cada programa sin administrador.** Argus necesita permiso para verla.
- **Sin controladores,** ni siquiera como opción.

## En qué es mejor Argus

Más datos técnicos, reglas, monitores en el escritorio y más idiomas.

## Rapidez de Sereno

Medida en este PC el 28 de diciembre de 2026, con 237 procesos. Las tres primeras filas son de `--medir`: el tiempo desde el cambio hasta el fotograma siguiente, 5 vueltas por las páginas y 30 cambios de orden.

| | Antes | Ahora |
|---|---|---|
| Primeros datos a la vista (misma compilación de pruebas) | 1350 ms | 658 ms |
| Cambiar de página, lo normal y lo peor | 4,3 y 10 ms | 4,2 y 10,6 ms |
| Cambiar el orden de la lista | 4,2 ms | 4,2 ms |

La primera vez que se midió, con el PC más cargado, abrir «Al encender» llegó a tardar 248 ms: miraba el disco mientras dibujaba. Ya no lo hace.

| Versión final | Sereno | Administrador de Windows |
|---|---|---|
| Abrir la ventana, tres veces | 280, 167 y 150 ms | 906, 764 y 712 ms |
| Procesador, a la vista | 0,10 % | 0,88 % |
| Procesador, minimizado | 0,05 % | 0,30 % |
| Memoria | 60 MB | 78 MB |

- La página Rendimiento gasta 0,34 % con las gráficas deslizándose y 0,07 % sin ellas. Se elige en Ajustes.
- El icono junto al reloj gasta 0,03 % y 16 MB (compilación de pruebas).

Argus publica en su página 28–52 ms para cambiar de vista y 739 ms para abrirse. **No se pueden comparar con estas:** son de otro PC y no sabemos si miden lo mismo.
