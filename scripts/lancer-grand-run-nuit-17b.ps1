# Grand run nocturne autonome — Étape 17b : Course au Palier 2 (Mémoire sociale & Reconnaissance)
#
# Lance 160 h simulées (576 000 s, 4 biomes parallèles = 640 heures-îlots) sur
# `config/etape17b-palier2-social.toml`, amorcé avec le champion 100 % évolué
# Palier 1 (`champion-palier1-14e.json`) et la faune complète Terre/Eau/Air,
# puis enchaîne automatiquement le calcul officiel `genofauna-lab score` (IG + Palier 2).
#
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\lancer-grand-run-nuit-17b.ps1

$ErrorActionPreference = "Continue"
$racine = Split-Path -Parent $PSScriptRoot
Set-Location $racine

$exe = Join-Path $racine "target\release\genofauna-lab.exe"
if (-not (Test-Path $exe)) {
    Write-Error "Binaire release introuvable : $exe (lancer cargo build --release -p genofauna-lab)"
    exit 1
}

$dossier = Join-Path $racine "target\grand-run-nuit-17b-20261226"
New-Item -ItemType Directory -Force -Path $dossier | Out-Null
$log = Join-Path $dossier "journal-nuit.log"

$debut = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
"=== GRAND RUN NUIT 17b (PALIER 2 — MÉMOIRE SOCIALE) — Début : $debut ===" | Tee-Object -FilePath $log

& $exe archipel `
    --config config/etape17b-palier2-social.toml `
    --duree 576000 `
    --sortie $dossier `
    --population-depart genomes/champion-palier1-14e.json:160 `
    --population-depart genomes/herbivore-terrestre-10.json:40 `
    --population-depart genomes/oiseau-10.json:25 `
    --population-depart genomes/poisson-10.json:25 `
    --population-depart genomes/carnivore-meute-10.json:24 `
    --population-depart genomes/omnivore-10.json:18 `
    --population-depart genomes/requin-10.json:10 `
    2>&1 | Tee-Object -FilePath $log -Append

$codeRun = $LASTEXITCODE
"=== Fin archipel (code=$codeRun) : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') ===" | Tee-Object -FilePath $log -Append

if ($codeRun -eq 0) {
    "=== Calcul officiel du score IG (Palier 1 + Palier 2) ===" | Tee-Object -FilePath $log -Append
    & $exe score `
        --config config/etape17b-palier2-social.toml `
        --dossier $dossier `
        --duree-playback 45 `
        --duree-fuite 600 `
        --graines-fuite 5 `
        --sortie (Join-Path $dossier "score-ig-final.json") `
        2>&1 | Tee-Object -FilePath $log -Append
}

"=== TERMINÉ : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') ===" | Tee-Object -FilePath $log -Append
