# Déploie le relais public permanent « Grande Grille Citoyenne » sur GCP Always Free
# (0 EUR/mois : 1 VM e2-micro en us-central1-a + disque standard 20 Go [<= 30 Go gratuits]
#  + upload des sources Rust locales [compatible dépôt privé] + systemd + HTTPS automatique Caddy).
#
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\grille\deployer-relais-public-gcp.ps1 `
#       -ProjectId genofauna -Domaine grid.genofauna.com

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

# 2. Script de bootstrap système (swap 2 Go + paquets build + Caddy HTTPS)
$ecoute = if ($Domaine) { "127.0.0.1:7878" } else { "0.0.0.0:7878" }
$argAdmin = if ($JetonAdmin) { "--jeton-admin $JetonAdmin" } else { "" }
$argCors = if ($Domaine) { "--cors-origine https://genofauna.com" } else { "" }

$startup = @"
#!/usr/bin/env bash
set -euo pipefail
exec > >(tee -a /var/log/genofauna-relais-bootstrap.log) 2>&1
export DEBIAN_FRONTEND=noninteractive

if [ ! -f /swapfile ]; then
    fallocate -l 2G /swapfile
    chmod 600 /swapfile
    mkswap /swapfile
    swapon /swapfile
    echo '/swapfile none swap sw 0 0' >> /etc/fstab
fi

apt-get update -y
apt-get install -y curl build-essential pkg-config ca-certificates

if [ -n "$Domaine" ]; then
    apt-get install -y debian-keyring debian-archive-keyring apt-transport-https
    curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
    curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' | tee /etc/apt/sources.list.d/caddy-stable.list
    apt-get update -y && apt-get install -y caddy
    cat > /etc/caddy/Caddyfile <<'CADDYEOF'
$Domaine {
    encode gzip zstd
    request_body {
        max_size 4MB
    }
    reverse_proxy 127.0.0.1:7878
}
CADDYEOF
    systemctl enable --now caddy
    systemctl reload caddy || true
fi
"@

$tmpStartup = Join-Path $env:TEMP "genofauna-relais-public-startup.sh"
[System.IO.File]::WriteAllText($tmpStartup, ($startup -replace "`r`n", "`n"), (New-Object System.Text.UTF8Encoding($false)))

$ErrorActionPreference = "Continue"
$vmExiste = gcloud compute instances describe $NomVm --project=$ProjectId --zone=$Zone --format="value(name)" 2>$null
$ErrorActionPreference = "Stop"

if (-not $vmExiste) {
    gcloud compute instances create $NomVm `
        --project=$ProjectId `
        --zone=$Zone `
        --machine-type=e2-micro `
        --boot-disk-type=pd-standard `
        --boot-disk-size=20GB `
        --image-family=debian-12 `
        --image-project=debian-cloud `
        --network-tier=STANDARD `
        --tags=genofauna-relais-public `
        --metadata-from-file=startup-script=$tmpStartup
    Start-Sleep -Seconds 25
}
Remove-Item $tmpStartup -Force -ErrorAction SilentlyContinue

# 3. Upload d'une archive légère des sources Rust (< 500 Ko, compatible dépôt privé) + build release
$tar = Join-Path $env:TEMP "genofauna-relais-src.tar.gz"
if (Test-Path $tar) { Remove-Item $tar -Force }
tar -czf $tar Cargo.toml Cargo.lock crates config genomes
gcloud compute scp $tar "${NomVm}:/tmp/genofauna-relais-src.tar.gz" --project=$ProjectId --zone=$Zone
Remove-Item $tar -Force -ErrorAction SilentlyContinue

$buildSh = @"
#!/usr/bin/env bash
set -euo pipefail
exec > /var/log/genofauna-relais-build.log 2>&1
mkdir -p /opt/genofauna /var/lib/genofauna-relais /opt/genofauna-src
rm -rf /opt/genofauna-src/*
tar -xzf /tmp/genofauna-relais-src.tar.gz -C /opt/genofauna-src
rm -f /tmp/genofauna-relais-src.tar.gz

export HOME=/root RUSTUP_HOME=/root/.rustup CARGO_HOME=/root/.cargo
if [ ! -x /root/.cargo/bin/cargo ]; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.100.1 --profile minimal
fi
export PATH="/root/.cargo/bin:`$PATH"

cd /opt/genofauna-src
CARGO_BUILD_JOBS=1 cargo build --release -p genofauna-lab
systemctl stop genofauna-relais || true
install -m 755 /opt/genofauna-src/target/release/genofauna-lab /opt/genofauna/genofauna-lab
rm -rf /opt/genofauna/config /opt/genofauna/genomes
cp -r /opt/genofauna-src/config /opt/genofauna/config
cp -r /opt/genofauna-src/genomes /opt/genofauna/genomes

cat > /etc/systemd/system/genofauna-relais.service <<'SVCEOF'
[Unit]
Description=Relais Public Grande Grille Citoyenne Genofauna (v2)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=/opt/genofauna
ExecStart=/opt/genofauna/genofauna-lab grille-relais --ecoute $ecoute --public --etat-dir /var/lib/genofauna-relais --capacite-file 1024 --max-req-par-min 180 --config-verif /opt/genofauna/config/etape19f-unification-p4.toml $argCors $argAdmin
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
SVCEOF

systemctl daemon-reload
systemctl enable --now genofauna-relais
systemctl restart caddy || true
"@
$tmpBuild = Join-Path $env:TEMP "genofauna-relais-build.sh"
[System.IO.File]::WriteAllText($tmpBuild, ($buildSh -replace "`r`n", "`n"), (New-Object System.Text.UTF8Encoding($false)))
gcloud compute scp $tmpBuild "${NomVm}:/tmp/build-relais.sh" --project=$ProjectId --zone=$Zone
Remove-Item $tmpBuild -Force -ErrorAction SilentlyContinue
gcloud compute ssh $NomVm --project=$ProjectId --zone=$Zone --command="sudo chmod +x /tmp/build-relais.sh && sudo systemd-run --unit=genofauna-relais-build /tmp/build-relais.sh"

$ip = gcloud compute instances describe $NomVm --project=$ProjectId --zone=$Zone --format="get(networkInterfaces[0].accessConfigs[0].natIP)"
Write-Host ""
Write-Host "VM Always Free prête ! IP publique : $ip" -ForegroundColor Green
if ($Domaine) {
    Write-Host "Ajoutez dans Cloudflare DNS un enregistrement A : $Domaine -> $ip (Proxy OFF / nuage gris)" -ForegroundColor Yellow
}
