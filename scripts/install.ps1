# Instala en este equipo, para el usuario actual, lo que hay compilado:
#
#   ./scripts/install.ps1          la versión optimizada (target/release)
#   ./scripts/install.ps1 -Dev     la de desarrollo (target/debug)
#
# No compila, no necesita administrador y no toca los ajustes de la app.
# Para desinstalar: borrar la carpeta y los accesos directos.
param([switch]$Dev)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

$from = if ($Dev) { 'target/debug' } else { 'target/release' }
$to = Join-Path $env:LOCALAPPDATA 'Programs\SignalFrame'
$exe = Join-Path $to 'SignalFrame.exe'
if (-not (Test-Path "$from/signalframe.exe")) { throw "Falta $from/signalframe.exe: compila antes" }
if (Get-Process signalframe -ErrorAction SilentlyContinue | Where-Object Path -eq $exe) { throw 'SignalFrame está abierto: ciérralo antes' }

New-Item -ItemType Directory -Force $to | Out-Null
Copy-Item "$from/signalframe.exe" $exe -Force
# Copia el archivo aunque en target sea un enlace a la caché de ONNX Runtime.
[IO.File]::WriteAllBytes((Join-Path $to 'DirectML.dll'), [IO.File]::ReadAllBytes((Resolve-Path "$from/DirectML.dll")))
Copy-Item LICENSE, NOTICE.md, THIRD_PARTY_LICENSES.md, TRADEMARKS.md $to -Force

$shell = New-Object -ComObject WScript.Shell
foreach ($folder in [Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop')) {
    $link = $shell.CreateShortcut((Join-Path $folder 'SignalFrame.lnk'))
    $link.TargetPath = $exe
    $link.WorkingDirectory = $to
    $link.Save()
}
Write-Host "Instalado en $to"
