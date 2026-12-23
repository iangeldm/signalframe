# SPEC 23 — Soundboard

> **Estado:** Implementado
> **Depende de:** SPEC 14, SPEC 22
> **Fecha:** 2026-12-23
> **Objetivo:** Disparar sonidos en el directo con un clic o con una tecla, también con el juego delante.

## Alcance

**Dentro:**

- Lista de sonidos (MP3, WAV, M4A, AAC, FLAC y WMA) con nombre y volumen. Botón «Sonidos» en el mezclador.
- Un botón por sonido en el mezclador: lo pone en marcha o lo para. «Parar todo» mientras suene alguno.
- Teclas asignables desde el propio diálogo. Las acciones aparecen también en Ajustes → Atajos y en los botones del ratón.
- «Oírlos yo también»: suenan por la salida predeterminada, además de en el directo.
- Aviso si el archivo ya no está o no se puede leer.
- Iconos que no se veían por no ir incluidos en el programa, con una prueba que lo vigila.

**Fuera:**

- Repetir en bucle, recortar o encadenar sonidos.
- Carpetas o páginas de sonidos.

## Decisiones

- **Se decodifican al usarlos y empiezan a sonar mientras se leen.** Sin sonidos en marcha no se gasta nada. Los de hasta 30 s quedan en memoria para la próxima vez.
- **Cinco minutos como máximo por archivo**, para acotar la memoria. Para música larga ya está la fuente de vídeo o el audio de una aplicación.
- **La tecla reinicia; el botón alterna.** Con la tecla se busca repetir el efecto; con el botón, controlar.
- **Una tecla por sonido, y una ocupada no se roba:** se avisa.
- **Quien emite oye el principio completo** aunque la salida tarde en abrirse: se escucha un poco después, pero entero. La salida se cierra a los 3 s del último sonido.
- **Quitar un sonido no borra el archivo**, pero sí sus atajos.

## Criterios de aceptación

- [x] Un MP3 lanzado durante una grabación se oye en el archivo.
- [x] Parar un sonido no produce chasquidos.
- [x] Lo que oye quien emite no vuelve a entrar por el audio del sistema (SPEC 22).
- [x] Un archivo que falta avisa una vez y no afecta al resto.
