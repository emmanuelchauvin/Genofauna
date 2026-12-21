# Lance une campagne de méta-évolution PBT + Novelty Search (genofauna-lab meta)
# Usage dans une fenêtre PowerShell autonome :
#   powershell -ExecutionPolicy Bypass -File scripts\lancer_meta_pbt.ps1
# Exemple rapide (~5 min) :
#   powershell -ExecutionPolicy Bypass -File scripts\lancer_meta_pbt.ps1 -Population 8 -Iterations 10 -Horizon 600 -Amorcage 180

param(
    [string]$Config = "config\run-carnivores-10c-250.toml",
    [string]$Ilot = "savane",
    [int]$Population = 16,
    [int]$Iterations = 20,
    [double]$Horizon = 600.0,
    [double]$Amorcage = 180.0,
    [int]$PeriodeRemplacement = 2,
    [int]$Taille = 150,
    [int]$Graine = 42,
    [string]$Sortie = "target\meta-pbt-$(Get-Date -Format 'yyyyMMdd-HHmm')",
    [int]$Threads = 8
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent $PSScriptRoot
Set-Location $racine

$exe = Join-Path $racine "target\release\genofauna-lab.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Compilation de genofauna-lab en mode release..." -ForegroundColor Yellow
    & cargo build --release -p genofauna-lab
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Add-Type -Namespace GenofaunaVeilleMeta -Name Native -MemberDefinition @"
[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Auto, SetLastError = true)]
public static extern uint SetThreadExecutionState(uint esFlags);
"@
$ES_CONTINUOUS      = [uint32]"0x80000000"
$ES_SYSTEM_REQUIRED = [uint32]"0x00000001"
[void][GenofaunaVeilleMeta.Native]::SetThreadExecutionState($ES_CONTINUOUS -bor $ES_SYSTEM_REQUIRED)

New-Item -ItemType Directory -Path $Sortie -Force | Out-Null
$logPath = Join-Path $Sortie "meta.log"
$env:RAYON_NUM_THREADS = "$Threads"

Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " GENOFAUNA - META-EVOLUTION PBT + NOVELTY SEARCH" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " Debut        : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
Write-Host " Config       : $Config (ilot: $Ilot)"
Write-Host " Population   : $Population mondes (${Taille}x${Taille}, densite conservee)"
Write-Host " Iterations   : $Iterations x $Horizon s (+ $Amorcage s amorcage, K=$PeriodeRemplacement)"
Write-Host " Threads      : $Threads"
Write-Host " Sortie       : $Sortie"
Write-Host "=================================================================" -ForegroundColor Cyan

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$code = 0
try {
    & $exe meta `
        --config $Config `
        --ilot $Ilot `
        --population $Population `
        --iterations $Iterations `
        --horizon $Horizon `
        --amorcage $Amorcage `
        --periode-remplacement $PeriodeRemplacement `
        --taille $Taille `
        --graine $Graine `
        --population-depart "genomes\herbivore-terrestre-10.json:70" `
        --population-depart "genomes\oiseau-10.json:30" `
        --population-depart "genomes\poisson-10.json:45" `
        --population-depart "genomes\camoufle-10.json:25" `
        --population-depart "genomes\venimeux-10.json:25" `
        --population-depart "genomes\omnivore-10.json:25" `
        --population-depart "genomes\carnivore-meute-10.json:30" `
        --population-depart "genomes\requin-10.json:20" `
        --sortie $Sortie `
        2>&1 | Tee-Object -FilePath $logPath
    $code = $LASTEXITCODE
}
finally {
    [void][GenofaunaVeilleMeta.Native]::SetThreadExecutionState($ES_CONTINUOUS)
}
$sw.Stop()

Write-Host ""
Write-Host "Fin a $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') | Duree reelle : $([math]::Round($sw.Elapsed.TotalMinutes, 1)) min | Code : $code" -ForegroundColor Green
exit $code
