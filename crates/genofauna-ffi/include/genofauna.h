#ifndef GENOFAUNA_H
#define GENOFAUNA_H

/* Fichier généré par cbindgen (build.rs) : ne pas modifier à la main. */

#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

typedef struct Monde Monde;
typedef struct ArchipelFfi ArchipelFfi;

// Poignée opaque exposée à Unity pour piloter un continent temps réel.
typedef struct ArchipelFfi ArchipelFfi;

// Statistiques temps réel d'un îlot, transférées en bloc plat vers Unity.
typedef struct GfStatIlot {
  float largeur;
  float hauteur;
  float rayon_granule;
  float cout_froid_nord;
  float periode_saison_nourriture;
  float gradient_nord_sud;
  double temps_s;
  uint64_t pas;
  uint32_t population;
  uint32_t herbivores;
  uint32_t omnivores;
  uint32_t carnivores;
  uint32_t migrants_presents;
  uint32_t en_attente_file;
  uint32_t nb_granules;
  uint16_t code_ilot;
  uint16_t _pad;
  uint64_t migrations_sortantes;
  uint64_t migrations_entrantes;
  float energie_ilot;
  float reservoir;
  float budget_nominal;
  float faim_moy;
  float peur_moy;
  float fatigue_moy;
  float pct_recurrent;
  // Éclairement ambiant courant dans `[lumiere_nuit_min ; 1.0]` (`1.0` sans cycle jour/nuit).
  float lumiere;
  // Phase du cycle jour/nuit dans `[0 ; 1[` (`0.0` aube, `0.25` midi, `0.5` crépuscule, `0.75` minuit).
  float phase_jour;
  // Multiplicateur saisonnier courant du débit végétal (`1.0` si symétrique).
  float saison_facteur;
  // Moyenne du gène `vision_nocturne` dans la population vivante (`[0 ; 1]`).
  float vision_nocturne_moy;
  // Moyenne du gène `plasticite_delta` dans la population vivante (`[0 ; 1]`).
  float plasticite_delta_moy;
  // Moyenne du gène `carapace` dans la population vivante (`[0 ; 1]`, étape 8b.3b).
  float carapace_moy;
  // Moyenne du signal `cri` dans la population vivante (`[0 ; 1]`, étape 8b.3b).
  float cri_moy;
  // Moyenne du gène `aquatique` dans la population vivante (`[0 ; 1]`, étape 8b.3c).
  float aquatique_moy;
  // Moyenne du gène `vol` dans la population vivante (`[0 ; 1]`, étape 9a).
  float vol_moy;
  // Nombre d'espèces biologiques actives sur cet îlot (étape 10a ; `0` si inactif).
  uint32_t nb_especes;
  // `1` si la reproduction sexuée / spéciation est active sur cet îlot, `0` sinon.
  uint8_t reproduction_sexuee;
  uint8_t _pad_repro[3];
  // Moyenne du gène `camouflage` dans la population vivante (`[0 ; 1]`, étape 10b).
  float camouflage_moy;
  // Moyenne du gène `venin` dans la population vivante (`[0 ; 1]`, étape 10c).
  float venin_moy;
  // Entropie de Shannon (bits) des espèces biologiques actives (MODES).
  float entropie_especes;
  // Nombre de niches fonctionnelles occupées (`régime × milieu × vol × nocturne`, MODES).
  uint32_t nb_niches;
  // Entropie de Shannon (bits) des niches fonctionnelles (MODES).
  float entropie_niches;
  // Nombre de lignées fondatrices persistantes (`generation >= 5`, MODES).
  uint32_t lignees_persistantes;
  // Complexité cérébrale effective pondérée par le coût métabolique (MODES).
  float complexite_effective;
  // Nombre de morphologies distinctes actives (MODES).
  uint32_t diversite_morphologique;
  // Nombre de nids actifs sur cet îlot (étape 12).
  uint32_t nb_nids;
  // Moyenne du signal vocal/visuel libre A dans la population (étape 13).
  float signal_a_moy;
  // Moyenne du signal vocal/visuel libre B dans la population (étape 13).
  float signal_b_moy;
  // Moyenne du gène `plasticite_hebb` dans la population (étape 11).
  float hebb_moy;
  // Nombre de créatures portant actuellement de la nourriture en poche/gueule (étape 12).
  uint32_t nb_porteurs_niche;
  // Fertilité moyenne du sol vivant (`1.0` nominal, `< 1` surpâturé, `> 1` fertilisé).
  float sol_fertilite_moy;
} GfStatIlot;

