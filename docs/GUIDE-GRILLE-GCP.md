# Guide de préparation — Méga-Run Mode Grille sur Google Cloud (Essai gratuit 300 USD)

Document de préparation rédigé pour la session principale (Étape 14b/14c/14d).  
Objectif : exploiter le crédit d'essai gratuit GCP (300 USD / 90 jours, sans facturation automatique) pour faire tourner une **vraie Grille distribuée multi-VMs et multi-régions** (archipels hétérogènes + POET) afin de tenter le franchissement du **Palier 1** par pure évolution.

---

## 1. Contraintes de l'offre GCP prises en compte

- **Crédit** : 300 USD valables 90 jours, **aucune facturation automatique** (les VMs se mettent en pause à épuisement).
- **Pas de GPU** : sans impact, `genofauna-lab` est 100 % CPU pur Rust (`rayon`).
- **Plafond Compute Engine** : **8 vCPUs simultanés par région** (et souvent ~24 vCPUs au total sur le projet en essai gratuit ; pas d'augmentation de quota possible pendant l'essai).
- **Always Free** : 1 instance `e2-micro` + 30 Go de disque standard + 5 Go Cloud Storage uniquement en régions US (`us-central1`, `us-west1`, `us-east1`).
- **Réseau VPC mondial** : sur GCP, un réseau VPC est global par défaut — des VMs réparties dans plusieurs régions se parlent sur leurs **IP privées internes (`10.x.x.x`)** sans exposer le relais sur Internet public.

---

## 2. Architecture cible (24 à 32 vCPUs sous le plafond des 8 vCPUs/région)

| Rôle | Machine GCP | Région / Zone | Commande Genofauna |
|---|---|---|---|
| **Relais HTTP+JSON** | `e2-micro` *(Always Free)* | `us-central1` (`us-central1-a`) | `genofauna-lab grille-relais --ecoute 0.0.0.0:7878 --capacite-file 512` |
| **Worker A — Pépinière équilibrée** | `c2d-highcpu-8` ou `n2-highcpu-8` *(Spot, 8 vCPUs)* | `europe-west1` (Belgique) | `genofauna-lab grille-noeud --id gcp-eu1-equilibre --config config/etape14a-modulaire.toml --relais http://<IP_INTERNE_RELAIS>:7878 --periode-echange 600 --migrants-par-echange 4 --graine-decalage 0` |
| **Worker B — Creuset haute pression** | `c2d-highcpu-8` ou `n2-highcpu-8` *(Spot, 8 vCPUs)* | `europe-west4` (Pays-Bas) | `genofauna-lab grille-noeud --id gcp-eu4-pression --config config/etape14d-pression-haute.toml --relais http://<IP_INTERNE_RELAIS>:7878 --periode-echange 600 --migrants-par-echange 4 --graine-decalage 1000` |
| **Worker C — POET ouvert** | `c2d-highcpu-8` ou `n2-highcpu-8` *(Spot, 8 vCPUs)* | `europe-west9` (Paris) | `genofauna-lab poet --config config/etape14a-modulaire.toml --niches 8 --iterations 80 --horizon 600 --taille 180 --relais http://<IP_INTERNE_RELAIS>:7878 --noeud-id gcp-eu9-poet` |
| *(Optionnel)* **Worker D** | `n2-highcpu-8` *(Spot, 8 vCPUs)* | `us-east1` ou `us-west1` | 2e nœud haute pression ou POET (`--graine-decalage 2000`, selon le quota total projet) |
| **Sauvegarde durable** | Bucket Cloud Storage Standard *(5 Go Always Free)* | `us-central1` | Synchronisation horaire (`gsutil -m rsync` / `gcloud storage rsync`) de `stats.csv`, `population-checkpoint.json`, `migrations-grille.csv`, `bilan-grille.json` et `champions/` |

