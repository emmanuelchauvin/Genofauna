// Réglages graphiques, comportementaux et réseau persistés de Genofauna 3D (Étape 16).
//
// Pilote dynamiquement les distances LOD, la cadence des maillages, l'échelle de
// rendu URP, le VSync, la limite FPS et les calques scientifiques (ondes stéréo
// A/B, arcs de chasse en meute, carte du sol vivant).

using System;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace Genofauna.Planete3D
{
    public enum QualiteGraphique3D
    {
        Bas = 0,
        Moyen = 1,
        Eleve = 2,
        Ultra = 3
    }

    [Serializable]
    public sealed class ReglagesGraphiques3D
    {
        private const string PrefPrefix = "Genofauna.E16.";
        private const string CleQualite = PrefPrefix + "Qualite";
        private const string CleVSync = PrefPrefix + "VSync";
        private const string CleLimiteFps = PrefPrefix + "LimiteFps";
        private const string CleEchelleUi = PrefPrefix + "EchelleUi";
        private const string CleOndesComm = PrefPrefix + "OndesComm";
        private const string CleLiensMeute = PrefPrefix + "LiensMeute";
        private const string CleSolVivant = PrefPrefix + "SolVivant";
        private const string CleTutorielFait = PrefPrefix + "TutorielFait";
        public const string UrlRelaisParDefaut = "https://grille.genofauna.com";
        private const string CleUrlRelais = PrefPrefix + "UrlRelaisV2";
        private const string ClePseudoGrille = PrefPrefix + "PseudoGrille";
        private const string CleCpuGrille = PrefPrefix + "CpuGrille";
        private const string CleHorairesGrille = PrefPrefix + "HorairesGrille";

        public QualiteGraphique3D Qualite = QualiteGraphique3D.Eleve;
        public bool VSync = true;
        public int LimiteFps = 120;
        public float EchelleUi = 1.0f;
        public bool AfficherOndesCommunication = true;
        public bool AfficherLiensMeute = true;
        public bool AfficherSolVivant = false;
        public bool TutorielTermine = false;
        public string UrlRelaisGrille = UrlRelaisParDefaut;
        public string PseudoGrille = "Explorateur";
        public int CpuGrillePct = 50;
        public string HorairesGrille = "";

        public float SeuilLodDetail
        {
            get
            {
                switch (Qualite)
                {
                    case QualiteGraphique3D.Bas: return 85f;
                    case QualiteGraphique3D.Moyen: return 115f;
                    case QualiteGraphique3D.Ultra: return 185f;
                    default: return 138f;
                }
            }
        }

        public float SeuilLodMacro
        {
            get
            {
                switch (Qualite)
                {
                    case QualiteGraphique3D.Bas: return 48f;
                    case QualiteGraphique3D.Moyen: return 70f;
                    case QualiteGraphique3D.Ultra: return 115f;
                    default: return 86f;
                }
            }
        }

        public float SeuilLodPlante
        {
            get
            {
                switch (Qualite)
                {
                    case QualiteGraphique3D.Bas: return 70f;
                    case QualiteGraphique3D.Moyen: return 98f;
                    case QualiteGraphique3D.Ultra: return 155f;
                    default: return 120f;
                }
            }
        }

        public float IntervallePlantesS
        {
            get
            {
                switch (Qualite)
                {
                    case QualiteGraphique3D.Bas: return 0.30f;
                    case QualiteGraphique3D.Moyen: return 0.20f;
                    case QualiteGraphique3D.Ultra: return 0.10f;
                    default: return 0.16f;
                }
            }
        }

        public float EchelleRenduUrp
        {
            get
            {
                switch (Qualite)
                {
                    case QualiteGraphique3D.Bas: return 0.78f;
                    case QualiteGraphique3D.Moyen: return 0.90f;
                    default: return 1.0f;
                }
            }
        }

        public static string LibelleQualite(QualiteGraphique3D q)
        {
            switch (q)
            {
                case QualiteGraphique3D.Bas: return "Bas (Fluide)";
                case QualiteGraphique3D.Moyen: return "Moyen";
                case QualiteGraphique3D.Ultra: return "Ultra";
                default: return "Élevé";
            }
        }

        public static ReglagesGraphiques3D Charger()
        {
            var r = new ReglagesGraphiques3D
            {
                Qualite = (QualiteGraphique3D)Mathf.Clamp(PlayerPrefs.GetInt(CleQualite, (int)QualiteGraphique3D.Eleve), 0, 3),
                VSync = PlayerPrefs.GetInt(CleVSync, 1) != 0,
                LimiteFps = PlayerPrefs.GetInt(CleLimiteFps, 120),
                EchelleUi = Mathf.Clamp(PlayerPrefs.GetFloat(CleEchelleUi, 1.0f), 0.75f, 1.50f),
                AfficherOndesCommunication = PlayerPrefs.GetInt(CleOndesComm, 1) != 0,
                AfficherLiensMeute = PlayerPrefs.GetInt(CleLiensMeute, 1) != 0,
                AfficherSolVivant = PlayerPrefs.GetInt(CleSolVivant, 0) != 0,
                TutorielTermine = PlayerPrefs.GetInt(CleTutorielFait, 0) != 0,
                UrlRelaisGrille = PlayerPrefs.GetString(CleUrlRelais, UrlRelaisParDefaut),
                PseudoGrille = PlayerPrefs.GetString(ClePseudoGrille, "Explorateur"),
                CpuGrillePct = Mathf.Clamp(PlayerPrefs.GetInt(CleCpuGrille, 50), 10, 100),
                HorairesGrille = PlayerPrefs.GetString(CleHorairesGrille, ""),
            };
            if (string.IsNullOrWhiteSpace(r.UrlRelaisGrille)) r.UrlRelaisGrille = UrlRelaisParDefaut;
            if (string.IsNullOrWhiteSpace(r.PseudoGrille)) r.PseudoGrille = "Explorateur";
            return r;
        }

        public void Sauvegarder()
        {
            PlayerPrefs.SetInt(CleQualite, (int)Qualite);
            PlayerPrefs.SetInt(CleVSync, VSync ? 1 : 0);
            PlayerPrefs.SetInt(CleLimiteFps, LimiteFps);
            PlayerPrefs.SetFloat(CleEchelleUi, Mathf.Clamp(EchelleUi, 0.75f, 1.50f));
            PlayerPrefs.SetInt(CleOndesComm, AfficherOndesCommunication ? 1 : 0);
            PlayerPrefs.SetInt(CleLiensMeute, AfficherLiensMeute ? 1 : 0);
            PlayerPrefs.SetInt(CleSolVivant, AfficherSolVivant ? 1 : 0);
            PlayerPrefs.SetInt(CleTutorielFait, TutorielTermine ? 1 : 0);
            PlayerPrefs.SetString(CleUrlRelais, UrlRelaisGrille ?? UrlRelaisParDefaut);
            PlayerPrefs.SetString(ClePseudoGrille, PseudoGrille ?? "Explorateur");
            PlayerPrefs.SetInt(CleCpuGrille, Mathf.Clamp(CpuGrillePct, 10, 100));
            PlayerPrefs.SetString(CleHorairesGrille, HorairesGrille ?? "");
            PlayerPrefs.Save();
        }

        public void AppliquerAuMoteur(RenduMonde3D monde3D, RenduTerrain3D terrain3D)
        {
            QualitySettings.vSyncCount = VSync ? 1 : 0;
            Application.targetFrameRate = VSync ? -1 : (LimiteFps > 0 ? LimiteFps : -1);

            if (GraphicsSettings.currentRenderPipeline is UniversalRenderPipelineAsset urp)
            {
                urp.renderScale = EchelleRenduUrp;
            }

            if (monde3D != null)
            {
                monde3D.AppliquerReglages(this);
            }
            if (terrain3D != null && Qualite == QualiteGraphique3D.Bas)
            {
                terrain3D.AfficherDecors = false;
            }
        }
    }
}
