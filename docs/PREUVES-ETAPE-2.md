# Genofauna — Preuves de réalisation de l'étape 2 (Monde 2D minimal)

Ce rapport de vérification est destiné à une relecture indépendante. Il se réfère à `docs/Etape-2.md` (§8 « Définition de terminé »).

- **Date des vérifications** : 6 décembre 2026, entre 18 h 40 et 18 h 50 (heure de Paris), sur le PC de développement (Windows 11, Intel Core Ultra 7 155H).
- **Fraîcheur des sorties** : toutes les sorties ci-dessous viennent de nouvelles exécutions faites au moment de la rédaction. Elles n'ont pas été recopiées de sessions antérieures. Une seule exception, signalée : l'affichage dans Unity (§2.7), dont la preuve est une capture d'écran.
- **Dépôt** : https://github.com/emmanuelchauvin/Genofauna (privé), branche `main`, commit `66991f4`. Le dépôt local est identique au dépôt distant (`## main...origin/main`, aucune modification en attente).

## 1. Synthèse

| # | Critère de « terminé » (Etape-2.md §8) | Statut | Preuve |
| --- | --- | --- | --- |
| 1 | Préalables : Unity en version LTS, démo de l'étape 1 toujours fonctionnelle, scène orpheline retirée | ⚠️ partiel : la LTS est **reportée par décision** ; les deux autres points sont faits | §2.7, §5.1 |
| 2 | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI | ✅ | §2.1 (local), §2.8 (CI) |
| 3 | `genofauna-lab run --config config/monde-defaut.toml --pas 100000 --billes 500` affiche des rapports réguliers, la vitesse et l'empreinte finale | ✅ | §2.2 |
| 4 | `genofauna-lab determinisme --config config/monde-defaut.toml --pas 100000` affiche « Déterministe : oui » | ✅ | §2.3 |
| 5 | L'énergie des granules ne dépasse jamais le budget (test dédié) | ✅ | §2.4 |
| 6 | Les mesures de performances des trois scénarios sont notées dans `docs/DECISIONS.md` | ✅ | §2.5 |
| 7 | Documents mis à jour (SPEC, GLOSSAIRE, DECISIONS, README) | ✅ | §3 |
| 8 | Un rapport de preuves `PREUVES-ETAPE-2.md`, au même format que celui de l'étape 1 | ✅ | ce document |

Le critère 1 n'est pas entièrement rempli. Le passage de Unity en LTS a été reporté à la demande du porteur du projet, et la décision est datée dans `docs/DECISIONS.md` (voir §5.1). Les autres écarts et limites connus sont listés au §5. Ils ne remettent pas en cause les critères 2 à 8, mais le relecteur doit les connaître.

## 2. Preuves

### 2.1 Qualité du code (local)

Les outils utilisés sont `rustc 1.100.1 (20ddd0171 2026-11-25)` et `cargo 1.100.1 (3acc79c0c 2026-11-05)`. La version est imposée par `rust-toolchain.toml`.

```
### cargo fmt --all --check
code de sortie : 0
### cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.41s
code de sortie : 0
### cargo test --workspace
     Running unittests src\lib.rs (genofauna_core)
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.50s
     Running unittests src\lib.rs (genofauna_ffi)
test result: ok. 4 passed; 0 failed; …
     Running unittests src\main.rs (genofauna_lab)
test result: ok. 7 passed; 0 failed; …
code de sortie : 0
```

