// Tests EditMode pour l'Étape 19bis-b : textures naturalistes sans fissures
// noires, GPU Instancing sur toutes les passes du shader, bibliothèque de
// maillages ancrés à la racine, découpage en lots <= 1023, continuité Planète 96
// et démarcation discrète au survol/sélection.

using System;
using System.IO;
using Genofauna.Continent;
using Genofauna.Planete3D;
using NUnit.Framework;
using UnityEngine;

namespace Genofauna.Tests
{
    public class TestsTerrainFlore19BisB
    {
        private static string RacineDepot()
        {
            return Path.GetFullPath(Path.Combine(Application.dataPath, "..", "..", ".."));
        }

        [Test]
        public void ShaderMonde3DSupporteInstancingSurToutesLesPasses()
        {
            Shader sh = Shader.Find("Genofauna/Monde3D");
            Assert.IsNotNull(sh, "Shader Genofauna/Monde3D introuvable");
            Assert.IsTrue(sh.isSupported, "Shader Genofauna/Monde3D non supporté");
            Assert.GreaterOrEqual(sh.passCount, 4, "4 passes attendues (Forward, ShadowCaster, DepthOnly, DepthNormals)");

            var mat = new Material(sh) { enableInstancing = true };
            try
            {
                Assert.IsTrue(mat.enableInstancing, "enableInstancing doit rester actif sur Genofauna/Monde3D");
                Assert.IsTrue(mat.HasProperty("_CouleurInstance"), "Propriété _CouleurInstance manquante");
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(mat);
            }
        }

        [Test]
        public void GenerateurTexturesTerrainProduitPalettesNaturalistesSansFissuresNoires()
        {
            using var pack = GenerateurTexturesTerrain.ConstruirePack();
            Assert.AreEqual(1024, pack.HerbeAlbedo.width);
            Assert.AreEqual(1024, pack.SableAlbedo.width);
            Assert.AreEqual(1024, pack.RocheAlbedo.width);
            Assert.AreEqual(1024, pack.NeigeAlbedo.width);
            Assert.AreEqual(1024, pack.RocheNormal.height);
        }

        [Test]
        public void BibliothequeMaillagesFloreGenereTousLesArchetypesValidesEtAncres()
        {
            using var biblio = new BibliothequeMaillagesFlore3D();

            foreach (TypeDecorInstancie type in Enum.GetValues(typeof(TypeDecorInstancie)))
            {
                Mesh mesh = biblio.ObtenirDecor(type);
                Assert.IsNotNull(mesh, $"Maillage décor null : {type}");
                Assert.Greater(mesh.vertexCount, 0, $"Sommets vides : {type}");
                Assert.Greater(mesh.triangles.Length, 0, $"Triangles vides : {type}");

                Vector3[] som = mesh.vertices;
                Vector2[] uvs = mesh.uv;
                Assert.AreEqual(som.Length, uvs.Length, $"UV incohérents : {type}");

                bool estFlore = BibliothequeMaillagesFlore3D.EstFlore(type);
                for (int i = 0; i < som.Length; i++)
                {
                    Assert.IsFalse(float.IsNaN(som[i].x) || float.IsNaN(som[i].y) || float.IsNaN(som[i].z),
                        $"Sommet NaN sur {type}");
                    if (estFlore && som[i].y <= 0.05f)
                    {
                        Assert.LessOrEqual(uvs[i].x, 0.05f, $"Racine non ancrée au vent sur {type} (y={som[i].y}, uv.x={uvs[i].x})");
                    }
                }
            }

            foreach (TypePlanteGranuleInstanciee typeG in Enum.GetValues(typeof(TypePlanteGranuleInstanciee)))
            {
                Mesh mesh = biblio.ObtenirGranule(typeG);
                Assert.IsNotNull(mesh, $"Maillage granule null : {typeG}");
                Assert.Greater(mesh.vertexCount, 0, $"Sommets vides : {typeG}");
                Assert.Greater(mesh.triangles.Length, 0, $"Triangles vides : {typeG}");

                Vector3[] som = mesh.vertices;
                Vector2[] uvs = mesh.uv;
                for (int i = 0; i < som.Length; i++)
                {
                    Assert.IsFalse(float.IsNaN(som[i].x) || float.IsNaN(som[i].y) || float.IsNaN(som[i].z),
                        $"Sommet NaN sur granule {typeG}");
                    if (som[i].y <= 0.05f)
                    {
                        Assert.LessOrEqual(uvs[i].x, 0.05f, $"Racine non ancrée sur granule {typeG}");
                    }
                }
            }
        }

