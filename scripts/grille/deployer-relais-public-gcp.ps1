# Déploie le relais public permanent « Grande Grille Citoyenne » sur GCP Always Free
# (0 €/mois : 1 VM e2-micro en us-central1-a + disque standard 10 Go + HTTPS Caddy optionnel).
#
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\grille\deployer-relais-public-gcp.ps1 `
#       -ProjectId genofauna -Domaine grille.genofauna.org
#
# Sans -Domaine : expose le relais en HTTP direct sur le port 7878 (test / bêta privée).

param(
    [Parameter(Mandatory = $true)]
    [string]$ProjectId,
    [string]$Zone = "us-central1-a",
    [string]$NomVm = "genofauna-relais-public",
    [string]$Domaine = "",
    [string]$JetonAdmin = ""
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $racine

Write-Host "=== Déploiement Relais Public Genofauna (Always Free 0 EUR/mois) ===" -ForegroundColor Cyan
Write-Host "  Projet : $ProjectId | Zone : $Zone (Always Free) | VM : $NomVm"
if ($Domaine) { Write-Host "  HTTPS automatique Caddy : https://$Domaine" } else { Write-Host "  Mode HTTP direct port 7878 (sans domaine)" }

# 1. Règle pare-feu minimale
$ports = if ($Domaine) { "tcp:80,tcp:443" } else { "tcp:7878" }
$fwNom = if ($Domaine) { "genofauna-relais-https" } else { "genofauna-relais-http-7878" }
$ErrorActionPreference = "Continue"
gcloud compute firewall-rules create $fwNom `
    --project=$ProjectId `
    --allow=$ports `
    --target-tags=genofauna-relais-public `
    --source-ranges=0.0.0.0/0 `
    --description="Acces public au relais Grande Grille Citoyenne Genofauna" 2>$null
$ErrorActionPreference = "Stop"

# 2. Script de démarrage systemd + Caddy (TLS automatique)
$ecoute = if ($Domaine) { "127.0.0.1:7878" } else { "0.0.0.0:7878" }
$argAdmin = if ($JetonAdmin) { "--jeton-admin $JetonAdmin" } else { "" }

$startup = @"
#!/usr/bin/env bash
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -y
apt-get install -y curl git build-essential ca-certificates

if [ -n "$Domaine" ]; then
    apt-get install -y debian-keyring debian-archive-keyring apt-transport-https
    curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
    curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' | tee /etc/apt/sources.list.d/caddy-stable.list
    apt-get update -y && apt-get install -y caddy
    cat > /etc/caddy/Caddyfile <<'EOF'
$Domaine {
    encode gzip zstd
    request_body { max_size 4MB }
    reverse_proxy 127.0.0.1:7878
}
EOF
    systemctl enable --now caddy
fi

mkdir -p /opt/genofauna /var/lib/genofauna-relais
cat > /etc/systemd/system/genofauna-relais.service <<'EOF'
[Unit]
Description=Relais Public Grande Grille Citoyenne Genofauna (v2)
After=network-online.target

[Service]
Type=simple
WorkingDirectory=/opt/genofauna
ExecStart=/opt/genofauna/genofauna-lab grille-relais --ecoute $ecoute --public --etat-dir /var/lib/genofauna-relais --capacite-file 1024 --max-req-par-min 180 $argAdmin
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
EOF

echo "Relais prêt : copiez le binaire Linux genofauna-lab + config/ + genomes/ dans /opt/genofauna puis lancez : sudo systemctl enable --now genofauna-relais"
"@

$tmpStartup = Join-Path $env:TEMP "genofauna-relais-public-startup.sh"
Set-Content -Path $tmpStartup -Value $startup -Encoding UTF8

gcloud compute instances create $NomVm `
    --project=$ProjectId `
    --zone=$Zone `
    --machine-type=e2-micro `
    --boot-disk-type=pd-standard `
    --boot-disk-size=10GB `
    --image-family=debian-12 `
    --image-project=debian-cloud `
    --tags=genofauna-relais-public `
    --metadata-from-file=startup-script=$tmpStartup

Remove-Item $tmpStartup -Force -ErrorAction SilentlyContinue
Write-Host "VM Always Free créée. Récupérez son IP externe avec : gcloud compute instances list --project=$ProjectId" -ForegroundColor Green
