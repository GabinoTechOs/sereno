# La temperatura del procesador

Viene apagada. Windows no da esa cifra: hay que leerla dentro del procesador, y eso solo puede hacerlo un controlador.

## Qué se instala

| | Quién lo hace | Dónde queda | Cuándo funciona |
|---|---|---|---|
| [PawnIO](https://pawnio.eu/) 2.2.0 | namazso | Controladores de Windows | Siempre cargado, sin hacer nada hasta que se le pide |
| Termómetro de Sereno | Este proyecto | `C:\Program Files\Sereno Termometro` | Se abre cuando Sereno enseña la cifra y se cierra al minuto de dejar de hacerlo |

Sereno descarga PawnIO y sus módulos de las páginas oficiales de GitHub ([instalador](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0), [módulos](https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.12)). La huella SHA-256 de esas dos versiones está escrita en el código: si lo descargado es otra cosa, no se instala. También se comprueba que el instalador vaya firmado por su autor, y PawnIO comprueba la firma del módulo.

Windows pide permiso de administrador una vez al ponerlo y otra al quitarlo.

## Por qué hay una pieza aparte

Quien puede usar PawnIO puede hacer casi de todo con el equipo, así que su autor recomienda no abrirlo a programas sin permiso. Sereno no lo hace. El termómetro:

- no acepta órdenes: solo entrega un número;
- lee un único dato, escrito en su código, y no escribe ajustes en el procesador;
- no se conecta a internet;
- está en una carpeta que solo cambia un administrador.

La ventana de Sereno sigue sin permiso de administrador.

## Riesgos

- Un fallo en un controlador puede provocar un pantallazo azul o servir a un virus que ya tenga permiso de administrador. PawnIO 2.1.0 lo provocaba en Windows Server 2019; se corrigió en la 2.2.0.
- **Antitrampas.** FACEIT bloqueaba las versiones anteriores a la 2.1.0, porque su certificado también firmaba trampas. Su autor cambió de certificado y lo da por resuelto. De Vanguard, Easy Anti-Cheat, BattlEye, EA y Ricochet no hemos encontrado casos, pero tampoco una confirmación. Si un juego se queja, quítalo.
- **Aislamiento del núcleo y Defender.** Otros proyectos dicen que funciona con los dos encendidos. No está en la lista de controladores bloqueados de Windows (mirada el 28 de diciembre de 2026). No desactives ninguna protección para usarlo.

## Qué procesadores

Los AMD con núcleos Zen: Ryzen, Threadripper y EPYC. Sale la misma cifra que AMD llama Tctl/Tdie. En los primeros Ryzen acabados en X se resta lo que AMD suma a propósito.

Probado en un Ryzen 7 5800X con el aislamiento del núcleo encendido: da lo mismo que MSI Afterburner 4.6.7, leídos casi a la vez. Con el PC al 45 %, unos 70 °C; con más carga, 80 °C. Se separan 0,3 °C como mucho, y 0,7 °C mientras se enfría deprisa. El resto queda sin probar. Los Intel no están.

Se lee dos veces seguidas. Si las dos no se parecen, o la cifra no tiene sentido, sale «—».

## Quitarlo

En Ajustes, apaga el interruptor. Si PawnIO lo puso Sereno, puedes quitarlo a la vez; déjalo si lo usa otro programa, como FanControl. También sale en las aplicaciones de Windows. El desinstalador de Sereno lo pregunta.

## Licencias

PawnIO es GPL-2.0 con una excepción para los programas que solo le hablan desde fuera, como este. Los módulos son LGPL-2.1. Sereno (MIT) no incluye ni reparte ninguno de los dos.
