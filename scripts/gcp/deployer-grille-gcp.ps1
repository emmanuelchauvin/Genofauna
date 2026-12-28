# Déploie le Méga-Run Mode Grille Genofauna sur Google Cloud (24 vCPUs Spot + relais e2-micro Always Free).
# Prérequis (une seule fois) :
#   gcloud auth login
#   gcloud config set project <VOTRE_PROJECT_ID>
#
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\gcp\deployer-grille-gcp.ps1 -ProjectId <VOTRE_PROJECT_ID> -DureeHeures 24

param(
    [Parameter(Mandatory = $true)]
    [string]$ProjectId,
    [string]$Bucket = "",
    [double]$DureeHeures = 60.0,
    [string]$RunTag = "mega17c-20261226",
    [string]$ConfigEquilibre = "config/etape17b-palier2-social.toml",
    [string]$ConfigPression = "config/etape17c-paliers23.toml",
    [string]$MachineWorker = "c2d-highcpu-8",
    [string]$PopMode = "full",
    [switch]$SecRunDry
)

$ErrorActionPreference = "Stop"
$racine = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $racine

if (-not (Get-Command gcloud -ErrorAction SilentlyContinue)) {
    throw "gcloud CLI introuvable. Installez Google Cloud SDK puis exécutez 'gcloud auth login'."
}

if ($Bucket -eq "") {
    $Bucket = "$($ProjectId.ToLower())-genofauna-grille"
}
$dureeSec = [int][math]::Round($DureeHeures * 3600.0)
$poetIters = [int][math]::Max(12, [math]::Min(120, [math]::Round($DureeHeures * 1.0)))

Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " GENOFAUNA - DEPLOIEMENT MODE GRILLE GCP (24 vCPUs Spot)" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " Projet GCP       : $ProjectId"
Write-Host " RunTag           : $RunTag"
Write-Host " Bucket GCS       : gs://$Bucket (us-central1, Always Free 5 Go)"
Write-Host " Duree simulee    : $DureeHeures h ($dureeSec s) | POET : $poetIters it x 600 s"
Write-Host " Machine workers  : $MachineWorker (Spot, 8 vCPUs/region)"
Write-Host " Configs          : $ConfigEquilibre + $ConfigPression"
Write-Host "=================================================================" -ForegroundColor Cyan

if ($SecRunDry) {
    Write-Host "[DRY-RUN] Aucune ressource GCP créée." -ForegroundColor Yellow
    exit 0
}

gcloud config set project $ProjectId | Out-Null

Write-Host "[1/6] Activation des APIs Compute Engine & Cloud Storage..." -ForegroundColor Cyan
gcloud services enable compute.googleapis.com storage.googleapis.com

Write-Host "[2/6] Création / vérification du bucket GCS gs://$Bucket..." -ForegroundColor Cyan
$bucketExiste = $false
try {
    gcloud storage buckets describe "gs://$Bucket" *> $null
    $bucketExiste = $true
} catch { $bucketExiste = $false }
if (-not $bucketExiste) {
    gcloud storage buckets create "gs://$Bucket" --location=us-central1 --uniform-bucket-level-access
}
$projNum = (gcloud projects describe $ProjectId --format="value(projectNumber)").Trim()
$computeSa = "serviceAccount:$projNum-compute@developer.gserviceaccount.com"
gcloud storage buckets add-iam-policy-binding "gs://$Bucket" --member=$computeSa --role="roles/storage.objectAdmin" | Out-Null

Write-Host "[3/6] Empaquetage et envoi des sources + bootstrap vers GCS..." -ForegroundColor Cyan
$tmpTar = Join-Path $env:TEMP "genofauna-src.tar.gz"
if (Test-Path $tmpTar) { Remove-Item -Force $tmpTar }
tar -czf $tmpTar Cargo.toml Cargo.lock rust-toolchain.toml crates config genomes
gcloud storage cp $tmpTar "gs://$Bucket/src/genofauna-src-$RunTag.tar.gz"
gcloud storage cp "scripts\gcp\bootstrap-linux.sh" "gs://$Bucket/scripts/bootstrap-linux-$RunTag.sh"
Remove-Item -Force $tmpTar

Write-Host "[4/6] Règle de pare-feu interne VPC (tcp:7878 uniquement sur 10.128.0.0/9)..." -ForegroundColor Cyan
$fwExiste = $false
try {
    gcloud compute firewall-rules describe genofauna-allow-grille-7878 *> $null
    $fwExiste = $true
} catch { $fwExiste = $false }
if (-not $fwExiste) {
    gcloud compute firewall-rules create genofauna-allow-grille-7878 `
        --direction=INGRESS --priority=1000 --network=default --action=ALLOW `
        --rules=tcp:7878 --source-ranges=10.128.0.0/9 --target-tags=genofauna-relais
}

$startupScript = "scripts\gcp\bootstrap-linux.sh"
$imageFlags = @("--image-family=ubuntu-2404-lts-amd64", "--image-project=ubuntu-os-cloud")

