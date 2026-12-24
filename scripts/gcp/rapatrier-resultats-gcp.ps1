# Rapatrie les résultats du Méga-Run GCP depuis Cloud Storage vers target\gcp-mega-run
# et lance automatiquement les évaluations locales (genofauna-lab palier1 + analyser_run_10.py).
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\gcp\rapatrier-resultats-gcp.ps1 -ProjectId <VOTRE_PROJECT_ID>

param(
    [Parameter(Mandatory = $true)]
    [string]$ProjectId,
    [string]$Bucket = "",
    [string]$Sortie = "target\gcp-mega-run"
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $racine

if ($Bucket -eq "") {
    $Bucket = "$($ProjectId.ToLower())-genofauna-grille"
}

New-Item -ItemType Directory -Path $Sortie -Force | Out-Null
Write-Host "Téléchargement gs://$Bucket/runs -> $Sortie ..." -ForegroundColor Cyan
gcloud storage rsync -r "gs://$Bucket/runs" $Sortie

$exe = Join-Path $racine "target\release\genofauna-lab.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Binaire local absent : compilation de genofauna-lab --release..." -ForegroundColor Yellow
    cargo build --release -p genofauna-lab
}

Write-Host "=== ÉVALUATION AUTOMATIQUE PALIER 1 SUR LES NOEUDS RAPATRIÉS ===" -ForegroundColor Cyan
Get-ChildItem -Path $Sortie -Directory | ForEach-Object {
    $vmDir = $_.FullName
    Get-ChildItem -Path $vmDir -Directory | ForEach-Object {
        $noeudDir = $_.FullName
        if (Test-Path (Join-Path $noeudDir "savane\population-final.json")) {
            $nom = "$($_.Parent.Name)/$($_.Name)"
            $cfg = if ($_.Name -match "stereo|pression") { "config\etape14e-stereo.toml" } else { "config\etape14a-modulaire.toml" }
            Write-Host "`n--- $nom ($cfg) ---" -ForegroundColor Green
            & $exe palier1 --config $cfg --dossier $noeudDir --duree-playback 60 --duree-fuite 300 --graines-fuite 5 --sortie (Join-Path $noeudDir "palier1-gcp.json")
        }
    }
}

Write-Host "`nRapatriement et analyses terminés dans : $Sortie" -ForegroundColor Green
