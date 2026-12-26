# Rapatrie les résultats du Méga-Run GCP depuis Cloud Storage vers target\gcp-mega-run
# et lance automatiquement les évaluations locales (genofauna-lab palier1 + analyser_run_10.py).
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\gcp\rapatrier-resultats-gcp.ps1 -ProjectId <VOTRE_PROJECT_ID>

param(
    [Parameter(Mandatory = $true)]
    [string]$ProjectId,
    [string]$Bucket = "",
    [string]$RunTag = "mega17c-20261226",
    [string]$Sortie = "target\gcp-mega-run-17c"
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $racine

if ($Bucket -eq "") {
    $Bucket = "$($ProjectId.ToLower())-genofauna-grille"
}

$srcRuns = if ($RunTag -eq "") { "gs://$Bucket/runs" } else { "gs://$Bucket/runs-$RunTag" }
New-Item -ItemType Directory -Path $Sortie -Force | Out-Null
Write-Host "Telechargement $srcRuns -> $Sortie ..." -ForegroundColor Cyan
gcloud storage rsync -r $srcRuns $Sortie

$exe = Join-Path $racine "target\release\genofauna-lab.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Binaire local absent : compilation de genofauna-lab --release..." -ForegroundColor Yellow
    cargo build --release -p genofauna-lab
}

Write-Host "=== EVALUATION OFFICIELLE IG (P1 + P2 + P3) SUR LES NOEUDS RAPATRIES ===" -ForegroundColor Cyan
Get-ChildItem -Path $Sortie -Directory | ForEach-Object {
    $vmDir = $_.FullName
    Get-ChildItem -Path $vmDir -Directory | ForEach-Object {
        $noeudDir = $_.FullName
        if ((Test-Path (Join-Path $noeudDir "savane\population-final.json")) -or (Test-Path (Join-Path $noeudDir "savane\population-checkpoint.json"))) {
            $nom = "$($_.Parent.Name)/$($_.Name)"
            $cfg = if ($_.Name -match "eu1-p23-1") { "config\etape17b-palier2-social.toml" } else { "config\etape17c-paliers23.toml" }
            Write-Host "`n--- $nom ($cfg) ---" -ForegroundColor Green
            & $exe score --config $cfg --dossier $noeudDir --duree-playback 45 --duree-fuite 600 --graines-fuite 5 --sortie (Join-Path $noeudDir "score-ig-gcp.json")
        }
    }
}

Write-Host "`nRapatriement et analyses termines dans : $Sortie" -ForegroundColor Green
