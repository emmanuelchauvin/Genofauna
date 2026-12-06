# Genofauna — Preuves de réalisation de l'étape 4 (Visionneuse Unity)

Ce rapport de vérification est destiné à une relecture indépendante. Il se réfère à `docs/Etape-4.md` (§8 « Définition de terminé »).

- **Date des vérifications** : 6 décembre 2026, en soirée (heure de Paris), sur le PC de développement (Windows 11, Intel Core Ultra 7 155H, carte graphique intégrée Intel Arc Graphics).
- **Fraîcheur des sorties** : les sorties de l'atelier et des tests viennent de nouvelles exécutions faites au moment de la rédaction. L'affichage dans Unity a été vérifié par le porteur du projet ; les preuves sont des captures d'écran (§2.6).
- **Dépôt** : https://github.com/emmanuelchauvin/Genofauna (privé), branche `main`. Les commits de l'étape sont listés au §3.1.

## 1. Synthèse

| # | Critère de « terminé » (Etape-4.md §8) | Statut | Preuve |
| --- | --- | --- | --- |
| 1 | Préalable dans un commit séparé : avertissement quand le réservoir ne suffit pas ; passage en LTS noté dans DECISIONS | ✅ | §2.1 |
| 2 | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI | ✅ | §2.2, §2.9 |
| 3 | Les tests Unity en mode édition passent | ✅ (7 sur 7) | §2.5 |
| 4 | `run ... --rejeu target/demo.gfrj` produit un rejeu et `rejeu-verifier` affiche « Rejeu conforme : oui » | ✅ | §2.3 |
| 5 | La scène `Visionneuse` ouvre ce rejeu ; lecture, pause, vitesses, image par image, barre de temps et retour en arrière fonctionnent | ✅ | §2.6 |
| 6 | Le clic sur une créature affiche le panneau d'inspection, le schéma du cerveau, les cônes de vision et la trace | ✅ | §2.6 |
| 7 | Performances et taille du rejeu notées dans DECISIONS | ✅ | §2.7 |
| 8 | Documents mis à jour (FORMAT-REJEU, SPEC, GLOSSAIRE, DECISIONS, README) | ✅ | §3.2 |
| 9 | Rapport de preuves avec captures (vue d'ensemble, créature sélectionnée) et si possible une vidéo | ✅ captures ; pas de vidéo | ce document, §5 |

Un écart à la spécification mérite l'attention du relecteur : le rendu n'utilise pas l'**instanciation** suggérée (§4.2) mais un seul maillage dynamique (§5.1). L'objectif visé, « pas un `GameObject` par entité », est atteint autrement, et les performances sont au rendez-vous (§2.7).

## 2. Preuves

### 2.1 Préalable (commit séparé)

Le commit `5d0c75d` (« Étape 4, préalable : avertissement quand le réservoir ne suffit pas ») précède les autres commits de l'étape ; sa CI est verte. Il ajoute :

- `Monde::nouveau_avec_rapport`, qui renvoie un `RapportDemarrage` : créatures et granules demandées et créées, énergie qui manque dans le budget ;
- l'avertissement de l'atelier, par exemple avec `--creatures 1000` sur `comparaison.toml` :

```
Avertissement : 42 créatures créées sur 1000 demandées, 6 granules créées sur 150 demandées ; il manque 68500.000 d'énergie dans le budget (energie_totale_max)
```

Le passage en Unity 6.3 LTS (6000.3.30f1) était déjà noté dans `docs/DECISIONS.md` et dans l'addendum de `PREUVES-ETAPE-3.md`.

### 2.2 Qualité du code (local)

```
rustc 1.100.1 (20ddd0171 2026-11-25)

> cargo fmt --all --check
fmt OK

> cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)

> cargo test --workspace
     Running unittests src\lib.rs (genofauna-core)
test result: ok. 84 passed; 0 failed; 0 ignored
     Running unittests src\lib.rs (genofauna-ffi)
test result: ok. 4 passed; 0 failed; 0 ignored
     Running unittests src\main.rs (genofauna-lab)
test result: ok. 18 passed; 0 failed; 1 ignored
```

Le test ignoré est le test long de l'étape 3 (`braitenberg_vit_au_moins_deux_fois_plus_longtemps_que_hasard`).

Tests Rust de l'étape 4 (Etape-4.md §5) :

| Test demandé | Test |
| --- | --- |
| Aller-retour sur 1 000 pas | `rejeu::tests::aller_retour_encoder_decoder` : ré-encoder le rejeu décodé redonne les mêmes octets |
| Reconstitution des granules à chaque image | `rejeu::tests::les_evenements_reconstituent_les_granules_et_les_creatures_de_chaque_image` (vérifie aussi les créatures vivantes et le cycle fermé de l'énergie) |
| Cohérence avec la simulation | `rejeu::tests::les_morts_et_les_repas_du_rejeu_egalent_les_statistiques` |
| Fichier tronqué | `rejeu::tests::un_fichier_tronque_reste_lisible_avec_un_avertissement` |
| Version inconnue | `rejeu::tests::une_version_inconnue_est_refusee_clairement` |
| `rejeu-verifier` | `tests::rejeu_verifier_reconnait_un_rejeu_conforme`, `tests::rejeu_verifier_detecte_une_graine_modifiee` (atelier) |

Tests ajoutés en plus :
- le journal ne change pas la simulation : même empreinte, avec ou sans journal ;
- chaque repas est suivi du retrait de sa granule ;
- une image tous les k pas, plus une dernière image au pas final ;
- `run --rejeu` écrit un fichier complet, avec la configuration complète en TOML ;
- un rejeu absent ou invalide donne une erreur claire.

### 2.3 Rejeu de démo et `rejeu-verifier`

```
> genofauna-lab run --config config/comparaison.toml --pas 30000 --rapport 5000 --rejeu target/demo.gfrj
Monde 200 × 200, graine 42, 150 granules, 20 créatures (braitenberg), 0 billes
      pas temps (s) granules én. gran. réservoir créatures én. créa.  mangées  morts  billes   én. cinét.
     5000     166.7      256    2560.0       6.4         9     433.6      189     11       0         0.00
    10000     333.3      285    2850.0       0.2         2     149.8      234     18       0         0.00
    15000     500.0      287    2870.0       0.5         1     129.5      259     19       0         0.00
    19244     641.5      299    2990.0      10.0         0       0.0      261     20       0         0.00

Toutes les créatures sont mortes au pas 19244 : simulation arrêtée.
Pas effectués    : 19244
Empreinte finale : a32f677e7cc06925
Rejeu écrit      : target/demo.gfrj

> genofauna-lab rejeu-verifier target/demo.gfrj
Rejeu            : target/demo.gfrj
Temps réel       : 0.1 s
Empreintes comparées : 66
Rejeu conforme : oui
(code de sortie 0)
```

`rejeu-info target/demo.gfrj` (extrait) :

```
taille_octets : 6160556
version_format : 1
graine : 42
pas_par_image : 1
images : 19245
dernier_pas : 19244
duree_simulee_s : 641.5
creatures_nees : 20
creatures_vivantes_fin : 0
granules_depart : 150
apparitions_granules : 560
retraits_granules : 261
repas : 261
morts : 20
granules_de_carcasse : 40
controles : 65
fin : oui
empreinte_finale : a32f677e7cc06925
```

Les chiffres concordent avec la simulation : 261 granules mangées, 20 morts. Les 40 granules de carcasse correspondent aux 2 granules de 10 que donne chaque corps de 20.

### 2.4 Fichiers abîmés

```
> (fichier coupé à 3 000 000 octets) genofauna-lab rejeu-info target/tronque.gfrj
images : 3197
fin : non
avertissement : fichier tronqué : dernier bloc incomplet ; lisible jusqu'à l'image 3196

> genofauna-lab rejeu-verifier target/tronque.gfrj
Avertissement : fichier tronqué : dernier bloc incomplet ; lisible jusqu'à l'image 3196
Empreintes comparées : 11
Rejeu conforme : oui

> (version du format mise à 2) genofauna-lab rejeu-info target/v2.gfrj
Erreur : rejeu « target/v2.gfrj » illisible : version 2 du format de rejeu non prise en charge (version lue : 1) ; refaites le rejeu avec cet atelier
(code de sortie 1)
```

### 2.5 Tests Unity (mode édition)

Les tests sont lancés en ligne de commande, Unity fermé :

```
"C:\Program Files\Unity\Hub\Editor\6000.3.30f1\Editor\Unity.exe" -batchmode -projectPath unity/GenofaunaViewer -runTests -testPlatform EditMode -testResults target/unity-tests.xml
```

Résultat (`target/unity-tests.xml`) :

```
<test-run ... testcasecount="7" result="Passed" total="7" passed="7" failed="0" inconclusive="0" skipped="0" ...>
```

| Test (`Assets/Tests/EditMode/TestsRejeu.cs`) | Ce qu'il vérifie |
| --- | --- |
| `LeLecteurRetrouveCeQueDitLAtelier` | images, dernier pas, graine, naissances, morts, repas, apparitions, retraits, billes, contrôles, empreinte finale et taille : identiques à `petit.info.txt` (sortie de `rejeu-info`) |
| `LesCreaturesSontDecritesCompletement` | corps (5 organes) et cerveau (2 entrées, 2 sorties, 2 câbles, 2 biais) ; âge et granules mangées recalculés égaux à ceux de l'événement de mort |
| `LesInstantanesDonnentLesMemesGranulesQuUneRelectureComplete` | instantanés toutes les 50 images, 11 moments en avant et en arrière : même ensemble qu'une relecture complète |
| `LesGranulesReconstitueesEgalentLeResumeDeChaqueImage` | nombre et énergie des granules égaux au résumé, à chaque image ; cycle fermé de l'énergie |
| `UneVersionInconnueEstRefusee` | version 2 et signature absente refusées avec un message clair |
| `UnFichierTronqueResteLisibleAvecUnAvertissement` | moitié du fichier : images lues, avertissement « tronqué » |
| `ImageAuPasTrouveLaDerniereImageAtteinte` | recherche d'image et interpolation entre deux images |

Le rejeu de test `Assets/Tests/Donnees/petit.gfrj` est produit à partir de `config/rejeu-test.toml` : 581 pas jusqu'à l'extinction, 5 créatures, 3 billes, 5 morts, 10 granules de carcasse. Lui et `petit.info.txt` sont régénérés par `scripts/generer-rejeu-test.ps1`.

### 2.6 La visionneuse à l'écran

Les captures sont du porteur du projet, prises dans l'éditeur en mode Play, scène `Visionneuse`.

**Créature sélectionnée** (rejeu de démo, 0:29,4).

On voit, de gauche à droite :
- le panneau du fichier : chargé en 0,06 s ;
- la vue d'ensemble : 20 vivantes, courbes de population et d'énergie avec leur curseur ;
- la créature n° 1 au centre : son cône de vision et sa trace ;
- le panneau d'inspection à droite :
  - âge, granules mangées, réserve et énergie du corps ;
  - barres des yeux et des déplaceurs ;
  - schéma du cerveau : câblage croisé œil G → dépl. D, œil D → dépl. G, biais 0,30.

![Créature sélectionnée](preuves-etape-4/creature-selectionnee.png)

**Fin du rejeu de démo** (pas 19 244). Les 20 créatures sont mortes. Il reste 299 granules, dont les carcasses brunes. La population descend par paliers ; l'énergie passe des créatures (bleu) aux granules (vert).

![Fin du rejeu de démo](preuves-etape-4/demo-fin.png)

**Rejeu de perf, 1 000 créatures** (`config/perf-visionneuse.toml`, 0:15,6). On y lit 3 994 granules et 88 images/s.

![Rejeu de perf](preuves-etape-4/perf-1000-creatures.png)

**Rejeu de perf, fin, créature sélectionnée**. La créature voit de la nourriture : œil G à 0,10, œil D à 0,30. Elle tourne donc vers la droite : dépl. G à 0,60, dépl. D à 0,40. Les créatures bien nourries sont bleues. L'affichage tourne à 78 images/s.

![Rejeu de perf, sélection](preuves-etape-4/perf-selection.png)

Le porteur du projet a aussi utilisé :
- les contrôles de lecture : lecture et pause, vitesses ×1 à ×32, barre de temps et clic sur les courbes pour revenir au début ;
- la sélection et la désélection d'une créature ;
- le zoom.

Pendant la mise au point, trois défauts d'affichage ont été vus sur ses captures et corrigés (§5.3).

### 2.7 Performances et taille

| Mesure | Résultat | Objectif |
| --- | --- | --- |
| Taille du rejeu de démo (19 245 images, k = 1) | 6,2 Mo | (estimé < 15 Mo) |
| Chargement du rejeu de démo | 0,05 à 0,06 s | < 5 s |
| Chargement du rejeu de perf (44 Mo, 901 images) | 0,22 à 0,30 s | — |
| Fluidité, 1 000 créatures et 3 994 granules, ×1 | 88 images/s | ≥ 60 |
| Fluidité, 998 créatures et 4 990 granules, après lecture à ×32, une créature sélectionnée | 78 images/s | ≥ 60 |
| Atelier avec rejeu / sans rejeu (`comparaison.toml`) | ≈ 110 000 à 160 000 / 280 000 pas/s | — |

Les mesures sont faites dans l'éditeur, carte graphique Intel Arc intégrée. Elles sont notées dans DECISIONS.md, avec la remarque sur ×32 (§5.2).

### 2.8 Pont Unity

La bibliothèque native et la scène `Main` ne changent pas : le pont FFI n'est pas touché par cette étape. `Main` reste dans le build, en deuxième position, comme test de fumée du plugin. La visionneuse ne dépend pas de la DLL.

### 2.9 Intégration continue GitHub Actions

Les commits `5d0c75d`, `f6612a7` et `695a2ff` ont chacun une CI verte (`gh run watch --exit-status`), avec fmt, clippy et tests sur Windows. La CI ne lance pas Unity : les tests Unity sont lancés localement (§2.5).

## 3. Livrables

### 3.1 Commits de l'étape

| Commit | Contenu |
| --- | --- |
| `5d0c75d` | Préalable : rapport de démarrage et avertissement |
| `f6612a7` | Fichier de rejeu : journal d'événements, module `rejeu`, commandes de l'atelier, FORMAT-REJEU |
| `695a2ff` | Visionneuse Unity, tests en mode édition, scène |
| (ce commit) | Retouches d'affichage après essai à l'écran, mesures, ce rapport |

### 3.2 Fichiers ajoutés ou modifiés

**Cœur (Rust)**
- `crates/genofauna-core/src/evenements.rs` : `Evenement`, `DescriptionCreature`, `OrigineGranule`.
- `crates/genofauna-core/src/rejeu.rs` : en-tête, images, contrôles, fin ; `Enregistreur`, encodeur et décodeur.
- `crates/genofauna-core/src/monde.rs` : journal, `nouveau_journalise` et `prendre_evenements`.
- `config.rs` : `Serialize`.

**Atelier**
- `crates/genofauna-lab/src/main.rs` : `--rejeu`, `--rejeu-pas`, `rejeu-info`, `rejeu-verifier`.

**Configurations et scripts**
- `config/rejeu-test.toml`, `config/perf-visionneuse.toml`.
- `scripts/generer-rejeu-test.ps1`.
- `.gitattributes` : `*.gfrj` en binaire.

**Unity**
- `Assets/Scripts/Genofauna.asmdef`.
- `Assets/Scripts/Visionneuse/` : `LecteurRejeu`, `Rejeu`, `EtatGranules`, `TamponMaillage`, `RenduMonde`, `CameraVisionneuse`, `DessinInterface`, `VisionneuseRejeu`.
- `Assets/Editor/CreerSceneVisionneuse.cs`, et `CreerSceneMain.cs` ajusté.
- `Assets/Scenes/Visionneuse.unity`, `Assets/Materiaux/CouleurSommets.mat`.
- `Assets/Tests/` : asmdef, tests, `petit.gfrj`, `petit.info.txt`.

**Documents**
- `docs/FORMAT-REJEU.md` (nouveau), `docs/SPEC.md`, `docs/GLOSSAIRE.md`, `docs/DECISIONS.md`, `README.md`.
- Ce rapport et `docs/preuves-etape-4/`.

### 3.3 Points de conformité à vérifier dans le code source

- **Aucune entrée-sortie dans le cœur.** `rejeu.rs` ne fait que transformer des octets. L'écriture et la lecture des fichiers sont dans l'atelier (`demarrer_rejeu`, `lire_rejeu`).
- **Aucune dépendance nouvelle dans le cœur.** Seul `Serialize` de serde, déjà autorisée, est ajouté. La conversion en TOML se fait dans l'atelier.
- **Le journal est sans effet sur la simulation.** Un monde ordinaire a `journal: None`. Les événements sont construits dans des fermetures qui ne sont pas appelées sans journal. Un test le vérifie.
- **Unity n'exécute aucune règle.** La visionneuse ne fait que lire, interpoler les positions entre deux images (affichage seulement) et compter des événements.
- **Déterminisme.** Les empreintes de référence de l'étape 3 sont inchangées : `2043db9c87ec6b3b`, `b06978942a04dfcf` et `b91321a70187c2d4`.

## 4. Reproduire les vérifications

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p genofauna-lab --release -- run --config config/comparaison.toml --pas 30000 --rejeu target/demo.gfrj
cargo run -p genofauna-lab --release -- rejeu-info target/demo.gfrj
cargo run -p genofauna-lab --release -- rejeu-verifier target/demo.gfrj
cargo run -p genofauna-lab --release -- run --config config/perf-visionneuse.toml --pas 1800 --rejeu-pas 2 --rejeu target/perf.gfrj
# Unity fermé :
"C:\Program Files\Unity\Hub\Editor\6000.3.30f1\Editor\Unity.exe" -batchmode -projectPath unity/GenofaunaViewer -runTests -testPlatform EditMode -testResults target/unity-tests.xml
# Unity : scène Assets/Scenes/Visionneuse, Play, Ouvrir target/demo.gfrj
```

## 5. Écarts et limites connus

### 5.1 Rendu par maillage dynamique plutôt que par instanciation

Etape-4.md §4.2 suggère `Graphics.RenderMeshInstanced`. Le rendu retenu dessine tout le monde dans un seul maillage coloré par sommet, reconstruit à chaque image (`TamponMaillage`, `RenduMonde`), avec le shader de sprite non éclairé d'URP.

Raisons :
- aucun shader à écrire ;
- compatibilité sûre avec le Renderer 2D d'URP, alors que l'agent de développement ne voyait pas l'écran ;
- toujours aucun `GameObject` par entité.

Avec 1 000 créatures, l'affichage tient 78 à 88 images/s (115 000 sommets). Si une étape future demande beaucoup plus d'entités, l'instanciation reste possible.

### 5.2 Mesure à ×32

Le chiffre à ×32 (78 images/s) a été lu à la fin d'une lecture à ×32 : le rejeu de perf ne dure que 60 s, soit 2 s de lecture. Le maillage est reconstruit à chaque image affichée, quelle que soit la vitesse ; à ×32 s'y ajoute seulement la relecture des événements de 16 images de rejeu par image affichée, ce qui est négligeable. Le compteur n'a pas été lu au milieu d'une lecture à ×32.

### 5.3 Défauts corrigés après essai à l'écran

Ils sont corrigés dans le dernier commit :
- **Interface minuscule** en QHD : l'interface est maintenant mise à l'échelle (référence 720 pixels de haut, touches + et -).
- **Couleurs délavées** : le projet est en espace linéaire ; les couleurs des sommets sont désormais converties.
- **Câbles du schéma du cerveau décalés** : la rotation ne tenait pas compte de l'échelle de l'interface.
- **Texte peu lisible** sur les barres colorées.

### 5.4 Pas de vidéo

Le rapport contient quatre captures, sans vidéo.

### 5.5 Mesures dans l'éditeur

Les performances sont mesurées dans l'éditeur, en mode Play. Aucun exécutable autonome n'a été construit à cette étape ; l'argument `-rejeu chemin` n'a donc pas été essayé en conditions réelles. Il est lu par `Environment.GetCommandLineArgs`.