// État courant d'un lien de frontière d'un îlot (ouvert ou passage cyclique).
typedef struct GfLienFrontiere {
  // `0` = Nord, `1` = Sud, `2` = Est, `3` = Ouest.
  uint8_t bord_depart;
  // `1` si passage cyclique (pont/col), `0` si bord ouvert.
  uint8_t cyclique;
  // `1` si ouvert à l'instant courant, `0` si fermé.
  uint8_t ouvert;
  uint8_t _pad;
  uint32_t vers_ilot;
  float t_min;
  float t_max;
} GfLienFrontiere;

// Instantané plat d'une créature vivante pour le rendu 60 FPS et la sélection.
typedef struct GfCreature {
  uint64_t id;
  uint64_t fondateur;
  uint64_t age_pas;
  uint32_t generation;
  uint32_t descendants;
  float x;
  float y;
  float orientation;
  float rayon;
  float rayon_adulte;
  float energie;
  float energie_max;
  float regime;
  float machoire;
  float faim;
  float peur;
  float fatigue;
  float effort;
  // `0` = herbivore, `1` = omnivore, `2` = carnivore.
  uint8_t classe;
  uint8_t en_croissance;
  uint8_t est_recurrent;
  uint8_t nb_yeux;
  uint16_t ilot_origine;
  uint16_t nb_cables_actifs;
  // Altitude 3D du sol sous la créature (`0.0` sur terrain plat).
  float altitude;
  // Gène de vision nocturne dans `[0 ; 1]` (`0` diurne, `1` nocturne).
  float vision_nocturne;
  // Vitesse linéaire réelle sur le sol (unités/s), pilote la foulée 3D.
  float vitesse;
  // Vitesse angulaire réelle (rad/s), pilote le roulis en virage et la queue.
  float vitesse_angulaire;
  // Force génétique des déplaceurs (`[0,5 ; 1,5]`), pilote la musculature/pattes.
  float force_moteur;
  // Portée visuelle maximale des yeux (`[5 ; 25]`), pilote la taille des yeux 3D.
  float portee_oeil;
  // Plasticité associative DeltaNet (`[0 ; 1]`, étape 8b.3a).
  float plasticite_delta;
  // Carapace défensive (`[0 ; 1]`, étape 8b.3b).
  float carapace;
  // Intensité du cri / signal bioluminescent courant (`[0 ; 1]`, étape 8b.3b).
  float cri;
  // Spécialisation aquatique (`[0 ; 1]`, étape 8b.3c : `0` terrestre, `0,5` amphibie, `1` aquatique).
  float aquatique;
  // Angle réel de la première paire d'yeux (radians `[0 ; 1,5]` : frontal → latéral).
  float angle_oeil_principal;
  // Morphologie héritable : `0` rampant, `1` bipède, `2` quadrupède, `3` hexapode, `4` arachnide.
  uint8_t paires_pattes;
  // Organe buccal : `0` museau, `1` bec, `2` mandibules, `3` ventouse/trompe.
  uint8_t type_bouche;
  // Motif dorsal : `0` uni, `1` bande, `2` rayures, `3` taches.
  uint8_t motif;
  uint8_t _pad_morph;
  // Corpulence (`0` trapu/lourd → `1` svelte/fin).
  float elancement;
  // Longueur du cou (`0` tête soudée → `1` long cou).
  float longueur_cou;
  // Longueur de la queue (`0` sans queue → `1` longue queue/fouet).
  float longueur_queue;
  // Segmentation / aspect squelettique (`0` lisse → `1` segments/côtes marqués).
  float segmentation;
  // Teinte de peau propre à la lignée (`[0 ; 1]`).
  float teinte;
  // Aptitude au vol 3D (`[0 ; 1]`, étape 9a).
  float vol;
  // Hauteur de vol 3D courante au-dessus du sol/eau (u, étape 9a).
  float hauteur_vol;
  // Identifiant d'espèce biologique émergente (étape 10a ; `0` si inactif).
  uint32_t espece_id;
  // Gène de camouflage & embuscade (`[0 ; 1]`, étape 10b).
  float camouflage;
  // Gène de venin offensif/défensif (`[0 ; 1]`, étape 10c).
  float venin;
  // Niveau courant d'empoisonnement (`[0 ; 1]`, étape 10c).
  float empoisonnement;
  // Énergie alimentaire transportée en poche/gueule (étape 12).
  float energie_transportee;
  // Qualité d'abri d'un nid allié à la position courante (`[0 ; 1]`, étape 12).
  float abri_nid;
  // Commande cérébrale courante de construction de niche (`[0 ; 1]`, étape 12).
  float action_niche;
  // Gène de plasticité synaptique hebbienne (`[0 ; 1]`, étape 11).
  float plasticite_hebb;
  // Espèce de la granule transportée (`0` herbe, `1..=3` fruits/baies, étape 12).
  uint8_t espece_transportee;
  uint8_t _pad_niche[3];
  // Intensité du signal libre A émis au pas courant (`[0 ; 1]`, étape 13).
  float signal_a;
  // Intensité du signal libre B émis au pas courant (`[0 ; 1]`, étape 13).
  float signal_b;
  // Intensité reçue d'alliés sur le canal A (`[0 ; 1]`, étape 13/14e).
  float ecoute_a;
  // Intensité reçue d'alliés sur le canal B (`[0 ; 1]`, étape 13/14e).
  float ecoute_b;
  // Signal neuromodulateur interne Hebb dans `[−1 ; +1]` (étape 11).
  float neuromodulateur;
  // `1` si la créature transporte une graine en transit (endozoochorie, étape 10).
  uint8_t graine_transportee;
  uint8_t _pad_etape16[3];
} GfCreature;

