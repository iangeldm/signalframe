---
title: Instalación
description: Requisitos, descarga y primer arranque de SignalFrame en Windows.
---

## Requisitos

- Windows 10 (versión 2004) o Windows 11, de 64 bits.
- Una tarjeta gráfica con Direct3D 11.
- Para las fuentes de navegador, Microsoft Edge WebView2 Runtime. Windows 11 ya lo incluye.

## Instalar

1. Descarga el zip de la [última versión](https://github.com/iangeldm/signalframe/releases/latest).
2. Descomprímelo donde quieras. No hay instalador.
3. Abre **SignalFrame.exe**.

:::caution[Windows SmartScreen puede avisarte]
La app aún no está firmada. Pulsa **Más información** y luego **Ejecutar de todas formas**. Hazlo solo con el zip de las versiones de este repositorio.
:::

## Comprobar la descarga

Cada versión incluye un archivo `.sha256`. En PowerShell, en la carpeta del zip:

```powershell
Get-FileHash .\SignalFrame-0.8.1-windows-x64.zip -Algorithm SHA256
```

El resultado tiene que coincidir con el contenido del archivo.

## Permiso de cámara y micrófono

Windows necesita tener los dos activados para las aplicaciones de escritorio, en **Configuración → Privacidad y seguridad → Cámara** y **Micrófono**. Capturar la pantalla no pide permiso.

## Actualizar

SignalFrame pregunta a GitHub si hay versiones nuevas al abrirse y cada 6 horas. Cuando la hay, aparece un botón **Actualizar** en la barra de título que abre la página de descarga. La app nunca se descarga ni se reemplaza sola.

1. Cierra SignalFrame.
2. Descomprime la versión nueva sobre la anterior.
3. Ábrela. Te enseña qué cambió desde tu última versión.

Tus ajustes se conservan: se guardan [en otra carpeta](/es/docs/reference/files-and-backups). Para no buscar versiones, desactiva **Ajustes → General → Buscar actualizaciones**.

## Desinstalar

Borra la carpeta donde lo descomprimiste. Para borrar también tus ajustes y claves, elimina `%APPDATA%\SignalFrame` y `%LOCALAPPDATA%\SignalFrame`.
