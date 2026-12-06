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

#endif  /* GENOFAUNA_H */
