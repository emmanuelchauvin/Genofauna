// Tests des calculs d'affichage du cerveau (Reseau), des champs de lignée et
// de prédation lus dans le rejeu de test (petit.gfrj, une fenêtre d'un monde
// qui évolue, avec la prédation).

using System;
using System.IO;
using Genofauna.Visionneuse;
using NUnit.Framework;
using UnityEngine;

namespace Genofauna.Tests
{
    public class TestsReseau
    {
        private static OrganeRejeu Oeil(float orientation)
        {
            return new OrganeRejeu { Type = TypeOrgane.Oeil, Orientation = orientation, Portee = 30f, DemiAngle = 0.5f };
        }

        private static OrganeRejeu Deplaceur(float cote)
        {
            return new OrganeRejeu { Type = TypeOrgane.Deplaceur, Position = new Vector2(-0.5f, cote), Force = 1f };
        }

        /// <summary>Créature à `paires` paires d'yeux, deux déplaceurs, et les
        /// câbles et neurones cachés donnés.</summary>
        private static DescriptionCreature Creature(int paires, int caches, CableRejeu[] cables, float[] biais)
        {
            var organes = new OrganeRejeu[2 * paires + 2];
            for (int p = 0; p < paires; p++)
            {
                organes[2 * p] = Oeil(0.4f);
                organes[2 * p + 1] = Oeil(-0.4f);
            }
            organes[2 * paires] = Deplaceur(0.6f);
            organes[2 * paires + 1] = Deplaceur(-0.6f);
            return new DescriptionCreature
            {
                Id = 1,
                Rayon = 1.5f,
                Organes = organes,
                NombreEntrees = 2 * paires,
                NombreSorties = 2,
                NombreCaches = caches,
                Cables = cables,
                Biais = biais,
            };
        }

        private static CableRejeu Cable(int source, int cible, float poids, bool actif = true)
        {
            return new CableRejeu { Source = source, Cible = cible, Poids = poids, Actif = actif };
        }

        [Test]
        public void SansNeuroneCacheLesSortiesSontDansLaDeuxiemeColonne()
        {
            // Câblage de Braitenberg : entrées 0 et 1, sorties 2 et 3.
            var d = Creature(1, 0, new[] { Cable(0, 3, 1f), Cable(1, 2, 1f) }, new[] { 0.1f, 0.1f });
            CollectionAssert.AreEqual(new[] { 0, 0, 1, 1 }, Reseau.Profondeurs(d));
        }

        [Test]
        public void LesCachesSontRangesSelonLeurPlusLongChemin()
        {
            // Entrées 0, 1 ; sorties 2, 3 ; cachés 4, 5 ; caché 6 sans source.
            // 0 → 4 → 5 → 2 et 1 → 5 : le caché 5 est à 2 (par 4), pas à 1.
            // Le câble inactif 4 → 6 compte aussi pour la mise en page.
            var cables = new[]
            {
                Cable(5, 2, 1f), Cable(1, 5, 1f), Cable(4, 5, 1f), Cable(0, 4, 1f),
                Cable(4, 6, 1f, actif: false),
            };
            var d = Creature(1, 3, cables, new float[5]);
            int[] p = Reseau.Profondeurs(d);
            Assert.AreEqual(0, p[0]);
            Assert.AreEqual(0, p[1]);
            Assert.AreEqual(1, p[4]);
            Assert.AreEqual(2, p[5]);
            Assert.AreEqual(2, p[6]);
            // Sorties : une colonne après le caché le plus profond.
            Assert.AreEqual(3, p[2]);
            Assert.AreEqual(3, p[3]);
        }

