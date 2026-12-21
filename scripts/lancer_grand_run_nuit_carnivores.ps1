# Lance le Grand Run Nuit Carnivores 10c (Continent 2x2 en 250x250, 200 h simulees ~ 8h30 reelles)
# Usage dans une fenetre PowerShell autonome :
#   powershell -ExecutionPolicy Bypass -File scripts\lancer_grand_run_nuit_carnivores.ps1
# Optionnel : -DureeHeures 200 -Sortie target\grand-run-nuit-carnivores-10c-20261218

param(
    [double]$DureeHeures = 200.0,
    [string]$Sortie = "target\grand-run-nuit-carnivores-10c-$(Get-Date -Format 'yyyyMMdd-HHmm')",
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

Add-Type -Namespace GenofaunaVeilleNuitCarnivores -Name Native -MemberDefinition @"
[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Auto, SetLastError = true)]
public static extern uint SetThreadExecutionState(uint esFlags);
"@
$ES_CONTINUOUS      = [uint32]"0x80000000"
$ES_SYSTEM_REQUIRED = [uint32]"0x00000001"
[void][GenofaunaVeilleNuitCarnivores.Native]::SetThreadExecutionState($ES_CONTINUOUS -bor $ES_SYSTEM_REQUIRED)

New-Item -ItemType Directory -Path $Sortie -Force | Out-Null
$logPath = Join-Path $Sortie "run.log"
$dureeSec = [int][math]::Round($DureeHeures * 3600.0)
$env:RAYON_NUM_THREADS = "$Threads"

Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " GENOFAUNA - GRAND RUN NUIT CARNIVORES 10c (250x250)" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " Debut           : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
Write-Host " Binaire         : $exe"
Write-Host " Config          : config\grand-run-nuit-carnivores-10c.toml"
Write-Host " Duree simulee   : $DureeHeures h ($dureeSec s)"
Write-Host " Threads Rayon   : $Threads (P-cores)"
Write-Host " Sortie          : $Sortie"
Write-Host " Checkpoints     : toutes les 6 h simulees"
Write-Host " Anti-veille PC  : ACTIF (relache automatiquement a la fin)"
Write-Host "=================================================================" -ForegroundColor Cyan

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$code = 0
try {
    & $exe archipel `
        --config "config\grand-run-nuit-carnivores-10c.toml" `
        --duree $dureeSec `
        --sortie $Sortie `
        --population-depart "genomes\herbivore-terrestre-10.json:70" `
        --population-depart "genomes\oiseau-10.json:30" `
        --population-depart "genomes\poisson-10.json:45" `
        --population-depart "genomes\camoufle-10.json:25" `
        --population-depart "genomes\venimeux-10.json:25" `
        --population-depart "genomes\omnivore-10.json:25" `
        --population-depart "genomes\carnivore-meute-10.json:30" `
        --population-depart "genomes\requin-10.json:20" `
        2>&1 | Tee-Object -FilePath $logPath
    $code = $LASTEXITCODE
}
finally {
    [void][GenofaunaVeilleNuitCarnivores.Native]::SetThreadExecutionState($ES_CONTINUOUS)
}
$sw.Stop()

Write-Host ""
Write-Host "Fin a $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') | Duree reelle : $([math]::Round($sw.Elapsed.TotalHours, 2)) h | Code : $code" -ForegroundColor Green

if ($code -eq 0 -and (Get-Command python -ErrorAction SilentlyContinue)) {
    Write-Host "Generation automatique du rapport MODES et extraction des champions..." -ForegroundColor Cyan
    $rapport = Join-Path $Sortie "rapport-modes.md"
    $champions = Join-Path $Sortie "champions-10c"
    & python "scripts\analyser_run_10.py" $Sortie --markdown $rapport --extraire-champions $champions
    Write-Host "Rapport pret    : $rapport" -ForegroundColor Green
    Write-Host "Champions prets : $champions" -ForegroundColor Green
}

exit $code