Il y a 52 tests en tout (41 dans le cœur, 4 dans le pont, 7 dans l'atelier), contre 15 à la fin de l'étape 1. Voici la liste complète des tests du cœur :

```
collisions::centres_confondus_separes_sans_nan
collisions::deux_billes_lancees_l_une_vers_l_autre_ne_se_chevauchent_plus_apres_le_choc
collisions::le_plus_leger_est_le_plus_deplace
collisions::sans_chevauchement_rien_ne_change
config::la_configuration_par_defaut_est_valide
config::le_pas_de_temps_par_defaut_vaut_un_trentieme
config::tous_les_problemes_sont_signales_d_un_coup
config::un_monde_trop_petit_est_refuse
config::une_largeur_negative_est_refusee_avec_un_message_clair
empreinte::un_bit_de_difference_change_l_empreinte
empreinte::valeurs_de_reference_fnv1a
geometrie::normaliser_donne_une_norme_de_un
geometrie::normaliser_un_vecteur_nul_donne_zero
geometrie::operations_de_base
geometrie::rotation_et_angle
grille::retirer_puis_vider
grille::une_position_hors_du_monde_est_rangee_au_bord
grille::voisins_identiques_a_une_recherche_brute
monde::budget_plein_pas_de_rafale_ensuite
monde::l_empreinte_change_quand_l_etat_change
monde::l_energie_des_granules_ne_depasse_jamais_le_budget
monde::le_demarrage_pose_les_granules_initiales_dans_la_limite_du_budget
monde::les_billes_bougent_restent_dans_le_monde_et_ne_se_chevauchent_presque_pas
monde::les_granules_ne_se_chevauchent_pas_et_restent_loin_des_murs
monde::les_identifiants_commencent_a_un_et_croissent
monde::meme_graine_meme_empreinte_graines_differentes_empreintes_differentes
monde::mille_pas_donnent_mille
monde::repousse_d_environ_150_granules_en_30_secondes
monde::retirer_granule_rend_l_energie_et_vide_la_grille
monde::un_monde_neuf_n_a_fait_aucun_pas
monde::une_configuration_invalide_est_refusee
physique::les_quatre_murs_sont_respectes
physique::sans_force_un_corps_ralentit_jusqu_a_l_arret
physique::un_corps_qui_heurte_un_mur_reste_dans_le_monde_et_repart_plus_lentement
physique::un_couple_fait_tourner_et_l_orientation_reste_dans_0_2pi
physique::une_force_constante_fait_accelerer_dans_sa_direction
rng::deriver_est_deterministe
rng::graines_differentes_suites_differentes
rng::identifiants_differents_suites_differentes
rng::meme_graine_meme_suite
version::la_version_correspond_au_cargo_toml
```

Les tests de l'atelier et du pont sont les suivants :

```
genofauna_lab : comparer_detecte_le_determinisme_et_la_divergence, la_configuration_par_defaut_se_charge,
                les_options_remplacent_la_configuration, simuler_ecrit_un_rapport_par_intervalle_dans_le_csv,
                un_fichier_absent_donne_une_erreur_claire, un_fichier_invalide_donne_une_erreur_claire,
                une_configuration_invalide_est_refusee_avec_un_message_clair
genofauna_ffi : creer_avancer_detruire, la_graine_est_transmise, la_version_c_correspond_au_coeur,
                les_pointeurs_nuls_sont_ignores
```

Le tableau suivant met en regard les tests minimum exigés (Etape-2.md §5) et les tests qui les couvrent :

| Test exigé | Test(s) correspondant(s) |
| --- | --- |
| `Vec2` : opérations de base, normalisation d'un vecteur nul | `geometrie::operations_de_base`, `normaliser_un_vecteur_nul_donne_zero` (+ 2 autres tests) |
| Configuration par défaut valide ; largeur négative refusée avec un message clair | `config::la_configuration_par_defaut_est_valide`, `une_largeur_negative_est_refusee_avec_un_message_clair` ; côté atelier, `une_configuration_invalide_est_refusee_avec_un_message_clair` |
| Un corps sans force ralentit jusqu'à l'arrêt ; une force constante fait accélérer dans sa direction | `physique::sans_force_un_corps_ralentit_jusqu_a_l_arret`, `une_force_constante_fait_accelerer_dans_sa_direction` |
| Murs : le corps reste dans le monde et repart moins vite, selon `restitution_murs` | `physique::un_corps_qui_heurte_un_mur_reste_dans_le_monde_et_repart_plus_lentement`, `les_quatre_murs_sont_respectes` |
| Collisions : plus de chevauchement après le choc ; la quantité de mouvement ne croît pas | `collisions::deux_billes_lancees_l_une_vers_l_autre_ne_se_chevauchent_plus_apres_le_choc` (compare la quantité de mouvement avant et après) |
| Grille : même ensemble et même ordre qu'une recherche brute sur 1 000 positions | `grille::voisins_identiques_a_une_recherche_brute` : 500 entités de rayons variés, 1 000 requêtes aléatoires dont certaines débordent du monde, égalité stricte des listes ordonnées (`assert_eq!`) |
| Énergie ≤ budget, vérifiée à chaque pas sur 100 000 pas | `monde::l_energie_des_granules_ne_depasse_jamais_le_budget` (voir §2.4) |
| Repousse : environ 150 granules en 30 s à 5 granules/s | `monde::repousse_d_environ_150_granules_en_30_secondes` (900 pas, plage acceptée : 145 à 155) |
| `retirer_granule` : rend l'énergie, libère le budget, retire la granule de la grille | `monde::retirer_granule_rend_l_energie_et_vide_la_grille` |
| Déterminisme : même graine, même empreinte après 10 000 pas avec 200 billes ; graines différentes, empreintes différentes | `monde::meme_graine_meme_empreinte_graines_differentes_empreintes_differentes` (graines 42 et 43) |

### 2.2 L'atelier : `run` avec 500 billes

Le binaire utilisé est celui de release (`target\release\genofauna-lab.exe`) :

```
### genofauna-lab version
genofauna-core 0.1.0

### genofauna-lab run --config config/monde-defaut.toml --pas 100000 --billes 500 --csv target/stats.csv
Monde 200 × 200, graine 42, 200 granules, 500 billes
       pas  temps (s)  granules      énergie budget rest.  billes  én. cinétique
     10000      333.3      1000      10000.0          0.0     500          15.31
     20000      666.7      1000      10000.0          0.0     500          14.89
     30000     1000.0      1000      10000.0          0.0     500          16.41
     40000     1333.3      1000      10000.0          0.0     500          15.74
     50000     1666.7      1000      10000.0          0.0     500          16.33
     60000     2000.0      1000      10000.0          0.0     500          15.95
     70000     2333.3      1000      10000.0          0.0     500          14.52
     80000     2666.7      1000      10000.0          0.0     500          14.93
     90000     3000.0      1000      10000.0          0.0     500          14.87
    100000     3333.3      1000      10000.0          0.0     500          15.03

Pas effectués    : 100000
Temps réel       : 2.884 s
Vitesse          : 34672 pas/s
Empreinte finale : 896a085506b038c8
CSV écrit        : target/stats.csv
code : 0
```

Le fichier CSV contient 11 lignes : l'en-tête et un rapport tous les 10 000 pas.

```
pas,temps_simule,granules,energie_granules,energie_totale,budget_restant,billes,energie_cinetique_billes
10000,333.33301544189453,1000,10000,10000,0,500,15.309267
20000,666.6660308837891,1000,10000,10000,0,500,14.891585
…
100000,3333.3301544189453,1000,10000,10000,0,500,15.031511
```

Lecture des chiffres :

- **Budget plein** : 1 000 granules de 10 d'énergie remplissent exactement le budget de 10 000, et il reste 0.
- **Énergie cinétique stable** (environ 15 pour 500 billes) : la poussée aléatoire et le frottement s'équilibrent.

#### Contrôle des empreintes

Trois exécutions permettent de vérifier que l'empreinte dépend bien de la graine et d'elle seule :

| Exécution (`run --pas 100000 --billes 500`) | Empreinte finale |
| --- | --- |
| Graine 42, première exécution | `896a085506b038c8` |
| Graine 42, deuxième exécution | `896a085506b038c8` (identique) |
| `--graine 7` | `f3482eab7f708c5e` (différente) |

#### Configurations refusées

Une configuration dont les valeurs sont invalides est refusée avec des messages en français. Tous les problèmes sont signalés d'un coup :

```
### largeur = -10.0, restitution_murs = 1.5
Erreur : la configuration « …\gf-invalide.toml » n'est pas utilisable :
- largeur doit être un nombre strictement positif (valeur actuelle : -10)
- restitution_murs doit être comprise entre 0 et 1 (valeur actuelle : 1.5)
code : 1
```

Un champ inconnu est refusé lui aussi, par exemple une faute de frappe dans un nom de champ :

```
### champ_inconnu = 1
Erreur : le fichier de configuration « …\gf-inconnu.toml » est invalide :
TOML parse error at line 1, column 1
unknown field `champ_inconnu`, expected one of `graine`, `largeur`, …, `billes_essai`
code : 1
```

### 2.3 Commande `determinisme`

```
### genofauna-lab determinisme --config config/monde-defaut.toml --pas 100000
Deux mondes identiques (graine 42, 0 billes), 100000 pas, comparaison tous les 10000 pas…
Déterministe : oui (empreinte finale adc60c78e6e025f7)
code : 0

### genofauna-lab determinisme --config config/monde-defaut.toml --pas 100000 --billes 500
Deux mondes identiques (graine 42, 500 billes), 100000 pas, comparaison tous les 10000 pas…
Déterministe : oui (empreinte finale 896a085506b038c8)
code : 0
```

#### Cohérence avec `run`

Avec 500 billes, l'empreinte finale de `determinisme` est identique à celle de `run` (§2.2). Avec 0 bille, elle est identique à celle du scénario de performances (§2.5).

#### Contenu de l'empreinte

L'empreinte couvre :

- le compteur de pas et le prochain identifiant ;
- l'énergie des granules et l'accumulateur de repousse ;
- la position dans le flux du générateur du monde ;
- chaque granule ;
- chaque bille : son corps complet et la position dans le flux de son générateur.

#### Cas de divergence

Le cas « NON » est couvert par le test `comparer_detecte_le_determinisme_et_la_divergence`. Il compare deux mondes de graines différentes (42 et 99) et vérifie le verdict `Divergence { pas: 100, dernier_identique: 0 }`.

Le cas « NON » n'est jamais apparu en conditions réelles, et le message affiché à l'écran n'a pas été capturé pour ce rapport.

### 2.4 Budget d'énergie (test dédié)

`crates/genofauna-core/src/monde.rs`, test `l_energie_des_granules_ne_depasse_jamais_le_budget` :

```rust
let mut m = monde(ConfigMonde::default());
let max = m.config().energie_totale_max;
let mut budget_atteint = false;
for _ in 0..100_000 {
    m.pas();
    let reelle: f32 = m.granules().iter().map(|g| g.energie).sum();
    let stats = m.statistiques();
    assert!(reelle <= max, "énergie {reelle} > budget {max}");
    assert_eq!(stats.energie_granules, reelle, "total tenu à jour");
    assert!(stats.budget_restant >= 0.0);
    budget_atteint |= stats.budget_restant < m.config().energie_par_granule;
}
assert!(budget_atteint, "le test doit couvrir le budget plein");
```

À chaque pas, le test recalcule l'énergie réelle en additionnant les granules, sans se fier au total tenu à jour. Il vérifie que le budget est bien atteint pendant le test : le régime « budget plein » est donc réellement exercé. Deux tests complémentaires :

- `budget_plein_pas_de_rafale_ensuite` vérifie qu'aucune rafale de repousse ne survient après qu'on a libéré du budget ;
- `le_demarrage_pose_les_granules_initiales_dans_la_limite_du_budget` vérifie le démarrage.

### 2.5 Performances

Les mesures sont faites en compilation release, sur un seul fil, avec la configuration par défaut et 100 000 pas, sur un processeur `Intel(R) Core(TM) Ultra 7 155H`.

| Scénario | Mesure du rapport | Valeur notée dans DECISIONS.md | Empreinte finale |
| --- | --- | --- | --- |
| 0 bille | 1 186 075 pas/s (0,084 s) | ≈ 1 196 000 pas/s | `adc60c78e6e025f7` |
| 500 billes | 35 234 pas/s (2,838 s) ; 34 672 pas/s au §2.2 | ≈ 34 000 pas/s | `896a085506b038c8` |
| 2 000 billes | 6 274 pas/s (15,938 s) | ≈ 6 400 pas/s | `630229d254c14f37` |

L'objectif indicatif d'Etape-2.md §6 (au moins 10 000 pas/s avec 500 billes) est atteint avec une marge d'un facteur 3,5. D'une exécution à l'autre, les mesures varient de quelques pour cent. Aucune optimisation n'a été nécessaire, et il n'y a aucun parallélisme dans un monde.

Les mesures sont notées dans `docs/DECISIONS.md` (dernière ligne) :

> 2026-12-06 — Performances étape 2 (release, Intel Core Ultra 7 155H, 16 cœurs, un seul fil, 100 000 pas, configuration par défaut) : 0 bille ≈ 1 196 000 pas/s ; 500 billes ≈ 34 000 pas/s (objectif ≥ 10 000 atteint) ; 2 000 billes ≈ 6 400 pas/s. Aucune optimisation n'a été nécessaire.

### 2.6 Bibliothèque native (pont Unity)

L'interface C n'a pas changé : Etape-2.md §4.12 n'en demandait aucun changement. Les symboles exportés par `genofauna_ffi.dll` (`dumpbin /exports`) sont toujours les 5 mêmes fonctions :

```
1    0 000013A0 gf_monde_creer
2    1 00001650 gf_monde_detruire
3    2 00001680 gf_monde_nombre_de_pas
4    3 00001690 gf_monde_pas
5    4 000017F0 gf_version
```

Les adresses ont changé depuis l'étape 1, puisque le code du monde a grandi.

La DLL copiée dans Unity par le script (`Assets/Plugins/genofauna_ffi.dll`, 181 248 octets, datée de 17 h 02) est identique, octet pour octet, à une recompilation fraîche faite au moment du rapport (`cargo build --release -p genofauna-ffi`) :

```
target\release\genofauna_ffi.dll                          3a4f10dfe769ec860dc2555591212e208ce24508ba9d0a17ab29dde8103b0f13
unity\GenofaunaViewer\Assets\Plugins\genofauna_ffi.dll    3a4f10dfe769ec860dc2555591212e208ce24508ba9d0a17ab29dde8103b0f13
```

Un seul comportement a changé : `gf_monde_creer` renvoie maintenant un pointeur nul si la configuration est refusée. C'est impossible avec la configuration par défaut, qu'utilise le pont.

### 2.7 Préalables et projet Unity

| Point | Valeur constatée | Fichier |
| --- | --- | --- |
| Version Unity | `6000.6.12f1 (ab2f669eaf9f)`, inchangée : **pas de LTS**, report décidé (§5.1) | `ProjectSettings/ProjectVersion.txt` |
| Scènes du build | une seule entrée : `Assets/Scenes/Main.unity` (activée) ; l'entrée orpheline `SampleScene.unity` a disparu | `ProjectSettings/EditorBuildSettings.asset` |
| Scènes présentes | `Main.unity` (+ `.meta`), rien d'autre | `Assets/Scenes/` |

#### Commit des préalables

Les préalables ont fait l'objet d'un commit séparé, comme l'exige Etape-2.md §2 : `700ed1b` (« Étape 2, préalables : scènes du build nettoyées, Unity 6.6 conservé »).

```
docs/DECISIONS.md                                  |   1 +    (report de la LTS)
docs/Etape-2.md                                    | 181 +++  (spécification versionnée)
docs/PREUVES-ETAPE-1.md                            | 294 +++
unity/GenofaunaViewer/Assets/Editor/CreerSceneMain.cs        |  10 +-
unity/GenofaunaViewer/Assets/Scenes/Main.unity                | 110 ++--
unity/GenofaunaViewer/ProjectSettings/EditorBuildSettings.asset |   3 -
```

Le menu `Genofauna > Créer la scène Main` retire désormais de la liste du build toute scène dont le fichier n'existe plus (`File.Exists`). Le problème ne peut donc pas revenir quand on régénère la scène.

#### Démo de l'étape 1 avec la DLL de l'étape 2 (preuve visuelle)

Le porteur du projet a pris une capture d'écran en mode Play, avec la DLL de 17 h 02 décrite au §2.6. Elle est fournie séparément (`unity-play-etape-2.png`). L'onglet Game y affiche **`Genofauna 0.1.0`** / **`100 pas`**.

Le pont fonctionne donc toujours avec le nouveau `Monde`, qui contient maintenant des granules. Comme à l'étape 1, ce point n'a pas été reproduit automatiquement au moment du rapport (voir §5.2).

### 2.8 Intégration continue GitHub Actions

Historique des exécutions (`gh run list`), toutes réussies :

```
66991f4 | main   | success | 2026-12-06T16:05:00Z | Étape 2 : monde 2D minimal (nourriture, physique, collisions, grille)
e185fc2 | main   | success | 2026-12-06T14:08:58Z | CI : passage à actions/checkout v7 (Node.js 24)
6c4dcd9 | main   | success | 2026-12-06T14:06:09Z | Étape 1 : projet Unity GenofaunaViewer relié au cœur Rust
04c3e19 | main   | success | 2026-12-06T13:09:46Z | Étape 1 : structure du projet Genofauna
04c3e19 | master | success | 2026-12-06T13:08:53Z | Étape 1 : structure du projet Genofauna
```

La dernière exécution porte sur le même commit que le dépôt local (`66991f4`) :

```
job rust : success
  success - Run actions/checkout@v7
  success - Run rustup show
  success - Run cargo fmt --all --check
  success - Run cargo clippy --workspace --all-targets -- -D warnings
  success - Run cargo test --workspace
```

Extrait du journal de la CI, qui donne le même nombre de tests qu'en local :

```
test result: ok. 41 passed; 0 failed; … finished in 3.61s
test result: ok. 4 passed; 0 failed; …
test result: ok. 7 passed; 0 failed; …
```

Lien : https://github.com/emmanuelchauvin/Genofauna/actions/runs/47670831114 (dépôt privé).

## 3. Livrables

### 3.1 Commits de l'étape

```
66991f4 2026-12-06 17:04 Étape 2 : monde 2D minimal (nourriture, physique, collisions, grille)
700ed1b 2026-12-06 17:04 Étape 2, préalables : scènes du build nettoyées, Unity 6.6 conservé
```

### 3.2 Fichiers Rust et documents

Il y a 98 fichiers suivis par git, dont les fichiers de réglages générés par Unity, omis ici. Les fichiers ajoutés ou modifiés à l'étape 2 sont marqués « (+) » :

```
config/monde-defaut.toml                      (+) 14 champs commentés
crates/genofauna-core/src/
  collisions.rs  (+)   config.rs  (+)   empreinte.rs  (+)   entites.rs  (+)
  geometrie.rs   (+)   grille.rs  (+)   lib.rs        (+)   monde.rs    (+)
  physique.rs    (+)   rng.rs           version.rs
crates/genofauna-ffi/src/lib.rs               (+) gestion du refus de configuration
crates/genofauna-lab/src/main.rs              (+) options --graine --billes --rapport --csv, commande determinisme
docs/{SPEC.md (+), GLOSSAIRE.md (+), DECISIONS.md (+), Etape-2.md (+), PREUVES-ETAPE-1.md (+)}
README.md                                     (+)
unity/GenofaunaViewer/Assets/Editor/CreerSceneMain.cs (+)
```

### 3.3 Points de conformité à vérifier dans le code source

**Architecture du cœur**

- `genofauna-core` n'a toujours que trois dépendances : `serde`, `rand` et `rand_chacha`. Aucune nouvelle dépendance n'a été ajoutée dans l'espace de travail.
- Une recherche dans `crates/genofauna-core/src` de `HashMap`, `thread_rng`, `rand::rng(`, `std::fs`, `std::io` et `println` ne renvoie aucun résultat. Le cœur reste donc sans entrées-sorties, et tous ses tirages passent par le module `rng`.
- Les entités sont rangées dans des `Vec` triés par identifiant. Les identifiants commencent à 1, car 0 est réservé au générateur du monde.
- Les collisions entre corps passent par la grille (`grille_corps.voisins_dans`), jamais par une double boucle. Seules les paires `(id, autre)` avec `autre > id` sont traitées.
- `Monde::pas()` suit l'ordre d'Etape-2.md §4.9. Cet ordre est rappelé en tête de `monde.rs` et documenté dans `SPEC.md`.

**Documents**

- `docs/SPEC.md` a une section « Étape 2 » remplie : unités et repère, entités, physique, collisions, nourriture et budget, ordre d'un pas, empreinte.
- `docs/GLOSSAIRE.md` contient les 6 termes exigés : Bille d'essai, Corps physique, Grille spatiale, Budget d'énergie, Empreinte, Repousse.
- `docs/DECISIONS.md` contient 9 nouvelles lignes datées : report de la LTS, `Result` et validation, identifiants à partir de 1, `Vec::remove`, `FORCE_BILLES`, repousse, grille, empreinte, performances.
- `README.md` décrit les options de `run` et la commande `determinisme` dans deux tableaux.

## 4. Reproduire les vérifications

```
git clone https://github.com/emmanuelchauvin/Genofauna && cd Genofauna
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p genofauna-lab --release -- run --config config/monde-defaut.toml --pas 100000 --billes 500 --csv target/stats.csv
cargo run -p genofauna-lab --release -- determinisme --config config/monde-defaut.toml --pas 100000
cargo run -p genofauna-lab --release -- determinisme --config config/monde-defaut.toml --pas 100000 --billes 500
cargo run -p genofauna-lab --release -- run --pas 100000 --billes 2000
powershell -ExecutionPolicy Bypass -File scripts/build-unity-plugin.ps1   # Unity fermé
# Unity Hub : ouvrir unity/GenofaunaViewer, scène Main, Play
```

Sur la même machine, les empreintes attendues sont `896a085506b038c8` (500 billes) et `adc60c78e6e025f7` (0 bille). Sur une autre machine, voir §5.4.

## 5. Écarts et limites connus

5.1 **Unity n'est pas passé en LTS (préalable 1 reporté).** C'est une décision du porteur du projet, datée dans `docs/DECISIONS.md` : Unity reste en 6000.6.12f1 pour l'instant, car cette version suffit pour les étapes 1 à 3. Le passage en LTS est à faire au plus tard avant la diffusion (étape 10), et de préférence avant que la visionneuse de l'étape 4 ne grossisse, puisque Unity ne convertit pas un projet vers une version plus ancienne. L'écart 5.2 du rapport de l'étape 1 reste donc ouvert. `Etape-2.md` n'a pas été modifié : sa case reste à cocher.

5.2 **L'affichage Unity n'est toujours prouvé que visuellement.** Comme à l'étape 1, aucun test automatisé ne lance Unity. Plusieurs preuves structurelles appuient la capture d'écran :

- la DLL dans Unity est identique à la recompilation fraîche ;
- l'interface C est inchangée ;
- les tests FFI passent.

5.3 **Le commit des préalables n'a pas sa propre exécution de CI.** `700ed1b` et `66991f4` ont été poussés ensemble, et GitHub Actions n'a testé que le dernier. `700ed1b` ne touche à aucun fichier Rust : les fichiers Rust de `700ed1b` sont identiques à ceux de `e185fc2`, dont la CI est verte.

5.4 **L'empreinte n'est garantie que sur une même machine.** C'est ce que demande Etape-2.md §4.10. Les forces des billes utilisent `cos` et `sin` en `f32`, dont le dernier bit peut varier d'une plateforme ou d'une bibliothèque mathématique à l'autre. La CI (Ubuntu) ne compare pas les empreintes à celles de Windows. Le déterminisme multiplateforme sera un sujet à part si l'on en a besoin.

5.5 **Deux écarts mineurs avec la rédaction d'Etape-2.md §4.7 :**

- La repousse crée une granule quand l'accumulateur atteint 1 (`≥ 1`), et non quand il le dépasse strictement (« tant qu'il dépasse 1 »). Ce choix est documenté dans `SPEC.md`.
- Après 1 + 10 tirages sans place libre, la spécification demande d'« abandonner cette granule pour ce pas ». L'implémentation arrête toute la repousse pour ce pas et plafonne l'accumulateur à 1, comme quand le budget est plein, afin d'éviter une rafale de repousse plus tard. Ce choix est noté dans `DECISIONS.md`.

5.6 **Un choix permis par la spécification : `Vec::remove` plutôt que `swap_remove`.** Le retrait garde l'ordre des identifiants (DECISIONS.md). Il coûte O(n), ce qui est sans conséquence tant que les retraits sont rares. Le choix sera à réévaluer à l'étape 3, quand les créatures mangeront.

5.7 **Collisions résolues en une passe par pas.** Dans une foule dense, une paire séparée peut en pousser une autre, de sorte qu'il peut rester un léger chevauchement jusqu'au pas suivant. C'est pourquoi le test s'appelle `les_billes_bougent_restent_dans_le_monde_et_ne_se_chevauchent_presque_pas`. Le test de la paire isolée, lui, exige l'absence totale de chevauchement.

5.8 **Limites reportées de l'étape 1, toujours vraies :**

- le script du plugin n'existe qu'en version Windows (`.ps1`) ;
- Unity verrouille la DLL, il faut donc le fermer avant de recompiler ;
- l'absence de fuite mémoire n'est vérifiée par aucun outil (Miri, Valgrind) ; elle repose sur la lecture du code (`Box::into_raw` et `Box::from_raw`).
