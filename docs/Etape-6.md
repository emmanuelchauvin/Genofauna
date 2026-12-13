# Genofauna — Étape 6 : Continent `2 × 2` & migrations (local)

Version : 13 décembre 2026
Prérequis : étape 5c close (`docs/PREUVES-ETAPE-5c.md` §3.14 : coexistence **8/8 sur 40 h**, 0 réensemencement, 0 omnivore, cerveaux équilibrés).

## 1. Objectif

Passer d'un monde isolé à un **continent local de 4 îlots (`2 × 2`)** aux biomes distincts, reliés par des migrations strictement locales (*Stepping-Stone*) entre îlots adjacents.

Trois buts mesurables :
1. **Spéciation / différenciation par biome** : sans brassage permanent avec un seul grand réservoir homogène, observer des différences mesurables entre îlots (tailles en zone froide, agilité dans les fourrés, sobriété en zone aride).
2. **Migrations physiques hybrides sans code mort** : valider dès le `2 × 2` les deux types de frontières :
   - **bords ouverts** (flux intra-continental fluide sur toute la longueur du bord) ;
   - **passages localisés cycliques** (pont de glace, col saisonnier : segment ouvert périodiquement, débit plafonné, *cooldown* individuel anti ping-pong).
3. **Format d'export autonome & import manuel** : une créature sérialisée en JSON léger (`CreatureExportee`, version 1) sert à la fois au transit dans les files d'attente entre îlots et à l'import/export manuel de bestiaires — préparant sans réécriture le futur serveur central (étape 9) et les états internes (étape 7).

## 2. Topologie (agnostique de la 3D)

Chaque îlot possède **4 bords** (`Nord`, `Sud`, `Est`, `Ouest`). Une frontière relie un bord d'un îlot source à `(ilot_destination, bord_arrivee, inverser)`.

Cette simple table d'arêtes couvre :
- un continent `2 × 2` plat en V1 (étape 6) ;
- une planète complète *Cubed Sphere* à 6 faces à l'étape 9 (y compris les rotations de 90° aux arêtes du cube grâce à `bord_arrivee` et `inverser`).

## 3. Modes de frontières et anti ping-pong

Chaque liaison entre deux îlots adjacents est de l'un des deux modes :

- **`Ouverte`** : toute la longueur `[0 ; 1]` du bord est franchissable. Soumise au *cooldown* individuel et à un `debit_max` optionnel par fenêtre de synchronisation.
- **`PassageCyclique`** :
  - segment actif `[centre − demi_largeur ; centre + demi_largeur]` le long du bord (coordonnées normalisées dans `[0 ; 1]`) ;
  - ouvert quand `((temps + phase) mod periode) < duree_ouverture` ;
  - au plus `debit_max` passages par cycle d'ouverture (0 = illimité).

**Détection du franchissement :** une créature vivante dont `cooldown_migration == 0`, qui touche le bord actif dans le segment ouvert et dont le déplacement/orientation pointe vers l'extérieur, est extraite et placée dans la **file d'attente (`FilePassage`)** de l'îlot destinataire avec `cooldown_migration = cooldown_pas`.

## 4. Conservation de l'énergie

Arbitrage acté le 13 décembre 2026 (`docs/ROADMAP.md` §2) :

- **Migrations naturelles (entre îlots d'un archipel) :** la créature **emporte réellement son énergie** (`energie + energie_corps`). L'invariant de conservation exacte s'applique au niveau du **continent** :
  `Σ energie_totale_exacte(îlots) + Σ energie(files_de_passage) == Σ energie_totale_max(îlots)`.
  Si l'îlot destinataire est à son plafond `population_max`, le migrant patiente dans sa `FilePassage` (son énergie reste comptée dans la file).
- **Import manuel (depuis un fichier JSON) :** l'énergie de la créature importée est prélevée dans le **`reservoir` tampon** de l'îlot d'accueil (refusé proprement si le réservoir ne suffit pas, afin de ne jamais affamer les résidents).

## 5. Sérialisation autonome (`CreatureExportee`, version 1)

Format JSON versionné et extensible (`crates/genofauna-core/src/export.rs`) :
- `version` (`1`), `genome` (`Genome`), `ilot_origine` (nom), `fondateur`, `generation`, `age`,
- `energie_milliemes`, `energie_corps_milliemes`, `orientation`, `vitesse`, `cooldown_migration`,
- `etats_internes: Option<Vec<f32>>` (champ optionnel réservé pour l'étape 7).

## 6. Continent `2 × 2` de démonstration (`config/archipel-2x2.toml`)

Quatre îlots de `150 × 150` (même densité que `climat-grand-equilibre.toml`, population initiale 225 par îlot) :

| Position | Îlot | Biome | Particularités |
| --- | --- | --- | --- |
| Sud-Ouest `(0, 0)` | `savane` | Plaine ouverte, tempérée | Référence sans obstacle, nourriture standard |
| Sud-Est `(1, 0)` | `foret` | Forêt dense | 4 fourrés (`[[fourres]]`, refuges des petits) |
| Nord-Ouest `(0, 1)` | `polaire` | Zone froide | Froid fort (`cout_froid_nord = 1.2`, gradient faible) |
| Nord-Est `(1, 1)` | `aride` | Zone aride | Débit de nourriture réduit (×0,6) |

Frontières (2 ouvertes + 2 passages cycliques) :
- `savane ↔ foret` : **bord ouvert** (Est ↔ Ouest)
- `savane ↔ polaire` : **passage cyclique** — pont de glace (Nord ↔ Sud, ouvert 120 s toutes les 600 s, `debit_max = 10`)
- `foret ↔ aride` : **bord ouvert** (Nord ↔ Sud)
- `polaire ↔ aride` : **passage cyclique** — col saisonnier (Est ↔ Ouest, ouvert 120 s toutes les 600 s, décalé de 300 s, `debit_max = 10`)

## 7. Exécution parallèle et déterminisme

Les îlots avancent par tranches de `pas_synchronisation` pas (ex. 30 pas = 1 s simulée). Entre deux synchronisations, les 4 îlots sont indépendants et peuvent tourner **en parallèle sur 4 cœurs CPU** (`rayon`). À chaque synchronisation, les migrations sont traitées dans l'ordre fixe des îlots (`0..N`) et des créatures (`id` croissant) : **déterminisme strict garanti**.

## 8. Critères de validation et démo

- Tous les tests existants (198 `genofauna-core` + 50 `genofauna-lab`) restent verts et les empreintes de référence des étapes 1–5 sont inchangées.
- Tests unitaires d'étape 6 :
  - aller-retour JSON de `CreatureExportee` ;
  - conservation exacte de l'énergie au niveau du continent avec migrations actives ;
  - respect du *cooldown* anti ping-pong et du débit plafonné sur passage cyclique ;
  - import manuel prélevant dans le `reservoir` tampon (et refus propre si réservoir insuffisant) ;
  - déterminisme strict (séquentiel vs parallèle) d'un archipel `2 × 2`.
- Commande CLI `genofauna-lab archipel` + import/export manuel fonctionnels sur `config/archipel-2x2.toml`.
