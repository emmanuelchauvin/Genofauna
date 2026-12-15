# Étape 10 — Évolution profonde, complexité des organismes & intelligence croissante

**Statut :** En cours (10a en implémentation).

L'étape 9 a stabilisé une planète 3D complète (terre, eau, air, 96 îlots, rendu PBR/URP). L'étape 10 concentre les efforts sur la **profondeur biologique et cognitive** dans `genofauna-core` : faire émerger de vraies espèces, des cerveaux plus complexes et des comportements intelligents sans casser les empreintes historiques des étapes 1 à 9b.

Toutes les nouvelles règles sont **inactives par défaut** (`actif = false` dans leurs sections TOML dédiées).

---

## Découpage en 3 sous-étapes

### 10a — Reproduction sexuée, croisement NEAT & spéciation réelle *(en cours)*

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

### 10b — Neuromodulation émotionnelle, camouflage/embuscade & apprentissage social *(à venir)*

- **Neuromodulation CTRNN** : `peur`, `faim` et `fatigue` modulent dynamiquement le gain/réactivité des neurones cachés (adrénaline en fuite, vigilance en chasse, économie au repos).
- **Camouflage & embuscade** : gène `camouflage ∈ [0 ; 1]` réduisant la portée de détection par les yeux adverses quand la créature reste immobile ou lente, ouvrant la voie aux prédateurs à l'affût et aux proies mimétiques.
- **Apprentissage social DeltaNet** : observer un allié proche manger un fruit bénéfique ou toxique met à jour faiblement sa propre mémoire associative (transmission culturelle locale).

### 10c — Olfaction / traces odorantes, venin & micro-faune *(à venir)*

- **Traces olfactives** sur grille basse résolution : pistes de proies, charognes et marquage territorial détectables même derrière un obstacle ou de nuit.
- **Venin** (`Genome::venin`) : arme alternative à la force brute pour les petits prédateurs et défense des proies.
- **Micro-faune légère** : essaims d'insectes/plancton enrichissant la base trophique des oiseaux et poissons.

---

## Critères de démonstration (10a)

1. `cargo test --workspace` vert avec tests unitaires dédiés à `reproduction.rs` (symétrie, séparation d'espèces, validité NEAT, déterminisme) et à `monde.rs` (conservation exacte de l'énergie en reproduction sexuée, incompatibilité reproductive entre espèces, émergence d'espèces distinctes).
2. Aucune régression d'empreinte sur les étapes 1 à 9b (`[reproduction] actif = false` par défaut).
3. Mode couleur `Coul: Espèce` et compteurs d'espèces opérationnels dans Unity 6.7, vérifiés par un test EditMode dédié.
