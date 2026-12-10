# Genofauna — Étape 5c, troisième passage : la croissance des petits (choix C)

Document de cadrage, **validé par le porteur du projet le 10 décembre 2026, avec les valeurs proposées** (les quatre premiers choix du §9). Il fait suite à `docs/PREUVES-ETAPE-5c.md` (§3.7 et §3.8) et ajoute une règle du monde. Aucun génome ne change de version.

## 1. Objectif

Dans les mondes riches (nourriture × 2 ou × 3), les prédateurs tiennent les proies en échec, puis les proies grossissent pour leur échapper. Un carnivore ne mord qu'une proie d'au plus 0,8 fois sa taille (`rapport_taille_max`) :
- avec 0,8, les herbivores montent à un rayon de 1,5 ;
- avec 0,95 (§3.8), ils montent à 2, les carnivores suivent, et la course finit contre la borne du gène (2,5), à l'avantage des proies.

Cette fuite par la taille est possible parce qu'**une créature naît directement à sa taille adulte**. Aucun âge de sa vie n'est vulnérable.

La règle proposée : **chaque petit naît à une fraction de sa taille adulte et grandit pendant un temps fixe.** Les proies peuvent toujours évoluer vers de gros adultes, mais leurs petits restent à portée des prédateurs pendant un moment.

On attend aussi une **force de rappel**, ce qui a manqué à tous les essais (§3.6, §3.7). Quand les prédateurs se raréfient, les proies se multiplient. Il naît alors plus de petits faciles à attraper, donc les gains des prédateurs montent.

## 2. La règle

### 2.1 Taille au cours de la vie

Une créature née d'une reproduction a un rayon qui dépend de son âge `a` (en secondes) :

```
rayon(a) = rayon_adulte × ( f + (1 − f) × min(a / T, 1) )
```

- `rayon_adulte` : le gène `rayon` (inchangé, de 1,0 à 2,5) ;
- `f` : `croissance.fraction_naissance`, la taille de naissance (fraction de la taille adulte) ;
- `T` : `croissance.duree`, le temps pour atteindre la taille adulte, en secondes.

La croissance est linéaire, sans hasard ni énergie : le rayon se calcule à partir de l'âge, à chaque pas, après le vieillissement. Le rayon peut donc descendre sous 1,0 (la borne du gène) pendant la croissance.

Les créatures **de départ** et **réensemencées** naissent adultes, comme aujourd'hui. Seuls les petits issus d'une reproduction sont **juvéniles**.

### 2.2 Ce que la taille actuelle change