// Instantané plat d'une granule (plante ou carcasse).
typedef struct GfGranule {
  float x;
  float y;
  float altitude;
  float fraicheur;
  uint8_t est_carcasse;
  // Espèce de plante (`0` herbe, `1` or, `2` pourpre, `3` cyan ; `0` pour carcasse).
  uint8_t espece;
  uint8_t _pad[2];
} GfGranule;

// Instantané plat d'un essaim de micro-faune (insectes / plancton, étape 10c).
typedef struct GfEssaim {
  float x;
  float y;
  float altitude;
  // `1` si au-dessus de l'eau (plancton), `0` si au-dessus de la terre (insectes).
  uint8_t est_plancton;
  uint8_t _pad[3];
} GfEssaim;

// Instantané plat d'un nid / abri physique construit par la faune (étape 12).
typedef struct GfNid {
  float x;
  float y;
  float altitude;
  float rayon;
  // Intégrité normalisée dans `[0 ; 1]`.
  float integrite;
  // Identifiant d'espèce propriétaire (`0` si spéciation inactive).
  uint32_t espece_id;
  // Nombre cumulé de dépôts de nourriture effectués dans ce nid.
  uint32_t depots_caches;
} GfNid;

// Instantané plat d'un objet physique unifié V2.3 (`ObjetPhysique`) ou d'un
// outil/coque V1 (`ObjetOutil` / `CoqueDure`) pour le rendu 3D temps réel.
typedef struct GfObjetPhysique {
  uint64_t id;
  uint64_t porteur_id;
  uint64_t lie_a_id;
  float x;
  float y;
  float altitude;
  float rayon;
  float masse;
  float durete;
  float integrite;
  float energie_interne;
  float energie_liaison;
  // `0` = V2.3 `ObjetPhysique`, `1` = V1 pierre (`ObjetOutil`), `2` = V1 coque (`CoqueDure`).
  uint8_t genre;
  uint8_t ancre;
  uint8_t bloquant;
  uint8_t _pad;
} GfObjetPhysique;

