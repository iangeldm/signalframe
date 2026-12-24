---
title: Importar de OBS
description: Trae a SignalFrame tu perfil y tus escenas de OBS Studio.
---

## Desde la app

Abre **Ajustes → General → Importar de OBS**. Antes se guarda una copia de tu configuración actual.

## Qué trae

Lee el perfil y la colección de escenas **activos** de OBS:

- lienzo, codificador, bitrates y carpeta de grabaciones,
- el servicio de emisión y las salidas de Aitum Multistream,
- el micrófono,
- las escenas y fuentes del lienzo principal.

Al terminar, un informe enumera lo que no tiene equivalente. Revísalo antes de emitir: lo habitual son los plugins y sus efectos.

## Desde la línea de comandos

Con SignalFrame cerrado:

```powershell
.\SignalFrame.exe --import-obs --dry-run
.\SignalFrame.exe --import-obs
```

El primero solo enseña lo que haría. Para leer otra instalación de OBS, añade `--obs-dir <carpeta>`.

## Diferencias que notarás

| En OBS                          | En SignalFrame                                                       |
| ------------------------------- | -------------------------------------------------------------------- |
| Multistream con un plugin       | [Destinos](/es/docs/streaming/destinations), incluido                |
| Búfer de repetición             | [Repetición instantánea](/es/docs/gaming/instant-replay)             |
| Cambio de escena automático     | [Escenas automáticas](/es/docs/gaming/game-mode#escenas-automáticas) |
| Dispositivo de captura de vídeo | **Dispositivo de vídeo**                                             |
| Captura de audio de aplicación  | **+** en el [mezclador](/es/docs/audio/mixer)                        |

SignalFrame no carga plugins de OBS.
