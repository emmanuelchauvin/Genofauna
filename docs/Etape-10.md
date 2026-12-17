# Étape 10 — Évolution profonde, complexité des organismes & intelligence croissante

**Statut :** 10a, 10b et 10c ✅ implémentés + télémétrie MODES passive & checkpoints périodiques (prêt pour le grand run de validation `PREUVES-ETAPE-10.md`).

L'étape 9 a stabilisé une planète 3D complète (terre, eau, air, 96 îlots, rendu PBR/URP). L'étape 10 concentre les efforts sur la **profondeur biologique et cognitive** dans `genofauna-core` : faire émerger de vraies espèces, des cerveaux plus complexes et des comportements intelligents sans casser les empreintes historiques des étapes 1 à 9b.

Toutes les nouvelles règles sont **inactives par défaut** (`actif = false` dans leurs sections TOML dédiées).

---

## Découpage en 3 sous-étapes

### 10a — Reproduction sexuée, croisement NEAT & spéciation réelle *(✅ implémenté)*

- **Module pur `crates/genofauna-core/src/reproduction.rs`** (`[reproduction]`, inactif par défaut).
- **Distance génétique déterministe** `distance_genetique(a, b, cfg)` combinant :
  - anatomie (rayon, force motrice, mâchoire, paires d'yeux),
  - niche écologique (régime, aquatique, vol, vision nocturne, carapace, plasticité DeltaNet),
  - topologie & poids neuronaux (câbles disjoints et écart moyen de poids sur les câbles homologues `(source, cible)`).
- **Croisement génétique NEAT** `croiser_genomes(parent_a, parent_b, a_plus_fort, rng)` :
  - les gènes homologues sont hérités aléatoirement de l'un ou l'autre parent ;
  - les innovations topologiques (câbles disjoints/excédentaires) sont héritées du parent le plus fort ;
  - les neurones cachés référencés sont fusionnés de façon déterministe (`BTreeMap` / `BTreeSet`), garantissant la validité et l'acyclicité hors mode CTRNN ;
  - les traits continus (corps, écologie, morphologie 3D) sont recombinés puis soumis aux mutations habituelles.
- **Accouplement physique & conservation exacte de l'énergie** :
  - un adulte prêt à se reproduire cherche un partenaire adulte compatible (`distance_genetique <= seuil_speciation`, même tranche d'altitude de vol, réserve suffisante) dans `rayon_accouplement` ;
  - le coût de naissance est partagé exactement (`part_a + part_b == prix` en millièmes entiers `Energie`) : conservation stricte au millième près ;
  - un repli asexué facultatif (`repli_asexue_seuil_pop`, `proba_repli_asexue`) protège les très petits groupes fondateurs isolés contre l'extinction accidentelle.
- **Spéciation émergente (`espece_id: u32`)** :
  - `RegistreEspeces` déterministe dans `Monde` assigne chaque individu à l'espèce compatible la plus proche, ou crée une nouvelle espèce lorsque la dérive génétique dépasse `seuil_speciation` ;
  - les espèces éteintes sont élaguées sans jamais réutiliser leurs identifiants ;
  - exposé via FFI (`GfCreature.espece_id`, `GfStatIlot.nb_especes`) et dans Unity 6.7 (`Coul: Espèce`, compteur `Espèces : N` par biome, `Espèce #id` dans l'inspecteur).

### 10b — Neuromodulation émotionnelle, camouflage/embuscade & apprentissage social *(✅ implémenté)*

- **Module pur `crates/genofauna-core/src/cognition.rs`** (`[cognition]`, inactif par défaut → empreintes `1–10a` strictement inchangées).
- **Neuromodulation CTRNN** (`Cerveau::evaluer_ctrnn_module_avec`) : `peur` (`+45 %`), `faim` (`+25 %`) et `fatigue` (`−35 %`) modulent dynamiquement le gain des neurones cachés (adrénaline en fuite, vigilance en chasse, économie au repos).
- **Camouflage & embuscade** (`Genome::camouflage ∈ [0 ; 1]`) : réduit jusqu'à `75 %` la détection visuelle lorsque la créature est immobile ou lente (`vitesse < 4 u/s`), confère jusqu'à `+60 %` de dégâts de morsure en embuscade, en échange d'un coût métabolique continu et d'une pénalité motrice (`−12 %`).
- **Apprentissage social DeltaNet** (`Monde::propager_apprentissage_social`) : les alliés proches (`<= 16 u`, même classe) qui observent un congénère manger un fruit riche ou une baie toxique mettent à jour leur propre `MemoireDelta` à taux réduit (`40 %`).
- Exposé en FFI (`GfCreature.camouflage`, `GfStatIlot.camouflage_moy`, `DetailCreatureJson.cognition_actif/camouflage`), Unity (`Camouflage` dans l'inspecteur) et configuration `config/archipel-2x2-10b-cognition.toml`.

### 10c — Olfaction / traces odorantes, venin & micro-faune *(✅ implémenté)*

- **Module pur `crates/genofauna-core/src/ecologie.rs`** (`[ecologie]`, inactif par défaut → empreintes `1–10b` strictement inchangées).
- **Traces olfactives (`GrilleOdeurs` `32 × 32`)** : pistes de proies/charognes (canal `0`) et pistes de prédateurs/danger (canal `1`) avec évaporation exponentielle, détectables de nuit et derrière les obstacles.
- **Venin (`Genome::venin ∈ [0 ; 1]`)** : arme offensive (injection d'`empoisonnement` drainant l'énergie vers le réservoir et freinant la fuite) et défense chimique des proies venimeuses (contre-coup sur le mordeur), contre un coût métabolique continu.
- **Micro-faune légère (`Essaim`)** : essaims mobiles d'insectes et de plancton prélevant leur appoint énergétique sur le réservoir (conservation exacte au millième près).
- Exposé en FFI (`GfCreature.venin/empoisonnement`, `GfStatIlot.venin_moy`, `DetailCreatureJson.ecologie_actif/venin/empoisonnement`), Unity (`Venin` dans l'inspecteur) et configuration `config/archipel-2x2-10c-complet.toml`.

### Télémétrie MODES & checkpoints périodiques *(✅ implémenté)*

- **Module pur passif `crates/genofauna-core/src/telemetrie.rs`** : calcule `nb_especes`, `entropie_especes`, `nb_niches`, `entropie_niches`, `lignees_persistantes` (`generation >= 5`), `complexite_effective` et `diversite_morphologique` en lecture seule, écrits dans chaque `stats.csv`.
- **Checkpoints atomiques dans `genofauna-lab`** : sauvegarde automatique de `population-checkpoint.json` et `archive-checkpoint.json` toutes les `6 h` simulées (`.tmp` + renommage atomique) + `flush` régulier des CSV.
- **Script d'analyse automatique `scripts/analyser_run_10.py`** : génère en 1 commande le rapport Markdown complet (bilan par îlot, télémétrie MODES, traits 10a/10b/10c, diagnostic progression/stagnation) et extrait les meilleurs champions vivants de chaque niche (terrestre, carnivore, oiseau, poisson, requin, camouflé, venimeux).

---

## Critères de démonstration (10a)

1. `cargo test --workspace` vert avec tests unitaires dédiés à `reproduction.rs` (symétrie, séparation d'espèces, validité NEAT, déterminisme) et à `monde.rs` (conservation exacte de l'énergie en reproduction sexuée, incompatibilité reproductive entre espèces, émergence d'espèces distinctes).
2. Aucune régression d'empreinte sur les étapes 1 à 9b (`[reproduction] actif = false` par défaut).
3. Mode couleur `Coul: Espèce` et compteurs d'espèces opérationnels dans Unity 6.7, vérifiés par un test EditMode dédié.

### Résultats de validation (10a)

- `cargo test --workspace` : **301/301** (core 241, ffi 7, lab 53) ; `cargo clippy --workspace --all-targets -- -D warnings` vierge.
- Unity 6.7 EditMode : **33/33** (dont `ArchipelNatif10aReproductionSexueeEtSpeciation`).
- Observé dans Unity : `Esp:5` par îlot sur le continent `2 × 2` / Planète 96.

### Périmètre d'activation et limites connues

- La config `archipel-2x2-10c-complet.toml` est chargée par **Continent 2×2** et **Planète 96**, et `planete-6faces-10c-complet.toml` par **Globe 6** (10a + 10b + 10c actifs sur les 3 modes).
- Rendus 3D dédiés dans `RenduMonde3D.cs` : camouflage mimétique au sol à l'arrêt/approche lente, glandes aposématiques venimeuses, halo d'empoisonnement et essaims animés (insectes dorés / plancton cyan).
- Panneau gauche Unity enrichi d'un onglet **`Espèces`** (télémétrie MODES temps réel + carnet cliquable des espèces vivantes).
- Aucun run long (« grand run ») n'a encore mesuré la spéciation sur plusieurs heures simulées : seuls des tests courts la valident. Les seuils (`seuil_speciation = 1,2`, `rayon_accouplement = 12`) sont des valeurs de départ non calibrées.
- Le fichier `docs/PREUVES-ETAPE-10.md` reste à produire après un run long.

### Outils d'inspection (hors 10a)

Les plantes, algues, carcasses et décors végétaux sont cliquables en 3D avec une fiche d'information (commit `0f5c892`, voir `Etape-9.md`).