// Renvoie la version du cœur.
//
// Mémoire : la chaîne est statique, terminée par un zéro. L'appelant ne doit
// **pas** la libérer. Renvoie un pointeur nul en cas d'erreur interne.
const char *gf_version(void);

// Crée un monde avec la configuration par défaut et la graine donnée.
//
// Mémoire : le monde renvoyé appartient à l'appelant, qui doit le libérer
// avec `gf_monde_detruire`. Renvoie un pointeur nul en cas d'erreur interne
// ou de configuration invalide.
Monde *gf_monde_creer(uint64_t graine);

// Exécute `n` pas de simulation.
//
// Mémoire : le monde reste la propriété de l'appelant. Ne fait rien si
// `monde` est nul.
//
// # Safety
//
// `monde` doit être nul ou un pointeur renvoyé par `gf_monde_creer` et pas
// encore détruit, sans autre accès simultané.
void gf_monde_pas(Monde *monde, uint32_t n);

// Renvoie le nombre de pas effectués par le monde.
//
// Mémoire : le monde reste la propriété de l'appelant. Renvoie 0 si `monde`
// est nul ou en cas d'erreur interne.
//
// # Safety
//
// `monde` doit être nul ou un pointeur renvoyé par `gf_monde_creer` et pas
// encore détruit.
uint64_t gf_monde_nombre_de_pas(const Monde *monde);

// Libère un monde créé par `gf_monde_creer`.
//
// Mémoire : après l'appel, le pointeur n'est plus valide et ne doit plus
// être utilisé. Ne fait rien si `monde` est nul.
//
// # Safety
//
// `monde` doit être nul ou un pointeur renvoyé par `gf_monde_creer`, pas
// encore détruit. Chaque monde ne doit être détruit qu'une seule fois.
void gf_monde_detruire(Monde *monde);

// Obstacles (murs des fourrés, étape 5c) d'un monde décrit par sa
// configuration TOML, celle que contient l'en-tête d'un rejeu. Le cœur
// calcule les rectangles : la visionneuse ne fait que les dessiner.
//
// Chaque obstacle occupe 4 nombres dans `sortie` : `min_x, min_y, max_x,
// max_y`. Renvoie le nombre d'obstacles (0 sans fourré). Si `capacite`
// (en obstacles) est trop petite ou si `sortie` est nul, rien n'est écrit
// et la valeur renvoyée dit combien de place il faut : on peut donc
// appeler une première fois avec `sortie` nul pour connaître la taille.
// Renvoie -1 si `config_toml` est nul, illisible (UTF-8, TOML) ou invalide,
// ou en cas d'erreur interne.
//
// Mémoire : `config_toml` et `sortie` restent la propriété de l'appelant ;
// la fonction ne garde aucun des deux pointeurs après l'appel.
//
// # Safety
//
// `config_toml` doit être nul ou une chaîne C valide terminée par un zéro.
// `sortie` doit être nul ou pointer vers au moins `4 × capacite` nombres
// `f32` modifiables.
int32_t gf_obstacles_depuis_config(const char *config_toml, float *sortie, uint32_t capacite);

// Renvoie le dernier message d'erreur (chaîne C UTF-8 statique par thread ;
// ne pas libérer). Chaîne vide si tout va bien.
const char *gf_archipel_derniere_erreur(void);

