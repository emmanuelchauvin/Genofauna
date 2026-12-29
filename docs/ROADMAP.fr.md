# Genofauna — Feuille de route

Version : 29 décembre 2026 *(mise à jour Étape 19e : **Palier 3 cumulatif `3 396 IG` (`P1+P2+P3`)** franchi par 100 % pure évolution sur `unif19e-20261229`, **4/4 badges OOD isolés**, records POET **`1 181,2`** / **`1,323 bit`**, `9 224+` heures-îlots simulées)*  
Porteur : Emmanuel (idées, pilotage) — code écrit par des outils de codage IA

## 1. Cap stratégique

Genofauna a pour ambition de devenir **la simulation de vie artificielle et d'intelligence évolutive la plus riche possible**, animée par une **Grande Grille Citoyenne collaborative (*Genofauna@Home*)** où des milliers de passionnés unissent leur puissance de calcul pour faire gravir collectivement aux créatures 100 % évoluées une **échelle objective de 10 Paliers cognitifs** (de l'organisme réactif jusqu'à l'étoile polaire du **Palier 9 — Horizon Proto-Humain**) :
- une **montée mesurable, causale et vérifiable de l'intelligence** sans aucun comportement scripté (**Indice Genofauna `IG 0 → 10 000+`**, échelle logarithmique en difficulté de type Richter/Elo) ;
- une **complexification réelle des génomes et des cerveaux** sans plateau ni *bloat* ;
- une **écologie co-évolutive ouverte** (faune ↔ flore ↔ sol vivant ↔ niches construites ↔ méta-évolution PBT/POET distribuée).

