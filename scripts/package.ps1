# Compila y empaqueta la versión de Cargo.toml para publicarla:
#
#   dist/SignalFrame-X.Y.Z-windows-x64.zip         la app (signalframe.exe y licencias)
#   dist/SignalFrame-X.Y.Z-windows-x64.zip.sha256  su suma
#   dist/release-notes.md                       novedades desde la versión anterior
#
# Lo usan la GitHub Action de releases (.github/workflows/release.yml) y
# `./scripts/release.ps1 -DryRun`.
#
# Firma: con SIGNALFRAME_SIGN_CERT (huella de un certificado de firma de código del
# almacén del usuario) el ejecutable se firma con signtool y no lo frena
# SmartScreen. Si no, las notas explican cómo abrirlo la primera vez.
#
# -Local: paquete para probar en este equipo aunque falte el Client ID de
# Twitch (esa build no puede iniciar sesión en Twitch). No es para publicar.
param([switch]$Local)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$name = "SignalFrame-$version-windows-x64"
$stage = Join-Path dist $name
$zip = "dist/$name.zip"
$notes = 'dist/release-notes.md'

# Sin Client ID de Twitch la app publicada no podría iniciar sesión en Twitch.
$hasEnvFile = (Test-Path .env.local) -and (Select-String -Path .env.local -Pattern '^SIGNALFRAME_TWITCH_CLIENT_ID=.+' -Quiet)
if (-not $env:SIGNALFRAME_TWITCH_CLIENT_ID -and -not $hasEnvFile) {
    if (-not $Local) { throw 'Falta SIGNALFRAME_TWITCH_CLIENT_ID (en el entorno o en .env.local)' }
    Write-Warning 'Sin SIGNALFRAME_TWITCH_CLIENT_ID: este paquete de prueba no podrá iniciar sesión en Twitch.'
}

cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release falló' }

Remove-Item -Recurse -Force $stage, $zip, "$zip.sha256" -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item target/release/signalframe.exe (Join-Path $stage 'SignalFrame.exe')
# DirectML para quitar el fondo (ONNX Runtime va enlazado en el exe).
Copy-Item target/release/DirectML.dll $stage
# Runtime de Visual C++ junto al exe: un Windows recién instalado puede no traerlo.
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products * -property installationPath
$crt = Get-ChildItem (Join-Path $vs 'VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT') -Directory |
    Sort-Object { [version]($_.Parent.Parent.Name) } | Select-Object -Last 1
if (-not $crt) { throw 'No se encuentra el runtime de Visual C++ (VC\Redist)' }
foreach ($dll in 'msvcp140.dll', 'msvcp140_1.dll', 'vcruntime140.dll', 'vcruntime140_1.dll') {
    Copy-Item (Join-Path $crt $dll) $stage
}
foreach ($file in 'LICENSE', 'NOTICE.md', 'THIRD_PARTY_LICENSES.md', 'TRADEMARKS.md') {
    if (Test-Path $file) { Copy-Item $file $stage }
}

$signed = $false
if ($env:SIGNALFRAME_SIGN_CERT) {
    signtool sign /sha1 $env:SIGNALFRAME_SIGN_CERT /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 (Join-Path $stage 'SignalFrame.exe')
    if ($LASTEXITCODE -ne 0) { throw 'signtool falló' }
    $signed = $true
} else {
    Write-Warning 'Sin SIGNALFRAME_SIGN_CERT el ejecutable no va firmado.'
}

Compress-Archive -Path $stage -DestinationPath $zip
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
"$hash  $name.zip" | Set-Content -NoNewline -Encoding ascii "$zip.sha256"

# Notas: los commits desde la versión anterior, por tipo.
$previous = git describe --tags --abbrev=0 --match 'v[0-9]*' --exclude "v$version" HEAD 2>$null
$range = if ($previous) { "$previous..HEAD" } else { 'HEAD' }
$subjects = git log --format=%s $range
$out = New-Object System.Text.StringBuilder
function Add-Section($type, $title) {
    $lines = $subjects | Where-Object { $_ -match "^$type(\(|!?:)" } |
        ForEach-Object { '- ' + ($_ -replace '^[a-z]+(\([^)]*\))?!?: ', '') }
    if ($lines) { [void]$out.Append("## $title`n`n" + ($lines -join "`n") + "`n`n") }
}
Add-Section 'feat' 'New'
Add-Section 'fix' 'Fixes'
Add-Section 'perf' 'Performance'
[void]$out.Append("## Install`n`nUnzip anywhere and open **SignalFrame.exe**.")
if (-not $signed) {
    [void]$out.Append(" This build is not signed yet, so Windows SmartScreen may warn the first time: click **More info → Run anyway**.")
}
[void]$out.Append("`n`nRequires Windows 10 (version 2004) or Windows 11, 64-bit, with the Microsoft Edge WebView2 Runtime (included in Windows 11) for browser sources.`n")
$out.ToString() | Set-Content -NoNewline -Encoding utf8 $notes

Write-Host "Paquete: $zip"
Write-Host "Notas: $notes"
