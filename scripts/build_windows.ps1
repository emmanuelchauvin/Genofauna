# Construit l'exécutable Windows 64-bit autonome et distribuable de Genofauna (Étape 11).
# Usage : powershell -ExecutionPolicy Bypass -File scripts\build_windows.ps1

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent $PSScriptRoot
Set-Location $racine

$unity = "C:\Program Files\Unity\Hub\Editor\6000.7.0f1\Editor\Unity.exe"
if (-not (Test-Path $unity)) {
    throw "Unity 6.7 introuvable à : $unity"
}
if (Get-Process Unity -ErrorAction SilentlyContinue) {
    throw "Fermez l'éditeur Unity avant de lancer scripts\build_windows.ps1."
}

Write-Host "[1/3] Compilation release de genofauna_ffi.dll..." -ForegroundColor Cyan
cargo build --release -p genofauna-ffi
if ($LASTEXITCODE -ne 0) { throw "Échec cargo build --release -p genofauna-ffi" }

Write-Host "[2/3] Installation de la DLL dans Assets/Plugins..." -ForegroundColor Cyan
Copy-Item "target\release\genofauna_ffi.dll" "unity\GenofaunaViewer\Assets\Plugins\genofauna_ffi.dll" -Force

Write-Host "[3/3] Build Unity Standalone Windows 64-bit..." -ForegroundColor Cyan
$log = Join-Path $racine "target\unity-build-windows.log"
$p = Start-Process -FilePath $unity -ArgumentList @(
    "-batchmode",
    "-nographics",
    "-projectPath", (Join-Path $racine "unity\GenofaunaViewer"),
    "-executeMethod", "Genofauna.Editor.BuildGenofauna.BuildWindowsCLI",
    "-logFile", $log
) -Wait -PassThru

if ($p.ExitCode -ne 0) {
    throw "Build Unity échoué (code $($p.ExitCode)). Voir $log"
}

$exe = Join-Path $racine "target\dist\Genofauna-Windows\Genofauna.exe"
if (-not (Test-Path $exe)) {
    throw "Exécutable introuvable après build : $exe"
}

$backupDir = Join-Path $racine "target\dist\Genofauna-Windows\Genofauna_BackUpThisFolder_ButDontShipItWithYourGame"
if (Test-Path $backupDir) {
    Remove-Item $backupDir -Recurse -Force
}

Write-Host "OK : Build distribuable prêt dans target\dist\Genofauna-Windows\" -ForegroundColor Green
Get-ChildItem (Split-Path -Parent $exe) | Select-Object Name, Length | Format-Table -AutoSize
