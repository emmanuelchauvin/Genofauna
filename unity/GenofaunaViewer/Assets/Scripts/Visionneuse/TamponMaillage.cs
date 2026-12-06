// Construction d'un maillage 2D coloré par sommet : disques, anneaux, traits,
// secteurs (cônes de vision). Tout le monde est dessiné dans un seul maillage,
// reconstruit à chaque image affichée : pas un GameObject par entité.
// L'ordre d'ajout est l'ordre de dessin (ce qui est ajouté après passe devant).

using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace Genofauna.Visionneuse
{
    public sealed class TamponMaillage
    {
        private readonly List<Vector3> sommets = new List<Vector3>(1 << 16);
        private readonly List<Color32> couleurs = new List<Color32>(1 << 16);
        private readonly List<int> indices = new List<int>(1 << 17);

        // Cosinus et sinus précalculés par nombre de segments.
        private readonly Dictionary<int, Vector2[]> cercles = new Dictionary<int, Vector2[]>();

        public int NombreSommets => sommets.Count;

        public void Vider()
        {
            sommets.Clear();
            couleurs.Clear();
            indices.Clear();
        }

        private Vector2[] Cercle(int segments)
        {
            if (!cercles.TryGetValue(segments, out Vector2[] points))
            {
                points = new Vector2[segments];
                for (int i = 0; i < segments; i++)
                {
                    float a = 2f * Mathf.PI * i / segments;
                    points[i] = new Vector2(Mathf.Cos(a), Mathf.Sin(a));
                }
                cercles[segments] = points;
            }
            return points;
        }

        /// <summary>Couleurs données en sRGB (comme dans un éditeur d'images). Le
        /// projet est en espace linéaire et le shader ne convertit pas les couleurs
        /// des sommets : on les convertit ici, sinon tout paraît délavé.</summary>
        private static Color32 Convertir(Color32 c)
        {
            return QualitySettings.activeColorSpace == ColorSpace.Linear ? (Color32)((Color)c).linear : c;
        }

        private int Sommet(Vector2 p, Color32 c)
        {
            sommets.Add(new Vector3(p.x, p.y, 0f));
            couleurs.Add(c);
            return sommets.Count - 1;
        }

        public void Triangle(Vector2 a, Vector2 b, Vector2 c, Color32 couleur)
        {
            couleur = Convertir(couleur);
            int i = Sommet(a, couleur);
            Sommet(b, couleur);
            Sommet(c, couleur);
            indices.Add(i);
            indices.Add(i + 1);
            indices.Add(i + 2);
        }

        /// <summary>Quadrilatère a-b-c-d (dans l'ordre du contour).</summary>
        public void Quad(Vector2 a, Vector2 b, Vector2 c, Vector2 d, Color32 couleur)
        {
            couleur = Convertir(couleur);
            int i = Sommet(a, couleur);
            Sommet(b, couleur);
            Sommet(c, couleur);
            Sommet(d, couleur);
            indices.Add(i); indices.Add(i + 1); indices.Add(i + 2);
            indices.Add(i); indices.Add(i + 2); indices.Add(i + 3);
        }

        public void Rectangle(Vector2 min, Vector2 max, Color32 couleur)
        {
            Quad(min, new Vector2(max.x, min.y), max, new Vector2(min.x, max.y), couleur);
        }

        /// <summary>Disque plein (éventail de triangles).</summary>
        public void Disque(Vector2 centre, float rayon, Color32 couleur, int segments)
        {
            couleur = Convertir(couleur);
            Vector2[] cercle = Cercle(segments);
            int c = Sommet(centre, couleur);
            for (int i = 0; i < segments; i++) Sommet(centre + cercle[i] * rayon, couleur);
            for (int i = 0; i < segments; i++)
            {
                indices.Add(c);
                indices.Add(c + 1 + i);
                indices.Add(c + 1 + (i + 1) % segments);
            }
        }

        /// <summary>Anneau entre rayon - épaisseur/2 et rayon + épaisseur/2.</summary>
        public void Anneau(Vector2 centre, float rayon, float epaisseur, Color32 couleur, int segments)
        {
            couleur = Convertir(couleur);
            Vector2[] cercle = Cercle(segments);
            float r1 = Mathf.Max(0f, rayon - epaisseur / 2f), r2 = rayon + epaisseur / 2f;
            int debut = sommets.Count;
            for (int i = 0; i < segments; i++)
            {
                Sommet(centre + cercle[i] * r1, couleur);
                Sommet(centre + cercle[i] * r2, couleur);
            }
            for (int i = 0; i < segments; i++)
            {
                int a = debut + 2 * i, b = debut + 2 * ((i + 1) % segments);
                indices.Add(a); indices.Add(a + 1); indices.Add(b + 1);
                indices.Add(a); indices.Add(b + 1); indices.Add(b);
            }
        }

        /// <summary>Trait épais de a à b.</summary>
        public void Trait(Vector2 a, Vector2 b, float epaisseur, Color32 couleur)
        {
            Vector2 d = b - a;
            float longueur = d.magnitude;
            if (longueur < 1e-6f) return;
            Vector2 n = new Vector2(-d.y, d.x) / longueur * (epaisseur / 2f);
            Quad(a + n, b + n, b - n, a - n, couleur);
        }

        /// <summary>Secteur de disque : centre, direction (radians), demi-angle, rayon.</summary>
        public void Secteur(Vector2 centre, float direction, float demiAngle, float rayon, Color32 couleur, int segments)
        {
            couleur = Convertir(couleur);
            int c = Sommet(centre, couleur);
            for (int i = 0; i <= segments; i++)
            {
                float a = direction - demiAngle + 2f * demiAngle * i / segments;
                Sommet(centre + new Vector2(Mathf.Cos(a), Mathf.Sin(a)) * rayon, couleur);
            }
            for (int i = 0; i < segments; i++)
            {
                indices.Add(c);
                indices.Add(c + 1 + i);
                indices.Add(c + 2 + i);
            }
        }

        /// <summary>Copie le contenu dans le maillage (index 32 bits : plus de 65 535 sommets possibles).</summary>
        public void Remplir(Mesh maillage)
        {
            maillage.Clear();
            maillage.indexFormat = IndexFormat.UInt32;
            maillage.SetVertices(sommets);
            maillage.SetColors(couleurs);
            maillage.SetIndices(indices, MeshTopology.Triangles, 0, false);
        }
    }
}
