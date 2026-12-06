# Genofauna — Preuves de réalisation de l'étape 3 (Créature faite à la main)

Ce rapport de vérification est destiné à une relecture indépendante. Il se réfère à `docs/Etape-3.md` (§8 « Définition de terminé »).

- **Date des vérifications** : 6 décembre 2026, entre 20 h 47 et 21 h 00 (heure de Paris), sur le PC de développement (Windows 11, Intel Core Ultra 7 155H).
- **Fraîcheur des sorties** : toutes les sorties ci-dessous viennent de nouvelles exécutions faites au moment de la rédaction. Une seule exception, signalée : l'affichage dans Unity (§2.8), dont la preuve est une capture d'écran.
- **Dépôt** : https://github.com/emmanuelchauvin/Genofauna (privé), branche `main`, commit `a9331f8`. Le dépôt local est identique au dépôt distant (`## main...origin/main`, aucune modification en attente).

## 1. Synthèse

| # | Critère de « terminé » (Etape-3.md §8) | Statut | Preuve |
| --- | --- | --- | --- |
| 1 | Préalables faits dans un commit séparé : énergie en millièmes, retraits groupés, tests de l'étape 2 adaptés | ✅ | §2.1 |
| 2 | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI | ✅ | §2.2 (local), §2.9 (CI) |
| 3 | L'invariant de l'énergie tient exactement à chaque pas sur 100 000 pas, morts et carcasses comprises | ✅ | §2.3 |
| 4 | `genofauna-lab comparer --config config/comparaison.toml --pas 30000 --graines 10` affiche le tableau, et la durée de vie moyenne `braitenberg` est au moins 2 fois celle de `hasard` | ✅ (rapport 3,24), **après ajustement de `comparaison.toml`** | §2.4, §5.2 |
| 5 | `genofauna-lab determinisme` affiche « Déterministe : oui » avec 20 créatures | ✅ | §2.5 |
| 6 | Performances notées dans `docs/DECISIONS.md` | ✅ | §2.7 |
| 7 | Documents mis à jour (SPEC, GLOSSAIRE, DECISIONS, README) | ✅ | §3 |
| 8 | Rapport de preuves `PREUVES-ETAPE-3.md`, au même format que les précédents, avec le tableau de `comparer` | ✅ | ce document |

Tous les critères sont remplis. Deux écarts à la spécification méritent l'attention du relecteur :

- l'ajout de l'**énergie du corps**, nécessaire pour que les carcasses existent (§5.1) ;
- les **valeurs de `config/comparaison.toml`**, enrichies parce que le monde de départ était trop pauvre pour discriminer les cerveaux (§5.2).

Les deux sont notés dans `docs/DECISIONS.md`. Les autres limites connues sont au §5.

## 2. Preuves

### 2.1 Préalables (commit séparé)

Le commit `e5fb5cd` (« Étape 3, préalables : énergie en millièmes, réservoir, retraits groupés ») précède le commit de l'étape (`a9331f8`). Sa CI est verte (§2.9). Il contient :

- **le type `Energie(i64)`** (`crates/genofauna-core/src/energie.rs`), qui compte l'énergie en millièmes. La conversion depuis la configuration décimale est arrondie au millième le plus proche, avec un calcul en `f64`. Les statistiques et le CSV affichent des unités décimales.
- **le réservoir**, qui remplace le « budget restant ». La colonne CSV `budget_restant` devient `reservoir`.
- **les retraits groupés** : une granule retirée est marquée (`retiree`) et sortie aussitôt de la grille ; un seul `retain` compacte le `Vec` en fin de pas.
- **les tests de l'étape 2 adaptés**. Le test du budget vérifie maintenant, à chaque pas, la conservation exacte au millième près. S'y ajoutent les tests `energie::*` et `monde::retraits_groupes_un_seul_compactage_garde_l_ordre`.
- **les nouvelles empreintes de référence**, notées dans DECISIONS.md. La simulation est inchangée : un `run --billes 500` donne exactement les mêmes statistiques qu'à l'étape 2 (énergie cinétique finale 15,03).

### 2.2 Qualité du code (local)

