---
title: Seguir en directo
description: Qué hace SignalFrame cuando falla la red, un dispositivo o la tarjeta gráfica.
---

## Antes de empezar

SignalFrame revisa la escena y te avisa si el micro está silenciado o no suena, si una fuente sale en negro o si a un destino le falta la clave.

## Bitrate adaptable

Si tu subida no da más, el bitrate baja hasta que la red se recupera y luego vuelve a subir. Cuando solo un destino va lento, ese pierde fotogramas y los demás no lo notan.

Puedes apagarlo con **Bitrate dinámico**, en [Ajustes](/es/docs/reference/settings).

## Reconexión

Un destino que se cae reintenta a los 1, 2, 4 y 8 segundos, y después cada 10. Los demás siguen emitiendo.

## Dispositivos y tarjeta gráfica

Las cámaras, los micrófonos y las capturas se vuelven a abrir solos si Windows los para o los desenchufas. Si se pierde la sesión del codificador, se crea otra sin cortar el directo.

## Si la imagen y el sonido se separan

**Controles → Resincronizar audio y vídeo** vacía las colas de envío y arranca de nuevo desde un fotograma completo.

## La barra de estado

Muestra el uso de la tarjeta gráfica y si la composición y la codificación van de verdad en ella. Haz clic para ver los detalles y arreglos de un clic.
