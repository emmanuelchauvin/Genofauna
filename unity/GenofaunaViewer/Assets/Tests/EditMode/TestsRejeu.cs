// Tests de la visionneuse (mode édition) : le lecteur C# relit le rejeu de test
// écrit par l'atelier Rust (Assets/Tests/Donnees/petit.gfrj, une fenêtre de
// rejeu d'un monde qui évolue) et retrouve ce que l'atelier en dit
// (petit.info.txt, sortie de « genofauna-lab rejeu-info »). Il relit aussi
// corps-varies.gfrj (corps modifiés à la main), croissance.gfrj (petits qui
// grandissent, étape 5c) et petit-v3.gfrj (ancien format, version 3).
// Régénérer ces fichiers : scripts/generer-rejeu-test.ps1.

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

        /// <summary>Toutes les descriptions de créatures (événements de naissance).</summary>
        private static List<DescriptionCreature> Descriptions(FichierRejeu fichier)
        {
            var descriptions = new List<DescriptionCreature>();
            foreach (ImageRejeu image in fichier.Images)
            {
                foreach (Evenement e in image.Evenements)
                {
                    if (e.Type == TypeEvenement.Naissance) descriptions.Add(e.Description);
                }
            }
            return descriptions;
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
            Assert.AreEqual(info["pas_debut"], fichier.Entete.PasDebut.ToString());
            Assert.AreEqual(info["pas_debut"], fichier.Images[0].Pas.ToString());
            Assert.AreEqual(info["evolution"], fichier.Entete.Evolution ? "oui" : "non");
            Assert.AreEqual(info["predation"], fichier.Entete.Predation ? "oui" : "non");
            Assert.AreEqual(info["canaux"], fichier.Entete.NombreCanaux.ToString());
            Assert.AreEqual(info["morsures"], Compter(fichier, TypeEvenement.Morsure).ToString());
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

            // Naissances : présentes au début de la fenêtre, petits,
            // réensemencements ; lignée et cerveaux.
            int presentes = 0, reproductions = 0, reensemencements = 0, caches = 0, inactifs = 0;
            uint generationMax = 0;
            foreach (DescriptionCreature d in Descriptions(fichier))
            {
                if (d.DebutFenetre) presentes++;
                else if (d.Origine == OrigineCreature.Reproduction) reproductions++;
                else if (d.Origine == OrigineCreature.Reensemencement) reensemencements++;
                generationMax = Math.Max(generationMax, d.Generation);
                caches += d.NombreCaches;
                foreach (CableRejeu c in d.Cables) if (!c.Actif) inactifs++;
            }
            Assert.AreEqual(info["presentes_debut"], presentes.ToString());
            Assert.AreEqual(info["reproductions"], reproductions.ToString());
            Assert.AreEqual(info["reensemencements"], reensemencements.ToString());
            Assert.AreEqual(info["generation_max"], generationMax.ToString());
            Assert.AreEqual(info["neurones_caches"], caches.ToString());
            Assert.AreEqual(info["cables_inactifs"], inactifs.ToString());
        }

        [Test]
        public void LesCreaturesSontDecritesCompletement()
        {
            var rejeu = new Rejeu(LecteurRejeu.Lire(Octets()));
            Assert.AreEqual(int.Parse(Info()["creatures_nees"]), rejeu.Vies.Count);
            int mortesDejaPresentes = 0;
            foreach (VieCreature vie in rejeu.Vies.Values)
            {
                DescriptionCreature d = vie.Description;
                // Corps issu d'un génome : des paires d'yeux, 2 déplaceurs, 1 bouche.
                int yeux = 0, deplaceurs = 0;
                foreach (OrganeRejeu o in d.Organes)
                {
                    if (o.Type == TypeOrgane.Oeil)
                    {
                        yeux++;
                        Assert.Greater(o.Portee, 0f);
                        Assert.Greater(o.DemiAngle, 0f);
                    }
                    if (o.Type == TypeOrgane.Deplaceur)
                    {
                        deplaceurs++;
                        Assert.Greater(o.Force, 0f);
                    }
                }
                Assert.AreEqual(0, yeux % 2);
                Assert.AreEqual(2, deplaceurs);
                Assert.AreEqual(yeux + 3, d.Organes.Length);
                Assert.IsFalse(d.Hasard);
                Assert.AreEqual(yeux * rejeu.Entete.NombreCanaux, d.NombreEntrees); // canaux par œil
                Assert.AreEqual(2, d.NombreSorties);
                Assert.AreEqual(d.NombreSorties + d.NombreCaches, d.Biais.Length);

                // Lignée : un petit est de la génération suivante, dans la lignée de son parent.
                if (!d.DebutFenetre && d.Origine == OrigineCreature.Reproduction)
                {
                    DescriptionCreature parent = rejeu.Vies[d.Parent].Description;
                    Assert.AreEqual(parent.Generation + 1, d.Generation);
                    Assert.AreEqual(parent.Fondateur, d.Fondateur);
                }
                if (d.Origine != OrigineCreature.Reproduction)
                {
                    Assert.AreEqual(0UL, d.Parent);
                }

                // L'âge et les repas recalculés égalent ceux annoncés à la mort,
                // y compris pour une créature déjà vivante au début de la fenêtre.
                if (vie.PasMort.HasValue)
                {
                    Assert.AreEqual(vie.AgeMort, vie.AgeA(vie.PasMort.Value));
                    Assert.AreEqual((int)vie.GranulesMangeesMort, vie.GranulesMangeesA(vie.PasMort.Value));
                    if (d.DebutFenetre) mortesDejaPresentes++;
                }
            }
            Assert.Greater(mortesDejaPresentes, 0, "le rejeu de test doit montrer des morts de créatures déjà présentes");
        }

        [Test]
        public void ChaqueOeilGardeSaPorteeEtSonOuverture()
        {
            // corps-varies.gfrj : la première créature a 3 paires d'yeux, longue
            // et étroite, moyenne, courte et large (voir l'atelier,
            // generer_rejeu_corps_varies).
            FichierRejeu fichier = LecteurRejeu.Lire(File.ReadAllBytes(Donnees("corps-varies.gfrj")));
            DescriptionCreature d = Descriptions(fichier)[0];
            var portees = new List<float>();
            var ouvertures = new List<float>();
            foreach (OrganeRejeu o in d.Organes)
            {
                if (o.Type != TypeOrgane.Oeil) continue;
                portees.Add(o.Portee);
                ouvertures.Add(o.DemiAngle);
            }
            CollectionAssert.AreEqual(new[] { 25f, 25f, 12f, 12f, 6f, 6f }, portees);
            CollectionAssert.AreEqual(new[] { 0.2f, 0.2f, 0.6f, 0.6f, 1.2f, 1.2f }, ouvertures);
            Assert.AreEqual(2.5f, d.Rayon);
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
            // Les anciennes versions 1 et 2 comme une version future sont refusées.
            foreach (byte version in new byte[] { 1, 2, 5 })
            {
                byte[] octets = Octets();
                octets[4] = version;
                octets[5] = 0;
                var refus = Assert.Throws<ExceptionRejeu>(() => LecteurRejeu.Lire(octets));
                StringAssert.Contains($"version {version}", refus.Message);
            }

            var erreur = Assert.Throws<ExceptionRejeu>(() => LecteurRejeu.Lire(new byte[] { 1, 2, 3, 4, 5, 6, 7 }));
            StringAssert.Contains("signature GFRJ absente", erreur.Message);
        }

        /// <summary>Rayon de naissance de chaque créature, d'après les naissances
        /// lues jusqu'à l'image donnée (comprise).</summary>
        private static Dictionary<ulong, DescriptionCreature> Naissances(FichierRejeu fichier, int jusqua)
        {
            var naissances = new Dictionary<ulong, DescriptionCreature>();
            for (int i = 0; i <= jusqua; i++)
            {
                foreach (Evenement e in fichier.Images[i].Evenements)
                {
                    if (e.Type == TypeEvenement.Naissance) naissances[e.Description.Id] = e.Description;
                }
            }
            return naissances;
        }

        [Test]
        public void SansCroissanceLeRayonDesImagesEstCeluiDeLaNaissance()
        {
            FichierRejeu fichier = LecteurRejeu.Lire(Octets());
            var naissances = Naissances(fichier, fichier.Images.Count - 1);
            foreach (ImageRejeu image in fichier.Images)
            {
                foreach (EtatCreature c in image.Creatures)
                {
                    Assert.Greater(c.Rayon, 0f);
                    Assert.AreEqual(naissances[c.Id].Rayon, c.Rayon);
                }
            }
        }

        [Test]
        public void AvecLaCroissanceLesJuvenilesGrandissentDImageEnImage()
        {
            FichierRejeu fichier = LecteurRejeu.Lire(File.ReadAllBytes(Donnees("croissance.gfrj")));
            var naissances = Naissances(fichier, fichier.Images.Count - 1);
            int ontGrandi = 0;
            foreach (ImageRejeu image in fichier.Images)
            {
                foreach (EtatCreature c in image.Creatures)
                {
                    DescriptionCreature d = naissances[c.Id];
                    Assert.GreaterOrEqual(c.Rayon, d.Rayon, "un corps ne rapetisse pas");
                    Assert.AreEqual(c.Rayon, LecteurRejeu.RayonActuel(c, d));
                    if (c.Rayon > d.Rayon) ontGrandi++;
                }
            }
            Assert.Greater(ontGrandi, 0, "des juvéniles grandissent pendant la fenêtre");
        }

        [Test]
        public void UnRejeuDeVersion3SeLitAvecLeRayonDeNaissance()
        {
            FichierRejeu ancien = LecteurRejeu.Lire(File.ReadAllBytes(Donnees("petit-v3.gfrj")));
            FichierRejeu nouveau = LecteurRejeu.Lire(Octets());
            Assert.IsNull(ancien.Avertissement);
            // Même simulation : même nombre d'images, même empreinte finale.
            Assert.AreEqual(nouveau.Images.Count, ancien.Images.Count);
            Assert.AreEqual(nouveau.Fin.Value.EmpreinteFinale, ancien.Fin.Value.EmpreinteFinale);
            var naissances = Naissances(ancien, ancien.Images.Count - 1);
            foreach (ImageRejeu image in ancien.Images)
            {
                foreach (EtatCreature c in image.Creatures)
                {
                    Assert.AreEqual(0f, c.Rayon, "pas de rayon dans une image de version 3");
                    Assert.AreEqual(naissances[c.Id].Rayon, LecteurRejeu.RayonActuel(c, naissances[c.Id]));
                }
            }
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
        public void LesObstaclesViennentDuCoeur()
        {
            // Sans fourré (rejeu de test) : aucun obstacle.
            var rejeu = new Rejeu(LecteurRejeu.Lire(Octets()));
            Assert.AreEqual(0, rejeu.Obstacles.Length);
            // Un fourré : 8 murs, le premier en bas à gauche du passage.
            string config = "largeur = 100.0\nhauteur = 100.0\n[[fourres]]\ncentre = [25.0, 25.0]\n" +
                            "cote = 14.0\nepaisseur = 2.0\npassage = 2.3\n";
            float[] obstacles = GenofaunaNative.ObstaclesDepuisConfig(config);
            Assert.AreEqual(32, obstacles.Length);
            Assert.AreEqual(18f, obstacles[0], 1e-4f);
            Assert.AreEqual(18f, obstacles[1], 1e-4f);
            Assert.AreEqual(23.85f, obstacles[2], 1e-4f);
            Assert.AreEqual(20f, obstacles[3], 1e-4f);
            // Configuration refusée (fourré hors du monde) : null.
            Assert.IsNull(GenofaunaNative.ObstaclesDepuisConfig(config.Replace("100.0", "20.0")));
        }

        [Test]
        public void ImageAuPasTrouveLaDerniereImageAtteinte()
        {
            var rejeu = new Rejeu(LecteurRejeu.Lire(Octets()));
            // La fenêtre commence au pas PremierPas (image 0).
            double debut = rejeu.PremierPas;
            Assert.Greater(debut, 0.0);
            Assert.AreEqual(0, rejeu.ImageAuPas(0));
            Assert.AreEqual(0, rejeu.ImageAuPas(debut));
            Assert.AreEqual(10, rejeu.ImageAuPas(debut + 10.5)); // une image par pas
            Assert.AreEqual(rejeu.NombreImages - 1, rejeu.ImageAuPas(1e9));
            rejeu.Situer(debut + 10.25, out int image, out float fraction);
            Assert.AreEqual(10, image);
            Assert.AreEqual(0.25f, fraction, 1e-4f);
        }
    }
}
