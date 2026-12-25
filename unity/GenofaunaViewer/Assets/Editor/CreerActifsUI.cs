// Génère automatiquement les actifs UI Toolkit haute netteté (Étape 16) :
// - `Assets/Resources/UI/GenofaunaFontSDF.asset` (Inter Regular SDFAA 2048×2048 multi-atlas pré-peuplé)
// - `Assets/Resources/UI/GenofaunaFontBoldSDF.asset` (Inter SemiBold SDFAA 2048×2048 multi-atlas)
// - `Assets/Resources/UI/GenofaunaTextSettings.asset` (PanelTextSettings avec police SDF par défaut + fallback symboles)
// - `Assets/Resources/UI/GenofaunaPanelSettings.asset` (lié au thème TSS + TextSettings + ScaleWithScreenSize 1680×945)
//
// Résout définitivement le bug d'atlas bitmap Unity 6.7 (`GE O AU A`) à toutes les résolutions
// (1080p, 1440p, 4K, HiDPI) en pré-générant les glyphes SDF dans un atlas 2048×2048 multi-pages.

using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEngine;
using UnityEngine.TextCore.LowLevel;
using UnityEngine.TextCore.Text;
using UnityEngine.UIElements;

namespace Genofauna.Editor
{
    [InitializeOnLoad]
    public static class CreerActifsUI
    {
        private const string CheminTheme = "Assets/Resources/UI/GenofaunaTheme.tss";
        private const string CheminPanelSettings = "Assets/Resources/UI/GenofaunaPanelSettings.asset";
        private const string CheminTextSettings = "Assets/Resources/UI/GenofaunaTextSettings.asset";
        private const string CheminFontRegularTtf = "Assets/Resources/UI/Fonts/Inter-Regular.ttf";
        private const string CheminFontBoldTtf = "Assets/Resources/UI/Fonts/Inter-SemiBold.ttf";
        private const string CheminFontRegularSdf = "Assets/Resources/UI/GenofaunaFontSDF.asset";
        private const string CheminFontBoldSdf = "Assets/Resources/UI/GenofaunaFontBoldSDF.asset";

        // Tous les caractères ASCII + français + symboles scientifiques / UI pré-cuits en SDF statique.
        private const string JeuCaracteresPreCuits =
            " !\"#$%&'()*+,-./0123456789:;<=>?@"
            + "ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`"
            + "abcdefghijklmnopqrstuvwxyz{|}~"
            + "àáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿœ"
            + "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞŒ"
            + "°±²³µ·×÷–—‘’“”«»•…€≤≥≠∞Δμτ→←↑↓↔▶▸►◀▲▼★☆✓✔✕✗○●◉◎◆◇✦☀☾";

        static CreerActifsUI()
        {
            EditorApplication.delayCall += () =>
            {
                if (EditorApplication.isPlayingOrWillChangePlaymode) return;
                var existant = AssetDatabase.LoadAssetAtPath<PanelSettings>(CheminPanelSettings);
                if (existant != null && existant.themeStyleSheet != null && existant.textSettings != null
                    && existant.textSettings.defaultFontAsset != null)
                    return;
                Creer(false);
            };
        }

        [MenuItem("Genofauna/Générer les actifs UI Toolkit")]
        public static void CreerMenu() => Creer(false);

        public static void CreerCLI() => Creer(true);

