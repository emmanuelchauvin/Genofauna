# Étape 16 — Grande refonte 3D, client grand public 1-clic & site Web

**Statut :** ✅ **Validée intégralement (`16a → 16d`)** — preuves complètes dans [`docs/PREUVES-ETAPE-16.md`](PREUVES-ETAPE-16.md).  
Référence : [`docs/ROADMAP.md`](ROADMAP.md) §5

---

## 1. Objectif

L'Étape 16 franchit le cap de l'expérience grand public et communautaire en **branchant directement Unity 6.7 LTS et le portail Web vitrine sur la Grande Grille Citoyenne et la jauge `IG (0 → 10 000+)`** :

1. **Rendu 3D comportemental haute fidélité** : visualiser clairement tous les comportements émergents des Étapes 10–14e (communication stéréo multi-canaux `SigA`/`SigB`, pavillons acoustiques, plasticité synaptique Hebb & neuromodulateur, nids abrités avec auréole thermique nocturne, caches & transport, endozoochorie, embuscades, arcs tactiques de chasse en meute et carte thermique du sol vivant).
2. **Migration complète hors IMGUI vers UI Toolkit (`UnityEngine.UIElements`)** : zéro `OnGUI()` dans `Planete3D`, interface vectorielle moderne, **inspecteur cérébral CTRNN zoomable/panable (`Painter2D`) avec vue plein écran**, jauge `IG` et radar 6 axes vectoriels temps réel.
3. **Connexion live à la Grande Grille & mode « Contribuer » intégré** : sondage non bloquant de `GET /api/tableau-de-bord`, synchronisation des `96` parcelles planétaires, **injection en 1 clic dans la 3D de tout champion vérifié du Hall of Fame** (`GET /api/records/<id>/genome.json` → `gf_archipel_importer_genome_json`, énergie exacte `Energie(i64)`), et pilotage direct du worker léger `genofauna-lab contribuer` embarqué.
4. **Expérience complète & distribution 1-clic multi-OS** : tutoriel doux interactif en 5 étapes, panneau de réglages graphiques (`Bas / Moyen / Élevé / Ultra`, VSync, FPS, échelle UI, calques comportementaux), paquet Windows autonome 1-clic (`Genofauna.exe` + `genofauna-lab.exe` + ZIP + script Inno Setup), scripts Linux/macOS, CI de release et **site Web vitrine communautaire (`web/`)**.

**Invariants stricts préservés :**
- `crates/genofauna-core` reste **100 % pur** (seuls deux accesseurs lecture seule `SolVivant::grille()` / `resolution()` ajoutés, zéro effet sur la simulation, empreintes historiques `1–15` strictement inchangées) ;
- **Conservation exacte de l'énergie (`Energie(i64)`)**, y compris lors de l'injection d'un génome téléchargé du Hall of Fame ;
- **Unity ne réimplémente aucune règle du monde** : le cœur Rust reste la seule source de vérité.

---

## 2. Architecture livrée (`16a → 16d`)

### 16a — Extension FFI Temps Réel & Relais CORS
- **`crates/genofauna-core/src/flore.rs`** : accesseurs lecture seule `SolVivant::grille()` et `SolVivant::resolution()`.
- **`crates/genofauna-ffi/src/archipel_ffi.rs`** (+ `include/genofauna.h` régénéré par `cbindgen` & `GenofaunaArchipelNative.cs`) :
  - `GfCreature` étendu : `signal_a`, `signal_b`, `ecoute_a`, `ecoute_b`, `neuromodulateur`, `graine_transportee` ;
  - `GfStatIlot` étendu : `signal_a_moy`, `signal_b_moy`, `hebb_moy`, `nb_porteurs_niche`, `sol_fertilite_moy` ;
  - `DetailCreatureJson` étendu : `niche_actif`, `culture_actif`, `audition_stereo`, `hebb_actif`, `derive_hebb_moy`, signaux/écoutes et neuromodulateur ;
  - Nouvelles fonctions C : `gf_archipel_sol_vivant_ilot` (grille dynamique du sol vivant) et `gf_archipel_importer_genome_json` (injection directe d'un `Genome` brut du Hall of Fame ou d'une `CreatureExportee` en conservation exacte `Energie(i64)`).
- **`crates/genofauna-lab/src/grille.rs`** : support complet CORS (`OPTIONS` → `204 No Content`, `Access-Control-Allow-Methods` / `Headers`) pour l'interrogation directe par le site vitrine depuis n'importe quel domaine.

