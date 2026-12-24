# Étape 15 — Socle « Grande Grille Citoyenne » (*Genofauna@Home*) & Échelle `IG (0 → 10 000+)`

**Statut :** ✅ **Validée intégralement (`15a → 15d`)** — preuves complètes dans [`docs/PREUVES-ETAPE-15.md`](PREUVES-ETAPE-15.md) *(370/370 tests Rust, `clippy -D warnings` vierge, `champion-palier1-14e.json` étalonné à **`1 439 IG`**, relais public persistant anti-triche validé sur 3 workers + coupure/redémarrage, paquet worker `2,76 Mo` et kit `0 €/mois` prêts)*.  
Référence : [`docs/ROADMAP.md`](ROADMAP.md) §4–5

---

## 1. Objectif et philosophie

L'Étape 15 transforme le prototype de Mode Grille privé validé à l'Étape 14 (`640,7 h` sur VPC fermé) en une **infrastructure collaborative publique, sécurisée, persistante et anti-triche**, articulée autour de l'**Indice Genofauna (`IG 0 → 10 000+`)** :

1. **Mesurer objectivement chaque avancée** grâce à `genofauna-lab score` (`IG 0 → 10 000+` sur échelle logarithmique en difficulté de type Richter/Elo + radar à 6 axes causaux).
2. **Sécuriser et fiabiliser le relais public** (`grille-relais` v2) pour résister à Internet ouvert (authentification par jeton, persistance disque atomique, *rate-limiting*, validation stricte des migrants, assignation des `96` parcelles planétaires, vérification anti-triche indépendante des records et compatibilité HTTPS).
3. **Permettre à n'importe quel passionné de contribuer en 1 commande** (`genofauna-lab contribuer`) avec limitation de CPU, plages horaires nocturnes et reprise automatique, sans rien avoir à compiler.
4. **Exposer une API publique JSON et un tableau de bord Web live** (jauge mondiale `IG`, radar 6 axes, carte des parcelles, Hall of Fame vérifié), directement consommables ensuite par Unity à l'Étape 16.

**Invariants stricts préservés :**
- `crates/genofauna-core` reste **100 % pur** (zéro I/O, zéro dépendance réseau, empreintes historiques `1–14` strictement inchangées) ;
- **Déterminisme absolu** (`ChaCha8Rng`) permettant la re-vérification indépendante des records ;
- **Conservation exacte de l'énergie (`Energie(i64)`)** sur chaque nœud volontaire, quelles que soient les pannes réseau.

---

## 2. Découpage en quatre sous-étapes (`15a → 15d`)

### 15a — Échelle officielle `IG (0 → 10 000+)` & commande `genofauna-lab score`

**Nouveau module :** `crates/genofauna-lab/src/score.rs` + sous-commande `genofauna-lab score` dans `main.rs`.

#### Formule exacte & verrous anti-triche (Paliers 0 & 1 opérationnels dès aujourd'hui, architecture prête pour P2 → P9)
Chaque évaluation produit un **`RapportScoreIg`** JSON reproductible contenant :
- `version_moteur`, `version_grille`, `empreinte_genome` (hash FNV-1a canonique du génome) ;
- `ig_total` (`u32`, `0 → 10 000+`), `palier_atteint` (`u8`, `0 → 9`), `nom_palier`, `progres_palier_pct` (`f32`) ;
- `radar_6_axes` (`eco`, `adapt`, `comm`, `soc`, `outil`, `cult` normalisés dans `[0 ; 100]` pour le palier en cours) ;
- `detail_epreuves` (survie `fuite`, ablation plasticité en vie `DeltaNet`/`Hebb`, construction de niche, `playback` causal `CIC` / `diff A/B` / `dir` / relais vocal).

