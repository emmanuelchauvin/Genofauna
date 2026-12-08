// Calculs d'affichage sur le cerveau d'une créature (étape 5a) : profondeur
// des neurones pour ranger le schéma en colonnes, valeurs des neurones
// cachés, noms des entrées et des sorties, couleur de lignée.
//
// Ce sont des calculs d'AFFICHAGE, pas des règles du monde : la simulation
// reste dans le cœur Rust. En particulier, le rejeu n'enregistre que les
// entrées et les sorties du cerveau ; la visionneuse recalcule les neurones
// cachés à partir des entrées enregistrées, avec la formule du cœur
// (tanh(biais + Σ poids × valeur), câbles actifs seulement). Le résultat peut
// différer du cœur au dernier chiffre près ; il ne sert qu'à colorer le schéma.

using System;
using System.Collections.Generic;
using UnityEngine;

namespace Genofauna.Visionneuse
{
    public static class Reseau
    {
        /// <summary>Profondeur de chaque neurone (numérotation du rejeu :
        /// entrées, sorties, puis cachés). Entrées : 0. Caché : 1 + la plus
        /// grande profondeur de ses sources (câbles actifs ou non, pour que les
        /// pointillés aillent eux aussi de gauche à droite) ; un caché sans
        /// source est à 1. Sorties : une colonne après le caché le plus
        /// profond (1 s'il n'y a pas de caché).</summary>
        public static int[] Profondeurs(DescriptionCreature d)
        {
            int entrees = d.NombreEntrees, sorties = d.NombreSorties;
            int total = entrees + sorties + d.NombreCaches;
            var profondeur = new int[total];
            for (int n = entrees + sorties; n < total; n++) profondeur[n] = 1;

            // Plus long chemin : on relâche les câbles jusqu'à stabilité. Le
            // réseau est sans cycle, donc au plus `total` passes ; la borne
            // protège d'un fichier incohérent.
            for (int passe = 0; passe < total; passe++)
            {
                bool change = false;
                foreach (CableRejeu cable in d.Cables)
                {
                    if (!EstCache(d, cable.Cible) || !Existe(d, cable.Source)) continue;
                    int candidate = profondeur[cable.Source] + 1;
                    if (candidate > profondeur[cable.Cible])
                    {
                        profondeur[cable.Cible] = candidate;
                        change = true;
                    }
                }
                if (!change) break;
            }

            int colonneSorties = 1;
            for (int n = entrees + sorties; n < total; n++) colonneSorties = Math.Max(colonneSorties, profondeur[n] + 1);
            for (int n = entrees; n < entrees + sorties; n++) profondeur[n] = colonneSorties;
            return profondeur;
        }

        /// <summary>Valeur de chaque neurone : entrées et sorties telles
        /// qu'enregistrées (valeursEntrees, valeursSorties), cachés recalculés
        /// dans l'ordre de leur profondeur. Sans valeurs enregistrées (null),
        /// tout vaut 0.</summary>
        public static float[] Valeurs(DescriptionCreature d, float[] valeursEntrees, float[] valeursSorties, int[] profondeurs)
        {
            int entrees = d.NombreEntrees, sorties = d.NombreSorties;
            int total = entrees + sorties + d.NombreCaches;
            var valeurs = new float[total];
            if (valeursEntrees == null || valeursSorties == null) return valeurs;
            for (int n = 0; n < entrees && n < valeursEntrees.Length; n++) valeurs[n] = valeursEntrees[n];
            for (int k = 0; k < sorties && k < valeursSorties.Length; k++) valeurs[entrees + k] = valeursSorties[k];

            // Cachés par profondeur croissante : leurs sources sont déjà calculées.
            var caches = new List<int>();
            for (int n = entrees + sorties; n < total; n++) caches.Add(n);
            caches.Sort((a, b) => profondeurs[a] != profondeurs[b] ? profondeurs[a].CompareTo(profondeurs[b]) : a.CompareTo(b));
            foreach (int n in caches)
            {
                // Biais : un par sortie, puis un par caché.
                int rangBiais = n - entrees;
                float somme = rangBiais < d.Biais.Length ? d.Biais[rangBiais] : 0f;
                foreach (CableRejeu cable in d.Cables)
                {
                    if (cable.Actif && cable.Cible == n && Existe(d, cable.Source)) somme += cable.Poids * valeurs[cable.Source];
                }
                valeurs[n] = (float)Math.Tanh(somme);
            }
            return valeurs;
        }

        /// <summary>Nom de l'entrée k. Les yeux sont rangés par paire (œil
        /// gauche, puis droit) ; le côté vient de l'orientation de l'œil. Avec
        /// plusieurs paires, elles sont numérotées : « œil G 1 », « œil D 2 »…
        /// Le canal est ajouté s'il y en a plusieurs.</summary>
        public static string NomEntree(DescriptionCreature d, int k)
        {
            int yeux = 0;
            foreach (OrganeRejeu o in d.Organes) if (o.Type == TypeOrgane.Oeil) yeux++;
            if (yeux == 0) return $"entrée {k}";
            int canaux = Math.Max(1, d.NombreEntrees / yeux);
            int numeroOeil = k / canaux;
            OrganeRejeu? oeil = NiemeOrgane(d, TypeOrgane.Oeil, numeroOeil);
            string nom;
            if (!oeil.HasValue || oeil.Value.Orientation == 0f)
            {
                nom = $"œil {numeroOeil}";
            }
            else
            {
                string cote = oeil.Value.Orientation > 0 ? "G" : "D";
                nom = yeux > 2 ? $"œil {cote} {numeroOeil / 2 + 1}" : $"œil {cote}";
            }
            return canaux > 1 ? $"{nom} c{k % canaux}" : nom;
        }

        /// <summary>Nom de la sortie k : le déplaceur qu'elle commande (gauche
        /// ou droit d'après sa position).</summary>
        public static string NomSortie(DescriptionCreature d, int k)
        {
            OrganeRejeu? deplaceur = NiemeOrgane(d, TypeOrgane.Deplaceur, k);
            if (!deplaceur.HasValue) return $"sortie {k}";
            float cote = deplaceur.Value.Position.y;
            return cote > 0 ? "dépl. G" : cote < 0 ? "dépl. D" : $"dépl. {k}";
        }

        /// <summary>Couleur d'une lignée : une teinte tirée d'un mélange de
        /// l'identifiant du fondateur (deux fondateurs voisins ont des teintes
        /// éloignées). Même fondateur, même couleur, d'un rejeu à l'autre.</summary>
        public static Color CouleurLignee(ulong fondateur)
        {
            // Mélange de « splitmix64 » : chaque bit de l'entrée change la sortie.
            ulong z = fondateur + 0x9E3779B97F4A7C15UL;
            z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9UL;
            z = (z ^ (z >> 27)) * 0x94D049BB133111EBUL;
            z ^= z >> 31;
            float teinte = (z >> 40) / (float)(1UL << 24);
            return Color.HSVToRGB(teinte, 0.65f, 0.95f);
        }

        private static OrganeRejeu? NiemeOrgane(DescriptionCreature d, TypeOrgane type, int n)
        {
            foreach (OrganeRejeu o in d.Organes)
            {
                if (o.Type != type) continue;
                if (n == 0) return o;
                n--;
            }
            return null;
        }

        private static bool Existe(DescriptionCreature d, int n)
        {
            return n >= 0 && n < d.NombreEntrees + d.NombreSorties + d.NombreCaches;
        }

        private static bool EstCache(DescriptionCreature d, int n)
        {
            return n >= d.NombreEntrees + d.NombreSorties && Existe(d, n);
        }
    }
}
