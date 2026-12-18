# Lance le Run Carnivores Naturels 10c (Continent 2x2 en 250x250, 16 h simulees)
param(
    [double]$DureeHeures = 16.0,
    [string]$Sortie = "target\run-carnivores-10c-250-20261218",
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
    throw "genofauna-lab.exe introuvable."
}

Add-Type -Namespace GenofaunaVeilleCarnivores250 -Name Native -MemberDefinition @"
[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Auto, SetLastError = true)]
public static extern uint SetThreadExecutionState(uint esFlags);
"@
$ES_CONTINUOUS      = [uint32]"0x80000000"
$ES_SYSTEM_REQUIRED = [uint32]"0x00000001"
[void][GenofaunaVeilleCarnivores250.Native]::SetThreadExecutionState($ES_CONTINUOUS -bor $ES_SYSTEM_REQUIRED)

New-Item -ItemType Directory -Path $Sortie -Force | Out-Null
$logPath = Join-Path $Sortie "run.log"
$dureeSec = [int][math]::Round($DureeHeures * 3600.0)
$env:RAYON_NUM_THREADS = "$Threads"

Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " GENOFAUNA - RUN CARNIVORES NATURELS 10c (250x250)" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " Debut           : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
Write-Host " Config          : config\run-carnivores-10c-250.toml"
Write-Host " Duree simulee   : $DureeHeures h ($dureeSec s)"
Write-Host " Sortie          : $Sortie"
Write-Host "=================================================================" -ForegroundColor Cyan

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$code = 0
try {
    & $exe archipel `
        --config "config\run-carnivores-10c-250.toml" `
        --duree $dureeSec `
        --sortie $Sortie `
        --population-depart "genomes\herbivore-terrestre-10.json:120" `
        --population-depart "genomes\oiseau-10.json:50" `
        --population-depart "genomes\poisson-10.json:50" `
        --population-depart "genomes\carnivore-meute-10.json:30" `
        --population-depart "genomes\requin-10.json:20" `
        2>&1 | Tee-Object -FilePath $logPath
    $code = $LASTEXITCODE
}
finally {
    [void][GenofaunaVeilleCarnivores250.Native]::SetThreadExecutionState($ES_CONTINUOUS)
}
$sw.Stop()

Write-Host ""
Write-Host "Fin a $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') | Duree reelle : $([math]::Round($sw.Elapsed.TotalMinutes, 1)) min | Code : $code" -ForegroundColor Green

if ($code -eq 0 -and (Get-Command python -ErrorAction SilentlyContinue)) {
    $rapport = Join-Path $Sortie "rapport-modes.md"
    $champions = Join-Path $Sortie "champions-10c"
    & python "scripts\analyser_run_10.py" $Sortie --markdown $rapport --extraire-champions $champions
    Write-Host "Rapport pret    : $rapport" -ForegroundColor Green
    Write-Host "Champions prets : $champions" -ForegroundColor Green
}

exit $code
