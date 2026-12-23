# Mide el consumo de la app con una escena fija: CPU, memoria, GPU e hilos de todo
# su árbol de procesos (incluidos los de WebView2).
#
#   ./scripts/bench.ps1                       mide target/release y lo compara con la línea base
#   ./scripts/bench.ps1 -Save                 además guarda el resultado como línea base
#   ./scripts/bench.ps1 -Exe otra.exe -Secs 30
#
# Usa un perfil temporal: no toca el tuyo ni abre cámara, micrófono o pantalla.
# Tarda alrededor de un minuto. No uses el equipo mientras mide. La línea base es
# de este equipo: queda en target/, fuera de git.
param([string]$Exe = 'target/release/signalframe.exe', [int]$Secs = 15, [switch]$Save)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
if (-not (Test-Path $Exe)) { throw "Falta $Exe`: compila antes" }
if (Get-Process signalframe -ErrorAction SilentlyContinue) { throw 'SignalFrame está abierto: ciérralo antes de medir' }
$Exe = (Resolve-Path $Exe).Path
$baseline = Join-Path (Get-Location) 'target/bench-baseline.json'
$dir = Join-Path ([IO.Path]::GetTempPath()) "signalframe-bench-$PID"
New-Item -ItemType Directory $dir | Out-Null
$cores = [Environment]::ProcessorCount

function Get-Tree([int]$Root) {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
    $ids = [Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($Root)
    do {
        $added = $false
        foreach ($p in $all) { if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $added = $true } }
    } while ($added)
    Get-Process -Id @($ids) -ErrorAction SilentlyContinue
}

function Get-Cpu($Tree) { ($Tree | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum }

# Las clases CIM no se traducen con el idioma de Windows, a diferencia de los contadores.
function Get-Gpu($Tree) {
    $ids = @($Tree.Id)
    $engines = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^pid_(\d+)_' -and $ids -contains [int]$Matches[1] }
    [double]($engines | Measure-Object UtilizationPercentage -Sum).Sum
}

function Measure-Phase([string]$Name, [string[]]$Arguments) {
    $options = @{ FilePath = $Exe; PassThru = $true }
    if ($Arguments) { $options.ArgumentList = $Arguments }
    $app = Start-Process @options
    try {
        Start-Sleep 8 # Arranque, WebView2 y primer fotograma.
        if ($app.HasExited) { throw "La app se cerró al arrancar ($Name)" }
        $gpu = @()
        $before = Get-Cpu (Get-Tree $app.Id)
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($clock.Elapsed.TotalSeconds -lt $Secs) {
            Start-Sleep 3
            $gpu += Get-Gpu (Get-Tree $app.Id)
        }
        $tree = @(Get-Tree $app.Id)
        $cpu = ((Get-Cpu $tree) - $before) / $clock.Elapsed.TotalSeconds / $cores * 100
        [pscustomobject]@{
            Fase = $Name
            CPU = [math]::Round($cpu, 2)
            GPU = [math]::Round(($gpu | Measure-Object -Average).Average, 1)
            MB = [math]::Round(($tree | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB)
            Hilos = ($tree | ForEach-Object { $_.Threads.Count } | Measure-Object -Sum).Sum
            Procesos = $tree.Count
        }
    } finally {
        # Sólo los procesos que ha abierto este script.
        if (-not $app.HasExited) { Get-Tree $app.Id | Stop-Process -Force -ErrorAction SilentlyContinue }
    }
}

$previous = $env:SIGNALFRAME_CONFIG_DIR
$env:SIGNALFRAME_CONFIG_DIR = $dir
try {
    Start-Process $Exe -ArgumentList '--selftest', '--demo-config' -Wait -WindowStyle Hidden
    $file = Join-Path $dir 'config.json'
    $config = Get-Content $file -Raw | ConvertFrom-Json -Depth 64
    $config.audio.mic_enabled = $false
    $config.audio.system_enabled = $false
    $config.check_updates = $false
    $config.game_mode = $false
    $config.video.fps = 60
    $config.output.record_dir = $dir
    $scene = $config.scenes[0]
    # La cámara de la demo se cambia por un overlay web con animación.
    $overlay = $scene.sources | Where-Object { $_.kind.Camera }
    $page = 'data:text/html,<style>@keyframes g{to{transform:rotate(1turn)}}div{width:200px;height:200px;margin:60px;background:red;animation:g 2s linear infinite}</style><div></div>'
    $overlay.name = 'Overlay'
    $overlay.kind = [pscustomobject]@{ Browser = [pscustomobject]@{ url = $page; width = 640; height = 360; fps = 30 } }
    $config | ConvertTo-Json -Depth 64 | Set-Content $file

    $results = @(
        Measure-Phase 'reposo' @()
        Measure-Phase 'grabando' @('--record')
    )
} finally {
    $env:SIGNALFRAME_CONFIG_DIR = $previous
    Start-Sleep 1
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}

$results | Format-Table | Out-Host
if (Test-Path $baseline) {
    $old = Get-Content $baseline -Raw | ConvertFrom-Json
    Write-Host 'Diferencia con la línea base:'
    $results | ForEach-Object {
        $now = $_
        $was = $old | Where-Object Fase -eq $now.Fase
        [pscustomobject]@{
            Fase = $now.Fase
            CPU = [math]::Round($now.CPU - $was.CPU, 2)
            GPU = [math]::Round($now.GPU - $was.GPU, 1)
            MB = $now.MB - $was.MB
            Hilos = $now.Hilos - $was.Hilos
        }
    } | Format-Table | Out-Host
}
if ($Save) {
    $results | ConvertTo-Json | Set-Content $baseline
    Write-Host "Línea base guardada en $baseline"
}