### 16b — Rendu 3D Comportemental & Réglages Graphiques
- **`ReglagesGraphiques3D.cs`** : presets `Bas / Moyen / Élevé / Ultra` pilotant les seuils LOD, la cadence des plantes, l'échelle de rendu URP, VSync, limite FPS, échelle UI et calques scientifiques, persistés via `PlayerPrefs`.
- **`RenduMonde3D.cs`** :
  - Nouveaux modes couleur **`Signaux A/B`** et **`Niche / Hebb`** ;
  - Ondes acoustiques/bioluminescentes distinctes `SigA` (or-ambre) & `SigB` (cyan-émeraude) + pavillons acoustiques stéréo ;
  - Pulsation synaptique Hebb (`|neuromodulateur|`), marqueur graine d'endozoochorie, aura d'embuscade camouflée, arcs tactiques de chasse en meute, auréole thermique nocturne/polaire des nids et calque thermique du sol vivant.

### 16c — Interface Moderne 100 % UI Toolkit, Cerveau Zoomable & Connexion Grille Live
- **`InterfaceModerne3D.cs`** : remplace intégralement l'ancien `OnGUI()` de `PlaneteTempsReel3D.cs` par une interface UI Toolkit sombre/scientifique adossée au thème SDF natif (`Assets/Resources/UI/GenofaunaTheme.tss` + `GenofaunaPanelSettings.asset`), avec mise à jour sur place sans reconstruction DOM, barre haute + pilule live `IG`, 4 onglets gauche `Biomes / Espèces / Top 10 (avec filtres Omniv. & Sig.) / ◎ Grille`, inspecteur droit, **mode « ✦ Fiche Personnage 3D » sur socle tournant studio** (`RenduMonde3D.DessinerVitrineSolo` + `Camera3D.ActiverModeVitrine`), écran d'accueil cinématique, **tutoriel doux en 5 étapes**, modale **Réglages** et modale **Cerveau plein écran**.
- **`InspecteurCerveauVE.cs`** : rendu vectoriel `Painter2D` du réseau CTRNN avec **zoom molette (`0,5× → 4×`)**, pan clic-glisser, double-clic recentrage et survol interactif d'un neurone (surbrillance de ses câbles + `id`, `τ`, `biais`, état live).
- **`JaugeIgEtRadarVE.cs`** : composants vectoriels `Painter2D` pour la **Grande Jauge `IG (0 → 10 000+)`** (10 Paliers) et le **Radar cognitif 6 axes**.
- **`ClientGrille3D.cs`** : sondage `UnityWebRequest` non bloquant de `/api/tableau-de-bord` (avec repli hors-ligne sur la référence Palier 1 `1 439 IG`), téléchargement/injection 1-clic de génomes du Hall of Fame et pilotage intégré du worker `genofauna-lab contribuer`.

### 16d — Site Web Vitrine Communautaire & Distribution 1-Clic Multi-OS
- **Portail Web (`web/index.html`, `web/styles.css`, `web/app.js`)** : site statique autonome (zéro build npm requis) connecté en direct au relais `grille-relais` avec **thermomètre vertical interactif des 10 Paliers (`IG 0 → 10 000+`)**, **mode Clair/Sombre**, **switch FR/EN**, radar 6 axes SVG, carte des `96` parcelles, Hall of Fame téléchargeable, section téléchargement 1-clic et preuves scientifiques.
- **Packaging multi-plateformes** :
  - `BuildGenofauna.cs` (cibles `Windows64`, `Linux64`, `OSX`, embarquant `genofauna-lab` pour le mode *Contribuer* intégré) ;
  - `scripts/build_windows.ps1` (`Genofauna.exe` + `genofauna-lab.exe` + `Creer-Raccourci-Bureau.bat` + `Genofauna-Windows-x64.zip`) & `scripts/creer_installeur_windows.ps1` (script Inno Setup `genofauna-setup.iss`) ;
  - `scripts/build_linux.sh`, `scripts/build_macos.sh` et workflow CI `.github/workflows/release-etape16.yml`.

---

## 3. Critères de validation de l'Étape 16

- [x] Extension FFI (`SigA/B`, écoute stéréo, Hebb, sol vivant, `gf_archipel_importer_genome_json`) testée en Rust et C# avec conservation exacte de l'énergie (`Energie(i64)`).
- [x] Zéro `OnGUI()` dans `Planete3D` : interface 100 % UI Toolkit avec inspecteur cérébral zoomable/panable, jauge `IG`, radar 6 axes, réglages graphiques et tutoriel doux.
- [x] Connexion live `ClientGrille3D` + injection 1-clic de champions du Hall of Fame + lancement intégré du worker `genofauna-lab contribuer`.
- [x] Site vitrine communautaire `web/` fonctionnel en direct avec le relais CORS (`OPTIONS` + `GET /api/tableau-de-bord`).
- [x] `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (`373/373`), Unity 6.7 EditMode (`39/39`) et build Standalone Windows 64-bit (`Genofauna.exe` + archive 1-clic) : 100 % au vert.
