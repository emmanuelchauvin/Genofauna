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
        /// Le canal est ajouté s'il y en a plusieurs : « œil G · danger ».</summary>
        public static string NomEntree(DescriptionCreature d, int k)
        {
            string oeil = NomOeil(d, k, out int canaux);
            return canaux > 1 ? $"{oeil} · {NomCanal(k % canaux)}" : oeil;
        }

        /// <summary>Nom court de l'entrée k, pour le schéma du cerveau : le
        /// côté de l'œil (avec le numéro de la paire s'il y en a plusieurs) et,
        /// s'il y a plusieurs canaux, le canal abrégé : « G », « D2 dang. ».</summary>
        public static string NomEntreeCourt(DescriptionCreature d, int k)
        {
            string oeil = NomOeil(d, k, out int canaux).Replace("œil ", "").Replace(" ", "");
            return canaux > 1 ? $"{oeil} {CanauxCourts[Math.Min(k % canaux, CanauxCourts.Length - 1)]}" : NomOeil(d, k, out _);
        }

        /// <summary>Neurones montrés dans le schéma du cerveau. Avec un seul
        /// canal, tous. Avec plusieurs canaux (prédation), les entrées sans
        /// aucun câble sont masquées, pour que le schéma tienne à l'écran
        /// (jusqu'à 18 entrées) ; les sorties et les cachés sont toujours montrés.</summary>
        public static bool[] Visibles(DescriptionCreature d)
        {
            int total = d.NombreEntrees + d.NombreSorties + d.NombreCaches;
            var visibles = new bool[total];
            bool toutes = NombreCanaux(d) <= 1;
            for (int n = 0; n < total; n++) visibles[n] = toutes || n >= d.NombreEntrees;
            foreach (CableRejeu c in d.Cables)
            {
                if (c.Source >= 0 && c.Source < total) visibles[c.Source] = true;
            }
            return visibles;
        }

        /// <summary>Noms courts des canaux, pour les barres des entrées.</summary>
        public static readonly string[] CanauxCourts = { "nour.", "pet.", "dang." };

        /// <summary>Noms des canaux de perception, dans l'ordre des entrées.</summary>
        public static readonly string[] Canaux = { "nourriture", "petite", "danger" };

        /// <summary>Nom du canal c (« nourriture », « petite », « danger »).</summary>
        public static string NomCanal(int c)
        {
            return c >= 0 && c < Canaux.Length ? Canaux[c] : $"c{c}";
        }

        /// <summary>Nombre de canaux de chaque œil : entrées ÷ yeux (1 sans yeux).</summary>
        public static int NombreCanaux(DescriptionCreature d)
        {
            int yeux = 0;
            foreach (OrganeRejeu o in d.Organes) if (o.Type == TypeOrgane.Oeil) yeux++;
            return yeux == 0 ? 1 : Math.Max(1, d.NombreEntrees / yeux);
        }

        /// <summary>Nom de l'œil qui alimente l'entrée k, sans le canal.</summary>
        public static string NomOeil(DescriptionCreature d, int k, out int canaux)
        {
            int yeux = 0;
            foreach (OrganeRejeu o in d.Organes) if (o.Type == TypeOrgane.Oeil) yeux++;
            canaux = 1;
            if (yeux == 0) return $"entrée {k}";
            canaux = Math.Max(1, d.NombreEntrees / yeux);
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
            return nom;
        }

        /// <summary>Classe d'une créature (statistiques seulement, comme dans
        /// le cœur) : 0 herbivore (pas de mâchoire ou régime &lt; 0,3), 1
        /// omnivore (mâchoire et 0,3 ≤ régime &lt; 0,7), 2 carnivore (mâchoire
        /// et régime ≥ 0,7).</summary>
        public static int Classe(DescriptionCreature d)
        {
            if (d.Machoire <= 0f || d.Regime < 0.3f) return 0;
            return d.Regime < 0.7f ? 1 : 2;
        }

        public static readonly string[] NomsClasses = { "herbivore", "omnivore", "carnivore" };

        /// <summary>Couleur d'une classe : vert-bleu, jaune, rouge.</summary>
        public static readonly Color[] CouleursClasses =
        {
            // Vert tirant sur le bleu : distinct du vert des granules.
            new Color(0.20f, 0.70f, 0.60f),
            new Color(0.95f, 0.85f, 0.25f),
            new Color(0.90f, 0.25f, 0.20f),
        };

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
