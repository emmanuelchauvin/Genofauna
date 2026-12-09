// Rejeu chargé et indexé pour la visionneuse : en plus du contenu du fichier,
// des données précalculées au chargement pour se déplacer vite dans le temps
// (instantanés des granules), inspecter une créature (naissance, mort, repas)
// et tracer les courbes.

using System;
using System.Collections.Generic;
using UnityEngine;

namespace Genofauna.Visionneuse
{
    /// <summary>Granule présente dans le monde.</summary>
    public struct GranuleRejeu
    {
        public ulong Id;
        public Vector2 Position;
        public long Energie;
        public OrigineGranule Origine;
    }

    /// <summary>Vie d'une créature : de quoi connaître son âge et ses repas à
    /// tout instant, et la dessiner pendant son fondu de mort.</summary>
    public sealed class VieCreature
    {
        public DescriptionCreature Description;
        /// <summary>Pas de l'image où la créature est décrite : sa naissance, ou
        /// le début de la fenêtre si elle vivait déjà.</summary>
        public ulong PasNaissance;
        /// <summary>Pas de la mort (null si encore vivante à la fin du rejeu).</summary>
        public ulong? PasMort;
        /// <summary>Âge et granules mangées à la mort, d'après l'événement.</summary>
        public ulong AgeMort;
        public ulong GranulesMangeesMort;
        /// <summary>Dernier état connu avant la mort (pour le fondu).</summary>
        public EtatCreature? DernierEtat;
        /// <summary>Pas de chaque repas (pas de l'image où il est noté), croissants.</summary>
        public readonly List<ulong> PasRepas = new List<ulong>();
        /// <summary>Pas de la naissance de chaque petit vu dans le rejeu, croissants.</summary>
        public readonly List<ulong> PasNaissancesPetits = new List<ulong>();
        /// <summary>Pas de chaque proie tuée vue dans le rejeu, croissants.</summary>
        public readonly List<ulong> PasProiesTuees = new List<ulong>();
        /// <summary>Créature qui l'a tuée (0 : morte de faim, ou encore vivante).</summary>
        public ulong TueePar;

        /// <summary>Proies tuées jusqu'au pas donné (compris), avec celles
        /// tuées avant le début d'une fenêtre de rejeu.</summary>
        public long ProiesTueesA(ulong pas)
        {
            return Description.ProiesTuees + CompterJusquA(PasProiesTuees, pas);
        }

        /// <summary>Âge en pas au pas donné (avec l'âge déjà atteint au début
        /// d'une fenêtre de rejeu).</summary>
        public ulong AgeA(ulong pas)
        {
            ulong fin = PasMort.HasValue ? Math.Min(pas, PasMort.Value) : pas;
            return Description.Age + (fin > PasNaissance ? fin - PasNaissance : 0);
        }

        /// <summary>Granules mangées jusqu'au pas donné (compris), avec celles
        /// mangées avant le début d'une fenêtre de rejeu.</summary>
        public int GranulesMangeesA(ulong pas)
        {
            return (int)Description.GranulesMangees + CompterJusquA(PasRepas, pas);
        }

        /// <summary>Descendants directs au pas donné (compris) : ceux comptés
        /// au début d'une fenêtre de rejeu, plus les naissances vues depuis.</summary>
        public long DescendantsA(ulong pas)
        {
            return Description.Descendants + CompterJusquA(PasNaissancesPetits, pas);
        }

        /// <summary>Nombre de valeurs ≤ pas dans une liste croissante.</summary>
        private static int CompterJusquA(List<ulong> liste, ulong pas)
        {
            int bas = 0, haut = liste.Count;
            while (bas < haut)
            {
                int milieu = (bas + haut) / 2;
                if (liste[milieu] <= pas) bas = milieu + 1; else haut = milieu;
            }
            return bas;
        }
    }

    public sealed class Rejeu
    {
        /// <summary>Un instantané des granules toutes les 10 s simulées.</summary>
        public const float SecondesParInstantane = 10f;

        public readonly FichierRejeu Fichier;
        public EnteteRejeu Entete => Fichier.Entete;
        public List<ImageRejeu> Images => Fichier.Images;
        public int NombreImages => Fichier.Images.Count;

        /// <summary>Toutes les créatures nées, par identifiant.</summary>
        public readonly Dictionary<ulong, VieCreature> Vies = new Dictionary<ulong, VieCreature>();
        /// <summary>Morts, par pas croissant (pour le fondu).</summary>
        public readonly List<VieCreature> Morts = new List<VieCreature>();