### Population de départ recommandée (identique sur chaque worker)
Les 8 champions `100 h` déjà présents dans `genomes/` :
- `herbivore-terrestre-10.json:70`, `oiseau-10.json:30`, `poisson-10.json:45`, `camoufle-10.json:25`, `venimeux-10.json:25`, `omnivore-10.json:25`, `carnivore-meute-10.json:30`, `requin-10.json:20`.

### Réglages recommandés
- `RAYON_NUM_THREADS=8` sur chaque VM worker (100 % des 8 vCPUs dédiés).
- `GENOFAUNA_CHECKPOINT_S=21600` (checkpoint atomique toutes les 6 h simulées, pour tournois inter-époques et reprise après préemption Spot).
- `--periode-echange 600` et `--migrants-par-echange 4` : propage les innovations sans homogénéiser les dialectes régionaux.
- Conservation exacte de l'énergie (`Energie(i64)`) garantie par construction même si une Spot VM est préemptée par GCP.

---

## 3. Sécurité, suivi & budget estimé

### Sécurité & tableau de bord
- **Pare-feu VPC** : autoriser `tcp:7878` **uniquement** depuis `10.0.0.0/8` (réseau interne VPC, jamais `0.0.0.0/0`), tag réseau `genofauna-relais`.
- **Accès au dashboard depuis le PC Windows** par tunnel SSH sécurisé :
  ```powershell
  gcloud compute ssh genofauna-relais --zone=us-central1-a -- -L 7878:localhost:7878
  ```
  Puis ouvrir `http://localhost:7878/` (HTML auto-rafraîchi toutes les 5 s) ou `http://localhost:7878/etat` (JSON).

### Estimations de coût (Spot VMs, ordre de grandeur)
- **Relais `e2-micro` (`us-central1`)** : inclus dans *Always Free* (~0 USD).
- **Trafic inter-régions** : paquets `CreatureExportee` JSON < 10 Mo/jour → < 0,01 USD/mois.
- **3 × 8 vCPUs Spot (24 vCPUs)** : ~0,25 à 0,45 USD/heure au total.
  - **24 h réelles** (~120–150 h simulées cumulées + POET) : **~7 à 11 USD** ;
  - **7 jours 24 h/24** (~1 000 h simulées cumulées) : **~50 à 75 USD** (sur 300 USD disponibles).
- **Garde-fous** :
  - Toujours terminer le script des workers par `gcloud storage rsync ... && sudo shutdown -h now` pour ne pas payer une VM inactive.
  - Mettre une alerte budget GCP (ex. 25 USD / 50 USD / 100 USD).

---

## 4. Plan de mise en œuvre à lancer dans la session principale

Quand on basculera sur ce chantier dans la session principale, il suffira de créer le dossier `scripts/gcp/` contenant :
1. **`scripts/gcp/bootstrap-linux.sh`** : script de démarrage Ubuntu/Debian (installe `rustup` + `1.100.1`, compile `cargo build --release -p genofauna-lab` une fois ou télécharge le binaire compilé depuis le bucket GCS, configure le cron de sync GCS).
2. **`scripts/gcp/deployer-grille-gcp.ps1`** : crée le bucket GCS `us-central1`, la règle de pare-feu interne `tcp:7878`, la VM relais `e2-micro` puis les 3 VMs workers Spot dans `europe-west1`, `europe-west4` et `europe-west9`.
3. **`scripts/gcp/rapatrier-resultats-gcp.ps1`** : télécharge les checkpoints/populations/stats depuis GCS vers `target/gcp-mega-run/` et lance automatiquement `genofauna-lab palier1`, `playback`, `tournoi` et `scripts/analyser_run_10.py` en local sur Windows (les JSON `CreatureExportee` / `population-final.json` sont 100 % portables Linux ↔ Windows / Unity).
4. **`scripts/gcp/arreter-grille-gcp.ps1`** : supprime proprement les VMs workers (et optionnellement le relais) pour ramener la consommation à 0 USD.