        [Test]
        public void LesCachesSontRecalculesAvecTanhEtSansLesCablesInactifs()
        {
            // 0 → 4 (poids 2), 4 → 5 (poids -1), 1 → 5 (inactif, ignoré) ;
            // biais : sorties 0,1 et 0,2, puis cachés 0,3 et 0,05.
            var cables = new[] { Cable(4, 5, -1f), Cable(0, 4, 2f), Cable(1, 5, 5f, actif: false), Cable(5, 2, 1f) };
            var d = Creature(1, 2, cables, new[] { 0.1f, 0.2f, 0.3f, 0.05f });
            int[] profondeurs = Reseau.Profondeurs(d);
            float[] v = Reseau.Valeurs(d, new[] { 0.4f, 0.9f }, new[] { 0.7f, 0.2f }, profondeurs);

            float cache4 = (float)Math.Tanh(0.3 + 2.0 * 0.4);
            float cache5 = (float)Math.Tanh(0.05 - cache4);
            Assert.AreEqual(0.4f, v[0]);
            Assert.AreEqual(0.9f, v[1]);
            // Les sorties sont celles enregistrées (pas recalculées).
            Assert.AreEqual(0.7f, v[2]);
            Assert.AreEqual(0.2f, v[3]);
            Assert.AreEqual(cache4, v[4], 1e-6f);
            Assert.AreEqual(cache5, v[5], 1e-6f);
        }

        [Test]
        public void SansValeursEnregistreesToutVautZero()
        {
            var d = Creature(1, 1, new[] { Cable(0, 4, 1f) }, new[] { 0f, 0f, 0.5f });
            float[] v = Reseau.Valeurs(d, null, null, Reseau.Profondeurs(d));
            CollectionAssert.AreEqual(new float[5], v);
        }

        [Test]
        public void LesYeuxSontNumerotesQuandIlYAPlusieursPaires()
        {
            var une = Creature(1, 0, new CableRejeu[0], new float[2]);
            Assert.AreEqual("œil G", Reseau.NomEntree(une, 0));
            Assert.AreEqual("œil D", Reseau.NomEntree(une, 1));

            var trois = Creature(3, 0, new CableRejeu[0], new float[2]);
            string[] noms = new string[6];
            for (int k = 0; k < 6; k++) noms[k] = Reseau.NomEntree(trois, k);
            CollectionAssert.AreEqual(new[] { "œil G 1", "œil D 1", "œil G 2", "œil D 2", "œil G 3", "œil D 3" }, noms);
            Assert.AreEqual("dépl. G", Reseau.NomSortie(trois, 0));
            Assert.AreEqual("dépl. D", Reseau.NomSortie(trois, 1));
        }

        [Test]
        public void AvecTroisCanauxLesEntreesPortentLOeilEtLeCanal()
        {
            var d = Creature(1, 0, new CableRejeu[0], new float[2]);
            d.NombreEntrees = 6;
            Assert.AreEqual(3, Reseau.NombreCanaux(d));
            string[] noms = new string[6];
            for (int k = 0; k < 6; k++) noms[k] = Reseau.NomEntree(d, k);
            CollectionAssert.AreEqual(new[]
            {
                "œil G · nourriture", "œil G · petite", "œil G · danger",
                "œil D · nourriture", "œil D · petite", "œil D · danger",
            }, noms);
            Assert.AreEqual("G dang.", Reseau.NomEntreeCourt(d, 2));
            Assert.AreEqual("œil G", Reseau.NomEntreeCourt(Creature(1, 0, new CableRejeu[0], new float[2]), 0));
        }

        [Test]
        public void LaClasseSuitLaMachoireEtLeRegimeCommeDansLeCoeur()
        {
            var d = Creature(1, 0, new CableRejeu[0], new float[2]);
            d.Regime = 0.9f;
            Assert.AreEqual(0, Reseau.Classe(d), "sans mâchoire : herbivore");
            d.Machoire = 0.5f;
            Assert.AreEqual(2, Reseau.Classe(d));
            d.Regime = 0.5f;
            Assert.AreEqual(1, Reseau.Classe(d));
            d.Regime = 0.29f;
            Assert.AreEqual(0, Reseau.Classe(d));
        }