        /// <summary>Un instantané toutes les ImagesParInstantane images.</summary>
        public readonly int ImagesParInstantane;
        private readonly List<GranuleRejeu[]> instantanes = new List<GranuleRejeu[]>();

        // Courbes et cumuls, une valeur par image.
        public readonly int[] Population;
        public readonly int[] MortsCumulees;
        public readonly int[] RepasCumules;
        public readonly int PopulationMax;
        /// <summary>Population de chaque classe (herbivore, omnivore,
        /// carnivore), une valeur par image.</summary>
        public readonly int[][] PopulationParClasse;
        public readonly int[] MorsuresCumulees;
        public readonly int[] TueesCumulees;
        /// <summary>Obstacles (murs des fourrés, étape 5c), calculés par le cœur
        /// Rust à partir de la configuration de l'en-tête : 4 nombres par
        /// obstacle (min_x, min_y, max_x, max_y). Vide sans fourré.</summary>
        public readonly float[] Obstacles;

        /// <summary>Obstacles de la configuration, demandés au cœur Rust. Sans la
        /// bibliothèque native (ou avec une ancienne), le rejeu reste lisible :
        /// les murs des fourrés ne sont simplement pas dessinés.</summary>
        private static float[] LireObstacles(string configToml)
        {
            try
            {
                float[] obstacles = GenofaunaNative.ObstaclesDepuisConfig(configToml);
                if (obstacles == null) Debug.LogWarning("Configuration du rejeu refusée par le cœur : obstacles non dessinés.");
                return obstacles ?? new float[0];
            }
            catch (Exception erreur) when (erreur is DllNotFoundException || erreur is EntryPointNotFoundException)
            {
                Debug.LogWarning($"Bibliothèque native absente ou trop ancienne : obstacles non dessinés ({erreur.Message}).");
                return new float[0];
            }
        }

        public Rejeu(FichierRejeu fichier, int imagesParInstantane = 0)
        {
            Fichier = fichier;
            if (fichier.Images.Count == 0)
            {
                throw new ExceptionRejeu("le rejeu ne contient aucune image");
            }
            if (imagesParInstantane <= 0)
            {
                double pasParInstantane = SecondesParInstantane / Math.Max(1e-6, fichier.Entete.PasDeTemps);
                imagesParInstantane = (int)Math.Max(1, Math.Round(pasParInstantane / Math.Max(1u, fichier.Entete.PasParImage)));
            }
            ImagesParInstantane = imagesParInstantane;
            Obstacles = LireObstacles(fichier.Entete.ConfigToml);

            int n = fichier.Images.Count;
            Population = new int[n];
            MortsCumulees = new int[n];
            RepasCumules = new int[n];
            PopulationParClasse = new[] { new int[n], new int[n], new int[n] };
            MorsuresCumulees = new int[n];
            TueesCumulees = new int[n];

            var granules = new Dictionary<ulong, GranuleRejeu>();
            int morts = 0, repas = 0, morsures = 0, tuees = 0;
            for (int i = 0; i < n; i++)
            {
                ImageRejeu image = fichier.Images[i];
                foreach (Evenement e in image.Evenements)
                {
                    switch (e.Type)
                    {
                        case TypeEvenement.ApparitionGranule:
                            granules[e.Id] = new GranuleRejeu { Id = e.Id, Position = e.Position, Energie = e.Energie, Origine = e.Origine };
                            break;
                        case TypeEvenement.RetraitGranule:
                            granules.Remove(e.Id);
                            break;
                        case TypeEvenement.Naissance:
                            Vies[e.Id] = new VieCreature { Description = e.Description, PasNaissance = image.Pas };
                            // Une vraie naissance (pas le début d'une fenêtre) compte pour le parent.
                            if (!e.Description.DebutFenetre && e.Description.Parent != 0 &&
                                Vies.TryGetValue(e.Description.Parent, out VieCreature parent))
                            {
                                parent.PasNaissancesPetits.Add(image.Pas);
                            }
                            break;
                        case TypeEvenement.Repas:
                            repas++;
                            if (Vies.TryGetValue(e.Id, out VieCreature mangeuse)) mangeuse.PasRepas.Add(image.Pas);
                            break;
                        case TypeEvenement.Morsure:
                            morsures++;
                            break;
                        case TypeEvenement.Mort:
                            morts++;
                            if (e.TueePar != 0)
                            {
                                tuees++;
                                if (Vies.TryGetValue(e.TueePar, out VieCreature tueuse)) tueuse.PasProiesTuees.Add(image.Pas);
                            }
                            if (Vies.TryGetValue(e.Id, out VieCreature vie))
                            {
                                vie.TueePar = e.TueePar;
                                vie.PasMort = image.Pas;
                                vie.AgeMort = e.Age;
                                vie.GranulesMangeesMort = e.GranulesMangees;
                                if (i > 0)
                                {
                                    ImageRejeu precedente = fichier.Images[i - 1];
                                    int rang = precedente.RangCreature(e.Id);
                                    if (rang >= 0) vie.DernierEtat = precedente.Creatures[rang];
                                }
                                Morts.Add(vie);
                            }
                            break;
                    }
                }
                if (i % ImagesParInstantane == 0)
                {
                    instantanes.Add(CopieTriee(granules));
                }
                Population[i] = image.Creatures.Length;
                PopulationMax = Math.Max(PopulationMax, image.Creatures.Length);
                MortsCumulees[i] = morts;
                RepasCumules[i] = repas;
                MorsuresCumulees[i] = morsures;
                TueesCumulees[i] = tuees;
                foreach (EtatCreature c in image.Creatures)
                {
                    if (Vies.TryGetValue(c.Id, out VieCreature v)) PopulationParClasse[Reseau.Classe(v.Description)][i]++;
                }
            }
        }

