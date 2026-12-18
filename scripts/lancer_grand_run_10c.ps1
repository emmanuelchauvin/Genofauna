# Lance le Grand Run Emergence 10c (Nuit 1 : Option A - Continent 2x2, 180 h simulees)
# Usage dans une fenetre PowerShell autonome :
#   powershell -ExecutionPolicy Bypass -File scripts\lancer_grand_run_10c.ps1
# Optionnel : -DureeHeures 180 -Sortie target\grand-run-10c-20261217

param(
    [double]$DureeHeures = 180.0,
    [string]$Sortie = "target\grand-run-10c-20261217",
    [int]$Threads = 8
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent $PSScriptRoot
Set-Location $racine

$exe = Join-Path $racine "target\native-lab\release\genofauna-lab.exe"
if (-not (Test-Path $exe)) {
    $exe = Join-Path $racine "target\release\genofauna-lab.exe"
}
if (-not (Test-Path $exe)) {
    throw "genofauna-lab.exe introuvable. Compilez d'abord avec cargo build --release -p genofauna-lab."
}

# Empeche la mise en veille du systeme Windows pendant toute la duree du run
# (l'ecran peut s'eteindre normalement ; le verrou est relache a la sortie).
Add-Type -Namespace GenofaunaVeille -Name Native -MemberDefinition @"
[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Auto, SetLastError = true)]
public static extern uint SetThreadExecutionState(uint esFlags);
"@
$ES_CONTINUOUS      = [uint32]"0x80000000"
$ES_SYSTEM_REQUIRED = [uint32]"0x00000001"
[void][GenofaunaVeille.Native]::SetThreadExecutionState($ES_CONTINUOUS -bor $ES_SYSTEM_REQUIRED)

New-Item -ItemType Directory -Path $Sortie -Force | Out-Null
$logPath = Join-Path $Sortie "run.log"
$dureeSec = [int][math]::Round($DureeHeures * 3600.0)
$env:RAYON_NUM_THREADS = "$Threads"

Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " GENOFAUNA - GRAND RUN EMERGENCE 10c (Option A : Continent 2x2)" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " Debut           : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
Write-Host " Binaire         : $exe"
Write-Host " Config          : config\grand-run-10c-emergence.toml"
Write-Host " Duree simulee   : $DureeHeures h ($dureeSec s)"
Write-Host " Threads Rayon   : $Threads (P-cores)"
Write-Host " Sortie          : $Sortie"
Write-Host " Checkpoints     : toutes les 6 h simulees (population + archive)"
Write-Host " Anti-veille PC  : ACTIF (relache automatiquement a la fin)"
Write-Host "=================================================================" -ForegroundColor Cyan

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$code = 0
try {
    & $exe archipel `
        --config "config\grand-run-10c-emergence.toml" `
        --duree $dureeSec `
        --sortie $Sortie `
        --population-depart "genomes\herbivore-champion-8b3c.json:80" `
        --population-depart "genomes\oiseau-champion-9a.json:45" `
        --population-depart "genomes\poisson-champion-8b3c.json:45" `
        --population-depart "genomes\meute-carnivore-8b3c.json:18" `
        --population-depart "genomes\requin-champion-9a.json:10" `
        2>&1 | Tee-Object -FilePath $logPath
    $code = $LASTEXITCODE
}
finally {
    [void][GenofaunaVeille.Native]::SetThreadExecutionState($ES_CONTINUOUS)
}
$sw.Stop()

Write-Host ""
Write-Host "Fin a $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') | Duree reelle : $([math]::Round($sw.Elapsed.TotalHours, 2)) h | Code : $code" -ForegroundColor Green

if ($code -eq 0 -and (Get-Command python -ErrorAction SilentlyContinue)) {
    Write-Host "Generation automatique du rapport MODES et extraction des champions 10c..." -ForegroundColor Cyan
    $rapport = Join-Path $Sortie "rapport-modes.md"
    $champions = Join-Path $Sortie "champions-10c"
    & python "scripts\analyser_run_10.py" $Sortie --markdown $rapport --extraire-champions $champions
    Write-Host "Rapport pret    : $rapport" -ForegroundColor Green
    Write-Host "Champions prets : $champions" -ForegroundColor Green
}

exit $code
