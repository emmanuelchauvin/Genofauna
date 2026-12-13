# Preuves — Étape 6 : Continent `2 × 2` & migrations (local)

Date : 13 décembre 2026
Machine de référence : Intel Core Ultra 7 155H (16 cœurs / 22 fils), Windows, build `--release` avec `RUSTFLAGS="-C target-cpu=native"`.
Spécification : [`docs/Etape-6.md`](Etape-6.md)
Configuration : [`config/archipel-2x2.toml`](../config/archipel-2x2.toml)

---

## 1. Vérifications techniques et tests automatisés

Commande exécutée :
```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Résultat : **0 avertissement clippy**, **260/260 tests verts** :
- `genofauna-core` : **202 passed** (197 existants + 5 nouveaux tests d'étape 6 : validation `CreatureExportee`, passage cyclique & débit plafonné, import manuel sur `reservoir` tampon + refus si insuffisant, conservation exacte de l'énergie globale avec migrations + déterminisme, rééquilibrage doux des réservoirs).
- `genofauna-ffi` : **5 passed**.
- `genofauna-lab` : **53 passed** (50 existants + 3 nouveaux tests d'étape 6 : aller-retour JSON `CreatureExportee`, chargement valide de `config/archipel-2x2.toml`, **égalité stricte bit à bit des empreintes entre exécution séquentielle et parallèle `rayon`**).

### Validation de l'import / export manuel (bestiaires JSON v1)
Testé de bout en bout en `--release` sur `target/essai-archipel` (30 min simulées en 71,3 s) :
```powershell
.\target\release\genofauna-lab.exe exporter-creature --population target/essai-archipel/polaire/population-final.json --ilot polaire --sortie target/essai-archipel/specimen-polaire.json
.\target\release\genofauna-lab.exe importer-creature --creature target/essai-archipel/specimen-polaire.json --config config/climat-grand-equilibre.toml
```
- Export : créature `#141360` (`herbivore`, rayon `1,33`, gén. `20`, fondateur `#1`, origine `polaire`).
- Import : créature `#2401` insérée dans le monde cible, `65,8` unités prélevées dans le réservoir tampon, énergie totale du monde intacte (`480 000,0`).

---

## 2. Run 1 (20 h) — Découverte du siphon énergétique

Commande :
```powershell
.\target\release\genofauna-lab.exe archipel --config config/archipel-2x2.toml --duree 72000 \
  --population-depart genomes/proies-5a.json:210 --population-depart genomes/predateur-amorce.json:15 \
  --sortie target/archipel-2x2-20h
```
- Durée de calcul : **39 min 49 s** (empreinte `645fd0968cfa2660`).
- **Coexistence 4/4 îlots** sur 20 h complètes (0 omnivore, 306 772 migrations, énergie globale exacte `1 080 000,0`).
- **Première spécialisation régionale observée dans `polaire`** (passages cycliques, 1 200 passages/sens) : herbivores `r = 1,20` et carnivores `r = 1,29` (+15 % à +18 % plus gros que `savane`/`foret`/`aride`).
- **Problème mis en évidence** : sans rééquilibrage des réservoirs, la diffusion nette des îlots riches (`savane`/`foret`) vers l'îlot pauvre (`aride`) a vidé leurs réservoirs (`14,8` et `24,2` à 20 h contre `757 897` dans `aride`), et les bords ouverts illimités (~150 000 passages/frontière) ont homogénéisé `savane`/`foret`/`aride`.

![Énergie par îlot — Run 1 (siphon énergétique)](preuves-etape-6/energie-v1-siphon.svg)

---

## 3. Run 2 (20 h) — Validation après correctifs (version retenue)

Correctifs apportés :
1. `taux_reequilibrage_reservoir = 0.005` (0,5 %/s entre `reservoir`s libres uniquement, conservation globale exacte au millième).
2. `debit_max = 2, periode_debit = 60.0` sur les bords ouverts (flux intra-continental continu de 2 passages/min/sens, contre 10 passages par cycle de 10 min sur les passages cycliques).

