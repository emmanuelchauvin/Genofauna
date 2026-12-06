// Démo de l'étape 1 : affiche la version lue dans la bibliothèque Rust, puis le
// nombre de pas après avoir créé un monde et exécuté 100 pas.
// Le monde est détruit proprement à la fermeture de la scène.

using System;
using UnityEngine;

namespace Genofauna
{
    public class AffichageVersion : MonoBehaviour
    {
        [Tooltip("Graine du monde créé pour la démonstration.")]
        public ulong graine = 42;

        [Tooltip("Nombre de pas exécutés au démarrage.")]
        public uint nombreDePas = 100;

        private IntPtr monde = IntPtr.Zero;
        private string texte = "Chargement...";
        private GUIStyle style;

        private void Start()
        {
            try
            {
                string version = GenofaunaNative.Version() ?? "(inconnue)";
                monde = GenofaunaNative.gf_monde_creer(graine);
                if (monde == IntPtr.Zero)
                {
                    texte = $"Genofauna {version}\nErreur : le monde n'a pas pu être créé.";
                    return;
                }
                GenofaunaNative.gf_monde_pas(monde, nombreDePas);
                ulong pas = GenofaunaNative.gf_monde_nombre_de_pas(monde);
                texte = $"Genofauna {version}\n{pas} pas";
                Debug.Log($"[Genofauna] version {version}, {pas} pas");
            }
            catch (DllNotFoundException)
            {
                texte = "Erreur : bibliothèque genofauna_ffi introuvable.\n" +
                        "Lancez scripts/build-unity-plugin.ps1 puis redémarrez Unity.";
                Debug.LogError("[Genofauna] " + texte);
            }
            catch (EntryPointNotFoundException erreur)
            {
                texte = "Erreur : fonction absente de genofauna_ffi (plugin à recompiler ?).\n" +
                        erreur.Message;
                Debug.LogError("[Genofauna] " + texte);
            }
        }

        private void OnDestroy()
        {
            if (monde != IntPtr.Zero)
            {
                GenofaunaNative.gf_monde_detruire(monde);
                monde = IntPtr.Zero;
            }
        }

        // Affichage minimal (IMGUI) : suffisant pour l'étape 1, sans dépendance
        // à un paquet d'interface. La visionneuse de l'étape 4 aura sa propre UI.
        private void OnGUI()
        {
            style ??= new GUIStyle(GUI.skin.label)
            {
                fontSize = 32,
                alignment = TextAnchor.MiddleCenter,
                normal = { textColor = Color.white },
            };
            GUI.Label(new Rect(0, 0, Screen.width, Screen.height), texte, style);
        }
    }
}