        /// <summary>Charge et indexe un fichier de rejeu.</summary>
        public static Rejeu Charger(string chemin)
        {
            return new Rejeu(LecteurRejeu.LireFichier(chemin));
        }

        /// <summary>Instantané numéro k : granules présentes à l'image k × ImagesParInstantane, triées par id.</summary>
        public GranuleRejeu[] Instantane(int k)
        {
            return instantanes[k];
        }

        /// <summary>Pas de la première image (le début d'une fenêtre de rejeu).</summary>
        public ulong PremierPas => Images[0].Pas;
        public ulong DernierPas => Images[NombreImages - 1].Pas;

        /// <summary>Temps simulé (s) d'un pas.</summary>
        public double Temps(double pas)
        {
            return pas * Entete.PasDeTemps;
        }

        /// <summary>Dernière image dont le pas est ≤ pas (0 si aucune).</summary>
        public int ImageAuPas(double pas)
        {
            int bas = 0, haut = NombreImages - 1;
            if (pas <= Images[0].Pas) return 0;
            while (bas < haut)
            {
                int milieu = (bas + haut + 1) / 2;
                if (Images[milieu].Pas <= pas) bas = milieu; else haut = milieu - 1;
            }
            return bas;
        }

        /// <summary>Image affichée au pas (fractionnaire) donné, et avancement
        /// (0 à 1) vers l'image suivante, pour interpoler les positions.</summary>
        public void Situer(double pas, out int image, out float fraction)
        {
            image = ImageAuPas(pas);
            fraction = 0f;
            if (image + 1 < NombreImages)
            {
                double a = Images[image].Pas, b = Images[image + 1].Pas;
                fraction = (float)Math.Max(0.0, Math.Min(1.0, (pas - a) / (b - a)));
            }
        }

        /// <summary>Position et orientation d'une créature, interpolées entre
        /// l'image et la suivante. Faux si elle n'est pas dans l'image.</summary>
        public bool PoseCreature(ulong id, int image, float fraction, out Vector2 position, out float orientation)
        {
            position = Vector2.zero;
            orientation = 0f;
            ImageRejeu a = Images[image];
            int rang = a.RangCreature(id);
            if (rang < 0) return false;
            position = a.Creatures[rang].Position;
            orientation = a.Creatures[rang].Orientation;
            if (fraction > 0f && image + 1 < NombreImages)
            {
                ImageRejeu b = Images[image + 1];
                int rangB = b.RangCreature(id);
                if (rangB >= 0)
                {
                    position = Vector2.Lerp(position, b.Creatures[rangB].Position, fraction);
                    orientation = InterpolerAngle(orientation, b.Creatures[rangB].Orientation, fraction);
                }
            }
            return true;
        }

        /// <summary>Interpolation d'angle (radians) par le plus court chemin.</summary>
        public static float InterpolerAngle(float a, float b, float t)
        {
            float d = Mathf.Repeat(b - a + Mathf.PI, 2f * Mathf.PI) - Mathf.PI;
            return a + d * t;
        }

        private static GranuleRejeu[] CopieTriee(Dictionary<ulong, GranuleRejeu> granules)
        {
            var copie = new GranuleRejeu[granules.Count];
            granules.Values.CopyTo(copie, 0);
            Array.Sort(copie, (a, b) => a.Id.CompareTo(b.Id));
            return copie;
        }
    }
}
