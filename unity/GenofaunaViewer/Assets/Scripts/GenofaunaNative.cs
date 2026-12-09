// Déclarations C# des fonctions de la bibliothèque native genofauna_ffi (écrite en Rust).
//
// Référence : crates/genofauna-ffi/include/genofauna.h. Toute fonction ajoutée
// côté Rust doit être déclarée ici avec les mêmes types :
//   u64 -> ulong, u32 -> uint, *mut Monde / *const Monde -> IntPtr,
//   *const c_char -> IntPtr (à convertir avec Marshal.PtrToStringUTF8).
//
// Unity ne réimplémente jamais une règle du monde : il appelle le cœur Rust.

using System;
using System.Runtime.InteropServices;

namespace Genofauna
{
    public static class GenofaunaNative
    {
        // Nom de la DLL sans extension : genofauna_ffi.dll sous Windows.
        private const string Bibliotheque = "genofauna_ffi";

        // Renvoie une chaîne C statique : ne pas la libérer.
        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern IntPtr gf_version();

        // Le monde renvoyé appartient à l'appelant : le libérer avec gf_monde_detruire.
        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr gf_monde_creer(ulong graine);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        public static extern void gf_monde_pas(IntPtr monde, uint n);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        public static extern ulong gf_monde_nombre_de_pas(IntPtr monde);

        // Libère le monde ; le pointeur ne doit plus être utilisé ensuite.
        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        public static extern void gf_monde_detruire(IntPtr monde);

        // Obstacles (murs des fourrés, étape 5c) d'une configuration TOML : 4 nombres
        // par obstacle (min_x, min_y, max_x, max_y). Les deux tableaux restent à
        // l'appelant. Renvoie le nombre d'obstacles, ou -1 si la configuration est
        // illisible ou invalide.
        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_obstacles_depuis_config(byte[] configToml, float[] sortie, uint capacite);

        /// <summary>Obstacles calculés par le cœur pour une configuration TOML (celle
        /// de l'en-tête d'un rejeu) : 4 nombres par obstacle, min_x, min_y, max_x,
        /// max_y. Tableau vide sans fourré ; null si la configuration est refusée.</summary>
        public static float[] ObstaclesDepuisConfig(string configToml)
        {
            if (configToml == null) return null;
            // Chaîne C : UTF-8 terminé par un zéro.
            byte[] texte = System.Text.Encoding.UTF8.GetBytes(configToml + "\0");
            int nombre = gf_obstacles_depuis_config(texte, null, 0);
            if (nombre < 0) return null;
            var sortie = new float[4 * nombre];
            if (nombre > 0 && gf_obstacles_depuis_config(texte, sortie, (uint)nombre) != nombre) return null;
            return sortie;
        }

        /// <summary>Version du cœur Rust, ou null en cas d'erreur interne.</summary>
        public static string Version()
        {
            IntPtr pointeur = gf_version();
            return pointeur == IntPtr.Zero ? null : Marshal.PtrToStringUTF8(pointeur);
        }
    }
}
