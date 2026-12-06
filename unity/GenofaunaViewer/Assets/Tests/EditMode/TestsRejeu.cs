// Tests de la visionneuse (mode édition) : le lecteur C# relit le rejeu de test
// écrit par l'atelier Rust (Assets/Tests/Donnees/petit.gfrj) et retrouve ce que
// l'atelier en dit (petit.info.txt, sortie de « genofauna-lab rejeu-info »).
// Régénérer les deux fichiers : scripts/generer-rejeu-test.ps1.

using System;
using System.Collections.Generic;
using System.IO;
using Genofauna.Visionneuse;
using NUnit.Framework;
using UnityEngine;

namespace Genofauna.Tests
{
    public class TestsRejeu
    {
        private static string Donnees(string nom)
        {
            return Path.Combine(Application.dataPath, "Tests", "Donnees", nom);
        }

        private static byte[] Octets()
        {
            return File.ReadAllBytes(Donnees("petit.gfrj"));
        }

        /// <summary>Lignes « clé : valeur » de petit.info.txt.</summary>
        private static Dictionary<string, string> Info()
        {
            var info = new Dictionary<string, string>();
            foreach (string ligne in File.ReadAllLines(Donnees("petit.info.txt")))
            {
                int separateur = ligne.IndexOf(" : ", StringComparison.Ordinal);
                if (separateur > 0) info[ligne.Substring(0, separateur)] = ligne.Substring(separateur + 3);
            }
            return info;
        }

        private static int Compter(FichierRejeu fichier, TypeEvenement type)
        {
            int n = 0;
            foreach (ImageRejeu image in fichier.Images)
            {
                foreach (Evenement e in image.Evenements)
                {
                    if (e.Type == type) n++;
                }
            }
            return n;
        }

        [Test]
        public void LeLecteurRetrouveCeQueDitLAtelier()
        {
            Dictionary<string, string> info = Info();
            FichierRejeu fichier = LecteurRejeu.Lire(Octets());

            Assert.IsNull(fichier.Avertissement);
            Assert.IsTrue(fichier.Fin.HasValue);
            Assert.AreEqual(info["images"], fichier.Images.Count.ToString());
            Assert.AreEqual(info["dernier_pas"], fichier.Images[fichier.Images.Count - 1].Pas.ToString());
            Assert.AreEqual(info["graine"], fichier.Entete.Graine.ToString());
            Assert.AreEqual(info["pas_par_image"], fichier.Entete.PasParImage.ToString());
            Assert.AreEqual(info["version_coeur"], fichier.Entete.VersionCoeur);
            Assert.AreEqual(info["naissances"], Compter(fichier, TypeEvenement.Naissance).ToString());
            Assert.AreEqual(info["morts"], Compter(fichier, TypeEvenement.Mort).ToString());
            Assert.AreEqual(info["repas"], Compter(fichier, TypeEvenement.Repas).ToString());
            Assert.AreEqual(info["apparitions_granules"], Compter(fichier, TypeEvenement.ApparitionGranule).ToString());
            Assert.AreEqual(info["retraits_granules"], Compter(fichier, TypeEvenement.RetraitGranule).ToString());
            Assert.AreEqual(info["billes"], fichier.Images[0].Billes.Length.ToString());
            Assert.AreEqual(info["controles"], fichier.Controles.Count.ToString());
            Assert.AreEqual(info["empreinte_finale"], fichier.Fin.Value.EmpreinteFinale.ToString("x16"));
            Assert.AreEqual(info["taille_octets"], Octets().Length.ToString());
        }

        [Test]
        public void LesCreaturesSontDecritesCompletement()
        {
            var rejeu = new Rejeu(LecteurRejeu.Lire(Octets()));
            Assert.AreEqual(int.Parse(Info()["creatures_nees"]), rejeu.Vies.Count);
            foreach (VieCreature vie in rejeu.Vies.Values)
            {
                DescriptionCreature d = vie.Description;
                // Corps fixe de l'étape 3 : 2 yeux, 2 déplaceurs, 1 bouche ; cerveau de Braitenberg.
                Assert.AreEqual(5, d.Organes.Length);
                Assert.IsFalse(d.Hasard);
                Assert.AreEqual(2, d.NombreEntrees);
                Assert.AreEqual(2, d.NombreSorties);
                Assert.AreEqual(2, d.Cables.Length);
                Assert.AreEqual(2, d.Biais.Length);
                // L'âge et les repas recalculés égalent ceux annoncés à la mort.
                if (vie.PasMort.HasValue)
                {
                    Assert.AreEqual(vie.AgeMort, vie.AgeA(vie.PasMort.Value));
                    Assert.AreEqual((int)vie.GranulesMangeesMort, vie.GranulesMangeesA(vie.PasMort.Value));
                }
            }
        }