        [Test]
        public void LesMorsuresEtLesMortsTueesSontLuesEtComptees()
        {
            string chemin = Path.Combine(Application.dataPath, "Tests", "Donnees", "petit.gfrj");
            Rejeu rejeu = Rejeu.Charger(chemin);
            Assert.IsTrue(rejeu.Entete.Predation);
            Assert.AreEqual(3, rejeu.Entete.NombreCanaux);
            int derniere = rejeu.NombreImages - 1;
            Assert.Greater(rejeu.MorsuresCumulees[derniere], 0, "le rejeu de test doit contenir des morsures");
            Assert.Greater(rejeu.TueesCumulees[derniere], 0, "et des morts tuées");

            int machoires = 0;
            long proies = 0;
            foreach (VieCreature vie in rejeu.Vies.Values)
            {
                DescriptionCreature d = vie.Description;
                if (d.Machoire > 0f) machoires++;
                Assert.That(d.Regime, Is.InRange(0f, 1f));
                Assert.AreEqual(0, d.NombreEntrees % 3, "trois canaux par œil");
                proies += vie.ProiesTueesA(rejeu.DernierPas) - d.ProiesTuees;
                if (vie.TueePar != 0)
                {
                    // Le tueur a une mâchoire.
                    Assert.IsTrue(rejeu.Vies.TryGetValue(vie.TueePar, out VieCreature tueuse));
                    Assert.Greater(tueuse.Description.Machoire, 0f);
                }
            }
            Assert.Greater(machoires, 0);
            Assert.AreEqual((long)rejeu.TueesCumulees[derniere], proies, "chaque mort tuée compte chez sa tueuse");

            // Population par classe : la somme fait la population.
            for (int i = 0; i < rejeu.NombreImages; i += 50)
            {
                int somme = 0;
                foreach (int[] classe in rejeu.PopulationParClasse) somme += classe[i];
                Assert.AreEqual(rejeu.Population[i], somme, $"image {i}");
            }
        }

        [Test]
        public void UneLigneeGardeSaCouleurEtDeuxLigneesVoisinesSeDistinguent()
        {
            Assert.AreEqual(Reseau.CouleurLignee(42), Reseau.CouleurLignee(42));
            for (ulong f = 1; f < 50; f++)
            {
                Color a = Reseau.CouleurLignee(f), b = Reseau.CouleurLignee(f + 1);
                float ecart = Mathf.Abs(a.r - b.r) + Mathf.Abs(a.g - b.g) + Mathf.Abs(a.b - b.b);
                Assert.Greater(ecart, 0.01f, $"fondateurs {f} et {f + 1}");
            }
        }

        [Test]
        public void LesPetitsHeritentDeLaLigneeEtSontComptesChezLeParent()
        {
            string chemin = Path.Combine(Application.dataPath, "Tests", "Donnees", "petit.gfrj");
            Rejeu rejeu = Rejeu.Charger(chemin);

            int naissances = 0;
            foreach (ImageRejeu image in rejeu.Images)
            {
                foreach (Evenement e in image.Evenements)
                {
                    if (e.Type != TypeEvenement.Naissance || e.Description.DebutFenetre) continue;
                    DescriptionCreature petit = e.Description;
                    if (petit.Origine != OrigineCreature.Reproduction) continue;
                    naissances++;
                    // Le parent est vivant dans la fenêtre, donc décrit.
                    Assert.IsTrue(rejeu.Vies.TryGetValue(petit.Parent, out VieCreature parent), $"parent de {petit.Id}");
                    Assert.AreEqual(parent.Description.Generation + 1, petit.Generation);
                    Assert.AreEqual(parent.Description.Fondateur, petit.Fondateur);
                    Assert.AreEqual(0u, petit.Descendants);
                }
            }
            Assert.Greater(naissances, 0, "le rejeu de test doit contenir des naissances");

            // Chaque naissance vue s'ajoute aux descendants de son parent.
            Assert.Greater(rejeu.PremierPas, 0UL, "petit.gfrj est une fenêtre qui ne commence pas au pas 0");
            long ajoutes = 0;
            foreach (VieCreature vie in rejeu.Vies.Values)
            {
                Assert.AreEqual((long)vie.Description.Descendants, vie.DescendantsA(rejeu.PremierPas - 1));
                ajoutes += vie.DescendantsA(rejeu.DernierPas) - vie.Description.Descendants;
            }
            Assert.AreEqual((long)naissances, ajoutes);
        }
    }
}