Les outils sont `rustc 1.100.1 (20ddd0171 2026-11-25)` et `cargo 1.100.1`, version imposée par `rust-toolchain.toml`.

```
### cargo fmt --all --check
code de sortie : 0
### cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.17s
code de sortie : 0
### cargo test --workspace
     Running unittests src\lib.rs (genofauna_core)
test result: ok. 75 passed; 0 failed; 0 ignored; … finished in 4.77s
     Running unittests src\lib.rs (genofauna_ffi)
test result: ok. 4 passed; 0 failed; 0 ignored; …
     Running unittests src\main.rs (genofauna_lab)
test result: ok. 13 passed; 0 failed; 1 ignored; …
code de sortie : 0

### cargo test --release -p genofauna-lab -- --ignored
test tests::braitenberg_vit_au_moins_deux_fois_plus_longtemps_que_hasard ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.18s
```

Il y a 92 tests exécutés, plus 1 test long marqué `#[ignore]` et lancé à part, contre 52 à la fin de l'étape 2. Voici les tests ajoutés ou modifiés pendant l'étape 3 :

```
cerveau::braitenberg_croise_les_cables
cerveau::evaluation_biais_plus_somme_ponderee_bornee
cerveau::un_cerveau_vide_ne_commande_rien
config::le_cerveau_se_lit_depuis_un_texte
config::les_creatures_invalides_sont_refusees_avec_un_message_clair
energie::additions_et_soustractions_exactes
energie::arrondi_au_millieme_le_plus_proche
energie::conversion_decimal_vers_milliemes
energie::conversion_milliemes_vers_decimal
energie::somme_et_affichage
monde::au_demarrage_les_creatures_prennent_leur_energie_dans_le_reservoir
monde::bilan_des_creatures
monde::braitenberg_mange_une_granule_devant_a_gauche_en_moins_de_300_pas
monde::commande_droite_plus_forte_la_creature_tourne_a_gauche
monde::commandes_egales_trajectoire_droite
monde::creatures_et_billes_se_heurtent
monde::deux_creatures_ne_mangent_jamais_la_meme_granule
monde::invariant_exact_a_chaque_pas_avec_morts_et_carcasses
monde::l_energie_des_granules_ne_depasse_jamais_le_budget          (adapté : conservation exacte)
monde::le_reliquat_d_une_carcasse_retourne_au_reservoir
monde::les_creatures_hasard_tirent_des_commandes_differentes
monde::meme_graine_meme_empreinte_avec_creatures_et_billes
monde::perception_dans_le_monde_oeil_gauche_et_oeil_droit
monde::retraits_groupes_apres_un_repas_les_vec_restent_tries
monde::retraits_groupes_un_seul_compactage_garde_l_ordre
monde::une_creature_immobile_affamee_meurt_et_laisse_une_carcasse
monde::une_creature_rassasiee_ne_mange_pas
monde::une_granule_dans_la_bouche_est_mangee_et_transfere_exactement_son_energie
organes::le_corps_fixe_est_symetrique
organes::le_deplaceur_droit_fait_tourner_vers_la_gauche
perception::angle_relatif_dans_moins_pi_pi
perception::derriere_ou_hors_de_portee_donne_zero
perception::l_intensite_reste_dans_zero_un_et_la_plus_visible_l_emporte
perception::numerotation_des_entrees
perception::une_granule_devant_a_gauche_est_mieux_vue_par_l_oeil_gauche
genofauna_lab::comparer_cerveaux_donne_une_ligne_par_cerveau
genofauna_lab::comparer_refuse_un_monde_sans_creature
genofauna_lab::l_invariant_de_l_energie_tient_sur_comparaison_toml
genofauna_lab::la_configuration_de_comparaison_se_charge
genofauna_lab::les_options_creatures_et_cerveau_remplacent_la_configuration
genofauna_lab::run_s_arrete_quand_toutes_les_creatures_sont_mortes
genofauna_lab::braitenberg_vit_au_moins_deux_fois_plus_longtemps_que_hasard   (#[ignore])
```

Le tableau suivant met en regard les tests minimum exigés (Etape-3.md §5) et les tests qui les couvrent :