Write-Host "[5/6] Deploiement du relais + Worker A (europe-west1-b) pour compiler le binaire + lancer 2 noeuds..." -ForegroundColor Cyan
# On démarre d'abord le relais (il attendra ou compilera) : pour éviter de compiler sur e2-micro (1 Go RAM),
# on crée d'abord le relais mais on lui donne 2 Go swap ou on lance Worker A 90s avant le relais.
# Ici : Worker A (8 vCPUs / 16 Go RAM) compile le binaire en ~90s et le publie dans gs://$Bucket/bin/genofauna-lab !
gcloud compute instances create genofauna-relais `
    --zone=us-central1-a `
    --machine-type=e2-micro `
    --boot-disk-size=20GB --boot-disk-type=pd-standard `
    --tags=genofauna-relais `
    --scopes=storage-rw `
    @imageFlags `
    --metadata="gf_role=relais,gf_bucket=$Bucket,gf_run_tag=$RunTag" `
    --metadata-from-file="startup-script=$startupScript"

$relaisIp = (gcloud compute instances describe genofauna-relais --zone=us-central1-a --format="value(networkInterfaces[0].networkIP)").Trim()
Write-Host "  IP interne VPC du relais : $relaisIp" -ForegroundColor Green

Write-Host "[6/6] Déploiement des 3 Workers Spot (24 vCPUs répartis sur 3 régions EU)..." -ForegroundColor Cyan

# Worker A : europe-west1-b (Belgique) -> compile le binaire une fois (gf_builder=true) + lance 2 noeuds (4 + 4 = 8 vCPUs)
gcloud compute instances create genofauna-worker-eu1 `
    --zone=europe-west1-b `
    --machine-type=$MachineWorker `
    --provisioning-model=SPOT --instance-termination-action=STOP `
    --boot-disk-size=30GB --boot-disk-type=pd-balanced `
    --scopes=storage-rw `
    @imageFlags `
    --metadata="gf_role=worker-dual,gf_builder=true,gf_bucket=$Bucket,gf_run_tag=$RunTag,gf_relais_ip=$relaisIp,gf_duree_sec=$dureeSec,gf_config_a=$ConfigEquilibre,gf_config_b=$ConfigPression,gf_graine_a=0,gf_graine_b=500,gf_noeud_base=eu1-p23,gf_pop_mode=$PopMode" `
    --metadata-from-file="startup-script=$startupScript"

# Worker B : europe-west4-a (Pays-Bas) -> 2 noeuds unifies P2+P3 (4 + 4 = 8 vCPUs)
gcloud compute instances create genofauna-worker-eu4 `
    --zone=europe-west4-a `
    --machine-type=$MachineWorker `
    --provisioning-model=SPOT --instance-termination-action=STOP `
    --boot-disk-size=30GB --boot-disk-type=pd-balanced `
    --scopes=storage-rw `
    @imageFlags `
    --metadata="gf_role=worker-dual,gf_bucket=$Bucket,gf_run_tag=$RunTag,gf_relais_ip=$relaisIp,gf_duree_sec=$dureeSec,gf_config_a=$ConfigPression,gf_config_b=$ConfigPression,gf_graine_a=1000,gf_graine_b=1500,gf_noeud_base=eu4-p23,gf_pop_mode=$PopMode" `
    --metadata-from-file="startup-script=$startupScript"

# Worker C : europe-west1-c (Belgique) -> POET 8 niches (8/8 vCPUs) connecté au relais
gcloud compute instances create genofauna-worker-poet `
    --zone=europe-west1-c `
    --machine-type=$MachineWorker `
    --provisioning-model=SPOT --instance-termination-action=STOP `
    --boot-disk-size=30GB --boot-disk-type=pd-balanced `
    --scopes=storage-rw `
    @imageFlags `
    --metadata="gf_role=worker-poet,gf_bucket=$Bucket,gf_run_tag=$RunTag,gf_relais_ip=$relaisIp,gf_config_a=$ConfigPression,gf_graine_a=2400,gf_poet_iters=$poetIters,gf_poet_horizon=600,gf_noeud_base=eu1c-poet,gf_pop_mode=$PopMode" `
    --metadata-from-file="startup-script=$startupScript"

Write-Host ""
Write-Host "=================================================================" -ForegroundColor Green
Write-Host " GRILLE GCP DEPLOYEE AVEC SUCCES !" -ForegroundColor Green
Write-Host "=================================================================" -ForegroundColor Green
Write-Host " Pour ouvrir le tableau de bord live sur votre PC :"
Write-Host "   gcloud compute ssh genofauna-relais --zone=us-central1-a -- -L 7878:localhost:7878" -ForegroundColor Yellow
Write-Host " Puis ouvrez dans votre navigateur : http://localhost:7878/" -ForegroundColor Yellow
Write-Host ""
Write-Host " Pour rapatrier les résultats et lancer palier1 :"
Write-Host "   powershell -ExecutionPolicy Bypass -File scripts\gcp\rapatrier-resultats-gcp.ps1 -ProjectId $ProjectId"
Write-Host " Pour tout arrêter à 0 USD :"
Write-Host "   powershell -ExecutionPolicy Bypass -File scripts\gcp\arreter-grille-gcp.ps1 -ProjectId $ProjectId -InclureRelais"
