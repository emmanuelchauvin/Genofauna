# Étape 19bis — Refonte graphique naturaliste & faune squelettique adaptative (Unity 6.7 URP)

**Statut :** ✅ Terminée (`v0.19.1` en brouillon GitHub Release) — `19bis-a` ✅ (`757f0b3`) ; `19bis-b` / `19bis-b+` (flore CC0 *alpha-cutout*, 38 archétypes / 19 essences d’arbres, continuité Planète 96) ✅ ; `19bis-c` (xénofaune squelettique 22 os, IK anti-glissement & PBR) ✅ ; `19bis-d` (profiling FPS standalone `50,8–52,2 FPS` à `1600×900 Élevé` sur iGPU Intel Arc, **`56/56` EditMode**, **`453/453` Rust**, `Genofauna-Windows-x64.zip` `47,01 Mo`) ✅ ([`PREUVES-ETAPE-19bis.md`](PREUVES-ETAPE-19bis.md))  
**Direction artistique :** semi-réaliste naturaliste (« documentaire nature vivant »)  
**Moteur cible :** Unity 6.7 LTS (`6000.7.0f1`) + Universal Render Pipeline (URP `17.7.0`)

---

## 1. Principe directeur & invariant d’architecture

- **Zéro impact sur la simulation Rust :** 100 % du chantier vit dans `unity/GenofaunaViewer/`. Aucune règle du monde, aucun calcul énergétique, aucun déterminisme et aucun score `IG` de `crates/genofauna-core` ne sont modifiés.
- **Une seule source de vérité biologique :** la morphologie et l’animation de chaque animal découlent directement et sans triche des gènes et de l’état temps réel exposés par la passerelle FFI (`GfCreature` et `GfObjetPhysique` dans [`GenofaunaArchipelNative.cs`](../unity/GenofaunaViewer/Assets/Scripts/Continent/GenofaunaArchipelNative.cs)) :
  - **Anatomie & proportions :** `PairesPattes`, `TypeBouche`, `Motif`, `Elancement`, `LongueurCou`, `LongueurQueue`, `Segmentation`, `Teinte`, `Carapace`, `Aquatique`, `Vol`, `HauteurVol`, `Camouflage`, `Venin`, `Machoire`, `VisionNocturne`, `NbYeux`, `AngleOeilPrincipal`, `Rayon`, `RayonAdulte`, `EnCroissance`.
  - **Cinématique & comportement :** `Vitesse`, `VitesseAngulaire`, `Effort`, `Cri`, `SignalA`, `SignalB`, `ActionNiche`, `EnergieTransportee`, `GraineTransportee`, `PorteurId`.

---

## 2. Diagnostic de départ

L’audit visuel (captures `Planete3D`) et technique du projet Unity actuel a relevé cinq points bloquants :

1. **Pipeline lumineux & post-traitement inactifs :** `Planete3D.unity` ([`CreerScenePlanete3D.cs`](../unity/GenofaunaViewer/Assets/Editor/CreerScenePlanete3D.cs)) n’a ni `DirectionalLight` URP ni `Volume` Post-Processing ; [`UniversalRP.asset`](../unity/GenofaunaViewer/Assets/Settings/UniversalRP.asset) tourne avec `RequireDepthTexture = 0`, `RequireOpaqueTexture = 0`, `SoftShadowsSupported = 0`, `ShadowCascadeCount = 1`, `ShadowDistance = 50`, `MSAA = 1` et `VolumeProfile = null`.
2. **Ombres & relief limités dans `Genofauna3D.shader` :** absence de passe `ShadowCaster` et de réception d’ombres URP (`MainLightRealtimeShadow`), absence de SSAO, et texture de berge fissurée au contraste trop dur.
3. **Eau plate & végétation parasite :** [`GenofaunaEau3D.shader`](../unity/GenofaunaViewer/Assets/Shaders/GenofaunaEau3D.shader) n’utilise ni profondeur réelle (`SampleSceneDepth`), ni réfraction (`SampleSceneOpaqueTexture`), ni écume de rivage ; des touffes d’herbes/algues (`estAlgue`) traversent la surface de l’eau.
4. **Continuité Planète 96 perfectible :** [`RenduTerrain3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/RenduTerrain3D.cs) affiche un cadre carré turquoise très marqué autour de l’îlot actif, entouré de parcelles voisines grises et plates.
5. **Faune rigide et coûteuse sur CPU :** [`RenduMonde3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/RenduMonde3D.cs) reconstruit chaque créature à base de primitives rigides sur CPU à chaque image (`~23 FPS` en gros plan), sans squelette hiérarchique animé, sans skinning organique continu et sans shader PBR animal.

---

## 3. Découpage en 4 sous-lots vérifiables

### `19bis-a` — Pipeline URP naturaliste, lumière, ombres, ciel & eau physique

