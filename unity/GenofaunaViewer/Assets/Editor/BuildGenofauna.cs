// Script d'empaquetage multi-plateformes autonome de Genofauna (Étapes 11 → 16).
//
// Utilisable depuis le menu Unity (`Genofauna -> Build ...`) ou en ligne de
// commande via `scripts/build_windows.ps1`, `scripts/build_linux.sh` ou
// `scripts/build_macos.sh` :
//   Unity.exe -batchmode -nographics -projectPath unity/GenofaunaViewer
//             -executeMethod Genofauna.Editor.BuildGenofauna.BuildWindowsCLI -quit

using System;
using System.IO;
using UnityEditor;
using UnityEditor.Build.Reporting;
using UnityEngine;

namespace Genofauna.Editor
{
    public static class BuildGenofauna
    {
        private const string ScenePrincipale = "Assets/Scenes/Planete3D.unity";

        [MenuItem("Genofauna/Build Windows 64-bit")]
        public static void BuildWindowsMenu() => BuildCible(BuildTarget.StandaloneWindows64, "Genofauna-Windows", "Genofauna.exe", false);

        public static void BuildWindowsCLI() => BuildCible(BuildTarget.StandaloneWindows64, "Genofauna-Windows", "Genofauna.exe", true);

        [MenuItem("Genofauna/Build Linux 64-bit")]
        public static void BuildLinuxMenu() => BuildCible(BuildTarget.StandaloneLinux64, "Genofauna-Linux", "Genofauna.x86_64", false);

        public static void BuildLinuxCLI() => BuildCible(BuildTarget.StandaloneLinux64, "Genofauna-Linux", "Genofauna.x86_64", true);

        [MenuItem("Genofauna/Build macOS")]
        public static void BuildMacOSMenu() => BuildCible(BuildTarget.StandaloneOSX, "Genofauna-macOS", "Genofauna.app", false);

        public static void BuildMacOSCLI() => BuildCible(BuildTarget.StandaloneOSX, "Genofauna-macOS", "Genofauna.app", true);

        private static void BuildCible(BuildTarget cible, string nomDossier, string nomBinaire, bool quitterApresBuild)
        {
            string racine = Path.GetFullPath(Path.Combine(Application.dataPath, "..", "..", ".."));
            string dossierSortie = Path.Combine(racine, "target", "dist", nomDossier);
            string cheminExe = Path.Combine(dossierSortie, nomBinaire);

            if (Directory.Exists(dossierSortie))
                Directory.Delete(dossierSortie, true);
            Directory.CreateDirectory(dossierSortie);

            PlayerSettings.companyName = "Genofauna";
            PlayerSettings.productName = "Genofauna";
            PlayerSettings.bundleVersion = "0.18.0";
            var iconeApp = AssetDatabase.LoadAssetAtPath<Texture2D>("Assets/Resources/UI/IconeGenofauna.png");
            if (iconeApp != null)
            {
                PlayerSettings.SetIcons(UnityEditor.Build.NamedBuildTarget.Standalone, new[] { iconeApp }, IconKind.Any);
            }
            PlayerSettings.fullScreenMode = FullScreenMode.Windowed;
            PlayerSettings.defaultScreenWidth = 1600;
            PlayerSettings.defaultScreenHeight = 900;
            PlayerSettings.resizableWindow = true;
            PlayerSettings.runInBackground = true;

            var options = new BuildPlayerOptions
            {
                scenes = new[] { ScenePrincipale },
                locationPathName = cheminExe,
                target = cible,
                options = BuildOptions.None,
            };

            BuildReport rapport = BuildPipeline.BuildPlayer(options);
            if (rapport.summary.result != BuildResult.Succeeded)
            {
                Debug.LogError($"[Genofauna] Build {cible} échoué : {rapport.summary.result} ({rapport.summary.totalErrors} erreurs)");
                if (quitterApresBuild) EditorApplication.Exit(1);
                return;
            }

            // Embarque config/ et genomes/ nécessaires au moteur natif Rust.
            CopierDossier(Path.Combine(racine, "config"), Path.Combine(dossierSortie, "config"), "*.toml");
            CopierDossier(Path.Combine(racine, "genomes"), Path.Combine(dossierSortie, "genomes"), "*.json");

            // Embarque genofauna-lab(.exe) s'il a été compilé pour le mode intégré « Contribuer à la Grille ».
            string nomLab = cible == BuildTarget.StandaloneWindows64 ? "genofauna-lab.exe" : "genofauna-lab";
            string cheminLab = Path.Combine(racine, "target", "release", nomLab);
            if (File.Exists(cheminLab))
            {
                File.Copy(cheminLab, Path.Combine(dossierSortie, nomLab), true);
            }

            string lisezMoi =
                "GENOFAUNA 0.18 — Substrat Évolutif V2, Badges OOD & Grande Grille Citoyenne\n" +
                "============================================================================\n\n" +
                $"Lancement : lancez {nomBinaire}.\n\n" +
                "Nouveautés v0.18 (Étapes 17 & 18) :\n" +
                "- Substrat évolutif V2 complet (V2.1 méta-plasticité ABCD, V2.2 Fast Weights,\n" +
                "  V2.3 physique combinatoire ObjetPhysique, V2.4 spectre vocal 3 bandes & modularité)\n" +
                "- Rendu 3D des outils, coques énergétiques et blocs lourds coopératifs (V2.3)\n" +
                "- Vitrine dédiée « ◆ P3/P4 V2 » (Palier 3 Outils 100/100 + Palier 4 Coop 82,9/100)\n" +
                "- Badges OOD par palier dans la jauge IG et libellés complets dans l'inspecteur cérébral\n" +
                "- Hall of Fame local enrichi avec les champions P1, P3 et P4 injectables en 1 clic\n\n" +
                "Commandes :\n" +
                "- Clic gauche : inspecter une créature, une plante ou une parcelle\n" +
                "- Clic droit maintenu : pivoter la caméra 3D · Molette : zoomer\n" +
                "- Espace : pause / lecture · Échap : menu principal\n" +
                "- Touches 0 à 6 : cadrer la planète ou un biome · T : Top 10 · G : Grande Grille\n";
            File.WriteAllText(Path.Combine(dossierSortie, "LISEZMOI.txt"), lisezMoi);

            Debug.Log($"[Genofauna] Build {cible} réussi : {cheminExe} ({rapport.summary.totalSize / (1024 * 1024)} Mo)");
            if (quitterApresBuild) EditorApplication.Exit(0);
        }

        private static void CopierDossier(string source, string destination, string motif)
        {
            if (!Directory.Exists(source)) return;
            Directory.CreateDirectory(destination);
            foreach (string fichier in Directory.GetFiles(source, motif, SearchOption.TopDirectoryOnly))
            {
                string cible = Path.Combine(destination, Path.GetFileName(fichier));
                File.Copy(fichier, cible, true);
            }
        }
    }
}
