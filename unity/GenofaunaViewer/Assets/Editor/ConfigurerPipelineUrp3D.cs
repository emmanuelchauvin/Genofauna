// Configuration automatique du pipeline URP 3D naturaliste (Étape 19bis-a).
//
// Crée Assets/Settings/Renderer3D.asset (UniversalRendererData Forward + SSAO),
// l'assigne en renderer principal dans Assets/Settings/UniversalRP.asset en
// conservant Renderer2D.asset à l'index 1, active DepthTexture / OpaqueTexture /
// ombres douces cascadées et force la conservation des variantes SSAO/ombres
// pour les builds standalone.
//
// Menu : « Genofauna > Configurer Pipeline URP 3D (19bis-a) »
// Batch : -executeMethod Genofauna.Editeur.ConfigurerPipelineUrp3D.ConfigurerSansQuestion

using System;
using System.IO;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace Genofauna.Editeur
{
    public static class ConfigurerPipelineUrp3D
    {
        public const string CheminUrpAsset = "Assets/Settings/UniversalRP.asset";
        public const string CheminRenderer3D = "Assets/Settings/Renderer3D.asset";
        public const string CheminRenderer2D = "Assets/Settings/Renderer2D.asset";
        public const string CheminMatCielEtoile = "Assets/Materiaux/CielEtoile3D.mat";
        public const string CheminMatAtmosphere = "Assets/Materiaux/Atmosphere3D.mat";
        public const string CheminMatNuages = "Assets/Materiaux/Nuages3D.mat";
        private const string GuidPostProcessDataSecours = "41439944d30ece34e96484bdb6645b55";

        [MenuItem("Genofauna/Configurer Pipeline URP 3D (19bis-a)")]
        public static void ConfigurerMenu() => ConfigurerSansQuestion();

        public static void ConfigurerSansQuestion()
        {
            var urpAsset = AssetDatabase.LoadAssetAtPath<UniversalRenderPipelineAsset>(CheminUrpAsset);
            if (urpAsset == null)
            {
                throw new InvalidOperationException($"Asset URP introuvable : {CheminUrpAsset}");
            }

            UniversalRendererData renderer3D = CreerOuConfigurerRenderer3D();
            var renderer2D = AssetDatabase.LoadAssetAtPath<ScriptableRendererData>(CheminRenderer2D);
            ConfigurerUrpAsset(urpAsset, renderer3D, renderer2D);

            CreerOuChargerMateriau(CheminMatCielEtoile, "Genofauna/Etoiles3D", "CielEtoile3D");
            CreerOuChargerMateriau(CheminMatAtmosphere, "Genofauna/Atmosphere3D", "Atmosphere3D");
            CreerOuChargerMateriau(CheminMatNuages, "Genofauna/Nuages3D", "Nuages3D");

            AssetDatabase.SaveAssets();
            AssetDatabase.Refresh();
            Debug.Log("[Genofauna] Pipeline URP 3D naturaliste (19bis-a) configuré avec succès.");
        }

        private static UniversalRendererData CreerOuConfigurerRenderer3D()
        {
            var renderer3D = AssetDatabase.LoadAssetAtPath<UniversalRendererData>(CheminRenderer3D);
            if (renderer3D == null)
            {
                renderer3D = ScriptableObject.CreateInstance<UniversalRendererData>();
                renderer3D.name = "Renderer3D";
                Directory.CreateDirectory(Path.GetDirectoryName(CheminRenderer3D));
                AssetDatabase.CreateAsset(renderer3D, CheminRenderer3D);
            }

            renderer3D.renderingMode = RenderingMode.Forward;
            renderer3D.depthPrimingMode = DepthPrimingMode.Disabled;
            renderer3D.copyDepthMode = CopyDepthMode.AfterOpaques;
            renderer3D.shadowTransparentReceive = true;

            PostProcessData ppData = TrouverPostProcessData();
            if (ppData != null)
            {
                renderer3D.postProcessData = ppData;
            }

            ConfigurerSsao(renderer3D);

            EditorUtility.SetDirty(renderer3D);
            return renderer3D;
        }

        private static PostProcessData TrouverPostProcessData()
        {
            var r2d = AssetDatabase.LoadAssetAtPath<UnityEngine.Object>(CheminRenderer2D);
            if (r2d != null)
            {
                var so2d = new SerializedObject(r2d);
                var prop = so2d.FindProperty("m_PostProcessData");
                if (prop != null && prop.objectReferenceValue is PostProcessData pp)
                {
                    return pp;
                }
            }

            string cheminFallback = AssetDatabase.GUIDToAssetPath(GuidPostProcessDataSecours);
            if (!string.IsNullOrEmpty(cheminFallback))
            {
                return AssetDatabase.LoadAssetAtPath<PostProcessData>(cheminFallback);
            }
            return null;
        }

        private static void ConfigurerSsao(UniversalRendererData renderer3D)
        {
            ScreenSpaceAmbientOcclusion ssao = null;
            foreach (ScriptableRendererFeature feature in renderer3D.rendererFeatures)
            {
                if (feature is ScreenSpaceAmbientOcclusion existant)
                {
                    ssao = existant;
                    break;
                }
            }

            bool cree = false;
            if (ssao == null)
            {
                ssao = ScriptableObject.CreateInstance<ScreenSpaceAmbientOcclusion>();
                ssao.name = "SSAO_Naturaliste";
                AssetDatabase.AddObjectToAsset(ssao, renderer3D);
                cree = true;
            }

            ssao.SetActive(true);

            var soSsao = new SerializedObject(ssao);
            SerializedProperty settings = soSsao.FindProperty("m_Settings");
            if (settings != null)
            {
                SetInt(settings, "AOMethod", 0); // BlueNoise
                SetBool(settings, "Downsample", true);
                SetBool(settings, "AfterOpaque", false);
                SetInt(settings, "Source", 0); // DepthNormals
                SetInt(settings, "NormalSamples", 1); // Medium
                SetFloat(settings, "Intensity", 0.95f);
                SetFloat(settings, "DirectLightingStrength", 0.20f);
                SetFloat(settings, "Radius", 0.45f);
                SetInt(settings, "Samples", 1); // Medium
                SetFloat(settings, "Falloff", 130f);
            }
            soSsao.ApplyModifiedPropertiesWithoutUndo();
            EditorUtility.SetDirty(ssao);

            var soRenderer = new SerializedObject(renderer3D);
            SerializedProperty propFeatures = soRenderer.FindProperty("m_RendererFeatures");
            SerializedProperty propMap = soRenderer.FindProperty("m_RendererFeatureMap");
            if (cree && propFeatures != null)
            {
                int idx = propFeatures.arraySize;
                propFeatures.InsertArrayElementAtIndex(idx);
                propFeatures.GetArrayElementAtIndex(idx).objectReferenceValue = ssao;

                if (propMap != null)
                {
                    propMap.InsertArrayElementAtIndex(idx);
                    if (AssetDatabase.TryGetGUIDAndLocalFileIdentifier(ssao, out _, out long localId))
                    {
                        propMap.GetArrayElementAtIndex(idx).longValue = localId;
                    }
                }
            }
            soRenderer.ApplyModifiedPropertiesWithoutUndo();
        }

        private static void ConfigurerUrpAsset(
            UniversalRenderPipelineAsset urpAsset,
            UniversalRendererData renderer3D,
            ScriptableRendererData renderer2D)
        {
            var so = new SerializedObject(urpAsset);

            SerializedProperty list = so.FindProperty("m_RendererDataList");
            if (list != null)
            {
                list.arraySize = renderer2D != null ? 2 : 1;
                list.GetArrayElementAtIndex(0).objectReferenceValue = renderer3D;
                if (renderer2D != null)
                {
                    list.GetArrayElementAtIndex(1).objectReferenceValue = renderer2D;
                }
            }

            SetInt(so, "m_DefaultRendererIndex", 0);
            SetInt(so, "m_RequireDepthTexture", 1);
            SetInt(so, "m_RequireOpaqueTexture", 1);
            SetInt(so, "m_OpaqueDownsampling", 0); // None
            SetInt(so, "m_SupportsHDR", 1);
            SetInt(so, "m_MSAA", 4);
            SetFloat(so, "m_RenderScale", 1.0f);

            SetInt(so, "m_MainLightRenderingMode", 1); // PerPixel
            SetInt(so, "m_MainLightShadowsSupported", 1);
            SetInt(so, "m_MainLightShadowmapResolution", 2048);
            SetInt(so, "m_SoftShadowsSupported", 1);
            SetInt(so, "m_SoftShadowQuality", 2); // Medium

            SetFloat(so, "m_ShadowDistance", 240f);
            SetInt(so, "m_ShadowCascadeCount", 3);
            SerializedProperty c3 = so.FindProperty("m_Cascade3Split");
            if (c3 != null) c3.vector2Value = new Vector2(0.12f, 0.38f);
            SetFloat(so, "m_CascadeBorder", 0.15f);
            SetFloat(so, "m_ShadowDepthBias", 1.0f);
            SetFloat(so, "m_ShadowNormalBias", 1.4f);

            // Empêche le stripping des variantes SSAO et ombres douces dans les builds standalone.
            SetInt(so, "m_PrefilteringModeScreenSpaceOcclusion", 1);
            SetInt(so, "m_PrefilterSSAOKeywords", 1);
            SetInt(so, "m_PrefilterSoftShadows", 1);

            so.ApplyModifiedPropertiesWithoutUndo();
            EditorUtility.SetDirty(urpAsset);
        }

        private static Material CreerOuChargerMateriau(string chemin, string nomShader, string nomAsset)
        {
            var shader = Shader.Find(nomShader);
            if (shader == null)
            {
                throw new InvalidOperationException($"Shader introuvable : {nomShader}");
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

        private static void SetInt(SerializedObject so, string nom, int valeur)
        {
            SerializedProperty p = so.FindProperty(nom);
            if (p != null) p.intValue = valeur;
        }

        private static void SetFloat(SerializedObject so, string nom, float valeur)
        {
            SerializedProperty p = so.FindProperty(nom);
            if (p != null) p.floatValue = valeur;
        }

        private static void SetInt(SerializedProperty parent, string nom, int valeur)
        {
            SerializedProperty p = parent.FindPropertyRelative(nom);
            if (p != null) p.intValue = valeur;
        }

        private static void SetFloat(SerializedProperty parent, string nom, float valeur)
        {
            SerializedProperty p = parent.FindPropertyRelative(nom);
            if (p != null) p.floatValue = valeur;
        }

        private static void SetBool(SerializedProperty parent, string nom, bool valeur)
        {
            SerializedProperty p = parent.FindPropertyRelative(nom);
            if (p != null) p.boolValue = valeur;
        }
    }
}