| Test exigé | Test(s) correspondant(s) |
| --- | --- |
| Énergie entière : additions, conversions décimal ↔ millièmes, arrondis | `energie::*` (5 tests, dont un million de transferts de 0,033 sans écart) |
| Invariant exact à chaque pas, 100 000 pas de `comparaison.toml`, braitenberg, au moins une mort et une carcasse | `genofauna_lab::l_invariant_de_l_energie_tient_sur_comparaison_toml` (lit le vrai fichier) ; variante courte avec billes : `monde::invariant_exact_a_chaque_pas_avec_morts_et_carcasses` |
| Perception : granule devant à gauche → œil gauche > œil droit ; derrière ou hors de portée → 0 ; intensité dans [0, 1] | `perception::une_granule_devant_a_gauche_est_mieux_vue_par_l_oeil_gauche`, `derriere_ou_hors_de_portee_donne_zero`, `l_intensite_reste_dans_zero_un_et_la_plus_visible_l_emporte` ; dans le monde : `monde::perception_dans_le_monde_oeil_gauche_et_oeil_droit` |
| Braitenberg : granule à 10 u devant-gauche mangée en moins de 300 pas | `monde::braitenberg_mange_une_granule_devant_a_gauche_en_moins_de_300_pas` (granule à 10 u, angle 0,5 rad) |
| Mouvement : commandes égales → trajectoire droite ; droite > gauche → virage à gauche | `monde::commandes_egales_trajectoire_droite`, `commande_droite_plus_forte_la_creature_tourne_a_gauche` |
| Repas : transfert exact ; pas de repas à `energie_max` ; jamais deux mangeurs | `monde::une_granule_dans_la_bouche_est_mangee_et_transfere_exactement_son_energie` (+10 000 − 20 millièmes, exactement), `une_creature_rassasiee_ne_mange_pas`, `deux_creatures_ne_mangent_jamais_la_meme_granule` (bouches au même point) |
| Dépense et mort : une créature immobile affamée meurt après ≈ `energie_initiale / (cout_base + 2 × cout_oeil)` ; carcasse de `energie_par_granule × k`, reliquat au réservoir | `monde::une_creature_immobile_affamee_meurt_et_laisse_une_carcasse` (vivante au pas 2 499, morte au pas 2 500 = 83,3 s ; 2 granules de carcasse ; réservoir exact), `le_reliquat_d_une_carcasse_retourne_au_reservoir` (énergie du corps 25 → 2 granules + 5 au réservoir) |
| Retraits groupés : `Vec` triés, granules mangées absentes de la grille | `monde::retraits_groupes_apres_un_repas_les_vec_restent_tries`, `retraits_groupes_un_seul_compactage_garde_l_ordre` |
| Déterminisme : même graine, même empreinte après 20 000 pas avec 20 créatures et 100 billes | `monde::meme_graine_meme_empreinte_avec_creatures_et_billes` (et une graine différente donne une empreinte différente) |
| Comparaison sur 10 graines : braitenberg ≥ 2 × hasard (`#[ignore]`) | `genofauna_lab::braitenberg_vit_au_moins_deux_fois_plus_longtemps_que_hasard` |

### 2.3 Invariant de l'énergie

Le test `l_invariant_de_l_energie_tient_sur_comparaison_toml` (`crates/genofauna-lab/src/main.rs`) le vérifie ainsi :

```rust
let config = charger_config(&chemin_comparaison()).unwrap();
assert_eq!(config.creatures.cerveau, TypeCerveau::Braitenberg);
let max = genofauna_core::Energie::depuis_unites(config.energie_totale_max);
let mut monde = Monde::nouveau(config).unwrap();
for _ in 0..100_000 {
    monde.pas();
    assert_eq!(monde.energie_totale_exacte(), max, "pas {}", monde.nombre_de_pas());
}
let s = monde.statistiques();
assert!(s.morts >= 1, "au moins une mort");
assert!(s.granules_de_carcasse >= 1, "au moins une carcasse");
```

`energie_totale_exacte()` ne fait pas confiance aux totaux tenus à jour. Elle recalcule l'énergie en additionnant chaque granule une à une, chaque créature une à une (réserve + corps), puis le réservoir. L'égalité est vérifiée en millièmes entiers, donc sans tolérance.