Séquence actée :
1. **Atteindre et dépasser le SOTA + franchir le Palier 1 par pure évolution** (Étapes 1 à 14 — **✅ Accompli**).
2. **Poser le socle de la Grande Grille Citoyenne & l'échelle `IG`** (Étape 15 — **✅ Accompli** : relais HTTPS persistant, anti-triche déterministe, `genofauna-lab score`, worker léger multi-OS, tableau de bord web live).
3. **Mener la grande refonte 3D, le client grand public 1-clic et le site vitrine** branchés directement sur la Grille vivante (Étape 16 — **✅ Accompli**, en ligne sur [genofauna.com](https://genofauna.com)).
4. **Conclure les Paliers 2 & 3 avec tests de généralisation hors-distribution (OOD) & SIMD CPU** (Étape 17 — **✅ Accompli** : `17a` SIMD `×1,47`, `17b` Mémoire sociale & `17c` Outils simples stéréo OOD, première validation 100 % évolutive **Palier 3 Outils OOD `100/100`** sur [`genomes/champion-outils-palier3-18ab.json`](../genomes/champion-outils-palier3-18ab.json), [`PREUVES-ETAPE-17.md`](PREUVES-ETAPE-17.md)).
5. **Bâtir le Substrat évolutif V2 universel** (`18a` cerveau méta-plastique, `18b` *Fast Weights* & signatures, `18c` physique combinatoire unifiée `ObjetPhysique` & `palier4`, `18d` spectre vocal 3 bandes, observation comportementale, modularité protégée anti-*bloat* & SIMD SoA AVX2) (Étape 18 — **✅ Accompli** : première validation 100 % évolutive **Palier 4 Coopération sur objet lourd OOD `82,9/100`** sur [`genomes/champion-coop-palier4-18v2.json`](../genomes/champion-coop-palier4-18v2.json), record ablation V2.1 `+67,1 s`, records POET `870,1` / `1,019 bit`, [`PREUVES-ETAPE-18.md`](PREUVES-ETAPE-18.md)).
6. **Réunir P1+P2+P3+P4 cumulativement, ajouter l'accélération GPU & mener le programme de recherche Paliers 5 → 8** sur le Substrat V2 + Grande Grille Citoyenne avec épreuves OOD obligatoires (Étape 19).
7. **À l'horizon lointain** : poursuivre la quête de recherche ouverte **Palier 9 (Proto-Humain)**, ouvrir le sanctuaire VR solo, la domestication et les mondes virtuels (Étape 20).

Architecture retenue :
- **Cœur partagé (`crates/genofauna-core`)** : génome, cerveau CTRNN, physique, écologie, flore co-évolutive & sol vivant, îlots et migrations — écrit une seule fois en Rust pur (sans entrées-sorties), déterministe, compilé en bibliothèque native appelée par Unity.
- **Atelier d'évolution (`crates/genofauna-lab`)** : simulateur hors ligne en ligne de commande pour faire tourner l'évolution en accéléré sur CPU (`rayon`), la méta-évolution PBT/POET (`meta`/`poet`), les tournois inter-époques (`tournoi`), le playback causal (`playback`), le score officiel `IG` (`score`) et les nœuds de la Grille Citoyenne (`grille-relais`, `contribuer`).
- **Pont C (`crates/genofauna-ffi`)** et **Unity 6.7 LTS (`unity/GenofaunaViewer`)** : client planète 3D temps réel (Planète 96 îlots, HUD 100 % UI Toolkit, inspecteur cérébral CTRNN `Painter2D` zoomable, Vitrine 3D, connexion live Grille & injection Hall of Fame 1-clic).

## 2. Principes de travail

1. **Une preuve mesurable et/ou visible à la fin de chaque étape.** On valide chaque avancée cognitive par le thermomètre d'intelligence, les métriques MODES et des tournois inter-époques.
2. **Déterminisme strict.** Chaque simulation part d'une graine aléatoire fixe (`ChaCha8Rng`). Une même graine donne exactement le même résultat (séquentiel ou parallèle `rayon`).
3. **Mesurer avant de conclure.** Profondeur cérébrale, neurones cachés actifs, facultés combinées, évitement des toxines, chasse en meute/embuscade, tournois inter-époques : tout est tracé.
4. **Local d'abord, prêt pour la grille.** Chaque brique tourne efficacement sur PC local (Rust sans allocation inutile, parallélisme `rayon`), avec des interfaces propres (export JSON autonome, files de passage abstraites) préparant le mode grille distribué (Étape 14).
5. **Conservation exacte de l'énergie (`Energie(i64)`).** Aucune énergie créée ni perdue au millième près, y compris lors des migrations, de la construction de niche, de l'endozoochorie ou des échanges distribués.
6. **Substrat combinatoire universel & généralisation hors-distribution (OOD).** À partir de l'Étape 18 ([`SUBSTRAT-V2.md`](SUBSTRAT-V2.md)), ne plus empiler de module ou de canal dédié par palier ; privilégier des lois physiques et cognitives minimales combinatoires, et exiger des **tests hors-distribution** (objets, signatures ou situations inédits) dans `genofauna-lab score` pour distinguer adaptation réelle et réflexe figé.

## 3. Vue d'ensemble

| Étape | Statut | Démo / Preuve de fin |
| --- | --- | --- |
| 1. Fondations | ✅ | Le projet Rust + Unity compile, Unity charge la bibliothèque native Rust |
| 2. Monde 2D minimal | ✅ | Un monde 2D à énergie fermée, nourriture, physique et collisions qui tourne seul |
| 3. Créature faite à la main | ✅ | Une créature câblée à la main (Braitenberg) va vers la nourriture |
| 4. Visionneuse Unity 2D | ✅ | On rejoue et inspecte une simulation enregistrée (`.gfrj`) dans Unity |
| 5. Évolution et écosystème stable (**Jalon 1**) | ✅ | Proies et prédateurs spécialisés qui évoluent et coexistent durablement (**8/8 sur 40 h**, 0 réensemencement, 0 omnivore) |
| 6. Continent `2 × 2` & migrations (local) | ✅ | 4 îlots locaux aux biomes variés, migrations hybrides (*Stepping-Stone*), rééquilibrage des réservoirs, export autonome (JSON) |
| 7. Vie intérieure & mémoire récurrente | ✅ | **7a ✅** : faim, peur, fatigue + essoufflement ; **7b ✅** : mémoire récurrente multi-échelles CTRNN (`τ_i` évolutif) validée sur 140 h ([`PREUVES-ETAPE-7.md`](PREUVES-ETAPE-7.md)) |
| 8a. Temps réel interactif 2D (Unity 6.7) | ✅ | Branchement FFI temps réel dans Unity 6.7 (180–209 FPS), inspecteur vie intérieure + CTRNN, Top 10 Champions & bestiaire JSON ([`PREUVES-ETAPE-8a.md`](PREUVES-ETAPE-8a.md)) |
| 8b. Planète 3D & écologie profonde (**Jalon 2**) | ✅ | Grands espaces, terrain 3D, jour/nuit & saisons, créatures 3D articulées (143–233 FPS), flore diverse + DeltaNet, carapace/meutes/cri, vie aquatique & amphibie ([`Etape-8b.md`](Etape-8b.md)) |
| 9. Planète *Cubed Sphere* & faune aérienne | ✅ | **9a ✅** : Oiseaux & vol 3D ; **9b ✅** : Globe 6 faces + Planète 96 îlots + rendu 3D PBR ([`Etape-9.md`](Etape-9.md), [`PREUVES-ETAPE-9.md`](PREUVES-ETAPE-9.md)) |
| 10. Spéciation NEAT, cognition 10c, PBT & flore vivante (**Jalon 3**) | ✅ | **10a/10b/10c ✅** : reproduction sexuée NEAT, neuromodulation, camouflage, venin, olfaction, essaims, MODES ([`PREUVES-ETAPE-10.md`](PREUVES-ETAPE-10.md)) ; **PBT `genofauna-lab meta` ✅** (validation A/B `4/4` îlots sans béquille, ×4,2 carnivores, 101 espèces sur 40 h) ; **Thermomètre d'intelligence & tournois 10c ✅** ; **Sol vivant & flore co-évolutive N1+N2 ✅** (surpâturage, engrais carcasses, défense chimique relative, graines & endozoochorie) |
| 11. Plasticité synaptique générale (Hebb neuromodulé CTRNN) | ✅ | Règle d'Oja neuromodulée + rappel homéostatique sur CTRNN (`Genome::plasticite_hebb`, `Creature::neuromodulateur`), validée sur **48 h** (`3/4` îlots en `progression` MODES, `Δw = 0,052–0,070`, tournoi `×3,20`, `333/333` Rust, [`Etape-11.md`](Etape-11.md), [`PREUVES-ETAPE-11.md`](PREUVES-ETAPE-11.md)) |
| 12. Construction de niche physique : stockage, nids & objets | ✅ | Module `niche.rs` (saisie/dépôt `Energie(i64)`, nids/abris thermiques, protection caches, soin parental juvénile, hivers sévères 12b) + saut qualitatif 3D Unity (`1024×1024`, vent, forêt dense, glace polaire, hautes herbes, animations & nids 3D) ; validée sur **24 h** (`4/4` îlots en `progression` MODES, `40/40` nids, `3 636` dépôts, `19,8 %` porteurs, profondeur record `5,49`, `337/337` Rust, `37/37` Unity, [`Etape-12.md`](Etape-12.md), [`PREUVES-ETAPE-12.md`](PREUVES-ETAPE-12.md)) |
| 13. Communication multi-canaux, proto-langage & culture | ✅ | Module `culture.rs` (`SignalA/B`, `EcouteA/B`, `CapSignal`, imitation culturelle alignée & transfert `DeltaNet` anti-amnésie 13b, `StatsProtoLangage`) + test causal `genofauna-lab playback` & dictionnaires SVG ; validée sur **24 h** (`4/4` `progression`, `I(S;C) = 0,189 b` / pic `0,724 b`), **100 h continu** (complexité record `94,1`, `τ = 61,9 s`, `96 %` dialogue), **ablation 3 graines** et **playback causal** (`0,0 %` contrôle 12b vs **`54 %` / `CIC = 0,246 b`** en 13b, [`Etape-13.md`](Etape-13.md), [`PREUVES-ETAPE-13.md`](PREUVES-ETAPE-13.md)) |
| 14. Évolution ouverte SOTA, objectif **Palier 1** & mode Grille (distribué / cloud) | ✅ | **14a–14e ✅ & PALIER 1 ATTEINT par 100 % pure évolution** : mutations modulaires/symétriques, Bedau (`20/20`, `p < 10⁻⁵`), ablation `N = 5` (`19/20` MODES, `p = 2×10⁻⁵`), tournois `100 h` (`0 %` tuées), Mode Grille HTTP+JSON & dossier partagé, POET ouvert, audition stéréo bilatérale 14e (`CIC ×3,25`), **Méga-Run GCP `640,7 h` simulées** (`24` vCPUs, `11 760` échanges, `622 257` innovations Bedau, complexité pic `753,7`, `5/5` énergie exacte) et champion 100 % évolué [`genomes/champion-palier1-14e.json`](../genomes/champion-palier1-14e.json) (**`×5,92` survie**, **`CIC = 1,006 bit`**, `diff A/B = 98,8 pts`, `dir B = −0,093`, `359/359` Rust, [`Etape-14.md`](Etape-14.md), [`PREUVES-ETAPE-14.md`](PREUVES-ETAPE-14.md)) |
| 15. Socle « Grande Grille Citoyenne » & Score `IG` (`0 → 10 000`) | ✅ | **15a–15d ✅** : `genofauna-lab score` étalonné (`5a = 357`, `10c = 647`, `13b = 673`, `étalon = 1 093`, **`champion-palier1-14e = 1 439 IG`**, ablation plast. `+29,3 s`), relais v2 sécurisé & persistant (`--public --etat-dir`, `401`/`400`/`426`/`429`, `96` parcelles, anti-triche serveur `POST /soumettre-record`), `ureq`/`rustls` HTTPS natif, client 1-commande `genofauna-lab contribuer` (`--cpu`, `--horaires`), tableau de bord Web live (`GET /` + `/api/tableau-de-bord`), paquet Windows `2,76 Mo` & kit GCP Always Free `0 €/mois`, `370/370` Rust ([`Etape-15.md`](Etape-15.md), [`PREUVES-ETAPE-15.md`](PREUVES-ETAPE-15.md), [`GUIDE-GRILLE-CITOYENNE.md`](GUIDE-GRILLE-CITOYENNE.md)) |
| 16. Grande refonte 3D, client grand public 1-clic & site Web | ✅ | **16a–16d ✅** : FFI stéréo/Hebb/sol vivant + `gf_archipel_importer_genome_json` (énergie exacte), rendu 3D comportemental (ondes `SigA/B`, pavillons stéréo, Hebb, meutes, abri thermique nids, sol vivant) + `ReglagesGraphiques3D`, **migration 100 % UI Toolkit hors IMGUI** (`0` `OnGUI` dans `Planete3D`) avec inspecteur cérébral CTRNN vectoriel zoomable (`Painter2D`), jauge `IG`, radar 6 axes, tutoriel doux, connexion live Grille + injection 1-clic Hall of Fame + worker intégré, portail Web vitrine `web/` (CORS `OPTIONS`), build Windows autonome `Genofauna-Windows-x64.zip` (`43,48 Mo`, `Genofauna.exe` + `genofauna-lab.exe` embarqué), scripts Linux/macOS/Inno Setup & CI release (`373/373` Rust, `39/39` Unity EditMode, [`Etape-16.md`](Etape-16.md), [`PREUVES-ETAPE-16.md`](PREUVES-ETAPE-16.md)) |
| 17. Paliers 2 & 3 (Mémoire sociale, Outils simples), Généralisation OOD & SIMD CPU | ✅ | **`17a–17c` ✅** : SIMD AVX2/SSE2 + grilles plates (`×1,47` bit-à-bit exact), `memoire_sociale.rs` + `outils.rs` stéréo bilatérale, épreuves OOD `palier2`/`palier3` (dont V2.3 `ObjetPhysique`), **`1 317 IG` en 30 h sur 1 PC**, et **première validation 100 % évolutive Palier 3 Outils OOD (`100,0/100` sur `10/10` graines OOD, `0,0 u` ablation)** sur [`genomes/champion-outils-palier3-18ab.json`](../genomes/champion-outils-palier3-18ab.json) + second nœud `70,0/100` (`408/408` Rust, [`Etape-17.md`](Etape-17.md), [`PREUVES-ETAPE-17.md`](PREUVES-ETAPE-17.md)) |
| 18. Substrat évolutif V2 (Cerveau méta-plastique, Fast Weights, Physique combinatoire, Modularité protégée) & Palier 4 | ✅ | **`18a–18d` ✅** ([`SUBSTRAT-V2.md`](SUBSTRAT-V2.md), [`PREUVES-ETAPE-18.md`](PREUVES-ETAPE-18.md)) : V2.1 méta-plasticité ABCD + traces d'éligibilité + neuromodulateurs internes (record ablation `+67,1 s`), V2.2 *Fast Weights* + signatures individuelles, V2.3 `ObjetPhysique` unifié + `palier4` (`4 000–4 999 IG`), V2.4 spectre vocal 3 bandes + observation comportementale + modularité protégée anti-*bloat* (`73–118` câbles vs `208`) + SIMD SoA AVX2. Validé sur `2 566` h-îlots GCP Spot (`377 969` innovations Bedau, `100 %` énergie exacte, records POET **`870,1`** complexité / **`1,019 bit`** IM) : **première validation 100 % évolutive Palier 4 Coopération sur objet lourd OOD (`82,9/100` sur `10/10` graines OOD, `100 %` duo / `0 %` solo / `0 %` partenaire figé)** sur [`genomes/champion-coop-palier4-18v2.json`](../genomes/champion-coop-palier4-18v2.json) + 2e confirmation indépendante `82,1/100` en Polaire *(GPU `wgpu` reporté à l'Étape 19)* |
| 19. Unification cumulative (P1+P2+P3+P4), Accélération GPU & Programme de recherche Paliers 5 → 8 | 🎯 | Franchir le **Palier 2 OOD *Fast Weights*** (`Δd ≥ 1,50 u` sous ablation), réunir **P1+P2+P3+P4** dans un même génome champion `IG`, activer l'accélération GPU (`wgpu`), puis explorer le **Palier 5** (cliquet culturel *cross-fostering* ≥ 5 gén.) et la **recherche ouverte Paliers 6 → 8** sur la Grande Grille Citoyenne |
| 20. Horizon lointain — Étoile Polaire « Proto-Humain » (Palier 9), VR & mondes virtuels | ⏳ | Question de recherche ouverte à long terme (**Palier 9 `≥ 9 000 IG`**), sanctuaire VR solo à échelle humaine, domestication sur plusieurs générations, runtime gratuit et catalogue d'espèces pour jeux et mondes virtuels |

---

## 4. Échelle officielle des 10 Paliers cognitifs — Indice Genofauna (`IG 0 → 10 000+`)

Pour piloter scientifiquement l'évolution et mobiliser la **Grande Grille Citoyenne**, la progression est mesurée sur une **échelle logarithmique en difficulté de type Richter / Elo** allant de **`0` à `10 000+ IG`** (`1 000` points par palier : le chiffre des milliers indique directement le Palier franchi).

### Principes de mesure (strictement agnostiques, anti-triche & double suivi)
- **Zéro point pour le *bloat*** : l'`IG` ne récompense pas le nombre brut de neurones mais uniquement des **épreuves comportementales causales reproductibles** (`genofauna-lab score` / `palierN`).
- **Deux repères complémentaires sans dilution (instaurés après l'Étape 18)** :
  1. **Intelligence générale cumulative (`IG 0 → 10 000+`, verrou strict)** : mesure un **même génome** franchissant cumulativement les paliers `0 → k` (`1 000 × k → 1 000 × k + 999`, `+0..500` maîtrise + `+500..999` pré-émergence). **Record officiel actuel : `3 396 IG` (Palier 3 cumulatif : `P1 vocal ✓ · P2 social ✓ · P3 outil ✓`)** sur [`genomes/champion-palier3-cumul-19e.json`](../genomes/champion-palier3-cumul-19e.json) (`+6` fratries validées `3 328–3 391 IG`, [`PREUVES-ETAPE-19e-PALIER3-CUMUL.md`](PREUVES-ETAPE-19e-PALIER3-CUMUL.md) ; anciens records : `2 348 IG` Palier 2 sur `champion-social-palier2-19c.json`, `1 439 IG` Palier 1 sur `champion-palier1-14e.json`).
  2. **Badges isolés OOD par palier (`BadgesPaliers` dans `genofauna-lab score`)** : suit fidèlement l'évolution arborescente du Substrat V2 (lignées spécialistes réussissant indépendamment une épreuve causale OOD) sans jamais diluer l'`IG` cumulatif. Badges OOD validés (**`4/4` atteints !**, `10/10` graines, `0,0 u` / `100 %` ablation) : **P1 Vocal ✅ (`1 439 IG`) · P2 Social *Fast Weights* ✅ (`67,3/100`, `Δd = +4,99 u`, [`PREUVES-ETAPE-19a-PALIER2.md`](PREUVES-ETAPE-19a-PALIER2.md)) · P3 Outils simples ✅ (`100,0/100`) · P4 Coopération sur objet lourd ✅ (`82,9/100` symétrique)**.
- **Recalibrage empirique des coûts Cloud GCP Spot (post-Substrat V2)** : fondé sur **5 Méga-Runs GCP Spot achevés** (`5 691` h-îlots cloud = **`6 239` h-îlots documentées** avec les runs locaux, `1 302 897` innovations Bedau, `100 %` énergie exacte) sur `24` vCPUs Spot `c2d-highcpu-8` (`~0,25 €/h réelle`, `~150–170` h-îlots/h réelle, soit **`~0,0016 € / heure-îlot`** sur V2 complet + SIMD AVX2). **Enseignement majeur :** sur le Substrat V2, les capacités *isolées* Palier 3 (outils) et Palier 4 (coopération symétrique) ont émergé en seulement `~600–700` h-îlots (`~1,50–3 €` Spot !), bien en dessous des estimations pré-V2 — tandis que la **réunion cumulative P1+P2+P3+P4 + rôles asymétriques** reste le vrai défi multi-milliers d'heures. *Au-delà du Palier 5, ces ordres de grandeur restent indicatifs à ±1 facteur 10.*

| Palier | Tranche `IG` *(log)* | Verrou cognitif unique *(100 % causal OOD)* | Archétype biologique | Effort calcul estimé *(h-îlots isolé vs cumul.)* | Coût recalibré **GCP Spot** *(V2 + SIMD)* | Équivalent **Grille Citoyenne** *(PC volontaires, 8 h/nuit)* | Statut Cumul. `IG` / Isolé OOD |
|---|---:|---|---|---:|---:|---:|:---:|
| **0** | **`0 – 999`** | Survie écologique, mémoire individuelle (`CTRNN`), apprentissage en vie (`DeltaNet`/V2.1), nids | Insecte / Poisson | `10¹ – 10² h` | **`< 1 €`** | `1` PC × `1–2 h` | **✅ Cumul. / ✅ Isol.** |
| **1** | **`1 000 – 1 999`** | **Communication causale** multi-canaux (`CIC ≥ 0,30 b`, `SigA ≠ SigB`, directionnalité stéréo) | Oiseau grégaire | `~10² – 2×10³ h` | **`~1 – 5 €`** *(mesuré : `~3–4 €`)* | `1` PC × `1–2` nuits | **✅ `1 439 IG` / ✅ P1** |
| **2** | **`2 000 – 2 999`** | **Mémoire sociale & reconnaissance individuelle** *(V2.2c Fast Weights OOD : `Δd ≥ 1,50 u`, ablation `≥ 80 %`)* | Rongeur social / Corvidé | Isol. **`~607 h`** *(mes.)* · Cumul. **`~607 h`** *(mes. P1+P2 !)* | **Isol. `~1,50 €`** · Cumul. **`~1,50 €`** | `5–10` PC × `1` sem. | **✅ `2 348 IG` / ✅ P2 `67,3/100` (`+4,99 u`)** |
| **3** | **`3 000 – 3 999`** | **Manipulation d'objets & outil simple** *(V1/V2.3 OOD, `≥ 50 %` cassage, `0,0 u` ablation)* | Loutre / Pieuvre / Corvidé | Isol. **`~700 h`** *(mes.)* · Cumul. **`~1 235 h`** *(mes. P1+P2+P3 !)* | **Isol. `~2 €`** · Cumul. **`~2 €`** | `15` PC × `2` sem. | **✅ `3 396 IG` / ✅ P3 `100/100`** |
| **4** | **`4 000 – 4 999`** | **Coopération sur objet lourd & rôles différenciés** *(V2.3 OOD, double ablation `≥ 80 %`)* | Loup / Orque / Chimpanzé | Isol. **`~624 h`** *(mes. sym.)* · Cumul. asym. `~10⁵ h` | **Isol. `~2 €`** · Cumul. `~200 – 1 500 €` | `50` PC × `1` mois | **Cumul. 🎯 / ✅ P4 `82,9/100` *(sym.)*** |
| **5** | **`5 000 – 5 999`** | **Culture cumulative (« cliquet culturel »)** *(amélioration sur ≥ 5 générations prouvée par cross-fostering)* | Cétacé / Corbeau calédonien | `~5×10⁵ – 2×10⁶ h` | **`~2 000 – 15 000 €`** | `300` PC × `2` mois | 🔭 Étape 19 |
| **6** | **`6 000 – 6 999`** | **Langage compositionnel & référence déplacée** *(combiner 2 signaux = sens nouveau ; évoquer l'absent)* | Primate avancé / Perroquet gris | `~2×10⁶ – 10⁷ h` | **`~15 k€ – 150 k€`** | `1 000` PC × `6` mois | 🔭 Recherche |
| **7** | **`7 000 – 7 999`** | **Outils composites en chaîne & planification différée** *(fabriquer A pour obtenir B ; anticiper un besoin)* | Homininé archaïque | `~10⁷ – 10⁸ h` | **`~150 k€ – 2 M€`** | `3 000` PC × `1` an | 🔭 Recherche |
| **8** | **`8 000 – 8 999`** | **Théorie de l'esprit, enseignement actif & normes** *(tromperie selon champ de vision d'autrui, démonstration aux jeunes)* | Hominidé tardif | `~10⁸ – 5×10⁸ h` | **`~2 M€ – 15 M€`** | `10 000` PC × `1–2` ans *(avec GPU)* | 🔭 Recherche |
| **9** | **`9 000 – 10 000+`** | **★ Horizon Proto-Humain** *(division stable du travail, échange, culture technique & symbolique cumulative, aménagement territorial)* | **Proto-Humain** *(étoile polaire)* | `> 10⁹ h` | **`> 20 M€`** *(irréaliste en cloud solo)* | **Grille mondiale + GPU + percées algo** | ★ Horizon ultime |

*(Constat clé & réalisme scientifique : la puissance de calcul seule ne débloque pas les paliers supérieurs sans un substrat combinatoire expressif ([`SUBSTRAT-V2.md`](SUBSTRAT-V2.md)). Nous distinguons explicitement trois régimes : **Paliers 0–4**, objectifs d'ingénierie évolutive réalistes avec le socle actuel + Substrat V2 + Grille Citoyenne ; **Palier 5**, jalon scientifique ambitieux ; **Paliers 6–9**, programme de recherche ouverte à long terme, non garanti par la seule montée en calcul.)*

---

## 5. Détail des étapes (11 à 20)

### Étape 11 — Plasticité synaptique générale (Hebb neuromodulé sur CTRNN)

**Objectif :** dépasser le cadre des poids figés à la naissance (et du seul `DeltaNet` `4 × 4` sur la flore) pour que les créatures **apprennent de vrais comportements moteurs, de chasse, de fuite et sociaux au cours de leur vie**.

- **Câbles plastiques évolutifs :** chaque câble du génome peut porter des coefficients de plasticité hebbienne (règle ABCD / Oja bornée), modulés par un signal de neuromodulation interne (variation d'énergie, pic de peur, satiété).
- **Compromis métabolique :** la plasticité synaptique a un coût énergétique afin de n'être sélectionnée que là où elle apporte un avantage cognitif réel.
- **Validation :** ablation avec/sans plasticité sur runs longs + thermomètre d'intelligence + tournois inter-époques démontrant une adaptation rapide à un biome inconnu ou à un nouveau prédateur.

### Étape 12 — Construction de niche physique : stockage, nids & manipulation d'objets

**Objectif :** franchir le verrou cognitif identifié sur le SOTA (*JaxLife*) — donner à la faune la capacité de **modifier physiquement son environnement local** pour déclencher planification et mémoire spatiale longue.

- **Transport & stockage de nourriture :** sortie motrice de saisie/dépôt permettant de constituer des caches énergétiques (utiles face aux saisons asymétriques et au surpâturage), en conservation exacte `Energie(i64)`.
- **Nids & abris :** zones construites/entretenues offrant un abri aux juvéniles ou un repère thermique la nuit/en polaire, créant un attachement spatial et une défense territoriale.
- **Validation :** émergence spontanée de caches saisonnières ou de nids, allongement mesuré des constantes de temps `τ` du CTRNN et hausse de la profondeur cérébrale.

### Étape 13 — Communication multi-canaux, proto-langage & culture émergente

**Objectif :** faire émerger une **intelligence collective et culturelle** dépassant le simple cri scalaire.

- **Signaux multi-canaux :** 2 à 3 canaux vocaux/visuels continus émis et perçus, permettant l'émergence de signaux différenciés (ex. prédateur aérien vs terrestre, ressource riche, ralliement de meute).
- **Imitation & transmission culturelle :** couplage entre observation des alliés, signaux et plasticité synaptique (Étape 11) pour qu'une innovation comportementale se propage horizontalement au sein d'une espèce et se transmette aux juvéniles.
- **Validation :** mesure d'information mutuelle entre signaux émis, contexte écologique et réaction des receveurs (preuve objective d'un proto-langage fonctionnel).

### Étape 14 — Évolution ouverte SOTA, objectif « Palier 1 » & mode Grille (distribué multi-PC / GPU)

**Objectif :** casser définitivement les plafonds d'échelle d'un seul PC en passant à une **grille distribuée** d'écosystèmes co-évolutifs, franchir par **pure évolution** le cap du **Palier 1** *(insecte social avancé / oiseau grégaire : dialectes causaux différenciés, culture cumulative, coordination spatiale)* et prouver que Genofauna surpasse le SOTA.

- **Mode Grille distribué :** connexion asynchrone de plusieurs nœuds/PC faisant tourner chacun des continents ou îlots aux conditions variées, avec échanges de migrants (`CreatureExportee` JSON) et de génomes d'espèces via files d'attente réseau.
- **Méta-évolution POET/PBT distribuée & mutations modulaires :** extension de `genofauna-lab meta` en boucle ouverte multi-îlots (transfert d'espèces entre environnements de difficulté croissante) + pistes de mutations structurelles symétriques/modulaires pour franchir les vallées combinatoires identifiées à l'Étape 13.
- **Portage des noyaux chauds (optionnel GPU / SIMD)** si nécessaire pour multiplier les populations et la vitesse simulée.
- **Critères de validation SOTA & Palier 1 (strictement agnostiques, sans aucun comportement scripté) :**
  1. **Battre le « Boss » fait main (`genomes/etalon-palier1.json`) sur les deux tableaux** : en survie/duel écologique *(déjà atteint `×4,5`)* **et** en richesse communicationnelle causale par pure évolution (**`CIC causal ≥ 0,30 bit`**, différenciation causale prouvée entre `SigA` et `SigB`, et effet directionnel net via `CapSignal` dans au moins un biome) ;
  2. **Preuve d'open-endedness académique** : **activité évolutive de Bedau** positive, **tournois inter-époques** (`t_fin` bat `t_début` sur `≥ 100 h`) et **étude d'ablation multi-graines (`N ≥ 5`)** statistiquement significative.
- **Horizon recherche ultérieur (« Palier 2 » — corvidé / petit mammifère social) :** *après* validation du Palier 1 en mode Grille, extension optionnelle vers une physique combinatoire (objets/matériaux manipulables), une mémoire sociale individuelle et un proto-langage compositionnel.

### Étape 15 — Socle « Grande Grille Citoyenne » (*Genofauna@Home*) & Score `IG`

**Objectif :** transformer le mode Grille privé de l'Étape 14 en une **infrastructure collaborative publique, sécurisée et anti-triche**, capable de fédérer des contributeurs autour de la jauge mondiale `IG` avant même la sortie du grand client 3D.

- **Relais public sécurisé & persistant :** HTTPS/TLS, authentification légère par jeton de contributeur, stockage persistant (SQLite/PostgreSQL) des files de migrants, parcelles planétaires et records, *rate-limiting* et quarantaine anti-spam.
- **Échelle officielle `genofauna-lab score` (`IG 0 → 10 000`) & anti-triche déterministe :** calcul reproductible du score `IG`, rejeu/vérification serveur des lignées candidates à un record (`proof-of-evolution` s'appuyant sur `ChaCha8Rng`) pour empêcher tout génome bricolé à la main.
- **Client worker léger multi-OS :** binaire autonome Windows/Linux/macOS (sans Unity requis), versionnage strict du protocole, réglage simple du budget CPU et des plages horaires (« tourner la nuit »).
- **Tableau de bord web live (v1) :** jauge mondiale de l'Indice Genofauna `IG`, progression vers le Palier suivant, carte des nœuds actifs et Hall of Fame des découvreurs.

### Étape 16 — Grande refonte 3D, client grand public 1-clic & site Web

**Objectif :** sublimer le rendu 3D et l'expérience utilisateur en **branchant Unity en direct sur la Grande Grille Citoyenne et la jauge `IG`**, afin d'attirer des milliers de passionnés.

- **Refonte 3D & UI majeure :** rendu haute fidélité des comportements (transport de nourriture, caches, nids, communication stéréo multi-canaux, flore évolutive, sol vivant, chasse en meute, embuscades), anatomies/animations enrichies, interface moderne hors IMGUI avec inspecteur cérébral zoomable et jauge `IG` temps réel.
- **Jeu complet & distribution 1-clic :** tutoriel doux, réglages graphiques, mode *« Contribuer à la Grille »* intégré, installeurs Windows/macOS/Linux *(socle Windows `Genofauna.exe` + sauvegarde/accueil déjà posé)* et site Web vitrine communautaire.

### Étape 17 — Paliers 2 & 3 (Mémoire sociale, Outils simples), Généralisation OOD & SIMD CPU *(✅ Accompli)*

**Objectif :** multiplier le débit de calcul sur PC volontaire tout en validant proprement les **Paliers 2 et 3** sur les briques opt-in actuelles, et instaurer des contrôles de généralisation hors-distribution (OOD) ([`PREUVES-ETAPE-17.md`](PREUVES-ETAPE-17.md)).

- **`17a` — Accélération SIMD CPU bit-à-bit exacte (`✅`) :** filtrage SoA AVX2/SSE2 des granules + grilles spatiales plates pour les signaux vocaux et cris (`×1,47` sur monde dense, empreintes 100 % inchangées).
- **`17b` — Palier 2 (`2 000 – 2 999 IG`, socle + OOD ✅) :** reconnaissance individuelle à courte portée et mémoire sociale (`memoire_sociale.rs` + perception stéréo bilatérale), dilemme kleptoparasitisme / cohésion d'alliés, épreuve `genofauna-lab palier2` avec ablation OOD à signatures permutées.
- **`17c` — Palier 3 (`3 000 – 3 999 IG`, OOD isolé VALIDÉ ✅ `100,0/100`) :** objets neutres manipulables (`outils.rs` + perception stéréo bilatérale) et épreuve OOD `genofauna-lab palier3` (étendue aussi à V2.3 `ObjetPhysique`) ; première validation 100 % évolutive sur [`genomes/champion-outils-palier3-18ab.json`](../genomes/champion-outils-palier3-18ab.json) (`10/10` graines OOD, `0,0 u` ablation) + confirmations indépendantes (`70/100` et `90,8/100`).

### Étape 18 — Substrat évolutif V2 & Palier 4 *(✅ Accompli)*

**Objectif :** remplacer l'empilement de modules ad hoc par palier par un **substrat minimal universel et combinatoire** ([`SUBSTRAT-V2.md`](SUBSTRAT-V2.md), [`PREUVES-ETAPE-18.md`](PREUVES-ETAPE-18.md)) — 100 % opt-in, conservation exacte `Energie(i64)`, déterminisme strict — rendant les Paliers 4 → 8 physiquement et cognitivement accessibles sans jamais scripter un comportement.

- **`18a` (V2.1 — Cerveau méta-plastique ✅) :** plasticité locale hétérogène ABCD + traces d'éligibilité $e_{ij}$ + neuromodulateurs internes ; record causal d'apprentissage intra-vie `+67,1 s` sous ablation.
- **`18b` (V2.2 — *Fast Weights* & signatures individuelles ✅) :** mémoire associative interne compacte en cache L1 (`4–8` emplacements) + signatures individuelles perceptibles + protocole OOD `palier2` sans `memoire_sociale.rs` (adoption `76–93 %`, pré-émergence `P2 = 0,36`).
- **`18c` (V2.3 — Physique combinatoire unifiée & Palier 4 `4 000 – 4 999 IG` ✅) :** `ObjetPhysique` unifié + 3 actions génériques (`Prehension`, `Impulsion`, `Liaison`) + `genofauna-lab palier4` à double ablation ; première validation 100 % évolutive sur [`genomes/champion-coop-palier4-18v2.json`](../genomes/champion-coop-palier4-18v2.json) (`100 %` duo / `0 %` solo / `0 %` figé, `82,9/100` coopération symétrique) + confirmation indépendante `82,1/100` en Polaire.
- **`18d` (V2.4 — Spectre vocal continu, modularité & SIMD SoA AVX2 ✅) :** spectre vocal continu stéréo 3 bandes, observation comportementale, modules cérébraux protégés + élagage anti-*bloat* (`73–118` câbles vs `208`), et `ObjetsPhysiquesSoA` AVX2 8-wide bit-à-bit exact. *(Accélération GPU `wgpu` reportée à l'Étape 19.)*

### Étape 19 — Unification cumulative (P1+P2+P3+P4), Accélération GPU & Programme de recherche Paliers 5 → 8 *(🎯 Prochaine étape)*

**Objectif :** réunir les capacités isolées V2 dans un même génome champion cumulatif (dépasser `1 439 IG`), activer l'accélération GPU (`wgpu`, `×5` à `×30`) et explorer les grands paliers cognitifs sur la **Grande Grille Citoyenne** :

- **Palier 2 OOD *Fast Weights* & cumulatif P1+P2 (`✅` Validé, `19a–19d`) :** validé à **`67,3/100`** (`Δd = +4,99 u`, **`100,0 %` chute d'ablation**, `10/10` graines OOD contre-balancées, `+6` fratries) **et `2 348 IG` (`P1+P2`)** sur [`genomes/champion-social-palier2-19c.json`](../genomes/champion-social-palier2-19c.json) ([`PREUVES-ETAPE-19a-PALIER2.md`](PREUVES-ETAPE-19a-PALIER2.md)) ; record ablation plasticité `+194,5 s` sur `unif19d`.
- **Palier 3 cumulatif `P1 + P2 + P3` (`✅` Validé, `19e` — `3 396 IG` !) :** `config/etape19e-unification-niches.toml` (`seuil_speciation = 2,0`, 4 niches spécialisées, `POP_MODE=unif19e`, `~1 235` h-îlots, records POET **`1 181,2`** complexité / **`1,323 bit`** IM) produit **`7` lignées cumulatives Palier 3 (`3 328–3 396 IG`, `5/5` confirmées sur `10/10` graines OOD)** menées par [`genomes/champion-palier3-cumul-19e.json`](../genomes/champion-palier3-cumul-19e.json) ([`PREUVES-ETAPE-19e-PALIER3-CUMUL.md`](PREUVES-ETAPE-19e-PALIER3-CUMUL.md)).
- **Unification cumulative `P1 + P2 + P3 + P4` (`4 000 – 4 999 IG` — Suivant, `19f`) :** fusionner `champion-palier3-cumul-19e.json` (`3 396 IG`) avec `champion-coop-palier4-18v2.json` (`82,9/100`) via `config/etape19f-unification-p4.toml` (`POP_MODE=unif19f`), puis viser les rôles asymétriques.
- **Palier 5 (`5 000 – 5 999 IG` — jalon scientifique) :** culture cumulative (« cliquet culturel ») prouvée par protocole causal de *cross-fostering* sur `≥ 5` générations.
- **Palier 6 (`6 000 – 6 999 IG` — recherche ouverte) :** langage compositionnel (généralisation *zero-shot* de combinaisons de signaux) et référence spatiale/temporelle à l'absent.
- **Palier 7 (`7 000 – 7 999 IG` — recherche ouverte) :** physique d'assemblage d'outils composites en chaîne (fabriquer A pour obtenir B) et planification multi-étapes différée.
- **Palier 8 (`8 000 – 8 999 IG` — recherche ouverte) :** théorie de l'esprit élémentaire (tromperie selon le champ de vision d'autrui), enseignement actif coûteux aux juvéniles et normes sociales.

### Étape 20 — Horizon lointain : Étoile Polaire « Proto-Humain » (Palier 9), Sanctuaire VR & mondes virtuels *(⏳ Horizon)*

- **Étoile Polaire — Palier 9 (`9 000 – 10 000+ IG`) :** question de recherche ouverte à long terme autour d'une proto-civilisation émergente minimale (division stable du travail, échange/partage, savoir-faire technique et langage symbolique cumulatifs, aménagement coordonné d'un territoire).
- **Sanctuaire VR solo :** rencontre à échelle humaine en réalité virtuelle (OpenXR) avec des champions issus de la Grande Grille.
- **Domestication & mondes virtuels :** sélection de lignées par l'humain, mémoire individuelle des humains, runtime Unity/Unreal et catalogue ouvert d'espèces pour jeux vidéo et mondes virtuels.
