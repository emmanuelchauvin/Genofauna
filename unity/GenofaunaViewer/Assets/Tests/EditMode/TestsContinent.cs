// Tests d'intégration C# ↔ Rust natif (étape 8a) : vérifie le marshaling des
// structures FFI, l'avancement temps réel du continent 2 × 2, le détail JSON
// d'une créature, l'export/import bestiaire et le transfert inter-îlots.

using System.IO;
using Genofauna.Continent;
using Genofauna.Planete3D;
using NUnit.Framework;
using UnityEngine;

namespace Genofauna.Tests
{
    public class TestsContinent
    {
        private static string RacineDepot()
        {
            return Path.GetFullPath(Path.Combine(Application.dataPath, "..", "..", ".."));
        }

        [Test]
        public void ArchipelNatifCycleCompletEtConservationEnergie()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-7b-ctrnn.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/proies-5a.json:12;genomes/predateur-amorce.json:2",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);
            Assert.AreEqual("savane", archipel.NomsIlots[0]);
            Assert.AreEqual("foret", archipel.NomsIlots[1]);
            Assert.AreEqual("polaire", archipel.NomsIlots[2]);
            Assert.AreEqual("aride", archipel.NomsIlots[3]);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            // Avance pas à pas puis sur une tranche complète.
            archipel.Avancer(5);
            archipel.Avancer(25);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            Assert.IsTrue(archipel.StatsIlot(1, out GfStatIlot statsForet));
            Assert.AreEqual(30UL, statsForet.Pas);
            Assert.GreaterOrEqual(statsForet.Population, 10u);
            Assert.AreEqual(32 * 4, archipel.ObstaclesParIlot[1].Length, "4 fourrés × 8 murs × 4 floats");

            GfCreature[] creatures = null;
            int nb = archipel.LireCreatures(0, ref creatures);
            Assert.Greater(nb, 0);
            ulong id = creatures[0].Id;

            DetailCreature detail = archipel.DetailCreature(0, id);
            Assert.IsNotNull(detail);
            Assert.AreEqual(id, detail.id);
            Assert.AreEqual("savane", detail.ilot);
            Assert.Greater(detail.nb_entrees, 0);