// Crée un continent temps réel depuis `chemin_config` (TOML d'archipel).
//
// - Si `dossier_populations` est non nul et non vide, charge les fichiers
//   `<dossier>/<nom_ilot>/population-final.json` (ex. champions 40 h).
// - Sinon, si `population_depart_spec` est non nul et non vide (format
//   `"genomes/proies-5a.json:210;genomes/predateur-amorce.json:15"`), applique
//   cette population de départ à chaque îlot.
// - Sinon, démarre selon les réglages du TOML seul.
//
// Renvoie nul en cas d'erreur (détail dans `gf_archipel_derniere_erreur`).
// L'appelant doit libérer la poignée avec `gf_archipel_detruire`.
//
// # Safety
//
// Les pointeurs non nuls doivent être des chaînes C UTF-8 valides.
struct ArchipelFfi *gf_archipel_creer(const char *chemin_config,
                                      const char *dossier_populations,
                                      const char *population_depart_spec);

// Libère un continent créé par `gf_archipel_creer`.
//
// # Safety
//
// `archipel` doit être nul ou issu de `gf_archipel_creer`, libéré une seule fois.
void gf_archipel_detruire(struct ArchipelFfi *archipel);

// Fait avancer le continent de `nb_pas` pas (en parallèle `rayon` sur les
// îlots, avec synchronisation exacte des migrations tous les
// `pas_synchronisation` pas). Renvoie le nombre de migrations survenues.
//
// # Safety
//
// `archipel` doit être nul ou un pointeur valide non partagé.
uint32_t gf_archipel_avancer(struct ArchipelFfi *archipel, uint32_t nb_pas);

// Nombre d'îlots dans le continent (0 si nul).
//
// # Safety
//
// `archipel` doit être nul ou valide.
uint32_t gf_archipel_nombre_ilots(const struct ArchipelFfi *archipel);

// Énergie totale exacte du continent (somme des îlots + files de transit).
//
// # Safety
//
// `archipel` doit être nul ou valide.
double gf_archipel_energie_globale(const struct ArchipelFfi *archipel);

// Budget énergétique nominal total du continent.
//
// # Safety
//
// `archipel` doit être nul ou valide.
double gf_archipel_budget_global(const struct ArchipelFfi *archipel);

// Copie le nom UTF-8 (sans zéro terminal) de l'îlot `rang_ilot` dans `sortie`.
// Renvoie le nombre d'octets requis, ou `-1` si hors bornes.
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` octets modifiables.
int32_t gf_archipel_nom_ilot(const struct ArchipelFfi *archipel,
                             uint32_t rang_ilot,
                             uint8_t *sortie,
                             uint32_t capacite);

// Remplit `*sortie` avec les statistiques temps réel de l'îlot `rang_ilot`.
// Renvoie `0` si OK, `-1` si erreur.
//
// # Safety
//
// `sortie` doit pointer vers une structure `GfStatIlot` modifiable.
int32_t gf_archipel_stats_ilot(const struct ArchipelFfi *archipel,
                               uint32_t rang_ilot,
                               struct GfStatIlot *sortie);

// Obstacles (fourrés) de l'îlot `rang_ilot` : 4 `f32` par obstacle
// (`min_x, min_y, max_x, max_y`). Renvoie le nombre d'obstacles (ou `-1`).
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `4 × capacite` `f32`.
int32_t gf_archipel_obstacles_ilot(const struct ArchipelFfi *archipel,
                                   uint32_t rang_ilot,
                                   float *sortie,
                                   uint32_t capacite);

// Carte d'altitude 3D de l'îlot `rang_ilot` (étape 8b.1).
//
// Renvoie le nombre de sommets `(resolution + 1)²` si le terrain 3D est actif,
// `0` si l'îlot est plat (terrain inactif), ou `-1` si hors bornes.
// Les pointeurs `out_resolution`, `out_niveau_eau` et `out_hauteur_max` sont
// optionnels (peuvent être nuls). Si `out_hauteurs` est non nul et
// `capacite >= (resolution + 1)²`, les altitudes y sont copiées en ligne par
// ligne `iy * (resolution + 1) + ix` (`x` ouest→est, `y` sud→nord).
//
// # Safety
//
// Les pointeurs non nuls doivent pointer vers de la mémoire modifiable valide.
int32_t gf_archipel_terrain_ilot(const struct ArchipelFfi *archipel,
                                 uint32_t rang_ilot,
                                 float *out_hauteurs,
                                 uint32_t capacite,
                                 uint32_t *out_resolution,
                                 float *out_niveau_eau,
                                 float *out_hauteur_max);

// Carte de fertilité végétale (`[0 ; 1]`) de l'îlot `rang_ilot`, sur la même
// grille `(resolution + 1)²` que `gf_archipel_terrain_ilot`. Renvoie la taille
// (ou `0` sans terrain actif, `-1` hors bornes).
//
// # Safety
//
// `out_fertilites` doit être nul ou contenir au moins `capacite` `f32`.
int32_t gf_archipel_fertilite_ilot(const struct ArchipelFfi *archipel,
                                   uint32_t rang_ilot,
                                   float *out_fertilites,
                                   uint32_t capacite);

// État temps réel des liens frontaliers de l'îlot `rang_ilot`. Renvoie le
// nombre de liens (ou `-1`).
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` `GfLienFrontiere`.
int32_t gf_archipel_liens_ilot(const struct ArchipelFfi *archipel,
                               uint32_t rang_ilot,
                               struct GfLienFrontiere *sortie,
                               uint32_t capacite);

