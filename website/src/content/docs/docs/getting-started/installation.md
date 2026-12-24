---
title: Installation
description: Requirements, download and first start of SignalFrame on Windows.
---

## Requirements

- Windows 10 (version 2004) or Windows 11, 64-bit.
- A graphics card with Direct3D 11.
- For browser sources, the Microsoft Edge WebView2 Runtime. Windows 11 already includes it.

## Install

1. Download the zip from the [latest release](https://github.com/iangeldm/signalframe/releases/latest).
2. Unzip it wherever you want. There is no installer.
3. Open **SignalFrame.exe**.

:::caution[Windows SmartScreen may warn you]
The app isn't signed yet. Click **More info** and then **Run anyway**. Do it only with the zip from the releases of this repository.
:::

## Check the download

Each release includes a `.sha256` file. In PowerShell, in the folder of the zip:

```powershell
Get-FileHash .\SignalFrame-0.8.1-windows-x64.zip -Algorithm SHA256
```

The result has to match the content of the file.

## Camera and microphone permission

Windows needs both turned on for desktop apps, in **Settings → Privacy & security → Camera** and **Microphone**. Capturing the screen needs no permission.

## Update

SignalFrame asks GitHub for new versions when it opens and every 6 hours. When there is one, an **Update** button appears in the title bar and opens the download page. The app never downloads or replaces itself.

1. Close SignalFrame.
2. Unzip the new version over the old one.
3. Open it. It shows what changed since your last version.

Your settings are kept: they are stored [in another folder](/docs/reference/files-and-backups). To stop looking for versions, turn off **Settings → General → Check for updates**.

## Uninstall

Delete the folder where you unzipped it. To delete your settings and keys too, remove `%APPDATA%\SignalFrame` and `%LOCALAPPDATA%\SignalFrame`.
