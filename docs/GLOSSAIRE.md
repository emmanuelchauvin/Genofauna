# Genofauna — Glossaire

Vocabulaire du projet. Ces termes sont utilisés tels quels, en français, dans le code (noms de types et de fonctions métier), les commentaires et la documentation.

| Terme | Définition | Dans le code |
| --- | --- | --- |
| **Monde** | L'espace 2D simulé, continu et fermé par des murs. | `Monde` |
| **Pas** | Une avancée de la simulation d'une durée fixe (`pas_de_temps`, 1/30 s par défaut). | `Monde::pas()` |
| **Entité** | Tout ce qui occupe le monde : créature ou granule de nourriture. | — |
| **Créature** | Entité vivante dotée d'un corps, d'un cerveau et d'une énergie. | `Creature` (étape 3) |
| **Granule** | Unité de nourriture contenant de l'énergie. | `Granule` (étape 2) |
| **Énergie** | Ressource limitée du monde. Bouger, percevoir et se reproduire en coûtent ; manger en rapporte. Une créature meurt quand son énergie tombe à zéro. | `energie` |
| **Génome** | La recette d'une créature : corps, cerveau et paramètres d'apprentissage. | `Genome` (étape 5) |
| **Organe** | Partie du corps ayant une fonction. Cinq types : collecteur (bouche), générateur (reproduction), déplaceur (propulsion), tueur (attaque), capteur (perception). | `Organe` |
| **Cerveau** | Réseau de neurones (capteurs, cachés, actions) reliés par des câbles pondérés. | `Cerveau` |
| **Câble** | Connexion pondérée entre deux neurones. | `Cable` |
| **Mutation** | Modification aléatoire du génome lors de la reproduction. | `Mutation` |
| **Espèce** | Groupe de créatures aux génomes proches. | `Espece` |
| **Atelier** | Le simulateur sans rendu où se fait l'évolution (`genofauna-lab`). | `genofauna-lab` |
| **Graine** | Nombre qui initialise le générateur aléatoire et rend une simulation reproductible. | `graine` |

Les noms de types n'ont pas d'accents (`Creature`, `Espece`, `Cable`) ; les commentaires et la documentation, si.
