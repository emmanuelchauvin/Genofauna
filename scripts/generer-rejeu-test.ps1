# Régénère le rejeu de test de la visionneuse et sa description :
#   unity/GenofaunaViewer/Assets/Tests/Donnees/petit.gfrj (fenêtre de 30 s à 50 s, avec des morsures)
#   unity/GenofaunaViewer/Assets/Tests/Donnees/petit.info.txt
#   unity/GenofaunaViewer/Assets/Tests/Donnees/corps-varies.gfrj (corps modifiés à la main)
#   unity/GenofaunaViewer/Assets/Tests/Donnees/croissance.gfrj (petits qui grandissent, étape 5c)
# petit-v3.gfrj (format de version 3, lu pour la compatibilité) n'est pas
# régénéré : il garde l'ancien format.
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
    cargo run -q -p genofauna-lab --release -- run --config config/rejeu-test.toml --pas 1500 --rapport 1500 --rejeu $rejeu --rejeu-debut 900
    if ($LASTEXITCODE -ne 0) { throw "L'enregistrement du rejeu a échoué (code $LASTEXITCODE)." }
    $lignes = cargo run -q -p genofauna-lab --release -- rejeu-info $rejeu
    if ($LASTEXITCODE -ne 0) { throw "rejeu-info a échoué (code $LASTEXITCODE)." }
    # Rejeu de la croissance des petits (étape 5c), même fenêtre.
    $croissance = Join-Path $donnees 'croissance.gfrj'
    cargo run -q -p genofauna-lab --release -- run --config config/rejeu-test-croissance.toml --pas 1500 --rapport 1500 --rejeu $croissance --rejeu-debut 900
    if ($LASTEXITCODE -ne 0) { throw "L'enregistrement du rejeu de croissance a échoué (code $LASTEXITCODE)." }
    # Rejeu aux corps variés (vérification visuelle de la visionneuse).
    cargo test -q -p genofauna-lab --release -- --ignored generer_rejeu_corps_varies
    if ($LASTEXITCODE -ne 0) { throw "La fabrication de corps-varies.gfrj a échoué (code $LASTEXITCODE)." }
    $ErrorActionPreference = 'Stop'
} finally {
    Pop-Location
}

# UTF-8 sans BOM, fins de ligne \n, comme la sortie de l'atelier.
[System.IO.File]::WriteAllText($info, (($lignes -join "`n") + "`n"), (New-Object System.Text.UTF8Encoding $false))
Write-Host "Rejeu de test écrit : $rejeu"
Write-Host "Description écrite  : $info"
Write-Host "Corps variés écrits : $(Join-Path $donnees 'corps-varies.gfrj')"
Write-Host "Croissance écrite   : $(Join-Path $donnees 'croissance.gfrj')"