// Copie les créatures vivantes de l'îlot `rang_ilot` dans `sortie`. Renvoie
// le nombre de créatures (ou `-1`). Si `sortie` est nul ou `capacite`
// insuffisante, rien n'est écrit et la taille requise est renvoyée.
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` `GfCreature`.
int32_t gf_archipel_creatures_ilot(const struct ArchipelFfi *archipel,
                                   uint32_t rang_ilot,
                                   struct GfCreature *sortie,
                                   uint32_t capacite);

// Copie les granules (plantes et carcasses) de l'îlot `rang_ilot` dans
// `sortie`. Renvoie le nombre de granules (ou `-1`).
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` `GfGranule`.
int32_t gf_archipel_granules_ilot(const struct ArchipelFfi *archipel,
                                  uint32_t rang_ilot,
                                  struct GfGranule *sortie,
                                  uint32_t capacite);

// Copie les essaims de micro-faune (insectes/plancton, étape 10c) de l'îlot
// `rang_ilot` dans `sortie`. Renvoie le nombre d'essaims (ou `-1`).
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` `GfEssaim`.
int32_t gf_archipel_essaims_ilot(const struct ArchipelFfi *archipel,
                                 uint32_t rang_ilot,
                                 struct GfEssaim *sortie,
                                 uint32_t capacite);

// Copie les nids / abris physiques (étape 12) de l'îlot `rang_ilot` dans
// `sortie`. Renvoie le nombre de nids actifs (ou `-1`).
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` `GfNid`.
int32_t gf_archipel_nids_ilot(const struct ArchipelFfi *archipel,
                              uint32_t rang_ilot,
                              struct GfNid *sortie,
                              uint32_t capacite);

// Copie les objets physiques V2.3 (`ObjetPhysique`) et les éventuels outils/coques
// V1 (`ObjetOutil` / `CoqueDure`) d'un îlot pour le rendu 3D temps réel.
//
// # Safety
// `archipel` doit être valide (ou nul).
// `sortie` doit être nul ou contenir au moins `capacite` `GfObjetPhysique`.
int32_t gf_archipel_objets_physiques_ilot(const struct ArchipelFfi *archipel,
                                          uint32_t rang_ilot,
                                          struct GfObjetPhysique *sortie,
                                          uint32_t capacite);

