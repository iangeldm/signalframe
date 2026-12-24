---
title: Solución de problemas
description: Los problemas más habituales y cómo resolverlos.
---

## Windows no me deja abrir la app

Es el aviso de SmartScreen, porque la app aún no está firmada. Pulsa **Más información** y luego **Ejecutar de todas formas**.

## No aparece la cámara o el micro

1. En Windows, abre **Configuración → Privacidad y seguridad → Cámara** (o **Micrófono**) y activa el acceso para las aplicaciones de escritorio.
2. Cierra otros programas que estén usando la cámara.
3. Si sigue fallando, desenchúfala y vuelve a enchufarla: SignalFrame la abre de nuevo sola.

## Mis atajos no funcionan en un juego

Seguramente el juego se ejecuta como administrador. Abre SignalFrame también como administrador.

## Un destino no conecta

- Copia la clave otra vez: algunas plataformas la cambian en cada directo.
- En Kick, TikTok y LinkedIn, revisa también la URL del servidor.
- Asegúrate de que tu cuenta tiene permiso: TikTok, X y LinkedIn lo piden.

## La calidad baja durante el directo

Tu subida no da más y el [bitrate adaptable](/es/docs/streaming/staying-live#bitrate-adaptable) está protegiendo el directo. Baja el bitrate, apaga un destino o usa cable en lugar de wifi.

Si siempre es baja, mira qué destinos están activos: [el que tiene el límite más bajo](/es/docs/streaming/destinations#una-sola-codificación-para-todos) marca el máximo de los demás.

## Oigo Discord o la música dos veces

La aplicación tiene su propio canal y además suena en **Audio del sistema**. Silencia ese.

## La voz y la imagen no coinciden

Usa **Controles → Resincronizar audio y vídeo**. Si te pasa siempre con la misma cámara, añade un [retardo](/es/docs/audio/filters#problemas-habituales) al micro.

## No se ve una fuente web

En Windows 10, instala [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Windows 11 ya lo incluye.

## El chat de YouTube se para

La API tiene una cuota diaria para cada grupo de credenciales. Se renueva al día siguiente; el directo no se ve afectado.

## Nada de esto ayuda

Abre un [issue](https://github.com/iangeldm/signalframe/issues) con tu versión (está en la ventana Acerca de), tu tarjeta gráfica, qué hiciste y qué pasó. El [registro](/es/docs/reference/files-and-backups) ayuda mucho, pero léelo antes de adjuntarlo.

:::danger[Importante]
Nunca pegues tus claves de emisión. Para avisar de un problema de seguridad, usa el [formulario privado](https://github.com/iangeldm/signalframe/security), no un issue.
:::
