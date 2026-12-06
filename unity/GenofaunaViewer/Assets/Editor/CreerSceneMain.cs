// Menu d'éditeur « Genofauna > Créer la scène Main » : génère la scène de
// démonstration de l'étape 1, l'enregistre dans Assets/Scenes/Main.unity et la
// place en tête de la liste des scènes du build (en retirant les scènes supprimées).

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

            // Main en première position dans la liste des scènes du build ; les
            // entrées dont le fichier n'existe plus (scènes supprimées) sont retirées.
            var scenes = EditorBuildSettings.scenes
                .Where(s => s.path != Chemin && File.Exists(s.path))
                .ToList();
            scenes.Insert(0, new EditorBuildSettingsScene(Chemin, true));
            EditorBuildSettings.scenes = scenes.ToArray();

            Debug.Log($"[Genofauna] Scène créée : {Chemin}. Appuyez sur Play.");
        }
    }
}
