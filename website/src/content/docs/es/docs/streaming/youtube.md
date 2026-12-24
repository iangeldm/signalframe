---
title: YouTube
description: Emite en YouTube con una clave o con tu cuenta, en horizontal y en vertical.
---

## Con una clave de emisión

Funciona siempre y no necesita nada más. Copia la clave en YouTube Studio → **Emitir en directo** y pégala en **Ajustes → Emisión → YouTube**.

## Con tu cuenta

**Conectar con YouTube** pone el servidor y la clave, y añade el chat en directo al panel lateral.

:::caution[Por ahora necesita tus propias credenciales de Google]
La versión publicada aún no tiene las suyas. Si no quieres configurarlo, usa la clave de emisión.
:::

1. En [Google Cloud Console](https://console.cloud.google.com/apis/credentials), crea un cliente OAuth de tipo **App de escritorio**.
2. Activa **YouTube Data API v3**.
3. Añade tu cuenta como usuario de prueba.
4. Pega el ID del cliente y su secreto en **Ajustes → Emisión → YouTube**.

El chat se lee con esa API, que tiene una cuota diaria. SignalFrame pregunta cada 4 segundos cuando hay movimiento, y hasta cada 12 cuando está tranquilo.

## Horizontal y vertical a la vez

**Ajustes → Emisión → Añadir YouTube vertical** crea una segunda salida con su propia clave. Se puede usar de dos formas:

- **Como un directo aparte.** YouTube lo muestra en el feed de Shorts.
- **Como parte del mismo.** En la vista previa vertical de YouTube Studio, elige **Codificador** y esa segunda clave. Cuando lleguen las dos señales, pulsa el botón para emitir.

El chat de los dos sale en el mismo panel, tus mensajes van a ambos y los espectadores se suman.
