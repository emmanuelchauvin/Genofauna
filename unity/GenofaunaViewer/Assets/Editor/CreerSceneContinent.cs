// Menu d'éditeur « Genofauna > Créer la scène Continent 2×2 » : génère la scène
// temps réel interactive de l'étape 8a (Assets/Scenes/Continent.unity) et la
// place en tête des scènes du build (Visionneuse.unity et Main.unity suivent).
//
// Utilisable en mode batch sans interface :
//   Unity.exe -batchmode -quit -projectPath unity/GenofaunaViewer
//             -executeMethod Genofauna.Editeur.CreerSceneContinent.CreerSansQuestion

using System.IO;
using System.Linq;
using Genofauna.Continent;
using Genofauna.Visionneuse;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace Genofauna.Editeur
{
    public static class CreerSceneContinent
    {
        private const string Chemin = "Assets/Scenes/Continent.unity";
        private const string CheminMateriau = "Assets/Materiaux/CouleurSommets.mat";
        private const string NomShader = "Universal Render Pipeline/2D/Sprite-Unlit-Default";

        [MenuItem("Genofauna/Créer la scène Continent 2×2")]
        public static void Creer()
        {
            if (!EditorSceneManager.SaveCurrentModifiedScenesIfUserWantsTo()) return;
            if (AssetDatabase.LoadAssetAtPath<SceneAsset>(Chemin) != null &&
                !EditorUtility.DisplayDialog("Genofauna",
                    $"La scène {Chemin} existe déjà. La remplacer ?", "Remplacer", "Annuler"))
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
            Material materiau = MateriauCouleurSommets();
            var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);

            // Caméra orthographique vue de dessus sur le continent 2 × 2.
            var objetCamera = new GameObject("Main Camera") { tag = "MainCamera" };
            var camera = objetCamera.AddComponent<Camera>();
            camera.orthographic = true;
            camera.orthographicSize = 190f;
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = new Color(0.06f, 0.07f, 0.09f);
            camera.nearClipPlane = 0.1f;
            camera.farClipPlane = 100f;
            objetCamera.transform.position = new Vector3(157f, 157f, -10f);
            var cameraVisionneuse = objetCamera.AddComponent<CameraVisionneuse>();

            // Maillage unique du continent 2 × 2.
            var objetContinent = new GameObject("Continent");
            objetContinent.AddComponent<MeshFilter>();
            objetContinent.AddComponent<MeshRenderer>().sharedMaterial = materiau;
            var rendu = objetContinent.AddComponent<RenduContinent>();

            // Contrôleur temps réel + interface propriétaire.
            var controleur = new GameObject("ControleurContinent").AddComponent<ContinentTempsReel>();
            controleur.rendu = rendu;
            controleur.cameraVisionneuse = cameraVisionneuse;

            EditorSceneManager.SaveScene(scene, Chemin);

            // Continent en tête des scènes du build ; Visionneuse et Main suivent.
            var scenes = EditorBuildSettings.scenes
                .Where(s => s.path != Chemin && File.Exists(s.path))
                .ToList();
            scenes.Insert(0, new EditorBuildSettingsScene(Chemin, true));
            EditorBuildSettings.scenes = scenes.ToArray();
            AssetDatabase.SaveAssets();

            Debug.Log($"[Genofauna] Scène temps réel créée : {Chemin}. Appuyez sur Play !");
        }

        private static Material MateriauCouleurSommets()
        {
            var existant = AssetDatabase.LoadAssetAtPath<Material>(CheminMateriau);
            if (existant != null) return existant;
            var shader = Shader.Find(NomShader);
            if (shader == null)
            {
                throw new System.InvalidOperationException($"Shader introuvable : {NomShader}");
            }
            Directory.CreateDirectory(Path.GetDirectoryName(CheminMateriau));
            var materiau = new Material(shader) { name = "CouleurSommets" };
            AssetDatabase.CreateAsset(materiau, CheminMateriau);
            return materiau;
        }
    }
}
