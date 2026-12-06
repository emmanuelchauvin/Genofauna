# Genofauna — Journal des décisions techniques

Une ligne datée par décision, la plus récente en bas.

- 2026-12-06 — Espace de travail Rust en trois crates (`genofauna-core`, `genofauna-lab`, `genofauna-ffi`) ; versions des dépendances centralisées dans `[workspace.dependencies]`.
- 2026-12-06 — Rust figé en 1.100.1 (`rust-toolchain.toml`), édition 2024.
- 2026-12-06 — Générateur aléatoire : `rand_chacha::ChaCha8Rng` (rand 0.10). Les sous-générateurs utilisent un flux ChaCha distinct par identifiant (`set_stream`), même graine.
- 2026-12-06 — `genofauna-ffi` compilé en `cdylib` (pour Unity) et en `rlib` (pour que les tests Rust appellent les fonctions `extern "C"`).
- 2026-12-06 — En-tête C généré par `cbindgen` en dépendance de compilation (`build.rs`) plutôt qu'en outil à installer : l'en-tête est toujours à jour et rien n'est à installer à part Rust. `Monde` est déclaré comme type opaque dans l'en-tête.
- 2026-12-06 — Atelier : `clap` pour la ligne de commande, `toml` pour la configuration, erreurs sous forme de messages en français (pas de bibliothèque d'erreurs pour l'instant).
- 2026-12-06 — Projet Unity `unity/GenofaunaViewer` créé avec le modèle Universal 2D, en Unity 6000.6.12f1 (version « prise en charge », pas LTS) : passer sur une LTS avant toute livraison. Projet non relié à Unity Cloud ; paquet de tutoriels (`com.unity.learn.iet-framework`) et page d'accueil du modèle retirés.
- 2026-12-06 — Démo Unity de l'étape 1 affichée en IMGUI (`OnGUI`) : aucune dépendance à un paquet d'interface ; la visionneuse de l'étape 4 aura sa propre interface. La scène `Main` est générée par le menu d'éditeur « Genofauna > Créer la scène Main ».
- 2026-12-06 — Les spécifications d'origine (`Fiche-projet-Genofauna.md`, `ROADMAP.md`, `Etape-1.md`) sont rangées dans `docs/`.
- 2026-12-06 — Unity reste en 6000.6.12f1 (non LTS) pour l'instant, par choix : la version fonctionne pour les étapes 1 à 3, et le projet Unity est encore petit. Le préalable « passer Unity en LTS » d'Etape-2.md (§2 et §8) est reporté. Raisons de passer en LTS plus tard : correctifs pendant environ 2 ans, plugin livré aux studios qui travaillent en LTS, compatibilité des outils tiers. À faire au plus tard avant la diffusion (étape 10), idéalement avant que la visionneuse de l'étape 4 ne grossisse (Unity ne convertit pas un projet vers une version plus ancienne).
- 2026-12-06 — Étape 2 : `Monde::nouveau` renvoie un `Result` ; la configuration est validée (`ConfigMonde::valider`, tous les problèmes signalés d'un coup, en français). `gf_monde_creer` renvoie un pointeur nul si la configuration est refusée (impossible avec la configuration par défaut). Tous les champs de configuration ont une valeur par défaut ; un champ inconnu est refusé.
- 2026-12-06 — Identifiants d'entités à partir de 1 : le générateur du monde est `rng::creer(graine)`, identique au flux 0 de `rng::deriver(graine, 0)` ; une entité d'identifiant 0 partagerait sa suite aléatoire avec le monde.
- 2026-12-06 — Entités stockées dans des `Vec` triés par identifiant ; le retrait utilise `Vec::remove` (garde l'ordre, recherche par `binary_search`) plutôt que `swap_remove`. Les retraits sont rares, et l'ordre trié simplifie le déterminisme, les collisions et l'empreinte.
- 2026-12-06 — Billes d'essai : force aléatoire de direction uniforme et d'intensité uniforme dans [0, `FORCE_BILLES` = 5] (`entites.rs`).
- 2026-12-06 — Repousse : si aucune place n'est trouvée pour une granule (1 + 10 tirages), la repousse s'arrête pour ce pas et l'accumulateur est plafonné à 1, comme lorsque le budget est plein (pas de rafale).
- 2026-12-06 — Grille spatiale : une entité est rangée dans la cellule de son centre ; une requête élargit sa zone du plus grand rayon inséré. Deux grilles : granules (mise à jour à chaque ajout ou retrait) et corps mobiles (reconstruite à chaque pas). Les requêtes réutilisent une mémoire tampon (`voisins_dans`).
- 2026-12-06 — Empreinte : inclut la position dans le flux (`get_word_pos`) du générateur du monde et de chaque bille, pour détecter aussi une divergence des tirages aléatoires.
- 2026-12-06 — Performances étape 2 (release, Intel Core Ultra 7 155H, 16 cœurs, un seul fil, 100 000 pas, configuration par défaut) : 0 bille ≈ 1 196 000 pas/s ; 500 billes ≈ 34 000 pas/s (objectif ≥ 10 000 atteint) ; 2 000 billes ≈ 6 400 pas/s. Aucune optimisation n'a été nécessaire.
