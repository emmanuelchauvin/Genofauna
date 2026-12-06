// Ensemble des granules présentes à une image donnée. On part de l'instantané
// le plus proche (avant l'image), puis on rejoue les événements (apparitions et
// retraits) jusqu'à l'image voulue. En lecture normale, on avance simplement
// d'image en image.

using System.Collections.Generic;

namespace Genofauna.Visionneuse
{
    public sealed class EtatGranules
    {
        private readonly Rejeu rejeu;
        private readonly Dictionary<ulong, GranuleRejeu> granules = new Dictionary<ulong, GranuleRejeu>();

        /// <summary>Image dont les événements ont été appliqués en dernier (-1 : aucune).</summary>
        public int Image { get; private set; } = -1;

        public EtatGranules(Rejeu rejeu)
        {
            this.rejeu = rejeu;
        }

        public int Nombre => granules.Count;

        /// <summary>Granules présentes (ordre quelconque : sert au dessin seulement).</summary>
        public Dictionary<ulong, GranuleRejeu>.ValueCollection Granules => granules.Values;

        /// <summary>Place l'ensemble à l'image cible.</summary>
        public void AllerA(int cible)
        {
            if (cible < 0) cible = 0;
            if (cible >= rejeu.NombreImages) cible = rejeu.NombreImages - 1;
            if (cible == Image) return;

            // En arrière, ou trop loin en avant : on repart d'un instantané.
            int instantane = cible / rejeu.ImagesParInstantane;
            int imageInstantane = instantane * rejeu.ImagesParInstantane;
            if (cible < Image || imageInstantane > Image)
            {
                granules.Clear();
                foreach (GranuleRejeu g in rejeu.Instantane(instantane)) granules[g.Id] = g;
                Image = imageInstantane;
            }
            while (Image < cible)
            {
                Image++;
                Appliquer(rejeu.Images[Image].Evenements);
            }
        }

        /// <summary>Repart de zéro et rejoue tous les événements jusqu'à la cible
        /// (sans instantané) : sert aux tests.</summary>
        public void RejouerDepuisLeDebut(int cible)
        {
            granules.Clear();
            Image = -1;
            while (Image < cible)
            {
                Image++;
                Appliquer(rejeu.Images[Image].Evenements);
            }
        }

        /// <summary>Identifiants triés (tests).</summary>
        public List<ulong> IdentifiantsTries()
        {
            var ids = new List<ulong>(granules.Keys);
            ids.Sort();
            return ids;
        }

        /// <summary>Énergie totale des granules, en millièmes.</summary>
        public long EnergieTotale()
        {
            long somme = 0;
            foreach (GranuleRejeu g in granules.Values) somme += g.Energie;
            return somme;
        }

        private void Appliquer(Evenement[] evenements)
        {
            foreach (Evenement e in evenements)
            {
                if (e.Type == TypeEvenement.ApparitionGranule)
                {
                    granules[e.Id] = new GranuleRejeu { Id = e.Id, Position = e.Position, Energie = e.Energie, Origine = e.Origine };
                }
                else if (e.Type == TypeEvenement.RetraitGranule)
                {
                    granules.Remove(e.Id);
                }
            }
        }
    }
}
