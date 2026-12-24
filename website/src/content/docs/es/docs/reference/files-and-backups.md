---
title: Archivos y copias
description: Dónde están tus ajustes, cómo hacer una copia y cómo pasar a otro PC.
---

## Dónde está cada cosa

| Qué                        | Dónde                                                         |
| -------------------------- | ------------------------------------------------------------- |
| Ajustes, escenas y claves  | `%APPDATA%\SignalFrame\config.json`                           |
| Registro                   | `%LOCALAPPDATA%\SignalFrame\Logs\signalframe.log`             |
| Grabaciones y repeticiones | Tu carpeta Vídeos, o la que elijas en **Ajustes → Grabación** |

Para abrir una de estas carpetas, pega su ruta en el Explorador de archivos.

## Tus claves

Las claves de emisión y las sesiones se cifran con tu usuario de Windows. Copiar `config.json` a otro PC no se lleva las claves: para eso, exporta un paquete.

## Hacer una copia

**Ajustes → General → Guardar copia…** guarda la configuración donde quieras y **Restaurar…** la recupera. Las claves siguen ligadas a tu usuario de Windows. Antes de restaurar o importar, SignalFrame guarda lo que tenías junto a `config.json`.

## Pasar a otro PC

1. En el PC anterior, **Ajustes → General → Exportar…** crea un archivo `.sfpack`.
2. Cópialo al nuevo.
3. Allí, **Importar…** enseña lo que contiene antes de aplicarlo.
4. Revisa la lista del final: las cámaras, los micrófonos y las pantallas dependen de cada PC.

Se lleva tus ajustes, escenas, atajos, filtros, imágenes, vídeos, sonidos y páginas web locales.

:::danger[Con o sin contraseña]

- **Con contraseña**, se lleva también las claves de emisión y las sesiones de Twitch y YouTube, y toda la configuración va cifrada.
- **Sin ella**, no van claves, pero las direcciones de las fuentes de navegador se pueden leer. Algunos servicios de alertas ponen un token privado en ellas. No compartas ese archivo.
  :::
