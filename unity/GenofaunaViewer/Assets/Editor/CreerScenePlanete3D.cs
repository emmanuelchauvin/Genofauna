// Menu d'éditeur « Genofauna > Créer la scène Planète 3D » : génère la scène
// 3D temps réel interactive de l'étape 8b.1 (Assets/Scenes/Planete3D.unity) et
// la place en tête des scènes du build (Continent, Visionneuse et Main suivent).
//
// Utilisable en mode batch sans interface :
//   Unity.exe -batchmode -quit -projectPath unity/GenofaunaViewer
//             -executeMethod Genofauna.Editeur.CreerScenePlanete3D.CreerSansQuestion

using System.IO;
using System.Linq;
using Genofauna.Planete3D;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering.Universal;

namespace Genofauna.Editeur
{
    public static class CreerScenePlanete3D
    {
        private const string CheminScene = "Assets/Scenes/Planete3D.unity";
        private const string CheminMatTerrain = "Assets/Materiaux/Terrain3D.mat";
        private const string CheminMatEau = "Assets/Materiaux/Eau3D.mat";
        private const string CheminMatSurcouche = "Assets/Materiaux/Surcouche3D.mat";
        private const string CheminMatCielEtoile = "Assets/Materiaux/CielEtoile3D.mat";
        private const string CheminMatAtmosphere = "Assets/Materiaux/Atmosphere3D.mat";
        private const string CheminMatNuages = "Assets/Materiaux/Nuages3D.mat";

        [MenuItem("Genofauna/Créer la scène Planète 3D")]
        public static void Creer()
        {
            if (!EditorSceneManager.SaveCurrentModifiedScenesIfUserWantsTo()) return;
            if (AssetDatabase.LoadAssetAtPath<SceneAsset>(CheminScene) != null &&
                !EditorUtility.DisplayDialog("Genofauna",
                    $"La scène {CheminScene} existe déjà. La remplacer ?", "Remplacer", "Annuler"))
            {
                return;
            }
            Construire();
        }

        /// <summary>Création sans boîte de dialogue (mode batch).</summary>
        public static void CreerSansQuestion()
        {
            Construire();
        }

        private static void Construire()
        {
            if (AssetDatabase.LoadAssetAtPath<UniversalRendererData>(ConfigurerPipelineUrp3D.CheminRenderer3D) == null)
            {
                ConfigurerPipelineUrp3D.ConfigurerSansQuestion();
            }

            Material matTerrain = CreerOuChargerMateriau(CheminMatTerrain, "Genofauna/Monde3D", "Terrain3D");
            Material matEau = CreerOuChargerMateriau(CheminMatEau, "Genofauna/Eau3D", "Eau3D");
            Material matSurcouche = CreerOuChargerMateriau(CheminMatSurcouche, "Genofauna/Surcouche3D", "Surcouche3D");
            Material matCielEtoile = CreerOuChargerMateriau(CheminMatCielEtoile, "Genofauna/Etoiles3D", "CielEtoile3D");
            Material matAtmosphere = CreerOuChargerMateriau(CheminMatAtmosphere, "Genofauna/Atmosphere3D", "Atmosphere3D");
            Material matNuages = CreerOuChargerMateriau(CheminMatNuages, "Genofauna/Nuages3D", "Nuages3D");

            var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);

            // Caméra perspective 3D orbitale HDR + URP Post-Processing / Depth / Opaque.
            var objetCamera = new GameObject("Main Camera") { tag = "MainCamera" };
            var cam = objetCamera.AddComponent<Camera>();
            cam.orthographic = false;
            cam.fieldOfView = 45f;
            cam.clearFlags = CameraClearFlags.SolidColor;
            cam.backgroundColor = new Color(0.28f, 0.48f, 0.70f);
            cam.nearClipPlane = 0.8f;
            cam.farClipPlane = 9500f;
            cam.allowHDR = true;
            var urpCam = objetCamera.AddComponent<UniversalAdditionalCameraData>();
            urpCam.renderPostProcessing = true;
            urpCam.requiresDepthOption = CameraOverrideOption.On;
            urpCam.requiresColorOption = CameraOverrideOption.On;
            var camera3D = objetCamera.AddComponent<Camera3D>();

            // Lumière directionnelle principale (Soleil/Lune) pilotée par PhaseJour.
            var objetSoleil = new GameObject("SoleilDirectionnel");
            var soleil = objetSoleil.AddComponent<Light>();
            soleil.type = LightType.Directional;
            soleil.shadows = LightShadows.Soft;
            soleil.shadowStrength = 0.80f;
            soleil.shadowBias = 0.05f;
            soleil.shadowNormalBias = 0.55f;
            soleil.intensity = 1.15f;
            soleil.color = new Color(1.0f, 0.96f, 0.88f);
            objetSoleil.transform.rotation = Quaternion.Euler(42f, -35f, 0f);

            // Relief 3D, eau, ciel et ponts.
            var objetTerrain = new GameObject("Terrain3D");
            var renduTerrain = objetTerrain.AddComponent<RenduTerrain3D>();
            renduTerrain.materiauTerrain = matTerrain;
            renduTerrain.materiauEau = matEau;
            renduTerrain.materiauCielEtoile = matCielEtoile;
            renduTerrain.materiauAtmosphere = matAtmosphere;
            renduTerrain.materiauNuages = matNuages;
            renduTerrain.materiauSurcouche = matSurcouche;
            renduTerrain.soleilDirectionnel = soleil;

            // Créatures, granules et surcouches 3D.
            var objetVivant = new GameObject("MondeVivant3D");
            var renduMonde = objetVivant.AddComponent<RenduMonde3D>();
            renduMonde.materiauOpaque = matTerrain;
            renduMonde.materiauSurcouche = matSurcouche;

            // Contrôleur principal.
            var objetControleur = new GameObject("ControleurPlanete3D");
            var controleur = objetControleur.AddComponent<PlaneteTempsReel3D>();
            controleur.terrain3D = renduTerrain;
            controleur.monde3D = renduMonde;
            controleur.camera3D = camera3D;

            EditorSceneManager.SaveScene(scene, CheminScene);

            var scenes = EditorBuildSettings.scenes
                .Where(s => s.path != CheminScene && File.Exists(s.path))
                .ToList();
            scenes.Insert(0, new EditorBuildSettingsScene(CheminScene, true));
            EditorBuildSettings.scenes = scenes.ToArray();
            AssetDatabase.SaveAssets();

            Debug.Log($"[Genofauna] Scène 3D créée : {CheminScene}. Appuyez sur Play !");
        }

        private static Material CreerOuChargerMateriau(string chemin, string nomShader, string nomAsset)
        {
            var shader = Shader.Find(nomShader);
            if (shader == null)
            {
                throw new System.InvalidOperationException($"Shader introuvable : {nomShader}");
            }
            var existant = AssetDatabase.LoadAssetAtPath<Material>(chemin);
            if (existant != null)
            {
                existant.shader = shader;
                EditorUtility.SetDirty(existant);
                return existant;
            }
            Directory.CreateDirectory(Path.GetDirectoryName(chemin));
            var mat = new Material(shader) { name = nomAsset };
            AssetDatabase.CreateAsset(mat, chemin);
            return mat;
        }
    }
}
