// Script d'empaquetage Windows 64-bit autonome de Genofauna (Étape 11).
//
// Utilisable depuis le menu Unity (`Genofauna -> Build Windows 64-bit`) ou en
// ligne de commande via `scripts/build_windows.ps1` :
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
        public static void BuildWindowsMenu()
        {
            BuildWindows(false);
        }

        public static void BuildWindowsCLI()
        {
            BuildWindows(true);
        }

        private static void BuildWindows(bool quitterApresBuild)
        {
            string racine = Path.GetFullPath(Path.Combine(Application.dataPath, "..", "..", ".."));
            string dossierSortie = Path.Combine(racine, "target", "dist", "Genofauna-Windows");
            string cheminExe = Path.Combine(dossierSortie, "Genofauna.exe");

            if (Directory.Exists(dossierSortie))
                Directory.Delete(dossierSortie, true);
            Directory.CreateDirectory(dossierSortie);

            PlayerSettings.companyName = "Genofauna";
            PlayerSettings.productName = "Genofauna";
            PlayerSettings.fullScreenMode = FullScreenMode.Windowed;
            PlayerSettings.defaultScreenWidth = 1600;
            PlayerSettings.defaultScreenHeight = 900;
            PlayerSettings.resizableWindow = true;
            PlayerSettings.runInBackground = true;

            var options = new BuildPlayerOptions
            {
                scenes = new[] { ScenePrincipale },
                locationPathName = cheminExe,
                target = BuildTarget.StandaloneWindows64,
                options = BuildOptions.None,
            };

            BuildReport rapport = BuildPipeline.BuildPlayer(options);
            if (rapport.summary.result != BuildResult.Succeeded)
            {
                Debug.LogError($"[Genofauna] Build Windows échoué : {rapport.summary.result} ({rapport.summary.totalErrors} erreurs)");
                if (quitterApresBuild) EditorApplication.Exit(1);
                return;
            }

            // Embarque les dossiers config/ et genomes/ nécessaires au moteur natif Rust.
            CopierDossier(Path.Combine(racine, "config"), Path.Combine(dossierSortie, "config"), "*.toml");
            CopierDossier(Path.Combine(racine, "genomes"), Path.Combine(dossierSortie, "genomes"), "*.json");

            string lisezMoi =
                "GENOFAUNA — Écosystème évolutif 3D (Windows 64-bit)\n" +
                "===================================================\n\n" +
                "Lancement : double-cliquez sur Genofauna.exe.\n\n" +
                "Commandes :\n" +
                "- Clic gauche : sélectionner une créature, une plante ou une parcelle\n" +
                "- Clic droit maintenu : pivoter la caméra\n" +
                "- Molette : zoomer / dézoomer (vue orbitale ↔ sol)\n" +
                "- Espace : pause / lecture\n" +
                "- Échap : ouvrir / fermer le menu principal\n" +
                "- Touches 0 à 6 : cadrer la planète ou un biome\n\n" +
                "Sauvegardes & bestiaire : stockés automatiquement dans votre dossier\n" +
                "utilisateur Windows (%USERPROFILE%\\AppData\\LocalLow\\Genofauna\\Genofauna).\n";
            File.WriteAllText(Path.Combine(dossierSortie, "LISEZMOI.txt"), lisezMoi);

            Debug.Log($"[Genofauna] Build Windows réussi : {cheminExe} ({rapport.summary.totalSize / (1024 * 1024)} Mo)");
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