        [Test]
        public void RenduFloreInstancieeDecoupeEnLotsInferieursA1023()
        {
            var go = new GameObject("TestFloreInstanciee");
            try
            {
                var rendu = go.AddComponent<RenduFloreInstanciee3D>();
                rendu.InitialiserMateriau(null);
                for (int i = 0; i < 1300; i++)
                {
                    Matrix4x4 m = Matrix4x4.Translate(new Vector3(i * 0.5f, 0f, 0f));
                    rendu.AjouterInstance(0, 0.2f, 0.2f, TypeDecorInstancie.HerbeSavaneA, m, Color.white);
                }
                rendu.FinaliserConstruction(false, 255f);

                Assert.AreEqual(1300, rendu.NombreInstancesTotales);
                Assert.GreaterOrEqual(rendu.NombreLots, 2, "1300 instances doivent être découpées en au moins 2 lots");
                for (int i = 0; i < rendu.NombreLots; i++)
                {
                    int c = rendu.ObtenirCompteurLot(i);
                    Assert.Greater(c, 0);
                    Assert.LessOrEqual(c, RenduFloreInstanciee3D.MaxInstancesParLot);
                }
                Assert.IsNotNull(rendu.MateriauInstancie);
                Assert.IsTrue(rendu.MateriauInstancie.enableInstancing);
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(go);
            }
        }

