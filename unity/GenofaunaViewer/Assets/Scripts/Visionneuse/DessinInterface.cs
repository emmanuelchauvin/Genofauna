// Petits outils de dessin pour l'interface IMGUI : traits, disques, barres, et
// les textures des courbes (population, énergie), construites une fois au
// chargement du rejeu.

using UnityEngine;

namespace Genofauna.Visionneuse
{
    public static class DessinInterface
    {
        private static Texture2D disque;

        /// <summary>Texture d'un disque blanc aux bords adoucis (teinté par GUI.color).</summary>
        public static Texture2D Disque
        {
            get
            {
                if (disque == null)
                {
                    const int taille = 32;
                    disque = new Texture2D(taille, taille, TextureFormat.RGBA32, false)
                    {
                        filterMode = FilterMode.Bilinear,
                        wrapMode = TextureWrapMode.Clamp,
                        hideFlags = HideFlags.DontSave,
                    };
                    float centre = (taille - 1) / 2f;
                    for (int y = 0; y < taille; y++)
                    {
                        for (int x = 0; x < taille; x++)
                        {
                            float d = Mathf.Sqrt((x - centre) * (x - centre) + (y - centre) * (y - centre));
                            float a = Mathf.Clamp01(taille / 2f - d);
                            disque.SetPixel(x, y, new Color(1f, 1f, 1f, a));
                        }
                    }
                    disque.Apply();
                }
                return disque;
            }
        }

        /// <summary>Trait de a à b (coordonnées de l'interface).</summary>
        public static void Trait(Vector2 a, Vector2 b, float epaisseur, Color couleur)
        {
            Vector2 d = b - a;
            if (d.sqrMagnitude < 1e-4f) return;
            float angle = Mathf.Atan2(d.y, d.x) * Mathf.Rad2Deg;
            // On compose la rotation avec la matrice courante (qui contient
            // l'échelle de l'interface) : GUIUtility.RotateAroundPivot ne tient
            // pas compte de cette échelle et décalait les traits.
            Matrix4x4 matrice = GUI.matrix;
            Color ancienne = GUI.color;
            GUI.color = couleur;
            GUI.matrix = matrice * Matrix4x4.TRS(new Vector3(a.x, a.y, 0f), Quaternion.Euler(0f, 0f, angle), Vector3.one);
            GUI.DrawTexture(new Rect(0f, -epaisseur / 2f, d.magnitude, epaisseur), Texture2D.whiteTexture);
            GUI.matrix = matrice;
            GUI.color = ancienne;
        }

        /// <summary>Trait en pointillé de a à b : tirets de 4 pixels séparés de 4.</summary>
        public static void Pointilles(Vector2 a, Vector2 b, float epaisseur, Color couleur)
        {
            const float Tiret = 4f, Pas = 8f;
            float longueur = Vector2.Distance(a, b);
            if (longueur < 1e-2f) return;
            Vector2 direction = (b - a) / longueur;
            for (float t = 0f; t < longueur; t += Pas)
            {
                Trait(a + direction * t, a + direction * Mathf.Min(t + Tiret, longueur), epaisseur, couleur);
            }
        }

        public static void Rond(Vector2 centre, float rayon, Color couleur)
        {
            Color ancienne = GUI.color;
            GUI.color = couleur;
            GUI.DrawTexture(new Rect(centre.x - rayon, centre.y - rayon, 2f * rayon, 2f * rayon), Disque);
            GUI.color = ancienne;
        }

        public static void Rectangle(Rect rect, Color couleur)
        {
            Color ancienne = GUI.color;
            GUI.color = couleur;
            GUI.DrawTexture(rect, Texture2D.whiteTexture);
            GUI.color = ancienne;
        }

        /// <summary>Barre horizontale remplie à valeur (0 à 1), avec un texte.</summary>
        public static void Barre(Rect rect, float valeur, Color couleur, string texte)
        {
            Rectangle(rect, new Color(0f, 0f, 0f, 0.5f));
            Rectangle(new Rect(rect.x, rect.y, rect.width * Mathf.Clamp01(valeur), rect.height), couleur);
            // Texte clair avec une ombre noire : lisible sur toutes les couleurs de barre.
            Color ancienne = GUI.contentColor;
            GUI.contentColor = Color.black;
            GUI.Label(new Rect(rect.x + 5f, rect.y - 1f, rect.width, rect.height + 4f), texte);
            GUI.contentColor = Color.white;
            GUI.Label(new Rect(rect.x + 4f, rect.y - 2f, rect.width, rect.height + 4f), texte);
            GUI.contentColor = ancienne;
        }

        /// <summary>Texture d'une ou plusieurs courbes : une valeur (0 à 1) par
        /// image du rejeu, échantillonnée sur la largeur.</summary>
        public static Texture2D Courbes(int largeur, int hauteur, int nombreImages,
            System.Func<int, int, float> valeur, Color[] couleurs)
        {
            var texture = new Texture2D(largeur, hauteur, TextureFormat.RGBA32, false)
            {
                filterMode = FilterMode.Point,
                wrapMode = TextureWrapMode.Clamp,
                hideFlags = HideFlags.DontSave,
            };
            var pixels = new Color32[largeur * hauteur];
            var fond = new Color32(0, 0, 0, 110);
            for (int i = 0; i < pixels.Length; i++) pixels[i] = fond;

            for (int serie = 0; serie < couleurs.Length; serie++)
            {
                Color32 couleur = couleurs[serie];
                int yPrecedent = -1;
                for (int x = 0; x < largeur; x++)
                {
                    int image = largeur > 1 ? (int)((long)x * (nombreImages - 1) / (largeur - 1)) : 0;
                    int y = Mathf.Clamp(Mathf.RoundToInt(Mathf.Clamp01(valeur(serie, image)) * (hauteur - 1)), 0, hauteur - 1);
                    int bas = yPrecedent < 0 ? y : Mathf.Min(y, yPrecedent);
                    int haut = yPrecedent < 0 ? y : Mathf.Max(y, yPrecedent);
                    for (int yy = bas; yy <= haut; yy++) pixels[yy * largeur + x] = couleur;
                    yPrecedent = y;
                }
            }
            texture.SetPixels32(pixels);
            texture.Apply();
            return texture;
        }
    }
}
