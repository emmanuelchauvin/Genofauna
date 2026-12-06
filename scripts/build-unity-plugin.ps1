# Compile la bibliothèque native genofauna-ffi (release) et la copie dans le projet Unity.
# Usage : powershell -ExecutionPolicy Bypass -File scripts/build-unity-plugin.ps1

$ErrorActionPreference = 'Stop'
$racine = Split-Path -Parent $PSScriptRoot
$projetUnity = Join-Path $racine 'unity\GenofaunaViewer'
$plugins = Join-Path $projetUnity 'Assets\Plugins'

Write-Host 'Compilation de genofauna-ffi (release)...'
Push-Location $racine
try {
    # cargo écrit ses messages de progression sur la sortie d'erreur : sous
    # PowerShell 5.1, 'Stop' les traiterait comme des erreurs fatales. On se
    # fie donc au code de retour de cargo.
    $ErrorActionPreference = 'Continue'
    cargo build -p genofauna-ffi --release 2>&1 | ForEach-Object { "$_" }
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw "La compilation de genofauna-ffi a échoué (code $code)." }
} finally {
    Pop-Location
}

$dll = Join-Path $racine 'target\release\genofauna_ffi.dll'
if (-not (Test-Path $dll)) { throw "Bibliothèque introuvable : $dll" }

if (-not (Test-Path (Join-Path $projetUnity 'Assets'))) {
    throw "Projet Unity introuvable : $projetUnity. Créez-le d'abord avec Unity Hub (voir README.md)."
}

New-Item -ItemType Directory -Force $plugins | Out-Null
Copy-Item $dll $plugins -Force
Write-Host "Copié : $dll -> $plugins"
Write-Host 'Si Unity est ouvert, redémarrez-le : une DLL native déjà chargée ne se recharge pas.'
