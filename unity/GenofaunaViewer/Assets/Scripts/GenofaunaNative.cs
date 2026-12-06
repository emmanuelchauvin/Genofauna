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

        /// <summary>Version du cœur Rust, ou null en cas d'erreur interne.</summary>
        public static string Version()
        {
            IntPtr pointeur = gf_version();
            return pointeur == IntPtr.Zero ? null : Marshal.PtrToStringUTF8(pointeur);
        }
    }
}