L'exécution `run` du §2.4 le confirme : dans le CSV, la colonne `energie_totale` vaut 3000 sur toutes les lignes, soit 10 rapports sur 10. Les 20 morts ont produit 40 granules de carcasse, soit 2 par créature (énergie du corps 20 = 2 × 10).

### 2.4 Démo : commande `comparer`

```
### genofauna-lab comparer --config config/comparaison.toml --pas 30000 --graines 10
Comparaison des cerveaux : 20 créatures, graines 1 à 10, 30000 pas au plus (1000 s simulées), 22 fils

cerveau        durée de vie moy. (s)  granules mangées / créature  survivantes à la fin
braitenberg                    161.2                        11.31               1 / 200
hasard                          49.7                         0.47               0 / 200
immobile                        83.7                         0.02               0 / 200

Durée de vie braitenberg / hasard : 3.24 (objectif ≥ 2 : atteint)
Temps réel : 0.2 s
code : 0
```

Les créatures braitenberg vivent **3,24 fois** plus longtemps que les hasard et mangent 24 fois plus. Les hasard vivent même moins longtemps que les immobiles : se déplacer au hasard coûte plus que ce qu'on y gagne. C'est ce qu'on attend d'un monde où la nourriture est rare.

Une deuxième exécution donne un tableau identique. Avec un seul fil (`RAYON_NUM_THREADS=1`), le tableau est identique lui aussi, en 1,0 s au lieu de 0,2 s : le parallélisme ne change pas le résultat.

```
Comparaison des cerveaux : 20 créatures, graines 1 à 10, 30000 pas au plus (1000 s simulées), 1 fils
braitenberg                    161.2                        11.31               1 / 200
hasard                          49.7                         0.47               0 / 200
immobile                        83.7                         0.02               0 / 200
Temps réel : 1.0 s
```

Ce résultat est obtenu avec `config/comparaison.toml` ajusté. Les valeurs de départ d'Etape-3.md donnaient un rapport de 1,58 (voir §5.2).

#### Un monde au fil du temps

`run` sur le monde de comparaison, avec des créatures braitenberg, la graine 42 et le CSV écrit :

```
### genofauna-lab run --config config/comparaison.toml --pas 30000 --rapport 2000 --csv target/stats3.csv
Monde 200 × 200, graine 42, 150 granules, 20 créatures (braitenberg), 0 billes
      pas temps (s) granules én. gran. réservoir créatures én. créa.  mangées  morts  billes   én. cinét.
     2000      66.7      201    2010.0       2.8        18     987.2       97      2       0         0.00
     4000     133.3      233    2330.0       9.0        11     661.0      175      9       0         0.00
     6000     200.0      273    2730.0       6.0         5     264.0      202     15       0         0.00
     8000     266.7      281    2810.0       9.4         2     180.6      223     18       0         0.00
    10000     333.3      285    2850.0       0.2         2     149.8      234     18       0         0.00
    12000     400.0      289    2890.0       8.8         1     101.2      245     19       0         0.00
    14000     466.7      288    2880.0       5.2         1     114.8      254     19       0         0.00
    16000     533.3      288    2880.0       2.7         1     117.3      261     19       0         0.00
    18000     600.0      294    2940.0       2.7         1      57.3      261     19       0         0.00
    19244     641.5      299    2990.0      10.0         0       0.0      261     20       0         0.00

Toutes les créatures sont mortes au pas 19244 : simulation arrêtée.
Pas effectués    : 19244
Temps réel       : 0.065 s
Vitesse          : 295817 pas/s
Empreinte finale : a32f677e7cc06925
CSV écrit        : target/stats3.csv
code : 0
```

La simulation s'arrête d'elle-même à l'extinction, avec un dernier rapport au pas de l'extinction. On voit le cycle fermé :

- l'énergie des créatures (`én. créa.`) retourne au réservoir par les dépenses ;
- le réservoir se vide aussitôt en granules qui repoussent ;
- à la fin, toute l'énergie est dans les granules, sauf le reliquat de 10 resté au réservoir.

Le dernier survivant vit 641 s grâce à la nourriture.