            // Export bestiaire + import manuel dans aride (3).
            string json = archipel.ExporterCreatureJson(0, id, out string errExp);
            Assert.IsNotNull(json, errExp);
            ulong idImp = archipel.ImporterCreatureJson(3, json, out string errImp);
            Assert.Greater(idImp, 0UL, errImp);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            // Transfert direct de savane (0) vers polaire (2).
            ulong idTrans = archipel.TransfererCreature(0, id, 2, out string errTr);
            Assert.Greater(idTrans, 0UL, errTr);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);
        }

        [Test]
        public void ArchipelNatif8b1Relief400x400EtClimat()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-8b-relief.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/proies-5a.json:12;genomes/predateur-amorce.json:3",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 8b.1 échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            // Les 4 îlots doivent exposer une grille 65×65 avec eau, relief et fertilité en patchs.
            for (int r = 0; r < 4; r++)
            {
                TerrainIlot t = archipel.TerrainsParIlot[r];
                Assert.IsNotNull(t);
                Assert.IsTrue(t.Actif, $"Terrain inactif sur îlot {r}");
                Assert.AreEqual(64, t.Resolution);
                Assert.AreEqual(65 * 65, t.Hauteurs.Length);
                Assert.AreEqual(65 * 65, t.Fertilites.Length);
                bool aEau = false;
                bool aPatchFertile = false;
                float maxH = float.NegativeInfinity;
                for (int i = 0; i < t.Hauteurs.Length; i++)
                {
                    if (t.Hauteurs[i] < t.NiveauEau) aEau = true;
                    if (t.Hauteurs[i] > maxH) maxH = t.Hauteurs[i];
                    if (t.Fertilites[i] > 0.75f) aPatchFertile = true;
                }
                Assert.IsTrue(aEau, $"Îlot {r} doit avoir de l'eau");
                Assert.IsTrue(aPatchFertile, $"Îlot {r} doit avoir des patchs fertiles");
                Assert.Greater(maxH, 6f, $"Îlot {r} doit avoir du relief");
            }

            Assert.IsTrue(archipel.StatsIlot(0, out GfStatIlot st0));
            Assert.AreEqual(400f, st0.Largeur, 1e-3f);

            // Avance d'un quart de jour (45 s = 1350 pas) : lumière monte de l'aube vers midi.
            archipel.Avancer(1350);
            Assert.IsTrue(archipel.StatsIlot(0, out GfStatIlot st1));
            Assert.Greater(Mathf.Abs(st1.Lumiere - st0.Lumiere), 0.25f);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            // Les créatures terrestres doivent rester hors eau et exposer leurs champs d'animation 8b.2.
            GfCreature[] creatures = null;
            int nb = archipel.LireCreatures(0, ref creatures);
            Assert.Greater(nb, 0);
            for (int i = 0; i < nb; i++)
            {
                Assert.GreaterOrEqual(creatures[i].Altitude, archipel.TerrainsParIlot[0].NiveauEau - 0.05f);
                Assert.Greater(creatures[i].ForceMoteur, 0.2f);
                Assert.Greater(creatures[i].PorteeOeil, 4f);
            }
        }

        [Test]
        public void ArchipelNatif8b3aFloreEtDeltaNet()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-8b3a-flore.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/proies-5a.json:12;genomes/predateur-grands-espaces.json:3",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 8b.3a échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            // Vérifier la présence des variétés végétales propres à savane (0, 1, 2) et forêt (0, 2, 3).
            GfGranule[] granSav = null;
            int nbSav = archipel.LireGranules(0, ref granSav);
            Assert.Greater(nbSav, 100);
            bool savA0 = false, savA1 = false, savA2 = false;
            for (int i = 0; i < nbSav; i++)
            {
                if (granSav[i].Espece == 0) savA0 = true;
                else if (granSav[i].Espece == 1) savA1 = true;
                else if (granSav[i].Espece == 2) savA2 = true;
            }
            Assert.IsTrue(savA0 && savA1 && savA2, "Savane doit contenir herbe (0), fruits or (1) et baies pourpre (2)");

            archipel.Avancer(300);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            GfCreature[] cr = null;
            int nbCr = archipel.LireCreatures(0, ref cr);
            Assert.Greater(nbCr, 0);
            DetailCreature detail = archipel.DetailCreature(0, cr[0].Id);
            Assert.IsNotNull(detail);
            Assert.IsTrue(detail.flore_actif);
            Assert.AreEqual(1, detail.flore_fruit);
            Assert.AreEqual(2, detail.flore_toxique);
            Assert.IsNotNull(detail.memoire_delta);
            Assert.AreEqual(4, detail.memoire_delta.Length);
        }

        [Test]
        public void ArchipelNatif8b3bCarapaceEtCanalAllieCri()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-8b3b-social.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/proies-5a.json:12;genomes/predateur-grands-espaces.json:3",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 8b.3b échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);
            archipel.Avancer(180);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            GfCreature[] cr = null;
            int nbCr = archipel.LireCreatures(0, ref cr);
            Assert.Greater(nbCr, 0);
            for (int i = 0; i < nbCr; i++)
            {
                Assert.GreaterOrEqual(cr[i].Carapace, 0f);
                Assert.LessOrEqual(cr[i].Carapace, 1f);
                Assert.GreaterOrEqual(cr[i].Cri, 0f);
                Assert.LessOrEqual(cr[i].Cri, 1f);
            }

            DetailCreature detail = archipel.DetailCreature(0, cr[0].Id);
            Assert.IsNotNull(detail);
            Assert.IsTrue(detail.social_actif);
            Assert.AreEqual(4, detail.nb_canaux);
            Assert.AreEqual(3, detail.nb_sorties);
        }

        [Test]
        public void ArchipelNatif8b3cVieAquatiqueEtAmphibie()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-8b3c-aquatique.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/proies-5a.json:12;genomes/predateur-grands-espaces.json:3",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 8b.3c échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);

            // Des algues (granules sous le niveau de l'eau) doivent exister dans le lac de savane.
            GfGranule[] granSav = null;
            int nbSav = archipel.LireGranules(0, ref granSav);
            Assert.Greater(nbSav, 100);
            float eauSav = archipel.TerrainsParIlot[0].NiveauEau;
            bool aAlgue = false;
            for (int i = 0; i < nbSav; i++)
            {
                if (granSav[i].Altitude < eauSav) { aAlgue = true; break; }
            }
            Assert.IsTrue(aAlgue, "Savane doit contenir des algues dans le lac");

            archipel.Avancer(180);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            GfCreature[] cr = null;
            int nbCr = archipel.LireCreatures(0, ref cr);
            Assert.Greater(nbCr, 0);
            DetailCreature detail = archipel.DetailCreature(0, cr[0].Id);
            Assert.IsNotNull(detail);
            Assert.IsTrue(detail.vie_aquatique);
            Assert.GreaterOrEqual(detail.aquatique, 0f);
            Assert.LessOrEqual(detail.aquatique, 1f);
        }

        [Test]
        public void ArchipelNatif9aOiseauxEtVol3D()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-9a-oiseaux.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/proies-5a.json:12;genomes/predateur-champion-8b1.json:3",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 9a échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);
            archipel.Avancer(180);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            GfCreature[] cr = null;
            int nbCr = archipel.LireCreatures(0, ref cr);
            Assert.Greater(nbCr, 0);
            DetailCreature detail = archipel.DetailCreature(0, cr[0].Id);
            Assert.IsNotNull(detail);
            Assert.IsTrue(detail.vol_actif);
            Assert.GreaterOrEqual(detail.vol, 0f);
            Assert.LessOrEqual(detail.vol, 1f);
            Assert.GreaterOrEqual(detail.hauteur_vol, 0f);
        }

        [Test]
        public void ArchipelNatif9bPlanete6FacesSphere()
        {
            string config = Path.Combine(RacineDepot(), "config", "planete-6faces-9b-sphere.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/herbivore-champion-8b3c.json:6;genomes/oiseau-champion-9a.json:3;genomes/poisson-champion-8b3c.json:3;genomes/meute-carnivore-8b3c.json:2;genomes/requin-champion-9a.json:2",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création planète 9b échouée : {erreur}");
            Assert.AreEqual(6, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_320_000.0, budget, 1e-2);
            archipel.Avancer(180);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            for (int r = 0; r < 6; r++)
            {
                Assert.IsNotNull(archipel.TerrainsParIlot[r]);
                Assert.IsTrue(archipel.TerrainsParIlot[r].Actif);
            }
        }

        [Test]
        public void CartePlanete96TopologieEtParcellesVerrouillees()
        {
            InfoParcelle96[] carte = CartePlanete96.ConstruireCarte();
            Assert.AreEqual(96, carte.Length);

            int nbActifs = 0;
            int nbVerrouillesTerre = 0;
            int nbOceans = 0;
            int nbAdjacentes = 0;
            for (int i = 0; i < carte.Length; i++)
            {
                Assert.AreEqual(i, carte[i].Id);
                if (carte[i].RangIlotActif >= 0) nbActifs++;
                else if (carte[i].EstOcean) nbOceans++;
                else nbVerrouillesTerre++;
                if (carte[i].AdjacenteActif) nbAdjacentes++;

                float alt = CartePlanete96.AltitudeParcelleVerrouillee(in carte[i], 0.5f, 0.5f);
                Assert.IsFalse(float.IsNaN(alt));
            }
            Assert.AreEqual(4, nbActifs);
            Assert.AreEqual(8, nbAdjacentes);
            Assert.Greater(nbVerrouillesTerre, 40);
            Assert.Greater(nbOceans, 20);
        }

        [Test]
        public void GenerateurTexturesTerrainProduitPackPbr512Complet()
        {
            using var pack = GenerateurTexturesTerrain.ConstruirePack();
            Assert.IsNotNull(pack.HerbeAlbedo);
            Assert.IsNotNull(pack.HerbeNormal);
            Assert.IsNotNull(pack.SableAlbedo);
            Assert.IsNotNull(pack.SableNormal);
            Assert.IsNotNull(pack.RocheAlbedo);
            Assert.IsNotNull(pack.RocheNormal);
            Assert.IsNotNull(pack.NeigeAlbedo);
            Assert.IsNotNull(pack.NeigeNormal);
            Assert.AreEqual(1024, pack.HerbeAlbedo.width);
            Assert.AreEqual(1024, pack.RocheNormal.height);
        }

        [Test]
        public void ArchipelNatif10aReproductionSexueeEtSpeciation()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-10a-speciation.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/herbivore-champion-8b3c.json:8;genomes/oiseau-champion-9a.json:4;genomes/poisson-champion-8b3c.json:4;genomes/meute-carnivore-8b3c.json:4",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 10a échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);
            archipel.Avancer(180);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            Assert.IsTrue(archipel.StatsIlot(0, out GfStatIlot st));
            Assert.AreEqual(1, st.ReproductionSexuee, "reproduction sexuée doit être active");
            Assert.GreaterOrEqual(st.NbEspeces, 3u, "les champions de niches différentes doivent former au moins 3 espèces distinctes");

            GfCreature[] cr = null;
            int nbCr = archipel.LireCreatures(0, ref cr);
            Assert.Greater(nbCr, 0);
            Assert.Greater(cr[0].EspeceId, 0u);

            DetailCreature detail = archipel.DetailCreature(0, cr[0].Id);
            Assert.IsNotNull(detail);
            Assert.IsTrue(detail.reproduction_sexuee);
            Assert.AreEqual(cr[0].EspeceId, detail.espece_id);
        }

        [Test]
        public void SelectionVegetationAccepteLeRayonEtIgnoreLesFauxImpacts()
        {
            var rayon = new Ray(Vector3.zero, Vector3.forward);

            Assert.IsTrue(RenduTerrain3D.RayonIntersecteSphereSelection(
                rayon, new Vector3(0.5f, 0f, 10f), 1f, 0f, out float distance, out _));
            Assert.AreEqual(10f, distance, 1e-4f);

            Assert.IsFalse(RenduTerrain3D.RayonIntersecteSphereSelection(
                rayon, new Vector3(1.1f, 0f, 10f), 1f, 0f, out _, out _));
            Assert.IsFalse(RenduTerrain3D.RayonIntersecteSphereSelection(
                rayon, new Vector3(0f, 0f, -10f), 1f, 0f, out _, out _));
        }

        [Test]
        public void ArchipelNatif10bCognitionCamouflageEtApprentissageSocial()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-10b-cognition.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/herbivore-champion-8b3c.json:8;genomes/oiseau-champion-9a.json:4;genomes/poisson-champion-8b3c.json:4;genomes/meute-carnivore-8b3c.json:4",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 10b échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);
            archipel.Avancer(180);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            Assert.IsTrue(archipel.StatsIlot(0, out GfStatIlot st));
            Assert.GreaterOrEqual(st.CamouflageMoy, 0f);
            Assert.LessOrEqual(st.CamouflageMoy, 1f);

            GfCreature[] cr = null;
            int nbCr = archipel.LireCreatures(0, ref cr);
            Assert.Greater(nbCr, 0);
            Assert.GreaterOrEqual(cr[0].Camouflage, 0f);
            Assert.LessOrEqual(cr[0].Camouflage, 1f);

            DetailCreature detail = archipel.DetailCreature(0, cr[0].Id);
            Assert.IsNotNull(detail);
            Assert.IsTrue(detail.cognition_actif);
            Assert.AreEqual(cr[0].Camouflage, detail.camouflage, 1e-5f);
        }

        [Test]
        public void ArchipelNatif10cVeninOlfactionEtMicroFaune()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-10c-complet.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/herbivore-champion-8b3c.json:8;genomes/oiseau-champion-9a.json:4;genomes/poisson-champion-8b3c.json:4;genomes/meute-carnivore-8b3c.json:4",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 10c échouée : {erreur}");
            Assert.AreEqual(4, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_080_000.0, budget, 1e-2);
            archipel.Avancer(180);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            Assert.IsTrue(archipel.StatsIlot(0, out GfStatIlot st));
            Assert.GreaterOrEqual(st.VeninMoy, 0f);
            Assert.LessOrEqual(st.VeninMoy, 1f);

            GfCreature[] cr = null;
            int nbCr = archipel.LireCreatures(0, ref cr);
            Assert.Greater(nbCr, 0);
            DetailCreature detail = archipel.DetailCreature(0, cr[0].Id);
            Assert.IsNotNull(detail);
            Assert.IsTrue(detail.ecologie_actif);
            Assert.AreEqual(cr[0].Venin, detail.venin, 1e-5f);
        }

        [Test]
        public void ArchipelNatifGlobe6Complet10cModesEtEssaims()
        {
            string config = Path.Combine(RacineDepot(), "config", "planete-6faces-10c-complet.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/herbivore-champion-8b3c.json:6;genomes/oiseau-champion-9a.json:3;genomes/poisson-champion-8b3c.json:3;genomes/meute-carnivore-8b3c.json:2;genomes/requin-champion-9a.json:2",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création Globe 6 10c échouée : {erreur}");
            Assert.AreEqual(6, archipel.NombreIlots);

            double budget = archipel.BudgetGlobal();
            Assert.AreEqual(1_320_000.0, budget, 1e-2);
            archipel.Avancer(120);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            Assert.IsTrue(archipel.StatsIlot(0, out GfStatIlot st));
            Assert.AreEqual(1, st.ReproductionSexuee);
            Assert.GreaterOrEqual(st.NbEspeces, 3u);
            Assert.Greater(st.EntropieEspeces, 0f);
            Assert.GreaterOrEqual(st.NbNiches, 3u);
            Assert.Greater(st.ComplexiteEffective, 0f);

            GfEssaim[] essaims = null;
            int nbEss = archipel.LireEssaims(0, ref essaims);
            Assert.GreaterOrEqual(nbEss, 14, "chaque face doit exposer ses essaims de micro-faune");
            GfNid[] nids = null;
            int nbNids = archipel.LireNids(0, ref nids);
            Assert.GreaterOrEqual(nbNids, 0, "la lecture FFI des nids Étape 12 doit réussir");
        }

        [Test]
        public void ArchipelNatif11aSauvegardeEtRechargementPartie()
        {
            string config = Path.Combine(RacineDepot(), "config", "archipel-2x2-10c-complet.toml");
            string dossierSave = Path.Combine(Path.GetTempPath(), "genofauna_unity_save_test_11a");
            if (Directory.Exists(dossierSave)) Directory.Delete(dossierSave, true);

            try
            {
                using (var a = ArchipelNatif.Creer(
                    config,
                    null,
                    "genomes/herbivore-champion-8b3c.json:8;genomes/meute-carnivore-8b3c.json:3",
                    out string err))
                {
                    Assert.IsNotNull(a, err);
                    a.Avancer(60);
                    Assert.IsTrue(a.SauvegarderPopulations(dossierSave, out string errSave), errSave);
                }

                Assert.IsTrue(File.Exists(Path.Combine(dossierSave, "savane", "population-final.json")));

                using (var b = ArchipelNatif.Creer(config, dossierSave, null, out string errReload))
                {
                    Assert.IsNotNull(b, $"Rechargement échoué : {errReload}");
                    Assert.AreEqual(4, b.NombreIlots);
                    Assert.IsTrue(b.StatsIlot(0, out GfStatIlot st));
                    Assert.GreaterOrEqual(st.Population, 8u);
                }
            }
            finally
            {
                if (Directory.Exists(dossierSave)) Directory.Delete(dossierSave, true);
            }
        }

        [Test]
        public void ArchipelNatif16StereoHebbSolEtImportGenomeBrut()
        {
            string config = Path.Combine(RacineDepot(), "config", "etape14e-stereo.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            using var archipel = ArchipelNatif.Creer(
                config,
                null,
                "genomes/champion-palier1-14e.json:12;genomes/requin-10.json:4;genomes/carnivore-meute-10.json:4",
                out string erreur);
            Assert.IsNotNull(archipel, $"Création archipel 14e échouée : {erreur}");

            double budget = archipel.BudgetGlobal();
            archipel.Avancer(45);
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);

            Assert.IsTrue(archipel.StatsIlot(0, out GfStatIlot st));
            Assert.Greater(st.SolFertiliteMoy, 0.1f);
            Assert.LessOrEqual(st.SolFertiliteMoy, 1.65f);

            float[] sol = null;
            int nSol = archipel.LireSolVivant(0, ref sol, out int resSol);
            Assert.Greater(nSol, 0);
            Assert.AreEqual(resSol * resSol, nSol);

            GfCreature[] creatures = null;
            int nb = archipel.LireCreatures(0, ref creatures);
            Assert.GreaterOrEqual(nb, 12);

            DetailCreature det = archipel.DetailCreature(0, creatures[0].Id);
            Assert.IsNotNull(det);
            Assert.IsTrue(det.culture_actif);
            Assert.IsTrue(det.audition_stereo);
            Assert.IsTrue(det.hebb_actif);
            Assert.AreEqual(13, det.nb_internes);

            string genomeJson = File.ReadAllText(Path.Combine(RacineDepot(), "genomes", "champion-palier1-14e.json"));
            ulong idImp = archipel.ImporterGenomeJson(1, genomeJson, out string errImp);
            Assert.Greater(idImp, 0UL, $"Import génome brut échoué : {errImp}");
            Assert.AreEqual(budget, archipel.EnergieGlobale(), 1e-2);
        }

        [Test]
        public void Etape16ClientGrilleParseEtReglagesGraphiques()
        {
            Assert.AreEqual("https://grille.genofauna.org", ClientGrille3D.NettoyerUrl("grille.genofauna.org/"));
            Assert.AreEqual("http://127.0.0.1:7878", ClientGrille3D.NettoyerUrl("http://127.0.0.1:7878/"));

            TableauDeBordGrille refSnap = ClientGrille3D.CreerSnapshotReference();
            Assert.AreEqual(4407u, refSnap.record_ig_mondial);
            Assert.AreEqual(4, refSnap.palier_mondial);
            Assert.AreEqual(96, refSnap.parcelles_totales);

            string jsonTest =
                "{\"version_protocole\":2,\"version_moteur\":\"0.1.0\",\"mode_public\":true,"
                + "\"record_ig_mondial\":1520,\"palier_mondial\":1,\"nom_palier_mondial\":\"Palier 1\","
                + "\"radar_champion\":{\"eco\":95.0,\"adapt\":70.0,\"comm\":88.5,\"soc\":20.0,\"outil\":25.0,\"cult\":60.0},"
                + "\"noeuds_actifs\":4,\"parcelles_actives\":4,\"parcelles_totales\":96,"
                + "\"migrants_en_file\":12,\"echanges_totaux\":420,\"heures_simulees_totales\":42.5,"
                + "\"bedau_innovations_totales\":9999,\"records_verifies\":3,\"records_rejetes\":1,"
                + "\"hall_of_fame\":[{\"id\":7,\"pseudo\":\"Alice\",\"ig_total\":1520,\"palier_atteint\":1,\"cic_bits\":1.05}],"
                + "\"parcelles\":[],\"noeuds\":[]}";
            TableauDeBordGrille parsed = ClientGrille3D.ParserTableauDeBord(jsonTest);
            Assert.IsNotNull(parsed);
            Assert.AreEqual(1520u, parsed.record_ig_mondial);
            Assert.AreEqual(4, parsed.noeuds_actifs);
            Assert.AreEqual(1, parsed.hall_of_fame.Length);
            Assert.AreEqual("Alice", parsed.hall_of_fame[0].pseudo);

            var regBas = new ReglagesGraphiques3D { Qualite = QualiteGraphique3D.Bas };
            var regUltra = new ReglagesGraphiques3D { Qualite = QualiteGraphique3D.Ultra };
            Assert.Less(regBas.SeuilLodDetail, regUltra.SeuilLodDetail);
            Assert.Greater(regBas.IntervallePlantesS, regUltra.IntervallePlantesS);
            Assert.AreEqual("12s", InspecteurCerveauVE.FormaterTau(12.3f));
            Assert.AreEqual("SigB", InspecteurCerveauVE.NomSortie(5));

            var ps = Resources.Load<UnityEngine.UIElements.PanelSettings>("UI/GenofaunaPanelSettings");
            Assert.IsNotNull(ps, "PanelSettings UI Toolkit introuvable dans Resources/UI/");
            Assert.IsNotNull(ps.themeStyleSheet, "ThemeStyleSheet manquant sur GenofaunaPanelSettings");
            Assert.IsNotNull(ps.textSettings, "PanelTextSettings SDF manquant sur GenofaunaPanelSettings");
            var fa = ps.textSettings.defaultFontAsset;
            Assert.IsNotNull(fa, "FontAsset SDF par défaut manquant");
            Assert.IsNotNull(Resources.Load<Texture2D>("UI/LogoGenofauna"), "LogoGenofauna.png introuvable dans Resources/UI/");
            Assert.IsNotNull(Resources.Load<Texture2D>("UI/IconeGenofauna"), "IconeGenofauna.png introuvable dans Resources/UI/");
            Assert.AreEqual(UnityEngine.TextCore.Text.AtlasPopulationMode.Dynamic, fa.atlasPopulationMode);
            Assert.IsTrue(fa.isMultiAtlasTexturesEnabled, "Multi-atlas SDF doit être activé");
            Assert.IsNotNull(fa.sourceFontFile, "Police TTF source manquante sur GenofaunaFontSDF");
            Assert.IsTrue(
                fa.TryAddCharacters("GENOFAUNA Écosystème Réglages Quitter 0123456789 ★✓○●→←×·", out string manquants),
                $"Glyphes SDF manquants : '{manquants}'");
        }
    }
}
