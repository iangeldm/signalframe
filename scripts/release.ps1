# Publica una versión nueva de SignalFrame.
#
#   ./scripts/release.ps1 0.2.0     pone la versión, hace el commit «chore(release): v0.2.0» y lo sube
#   ./scripts/release.ps1 -DryRun   sólo compila y empaqueta la versión actual en dist/
#
# Con el commit de release, la GitHub Action de .github/workflows/ci.yml pasa las
# comprobaciones, compila la app, crea la etiqueta v0.2.0 y publica la release con el zip, su
# SHA-256 y las notas sacadas de los commits desde la versión anterior.
param([string]$Version, [switch]$DryRun)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

if ($DryRun) { & ./scripts/package.ps1; exit $LASTEXITCODE }
if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$') {
    throw 'uso: ./scripts/release.ps1 X.Y.Z  o  ./scripts/release.ps1 -DryRun'
}
$tag = "v$Version"
if (git status --porcelain) { throw 'hay cambios sin commit' }
if ((git rev-parse --abbrev-ref HEAD) -ne 'main') { throw 'las releases salen de main' }
git fetch --quiet --tags origin main
git merge-base --is-ancestor origin/main HEAD
if ($LASTEXITCODE -ne 0) { throw 'main va por detrás de origin/main' }
git rev-parse -q --verify "refs/tags/$tag" *> $null
if ($LASTEXITCODE -eq 0) { throw "la versión $tag ya está publicada" }

$current = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if ($Version -ne $current) {
    $text = Get-Content Cargo.toml -Raw
    $regex = [regex]'(?m)^version = ".*"'
    $text = $regex.Replace($text, "version = `"$Version`"", 1)
    [IO.File]::WriteAllText((Resolve-Path Cargo.toml), $text)
    cargo update --workspace --quiet
    git add Cargo.toml Cargo.lock
    git commit --quiet -m "chore(release): $tag"
} else {
    # La versión ya está en Cargo.toml (la primera, o una que se subió a mano).
    git commit --quiet --allow-empty -m "chore(release): $tag"
}
git push --quiet origin main
Write-Host "Commit de release subido: la Action publica $tag en unos minutos."