Sur le même monde, l'extinction arrive au pas 2 468 avec le cerveau `hasard` et au pas 3 000 avec `immobile`, contre 19 244 avec `braitenberg`.

#### Messages d'erreur

```
### [creatures] rayon = 0.0, energie_max = 10.0
Erreur : la configuration « …\c-inv.toml » n'est pas utilisable :
- creatures.rayon doit être un nombre strictement positif (valeur actuelle : 0)
- creatures.energie_max doit être au moins égale à creatures.energie_initiale (valeurs actuelles : 10 et 50)
code : 1

### run --cerveau genial
error: invalid value 'genial' for '--cerveau <CERVEAU>': cerveau inconnu « genial » (attendu : braitenberg, hasard ou immobile)
code : 2

### comparer --config config/monde-defaut.toml   (aucune créature)
Erreur : la configuration « config/monde-defaut.toml » ne contient aucune créature (section [creatures], champ nombre)
code : 1
```

### 2.5 Commande `determinisme`

```
### genofauna-lab determinisme --config config/comparaison.toml --pas 100000
Deux mondes identiques (graine 42, 20 créatures, 0 billes), 100000 pas, comparaison tous les 10000 pas…
Déterministe : oui (empreinte finale 2043db9c87ec6b3b)
code : 0

### genofauna-lab determinisme --config config/monde-defaut.toml --pas 100000
Deux mondes identiques (graine 42, 0 créatures, 0 billes), 100000 pas, comparaison tous les 10000 pas…
Déterministe : oui (empreinte finale b06978942a04dfcf)
code : 0
```

L'empreinte couvre maintenant les créatures, avec pour chacune :

- le corps complet ;
- la réserve et l'énergie du corps ;
- l'âge, les compteurs et les dernières commandes ;
- la position dans le flux de son générateur.

Elle couvre aussi les cumuls du monde : naissances, morts, âges, granules mangées et granules de carcasse.

### 2.6 Ce qui a été construit (cœur)

| Module | Rôle |
| --- | --- |
| `energie.rs` | `Energie(i64)` en millièmes |
| `organes.rs` | `TypeOrgane` (œil, déplaceur, bouche), `Organe`, `PlanCorps::fixe` : le corps de §4.2 décrit par des **données** |
| `perception.rs` | `Canal` / `CANAUX` (nourriture), `Oeil::intensite` (maximum de `proximite × alignement`) |
| `cerveau.rs` | `Cerveau` générique (entrées, sorties, câbles, biais ; neurones cachés possibles plus tard), `Cerveau::braitenberg()` |
| `creature.rs` | `Creature`, `Pilote` (`Cerveau` ou `Hasard` ; `immobile` = cerveau sans câble) |
| `monde.rs` | Pas en 13 étapes (Etape-3.md §4.8), repas, dépenses, morts et carcasses, statistiques, `bilan_creatures`, empreinte |
| `config.rs` | `ConfigCreatures` (section `[creatures]`, 13 champs + `energie_corps`), `TypeCerveau`, validation en français |

Les forces et le couple sont calculés de façon générique, à partir de chaque déplaceur : poussée tournée dans le repère du monde, plus produit vectoriel position × poussée. Pour le corps fixe, cela redonne exactement les formules d'Etape-3.md §4.5. Le test `organes::le_deplaceur_droit_fait_tourner_vers_la_gauche` vérifie le signe du couple.

### 2.7 Performances

