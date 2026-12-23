# Étape 12 — Construction de niche physique : stockage, nids & abris (+ saut qualitatif 3D Unity)

**Statut :** ✅ 12a et 12b implémentées et validées sur **24 h simulées** (`docs/PREUVES-ETAPE-12.md`).

L'étape 12 lève le verrou cognitif identifié sur le SOTA (*JaxLife*) : donner à la faune la possibilité de **modifier physiquement son environnement local** (transport de nourriture, caches protégées, nids/abris thermiques et soin parental), afin de stimuler la mémoire spatiale, la planification saisonnière et la profondeur cérébrale.

La fonctionnalité est **100 % opt-in** (`[niche] actif = false` par défaut → empreintes historiques `1–11` strictement inchangées) et conserve l'énergie au millième près (`Energie(i64)`).

---

## Architecture retenue

### 1. Module pur `crates/genofauna-core/src/niche.rs` (`ConfigNiche`, `Nid`)
- **3 nouvelles entrées internes** :
  - `Transport` (`[0 ; 1]`, remplissage de la poche alimentaire `Creature::energie_transportee`),
  - `AbriNid` (`[0 ; 1]`, degré d'abri dans un nid allié),
  - `CapNid` (`[−1 ; +1]`, direction relative gauche/droite vers le nid allié le plus proche dans `portee_repere_nid`).
- **1 nouvelle sortie motrice continue** : `RefNeurone::Niche` (`Creature::action_niche ∈ [0 ; 1]`, biais génétique `Genome::biais_niche`) :
  - `[0,35 ; 0,72)` : **saisir / déposer** une granule dans la poche (avec conservation exacte `Energie(i64)` y compris en migration `CreatureExportee`) ;
  - `≥ 0,72` : **construire / entretenir un nid** en investissant de l'énergie dans `Nid::energie_structure` (qui s'érode lentement en retournant exactement au réservoir).

### 2. Affinage écologique 12b (pression saisonnière réelle & soin parental)
Après un premier run 24 h (12a) à `0/4` en progression MODES (hivers trop doux `0,29` et repère nid trop long `55 u`), l'itération **12b** a introduit :
- **Hivers et nuits mordants** (`amplitude_saison_debit = 0,65`, `froid_nuit = 0,42`, `cout_froid_nord = 1,25`) donnant une vraie valeur de survie aux nids (`reduction_froid_nid = 75 %`, `taux_erosion_nid = 0,045`) et au stockage ;
- **Portée de repère réaliste** (`portee_repere_nid = 18 u`) obligeant la mémoire CTRNN à retrouver son nid hors vue ;
- **Protection des caches au nid (`protection_caches_nid`)** contre le pillage inter-espèces ;
- **Soin parental direct (`soin_juveniles_nid`)** : déposer de la nourriture dans un nid où se trouve un juvénile allié le nourrit directement (avec récompense neuromodulatrice).

### 3. Pont FFI & Saut qualitatif 3D Unity (`Planete3D`)
- Exposition FFI complète (`GfNid`, `gf_archipel_nids_ilot`, champs niche/Hebb sur `GfCreature` et `GfStatIlot`).
- **Saut visuel 3D dans Unity 6.7 LTS** : textures terrain PBR `1024 × 1024`, vent temps réel + berges humides + micro-normales organiques + tone mapping ACES (`Genofauna3D.shader`), biomes distincts (forêt dense, banquise/icebergs polaires, hautes herbes dorées de savane), animations organiques de la faune, nids 3D avec nourriture portée en gueule (`RenduMonde3D.cs`), priorité de clic `Créature > Granule > Décor`, et libellés cerveau `Transp.`/`Abri`/`CapNid`/`Niche`.

---

## Critères de validation & résultats (12b)

- `cargo test --workspace` : **337/337** au vert (`clippy -D warnings` vierge) ; Unity EditMode : **37/37** au vert.
- **Validation 24 h simulées 12b** (`target/run-24h-etape12b-20261222`, voir [`docs/PREUVES-ETAPE-12.md`](PREUVES-ETAPE-12.md)) :
  - **`4/4` îlots en `progression` MODES**, énergie exacte `2 000 000 / 2 000 000` ;
  - **`40/40` nids actifs** sur les 4 biomes, **`3 636` dépôts/soins parentaux**, **`19,8 %` de porteurs** en polaire ;
  - profondeur cérébrale record **`5,49`** (forêt), cachés actifs `+33–37 %` (`10,47–10,68`), `Fruits/(F+T)` record **`65,2 %`** (polaire).
