# Génère le script Inno Setup (.iss) et compile l'installeur Windows 1-clic
# `target\dist\Genofauna-Setup-x64.exe` si Inno Setup (ISCC.exe) est présent.
# Prérequis : avoir exécuté `scripts\build_windows.ps1`.

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent $PSScriptRoot
$dossierBuild = Join-Path $racine "target\dist\Genofauna-Windows"
if (-not (Test-Path (Join-Path $dossierBuild "Genofauna.exe"))) {
    throw "Genofauna.exe introuvable dans $dossierBuild. Lancez d'abord scripts\build_windows.ps1."
}

$issPath = Join-Path $racine "target\dist\genofauna-setup.iss"
$iss = @"
[Setup]
AppId={{8D7E4A91-16F0-4E3C-9B22-GENOFAUNA016}
AppName=Genofauna
AppVersion=0.16.0
AppPublisher=Genofauna
DefaultDirName={autopf}\Genofauna
DefaultGroupName=Genofauna
OutputDir=$racine\target\dist
OutputBaseFilename=Genofauna-Setup-x64
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "Créer un raccourci sur le Bureau"; GroupDescription: "Raccourcis :"

[Files]
Source: "$dossierBuild\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Genofauna 3D"; Filename: "{app}\Genofauna.exe"
Name: "{autodesktop}\Genofauna 3D"; Filename: "{app}\Genofauna.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Genofauna.exe"; Description: "Lancer Genofauna"; Flags: nowait postinstall skipifsilent
"@

Set-Content -Path $issPath -Value $iss -Encoding UTF8
Write-Host "Script Inno Setup généré : $issPath" -ForegroundColor Cyan

$candidatsIscc = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)
$iscc = $candidatsIscc | Where-Object { Test-Path $_ } | Select-Object -First 1

if ($iscc) {
    Write-Host "Compilation de Genofauna-Setup-x64.exe via $iscc..." -ForegroundColor Cyan
    & $iscc $issPath
    if ($LASTEXITCODE -ne 0) { throw "Échec compilation Inno Setup (code $LASTEXITCODE)" }
    Write-Host "OK : target\dist\Genofauna-Setup-x64.exe généré." -ForegroundColor Green
} else {
    Write-Host "Inno Setup (ISCC.exe) non détecté : script .iss prêt. L'archive ZIP 1-clic target\dist\Genofauna-Windows-x64.zip reste immédiatement distribuable." -ForegroundColor Yellow
}