Les mesures sont faites en compilation release, sur un seul fil, avec le cerveau braitenberg, sur 3 000 pas (100 s simulées). Elles utilisent `config/comparaison.toml` avec `energie_totale_max` porté à 100 000 : avec 3 000, seules 42 créatures peuvent naître (70 d'énergie chacune, voir §5.3).

| Scénario | Mesure du rapport | Valeur notée dans DECISIONS.md |
| --- | --- | --- |
| 20 créatures | 88 612 pas/s | ≈ 75 000 à 97 000 pas/s |
| 200 créatures | 14 870 pas/s | ≈ 14 000 pas/s |
| 1 000 créatures | 2 206 pas/s | ≈ 2 100 pas/s |
| Rappel étape 2 : 500 billes | 33 725 pas/s | ≈ 33 000 pas/s (34 000 à l'étape 2) |
| Rappel étape 2 : 2 000 billes | 6 061 pas/s | (6 400 à l'étape 2) |

Il n'y a pas d'effondrement par rapport à l'étape 2. Avec beaucoup de créatures, le coût dominant est la perception : deux recherches de rayon 15 dans la grille, par créature et par pas.

Une première version des collisions ralentissait le scénario à 500 billes de 30 % (23 000 pas/s). Elle a été corrigée avant le commit, avec des résultats identiques, et c'est noté dans DECISIONS.md.

### 2.8 Pont Unity

Le code de `crates/genofauna-ffi` n'a pas changé depuis l'étape 2 (`git diff 66991f4 HEAD -- crates/genofauna-ffi` est vide). Les 4 tests FFI passent. La DLL recompilée exporte toujours les 5 mêmes fonctions :

```
1    0 000014D0 gf_monde_creer
2    1 000017B0 gf_monde_detruire
3    2 000017E0 gf_monde_nombre_de_pas
4    3 000017F0 gf_monde_pas
5    4 00001950 gf_version
```

La DLL a été recompilée par `scripts/build-unity-plugin.ps1`, Unity fermé, à 20 h 45. La copie dans Unity est identique à la DLL compilée : 209 408 octets, avec la même empreinte SHA-256 :

```
target\release\genofauna_ffi.dll                          116FAA259986B5A5C59DA26892469778EE236A669C48120CB1B01B044FC5E04B
unity\GenofaunaViewer\Assets\Plugins\genofauna_ffi.dll    116FAA259986B5A5C59DA26892469778EE236A669C48120CB1B01B044FC5E04B
```

**Preuve visuelle** : le porteur du projet a pris une capture d'écran en mode Play avec cette DLL (`unity-play-etape-3.png`, fournie séparément). L'onglet Game affiche **`Genofauna 0.1.0`** / **`100 pas`**.

### 2.9 Intégration continue GitHub Actions

Les deux commits de l'étape ont chacun une exécution réussie :

```
a9331f8 | success | 2026-12-06T19:38:31Z | 47692690648 | Étape 3 : créature faite à la main (Braitenberg), cycle fermé de l'énergie
e5fb5cd | success | 2026-12-06T19:24:59Z | 47691305053 | Étape 3, préalables : énergie en millièmes, réservoir, retraits groupés
e09e5d5 | success | 2026-12-06T18:16:11Z | 47684194841 | Étape 2 : rapport de preuves PREUVES-ETAPE-2.md
66991f4 | success | 2026-12-06T16:05:00Z | 47670831114 | Étape 2 : monde 2D minimal (nourriture, physique, collisions, grille)
```

Extrait du journal de la CI pour `a9331f8` (Ubuntu), qui donne les mêmes nombres de tests qu'en local :

```
Run cargo test --workspace  test result: ok. 75 passed; 0 failed; 0 ignored; … finished in 14.45s
Run cargo test --workspace  test result: ok. 4 passed; 0 failed; 0 ignored; …
Run cargo test --workspace  test result: ok. 13 passed; 0 failed; 1 ignored; …
```

Lien : https://github.com/emmanuelchauvin/Genofauna/actions/runs/47692690648 (dépôt privé).

## 3. Livrables

### 3.1 Commits de l'étape

```
a9331f8 2026-12-06 20:38 Étape 3 : créature faite à la main (Braitenberg), cycle fermé de l'énergie
e5fb5cd 2026-12-06 20:24 Étape 3, préalables : énergie en millièmes, réservoir, retraits groupés
```

### 3.2 Fichiers ajoutés ou modifiés

Il y a 106 fichiers suivis par git. Depuis `e09e5d5`, 21 fichiers ont changé (+2 821, −191 lignes) :

```
Cargo.toml, Cargo.lock                        rayon dans les dépendances (atelier seulement)
config/monde-defaut.toml                      section [creatures] commentée
config/comparaison.toml                (nouveau) monde de la démo
crates/genofauna-core/src/
  energie.rs (nouveau)   organes.rs (nouveau)   perception.rs (nouveau)
  cerveau.rs (nouveau)   creature.rs (nouveau)
  config.rs   empreinte.rs   entites.rs   lib.rs   monde.rs
crates/genofauna-lab/{Cargo.toml, src/main.rs}
docs/{Etape-3.md (nouveau), SPEC.md, GLOSSAIRE.md, DECISIONS.md}
README.md
```

### 3.3 Points de conformité à vérifier dans le code source

**Architecture du cœur**

- `genofauna-core` dépend toujours uniquement de `serde`, `rand` et `rand_chacha`. `rayon` est une dépendance de l'atelier seulement.
- Une recherche dans `crates/genofauna-core/src` de `HashMap`, `thread_rng`, `rand::rng(`, `std::fs`, `std::io`, `println`, `use rayon` et `rayon::` ne renvoie aucun résultat. Attention : chercher le mot « rayon » seul donne de nombreux faux positifs, car c'est le nom français du rayon d'un cercle.
- Tous les tirages passent par le module `rng` :
  - le générateur du monde sert aux placements et aux carcasses ;
  - chaque créature a son générateur `rng::deriver(graine, id)`, utilisé par le cerveau `hasard`.
- L'ordre de `Monde::pas()` suit Etape-3.md §4.8. Il est rappelé en tête de `monde.rs` et documenté dans `SPEC.md`.

**Documents**

- `docs/SPEC.md` a une section « Étape 3 » : cycle fermé et invariant, énergie du corps, corps, perception, cerveau, mouvement, repas, dépenses et mort, carcasse, ordre du pas en 13 points, empreinte. Les sections de l'étape 2 sont mises à jour (réservoir, retraits groupés).
- `docs/GLOSSAIRE.md` contient les 8 termes exigés : Réservoir, Carcasse, Cerveau de Braitenberg, Canal de perception, Biais, Bouche, Œil, Déplaceur. Les lignes Créature, Organe et Budget d'énergie sont précisées.
- `docs/DECISIONS.md` a 11 nouvelles lignes datées :
  - énergie en millièmes, retraits groupés, empreintes ;
  - énergie du corps, organes en données, collisions sur place ;
  - arrondi des dépenses, valeurs de `comparaison.toml`, `rayon` ;
  - empreintes de l'étape 3, performances.
- `README.md` décrit les options `--creatures` et `--cerveau`, l'arrêt à l'extinction, la commande `comparer` et le test long.

## 4. Reproduire les vérifications

```
git clone https://github.com/emmanuelchauvin/Genofauna && cd Genofauna
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p genofauna-lab -- --ignored
cargo run -p genofauna-lab --release -- comparer --config config/comparaison.toml --pas 30000 --graines 10
cargo run -p genofauna-lab --release -- determinisme --config config/comparaison.toml --pas 100000
cargo run -p genofauna-lab --release -- run --config config/comparaison.toml --pas 30000 --rapport 2000 --csv target/stats3.csv
powershell -ExecutionPolicy Bypass -File scripts/build-unity-plugin.ps1   # Unity fermé
# Unity Hub : ouvrir unity/GenofaunaViewer, scène Main, Play
```

Sur la même machine, l'empreinte attendue est `2043db9c87ec6b3b` pour `determinisme` sur `comparaison.toml`. Le tableau de `comparer` ne dépend pas du nombre de fils.

## 5. Écarts et limites connus

5.1 **Ajout de l'énergie du corps (`creatures.energie_corps`, 20 par défaut).** Etape-3.md fait mourir une créature quand sa réserve tombe à zéro et forme la carcasse avec « l'énergie restante ». Cette énergie serait donc toujours nulle, alors que le test d'invariant exige au moins une carcasse. Le porteur du projet a tranché : le corps immobilise une énergie prise au réservoir à la naissance, jamais dépensée, et rendue en carcasse à la mort. L'invariant compte l'énergie des créatures comme réserve + corps. Une créature coûte donc 70 au réservoir au lieu de 50. Le choix est noté dans DECISIONS.md et SPEC.md.

5.2 **`config/comparaison.toml` est ajusté.** Etape-3.md prévoyait cet ajustement si la démo ne discriminait pas les cerveaux.

| Réglage | Rapport braitenberg / hasard |
| --- | --- |
| Valeurs de départ (50 granules au départ, débit 1) | 1,58 : objectif non atteint, les braitenberg ne mangeaient que 2 granules |
| 100 granules au départ, débit 1 | 1,91 |
| 150 granules au départ, débit 1 | 2,42 |
| **150 granules au départ, débit 3 (retenu)** | **3,24** |

La taille du monde (200 × 200) et l'énergie totale (3 000) sont inchangées. La nourriture reste rare : 199 braitenberg sur 200 meurent avant 1 000 s. Les essais sont notés dans DECISIONS.md, et les valeurs de départ sont rappelées en commentaire dans le fichier.

5.3 **Énergie et nombre de créatures.** Avec `energie_totale_max = 3000`, au plus 42 créatures peuvent naître. Au-delà, `Monde::nouveau` s'arrête quand le réservoir ne suffit plus, sans message. Pour mesurer 200 et 1 000 créatures, l'énergie totale a été portée à 100 000 dans une copie temporaire du fichier (§2.7).

5.4 **Toutes les créatures sont présentes dès le démarrage.** La spécification prévoit une naissance au démarrage seulement ; la reproduction arrive à l'étape 5. Les mondes s'éteignent donc toujours, et `comparer` mesure une durée de vie, pas une population stable.

5.5 **Le cerveau `hasard` tire une nouvelle commande à chaque pas.** C'est conforme à Etape-3.md §4.4. Les commandes changent donc 30 fois par seconde, ce qui revient en pratique à avancer à demi-poussée en tremblant. C'est un témoin prudent : un cerveau aléatoire aux commandes plus lentes pourrait se comporter autrement.

5.6 **Arrondi des dépenses.** La dépense d'un pas est calculée en `f32` puis arrondie au millième. L'arrondi peut atteindre ±0,5 millième par pas, pour une dépense d'environ 20 à 50 millièmes par pas. La durée de vie peut donc s'écarter de 1 à 2 % au plus de la valeur théorique ; ce n'est pas le cas de la créature immobile, dont la dépense vaut exactement 20 millièmes. L'invariant n'est pas touché : ce qui est prélevé à la créature est exactement ce qui est versé au réservoir.

5.7 **Limites des étapes précédentes, toujours vraies :**

- Unity est encore en 6000.6.12f1, pas en LTS, selon la décision du porteur du projet ;
- l'affichage Unity n'est prouvé que visuellement ;
- l'empreinte n'est garantie que sur une même machine ;
- le script du plugin n'existe qu'en version Windows ;
- l'absence de fuite mémoire n'est vérifiée par aucun outil.

## 6. Addendum : passage de Unity en LTS (6 décembre 2026, après le rapport)

La limite « Unity n'est pas en LTS » (§5.7, et rapports des étapes 1 et 2) est levée. Le projet `unity/GenofaunaViewer` a été recréé en **Unity 6000.3.30f1 (6.3 LTS)** avec le modèle Universal 2D. Les scripts ont été restaurés depuis git avec leurs `.meta`, donc avec les mêmes GUID, et la scène `Main` a été régénérée. Constatations dans les fichiers du projet :

| Point | Valeur constatée | Fichier |
| --- | --- | --- |
| Version Unity | `6000.3.30f1 (2fdaaa454674)` | `ProjectSettings/ProjectVersion.txt` |
| Mode de l'éditeur | `m_DefaultBehaviorMode: 1` (2D) | `ProjectSettings/EditorSettings.asset` |
| Pipeline de rendu | URP 17.3.0 | `Packages/manifest.json` |
| Scènes du build | une seule : `Assets/Scenes/Main.unity` (activée) | `ProjectSettings/EditorBuildSettings.asset` |
| Script de la démo | `m_Script` → guid `9d1e146271b594e48a3728ca4ea79bf2` (= `AffichageVersion.cs.meta`), graine 42, 100 pas | `Assets/Scenes/Main.unity` |
| Unity Cloud | `cloudEnabled: 0` | `ProjectSettings/ProjectSettings.asset` |

La DLL de l'étape 3 (SHA-256 `116FAA25…`) a été recopiée par le script. Le porteur du projet a confirmé en mode Play l'affichage « Genofauna 0.1.0 / 100 pas ».
