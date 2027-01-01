// Tests EditMode pour l'Étape 19bis-a : pipeline URP 3D naturaliste, ombres
// douces cascadées, SSAO, shaders multi-passes, atmosphère dynamique sans NaN,
// préréglages graphiques et confinement strict des algues sous l'eau.

using Genofauna.Planete3D;
using NUnit.Framework;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace Genofauna.Tests
{
    public class TestsPipelineUrp19BisA
    {
        [Test]
        public void UrpUtiliseRenderer3DAvecDepthOpaqueOmbresEtSsao()
        {
            var urp = AssetDatabase.LoadAssetAtPath<UniversalRenderPipelineAsset>("Assets/Settings/UniversalRP.asset");
            Assert.IsNotNull(urp, "UniversalRP.asset introuvable");
            Assert.IsTrue(urp.supportsCameraDepthTexture, "DepthTexture doit être active pour l'eau et le SSAO");
            Assert.IsTrue(urp.supportsCameraOpaqueTexture, "OpaqueTexture doit être active pour la réfraction de l'eau");
            Assert.GreaterOrEqual(urp.shadowCascadeCount, 2, "Au moins 2 cascades d'ombres attendues");
            Assert.GreaterOrEqual(urp.shadowDistance, 150f, "shadowDistance insuffisante pour les îlots 3D");
            Assert.IsTrue(urp.supportsSoftShadows, "Ombres douces attendues sur le pipeline 3D");

            Assert.GreaterOrEqual(urp.rendererDataList.Length, 1, "Renderer list vide");
            var r3d = urp.rendererDataList[0] as UniversalRendererData;
            Assert.IsNotNull(r3d, "Le renderer principal (index 0) doit être un UniversalRendererData 3D");

            bool aSsaoActif = false;
            foreach (ScriptableRendererFeature f in r3d.rendererFeatures)
            {
                if (f is ScreenSpaceAmbientOcclusion ssao && ssao.isActive)
                {
                    aSsaoActif = true;
                    break;
                }
            }
            Assert.IsTrue(aSsaoActif, "ScreenSpaceAmbientOcclusion doit être présent et actif sur Renderer3D");
        }

        [Test]
        public void TousLesShaders19BisAExistentEtSontSupportes()
        {
            var shMonde = Shader.Find("Genofauna/Monde3D");
            Assert.IsNotNull(shMonde, "Shader Genofauna/Monde3D introuvable");
            Assert.IsTrue(shMonde.isSupported, "Shader Genofauna/Monde3D non supporté");
            Assert.GreaterOrEqual(shMonde.passCount, 4, "Monde3D doit exposer UniversalForward + ShadowCaster + DepthOnly + DepthNormals");

            string[] autres =
            {
                "Genofauna/Eau3D",
                "Genofauna/Etoiles3D",
                "Genofauna/Atmosphere3D",
                "Genofauna/Nuages3D",
                "Genofauna/Surcouche3D",
            };
            foreach (string nom in autres)
            {
                var sh = Shader.Find(nom);
                Assert.IsNotNull(sh, $"Shader {nom} introuvable");
                Assert.IsTrue(sh.isSupported, $"Shader {nom} non supporté");
            }
        }

        [Test]
        public void AtmospherePlatEtSphereSansNaNEtFondJourNonNoir()
        {
            var goTerrain = new GameObject("TerrainTest19BisA");
            var goCam = new GameObject("CamTest19BisA");
            var goSoleil = new GameObject("SoleilTest19BisA");
            try
            {
                var terrain = goTerrain.AddComponent<RenduTerrain3D>();
                var cam = goCam.AddComponent<Camera>();
                var soleil = goSoleil.AddComponent<Light>();
                soleil.type = LightType.Directional;
                terrain.soleilDirectionnel = soleil;

                float[] phases = { 0.0f, 0.25f, 0.52f, 0.75f };
                foreach (float phase in phases)
                {
                    goCam.transform.position = new Vector3(120f, 35f, 120f);
                    terrain.MettreAJourAtmosphere(cam, phase, phase == 0.75f ? 0.15f : 1.0f);
                    VerifierQuaternionValide(soleil.transform.rotation, $"plat phase={phase}");
                    Assert.IsFalse(float.IsNaN(soleil.intensity));
                    Assert.GreaterOrEqual(soleil.intensity, 0.20f);
                }

                // Vérifie un fond atmosphérique lumineux à midi en mode plat.
                terrain.MettreAJourAtmosphere(cam, 0.25f, 1.0f);
                float lumaJour = cam.backgroundColor.r * 0.299f + cam.backgroundColor.g * 0.587f + cam.backgroundColor.b * 0.114f;
                Assert.Greater(lumaJour, 0.35f, "Le ciel de jour ne doit pas être bleu-noir uniforme");

                // Mode sphère : près du sol vs en orbite.
                var champMode = typeof(RenduTerrain3D).GetProperty("ModeSphere");
                champMode?.SetValue(terrain, true);
                var champRayon = typeof(RenduTerrain3D).GetProperty("RayonSphere");
                champRayon?.SetValue(terrain, 255f);

                goCam.transform.position = new Vector3(0f, 25f, 270f); // ~16 u d'altitude
                terrain.MettreAJourAtmosphere(cam, 0.25f, 1.0f);
                VerifierQuaternionValide(soleil.transform.rotation, "sphere sol jour");
                float lumaSolSphere = cam.backgroundColor.r * 0.299f + cam.backgroundColor.g * 0.587f + cam.backgroundColor.b * 0.114f;
                Assert.Greater(lumaSolSphere, 0.28f, "En mode sphère près du sol de jour, l'horizon ne doit pas rester bleu marine sombre");

                goCam.transform.position = new Vector3(0f, 120f, 700f); // orbite haute
                terrain.MettreAJourAtmosphere(cam, 0.25f, 1.0f);
                VerifierQuaternionValide(soleil.transform.rotation, "sphere orbite");
                float lumaOrbite = cam.backgroundColor.r * 0.299f + cam.backgroundColor.g * 0.587f + cam.backgroundColor.b * 0.114f;
                Assert.Less(lumaOrbite, 0.12f, "En orbite haute, le fond doit être spatial sombre");
            }
            finally
            {
                Object.DestroyImmediate(goTerrain);
                Object.DestroyImmediate(goCam);
                Object.DestroyImmediate(goSoleil);
            }
        }

        [Test]
        public void ReglagesGraphiquesAjustentOmbresRenderScaleEtMsaa()
        {
            var urp = AssetDatabase.LoadAssetAtPath<UniversalRenderPipelineAsset>("Assets/Settings/UniversalRP.asset");
            Assert.IsNotNull(urp);
            float scaleInit = urp.renderScale;
            float distInit = urp.shadowDistance;
            int msaaInit = urp.msaaSampleCount;
            bool depthInit = urp.supportsCameraDepthTexture;
            bool opaqueInit = urp.supportsCameraOpaqueTexture;

            try
            {
                new ReglagesGraphiques3D { Qualite = QualiteGraphique3D.Bas }.AppliquerAuMoteur(null, null);
                Assert.AreEqual(0f, urp.shadowDistance, 0.01f);
                Assert.AreEqual(1, urp.msaaSampleCount);
                Assert.Less(urp.renderScale, 0.85f);

                new ReglagesGraphiques3D { Qualite = QualiteGraphique3D.Moyen }.AppliquerAuMoteur(null, null);
                Assert.AreEqual(120f, urp.shadowDistance, 0.01f);
                Assert.AreEqual(2, urp.msaaSampleCount);
                Assert.IsTrue(urp.supportsCameraOpaqueTexture);

                new ReglagesGraphiques3D { Qualite = QualiteGraphique3D.Eleve }.AppliquerAuMoteur(null, null);
                Assert.AreEqual(140f, urp.shadowDistance, 0.01f);
                Assert.AreEqual(2, urp.msaaSampleCount);
                Assert.GreaterOrEqual(urp.renderScale, 0.68f);
                Assert.LessOrEqual(urp.renderScale, 1.0f);

                new ReglagesGraphiques3D { Qualite = QualiteGraphique3D.Ultra }.AppliquerAuMoteur(null, null);
                Assert.AreEqual(280f, urp.shadowDistance, 0.01f);
                Assert.AreEqual(4, urp.msaaSampleCount);
            }
            finally
            {
                urp.renderScale = scaleInit;
                urp.shadowDistance = distInit;
                urp.msaaSampleCount = msaaInit;
                urp.supportsCameraDepthTexture = depthInit;
                urp.supportsCameraOpaqueTexture = opaqueInit;
                EditorUtility.SetDirty(urp);
            }
        }

        [Test]
        public void AlguesImmergeesRestentStrictementSousLaSurface()
        {
            float[] profondeurs = { 0.45f, 0.65f, 1.0f, 2.2f, 5.5f };
            float[] rayons = { 0.4f, 0.8f, 1.6f, 2.5f };
            const float niveauEau = 3.0f;

            foreach (float prof in profondeurs)
            {
                float altFond = niveauEau - prof;
                foreach (float r in rayons)
                {
                    float h = RenduMonde3D.CalculerHauteurKelpImmergee(r, prof);
                    Assert.Greater(h, 0f);
                    Assert.Less(altFond + h, niveauEau - 0.10f,
                        $"Algue dépasse la surface : prof={prof}, r={r}, h={h}");
                }
            }
        }

        private static void VerifierQuaternionValide(Quaternion q, string contexte)
        {
            Assert.IsFalse(float.IsNaN(q.x) || float.IsNaN(q.y) || float.IsNaN(q.z) || float.IsNaN(q.w),
                $"Quaternion NaN ({contexte})");
            float norm = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
            Assert.AreEqual(1.0f, norm, 0.01f, $"Quaternion non normalisé ({contexte})");
        }
    }
}