**Règles de calcul calibrées :**
1. **Tranche Palier 0 (`0 – 999 IG`)** :
   - **Maîtrise P0 (`0 – 500 pts`)** :
     - Survie écologique `fuite` face au prédateur de référence (`0 – 260 pts`, échelle saturée doucement entre `50 s` et `450 s`) ;
     - Plasticité & adaptation en vie (`0 – 140 pts` : gain de survie/foraging ou niveau fonctionnel `DeltaNet`/`Hebb` + `CTRNN`) ;
     - Construction de niche (`0 – 100 pts` : capacité fonctionnelle câblée & usage mesuré en observation).
   - **Pré-émergence P1 (`0 – 499 pts`)** :
     - Progression continue vers les 4 verrous du Palier 1 (`survie ≥ étalon`, `CIC` de `0 → 0,30 b`, `diff A/B`, `|dir|` de `0 → 0,03`), plafonnée à `499 pts` tant que les 4 verrous ne sont pas tous franchis simultanément.
2. **Tranche Palier 1 (`1 000 – 1 999 IG`)** — *débloquée uniquement si `palier1_atteint == true`* :
   - **Socle acquis** : `1 000 pts` ;
   - **Maîtrise P1 (`+0 à +500 pts`)** :
     - Surperformance écologique (`ratio_survie` de `1,0 → 6,0×` : `0 – 150 pts`) ;
     - Richesse causale `CIC` (`0,30 → 1,20 bit` : `0 – 150 pts`) ;
     - Précision directionnelle bilatérale (`|dir|` de `0,03 → 0,20` : `0 – 100 pts`) ;
     - Relais vocal émergent & plasticité/niche combinées (`0 – 100 pts`).
   - **Pré-émergence P2 (`+0 à +499 pts`)** : `0 pt` tant que les épreuves causales du Palier 2 (mémoire sociale / reconnaissance individuelle) ne sont pas activées (Étape 17).
3. **Verrou anti-triche absolu** : aucun génome ne peut franchir `1 000 × (k + 1)` sans réussir l'épreuve causale officielle `palier(k + 1)` ; le nombre brut de neurones ou de câbles n'accorde **zéro point**.

**Livrable de validation 15a :** étalonnage comparatif automatisé sur nos génomes historiques (`proies-5a.json`, `herbivore-terrestre-10.json`, `etalon-palier1.json`, `champion-palier1-14e.json`) prouvant la stricte cohérence de l'échelle (`Hasard < Braitenberg < 5a < 10c < 13b < champion-palier1-14e`).

---

### 15b — Relais public sécurisé, persistant & anti-triche (`grille-relais` v2)

**Modules :** extension de `crates/genofauna-lab/src/grille.rs` (plus sous-module `crates/genofauna-lab/src/grille_securite.rs` pour garder un code lisible et modulaire).

1. **Protocole v2 versionné (`VERSION_PROTOCOLE_GRILLE = 2`)** :
   - Chaque requête véhicule `version_protocole` et `version_coeur` (`0.1.0`) ; un client incompatible reçoit `426 Upgrade Required` avec message explicite.