// Détail temps réel complet (organes, cônes de vue, vie intérieure, cerveau
// CTRNN vivant) d'une créature sélectionnée, sérialisé en JSON UTF-8.
// Renvoie la taille en octets (ou `-1` si introuvable).
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` octets.
int32_t gf_archipel_detail_creature_json(const struct ArchipelFfi *archipel,
                                         uint32_t rang_ilot,
                                         uint64_t id,
                                         uint8_t *sortie,
                                         uint32_t capacite);

// Exporte une créature vivante au format bestiaire autonome (`CreatureExportee`
// JSON v1, indenté). Renvoie la taille en octets (ou `-1`).
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` octets.
int32_t gf_archipel_exporter_creature_json(const struct ArchipelFfi *archipel,
                                           uint32_t rang_ilot,
                                           uint64_t id,
                                           uint8_t *sortie,
                                           uint32_t capacite);

// Importe manuellement une créature depuis un JSON `CreatureExportee` dans
// l'îlot `rang_ilot` (énergie prélevée dans le réservoir tampon).
// Renvoie le nouvel identifiant (> 0), ou `0` en cas d'erreur (message dans
// `gf_archipel_derniere_erreur`).
//
// # Safety
//
// `json` doit être une chaîne C UTF-8 valide.
uint64_t gf_archipel_importer_creature_json(struct ArchipelFfi *archipel,
                                            uint32_t rang_ilot,
                                            const char *json);

// Copie la grille dynamique du sol vivant (`[0.15 ; 1.60]`, étape 10/16) de
// l'îlot `rang_ilot` dans `sortie`. Renvoie le nombre de cellules (`res × res`),
// `0` si le sol vivant est inactif, ou `-1` en cas d'erreur.
//
// # Safety
//
// `sortie` doit être nul ou contenir au moins `capacite` `f32`.
int32_t gf_archipel_sol_vivant_ilot(const struct ArchipelFfi *archipel,
                                    uint32_t rang_ilot,
                                    float *sortie,
                                    uint32_t capacite,
                                    uint32_t *out_resolution);

// Importe directement un `Genome` brut JSON (ex. téléchargé depuis le Hall of
// Fame de la Grande Grille `/api/records/<id>/genome.json` ou `genomes/*.json`)
// ou une `CreatureExportee` dans l'îlot `rang_ilot`, en conservation exacte
// d'énergie (`Energie(i64)`). Renvoie le nouvel identifiant (> 0), ou `0` en
// cas d'erreur (`gf_archipel_derniere_erreur`).
//
// # Safety
//
// `json` doit être une chaîne C UTF-8 valide.
uint64_t gf_archipel_importer_genome_json(struct ArchipelFfi *archipel,
                                          uint32_t rang_ilot,
                                          const char *json);

// Transfère directement une créature vivante de `depuis_ilot` vers `vers_ilot`
// en conservant exactement l'énergie globale du continent. Renvoie le nouvel
// identifiant dans l'îlot destinataire (> 0), ou `0` en cas d'erreur.
//
// # Safety
//
// `archipel` doit être nul ou un pointeur valide non partagé.
uint64_t gf_archipel_transferer_creature(struct ArchipelFfi *archipel,
                                         uint32_t depuis_ilot,
                                         uint64_t id,
                                         uint32_t vers_ilot);

// Sauvegarde de manière atomique (`population-final.json` et `archive-final.json`
// dans `<dossier_sortie>/<nom_ilot>/`) l'état des populations de chaque îlot,
// directement rechargeable via `gf_archipel_creer(config, dossier_sortie, null)`.
// Renvoie `0` si OK, `-1` en cas d'erreur (`gf_archipel_derniere_erreur`).
//
// # Safety
//
// `archipel` doit être un pointeur valide ; `dossier_sortie` une chaîne C UTF-8 valide.
int32_t gf_archipel_sauvegarder_populations(const struct ArchipelFfi *archipel,
                                            const char *dossier_sortie);

#endif  /* GENOFAUNA_H */
