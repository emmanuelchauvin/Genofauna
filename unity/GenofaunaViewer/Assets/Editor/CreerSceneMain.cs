// Menu d'éditeur « Genofauna > Créer la scène Main » : génère la scène de
// démonstration de l'étape 1, l'enregistre dans Assets/Scenes/Main.unity et
// l'ajoute à la liste des scènes du build, après la scène Visionneuse (étape 4)
// qui reste en tête. Les scènes supprimées sont retirées de la liste.

using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace Genofauna.Editeur
{
    public static class CreerSceneMain
    {
        private const string Chemin = "Assets/Scenes/Main.unity";

        [MenuItem("Genofauna/Créer la scène Main")]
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

            var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);

            // Caméra 2D (orthographique) sur fond sombre.
            var objetCamera = new GameObject("Main Camera") { tag = "MainCamera" };
            var camera = objetCamera.AddComponent<Camera>();
            camera.orthographic = true;
            camera.orthographicSize = 5f;
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = new Color(0.10f, 0.12f, 0.15f);
            objetCamera.transform.position = new Vector3(0f, 0f, -10f);

            // Objet qui interroge la bibliothèque Rust et affiche le résultat.
            new GameObject("Genofauna").AddComponent<AffichageVersion>();

            EditorSceneManager.SaveScene(scene, Chemin);

            // Main garde sa place dans la liste des scènes du build, ou s'ajoute à
            // la fin ; les entrées dont le fichier n'existe plus sont retirées.
            var scenes = EditorBuildSettings.scenes
                .Where(s => File.Exists(s.path))
                .ToList();
            if (!scenes.Any(s => s.path == Chemin))
            {
                scenes.Add(new EditorBuildSettingsScene(Chemin, true));
            }
            EditorBuildSettings.scenes = scenes.ToArray();

            Debug.Log($"[Genofauna] Scène créée : {Chemin}. Appuyez sur Play.");
        }
    }
}
