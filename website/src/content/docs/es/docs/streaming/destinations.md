---
title: Destinos
description: Dónde está la clave de cada plataforma, sus límites y cómo funciona emitir en varias.
---

Un destino es una plataforma en la que emites. Puedes tener varios activos a la vez: SignalFrame envía el vídeo desde tu PC directamente a cada uno, sin un servidor en medio.

## Dónde está cada clave

| Plataforma | Dónde                                                                                                                          | Ten en cuenta                                                                     |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------- |
| YouTube    | **Conectar con YouTube**, o YouTube Studio → Emitir en directo                                                                 | Admite HEVC                                                                       |
| Twitch     | **Conectar con Twitch**, o Panel de control del creador → Configuración → Transmisión                                          | [Enhanced Broadcasting](/es/docs/streaming/twitch#enhanced-broadcasting) opcional |
| Kick       | Dashboard → Settings → Stream URL & Key                                                                                        | Usa la URL del servidor que te da Kick                                            |
| Instagram  | instagram.com → Crear → Vídeo en directo                                                                                       | Vertical                                                                          |
| TikTok     | LIVE Studio o LIVE Producer                                                                                                    | Tu cuenta necesita acceso RTMP. Pega también la URL del servidor                  |
| X          | Media Studio → Producer → Sources                                                                                              | Requiere Premium                                                                  |
| Facebook   | [Live Producer](https://www.facebook.com/live/producer) → Software de streaming                                                |                                                                                   |
| LinkedIn   | [Administrador de eventos](https://www.linkedin.com/events-admin/?ownerType=member) → tu evento → Media Studio → Obtener clave | Necesita acceso a LinkedIn Live. La URL y la clave cambian con cada evento        |

Para cualquier otro servicio, usa **Añadir RTMP personalizado** con su servidor y su clave.

## Activarlos y desactivarlos

Los interruptores de **Destinos** también funcionan durante el directo. Al activar uno, se une al momento. Al apagarlo pregunta antes, y los demás siguen.

## Una sola codificación para todos

Todos los destinos de un lienzo reciben el mismo vídeo. Añadir uno te cuesta subida, no más trabajo para la tarjeta gráfica. La excepción es Twitch con Enhanced Broadcasting, que lleva su propia codificación.

Por eso el bitrate de un lienzo baja al límite más bajo de los destinos activos. Con LinkedIn activo, por ejemplo, todo el lienzo horizontal sale a 6000 kbps como máximo.

## Límites

El bitrate máximo de vídeo que usa SignalFrame en cada plataforma:

| Plataforma                   | Máximo      |
| ---------------------------- | ----------- |
| YouTube                      | 51 000 kbps |
| X                            | 12 000 kbps |
| Facebook                     | 9000 kbps   |
| Twitch                       | 8500 kbps   |
| Kick                         | 8000 kbps   |
| Instagram, TikTok y LinkedIn | 6000 kbps   |

LinkedIn pide además 16:9, hasta 1080p y 30 fps.

## Cuánta subida necesitas

Suma el bitrate de cada destino activo. Tres plataformas a 6000 kbps son 18 Mbps, más el audio. Deja margen: si tu subida no da más, [el bitrate baja solo](/es/docs/streaming/staying-live#bitrate-adaptable).

## LinkedIn, paso a paso

1. Empieza a emitir en SignalFrame. LinkedIn enseña una vista previa privada y nadie te ve todavía.
2. Pulsa el botón de emitir en Media Studio.
3. Para acabar, termina primero el directo allí y después detén la transmisión en SignalFrame.