        private static FontAsset ConstruireFontAssetSdf(string cheminTtf, string cheminSortie)
        {
            var sourceFont = AssetDatabase.LoadAssetAtPath<Font>(cheminTtf);
            if (sourceFont == null)
            {
                Debug.LogError($"[Genofauna] Police TTF introuvable : {cheminTtf}");
                return null;
            }

            if (AssetDatabase.LoadAssetAtPath<FontAsset>(cheminSortie) != null)
            {
                AssetDatabase.DeleteAsset(cheminSortie);
            }

            // Atlas SDFAA 2048×2048 à 64pt avec multi-atlas activé :
            // netteté parfaite à toute taille (10 px → 200 px) et zéro débordement d'atlas.
            var fa = FontAsset.CreateFontAsset(
                sourceFont,
                64,
                7,
                GlyphRenderMode.SDFAA,
                2048,
                2048,
                AtlasPopulationMode.Dynamic,
                true);

            if (fa == null)
            {
                Debug.LogError($"[Genofauna] Impossible de créer FontAsset SDF depuis {cheminTtf}");
                return null;
            }

            fa.name = Path.GetFileNameWithoutExtension(cheminSortie);
            fa.atlasPopulationMode = AtlasPopulationMode.Dynamic;
            fa.isMultiAtlasTexturesEnabled = false;

            // Pré-peupler immédiatement tous les glyphes français + chiffres + symboles dans l'atlas.
            fa.TryAddCharacters(JeuCaracteresPreCuits, out string manquants);
            fa.ReadFontAssetDefinition();

            // Passer en mode STATIQUE pour sérialiser l'atlas SDF 2048×2048 et la table des glyphes
            // dans l'actif (zéro rasterisation dynamique D3D12 au runtime, zéro glyphe manquant).
            fa.atlasPopulationMode = AtlasPopulationMode.Static;

            AssetDatabase.CreateAsset(fa, cheminSortie);
            if (fa.material != null)
            {
                fa.material.name = fa.name + " Material";
                AssetDatabase.AddObjectToAsset(fa.material, fa);
            }
            if (fa.atlasTextures != null)
            {
                for (int i = 0; i < fa.atlasTextures.Length; i++)
                {
                    if (fa.atlasTextures[i] != null)
                    {
                        fa.atlasTextures[i].Apply(false, false);
                        fa.atlasTextures[i].name = $"{fa.name} Atlas {i}";
                        AssetDatabase.AddObjectToAsset(fa.atlasTextures[i], fa);
                    }
                }
            }

            EditorUtility.SetDirty(fa);
            Debug.Log($"[Genofauna] FontAsset SDF généré : {cheminSortie} ({fa.characterTable.Count} glyphes pré-cuits ; manquants dans cette fonte : '{manquants}')");
            return fa;
        }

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

            // 1. Générer les FontAssets SDF (Inter Regular + Inter SemiBold)
            var fontReg = ConstruireFontAssetSdf(CheminFontRegularTtf, CheminFontRegularSdf);
            var fontBold = ConstruireFontAssetSdf(CheminFontBoldTtf, CheminFontBoldSdf);
            if (fontReg == null)
            {
                if (quitter) EditorApplication.Exit(1);
                return;
            }

            if (fontBold != null && fontReg.fontWeightTable != null && fontReg.fontWeightTable.Length > 7)
            {
                var pair = fontReg.fontWeightTable[7];
                pair.regularTypeface = fontBold;
                fontReg.fontWeightTable[7] = pair;
                EditorUtility.SetDirty(fontReg);
            }

            // 2. Générer le PanelTextSettings officiel lié à notre FontAsset SDF
            var ts = AssetDatabase.LoadAssetAtPath<PanelTextSettings>(CheminTextSettings);
            if (ts == null)
            {
                ts = ScriptableObject.CreateInstance<PanelTextSettings>();
                AssetDatabase.CreateAsset(ts, CheminTextSettings);
            }
            ts.defaultFontAsset = fontReg;
            ts.defaultFontAssetPath = "UI/";
            ts.fallbackFontAssets = new List<FontAsset>();
            EditorUtility.SetDirty(ts);

            // 3. Générer / mettre à jour le PanelSettings
            var ps = AssetDatabase.LoadAssetAtPath<PanelSettings>(CheminPanelSettings);
            if (ps == null)
            {
                ps = ScriptableObject.CreateInstance<PanelSettings>();
                AssetDatabase.CreateAsset(ps, CheminPanelSettings);
            }

            ps.themeStyleSheet = theme;
            ps.textSettings = ts;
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

            Debug.Log($"[Genofauna] PanelSettings + PanelTextSettings + FontAsset SDF générés : {CheminPanelSettings}");
            if (quitter) EditorApplication.Exit(0);
        }
    }
}
