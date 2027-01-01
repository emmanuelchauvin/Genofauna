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
Copy-Item "config\etape18d-substrat-v2-complet.toml" (Join-Path $dest "config\") -Force
Copy-Item "config\etape19f-unification-p4.toml" (Join-Path $dest "config\") -Force
Copy-Item "config\climat-grand-equilibre-filet-nuit.toml" (Join-Path $dest "config\") -Force
Copy-Item "config\climat-pression-p23.toml" (Join-Path $dest "config\") -Force
Copy-Item "genomes\etalon-palier1.json" (Join-Path $dest "genomes\") -Force
Copy-Item "genomes\champion-palier1-14e.json" (Join-Path $dest "genomes\") -Force
Copy-Item "genomes\champion-social-palier2-19c.json" (Join-Path $dest "genomes\") -Force
Copy-Item "genomes\champion-palier4-19q.json" (Join-Path $dest "genomes\") -Force
Copy-Item "genomes\champion-palier4-p3-100-19r.json" (Join-Path $dest "genomes\") -Force
Copy-Item "genomes\champion-outils-palier3-18ab.json" (Join-Path $dest "genomes\") -Force
Copy-Item "genomes\champion-coop-palier4-18v2.json" (Join-Path $dest "genomes\") -Force
Copy-Item "genomes\carnivore-meute-10.json" (Join-Path $dest "genomes\") -Force

$bat = @"
@echo off
chcp 65001 >nul
cd /d "%~dp0"
echo ============================================================
echo   GENOFAUNA@HOME - Citizen Compute Grid Worker
echo ============================================================
echo.
set /p RELAIS="Relay URL (default https://grid.genofauna.com) : "
if "%RELAIS%"=="" set RELAIS=https://grid.genofauna.com
set /p PSEUDO="Your public handle (e.g. Explorer) : "
if "%PSEUDO%"=="" set PSEUDO=Explorer
set /p CPU="CPU budget in %% (10 to 100, default 50) : "
if "%CPU%"=="" set CPU=50
set /p HORAIRES="Optional schedule (e.g. 23:00-07:00, blank = run now) : "
echo.
echo Starting worker (Ctrl+C to pause safely with checkpoint)...
if "%HORAIRES%"=="" (
    genofauna-lab.exe contribuer --relais "%RELAIS%" --pseudo "%PSEUDO%" --cpu %CPU% --dossier worker-data --sessions 24 --duree 3600 --intervalle-record-s 1800
) else (
    genofauna-lab.exe contribuer --relais "%RELAIS%" --pseudo "%PSEUDO%" --cpu %CPU% --horaires "%HORAIRES%" --dossier worker-data --sessions 24 --duree 3600 --intervalle-record-s 1800
)
pause
"@
Set-Content -Path (Join-Path $dest "Contribuer.bat") -Value $bat -Encoding ASCII

$readme = @"
GENOFAUNA@HOME - Citizen Compute Grid Worker (Windows 64-bit)
=============================================================

Zero dependencies required.

1. Double-click Contribuer.bat
2. Press Enter to use the official relay (https://grid.genofauna.com), pick your public handle and CPU cap (e.g. 50%).
3. The worker registers once, claims a free parcel on Planet 96, exchanges migrating species
   under exact energy conservation, and submits evolved records for deterministic server-side
   IG verification into the Hall of Fame (https://genofauna.com).

CLI examples:
  genofauna-lab.exe contribuer --relais https://grid.genofauna.com --pseudo YourName --cpu 50 --horaires 23:00-07:00 --sessions 24 --duree 3600
  genofauna-lab.exe score --genome genomes\etalon-palier1.json
"@
Set-Content -Path (Join-Path $dest "README.txt") -Value $readme -Encoding UTF8

Write-Host "[3/3] Compression ZIP..." -ForegroundColor Cyan
$zip = Join-Path $racine "target\dist\genofauna-worker-windows.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $dest "*") -DestinationPath $zip -Force

$tailleMo = [math]::Round((Get-Item $zip).Length / 1MB, 2)
Write-Host "OK : $zip ($tailleMo Mo)" -ForegroundColor Green
