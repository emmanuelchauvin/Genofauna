# Étape 9 — Planète *Cubed Sphere*, faune aérienne & monde communautaire

Statut : **✅ Clôturée** (**9a ✅**, **9b ✅** ; **9c réseau reporté à l'Étape 11**)
Date : 14–15 décembre 2026

## 1. Objectif

Passer du continent plat `2 × 2` (Étape 8b) à une **véritable planète sphérique 3D fermée** sans bord ni distorsion aux pôles, peuplée sur les **trois milieux** (**Terre + Eau + Air**), et préparée pour le partage communautaire (planète à 96 îlots distribuables aux joueurs).

## 2. Sous-étapes

### 9a — Faune aérienne : Oiseaux & vol 3D (✅ validé)
- **Cœur Rust ([`crates/genofauna-core/src/vol.rs`](../crates/genofauna-core/src/vol.rs), [`monde.rs`](../crates/genofauna-core/src/monde.rs)) :**
  - Gène continu `Genome::vol ∈ [0 ; 1]` et altitude dynamique `Creature::hauteur_vol` (inactif par défaut : `ConfigVol::actif = false` → empreintes historiques `1–8b.3c` 100 % inchangées).
  - Au-delà de `seuil_vol = 0,30`, l'oiseau décolle, franchit librement montagnes, falaises, lacs et obstacles, bénéficie d'un bonus de portée visuelle et de vitesse, reste hors d'atteinte des prédateurs au sol (`|Δh| > 2,5 u`), et pique pour manger ou chasser.
  - **Compromis physiques naturels :** coût métabolique continu fortement majoré par la carapace (`surcout_carapace_vol = 2,0`), **niche aquatique protégée** (les oiseaux ne broutent pas les algues immergées, réservées aux poissons/amphibiens non volants), et **endurance de vol avec hystérésis de repos** (`fatigue` augmente en vol, forçant des pauses au sol entre `0,78` et `0,30` où l'oiseau redevient accessible aux prédateurs terrestres).
- **FFI & Unity 6.7 :** exposition complète (`vol`, `hauteur_vol`, `vol_moy`, `vol_actif`), ailes battantes 3D double panneau en vol / repliées au sol, ombre portée au sol, picking et suivi caméra en plein ciel (`Oiseaux`).

### 9b — Planète *Cubed Sphere* 6 faces, Planète 96 îlots & Refonte graphique PBR (✅ validé)
- **Topologie sphérique fermée (`config/planete-6faces-9b-sphere.toml`) :**
  - 6 faces `400 × 400` cousues sur les 12 arêtes du cube (24 liens dirigés avec `bord_arrivee` et `inverser` vérifiés) : `savane` (`+Z`), `foret` (`-X`), nouveau biome [`ProfilTerrain::OceanArchipel`](../crates/genofauna-core/src/terrain.rs) (`-Z`, océan profond + île volcanique à caldeira + 2 îles tropicales + atoll corallien), `aride` (`+X`), `arctique` (`+Y`) et `antarctique` (`-Y`).
  - Couture 3D étanche (zéro fissure sur les 12 arêtes grâce au fondu de bord `h_plaine = 1,8`).
- **Planète communautaire 96 îlots (`4 × 4 × 6`, [`CartePlanete96.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/CartePlanete96.cs)) :**
  - `4` îlots actifs simulés localement (`2 × 2` au cœur du Continent Central, bordure émeraude) entourés de **`92` parcelles verrouillées non simulées (`0 %` CPU)** destinées à être distribuées aux autres joueurs (continents, océan Pacifika à archipels volcaniques, calottes polaires), sélection analytique rayon-sphère et fiche parcelle.
- **Caméra & rendu 3D PBR :**
  - Caméra surface sphérique « Google Earth » ([`Camera3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/Camera3D.cs)) sans gimbal lock aux pôles + collision réelle avec le relief et les montagnes (`HauteurSolSousPoint3D`).
  - Textures PBR `512 × 512` sans couture + normal maps Sobel (`GenerateurTexturesTerrain.cs`, triplanaire double échelle dans `Genofauna3D.shader`), océan sphérique à vagues 3D & caustiques (`GenofaunaEau3D.shader`), atmosphère Rayleigh (`GenofaunaAtmosphere3D.shader`), nuages 3D animés (`GenofaunaNuages3D.shader`), ciel dynamique jour/nuit/espace (`GenofaunaEtoiles3D.shader`), flore 3D variée par climat, carcasses squelettiques progressives et post-traitement URP (SMAA High, HDR, ACES, Bloom doux).
  - Inspection au clic des plantes nourricières, algues et décors végétaux : espèce ou type, rôle alimentaire quand il est disponible, biome, altitude, position locale et fraîcheur des carcasses.

### 9c — Échanges asynchrones en réseau *(reporté à l'Étape 11)*
- Reporté à l'[**Étape 11** (`docs/ROADMAP.md`)](ROADMAP.md) avec le jeu distribuable et le site Web communautaire : connexion optionnelle des files d'attente frontalières (`FilePassage` + `ExportCreature` JSON) vers un serveur central Genofauna lorsque d'autres joueurs rejoindront les planètes 96 îlots.

## 3. Preuves & validations

Voir le journal complet des runs, empreintes et tests dans [`docs/PREUVES-ETAPE-9.md`](PREUVES-ETAPE-9.md).
