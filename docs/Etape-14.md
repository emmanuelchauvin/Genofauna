# Étape 14 — Évolution ouverte SOTA, objectif « Palier 1 » & mode Grille

**Statut :** ✅ **Validée intégralement** (**14a ✅**, **14b ✅**, **14c ✅**, **14d ✅**, **14e audition stéréo ✅** + **Méga-Run GCP `640,7 h` ✅** + **Palier 1 atteint par 100 % pure évolution ✅** : [`genomes/champion-palier1-14e.json`](../genomes/champion-palier1-14e.json) bat l'étalon `×5,92` en survie avec `CIC = 1,006 bit`, `diff A/B = 98,8 pts` et `dir B = −0,093`) — preuves complètes consignées dans [`docs/PREUVES-ETAPE-14.md`](PREUVES-ETAPE-14.md).

L'étape 14 a trois objectifs indissociables, tous **strictement agnostiques** (aucun comportement ni sémantique vocale scripté) et **100 % opt-in** (empreintes historiques des étapes 1 à 13 strictement inchangées par défaut) :
1. **Franchir les vallées combinatoires** identifiées à l'Étape 13 (`docs/PREUVES-ETAPE-13.md` §6) grâce à des mutations structurelles **modulaires et bilatéralement symétriques**, afin d'atteindre le **Palier 1** par pure évolution.
2. **Passer à l'échelle en mode Grille distribué multi-PC** (relais HTTP+JSON léger + repli par dossier partagé) et en **méta-évolution POET multi-îlots** en boucle ouverte.
3. **Apporter des preuves académiques SOTA d'open-endedness** : activité évolutive de **Bedau**, tournois inter-époques (`≥ 100 h`), ablation multi-graines (`N ≥ 5`) et dépassement de `genomes/etalon-palier1.json` sur les deux tableaux (survie écologique **et** communication causale).

---

## Découpage en quatre sous-étapes

### 14a — Mutations modulaires & symétriques, Activité de Bedau & Épreuve Palier 1

#### 1. Mutations structurelles agnostiques (`config.rs`, `mutation.rs`)
Deux opérateurs supplémentaires dans `[evolution]`, **inactifs par défaut** (`0.0`, zéro tirage aléatoire consommé lorsque nuls → empreintes `1–13` bit à bit identiques) :

- **Symétrie bilatérale de circuit (`proba_symetriser_circuit`)** :
  - Exploitant la symétrie gauche/droite intrinsèque du corps (`Cote::Gauche ↔ Cote::Droite`), sélectionne un neurone caché (ou un câble asymétrique) et génère son **jumeau miroir** :
    - `Entree { paire, cote, canal }` ↔ `Entree { paire, cote.oppose(), canal }` ;
    - `Sortie { cote }` ↔ `Sortie { cote.oppose() }` ;
    - `Interne { etat }` directionnel (`CapNid`, `CapSignal`) → même entrée mais **signe du poids inversé** (`-w`), car un angle relatif positif à gauche correspond à un angle négatif à droite ;
    - `Interne { etat }` scalaire (`Faim`, `Peur`, `Fatigue`, `Transport`, `AbriNid`, `EcouteA`, `EcouteB`) et sorties scalaires (`Cri`, `Niche`, `SignalA`, `SignalB`) → poids conservé (`+w`).
  - Les câbles existants ne sont pas écrasés ; seuls les câbles miroirs absents (et sans cycle hors CTRNN) sont ajoutés, avec une légère perturbation optionnelle (`±0,05`).
  - **Strictement agnostique** : l'opérateur ignore ce que font les signaux ; il facilite simplement la symétrie gauche/droite, aussi bien pour la vision, la fuite, la navigation vers un nid que pour les canaux vocaux.

- **Duplication de module neuronal (`proba_dupliquer_module`)** :
  - Inspirée de la duplication génique biologique (*gene duplication & divergence*) : choisit un neurone caché actif `h` (possédant au moins un câble entrant et un câble sortant), crée un nouveau neurone caché `h'` de même `biais` et `tau`, et copie ses câbles entrants et sortants avec un léger bruit gaussien (`σ = 0,15`) pour permettre la spécialisation progressive (ex. dupliquer un détecteur sur `EcouteA` puis diverger vers `EcouteB`, ou dupliquer un module de chasse/fuite).
  - Un garde-fou (`MAX_NEURONES_CACHES_MODULAIRE = 64`) évite tout *bloat* explosif en l'absence de sélection.

#### 2. Activité évolutive de Bedau (`telemetrie.rs`, `monde.rs`, `archipel.rs`)
Métrique académique de référence (*Bedau et al., 1998*, *Classification of Long-Term Evolutionary Dynamics*) en **100 % lecture seule** (hors empreinte, zéro impact sur la simulation) :

- Suivi passif (`SuiviBedau`) par composante évolutive (ici, chaque **espèce biologique** active `espece_id > 0`, ou à défaut chaque lignée fondatrice `fondateur`) à chaque relevé périodique :
  - **Activité cumulée `A_tot(t)`** : somme des âges d'activité `a_i(t)` (nombre de périodes de présence) de toutes les composantes vivantes à l'instant `t` ;
  - **Activité moyenne `A_moy(t) = A_tot(t) / D(t)`** : persistance moyenne des composantes actives ;
  - **Nouvelle activité `A_nouv(t)`** : nombre de nouvelles composantes adaptatives qui franchissent le seuil d'activité (persistance confirmée `a_i == seuil`, ex. `3` relevés consécutifs) dans la fenêtre courante ;
  - **Diversité `D(t)`** : nombre de composantes actives à l'instant `t`.
- Exposées dans `stats.csv` d'archipel (`bedau_activite_tot`, `bedau_activite_moy`, `bedau_nouvelle_activite`).

#### 3. Épreuve automatisée « Palier 1 » (`genofauna-lab palier1`)
Nouvelle commande `genofauna-lab palier1` permettant de juger objectivement toute population (ou archipel) face à l'étalon `genomes/etalon-palier1.json` sur les critères exacts de `docs/ROADMAP.md` :
1. **Survie écologique** : comparaison de la meilleure proie évoluée contre `genomes/etalon-palier1.json` face au prédateur de référence (`fuite`, multi-graines) ;
2. **Richesse communicationnelle causale** (via `playback`) :
   - `CIC causal ≥ 0,30 bit` dans au moins un biome ;
   - **Différenciation causale `SigA` vs `SigB`** prouvée (écart significatif de taux de répondants ou de vecteur de réponse entre `SigA` et `SigB`) ;
   - **Effet directionnel net via `CapSignal`** (`|Δatt_gauche + Δatt_droite| / 2 ≥ 0,03` cohérent entre gauche et droite sur au moins un canal).
3. **Verdict clair** (`PALIER 1 ATTEINT` / `EN COURS`) et export JSON récapitulatif.

---

### 14b — Mode Grille distribué (multi-PC / multi-nœuds)

- **Transport hybride** :
  - **Mode principal (LAN / Internet)** : relais **HTTP+JSON léger** (`genofauna-lab grille-relais`) gérant les files de migrants (`CreatureExportee` JSON) par arête topologique, le registre des nœuds actifs et les métriques agrégées en temps réel.
  - **Mode repli (sans serveur)** : boîtes aux lettres par **dossier partagé** (NAS / Syncthing / partage réseau Windows) avec écriture atomique `.tmp → rename`.
- **Nœud worker (`genofauna-lab grille-noeud`)** : fait tourner un continent ou un ensemble d'îlots en local, pousse/tire périodiquement les migrants asynchrones, maintient un journal déterministe des arrivées et garantit la **conservation exacte de l'énergie (`Energie(i64)`)** à l'échelle de chaque nœud et de la grille globale (rééquilibrage de réservoir comptabilisé).

---

### 14c — Méta-évolution POET ouverte multi-îlots

- Extension de `genofauna-lab meta` en boucle ouverte inspirée de **POET** (*Paired Open-Ended Trailblazer*) :
  - Génération et mutation d'environnements de difficulté écologique croissante (hivers, toxicité, relief, densité de prédateurs, portées) ;
  - Critère minimal de viabilité (*Minimal Criterion*) éliminant les environnements triviaux ou létaux ;
  - **Transfert inter-environnements** périodique des espèces/populations entre îlots compatibles pour franchir les optima locaux.

---

### 14d — Campagne de validation SOTA & Palier 1

- Runs longs (`≥ 100 h` / multi-nœuds en mode Grille) avec mutations modulaires/symétriques + POET ;
- Étude d'ablation multi-graines (`N ≥ 5`) statistiquement significative ;
- Tournois inter-époques (`t_fin` bat `t_début`) ;
- Activité évolutive de Bedau positive soutenue ;
- Validation complète de `genofauna-lab palier1` et rédaction de `docs/PREUVES-ETAPE-14.md`.

---

## Critères de validation de 14a

- `cargo fmt --all` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : **0 avertissement**.
- `cargo test --workspace` : **100 % au vert**, incluant :
  - tests dédiés aux mutations symétriques (miroir exact `Gauche ↔ Droite` et inversion de signe sur `CapSignal`/`CapNid`) et modulaires (duplication + divergence + validité `Genome::valider()` + déterminisme) ;
  - garantie stricte que lorsque `proba_symetriser_circuit == 0.0` et `proba_dupliquer_module == 0.0`, aucun tirage aléatoire n'est consommé (empreintes historiques `1–13` strictement inchangées) ;
  - tests unitaires de `SuiviBedau` (activité cumulée, moyenne, nouvelle activité adaptative, zéro impact empreinte) ;
  - test de fumée de `genofauna-lab palier1` (vérifiant que `genomes/etalon-palier1.json` atteint bien le seuil communicationnel `CIC ≥ 0,30 bit`, différenciation `SigA/SigB` et directionnalité `CapSignal`).
