# Supprime proprement les VMs GCP du Mode Grille pour ramener la consommation à 0 USD.
# Le bucket GCS contenant les résultats sauvegardés est conservé.
# Usage :
#   powershell -ExecutionPolicy Bypass -File scripts\gcp\arreter-grille-gcp.ps1 -ProjectId <VOTRE_PROJECT_ID> [-InclureRelais]

param(
    [Parameter(Mandatory = $true)]
    [string]$ProjectId,
    [switch]$InclureRelais
)

$ErrorActionPreference = "Continue"
gcloud config set project $ProjectId | Out-Null

$cibles = @(
    @{ nom = "genofauna-worker-eu1"; zone = "europe-west1-b" },
    @{ nom = "genofauna-worker-eu4"; zone = "europe-west4-a" },
    @{ nom = "genofauna-worker-poet"; zone = "europe-west1-c" }
)
if ($InclureRelais) {
    $cibles += @{ nom = "genofauna-relais"; zone = "us-central1-a" }
}

foreach ($vm in $cibles) {
    $nomVm = $vm.nom
    $zoneVm = $vm.zone
    Write-Host "Suppression de $nomVm ($zoneVm)..." -ForegroundColor Cyan
    gcloud compute instances delete $nomVm --zone=$zoneVm --quiet
}

Write-Host "`nInstances restantes sur le projet $ProjectId :" -ForegroundColor Green
gcloud compute instances list
