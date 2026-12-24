# Empaquète le client volontaire léger « Genofauna@Home » pour Windows 64-bit
# (sans aucune installation de Rust requise pour les contributeurs).
# Usage : powershell -ExecutionPolicy Bypass -File scripts\empaqueter_worker.ps1

param(
    [switch]$SansCompilation
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent $PSScriptRoot
Set-Location $racine

if (-not $SansCompilation) {
    Write-Host "[1/3] Compilation release de genofauna-lab.exe..." -ForegroundColor Cyan
    cargo build --release -p genofauna-lab
    if ($LASTEXITCODE -ne 0) { throw "Échec cargo build --release -p genofauna-lab" }
}

$exe = Join-Path $racine "target\release\genofauna-lab.exe"
if (-not (Test-Path $exe)) {
    throw "Binaire introuvable : $exe (relancez sans -SansCompilation)"
}

Write-Host "[2/3] Assemblage du paquet autonome genofauna-worker-windows..." -ForegroundColor Cyan
$dest = Join-Path $racine "target\dist\genofauna-worker-windows"
if (Test-Path $dest) { Remove-Item $dest -Recurse -Force }
New-Item -ItemType Directory -Path $dest | Out-Null
New-Item -ItemType Directory -Path (Join-Path $dest "config") | Out-Null
New-Item -ItemType Directory -Path (Join-Path $dest "genomes") | Out-Null

Copy-Item $exe (Join-Path $dest "genofauna-lab.exe") -Force
Copy-Item "config\etape14e-stereo.toml" (Join-Path $dest "config\") -Force
Copy-Item "config\etape14a-modulaire.toml" (Join-Path $dest "config\") -Force
Copy-Item "config\climat-grand-equilibre-filet-nuit.toml" (Join-Path $dest "config\") -Force
Copy-Item "genomes\etalon-palier1.json" (Join-Path $dest "genomes\") -Force
Copy-Item "genomes\carnivore-meute-10.json" (Join-Path $dest "genomes\") -Force

$bat = @"
@echo off
chcp 65001 >nul
cd /d "%~dp0"
echo ============================================================
echo   GENOFAUNA@HOME — Contributeur Grande Grille Citoyenne
echo ============================================================
echo.
set /p RELAIS="URL du relais (ex. https://grille.genofauna.org ou http://127.0.0.1:7878) : "
if "%RELAIS%"=="" set RELAIS=http://127.0.0.1:7878
set /p PSEUDO="Votre pseudo public (ex. Emmanuel) : "
if "%PSEUDO%"=="" set PSEUDO=volontaire
set /p CPU="Budget CPU en %% (10 a 100, defaut 50) : "
if "%CPU%"=="" set CPU=50
set /p HORAIRES="Plage horaire optionnelle (ex. 23:00-07:00, vide = tout de suite) : "
echo.
echo Lancement du worker (Ctrl+C pour mettre en pause avec sauvegarde)...
if "%HORAIRES%"=="" (
    genofauna-lab.exe contribuer --relais "%RELAIS%" --pseudo "%PSEUDO%" --cpu %CPU% --dossier worker-data --sessions 24 --duree 3600
) else (
    genofauna-lab.exe contribuer --relais "%RELAIS%" --pseudo "%PSEUDO%" --cpu %CPU% --horaires "%HORAIRES%" --dossier worker-data --sessions 24 --duree 3600
)
pause
"@
Set-Content -Path (Join-Path $dest "Contribuer.bat") -Value $bat -Encoding ASCII

$readme = @"
GENOFAUNA@HOME — Client volontaire Grande Grille Citoyenne (Windows 64-bit)
===========================================================================

Aucun outil de développement requis.

1. Double-cliquez sur Contribuer.bat
2. Saisissez l'URL du relais public (ou local), votre pseudo et votre budget CPU (ex. 50 %).
3. Le worker s'inscrit automatiquement, reçoit une parcelle de la Planète 96 îlots,
   échange des espèces migrantes en conservation exacte d'énergie et soumet
   automatiquement vos lignées records au Hall of Fame vérifié (Indice Genofauna IG).

Ligne de commande avancée :
  genofauna-lab.exe contribuer --relais https://votre-relais --pseudo MonPseudo --cpu 50 --horaires 23:00-07:00 --sessions 24 --duree 3600
  genofauna-lab.exe score --genome genomes\etalon-palier1.json
"@
Set-Content -Path (Join-Path $dest "LISEZMOI.txt") -Value $readme -Encoding UTF8

Write-Host "[3/3] Compression ZIP..." -ForegroundColor Cyan
$zip = Join-Path $racine "target\dist\genofauna-worker-windows.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $dest "*") -DestinationPath $zip -Force

$tailleMo = [math]::Round((Get-Item $zip).Length / 1MB, 2)
Write-Host "OK : $zip ($tailleMo Mo)" -ForegroundColor Green
