# Lance une campagne POET ouverte multi-ilots (Etape 14c)
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\lancer_poet.ps1 -Niches 8 -Iterations 16 -Horizon 600
# Optionnel : -Relais http://127.0.0.1:7878 pour connecter POET a une Grille 14b

param(
    [int]$Niches = 8,
    [int]$Iterations = 12,
    [double]$Horizon = 600.0,
    [int]$Taille = 180,
    [int]$Threads = 8,
    [string]$Sortie = "target\poet-14c-$(Get-Date -Format 'yyyyMMdd-HHmm')",
    [string]$Relais = ""
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent $PSScriptRoot
Set-Location $racine

$exe = Join-Path $racine "target\release\genofauna-lab.exe"
if (-not (Test-Path $exe)) {
    throw "genofauna-lab.exe introuvable. Compilez d'abord avec : cargo build --release -p genofauna-lab"
}

$env:RAYON_NUM_THREADS = "$Threads"
New-Item -ItemType Directory -Path $Sortie -Force | Out-Null

$argsPoet = @(
    "poet",
    "--config", "config\etape14a-modulaire.toml",
    "--niches", "$Niches",
    "--iterations", "$Iterations",
    "--horizon", "$Horizon",
    "--amorcage", "300",
    "--periode-transfert", "2",
    "--periode-env", "3",
    "--migrants-transfert", "4",
    "--taille", "$Taille",
    "--sortie", $Sortie,
    "--population-depart", "genomes\herbivore-terrestre-10.json:50",
    "--population-depart", "genomes\oiseau-10.json:25",
    "--population-depart", "genomes\poisson-10.json:30",
    "--population-depart", "genomes\camoufle-10.json:20",
    "--population-depart", "genomes\venimeux-10.json:20",
    "--population-depart", "genomes\omnivore-10.json:20",
    "--population-depart", "genomes\carnivore-meute-10.json:25",
    "--population-depart", "genomes\requin-10.json:15"
)

if ($Relais -ne "") {
    $argsPoet += @("--relais", $Relais, "--noeud-id", "poet-principal")
}

Write-Host "=== LANCEMENT POET 14c ($Niches niches x $Iterations it x ${Horizon}s, taille=${Taille}x${Taille}) ===" -ForegroundColor Cyan
& $exe @argsPoet
exit $LASTEXITCODE
