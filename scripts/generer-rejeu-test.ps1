# Régénère le rejeu de test de la visionneuse et sa description :
#   unity/GenofaunaViewer/Assets/Tests/Donnees/petit.gfrj
#   unity/GenofaunaViewer/Assets/Tests/Donnees/petit.info.txt
# À relancer quand le format de rejeu ou les règles du monde changent.
# Usage : powershell -ExecutionPolicy Bypass -File scripts/generer-rejeu-test.ps1

$ErrorActionPreference = 'Stop'
# La sortie de l'atelier est en UTF-8 : on la lit comme telle.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$racine = Split-Path -Parent $PSScriptRoot
$donnees = Join-Path $racine 'unity\GenofaunaViewer\Assets\Tests\Donnees'
New-Item -ItemType Directory -Force $donnees | Out-Null
$rejeu = Join-Path $donnees 'petit.gfrj'
$info = Join-Path $donnees 'petit.info.txt'

Push-Location $racine
try {
    # cargo écrit sa progression sur la sortie d'erreur : on se fie à son code de retour.
    $ErrorActionPreference = 'Continue'
    cargo run -q -p genofauna-lab --release -- run --config config/rejeu-test.toml --pas 600 --rapport 600 --rejeu $rejeu
    if ($LASTEXITCODE -ne 0) { throw "L'enregistrement du rejeu a échoué (code $LASTEXITCODE)." }
    $lignes = cargo run -q -p genofauna-lab --release -- rejeu-info $rejeu
    if ($LASTEXITCODE -ne 0) { throw "rejeu-info a échoué (code $LASTEXITCODE)." }
    $ErrorActionPreference = 'Stop'
} finally {
    Pop-Location
}

# UTF-8 sans BOM, fins de ligne \n, comme la sortie de l'atelier.
[System.IO.File]::WriteAllText($info, (($lignes -join "`n") + "`n"), (New-Object System.Text.UTF8Encoding $false))
Write-Host "Rejeu de test écrit : $rejeu"
Write-Host "Description écrite  : $info"
