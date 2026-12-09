#ifndef GENOFAUNA_H
#define GENOFAUNA_H

/* Fichier généré par cbindgen (build.rs) : ne pas modifier à la main. */

#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

typedef struct Monde Monde;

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

#endif  /* GENOFAUNA_H */
