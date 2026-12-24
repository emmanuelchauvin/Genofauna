# Lance une grille locale de démonstration (1 relais HTTP + 2 nœuds en parallèle)
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\lancer_grille_locale.ps1 -DureeHeures 2 -Port 7878
#
# Pour connecter un 2e PC sur le réseau local, lancez sur l'autre PC :
#   genofauna-lab grille-noeud --id pc-2 --relais http://<IP_DU_PC_RELAIS>:7878 `
#     --config config/etape14a-modulaire.toml --duree 7200 --graine-decalage 2000 --sortie target/grille-pc2

param(
    [double]$DureeHeures = 1.0,
    [int]$Port = 7878,
    [string]$Sortie = "target\grille-locale-$(Get-Date -Format 'yyyyMMdd-HHmm')",
    [int]$ThreadsParNoeud = 4
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent $PSScriptRoot
Set-Location $racine

$exe = Join-Path $racine "target\release\genofauna-lab.exe"
if (-not (Test-Path $exe)) {
    throw "genofauna-lab.exe introuvable. Compilez d'abord avec : cargo build --release -p genofauna-lab"
}

$dureeSec = [int][math]::Round($DureeHeures * 3600.0)
New-Item -ItemType Directory -Path $Sortie -Force | Out-Null

Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " GENOFAUNA - MODE GRILLE DISTRIBUE (Etape 14b)" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " Relais HTTP     : http://127.0.0.1:$Port/  (dashboard navigateur)"
Write-Host " Duree simulee   : $DureeHeures h ($dureeSec s) par noeud"
Write-Host " Sortie          : $Sortie"
Write-Host "=================================================================" -ForegroundColor Cyan

$relaisProc = Start-Process -FilePath $exe -ArgumentList @(
    "grille-relais", "--ecoute", "0.0.0.0:$Port", "--capacite-file", "512"
) -PassThru -NoNewWindow

Start-Sleep -Milliseconds 600

$env:RAYON_NUM_THREADS = "$ThreadsParNoeud"
$popArgs = @(
    "--population-depart", "genomes\herbivore-terrestre-10.json:70",
    "--population-depart", "genomes\oiseau-10.json:30",
    "--population-depart", "genomes\poisson-10.json:45",
    "--population-depart", "genomes\camoufle-10.json:25",
    "--population-depart", "genomes\venimeux-10.json:25",
    "--population-depart", "genomes\omnivore-10.json:25",
    "--population-depart", "genomes\carnivore-meute-10.json:30",
    "--population-depart", "genomes\requin-10.json:20"
)

try {
    $argsA = @(
        "grille-noeud", "--id", "noeud-alpha",
        "--config", "config\etape14a-modulaire.toml",
        "--duree", "$dureeSec",
        "--relais", "http://127.0.0.1:$Port",
        "--periode-echange", "300",
        "--migrants-par-echange", "4",
        "--graine-decalage", "0",
        "--sortie", (Join-Path $Sortie "noeud-alpha")
    ) + $popArgs

    $argsB = @(
        "grille-noeud", "--id", "noeud-beta",
        "--config", "config\etape14a-modulaire.toml",
        "--duree", "$dureeSec",
        "--relais", "http://127.0.0.1:$Port",
        "--periode-echange", "300",
        "--migrants-par-echange", "4",
        "--graine-decalage", "1000",
        "--sortie", (Join-Path $Sortie "noeud-beta")
    ) + $popArgs

    $pA = Start-Process -FilePath $exe -ArgumentList $argsA -PassThru -NoNewWindow
    $pB = Start-Process -FilePath $exe -ArgumentList $argsB -PassThru -NoNewWindow

    $pA.WaitForExit()
    $pB.WaitForExit()

    Write-Host "Noeud Alpha code=$($pA.ExitCode) | Noeud Beta code=$($pB.ExitCode)" -ForegroundColor Green
}
finally {
    if ($relaisProc -and -not $relaisProc.HasExited) {
        Stop-Process -Id $relaisProc.Id -Force -ErrorAction SilentlyContinue
    }
}