- Activer proprement les capacités URP dans [`UniversalRP.asset`](../unity/GenofaunaViewer/Assets/Settings/UniversalRP.asset), le renderer 3D et [`DefaultVolumeProfile.asset`](../unity/GenofaunaViewer/Assets/Settings/DefaultVolumeProfile.asset) : texture de profondeur, texture opaque, ombres douces cascadées, et profil post-traitement (*ACES Tonemapping*, *Bloom* subtil, *Color Grading* naturaliste, *Vignette* douce, *SSAO*).
- Ajouter une `DirectionalLight` Soleil/Lune pilotée par `PhaseJour` et un `Volume` global dans `Planete3D`, câblés sur les 4 préréglages (`Bas / Moyen / Élevé / Ultra`) de [`ReglagesGraphiques3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/ReglagesGraphiques3D.cs).
- Ajouter la passe `ShadowCaster` et la réception des ombres URP dans [`Genofauna3D.shader`](../unity/GenofaunaViewer/Assets/Shaders/Genofauna3D.shader).
- Rehausser le ciel atmosphérique physique (jour, aube, crépuscule, nuit étoilée), les nuages et la brume de profondeur.
- Refondre [`GenofaunaEau3D.shader`](../unity/GenofaunaViewer/Assets/Shaders/GenofaunaEau3D.shader) : absorption par profondeur réelle, réfraction, écume de rivage, caustiques douces et reflets Fresnel.
- Nettoyer strictement la végétation qui traverse la surface de l’eau (filtrage par altitude/eau ; flore riveraine réservée aux berges et flore aquatique immergée).

### `19bis-b` — Terrain naturaliste, flore organique GPU Instancing & continuité Planète 96

- Revoir les palettes et normal maps de [`GenerateurTexturesTerrain.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/GenerateurTexturesTerrain.cs) et le mélange triplanaire de [`Genofauna3D.shader`](../unity/GenofaunaViewer/Assets/Shaders/Genofauna3D.shader) pour des transitions organiques par pente, altitude et humidité (berges galets/boue, roche stratifiée, prairies naturelles).
- Remplacer le cadre carré turquoise criard par une démarcation discrète visible au survol/sélection, et esquisser le relief, l’océan et les biomes sur les parcelles voisines de la Planète 96.
- Passer les éléments de flore et décors répétés (herbes, roseaux, buissons, arbres, rochers) en **GPU Instancing (`DrawMeshInstanced`)** avec silhouettes variées par biome et balancement naturel au vent, en visant **`≥ 60 FPS`** stables en qualité `Élevé`.

### `19bis-c` — Refonte faune : squelettes animés, morphologie adaptative & shader PBR animal

Créer un sous-système modulaire dédié sous `unity/GenofaunaViewer/Assets/Scripts/Planete3D/Faune/` :

- **`MorphologieCreature3D.cs`** : dérivation continue de l’anatomie à partir de `GfCreature` (proportions juvénile/adulte via `Rayon`/`RayonAdulte`/`EnCroissance`, `0–3` paires de membres, bouche/bec/crocs/mandibules selon `TypeBouche` et `Machoire`, carapace, ailes, nageoires, implantation et taille des yeux selon `NbYeux`/`AngleOeilPrincipal`/`VisionNocturne`, motifs/camouflage/venin).
- **`GenerateurMaillageOrganique3D.cs`** : génération procédurale de maillages organiques continus et lisses (corps fuselé, membres articulés, cou, queue, aile membraneuse ou emplumée, nageoires) avec poids de skinning `BoneWeight` et UV anatomiques, **mis en cache par signature morphologique** pour zéro allocation GC par image.
- **`SqueletteCreature3D.cs` + `AnimateurFaune3D.cs`** : squelette hiérarchique animé sur un pool `LOD0` — colonne vertébrale ondulante multi-vertèbres, cou et tête orientés, mâchoire articulée (repas/cri/prédation), queue dynamique, **cinématique inverse (IK) 2-os sur les pattes** épousant `TerrainIlot.Hauteur`, transitions fluides marche/trot/sprint, ailes articulées repliables au sol et battement en vol, nage caudale et pectorale, port visible des objets `GfObjetPhysique` et graines.
- **`GenofaunaFaunePBR.shader`** : shader URP animal (micro-relief peau/pelage/écailles/plumes/carapace, motifs génétiques + contre-illumination naturelle ventre/dos, cornée brillante + pupille & léger reflet *tapetum lucidum* pour les espèces nocturnes, ombres portées/reçues, translucidité douce sur oreilles, ailes et nageoires).
- **LOD hybride 3 niveaux :**
  - `LOD0` : squelette riggé HD animé (créatures proches, créature suivie, Vitrine Studio 3D).
  - `LOD1` : silhouette organique allégée à mi-distance.
  - `LOD2` : rendu batché / instancié pour la vue planète et les fortes densités.

### `19bis-d` — Validation, tests EditMode, profiling FPS & Release `v0.19.1`

- Ajouter des tests Unity EditMode couvrant tous les archétypes morphologiques (terrestre `0–3` paires de pattes, aquatique, volant, carapacé, juvénile, omnivore, carnivore) : zéro `NaN`, poids de skinning normalisés, zéro fuite mémoire de cache/maillages.
- Vérifier la non-régression complète côté Rust (`cargo test --workspace` inchangé, aucune modification des règles).
- Rédiger `docs/PREUVES-ETAPE-19bis.md` avec comparatifs visuels avant/après et mesures FPS (`≥ 60 FPS` en `Élevé`).
- Reconstruire `Genofauna-Windows-x64.zip` (embarquant aussi l’interface `Planète 96` épurée et [`genomes/omnivore-v2-19q.json`](../genomes/omnivore-v2-19q.json)), relancer la suite Unity EditMode complète et publier la Release GitHub **`v0.19.1`**.

---

## 4. Critères de clôture

- Rendu semi-réaliste naturaliste cohérent de jour, à l’aube, au crépuscule et de nuit, sans herbe émergeant des rivières ni bordure carrée turquoise agressive.
- Animaux nettement différenciés visuellement selon leur génome (squelettes animés en gros plan et en Vitrine Studio 3D, transitions fluides terre/eau/air, port d’objets visible).
- Fluidité `≥ 60 FPS` en qualité `Élevé` dans `Planete3D` sur la scène vitrine `Planète 96`.
- Tous les tests Unity EditMode et `cargo test --workspace` verts.