| Sur | Effet |
| --- | --- |
| Collisions | Le corps a son rayon actuel. |
| Morsure, côté victime | Un juvénile est mordable si son rayon **actuel** ne dépasse pas `rayon_mordeur × rapport_taille_max`. C'est le cœur de la règle. |
| Morsure, côté mordeur | Un carnivore juvénile ne mord que plus petit que **son rayon actuel** × 0,8. |
| Vue | Les canaux « petite créature » et « danger » comparent déjà les rayons des corps : ils utilisent donc la taille actuelle, sans code nouveau. Une proie voit un jeune carnivore comme inoffensif tant qu'il est petit. |
| Organes | La bouche et les déplaceurs restent au bord du corps actuel (positions mises à l'échelle). Les yeux sont au centre, rien ne change. |
| Masse, coûts, énergie du corps | **Inchangés** : ce sont ceux de l'adulte, dès la naissance (voir le choix 4 du §9). |
| Reproduction | Un juvénile **ne se reproduit pas** : il doit avoir atteint sa taille adulte (âge ≥ `T`), en plus des conditions actuelles (voir le choix 3 du §9). |
| Statistiques de rayon | `rayon_moyen` et les rayons par bande restent ceux du gène (la taille adulte), pour rester comparables aux essais précédents. |

### 2.3 Énergie

L'énergie du corps du petit est payée en entier par le parent à la naissance, comme aujourd'hui. Seule la taille physique grandit, sans échange d'énergie. **Le cycle fermé reste exact sans calcul nouveau.**

Conséquence à garder en tête : un juvénile tué rapporte autant d'énergie de corps qu'un adulte du même génome. C'est un repas plus facile, mais pas plus petit. Si la coexistence apparaît, il faudra vérifier qu'elle ne tient pas seulement à ce « repas gratuit » (choix 4).

### 2.4 Configuration

Nouvelle section du TOML, **sans effet par défaut** :

```toml
[croissance]
fraction_naissance = 1.0   # 1,0 : naissance à la taille adulte (règle d'avant)
duree = 0.0                # secondes pour atteindre la taille adulte
```

- Avec `fraction_naissance = 1.0`, aucun code nouveau ne s'exécute, et les **empreintes de référence restent inchangées**.
- La validation refuse une fraction hors de `]0 ; 1]` et une durée négative, ou nulle avec une fraction sous 1.

## 3. Valeurs proposées pour la démo

**`f` = 0,5** et **`T` = 30 s**.

- Un petit naît à la moitié de sa taille adulte. Un prédateur-amorce (rayon 1,5) mord jusqu'à 1,2 : il peut attraper le nouveau-né de **toute proie dont l'adulte ne dépasse pas 2,4**, c'est-à-dire presque toutes.
- La fenêtre de vulnérabilité diminue quand la proie grossit. Face à un prédateur de 1,5, le petit d'une proie adulte de 1,5 reste mordable 18 s ; celui d'une proie de 2,0, 6 s seulement. Un prédateur plus gros (2,0, qui mord jusqu'à 1,6) garde 18 s sur les petits d'une proie de 2,0.
- 30 s, c'est environ la moitié de la vie médiane d'un carnivore (40 à 80 s selon les essais) : un jeune carnivore devient adulte avant de mourir, en général.

## 4. Mesures

`stats.csv` gagne trois colonnes, après celles des fourrés :
- `juveniles_herbivores` et `juveniles_carnivores` : effectifs vivants encore en croissance ;
- `tuees_juveniles` : créatures tuées alors qu'elles étaient juvéniles (cumul, comme `morts_tuees`).

`scripts/bilan-predateurs.py` ajoute, pour chaque période, la part des carnivores morts avant d'être adultes (à partir de l'âge à la mort, déjà dans `bilans-carnivores.csv`). C'est la mesure du risque n° 1 du §8.

Les courbes gagnent `juveniles-herbivores.svg`, `juveniles-carnivores.svg` et `tuees-juveniles.svg` (part des créatures tuées qui étaient juvéniles, heure par heure). `bilans-carnivores.csv` gagne une colonne `juvenile` (encore juvénile au relevé, donc mort avant la taille adulte).

## 5. Démo (protocole amorcé, critère inchangé)

`config/climat-croissance.toml` = `config/climat-abondance-x2.toml` (§3.7, nourriture × 2, morsure 0,8) plus la section `[croissance]` du §3, **rien d'autre**.

- Protocole du §3.1 : 95 proies-5a, 5 prédateurs-amorces, 8 répliques de 20 h, plancher jusqu'à 8 h.
- Critère de coexistence inchangé : au moins 6 répliques sur 8 avec des carnivores à la fin, sans réensemencement après la 8e heure.
- Comparaison : la survie des carnivores du §3.7 (× 2, médiane 8 min). Calcul : environ 1 h 15.

Ce qu'on veut voir (rapporté, sans seuil) :
- une part importante des proies tuées sont des juvéniles ;
- les gains par seconde des carnivores montent quand ils se raréfient (la force de rappel) ;
- les proies grossissent moins qu'au §3.7, ou grossissent sans échapper aux prédateurs ;
- les carnivores juvéniles ne meurent pas tous de faim avant d'être adultes.

## 6. Rejeu et visionneuse

Le rayon change maintenant pendant la vie. Aujourd'hui, le rejeu ne le donne qu'à la naissance (`docs/FORMAT-REJEU.md`). Unity ne doit pas recalculer la croissance (une règle du monde) : le rayon doit donc venir du rejeu.

- **Format version 4** : chaque créature d'une image gagne `rayon` (f32, rayon actuel), après `orientation`.
- Le lecteur du cœur et celui de la visionneuse (C#) lisent toujours la version 3. Le rayon y est alors celui de la naissance, comme avant (aujourd'hui, le lecteur du cœur refuse toute autre version que la sienne ; il faudra accepter 3 et 4).
- La visionneuse dessine chaque créature à son rayon actuel. Tests en mode batch, Unity fermé.
- Le pont C ne change pas, d'après une première lecture (il n'expose pas le rayon). À confirmer au commit 2.

## 7. Tests

- Rayon d'un nouveau-né : `f × rayon_adulte` ; à `T/2` : milieu ; à `T` et après : rayon adulte.
- Créatures de départ et réensemencées : adultes dès la naissance.
- Un adulte mord un juvénile d'un génome trop gros pour lui une fois adulte ; il ne le mord plus après sa croissance.
- Un juvénile ne se reproduit pas avant `T`, même avec une réserve suffisante.
- La bouche suit le bord du corps : un juvénile mange une granule à portée de sa bouche actuelle.
- Monde avec croissance : déterministe, et l'invariant du cycle fermé de l'énergie reste exact.
- `fraction_naissance = 1.0` : empreintes de référence inchangées.
- Validation : chaque refus du §2.4.
- Rejeu : écrire puis relire en version 4 (rayon actuel conservé) ; relire un rejeu de version 3.
- `stats.csv` : les comptes de juvéniles ne dépassent jamais les effectifs.

## 8. Risques

1. **Les jeunes carnivores sont petits, eux aussi.** Ils naissent avec 50 de réserve, soit une quarantaine de secondes d'autonomie, et ne mordent que de très petites proies. Ils peuvent manger des plantes (le prédateur-amorce a un régime de 0,7) et des carcasses, mais beaucoup pourraient mourir avant d'être adultes. La mesure du §4 le dira ; si c'est le cas, l'évolution pourrait pousser les carnivores vers de petits corps.
2. **Le repas gratuit** (§2.3) : les juvéniles sont aussi nourrissants que des adultes.
3. **Maturité plus tardive pour tous** : avec le choix 3, toutes les créatures se reproduisent à 30 s au plus tôt (5 s aujourd'hui). Les herbivores se reproduiront aussi moins vite. Effet mesuré dans la démo, comme pour R1.

## 9. Choix soumis au porteur du projet

1. **`f` = 0,5, `T` = 30 s** (§3). Variantes : `T` = 60 s (petits vulnérables plus longtemps, mais jeunes carnivores faibles plus longtemps aussi) ; `f` = 0,6.
2. **Monde × 2 de la morsure à 0,8** (§5). Variantes : × 3 (calcul de 2 h 30), ou le monde de `climat.toml` (× 1), où les proies grossissaient peu.
3. **Pas de reproduction avant l'âge adulte** (§2.2). Variante : garder `age_min_reproduction` (5 s), si bien que de petits juvéniles pourraient déjà se reproduire.
4. **Coûts et énergie du corps de l'adulte dès la naissance** (§2.3). Variante, plus réaliste mais plus de code : le corps (énergie, masse, coûts) grandit avec la taille, payé par la réserve au fil de la croissance. À garder pour un passage suivant si le repas gratuit pose question.

## 10. Plan des commits

Un commit à la fois, avec ton « oui » avant chacun.

1. **Cœur : la croissance** (environ 1 h) : configuration, validation, rayon selon l'âge, morsure et reproduction des juvéniles, tests, `SPEC.md`, `GLOSSAIRE.md` (Juvénile, Croissance), `DECISIONS.md`.
2. **Rejeu, atelier et visionneuse** (environ 1 h) : format version 4, colonnes et courbes du §4, bilan des juvéniles, `config/climat-croissance.toml`, visionneuse, `FORMAT-REJEU.md`, `README.md`.
3. **Démo** (environ 1 h 45, dont 1 h 15 de calcul) : rapport dans `PREUVES-ETAPE-5c.md` (§3.9), courbes, puis tes captures.

## 11. Hors périmètre

- Un corps qui grandit en se payant (choix 4, variante).
- Un gène de vitesse de croissance ou de taille de naissance (nouvelle version des génomes).
- Une réserve proportionnelle à la taille (« estomac ») et la torpeur : écartées pour ce passage.
- Des portées de plusieurs petits.
