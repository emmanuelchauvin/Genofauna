# Preuves — Étape 10 (10a + 10b + 10c : spéciation, cognition & écologie)

**Date :** 2026-12-18  
**Objectif :** valider sur runs longs (16 h à 180 h simulées) la spéciation sexuée NEAT (`10a`), la cognition/camouflage (`10b`), l'olfaction/venin/essaims (`10c`), la télémétrie MODES et l'extraction des champions 10c dans `genomes/`.

---

## 1. Synthèse des 3 runs de validation

| Run | Config | Durée sim. (réelle) | Géométrie | Carnivores après `t = 8 h` | Espèces / îlot | Traits 10b/10c observés |
|---|---|---|---|---|---|---|
| **Grand Run 10c** (`grand-run-10c-20261217`) | `config/grand-run-10c-emergence.toml` | `180 h` (~5 h 30) | `400 × 400` | ❌ Extinction à `8,07 h` | `17,1 – 27,5` | CTRNN `100 %`, DeltaNet `0,78–0,87`, mais Camouf. `0 %` / Venin `0 %` / Vol `0–2 %` |
| **Carnivores naturels 16 h** (`run-carnivores-10c-250-20261218`) | `config/run-carnivores-10c-250.toml` | `16 h` (`41 min`) | `250 × 250` | ✅ **Naturels sur 4/4 îlots** (34 à 186 moy. fin de run) | **`38,9 – 70,3`** | **Vol `8–80 %`**, **Camouf. `2–11 %`**, **Venin `8–28 %`**, `2` lignées persistantes |
| **Carnivores naturels 70 h** (`run-carnivores-10c-250-70h-20261218`) | `config/run-carnivores-10c-250.toml` | `70 h` (`2 h 58`) | `250 × 250` | ✅ Pics `150–483` jusqu'à `15,4–17,7 h` puis extinction | **`38,4 – 61,2`** | **Vol `51–83 %`**, Camouf. `1–6 %`, Venin `0–9 %`, complexité `138–158` (`5 300+` gén.) |

---

## 2. Enseignements écologiques

1. **Pourquoi les carnivores s'éteignaient à `t = 8 h` sur `400 × 400` (`grand-run-10c-emergence.toml`) :**
   - Densité de proies 5× à 6× plus faible qu'en Étape 5 (`~300` proies sur `400 × 400` vs `~400` sur `200 × 200`).
   - Goulet d'étranglement de la reproduction sexuée à faible densité (`rayon_accouplement = 26`, `proba_repli_asexue = 0,05`).
   - Saisons très sévères (`amplitude_saison_debit = 0,50`).
2. **Rétablissement naturel en `250 × 250` (`run-carnivores-10c-250.toml`) :**
   - Avec `energie_totale_max = 500 000`, `debit_nourriture = 160–210`, `rayon_accouplement = 40` et `amplitude_saison_debit = 0,25`, les carnivores s'auto-entretiennent sans béquille après `t = 8 h`.
   - **Effet catalyseur de la prédation :** dès que les prédateurs persistent, la coévolution 10c se déclenche (spéciation ×2 à ×3, émergence du camouflage, du venin et du vol défensif).
3. **Course aux armements sur 70 h :**
   - Sous forte pression de prédation (pics jusqu'à 483 carnivores en savane), les proies ont évolué le vol jusqu'à **51–83 %** de la population, ce qui a fini par affamer les prédateurs terrestres/aquatiques autour de `t = 15,4–17,7 h` (piste ouverte pour une future coévolution de prédateurs volants).

---

## 3. Champions 10c intégrés dans `genomes/`

| Fichier | Source | Îlot | Générations / Run | Rôle |
|---|---|---|---|---|
| `genomes/herbivore-terrestre-10.json` | `run-carnivores-10c-250-70h-20261218` | `savane` | `70 h` (~5 324 gén.) | Herbivore terrestre CTRNN + DeltaNet |
| `genomes/oiseau-10.json` | `run-carnivores-10c-250-70h-20261218` | `savane` | `70 h` (~5 324 gén.) | Proie volante 3D |
| `genomes/poisson-10.json` | `run-carnivores-10c-250-70h-20261218` | `aride` | `70 h` (~5 319 gén.) | Proie aquatique |
| `genomes/camoufle-10.json` | `run-carnivores-10c-250-70h-20261218` | `foret` | `70 h` (~5 304 gén.) | Spécialiste camouflage (`10b`) |
| `genomes/venimeux-10.json` | `run-carnivores-10c-250-70h-20261218` | `aride` | `70 h` (~5 319 gén.) | Spécialiste venin (`10c`) |
| `genomes/carnivore-meute-10.json` | `run-carnivores-10c-250-20261218` | `savane` | `16 h` (~1 395 gén.) | Prédateur terrestre de meute |
| `genomes/requin-10.json` | `run-carnivores-10c-250-20261218` | `savane` | `16 h` (~1 395 gén.) | Prédateur aquatique |