2. **Persistance atomique (`--etat-dir <dossier>`)** :
   - Sauvegarde atomique périodique (`.tmp → rename`, toutes les `30 s` et à l'arrêt propre) dans `--etat-dir` :
     - `etat-relais.json` : files de migrants, registre des nœuds & réputation, cumuls mondiaux (`heures_simulees_totales`, `innovations_bedau_totales`, `echanges_totaux`) ;
     - `parcelles-96.json` : attribution dynamique des `96` parcelles de la planète aux nœuds actifs (avec expiration automatique si un nœud se déconnecte > `15 min`, permettant à un autre volontaire de reprendre le flambeau) ;
     - `hall-of-fame.json` + dossier `records/` : meilleurs scores `IG` vérifiés par palier, avec pseudo du découvreur, génome JSON officiel et rapport complet `RapportScoreIg` ;
     - `jetons.json` : jetons de contributeurs (hachés en SHA-256 ou FNV-1a salé ; jamais exposés sur les routes publiques).
3. **Sécurité Internet (sans dépendance serveur lourde)** :
   - Mode `--public` : impose `Authorization: Bearer <jeton>` sur les écritures (`POST /migrants`, `POST /tirer`, `POST /parcelle`, `POST /soumettre-record`), avec inscription contrôlée optionnelle `POST /inscrire` (`pseudo` → délivre un jeton unique) ;
   - **Rate-limiting** par IP et par jeton (fenêtre glissante, réponse `429 Too Many Requests`) ;
   - **Validation & quarantaine des migrants** : rejet `400` sur tout migrant invalide (`Genome::valider()`, plafonds anti-bloat `≤ 1 024` câbles, `≤ 128` neurones cachés, `CreatureExportee::valider()`), et quota progressif selon la **réputation du nœud** (un nœud neuf diffuse au ralenti tant qu'il n'a pas prouvé plusieurs cycles propres avec `energie_exacte == true`).
4. **Vérification anti-triche indépendante des records (`POST /soumettre-record`)** :
   - Structure **`CertificatRecord`** : `pseudo`, `noeud_id`, `parcelle_id`, `genome`, `generation`, `fondateur`, `temps_simule_s`, `config_nom`, `empreinte_parent` / `empreinte_monde` ;
   - **Filtre anti-génome fait main** : rejet immédiat si `generation < 5` (empêche de soumettre un génome bricolé à la main à génération 0 comme `etalon-palier1.json`) ;
   - **Re-calcul déterministe côté relais** : un fil de vérification dédié exécute le moteur `score` officiel en local sur le génome soumis (avec file bornée anti-DoS) ; seul le score **`IG` recalculé par le serveur** fait foi pour entrer au Hall of Fame (jamais le score déclaré par le client).
5. **Transport HTTPS natif** :
   - **Côté serveur** : reverse proxy **Caddy** automatique (Let's Encrypt gratuit, `scripts/grille/Caddyfile` fourni, déployable sur GCP `e2-micro` Always Free à **`0 €/mois`**).
   - **Côté client (`genofauna-lab`)** : ajout d'une seule dépendance pure Rust dans `[workspace.dependencies]` uniquement pour `genofauna-lab` — **`ureq` (avec `rustls`)** — permettant aux nœuds `grille-noeud` et `contribuer` de parler nativement à `https://...` sans dépendre de `curl` ni d'OpenSSL système. *(Alternative zéro-dépendance si souhaité : HTTP pur + tunnel/proxy local, mais `ureq` est indispensable pour un vrai client 1-clic grand public).*

---

### 15c — Client volontaire « Genofauna@Home » (`genofauna-lab contribuer`) & Tableau de bord Web live

1. **Nouvelle commande `genofauna-lab contribuer`** :
   - Pensée pour un contributeur non-technique (une seule commande, ou un raccourci/script) :
     ```text
     genofauna-lab contribuer --relais https://grille.genofauna.org --pseudo Emmanuel --cpu 50 --horaires 23:00-07:00
     ```
   - **Fonctionnement autonome** :
     - S'inscrit automatiquement au premier lancement et mémorise son jeton dans `<dossier>/identite.json` ;
     - Demande une **parcelle disponible (`0..95`)** sur la Planète (`POST /parcelle`) et reçoit la configuration de biome correspondante ;
     - Configure automatiquement le pool de threads CPU selon `--cpu <10..100>` (ex. `50 %` des cœurs disponibles pour rester silencieux et discret) ;
     - Respecte les **plages horaires** (`--horaires HH:MM-HH:MM`) : met en veille propre la simulation hors créneau et reprend exactement au checkpoint à l'ouverture du créneau ;
     - Reprend automatiquement depuis `population-checkpoint.json` en cas de redémarrage du PC ;
     - Évalue périodiquement la meilleure lignée locale et soumet automatiquement un **`CertificatRecord`** au relais si un nouveau record `IG` est battu !
2. **Packaging léger distribuable** :
   - Script `scripts/empaqueter_worker.ps1` générant `target/dist/genofauna-worker-windows.zip` (`genofauna-lab.exe` + configs + lanceur interactif `Contribuer.bat` + `LISEZMOI.txt`, ~5 Mo, zéro Rust à installer).
3. **Tableau de bord Web live & API publique (`GET /`, `GET /api/tableau-de-bord`, `GET /api/hall-of-fame`, `GET /api/records/<id>/genome.json`)** :
   - Page web autonome (HTML/CSS/SVG pur servi par `grille-relais`, auto-rafraîchi) affichant :
     - **La Grande Jauge Mondiale `IG (0 → 10 000)`** avec les 10 Paliers (`0 → 9 : Proto-Humain`), barre de progression lumineuse et prochain verrou ;
     - **Le Radar SVG à 6 axes** du champion mondial en titre ;
     - **La grille visuelle des `96` parcelles planétaires** (actives, libres, biomes) ;
     - **Les compteurs communautaires** (nœuds actifs, heures simulées cumulées, innovations de Bedau, échanges) et le **Hall of Fame vérifié** avec téléchargement direct des génomes JSON (prêts à ouvrir dans Unity !).
   - L'API JSON `GET /api/tableau-de-bord` fige le contrat de données que Unity consommera directement à l'Étape 16.

---

### 15d — Campagne de validation, sécurité & déploiement de référence (`docs/PREUVES-ETAPE-15.md`)

1. **Vérifications Rust** : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (100 % au vert, incluant tests dédiés `score`, persistance relais, sécurité `401`/`400`/`426`/`429`, vérification anti-triche `CertificatRecord`, attribution de parcelles, `contribuer`).
2. **Étalonnage historique officiel `genofauna-lab score`** sur tous nos génomes jalons (`proies-5a` → `champion-palier1-14e`).
3. **Test grandeur nature en local** : `1` relais sécurisé persistant (`--public --etat-dir`) + arrêt/redémarrage mid-run + `3` workers `contribuer` (budgets CPU différenciés) + soumission & validation indépendante d'un record `IG` + inspection du tableau de bord Web / API JSON.
4. **Kit d'hébergement relais public à `0 €/mois`** : `scripts/grille/Caddyfile` + `scripts/grille/deployer-relais-public-gcp.ps1` (GCP `e2-micro` Always Free en `us-central1` avec disque persistant 10 Go Always Free et HTTPS Let's Encrypt automatique) + guide `docs/GUIDE-GRILLE-CITOYENNE.md`.

---

## 3. Critères de validation de l'Étape 15

- [x] `genofauna-lab score` donne un score `IG` déterministe, monotone sur les jalons historiques (`5a < 10c < 13b < champion-palier1-14e`) et refuse de passer `1 000 IG` sans validation causale complète du Palier 1.
- [x] `grille-relais` v2 survit à un redémarrage sans perdre ses files, ses parcelles ni son Hall of Fame, rejette les clients obsolètes (`426`), les jetons invalides (`401`), les génomes hors bornes (`400`), le spam (`429`) et les faux records faits main (`generation < 5`).
- [x] Un record soumis via `POST /soumettre-record` est re-vérifié de façon indépendante côté serveur avant d'apparaître dans le Hall of Fame et sur la jauge `IG`.
- [x] `genofauna-lab contribuer` fonctionne en autonomie complète (inscription, assignation parcelle, limitation CPU, reprise checkpoint, soumission auto de record) et parle nativement `http://` et `https://`.
- [x] Le tableau de bord Web `GET /` et l'API `GET /api/tableau-de-bord` exposent la jauge `IG (0 → 10 000)`, le radar 6 axes, les 96 parcelles et le Hall of Fame.
- [x] `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` : 100 % au vert, énergie exacte `Energie(i64)` conservée sur `100 %` des nœuds.