Commande :
```powershell
.\target\release\genofauna-lab.exe archipel --config config/archipel-2x2.toml --duree 72000 \
  --population-depart genomes/proies-5a.json:210 --population-depart genomes/predateur-amorce.json:15 \
  --sortie target/archipel-2x2-20h-v2
```
- Durée de calcul : **41 min 40 s** (`2473,5 s`), empreinte finale `bbbb3adade9a6a8d`.
- **Énergie globale exacte** : **`1 080 000,0 / 1 080 000,0`** au millième près.
- **Siphon éliminé** : chaque îlot reste dans `[269 159 ; 270 724]` sur les 20 h, avec des réservoirs libres entre `228 701` et `250 783`.

![Énergie par îlot — Run 2 (équilibré)](preuves-etape-6/energie-v2-equilibre.svg)

### Résultats comparés par biome (Run 2, 16 h – 20 h et état final à 20 h)

| Îlot (biome) | Pop. moy. 16–20 h (H / O / C) | Rayon H (moy. / fin) | Rayon C (moy. / fin) | Paires d'yeux à 20 h (H / C) | Portée vue à 20 h (H / C) | Câbles actifs à 20 h (H / C) | Énergie îlot à 20 h (min – max) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `savane` (ouvert, tempéré) | **414** (288 / 0 / 127) | `1,13` / `1,09` | `1,21` / `1,17` | **`1,95` / `1,72`** | `11,2` / `15,7` | `17,2` / **`6,1`** | `269 786` (`269 516–270 597`) |
| `foret` (4 fourrés) | **416** (287 / 0 / 129) | **`1,17` / `1,16`** | `1,16` / `1,15` | `1,68` / `1,11` | `13,3` / `18,3` | `18,6` / `2,7` | `270 153` (`269 545–270 322`) |
| `polaire` (froid fort, cyclique) | **366** (273 / 0 / 93) | `1,08` / `1,03` | **`1,28` / `1,47`** | `1,64` / `1,17` | `13,5` / **`13,4`** | `17,2` / `2,9` | `270 093` (`269 338–270 724`) |
| `aride` (nourriture ×0,6) | **274** (187 / 0 / 87) | **`1,05` / `1,05`** | `1,19` / `1,15` | `1,67` / `1,15` | **`13,9` / `19,0`** | `18,2` / `2,4` | `269 968` (`269 159–270 364`) |

### Flux de migrations (14 413 passages au total)

| Frontière | Mode | Passages (aller / retour) |
| --- | --- | --- |
| `savane ↔ foret` | Bord ouvert (`2/min`) | `2 402` / `2 402` |
| `foret ↔ aride` | Bord ouvert (`2/min`) | `2 402` / `2 402` |
| `savane ↔ polaire` | Passage cyclique (pont de glace) | `1 204` / `1 201` |
| `polaire ↔ aride` | Passage cyclique (col saisonnier) | `1 200` / `1 200` |

### Courbes d'évolution (Run 2)

![Populations totales par îlot](preuves-etape-6/populations-v2.svg)

![Carnivores vivants par îlot](preuves-etape-6/carnivores-v2.svg)

![Rayon moyen des carnivores par biome](preuves-etape-6/rayon-carnivores-v2.svg)

![Rayon moyen des herbivores par biome](preuves-etape-6/rayon-herbivores-v2.svg)

---

## 4. Conclusion

Tous les critères de [`docs/Etape-6.md`](Etape-6.md) §8 sont validés :
- **260/260 tests verts**, déterminisme strict séquentiel = parallèle (`rayon`) ;
- **coexistence 4/4 îlots** sur 20 h sans extinction ni omnivores ;
- **conservation exacte de l'énergie** au niveau du continent sans siphon énergétique ;
- **différenciation nette entre biomes** (carnivores massifs en zone froide, longue portée de vue en zone aride, vue panoramique en savane, fourrés en forêt) ;
- **import/export autonome JSON v1** fonctionnel de bout en bout.
