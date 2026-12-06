// Menu d'éditeur « Genofauna > Créer la scène Visionneuse » : génère la scène de
// la visionneuse de rejeu (étape 4), l'enregistre dans
// Assets/Scenes/Visionneuse.unity et la place en tête des scènes du build
// (la scène Main de l'étape 1 reste dans la liste, après elle).
//
// Utilisable aussi sans interface :
//   Unity.exe -batchmode -quit -projectPath unity/GenofaunaViewer
//             -executeMethod Genofauna.Editeur.CreerSceneVisionneuse.CreerSansQuestion

using System.IO;
using System.Linq;
using Genofauna.Visionneuse;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace Genofauna.Editeur
{
    public static class CreerSceneVisionneuse
    {
        private const string Chemin = "Assets/Scenes/Visionneuse.unity";
        private const string CheminMateriau = "Assets/Materiaux/CouleurSommets.mat";
        private const string NomShader = "Universal Render Pipeline/2D/Sprite-Unlit-Default";

        [MenuItem("Genofauna/Créer la scène Visionneuse")]
        public static void Creer()
        {
            if (!EditorSceneManager.SaveCurrentModifiedScenesIfUserWantsTo())
            {
                return;
            }
            if (AssetDatabase.LoadAssetAtPath<SceneAsset>(Chemin) != null &&
                !EditorUtility.DisplayDialog("Genofauna",
                    $"La scène {Chemin} existe déjà. La remplacer ?", "Remplacer", "Annuler"))
            {
                return;
            }
            Construire();
        }

        /// <summary>Même chose, sans boîte de dialogue (mode batch).</summary>
        public static void CreerSansQuestion()
        {
            Construire();
        }

        private static void Construire()
        {
            Material materiau = MateriauCouleurSommets();
            var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);

            // Caméra orthographique, vue de dessus.
            var objetCamera = new GameObject("Main Camera") { tag = "MainCamera" };
            var camera = objetCamera.AddComponent<Camera>();
            camera.orthographic = true;
            camera.orthographicSize = 110f;
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = new Color(0.07f, 0.08f, 0.10f);
            camera.nearClipPlane = 0.1f;
            camera.farClipPlane = 100f;
            objetCamera.transform.position = new Vector3(100f, 100f, -10f);
            var cameraVisionneuse = objetCamera.AddComponent<CameraVisionneuse>();

            // Le monde : un seul maillage dynamique.
            var monde = new GameObject("Monde");
            monde.AddComponent<MeshFilter>();
            monde.AddComponent<MeshRenderer>().sharedMaterial = materiau;
            var rendu = monde.AddComponent<RenduMonde>();

            // La visionneuse : lecture, interface, sélection.
            var visionneuse = new GameObject("Visionneuse").AddComponent<VisionneuseRejeu>();
            visionneuse.rendu = rendu;
            visionneuse.cameraVisionneuse = cameraVisionneuse;

            EditorSceneManager.SaveScene(scene, Chemin);

            // Visionneuse en tête des scènes du build ; les autres suivent ; les
            // entrées dont le fichier n'existe plus sont retirées.
            var scenes = EditorBuildSettings.scenes
                .Where(s => s.path != Chemin && File.Exists(s.path))
                .ToList();
            scenes.Insert(0, new EditorBuildSettingsScene(Chemin, true));
            EditorBuildSettings.scenes = scenes.ToArray();
            AssetDatabase.SaveAssets();

            Debug.Log($"[Genofauna] Scène créée : {Chemin}. Appuyez sur Play, puis ouvrez un rejeu (.gfrj).");
        }

        /// <summary>Matériau des sommets colorés (shader de sprite non éclairé
        /// d'URP). Enregistré comme fichier pour être inclus dans le build.</summary>
        private static Material MateriauCouleurSommets()
        {
            var existant = AssetDatabase.LoadAssetAtPath<Material>(CheminMateriau);
            if (existant != null) return existant;
            var shader = Shader.Find(NomShader);
            if (shader == null)
            {
                throw new System.InvalidOperationException($"Shader introuvable : {NomShader} (URP installé ?)");
            }
            Directory.CreateDirectory(Path.GetDirectoryName(CheminMateriau));
            var materiau = new Material(shader) { name = "CouleurSommets" };
            AssetDatabase.CreateAsset(materiau, CheminMateriau);
            return materiau;
        }
    }
}
