---
title: Ajustes
description: Qué hay en cada sección de Ajustes y qué significan los valores principales.
---

Se abren con `Ctrl+,`. Si no sabes dónde está algo, escríbelo en **Buscar un ajuste**: enseña resultados de todas las secciones, listos para cambiar.

## Secciones

| Sección         | Qué tiene                                              |
| --------------- | ------------------------------------------------------ |
| Emisión         | Plataformas, claves y cuentas                          |
| Salida          | Codificador, bitrate y calidad del audio               |
| Vídeo           | Resolución, fotogramas y lienzo vertical               |
| Audio           | Micrófono, sonido del equipo y atenuación              |
| Grabación       | Carpeta, calidad y códec                               |
| General         | Idioma, actualizaciones, copias, OBS y pasar a otro PC |
| Escenas y juego | Modo juego, escenas automáticas y pausa                |
| Atajos y ratón  | Atajos globales y botones del ratón                    |

## Valores iniciales

| Ajuste                        | Valor                       |
| ----------------------------- | --------------------------- |
| Resolución y fps              | 1920×1080 a 30 fps          |
| Codificador                   | H.264 en la tarjeta gráfica |
| Bitrate de vídeo              | 6000 kbps, CBR              |
| Bitrate de audio              | 160 kbps, AAC               |
| Intervalo de keyframes        | 2 segundos                  |
| Perfil H.264                  | High                        |
| Grabación                     | Alta calidad, HEVC          |
| Reconexión y bitrate dinámico | Activados                   |

El control de bitrate, el perfil y el intervalo de keyframes están en **Salida → Avanzado**. Las plataformas piden CBR y 2 segundos: cámbialos solo si sabes por qué.

## Qué bitrate usar

El límite lo ponen tu subida y [cada plataforma](/es/docs/streaming/destinations#límites). Para 1080p a 30 fps, 6000 kbps es un buen comienzo. Para 60 fps o juegos con mucho movimiento, súbelo si tu plataforma y tu conexión lo permiten.

## Idioma

La app está en español y en inglés. De serie sigue el de Windows, y puedes cambiarlo en **General**.
