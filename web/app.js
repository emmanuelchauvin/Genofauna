// Genofauna — Portail Web Communautaire (Étape 16)
// Thermomètre vertical des 10 Paliers, Mode Clair/Sombre, FR/EN et live API Grille.

(() => {
  const I18N = {
    fr: {
      nav_thermo: "Thermomètre IG",
      nav_gallery: "Aperçu 3D",
      nav_grid: "Planète 96 & Hall of Fame",
      nav_dl: "Télécharger 1-clic",
      nav_science: "Science",
      nav_join: "Rejoindre",
      gal_eyebrow: "CLIENT 3D TEMPS RÉEL (UNITY 6.7 LTS + CŒUR RUST)",
      gal_title: "Observer l'émergence en direct : d'un organisme sans câble à la communication causale",
      gal_hint: "Cliquez sur une capture pour agrandir",
      em1_t: "Gén. 0 · Départ sans câble",
      em1_d: "Les organismes démarrent sans aucun câblage neuronal et dérivent dans un monde à énergie fermée.",
      em2_t: "Survie & spéciation",
      em2_d: "Les mutations relient yeux et moteurs ; proies, prédateurs et spécialistes des biomes divergent.",
      em3_t: "Mémoire & abris",
      em3_d: "Cerveaux récurrents, apprentissage en cours de vie, caches et nids thermiques apparaissent.",
      em4_t: "Communication causale",
      em4_d: "Deux signaux stéréo distincts émergent et passent des tests causaux de playback (1 439 IG).",
      gal_t1: "★ Palier 1 · Ondes stéréo & Grille IG",
      gal_t2: "Biomes Polaire & Savane · Espèces MODES",
      gal_t3: "Écosystème aquatique · Top 10 & Nids",
      shots: [
        { img: "images/palier1-stereo.jpg", title: "Champions Palier 1 (14e Stéréo) — Communication causale en direct", desc: "Créatures 100 % évoluées échangeant des signaux stéréo SigB (anneaux cyan), cerveaux CTRNN à 99 câbles inspectables en direct et jauge mondiale IG connectée." },
        { img: "images/polaire-3d.jpg", title: "Biomes Polaire & Savane 3D — Spéciation & Télémétrie MODES", desc: "Reliefs PBR 3D, cycle jour/nuit et saisons, nids abrités, carnet des espèces émergentes et inspecteur neuronal vectoriel zoomable." },
        { img: "images/ecosysteme-lac.jpg", title: "Écosystème aquatique — Top 10 filtrable & comportements émergents", desc: "Vie aquatique, amphibie et terrestre co-évoluant sous conservation exacte de l'énergie, avec recherche #ID et filtres Herbivores / Omnivores / Carnivores / Signaux." }
      ],
      hero_title: 'Faisons émerger l\'intelligence,<br /><span class="grad">100 % par évolution.</span>',
      hero_lead: '<strong>Genofauna</strong> est une planète 3D vivante alimentée par une <strong>Grande Grille Citoyenne</strong> (<em>Genofauna@Home</em>). Aucun comportement n\'est programmé : corps, cerveaux, mémoire, abris et communication émergent de zéro sous conservation stricte de l\'énergie.',
      hero_sci_link: "Chercheur ou développeur ? Consulter nos protocoles, ablations et benchmarks reproductibles →",
      cta_client: "⬇ Télécharger le client 3D (Windows · 44 Mo)",
      cta_worker: "⚡ Contribuer en 1 clic (Win / Linux / Mac)",
      kpi_ig_lbl: "Record cumulatif IG vérifié",
      kpi_hours_lbl: "Heures-îlots simulées",
      kpi_bedau_lbl: "Innovations adaptatives",
      kpi_parcels_lbl: "Parcelles Grille live",
      radar_eyebrow: "CHAMPION MONDIAL EN TITRE",
      ax_eco: "Écologie", ax_adapt: "Adaptation", ax_comm: "Communication",
      ax_soc: "Social", ax_outil: "Outils / Niche", ax_cult: "Culture",
      btn_connect: "Connecter",
      thermo_eyebrow: "INDICE EXPÉRIMENTAL DES 10 PALIERS",
      ood_eyebrow: "BADGES ISOLÉS OOD VALIDÉS (SUBSTRAT V2 · 10/10 GRAINES)",
      ood_p1: "P1 Vocal ✓ 1 439 IG",
      ood_p2: "P2 Social ✓ 67,3/100",
      ood_p3: "P3 Outils ✓ 100/100",
      ood_p4: "P4 Coop ✓ 82,9/100",
      thermo_note: "L'IG cumulatif (0 → 10 000+) exige qu'un même génome franchisse simultanément tous les paliers jusqu'à k (record : 3 396 IG, Palier 3 : P1+P2+P3). Les badges OOD suivent en parallèle les lignées spécialistes du Substrat V2 validées sous ablation stricte, sans diluer l'IG.",
      grid_eyebrow: "GRANDE GRILLE CITOYENNE EN DIRECT",
      grid_title: "Planète 96 parcelles & Hall of Fame anti-triche",
      gs_ref_lbl: "RECORDS DE RÉFÉRENCE VÉRIFIÉS",
      gs_live_lbl: "SESSION LIVE DU RELAIS PUBLIC",
      gs_open_relay: "Ouvrir le relais live ↗",
      gs_ref_text: "3 396 IG cumul. (P1+P2+P3) · 4/4 OOD (P2 67,3 · P3 100 · P4 82,9) · 9 224 h-îlots",
      gs_live_text: (ig, n, p, h, b) => `${formatInt(ig)} IG max relais · ${n} nœuds · ${p}/96 parcelles · ${h.toFixed(1)} h · ${formatInt(b)} Bedau`,
      gs_live_offline: "Relais hors ligne — affichage de la référence vérifiée",
      tag_ref: "Réf",
      tag_live: "Live",
      btn_refresh: "↻ Rafraîchir",
      parcels_title: "Carte des 96 parcelles planétaires",
      leg_active: "Active (worker)", leg_savane: "Savane", leg_foret: "Forêt", leg_polaire: "Polaire", leg_aride: "Aride",
      hof_title: "★ Hall of Fame vérifié",
      th_discoverer: "Découvreur", th_score: "Score IG", th_metrics: "CIC / Survie", th_genome: "Génome",
      dl_eyebrow: "DISTRIBUTION 1-CLIC MULTI-PLATEFORMES",
      dl_title: "Observer la planète 3D ou prêter son CPU la nuit",
      dl1_badge: "Recommandé · Client Complet 3D",
      dl1_title: "Genofauna 3D (Windows 64-bit)",
      dl1_desc: "Planète 96 îlots connectée à la Grille, Vitrine Palier 1, Fiche Personnage 3D sur socle tournant, ondes stéréo SigA/SigB, inspecteur cérébral zoomable et mode « Contribuer » intégré.",
      dl1_li1: "Double-clic sur <code>Genofauna.exe</code> (zéro dépendance)",
      dl1_li2: "Observez votre propre parcelle Grille & injectez les champions en 3D",
      dl1_li3: "<code>genofauna-lab.exe</code> embarqué pour la Grille",
      dl1_btn: "⬇ Télécharger Genofauna-Windows-x64.zip (44 Mo)",
      dl2_badge: "Worker Léger · ~3 Mo",
      dl2_title: "Genofauna@Home (Win / Linux / macOS)",
      dl2_desc: "Binaire Rust autonome sans carte graphique requise. Choisissez votre budget CPU (50 %) et une plage nocturne (23:00-07:00) pour faire évoluer votre parcelle.",
      dl2_btn: "⬇ Télécharger le Worker ZIP (Windows · ~3 Mo)",
      btn_copy: "📋 Copier la commande",
      btn_copied: "✓ Commande copiée !",
      btn_customize: "⚙ Personnaliser",
      btn_guide: "📖 Guide complet",
      jm_eyebrow: "DÉMARRAGE GUIDÉ EN 30 S · ZÉRO COMPTE REQUIS",
      jm_title: "Rejoindre la Grande Grille Citoyenne",
      jm_sub: "Votre PC s'inscrit automatiquement auprès de grid.genofauna.com, reçoit une parcelle libre parmi 96 et fait évoluer des lignées sous conservation exacte de l'énergie.",
      jm_tab_client: "🌍 Client 3D + Grille (Windows)",
      jm_tab_worker: "⚡ Worker léger / Nuit (Win / Linux / Mac)",
      jm_c1_t: "Téléchargez et dézippez le client 3D",
      jm_c1_d: "Aucune installation : double-cliquez sur <code>Genofauna.exe</code>. Le worker Grille (<code>genofauna-lab.exe</code>) est déjà inclus.",
      jm_c2_t: "Ouvrez l'onglet Grille et cliquez sur Démarrer",
      jm_c2_d: "Appuyez sur <code>G</code> (ou cliquez <strong>◇ Grille</strong>), saisissez votre pseudo, votre budget CPU et cliquez <strong>► Démarrer ma contribution</strong>.",
      jm_c3_t: "Observez votre vraie parcelle Grille en 3D",
      jm_c3_d: "Votre parcelle s'allume en direct sur Planète 96. Cliquez sur « Observer ma parcelle Grille » à tout moment pour voir la faune réelle évoluée par votre PC.",
      jm_lbl_handle: "Pseudo public (Hall of Fame & carte)",
      jm_lbl_cpu: "Plafond CPU",
      jm_lbl_night: "Plage nocturne uniquement",
      jm_win_note: "Dézippez & double-cliquez <code>Contribuer.bat</code>, ou lancez dans PowerShell :",
      jm_foot_note: "Jeton sauvegardé dans identite.json · Pause et reprise à tout moment.",
      jm_btn_map: "Voir la carte live →",
      dl3_badge: "Communauté & Open Science",
      dl3_title: "Linux, macOS & Communauté",
      dl3_desc: "Moteur 100 % déterministe (ChaCha8Rng), reproductible bit à bit. Hébergez un relais communautaire à 0 €/mois ou rejoignez la communauté des explorateurs.",
      dl3_li3: "Discord officiel & comptes contributeurs (bientôt)",
      btn_roadmap: "🗺 Feuille de route complète",
      sci_eyebrow: "RIGUEUR SCIENTIFIQUE & ANTI-TRICHE",
      sci_title: "Mesurer avant de conclure : zéro script, zéro bloat",
      s1_t: "IG cumulatif & badges OOD",
      s1_d: "Record cumulatif <strong>3 396 IG</strong> (<strong>P1+P2+P3</strong>, <code>CIC = 1,030 b</code>, <code>Δd = +2,68 u</code>, <code>P3 97/100</code>), plus <strong>4/4</strong> badges Substrat V2 100 % évolués en OOD : <strong>P2 67,3/100</strong>, <strong>P3 100/100</strong> et <strong>P4 82,9/100</strong>.",
      s2_t: "Conservation au millième près",
      s2_d: "Aucune énergie créée ni perdue sur 9 224 heures-îlots simulées, 9 runs GCP Spot et 1,38 M+ d'innovations Bedau — caches, outils et objets lourds compris.",
      s3_t: "Méta-plasticité & anti-triche OOD",
      s3_d: "Méta-plasticité ABCD (+194,5 s record d'ablation), Fast Weights, ObjetPhysique unifié, modularité protégée et ablations OOD anti-réflexe.",
      s4_t: "Cœur Rust pur & SIMD AVX2",
      s4_d: "Cœur Rust sans I/O (ChaCha8Rng, SIMD SoA AVX2 bit-à-bit exact) partagé avec Unity 6.7 LTS. Suites automatisées Rust (425+) et Unity.",
      repro_eyebrow: "REPRODUCTIBILITÉ OUVERTE & RAPPORTS EXPÉRIMENTAUX",
      repro_title: "Vérifiez vous-même tous les champions (3 396 IG · P2 67,3 · P3 100 · P4 82,9)",
      repro_desc: "Ne nous croyez pas sur parole : consultez les preuves Étapes 14–19e, la spécification Substrat V2, les ablations et notre prochaine étape (unification cumulative P1+P2+P3+P4), puis relancez chaque épreuve OOD sur votre PC.",
      rep_19e: "🏆 Preuves Étape 19e (3 396 IG Palier 3 Cumul.)",
      rep_19: "🧬 Preuves Étape 19a (2 348 IG & P2 Social)",
      rep_17: "🛠 Preuves Étape 17 (P3 Outils 100/100)",
      rep_18: "🤝 Preuves Étape 18 (Substrat V2 & P4 82,9/100)",
      rep_v2: "🧠 Spécification Substrat V2",
      rep_gen_p3c: "🏆 Champion 3 396 IG JSON",
      rep_gen_p2: "🧬 Champion P2 Social JSON",
      rep_gen_p4: "🧬 Champion P4 Coop JSON",
      footer_sub: "Simulation d'intelligence évolutive ouverte & Grande Grille Citoyenne",
      status_online: (n, p, h) => `Grande Grille EN DIRECT · ${n} nœuds · ${p}/96 parcelles · ${h.toFixed(1)} h session`,
      status_offline: () => `Références vérifiées · 3 396 IG cumul. (P1+P2+P3) · 4/4 OOD (P2 67,3 · P3 100 · P4 82,9)`,
      badge_tier: (p) => `Palier ${p} cumulatif`,
      tag_reached: "✅ Cumulatif atteint", tag_ood_only: "🏅 OOD isolé validé", tag_next: "🎯 Prochain cap", tag_star: "★ Étoile polaire", tag_horizon: "🔭 Horizon",
      paliers: [
        { p: 0, ig: "0 – 999", titre: "Organisme adaptatif", arch: "Insecte / Poisson", desc: "Survie écologique, mémoire CTRNN, apprentissage DeltaNet/V2.1 (+194,5 s), nids." },
        { p: 1, ig: "1 000 – 1 999", titre: "Communication causale", arch: "Oiseau grégaire", desc: "Signaux multi-canaux SigA/SigB causaux (CIC = 1,006 b) et audition stéréo (1 439 IG)." },
        { p: 2, ig: "2 000 – 2 999", titre: "Mémoire sociale", arch: "Rongeur / Corvidé", oodBadge: "OOD ✓ 67,3/100", desc: "Reconnaissance individuelle par Fast Weights V2.2c : Palier 2 cumulatif atteint à 2 348 IG (67,3/100, Δd = +4,99 u, 100 % ablation) sur champion-social-palier2-19c.json." },
        { p: 3, ig: "3 000 – 3 999", titre: "Outil simple", arch: "Loutre / Pieuvre", oodBadge: "OOD ✓ 100/100", desc: "Palier 3 cumulatif franchi à 3 396 IG (P1+P2+P3, CIC 1,030 b, P2 +2,68 u / 100 % abl., P3 97/100 / 0,0 u abl.) sur champion-palier3-cumul-19e.json (+ badge isolé 100/100)." },
        { p: 4, ig: "4 000 – 4 999", titre: "Coopération sur objet lourd", arch: "Loup / Orque", oodBadge: "OOD ✓ 82,9/100", desc: "Coopération synchronisée sur objet lourd V2.3 : badge OOD validé à 82,9/100 (100 % duo / 0 % solo / 0 % figé) sur champion-coop-palier4-18v2.json (rôles asymétriques encore ouverts)." },
        { p: 5, ig: "5 000 – 5 999", titre: "Culture cumulative", arch: "Cétacé / Corbeau", desc: "Cliquet culturel prouvé par cross-fostering sur ≥ 5 générations (observation comportementale V2.4 prête)." },
        { p: 6, ig: "6 000 – 6 999", titre: "Langage compositionnel", arch: "Primate / Perroquet", desc: "Combinaison de signaux à sens nouveau et référence à l'absent (spectre vocal 3 bandes V2.4 prêt)." },
        { p: 7, ig: "7 000 – 7 999", titre: "Outils en chaîne", arch: "Homininé archaïque", desc: "Fabriquer A pour obtenir B et planification différée." },
        { p: 8, ig: "8 000 – 8 999", titre: "Théorie de l'esprit", arch: "Hominidé tardif", desc: "Modélisation du champ de vision d'autrui, enseignement actif, normes." },
        { p: 9, ig: "9 000 – 10 000+", titre: "Horizon Proto-Humain", arch: "Étoile polaire", desc: "Division du travail, échanges, culture symbolique et technique cumulative." }
      ]
    },
    en: {
      nav_thermo: "IG Thermometer",
      nav_gallery: "3D Preview",
      nav_grid: "Planet 96 & Hall of Fame",
      nav_dl: "1-Click Download",
      nav_science: "Science",
      nav_join: "Join Grid",
      gal_eyebrow: "REAL-TIME 3D CLIENT (UNITY 6.7 LTS + RUST CORE)",
      gal_title: "Watch evolution unfold live: from unwired organisms to emergent signals",
      gal_hint: "Click any screenshot to enlarge",
      em1_t: "Gen 0 · Unwired start",
      em1_d: "Creatures start with zero neural wires and drift blindly in a closed-energy world.",
      em2_t: "Foraging & speciation",
      em2_d: "Mutations wire vision to motors; prey, predators, and biome specialists split naturally.",
      em3_t: "Memory & shelters",
      em3_d: "Recurrent brains, lifetime learning, food caches, and thermal nests emerge under scarcity.",
      em4_t: "Causal communication",
      em4_d: "Two distinct stereo signals evolve and pass controlled causal playback tests (1,439 IG).",
      gal_t1: "★ Tier 1 · Stereo Waves & IG Grid",
      gal_t2: "Polar & Savanna Biomes · MODES Species",
      gal_t3: "Aquatic Ecosystem · Top 10 & Nests",
      shots: [
        { img: "images/palier1-stereo.jpg", title: "Tier 1 Champions (14e Stereo) — Live Causal Communication", desc: "100% evolved creatures exchanging stereo SigB signals (cyan rings), live 99-cable CTRNN brain inspection, and connected global IG gauge." },
        { img: "images/polaire-3d.jpg", title: "3D Polar & Savanna Biomes — Speciation & MODES Telemetry", desc: "3D PBR terrains, day/night & seasonal cycles, thermal nests, emerging species journal, and zoomable vector neural inspector." },
        { img: "images/ecosysteme-lac.jpg", title: "Aquatic Ecosystem — Filterable Top 10 & Emergent Behavior", desc: "Aquatic, amphibious, and terrestrial lineages co-evolving under exact energy conservation, with #ID lookup and Herbivore / Omnivore / Carnivore / Signal filters." }
      ],
      hero_title: 'Let intelligence emerge,<br /><span class="grad">100% through evolution.</span>',
      hero_lead: '<strong>Genofauna</strong> is a living 3D planet powered by a <strong>Citizen Compute Grid</strong> (<em>Genofauna@Home</em>). Nothing is scripted: bodies, neural brains, memory, shelters, and communication emerge from scratch under strict energy conservation.',
      hero_sci_link: "Researcher or developer? Inspect our protocols, ablations & reproducible benchmarks →",
      cta_client: "⬇ Download 3D Client (Windows · 44 MB)",
      cta_worker: "⚡ Contribute in 1 Click (Win / Linux / Mac)",
      kpi_ig_lbl: "Cumulative IG record",
      kpi_hours_lbl: "Simulated island-hours",
      kpi_bedau_lbl: "Adaptive innovations",
      kpi_parcels_lbl: "Live Grid parcels",
      radar_eyebrow: "REIGNING WORLD CHAMPION",
      ax_eco: "Ecology", ax_adapt: "Adaptation", ax_comm: "Communication",
      ax_soc: "Social", ax_outil: "Tools / Niche", ax_cult: "Culture",
      btn_connect: "Connect",
      thermo_eyebrow: "10-TIER EXPERIMENTAL BENCHMARK",
      ood_eyebrow: "ISOLATED OOD CAPABILITY BADGES (SUBSTRATE V2 · 10/10 SEEDS)",
      ood_p1: "P1 Vocal ✓ 1,439 IG",
      ood_p2: "P2 Social ✓ 67.3/100",
      ood_p3: "P3 Tools ✓ 100/100",
      ood_p4: "P4 Coop ✓ 82.9/100",
      thermo_note: "Cumulative IG (0 → 10,000+) requires a single genome to pass all tiers up to k simultaneously (currently 3,396 IG, Tier 3: P1+P2+P3). Isolated OOD badges track specialist Substrate V2 lineages validated independently under strict ablation without diluting IG.",
      grid_eyebrow: "LIVE CITIZEN COMPUTE GRID",
      grid_title: "96-Parcel Planet & Anti-Cheat Hall of Fame",
      gs_ref_lbl: "VERIFIED BENCHMARK RECORDS",
      gs_live_lbl: "CURRENT PUBLIC RELAY SESSION",
      gs_open_relay: "Open live relay ↗",
      gs_ref_text: "3,396 IG cumul. (P1+P2+P3) · 4/4 OOD (P2 67.3 · P3 100 · P4 82.9) · 9,224 island-h",
      gs_live_text: (ig, n, p, h, b) => `${formatInt(ig)} IG relay peak · ${n} nodes · ${p}/96 parcels · ${h.toFixed(1)} h · ${formatInt(b)} Bedau`,
      gs_live_offline: "Relay offline — showing verified benchmark reference",
      tag_ref: "Ref",
      tag_live: "Live",
      btn_refresh: "↻ Refresh",
      parcels_title: "96 Planetary Parcels Map",
      leg_active: "Active (worker)", leg_savane: "Savanna", leg_foret: "Forest", leg_polaire: "Polar", leg_aride: "Arid",
      hof_title: "★ Verified Hall of Fame",
      th_discoverer: "Discoverer", th_score: "IG Score", th_metrics: "CIC / Survival", th_genome: "Genome",
      dl_eyebrow: "1-CLICK MULTI-OS DISTRIBUTION",
      dl_title: "Explore the 3D Planet or lend idle CPU overnight",
      dl1_badge: "Recommended · Full 3D Client",
      dl1_title: "Genofauna 3D (Windows 64-bit)",
      dl1_desc: "96-parcel Planet connected to the Grid, Tier 1 Champion Demo, Turntable Showcase, stereo SigA/SigB waves, zoomable brain inspector, and built-in Contribute mode.",
      dl1_li1: "Double-click <code>Genofauna.exe</code> (zero dependencies)",
      dl1_li2: "Watch your own Grid parcel & inject Hall of Fame champions in 3D",
      dl1_li3: "Bundled <code>genofauna-lab.exe</code> Grid worker",
      dl1_btn: "⬇ Download Genofauna-Windows-x64.zip (44 MB)",
      dl2_badge: "Lightweight Worker · ~3 MB",
      dl2_title: "Genofauna@Home (Win / Linux / macOS)",
      dl2_desc: "Standalone Rust binary with no GPU required. Set your CPU cap (50%) and overnight window (23:00-07:00) to evolve your planetary parcel.",
      dl2_btn: "⬇ Download Worker ZIP (Windows · ~3 MB)",
      btn_copy: "📋 Copy command",
      btn_copied: "✓ Command copied!",
      btn_customize: "⚙ Customize",
      btn_guide: "📖 Full guide",
      jm_eyebrow: "30-SECOND GUIDED SETUP · ZERO ACCOUNT NEEDED",
      jm_title: "Join the Citizen Compute Grid",
      jm_sub: "Your PC registers automatically with grid.genofauna.com, claims a free planetary parcel out of 96, and evolves lineages under exact energy conservation.",
      jm_tab_client: "🌍 3D Client + Grid (Windows)",
      jm_tab_worker: "⚡ Background Worker (Win / Linux / Mac)",
      jm_c1_t: "Download & unzip the 3D client",
      jm_c1_d: "Zero installation: double-click <code>Genofauna.exe</code>. The Grid worker (<code>genofauna-lab.exe</code>) is already bundled inside.",
      jm_c2_t: "Open the Grid tab & click Start",
      jm_c2_d: "Press <code>G</code> (or click <strong>◇ Grid</strong>), enter your public handle, pick your CPU budget, and click <strong>► Start Contributing</strong>.",
      jm_c3_t: "Watch your real Grid parcel evolve in 3D",
      jm_c3_d: "Your parcel lights up live on Planet 96. Click \"Watch my Grid parcel\" anytime to observe the exact fauna evolved by your PC.",
      jm_lbl_handle: "Public handle (Hall of Fame & map)",
      jm_lbl_cpu: "CPU budget",
      jm_lbl_night: "Overnight schedule only",
      jm_win_note: "Unzip & double-click <code>Contribuer.bat</code>, or run in PowerShell:",
      jm_foot_note: "Auto-saves your token in identite.json · Stop or resume anytime.",
      jm_btn_map: "View Live Map →",
      dl3_badge: "Community & Open Science",
      dl3_title: "Linux, macOS & Community",
      dl3_desc: "100% deterministic Rust core (ChaCha8Rng), bit-for-bit reproducible. Host a community relay at €0/mo or join fellow explorers.",
      dl3_li3: "Official Discord & contributor accounts (coming soon)",
      btn_roadmap: "🗺 Full Roadmap",
      sci_eyebrow: "SCIENTIFIC RIGOR & ANTI-CHEAT",
      sci_title: "Measure before concluding: zero scripts, zero bloat",
      s1_t: "Cumulative IG & OOD badges",
      s1_d: "Cumulative record <strong>3,396 IG</strong> (<strong>P1+P2+P3</strong>, <code>CIC = 1.030 b</code>, <code>Δd = +2.68 u</code>, <code>P3 97/100</code>), plus <strong>4/4</strong> 100%-evolved Substrate V2 OOD champions: <strong>P2 67.3/100</strong>, <strong>P3 100/100</strong> &amp; <strong>P4 82.9/100</strong>.",
      s2_t: "Exact millesimal energy",
      s2_d: "Zero energy created or lost across 9,224 simulated island-hours, 9 GCP Spot runs, and 1.38M+ Bedau innovations — including caches, tools, and heavy objects.",
      s3_t: "Meta-plasticity & anti-cheat OOD",
      s3_d: "ABCD meta-plasticity (+194.5 s ablation record), Fast Weights, unified ObjetPhysique, protected modularity, and strict OOD ablation checks.",
      s4_t: "Pure Rust core & AVX2 SIMD",
      s4_d: "Zero-I/O deterministic Rust core (ChaCha8Rng, bit-exact AVX2 SoA SIMD) shared with Unity 6.7 LTS. Automated Rust (425+) & Unity test suites.",
      repro_eyebrow: "OPEN REPRODUCIBILITY & EXPERIMENTAL REPORTS",
      repro_title: "Verify all champions (3,396 IG · P2 67.3 · P3 100 · P4 82.9) locally",
      repro_desc: "Don't take our numbers on faith: inspect Steps 14–19e proof reports, Substrate V2 specs, ablations, honest limits (cumulative P1+P2+P3+P4 unification next), and re-run every deterministic OOD benchmark locally.",
      rep_19e: "🏆 Step 19e Proofs (3,396 IG Tier 3 Cumul.)",
      rep_19: "🧬 Step 19a Proofs (2,348 IG & P2 Social)",
      rep_17: "🛠 Step 17 Proofs (P3 Tools 100/100)",
      rep_18: "🤝 Step 18 Proofs (Substrate V2 & P4 82.9/100)",
      rep_v2: "🧠 Substrate V2 Spec",
      rep_gen_p3c: "🏆 3,396 IG Champion JSON",
      rep_gen_p2: "🧬 P2 Social Champion JSON",
      rep_gen_p4: "🧬 P4 Coop Champion JSON",
      footer_sub: "Open-ended evolutionary intelligence & Citizen Compute Grid",
      status_online: (n, p, h) => `Citizen Grid LIVE · ${n} nodes · ${p}/96 parcels · ${h.toFixed(1)} h session`,
      status_offline: () => `Verified Records · 3,396 IG cumul. (P1+P2+P3) · 4/4 OOD (P2 67.3 · P3 100 · P4 82.9)`,
      badge_tier: (p) => `Tier ${p} cumulative`,
      tag_reached: "✅ Cumulative reached", tag_ood_only: "🏅 Isolated OOD passed", tag_next: "🎯 Next target", tag_star: "★ North Star", tag_horizon: "🔭 Horizon",
      paliers: [
        { p: 0, ig: "0 – 999", titre: "Adaptive Organism", arch: "Insect / Fish", desc: "Ecological survival, CTRNN memory, DeltaNet/V2.1 learning (+194.5 s), nests." },
        { p: 1, ig: "1,000 – 1,999", titre: "Causal Communication", arch: "Social Bird", desc: "Causal multi-channel SigA/SigB signals (CIC = 1.006 b) & stereo hearing (1,439 IG)." },
        { p: 2, ig: "2,000 – 2,999", titre: "Social Memory", arch: "Rodent / Corvid", oodBadge: "OOD ✓ 67.3/100", desc: "Individual recognition via V2.2c Fast Weights: Cumulative Tier 2 reached at 2,348 IG (67.3/100, Δd = +4.99 u, 100% ablation) on champion-social-palier2-19c.json." },
        { p: 3, ig: "3,000 – 3,999", titre: "Simple Tool Use", arch: "Otter / Octopus", oodBadge: "OOD ✓ 100/100", desc: "Cumulative Tier 3 reached at 3,396 IG (P1+P2+P3, CIC 1.030 b, P2 +2.68 u / 100% abl., P3 97/100 / 0.0 u abl.) on champion-palier3-cumul-19e.json (+ isolated 100/100 badge)." },
        { p: 4, ig: "4,000 – 4,999", titre: "Heavy-Object Cooperation", arch: "Wolf / Orca", oodBadge: "OOD ✓ 82.9/100", desc: "Synchronized cooperation on heavy V2.3 objects: OOD badge validated at 82.9/100 (100% duo / 0% solo / 0% frozen) on champion-coop-palier4-18v2.json (asymmetric roles still open)." },
        { p: 5, ig: "5,000 – 5,999", titre: "Cumulative Culture", arch: "Cetacean / Crow", desc: "Cultural ratchet proven by ≥ 5-generation cross-fostering (V2.4 behavioral observation ready)." },
        { p: 6, ig: "6,000 – 6,999", titre: "Compositional Language", arch: "Primate / Parrot", desc: "Combining signals for novel meanings & displaced reference (V2.4 3-band vocal spectrum ready)." },
        { p: 7, ig: "7,000 – 7,999", titre: "Chained Tools", arch: "Early Hominin", desc: "Crafting tool A to obtain B and deferred multi-step planning." },
        { p: 8, ig: "8,000 – 8,999", titre: "Theory of Mind", arch: "Late Hominid", desc: "Modeling another's line of sight, active teaching, social norms." },
        { p: 9, ig: "9,000 – 10,000+", titre: "Proto-Human Horizon", arch: "North Star", desc: "Stable division of labor, exchange, cumulative symbolic & technical culture." }
      ]
    }
  };

  const REFERENCE_PALIER1 = {
    version_protocole: 2,
    record_ig_mondial: 3396,
    palier_mondial: 3,
    nom_palier_mondial: "Palier 3 — Outils simples (P1+P2+P3)",
    radar_champion: { eco: 70.0, adapt: 54.0, comm: 96.0, soc: 82.0, outil: 100.0, cult: 100.0 },
    noeuds_actifs: 0,
    parcelles_actives: 0,
    parcelles_totales: 96,
    echanges_totaux: 33798,
    heures_simulees_totales: 9224.4,
    bedau_innovations_totales: 1387840,
    records_verifies: 5,
    hall_of_fame: [
      { id: -4, pseudo: "Genofauna-V2 (Run unif19e · P1+P2+P3 Cumul.)", ig_total: 3396, palier_atteint: 3, cic_bits: 1.030, ratio_survie: 1.65, repoPath: "genomes/champion-palier3-cumul-19e.json" },
      { id: -3, pseudo: "Genofauna-V2 (Run p2v22c · P1+P2 Cumul.)", ig_total: 2348, palier_atteint: 2, cic_bits: 0.783, ratio_survie: 1.53, repoPath: "genomes/champion-social-palier2-19c.json" },
      { id: 0, pseudo: "Genofauna-Ref (Méga-Run 14e · P1 Cumul.)", ig_total: 1439, palier_atteint: 1, cic_bits: 1.006, ratio_survie: 5.92, repoPath: "genomes/champion-palier1-14e.json" },
      { id: -1, pseudo: "Genofauna-V2 (Méga-Run 18ab · Badge P3 Outils 100/100)", ig_total: 100, palier_atteint: 3, badgeLabel: "P3 OOD 100/100", cic_bits: 0.0, ratio_survie: 3.60, repoPath: "genomes/champion-outils-palier3-18ab.json" },
      { id: -2, pseudo: "Genofauna-V2 (Méga-Run 18v2 · Badge P4 Coop 82.9/100)", ig_total: 83, palier_atteint: 4, badgeLabel: "P4 OOD 82.9/100", cic_bits: 0.0, ratio_survie: 2.80, repoPath: "genomes/champion-coop-palier4-18v2.json" }
    ],
    parcelles: Array.from({ length: 96 }, (_, i) => ({
      id: i, biome: ["savane", "foret", "polaire", "aride"][i % 4], noeud_id: null, pseudo: null
    }))
  };

  const params = new URLSearchParams(window.location.search);
  const defaultRelais = window.location.hostname === "localhost" || window.location.hostname === "127.0.0.1"
    ? "http://127.0.0.1:7878"
    : "https://grid.genofauna.com";
  let savedRelais = localStorage.getItem("genofauna_relais_url");
  if (savedRelais && /grille\.genofauna\.com/i.test(savedRelais)) {
    savedRelais = "https://grid.genofauna.com";
    localStorage.setItem("genofauna_relais_url", savedRelais);
  }
  let relaisUrl = (params.get("relais") || savedRelais || defaultRelais).replace(/\/+$/, "");
  let lang = localStorage.getItem("genofauna_lang") || "en";
  let theme = localStorage.getItem("genofauna_theme") || "dark";
  let selectedPalier = 3;
  let selectedShot = 0;
  let lastData = REFERENCE_PALIER1;
  let lastOnline = false;

  const $ = (id) => document.getElementById(id);
  if ($("relais-url-input")) $("relais-url-input").value = relaisUrl;

  function dict() { return I18N[lang] || I18N.en; }
  function formatInt(n) { return Math.round(n || 0).toLocaleString(lang === "en" ? "en-US" : "fr-FR"); }

  function applyTheme() {
    document.documentElement.setAttribute("data-theme", theme);
    if ($("btn-theme")) $("btn-theme").textContent = theme === "dark" ? "☀" : "☾";
    localStorage.setItem("genofauna_theme", theme);
  }

  function applyLang() {
    const t = dict();
    document.documentElement.lang = lang;
    if ($("btn-lang")) $("btn-lang").textContent = lang === "fr" ? "EN" : "FR";
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const k = el.getAttribute("data-i18n");
      if (t[k]) el.textContent = t[k];
    });
    document.querySelectorAll("[data-i18n-html]").forEach((el) => {
      const k = el.getAttribute("data-i18n-html");
      if (t[k]) el.innerHTML = t[k];
    });
    localStorage.setItem("genofauna_lang", lang);
    if ($("join-pseudo")) $("join-pseudo").placeholder = lang === "en" ? "YourName" : "MonPseudo";
    renderGallery();
    renderDashboard(lastData, lastOnline);
    updateJoinPreview();
  }

  function renderGallery() {
    const shots = dict().shots;
    if (!shots || !shots.length) return;
    const s = shots[selectedShot] || shots[0];
    if ($("gallery-main-img")) {
      $("gallery-main-img").src = s.img;
      $("gallery-main-img").alt = s.title;
    }
    if ($("gallery-main-title")) $("gallery-main-title").textContent = s.title;
    if ($("gallery-main-desc")) $("gallery-main-desc").textContent = s.desc;
    document.querySelectorAll(".thumb-card").forEach((btn) => {
      btn.classList.toggle("active", Number(btn.getAttribute("data-shot")) === selectedShot);
    });
  }

  function renderRadarSvg(r) {
    const cx = 86, cy = 84, rmax = 56;
    const vals = [r.eco || 0, r.adapt || 0, r.comm || 0, r.soc || 0, r.outil || 0, r.cult || 0];
    const t = dict();
    const labels = [t.ax_eco.slice(0, 4), t.ax_adapt.slice(0, 5), t.ax_comm.slice(0, 4), t.ax_soc.slice(0, 3), t.ax_outil.slice(0, 5), t.ax_cult.slice(0, 4)];
    const strokeGrid = theme === "light" ? "rgba(15,29,46,0.20)" : "rgba(143,166,191,0.28)";
    const textCol = theme === "light" ? "#334155" : "#9bb3cb";
    const pt = (i, frac) => {
      const a = -Math.PI / 2 + (i * Math.PI * 2) / 6;
      return [cx + rmax * frac * Math.cos(a), cy + rmax * frac * Math.sin(a)];
    };
    let grid = "";
    for (const lvl of [0.33, 0.66, 1.0]) {
      const pts = Array.from({ length: 6 }, (_, i) => pt(i, lvl).map((v) => v.toFixed(1)).join(",")).join(" ");
      grid += `<polygon points="${pts}" fill="none" stroke="${strokeGrid}" stroke-width="1"/>`;
    }
    let axes = "";
    labels.forEach((lbl, i) => {
      const [x, y] = pt(i, 1.0);
      const [lx, ly] = pt(i, 1.26);
      axes += `<line x1="${cx}" y1="${cy}" x2="${x.toFixed(1)}" y2="${y.toFixed(1)}" stroke="${strokeGrid}" stroke-width="1"/>`;
      axes += `<text x="${lx.toFixed(1)}" y="${ly.toFixed(1)}" fill="${textCol}" font-size="9" text-anchor="middle" dominant-baseline="middle">${lbl}</text>`;
    });
    const poly = vals.map((v, i) => pt(i, Math.max(0.05, Math.min(1, v / 100))).map((n) => n.toFixed(1)).join(",")).join(" ");
    return `<svg viewBox="0 0 172 168" role="img" aria-label="Cognitive 6-axis radar">${grid}${axes}<polygon points="${poly}" fill="rgba(56,189,248,0.28)" stroke="#0ea5e9" stroke-width="2"/></svg>`;
  }

  function renderThermometerDetail(palierIdx, currentPalier) {
    const t = dict();
    const item = t.paliers[palierIdx] || t.paliers[0];
    const tag = item.p <= currentPalier
      ? t.tag_reached
      : (item.oodBadge ? `${t.tag_ood_only} (${item.oodBadge})` : (item.p === currentPalier + 1 ? t.tag_next : (item.p === 9 ? t.tag_star : t.tag_horizon)));
    $("thermo-detail").innerHTML = `
      <div><strong>P${item.p} · ${item.titre}</strong> <span class="muted">(${item.ig} IG · ${item.arch} · ${tag})</span></div>
      <div class="muted" style="margin-top:4px;">${item.desc}</div>
    `;
  }

  function renderDashboard(tb, online) {
    lastData = tb;
    lastOnline = online;
    const t = dict();
    const liveIg = online ? (tb.record_ig_mondial || 0) : 0;
    const liveHours = online ? (tb.heures_simulees_totales || 0) : 0;
    const liveBedau = online ? (tb.bedau_innovations_totales || 0) : 0;
    const liveBeatsRef = online && liveIg >= REFERENCE_PALIER1.record_ig_mondial;

    // Distingue clairement le record historique vérifié (Méga-Run 14e) de la session live du relais.
    const ig = liveBeatsRef ? liveIg : REFERENCE_PALIER1.record_ig_mondial;
    const palier = liveBeatsRef ? (tb.palier_mondial || 0) : REFERENCE_PALIER1.palier_mondial;
    const r = (liveBeatsRef && tb.radar_champion) ? tb.radar_champion : REFERENCE_PALIER1.radar_champion;
    const totalHours = REFERENCE_PALIER1.heures_simulees_totales + liveHours;
    const totalBedau = REFERENCE_PALIER1.bedau_innovations_totales + liveBedau;
    const pct = Math.max(2, Math.min(100, ig / 100));

    $("live-dot").className = online ? "dot online" : "dot";
    $("live-status-text").textContent = online
      ? t.status_online(tb.noeuds_actifs || 0, tb.parcelles_actives || 0, liveHours)
      : t.status_offline();

    $("kpi-ig").textContent = `${formatInt(ig)} IG`;
    $("kpi-heures").textContent = `${totalHours.toFixed(1)} h`;
    $("kpi-bedau").textContent = formatInt(totalBedau);
    $("kpi-parcelles").textContent = `${tb.parcelles_actives || 0} / ${tb.parcelles_totales || 96}`;

    if ($("gs-ref-val")) $("gs-ref-val").textContent = t.gs_ref_text;
    if ($("gs-live-val")) {
      $("gs-live-val").textContent = online
        ? t.gs_live_text(liveIg, tb.noeuds_actifs || 0, tb.parcelles_actives || 0, liveHours, liveBedau)
        : t.gs_live_offline;
    }

    $("hero-ig-val").textContent = formatInt(ig);
    $("hero-palier-badge").textContent = t.badge_tier(palier);
    const curItem = t.paliers[palier] || t.paliers[0];
    $("hero-palier-desc").textContent = `P${palier} — ${curItem.titre}`;

    // Thermomètre vertical animé
    $("thermo-mercury").style.height = `${pct.toFixed(2)}%`;
    $("thermo-marker").style.bottom = `${pct.toFixed(2)}%`;
    $("thermo-marker-lbl").textContent = `${formatInt(ig)} IG`;

    const stepsEl = $("thermo-steps");
    stepsEl.innerHTML = t.paliers.map((item) => {
      const hasOod = Boolean(item.oodBadge) && item.p > palier;
      const cls = [
        "thermo-step",
        item.p <= palier ? "reached" : "",
        hasOod ? "ood-unlocked" : "",
        item.p === palier + 1 ? "next" : "",
        item.p === 9 ? "star" : "",
        item.p === selectedPalier ? "selected" : ""
      ].filter(Boolean).join(" ");
      const icon = item.p <= palier ? "✓" : (hasOod ? "🏅" : (item.p === palier + 1 ? "▸" : (item.p === 9 ? "★" : "○")));
      const oodPill = hasOod ? `<span class="step-ood-tag">${item.oodBadge}</span>` : "";
      return `<div class="${cls}" data-palier="${item.p}">
        <div class="thermo-step-left">
          <span class="thermo-step-p">P${item.p}</span>
          <span class="thermo-step-name">${icon} ${item.titre}${oodPill}</span>
        </div>
        <span class="thermo-step-ig">${item.ig}</span>
      </div>`;
    }).join("");
    stepsEl.querySelectorAll(".thermo-step").forEach((el) => {
      el.addEventListener("click", () => {
        selectedPalier = Number(el.getAttribute("data-palier"));
        renderDashboard(lastData, lastOnline);
      });
    });
    renderThermometerDetail(selectedPalier, palier);

    $("radar-svg-host").innerHTML = renderRadarSvg(r);
    $("m-eco").textContent = (r.eco || 0).toFixed(1);
    $("m-adapt").textContent = (r.adapt || 0).toFixed(1);
    $("m-comm").textContent = (r.comm || 0).toFixed(1);
    $("m-soc").textContent = (r.soc || 0).toFixed(1);
    $("m-outil").textContent = (r.outil || 0).toFixed(1);
    $("m-cult").textContent = (r.cult || 0).toFixed(1);

    // 96 Parcelles
    const parcelles = tb.parcelles && tb.parcelles.length === 96 ? tb.parcelles : REFERENCE_PALIER1.parcelles;
    $("parcelles-resume").textContent = `${tb.parcelles_actives || 0} / 96 · ${formatInt(tb.echanges_totaux)} mig.`;
    $("parcelles-grid").innerHTML = parcelles.map((p) => {
      const actif = Boolean(p.noeud_id);
      const cls = `parcelle ${p.biome || "savane"} ${actif ? "active" : ""}`;
      const title = actif
        ? `#${p.id + 1} (${p.biome}) — ${p.pseudo || p.noeud_id}`
        : `#${p.id + 1} (${p.biome})`;
      return `<div class="${cls}" title="${title}">${p.id + 1}</div>`;
    }).join("");

    // Hall of Fame : fusionne les champions de référence vérifiés (P1 cumulatif + badges OOD P3/P4) et les records live du relais.
    const liveHof = (online && Array.isArray(tb.hall_of_fame))
      ? tb.hall_of_fame.map((e) => ({ ...e, _source: "live" }))
      : [];
    const hasRefAlready = liveHof.some(
      (e) => e.ig_total === REFERENCE_PALIER1.record_ig_mondial && /Genofauna-Ref|14e/i.test(e.pseudo || "")
    );
    const refEntries = REFERENCE_PALIER1.hall_of_fame
      .filter((e) => !(hasRefAlready && e.id === 0))
      .map((e) => ({ ...e, _source: "ref" }));
    const hof = [...liveHof, ...refEntries].sort((a, b) => {
      const aBadge = Boolean(a.badgeLabel);
      const bBadge = Boolean(b.badgeLabel);
      if (aBadge !== bBadge) return aBadge ? 1 : -1;
      return (b.ig_total || 0) - (a.ig_total || 0);
    });

    $("hof-resume").textContent = `${(tb.records_verifies || 0) + refEntries.length} ✓`;
    $("hof-tbody").innerHTML = hof.slice(0, 10).map((e, i) => {
      const isLive = e._source === "live" && e.id > 0;
      const dlHref = isLive
        ? `${relaisUrl}/api/records/${e.id}/genome.json`
        : `https://raw.githubusercontent.com/emmanuelchauvin/Genofauna/main/${e.repoPath || "genomes/champion-palier1-14e.json"}`;
      const srcTag = isLive
        ? `<span class="src-tag tag-live">${t.tag_live}</span>`
        : `<span class="src-tag tag-ref">${t.tag_ref}</span>`;
      const scoreCell = e.badgeLabel
        ? `<strong style="color:var(--emerald)">${escapeHtml(e.badgeLabel)}</strong> <small class="muted">(OOD)</small>`
        : `<strong style="color:var(--gold)">${formatInt(e.ig_total)} IG</strong> <small class="muted">(P${e.palier_atteint})</small>`;
      const metricsCell = e.badgeLabel
        ? `10/10 OOD · ×${(e.ratio_survie || 0).toFixed(2)}`
        : `${(e.cic_bits || 0).toFixed(3)} b · ×${(e.ratio_survie || 0).toFixed(2)}`;
      return `<tr>
        <td><strong>#${i + 1}</strong></td>
        <td>${escapeHtml(e.pseudo || (lang === "en" ? "Anonymous" : "Anonyme"))} ${srcTag}</td>
        <td>${scoreCell}</td>
        <td>${metricsCell}</td>
        <td><a class="btn btn-secondary btn-sm" href="${dlHref}" download>JSON</a></td>
      </tr>`;
    }).join("");
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }

  async function chargerGrille() {
    try {
      const ctrl = new AbortController();
      const timer = setTimeout(() => ctrl.abort(), 3500);
      const res = await fetch(`${relaisUrl}/api/tableau-de-bord`, { signal: ctrl.signal });
      clearTimeout(timer);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = await res.json();
      selectedPalier = (data.record_ig_mondial || 0) >= REFERENCE_PALIER1.record_ig_mondial
        ? (data.palier_mondial ?? 3)
        : REFERENCE_PALIER1.palier_mondial;
      renderDashboard(data, true);
    } catch {
      renderDashboard(REFERENCE_PALIER1, false);
    }
  }

  $("btn-theme")?.addEventListener("click", () => {
    theme = theme === "dark" ? "light" : "dark";
    applyTheme();
    renderDashboard(lastData, lastOnline);
  });

  $("btn-lang")?.addEventListener("click", () => {
    lang = lang === "fr" ? "en" : "fr";
    applyLang();
  });

  $("relais-connect-btn")?.addEventListener("click", () => {
    const val = ($("relais-url-input")?.value || "").trim().replace(/\/+$/, "");
    if (!val) return;
    relaisUrl = /^https?:\/\//i.test(val) ? val : `https://${val}`;
    localStorage.setItem("genofauna_relais_url", relaisUrl);
    updateJoinPreview();
    chargerGrille();
  });

  $("btn-refresh-grille")?.addEventListener("click", chargerGrille);

  // --- Interactive Join Grid Modal ---
  const joinModal = $("join-modal");
  let joinTab = "client";
  let joinCpu = 50;
  let joinOs = "win";

  function sanitizeHandle(raw) {
    const clean = String(raw || "").trim().replace(/[^a-zA-Z0-9._-]/g, "").slice(0, 32);
    return clean || (lang === "en" ? "YourName" : "MonPseudo");
  }

  function buildJoinCommand() {
    const pseudo = sanitizeHandle($("join-pseudo")?.value);
    const bin = joinOs === "win" ? ".\\genofauna-lab.exe" : "./genofauna-lab";
    const useNight = $("join-night-chk")?.checked;
    const horaires = ($("join-horaires")?.value || "23:00-07:00").trim();
    let cmd = `${bin} contribuer --relais ${relaisUrl} --pseudo ${pseudo} --cpu ${joinCpu}`;
    if (useNight && /^\d{2}:\d{2}-\d{2}:\d{2}$/.test(horaires)) {
      cmd += ` --horaires ${horaires}`;
    }
    return cmd;
  }

  function updateJoinPreview() {
    const preview = $("join-cmd-preview");
    if (preview) preview.textContent = buildJoinCommand();
    const hInput = $("join-horaires");
    if (hInput) hInput.disabled = !($("join-night-chk")?.checked);
    const winHint = $("join-win-hint");
    if (winHint) winHint.style.display = joinOs === "win" ? "flex" : "none";
  }

  function setJoinTab(tab) {
    joinTab = tab === "worker" ? "worker" : "client";
    document.querySelectorAll(".modal-tab").forEach((btn) => {
      const active = btn.getAttribute("data-jtab") === joinTab;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-selected", active ? "true" : "false");
    });
    $("jpanel-client")?.classList.toggle("active", joinTab === "client");
    $("jpanel-worker")?.classList.toggle("active", joinTab === "worker");
    updateJoinPreview();
  }

  function openJoinModal(initialTab) {
    if (!joinModal) return;
    setJoinTab(initialTab || "client");
    joinModal.classList.add("open");
    joinModal.setAttribute("aria-hidden", "false");
  }

  function closeJoinModal() {
    if (!joinModal) return;
    joinModal.classList.remove("open");
    joinModal.setAttribute("aria-hidden", "true");
  }

  $("btn-nav-join")?.addEventListener("click", (e) => {
    e.preventDefault();
    openJoinModal("client");
  });
  $("btn-hero-worker")?.addEventListener("click", (e) => {
    e.preventDefault();
    openJoinModal("worker");
  });
  $("btn-open-join-card")?.addEventListener("click", () => openJoinModal("worker"));
  $("join-modal-close")?.addEventListener("click", closeJoinModal);
  joinModal?.addEventListener("click", (e) => { if (e.target === joinModal) closeJoinModal(); });
  $("join-goto-map")?.addEventListener("click", () => {
    closeJoinModal();
    $("grille")?.scrollIntoView({ behavior: "smooth", block: "start" });
  });

  document.querySelectorAll(".modal-tab").forEach((btn) => {
    btn.addEventListener("click", () => setJoinTab(btn.getAttribute("data-jtab")));
  });
  document.querySelectorAll("#join-cpu-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      joinCpu = Number(btn.getAttribute("data-cpu")) || 50;
      document.querySelectorAll("#join-cpu-group .seg-btn").forEach((b) => b.classList.toggle("active", b === btn));
      updateJoinPreview();
    });
  });
  document.querySelectorAll("#join-os-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      joinOs = btn.getAttribute("data-os") === "unix" ? "unix" : "win";
      document.querySelectorAll("#join-os-group .seg-btn").forEach((b) => b.classList.toggle("active", b === btn));
      updateJoinPreview();
    });
  });
  $("join-pseudo")?.addEventListener("input", updateJoinPreview);
  $("join-night-chk")?.addEventListener("change", updateJoinPreview);
  $("join-horaires")?.addEventListener("input", updateJoinPreview);

  $("join-copy-btn")?.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(buildJoinCommand());
      $("join-copy-btn").textContent = dict().btn_copied;
      setTimeout(() => { $("join-copy-btn").textContent = dict().btn_copy; }, 2200);
    } catch { /* ignore */ }
  });

  $("btn-copy-cmd")?.addEventListener("click", async () => {
    const pseudo = lang === "en" ? "YourName" : "MonPseudo";
    const cmd = `genofauna-lab contribuer --relais ${relaisUrl} --pseudo ${pseudo} --cpu 50 --horaires 23:00-07:00`;
    try {
      await navigator.clipboard.writeText(cmd);
      $("btn-copy-cmd").textContent = dict().btn_copied;
      setTimeout(() => { $("btn-copy-cmd").textContent = dict().btn_copy; }, 2200);
    } catch { /* ignore */ }
  });

  $("btn-copy-repro")?.addEventListener("click", async () => {
    const cmd = $("repro-cmd-code")?.textContent?.trim() || "";
    if (!cmd) return;
    try {
      await navigator.clipboard.writeText(cmd);
      $("btn-copy-repro").textContent = dict().btn_copied;
      setTimeout(() => { $("btn-copy-repro").textContent = dict().btn_copy; }, 2200);
    } catch { /* ignore */ }
  });

  document.querySelectorAll(".thumb-card").forEach((btn) => {
    btn.addEventListener("click", () => {
      selectedShot = Number(btn.getAttribute("data-shot")) || 0;
      renderGallery();
    });
  });
  const lightbox = $("lightbox");
  $("gallery-main-img")?.addEventListener("click", () => {
    if (!lightbox) return;
    $("lightbox-img").src = $("gallery-main-img").src;
    lightbox.classList.add("open");
    lightbox.setAttribute("aria-hidden", "false");
  });
  const closeLightbox = () => {
    if (!lightbox) return;
    lightbox.classList.remove("open");
    lightbox.setAttribute("aria-hidden", "true");
  };
  $("lightbox-close")?.addEventListener("click", closeLightbox);
  lightbox?.addEventListener("click", (e) => { if (e.target === lightbox) closeLightbox(); });
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      closeLightbox();
      closeJoinModal();
    }
  });

  // Animation de fond légère
  const canvas = $("bg-ecosys");
  if (canvas && canvas.getContext) {
    const ctx = canvas.getContext("2d");
    let W = 0, H = 0;
    const agents = Array.from({ length: 38 }, (_, i) => ({
      x: Math.random() * 1400, y: Math.random() * 900,
      vx: (Math.random() - 0.5) * 0.65, vy: (Math.random() - 0.5) * 0.65,
      r: 2.2 + (i % 4),
      col: i % 5 === 0 ? "#f5c542" : (i % 3 === 0 ? "#34d399" : "#38bdf8"),
      phase: Math.random() * Math.PI * 2
    }));
    const resize = () => { W = canvas.width = window.innerWidth; H = canvas.height = window.innerHeight; };
    window.addEventListener("resize", resize);
    resize();

    function step(t) {
      ctx.clearRect(0, 0, W, H);
      for (let i = 0; i < agents.length; i++) {
        const a = agents[i];
        a.x = (a.x + a.vx + W) % W;
        a.y = (a.y + a.vy + H) % H;
        for (let j = i + 1; j < agents.length; j++) {
          const b = agents[j];
          const dx = a.x - b.x, dy = a.y - b.y;
          const d2 = dx * dx + dy * dy;
          if (d2 < 14500) {
            ctx.strokeStyle = `rgba(14, 165, 233, ${(1 - d2 / 14500) * 0.22})`;
            ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
          }
        }
        ctx.fillStyle = a.col;
        ctx.beginPath(); ctx.arc(a.x, a.y, a.r, 0, Math.PI * 2); ctx.fill();
      }
      requestAnimationFrame(step);
    }
    requestAnimationFrame(step);
  }

  applyTheme();
  applyLang();
  chargerGrille();
  setInterval(chargerGrille, 15000);
})();
