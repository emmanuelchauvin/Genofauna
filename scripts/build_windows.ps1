# Construit l'exécutable Windows 64-bit autonome et l'archive 1-clic de Genofauna (Étape 16).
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

Write-Host "[1/5] Compilation release de genofauna-ffi et genofauna-lab (worker Grille)..." -ForegroundColor Cyan
$ErrorActionPreference = "Continue"
cargo build --release -p genofauna-ffi -p genofauna-lab 2>&1 | ForEach-Object { "$_" }
$codeCargo = $LASTEXITCODE
$ErrorActionPreference = "Stop"
if ($codeCargo -ne 0) { throw "Échec cargo build --release (code $codeCargo)" }

Write-Host "[2/5] Installation de la DLL dans Assets/Plugins..." -ForegroundColor Cyan
Copy-Item "target\release\genofauna_ffi.dll" "unity\GenofaunaViewer\Assets\Plugins\genofauna_ffi.dll" -Force

Write-Host "[3/5] Build Unity Standalone Windows 64-bit..." -ForegroundColor Cyan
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

$dossierSortie = Join-Path $racine "target\dist\Genofauna-Windows"
$exe = Join-Path $dossierSortie "Genofauna.exe"
if (-not (Test-Path $exe)) {
    throw "Exécutable introuvable après build : $exe"
}

$backupDir = Join-Path $dossierSortie "Genofauna_BackUpThisFolder_ButDontShipItWithYourGame"
if (Test-Path $backupDir) {
    Remove-Item $backupDir -Recurse -Force
}

Write-Host "[4/5] Ajout du lanceur raccourci Bureau 1-clic..." -ForegroundColor Cyan
$raccourciBat = @"
@echo off
powershell -NoProfile -Command "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut([Environment]::GetFolderPath('Desktop') + '\Genofauna.lnk'); $s.TargetPath = '%~dp0Genofauna.exe'; $s.WorkingDirectory = '%~dp0'; $s.Save()"
echo Raccourci Genofauna cree sur le Bureau !
pause
"@
Set-Content -Path (Join-Path $dossierSortie "Creer-Raccourci-Bureau.bat") -Value $raccourciBat -Encoding ASCII

Write-Host "[5/5] Création de l'archive distribuable Genofauna-Windows-x64.zip..." -ForegroundColor Cyan
$zip = Join-Path $racine "target\dist\Genofauna-Windows-x64.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path "$dossierSortie\*" -DestinationPath $zip -CompressionLevel Optimal

Write-Host "OK : Build distribuable prêt dans $dossierSortie et $zip" -ForegroundColor Green
Get-Item $zip | Select-Object Name, @{Name="TailleMo";Expression={[math]::Round($_.Length / 1MB, 2)}} | Format-Table -AutoSize