        [Test]
        public void LesInstantanesDonnentLesMemesGranulesQuUneRelectureComplete()
        {
            // Un instantané toutes les 50 images, pour en avoir plusieurs.
            var rejeu = new Rejeu(LecteurRejeu.Lire(Octets()), 50);
            var parInstantanes = new EtatGranules(rejeu);
            var complete = new EtatGranules(rejeu);
            int derniere = rejeu.NombreImages - 1;
            // En avant, en arrière, sur un instantané, entre deux, à la fin.
            int[] images = { 0, 7, 50, 49, 123, 300, 299, 301, derniere, 1, derniere / 2 };
            foreach (int image in images)
            {
                parInstantanes.AllerA(image);
                complete.RejouerDepuisLeDebut(image);
                CollectionAssert.AreEqual(complete.IdentifiantsTries(), parInstantanes.IdentifiantsTries(), $"image {image}");
            }
        }

        [Test]
        public void LesGranulesReconstitueesEgalentLeResumeDeChaqueImage()
        {
            var rejeu = new Rejeu(LecteurRejeu.Lire(Octets()));
            var granules = new EtatGranules(rejeu);
            for (int i = 0; i < rejeu.NombreImages; i++)
            {
                granules.AllerA(i);
                ResumeImage r = rejeu.Images[i].Resume;
                Assert.AreEqual((int)r.NombreGranules, granules.Nombre, $"image {i}");
                Assert.AreEqual(r.EnergieGranules, granules.EnergieTotale(), $"image {i}");
                // Cycle fermé de l'énergie.
                Assert.AreEqual(rejeu.Entete.EnergieTotaleMax, r.EnergieGranules + r.EnergieCreatures + r.Reservoir);
            }
        }

        [Test]
        public void UneVersionInconnueEstRefusee()
        {
            byte[] octets = Octets();
            octets[4] = 2;
            octets[5] = 0;
            var erreur = Assert.Throws<ExceptionRejeu>(() => LecteurRejeu.Lire(octets));
            StringAssert.Contains("version 2", erreur.Message);

            erreur = Assert.Throws<ExceptionRejeu>(() => LecteurRejeu.Lire(new byte[] { 1, 2, 3, 4, 5, 6, 7 }));
            StringAssert.Contains("signature GFRJ absente", erreur.Message);
        }

        [Test]
        public void UnFichierTronqueResteLisibleAvecUnAvertissement()
        {
            byte[] complet = Octets();
            int nombreImages = LecteurRejeu.Lire(complet).Images.Count;
            var moitie = new byte[complet.Length / 2];
            Array.Copy(complet, moitie, moitie.Length);

            FichierRejeu fichier = LecteurRejeu.Lire(moitie);
            Assert.IsFalse(fichier.Fin.HasValue);
            Assert.IsNotNull(fichier.Avertissement);
            StringAssert.Contains("tronqué", fichier.Avertissement);
            Assert.Greater(fichier.Images.Count, 0);
            Assert.Less(fichier.Images.Count, nombreImages);
        }

        [Test]
        public void ImageAuPasTrouveLaDerniereImageAtteinte()
        {
            var rejeu = new Rejeu(LecteurRejeu.Lire(Octets()));
            Assert.AreEqual(0, rejeu.ImageAuPas(0));
            Assert.AreEqual(10, rejeu.ImageAuPas(10.5)); // une image par pas
            Assert.AreEqual(rejeu.NombreImages - 1, rejeu.ImageAuPas(1e9));
            rejeu.Situer(10.25, out int image, out float fraction);
            Assert.AreEqual(10, image);
            Assert.AreEqual(0.25f, fraction, 1e-4f);
        }
    }
}
