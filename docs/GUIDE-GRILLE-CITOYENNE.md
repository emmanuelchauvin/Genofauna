# Guide — La Grande Grille Citoyenne (*Genofauna@Home*)

Ce guide explique comment **contribuer au calcul collectif** des 10 Paliers cognitifs (`IG 0 → 10 000+`, jusqu'à l'**Horizon Proto-Humain**) et comment **héberger un relais public HTTPS à `0 €/mois`**.

---

## 1. Contribuer depuis n'importe quel PC (1 commande)

### Option A — Paquet Windows autonome (zéro Rust à installer)
1. Construisez (ou téléchargez) le paquet avec :
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\empaqueter_worker.ps1
   ```
   Cela génère `target\dist\genofauna-worker-windows.zip` (~5 Mo).
2. Décompressez le ZIP et double-cliquez sur **`Contribuer.bat`** :
   - Indiquez l'URL du relais (`https://...` ou `http://...`), votre pseudo public et votre budget CPU (`50 %` par défaut).
   - Optionnel : renseignez une plage horaire (ex. `23:00-07:00`) pour ne calculer que la nuit.

### Option B — En ligne de commande (`genofauna-lab`)
```powershell
genofauna-lab contribuer `
  --relais https://grille.genofauna.org `
  --pseudo MonPseudo `
  --cpu 50 `
  --horaires 23:00-07:00 `
  --dossier worker-data `
  --sessions 24 `
  --duree 3600
```

**Ce que fait automatiquement `contribuer` :**
1. S'inscrit une seule fois auprès du relais (`POST /inscrire`) et mémorise son jeton dans `worker-data/identite.json`.
2. Reçoit dynamiquement une **parcelle libre sur les `96` de la Planète** (`POST /parcelle`).
3. Respecte strictement votre plafond `--cpu` (pool Rayon dédié) et vos `--horaires` (mise en veille automatique hors créneau).
4. Reprend automatiquement au dernier checkpoint après un redémarrage du PC.
5. Échange des espèces migrantes en **conservation exacte d'énergie (`Energie(i64)`)**.
6. Soumet automatiquement en fin de session les meilleures lignées évoluées (`generation ≥ 5`) pour **re-vérification indépendante du score `IG`** au Hall of Fame.

---

## 2. Mesurer le score officiel `IG (0 → 10 000+)` d'un génome ou d'un run

```powershell
# Sur un génome unique
genofauna-lab score --genome genomes/champion-palier1-14e.json

# Sur un dossier complet d'archipel
genofauna-lab score --config config/etape14e-stereo.toml --dossier target/mon-run --sortie rapport-ig.json
```

---

## 3. Héberger le relais public sécurisé à `0 €/mois` (GCP Always Free + Caddy HTTPS)

Un relais ne fait pas tourner d'évolution continue : il gère les files de migrants, les `96` parcelles, la persistance atomique, le tableau de bord Web (`GET /`) et la vérification ponctuelle des records. Une simple VM **`e2-micro` Always Free** (zone `us-central1-a`, disque standard `10 Go`) suffit largement pour **`0 €/mois`**.

### En local / LAN (test immédiat)
```powershell
genofauna-lab grille-relais --ecoute 0.0.0.0:7878 --public --etat-dir target/relais-etat
```
Ouvrez ensuite **`http://127.0.0.1:7878/`** dans votre navigateur pour voir la **Grande Jauge `IG`**, le **radar 6 axes SVG**, la **grille des 96 parcelles** et le **Hall of Fame vérifié**.

### Sur GCP Always Free (`0 €/mois`) avec HTTPS automatique
1. Pointez un enregistrement DNS `A` (ex. `grille.genofauna.org`) vers l'IP de votre VM.
2. Lancez le script prêt à l'emploi :
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\grille\deployer-relais-public-gcp.ps1 `
     -ProjectId genofauna -Domaine grille.genofauna.org
   ```
3. Copiez le binaire Linux `genofauna-lab` + `config/` + `genomes/` dans `/opt/genofauna` et activez le service `systemd` (`sudo systemctl enable --now genofauna-relais`). Caddy ([`scripts/grille/Caddyfile`](../scripts/grille/Caddyfile)) provisionne automatiquement le certificat TLS Let's Encrypt.

---

## 4. Sécurité & Anti-triche intégrés (protocole v2)

| Protection | Comportement du relais (`grille-relais --public`) |
|---|---|
| **Version de protocole** | Rejet **`426 Upgrade Required`** pour tout client obsolète (`version != 2`). |
| **Authentification** | Rejet **`401 Unauthorized`** sans jeton `Bearer` valide (jetons stockés uniquement sous forme d'empreinte salée). |
| **Anti-spam** | Limitation par fenêtre glissante (`--max-req-par-min`), rejet **`429 Too Many Requests`**. |
| **Anti-bloat & quarantaine** | Rejet **`400`** si génome invalide ou `> 1 024` câbles / `> 128` cachés ; débit de migrants progressif selon la réputation du nœud (`2 → 8 → 32`). |
| **Anti-triche Hall of Fame** | Rejet immédiat des génomes faits main (`generation < 5`) + **re-calcul déterministe indépendant du score `IG` côté serveur** (le score déclaré par le client n'est jamais cru). |
| **Persistance** | Écriture atomique `.tmp → rename` dans `--etat-dir` (`etat-relais.json`, `parcelles-96.json`, `hall-of-fame.json`, `jetons.json`, `records/`). |
