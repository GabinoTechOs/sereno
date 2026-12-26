# Abrirlo con Ctrl + Mayús + Esc

Viene apagado. Se enciende y se apaga en **Ajustes**.

## Qué cambia

- Una parte pequeña del programa (unos 2 MB) se abre con Windows y espera esa combinación.
- Se apunta en la lista de arranque de tu usuario. No toca nada más, ni pide administrador.

## El de Windows sigue ahí

- Con el botón **Abrir el de Windows**, en Ajustes.
- Con Ctrl + Alt + Supr → Administrador de tareas.
- Buscándolo en Inicio, o con clic derecho en la barra de tareas.
- Si la ventana que usas es de administrador, la combinación abre el de Windows.

## Quitarlo

**Dejarlo todo como estaba**, en Ajustes. Si borraste la carpeta sin quitarlo, Windows no encuentra el programa y la combinación vuelve a abrir el suyo.

## Por qué no se hace como otros

Process Explorer, Argus y rtm usan una clave del registro («Image File Execution Options») que desvía `taskmgr.exe` a otro programa. Descartado:

- Necesita administrador y afecta a todos los usuarios.
- Es una [técnica conocida de los virus](https://attack.mitre.org/techniques/T1546/012), y [hay antivirus que la marcan](https://www.malwarebytes.com/de/blog/detections/riskware-ifeohijack).
- Si el programa falla o se borra, el de Windows tampoco se abre.