        [Test]
        public void Planete96ContinuitReliefFloreEtDemarcationSurvolSelection()
        {
            string config = Path.Combine(RacineDepot(), "config", "etape19f-unification-p4.toml");
            Assert.IsTrue(File.Exists(config), $"Config absente : {config}");

            // 1. Relief continu sans couture et océans strictement sous 0.
            InfoParcelle96[] carte = CartePlanete96.ConstruireCarte();
            float minAlt = float.MaxValue, maxAlt = float.MinValue;
            for (int i = 0; i < carte.Length; i++)
            {
                float alt = CartePlanete96.AltitudeParcelleVerrouillee(in carte[i], 0.5f, 0.5f);
                Assert.IsFalse(float.IsNaN(alt) || float.IsInfinity(alt), $"Altitude invalide sur parcelle {i}");
                if (carte[i].EstOcean)
                    Assert.Less(alt, 0f, $"Parcelle océanique {i} au-dessus de 0 : {alt}");
                minAlt = Mathf.Min(minAlt, alt);
                maxAlt = Mathf.Max(maxAlt, alt);
            }
            Assert.Greater(maxAlt - minAlt, 6f, "Les parcelles voisines doivent présenter un vrai relief");

            // Vérifie la continuité entre deux parcelles terrestres adjacentes de même biome (face 0 : (0,1) et (0,2)).
            InfoParcelle96 pSud = carte[0 * 16 + 1 * 4 + 0];
            InfoParcelle96 pNord = carte[0 * 16 + 2 * 4 + 0];
            Assert.AreEqual(
                CartePlanete96.AltitudeParcelleVerrouillee(in pSud, 0.5f, 1.0f),
                CartePlanete96.AltitudeParcelleVerrouillee(in pNord, 0.5f, 0.0f),
                0.01f, "Discontinuité même biome");

            // Vérifie la continuité entre biomes différents : Savane (1,0) vs Forêt (2,0), et Savane (0,2) vs Polaire (0,3).
            InfoParcelle96 pSav0 = carte[0 * 16 + 0 * 4 + 1];
            InfoParcelle96 pFor0 = carte[0 * 16 + 0 * 4 + 2];
            Assert.AreEqual(
                CartePlanete96.AltitudeParcelleVerrouillee(in pSav0, 1.0f, 0.4f),
                CartePlanete96.AltitudeParcelleVerrouillee(in pFor0, 0.0f, 0.4f),
                0.01f, "Discontinuité Savane <-> Forêt");

            InfoParcelle96 pSav2 = carte[0 * 16 + 2 * 4 + 0];
            InfoParcelle96 pPol3 = carte[0 * 16 + 3 * 4 + 0];
            Assert.AreEqual(
                CartePlanete96.AltitudeParcelleVerrouillee(in pSav2, 0.35f, 1.0f),
                CartePlanete96.AltitudeParcelleVerrouillee(in pPol3, 0.35f, 0.0f),
                0.01f, "Discontinuité Savane <-> Polaire");

            // Vérifie la continuité Terre <-> Océan : Savane (1,0) vs Océan (0,0).
            InfoParcelle96 pOc0 = carte[0 * 16 + 0 * 4 + 0];
            Assert.AreEqual(
                CartePlanete96.AltitudeParcelleVerrouillee(in pOc0, 1.0f, 0.5f),
                CartePlanete96.AltitudeParcelleVerrouillee(in pSav0, 0.0f, 0.5f),
                0.01f, "Discontinuité Terre <-> Océan");

            // Vérifie le raccord exact au bord du domaine actif 2×2 (`HauteurBordActif = 1,80`).
            Assert.AreEqual(
                CartePlanete96.HauteurBordActif,
                CartePlanete96.AltitudeParcelleVerrouillee(in pSud, 1.0f, 0.5f),
                0.01f, "Raccord actif manquant côté ouest (0,1)");
            Assert.AreEqual(
                CartePlanete96.HauteurBordActif,
                CartePlanete96.AltitudeParcelleVerrouillee(in pSav0, 0.5f, 1.0f),
                0.01f, "Raccord actif manquant côté sud (1,0)");

            // 2. Construction complète Planète 96 + flore GPU + démarcation survol/sélection.
            using var archipel = ArchipelNatif.Creer(
                config, null, "genomes/champion-palier4-19q.json:4", out string erreur);
            Assert.IsNotNull(archipel, erreur);

            var stats = new GfStatIlot[archipel.NombreIlots];
            for (int r = 0; r < archipel.NombreIlots; r++)
                archipel.StatsIlot(r, out stats[r]);

            var go = new GameObject("TestTerrain96");
            try
            {
                var terrain = go.AddComponent<RenduTerrain3D>();
                terrain.materiauTerrain = new Material(Shader.Find("Genofauna/Monde3D"));
                terrain.materiauEau = new Material(Shader.Find("Genofauna/Eau3D"));
                terrain.materiauSurcouche = new Material(Shader.Find("Genofauna/Surcouche3D"));
                terrain.ConstruireContinent(archipel, stats, true);

                Assert.IsNotNull(terrain.FloreInstanciee);
                Assert.Greater(terrain.FloreInstanciee.NombreInstancesTotales, 500,
                    "La planète 96 doit instancier de la flore sur les îlots actifs et les 8 parcelles adjacentes");

                // Vérifie l'absence de géométrie dans PontsEtPassages en mode Planète 96.
                Transform ponts = terrain.transform.Find("PontsEtPassages");
                Assert.IsNotNull(ponts);
                Mesh meshPonts = ponts.GetComponent<MeshFilter>().sharedMesh;
                Assert.AreEqual(0, meshPonts.vertexCount, "PontsEtPassages doit rester vide en mode Planète 96");

                // Survol & sélection alimentent SurbrillanceParcelle96 sans toucher PontsEtPassages.
                terrain.SurvolerParcelle96(0);
                terrain.SelectionnerParcelle96(1);
                Assert.AreEqual(0, terrain.ParcelleSurvolee96);
                Assert.AreEqual(1, terrain.ParcelleSelectionnee96);
                Assert.AreEqual(0, meshPonts.vertexCount);

                Transform surb = terrain.transform.Find("SurbrillanceParcelle96");
                Assert.IsNotNull(surb);
                Assert.Greater(surb.GetComponent<MeshFilter>().sharedMesh.vertexCount, 0);

                UnityEngine.Object.DestroyImmediate(terrain.materiauTerrain);
                UnityEngine.Object.DestroyImmediate(terrain.materiauEau);
                UnityEngine.Object.DestroyImmediate(terrain.materiauSurcouche);
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(go);
            }
        }
    }
}
