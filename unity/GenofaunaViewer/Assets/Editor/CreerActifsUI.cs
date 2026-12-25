// Génère automatiquement l'actif `Assets/Resources/UI/GenofaunaPanelSettings.asset`
// lié au thème `Assets/Resources/UI/GenofaunaTheme.tss` (`@import url("unity-theme://default");`)
// pour un rendu texte SDF net et zéro avertissement `No Theme Style Sheet` en Éditeur
// comme en build autonome Windows/Linux/macOS (Étape 16).

using System.IO;
using UnityEditor;
using UnityEngine;
using UnityEngine.UIElements;

namespace Genofauna.Editor
{
    [InitializeOnLoad]
    public static class CreerActifsUI
    {
        private const string CheminTheme = "Assets/Resources/UI/GenofaunaTheme.tss";
        private const string CheminPanelSettings = "Assets/Resources/UI/GenofaunaPanelSettings.asset";

        static CreerActifsUI()
        {
            EditorApplication.delayCall += () =>
            {
                if (EditorApplication.isPlayingOrWillChangePlaymode) return;
                var existant = AssetDatabase.LoadAssetAtPath<PanelSettings>(CheminPanelSettings);
                if (existant != null && existant.themeStyleSheet != null)
                    return;
                Creer(false);
            };
        }

        [MenuItem("Genofauna/Générer les actifs UI Toolkit")]
        public static void CreerMenu() => Creer(false);

        public static void CreerCLI() => Creer(true);

        private static void Creer(bool quitter)
        {
            Directory.CreateDirectory(Path.Combine(Application.dataPath, "Resources", "UI"));
            AssetDatabase.Refresh(ImportAssetOptions.ForceSynchronousImport);

            var theme = AssetDatabase.LoadAssetAtPath<ThemeStyleSheet>(CheminTheme);
            if (theme == null)
            {
                Debug.LogError($"[Genofauna] ThemeStyleSheet introuvable à {CheminTheme}");
                if (quitter) EditorApplication.Exit(1);
                return;
            }

            var ps = AssetDatabase.LoadAssetAtPath<PanelSettings>(CheminPanelSettings);
            if (ps == null)
            {
                ps = ScriptableObject.CreateInstance<PanelSettings>();
                AssetDatabase.CreateAsset(ps, CheminPanelSettings);
            }

            ps.themeStyleSheet = theme;
            ps.scaleMode = PanelScaleMode.ScaleWithScreenSize;
            ps.referenceResolution = new Vector2Int(1680, 945);
            ps.screenMatchMode = PanelScreenMatchMode.MatchWidthOrHeight;
            ps.match = 0.5f;
            ps.sortingOrder = 10;
            ps.clearDepthStencil = true;
            ps.clearColor = false;

            EditorUtility.SetDirty(ps);
            AssetDatabase.SaveAssets();
            AssetDatabase.Refresh();

            Debug.Log($"[Genofauna] PanelSettings généré avec ThemeStyleSheet ({theme.name}) : {CheminPanelSettings}");
            if (quitter) EditorApplication.Exit(0);
        }
    }
}
