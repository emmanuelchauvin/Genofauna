// Générateur procédural déterministe de textures PBR haute définition (1024 × 1024,
// sans couture, avec mipmaps et filtrage anisotrope ×16) + normal maps Sobel pour
// le rendu triplanaire du terrain : herbe, sable/dunes, roche fracturée et neige.

using UnityEngine;

namespace Genofauna.Planete3D
{
    public sealed class PackTexturesTerrain : System.IDisposable
    {
        public Texture2D HerbeAlbedo;
        public Texture2D HerbeNormal;
        public Texture2D SableAlbedo;
        public Texture2D SableNormal;
        public Texture2D RocheAlbedo;
        public Texture2D RocheNormal;
        public Texture2D NeigeAlbedo;
        public Texture2D NeigeNormal;

        public void AppliquerAuMateriau(Material mat)
        {
            if (mat == null) return;
            mat.SetTexture("_TexHerbe", HerbeAlbedo);
            mat.SetTexture("_NormHerbe", HerbeNormal);
            mat.SetTexture("_TexSable", SableAlbedo);
            mat.SetTexture("_NormSable", SableNormal);
            mat.SetTexture("_TexRoche", RocheAlbedo);
            mat.SetTexture("_NormRoche", RocheNormal);
            mat.SetTexture("_TexNeige", NeigeAlbedo);
            mat.SetTexture("_NormNeige", NeigeNormal);
        }

        public void Dispose()
        {
            Detruire(HerbeAlbedo); Detruire(HerbeNormal);
            Detruire(SableAlbedo); Detruire(SableNormal);
            Detruire(RocheAlbedo); Detruire(RocheNormal);
            Detruire(NeigeAlbedo); Detruire(NeigeNormal);
        }

        private static void Detruire(Object o)
        {
            if (o == null) return;
            if (Application.isPlaying) Object.Destroy(o);
            else Object.DestroyImmediate(o);
        }
    }

    public static class GenerateurTexturesTerrain
    {
        private const int Taille = 1024;

        public static PackTexturesTerrain ConstruirePack()
        {
            var pack = new PackTexturesTerrain();
            GenererHerbe(out pack.HerbeAlbedo, out pack.HerbeNormal);
            GenererSable(out pack.SableAlbedo, out pack.SableNormal);
            GenererRoche(out pack.RocheAlbedo, out pack.RocheNormal);
            GenererNeige(out pack.NeigeAlbedo, out pack.NeigeNormal);
            return pack;
        }

        // Bruit périodique sans couture dans [0 ; 1] sur période `per`.
        private static float HashPer(int ix, int iy, int per, uint graine)
        {
            int wx = ((ix % per) + per) % per;
            int wy = ((iy % per) + per) % per;
            uint h = (uint)(wx * 374761393 + wy * 668265263) ^ graine;
            h = (h ^ (h >> 13)) * 1274126177u;
            return ((h ^ (h >> 16)) & 0xFFFFu) / 65535f;
        }

        private static float BruitPer(float u, float v, int per, uint graine)
        {
            float fx = u * per;
            float fy = v * per;
            int ix = Mathf.FloorToInt(fx);
            int iy = Mathf.FloorToInt(fy);
            float tx = fx - ix;
            float ty = fy - iy;
            float sx = tx * tx * (3f - 2f * tx);
            float sy = ty * ty * (3f - 2f * ty);
            float a = HashPer(ix, iy, per, graine);
            float b = HashPer(ix + 1, iy, per, graine);
            float c = HashPer(ix, iy + 1, per, graine);
            float d = HashPer(ix + 1, iy + 1, per, graine);
            return Mathf.Lerp(Mathf.Lerp(a, b, sx), Mathf.Lerp(c, d, sx), sy);
        }

        private static float FbmPer(float u, float v, int basePer, int octaves, uint graine)
        {
            float tot = 0f, amp = 0.5f, norm = 0f;
            int per = basePer;
            for (int o = 0; o < octaves; o++)
            {
                tot += amp * BruitPer(u, v, per, graine + (uint)(o * 7919));
                norm += amp;
                amp *= 0.5f;
                per *= 2;
            }
            return tot / norm;
        }

        // Distance cellulaire Worley périodique (fissures de roche, galets, mottes).
        private static void WorleyPer(float u, float v, int per, uint graine, out float f1, out float f2)
        {
            float fx = u * per;
            float fy = v * per;
            int ix = Mathf.FloorToInt(fx);
            int iy = Mathf.FloorToInt(fy);
            f1 = 9f;
            f2 = 9f;
            for (int dy = -1; dy <= 1; dy++)
            {
                for (int dx = -1; dx <= 1; dx++)
                {
                    int cx = ix + dx;
                    int cy = iy + dy;
                    float px = cx + 0.12f + 0.76f * HashPer(cx, cy, per, graine);
                    float py = cy + 0.12f + 0.76f * HashPer(cx, cy, per, graine ^ 0x5A5Au);
                    float d = Mathf.Sqrt((px - fx) * (px - fx) + (py - fy) * (py - fy));
                    if (d < f1) { f2 = f1; f1 = d; }
                    else if (d < f2) { f2 = d; }
                }
            }
        }

        private static void GenererHerbe(out Texture2D albedo, out Texture2D normal)
        {
            var haut = new float[Taille * Taille];
            var col = new Color32[Taille * Taille];

            // Fond de terre organique riche + plaques de mousse fine + humus.
            for (int y = 0; y < Taille; y++)
            {
                float v = (float)y / Taille;
                for (int x = 0; x < Taille; x++)
                {
                    float u = (float)x / Taille;
                    float macro = FbmPer(u, v, 8, 4, 101u);
                    float fin = FbmPer(u, v, 32, 3, 203u);
                    float micro = HashPer(x, y, Taille, 307u);
                    float mousse = Mathf.SmoothStep(0.55f, 0.80f, FbmPer(u, v, 12, 3, 353u));
                    float h = 0.20f * macro + 0.34f * fin + 0.12f * micro + 0.14f * mousse;
                    haut[y * Taille + x] = h;

                    float l = 0.68f + 0.24f * macro + 0.14f * (fin - 0.5f) + 0.06f * (micro - 0.5f);
                    float teinteChaude = (macro - 0.5f) * 0.12f;
                    // Palette de prairie naturaliste (humus, mousse et olive douce, moins néon).
                    float rC = l * (0.96f + teinteChaude - mousse * 0.07f);
                    float gC = l * (0.99f - teinteChaude * 0.20f + mousse * 0.05f);
                    float bC = l * (0.82f - teinteChaude * 0.30f - mousse * 0.05f);
                    col[y * Taille + x] = VersColor32(rC, gC, bC);
                }
            }

            // Sème 46 000 brins d'herbe fins, courbés et effilés sans couture (bouclage torique).
            uint rng = 0x51A7_1234u;
            for (int b = 0; b < 46000; b++)
            {
                float bx = Hasard(ref rng) * Taille;
                float by = Hasard(ref rng) * Taille;
                float ang = Hasard(ref rng) * Mathf.PI * 2f;
                float len = 7f + Hasard(ref rng) * 18f;
                float courb = (Hasard(ref rng) - 0.5f) * 0.72f;
                float lum = 0.80f + Hasard(ref rng) * 0.36f;
                float tirType = Hasard(ref rng);
                bool sec = tirType < 0.28f;
                bool jeunePousse = tirType > 0.88f;

                int pas = Mathf.CeilToInt(len);
                for (int s = 0; s <= pas; s++)
                {
                    float t = (float)s / pas;
                    float a = ang + courb * t;
                    float fx = bx + Mathf.Cos(a) * (t * len);
                    float fy = by + Mathf.Sin(a) * (t * len);
                    int px = ((Mathf.RoundToInt(fx) % Taille) + Taille) % Taille;
                    int py = ((Mathf.RoundToInt(fy) % Taille) + Taille) % Taille;
                    int idx = py * Taille + px;
                    float hBrin = 0.38f + 0.54f * t;
                    if (hBrin > haut[idx])
                    {
                        haut[idx] = hBrin;
                        float grad = Mathf.Lerp(0.68f, 1.12f, t) * lum;
                        if (sec)
                            col[idx] = VersColor32(grad * 1.10f, grad * 0.99f, grad * 0.74f);
                        else if (jeunePousse)
                            col[idx] = VersColor32(grad * 0.94f, grad * 1.08f, grad * 0.74f);
                        else
                            col[idx] = VersColor32(grad * 0.88f, grad * 1.02f, grad * 0.76f);
                    }
                    // Base du brin légèrement plus épaisse (2 px) pour une densité organique réaliste.
                    if (t < 0.42f)
                    {
                        int px2 = (px + 1) % Taille;
                        int idx2 = py * Taille + px2;
                        float hLat = hBrin * 0.90f;
                        if (hLat > haut[idx2])
                        {
                            haut[idx2] = hLat;
                            float grad2 = Mathf.Lerp(0.62f, 0.98f, t) * lum;
                            col[idx2] = sec
                                ? VersColor32(grad2 * 1.05f, grad2 * 0.95f, grad2 * 0.72f)
                                : VersColor32(grad2 * 0.84f, grad2 * 0.98f, grad2 * 0.72f);
                        }
                    }
                }
            }

            // Micro-trèfles et touches florales subtiles dans la prairie.
            for (int f = 0; f < 1000; f++)
            {
                int cx = (int)(Hasard(ref rng) * Taille);
                int cy = (int)(Hasard(ref rng) * Taille);
                bool jaune = Hasard(ref rng) < 0.65f;
                Color32 cF = jaune ? VersColor32(1.04f, 0.99f, 0.72f) : VersColor32(0.98f, 0.96f, 0.90f);
                for (int dy = 0; dy <= 1; dy++)
                {
                    for (int dx = 0; dx <= 1; dx++)
                    {
                        int idx = ((cy + dy) % Taille) * Taille + ((cx + dx) % Taille);
                        haut[idx] = Mathf.Max(haut[idx], 0.92f);
                        col[idx] = cF;
                    }
                }
            }

            albedo = CreerTextureCouleur("TexHerbe1024", col);
            normal = CreerNormalMap("NormHerbe1024", haut, 3.4f);
        }

        private static void GenererSable(out Texture2D albedo, out Texture2D normal)
        {
            var haut = new float[Taille * Taille];
            var col = new Color32[Taille * Taille];

            for (int y = 0; y < Taille; y++)
            {
                float v = (float)y / Taille;
                for (int x = 0; x < Taille; x++)
                {
                    float u = (float)x / Taille;
                    float warp = FbmPer(u, v, 5, 4, 401u) * 0.34f;
                    // Rides de vent organiques douces + galets/graviers arrondis discrets (berges & plages).
                    float phase = (u * 14f + v * 3f + warp * 5.2f) * Mathf.PI * 2f;
                    float ride = Mathf.Pow(Mathf.Sin(phase) * 0.5f + 0.5f, 0.82f);
                    float sousRide = Mathf.Sin((u * 30f - v * 7f + warp * 6.5f) * Mathf.PI * 2f) * 0.5f + 0.5f;

                    WorleyPer(u, v, 24, 643u, out float g1, out _);
                    float masqueGalets = Mathf.SmoothStep(0.54f, 0.78f, FbmPer(u, v, 8, 3, 691u));
                    float galet = Mathf.SmoothStep(0.32f, 0.08f, g1) * masqueGalets;

                    float macro = FbmPer(u, v, 6, 4, 509u);
                    float grain = HashPer(x, y, Taille, 613u);
                    float scint = grain > 0.990f ? 0.07f : 0f;

                    float h = 0.38f * ride + 0.10f * sousRide + 0.20f * macro + 0.12f * grain + 0.28f * galet;
                    haut[y * Taille + x] = h;

                    float l = 0.86f + 0.16f * (ride - 0.5f) + 0.06f * (sousRide - 0.5f)
                        + 0.12f * (macro - 0.5f) + 0.10f * (grain - 0.5f) + scint;
                    float nuanceGalet = Mathf.Lerp(1.0f, 0.82f + 0.16f * HashPer(x / 8, y / 8, Taille / 8, 733u), galet);
                    l *= nuanceGalet;
                    col[y * Taille + x] = VersColor32(l * 1.02f, l * 0.97f, l * 0.88f);
                }
            }

            albedo = CreerTextureCouleur("TexSable1024", col);
            normal = CreerNormalMap("NormSable1024", haut, 3.0f);
        }

        private static void GenererRoche(out Texture2D albedo, out Texture2D normal)
        {
            var haut = new float[Taille * Taille];
            var col = new Color32[Taille * Taille];

            for (int y = 0; y < Taille; y++)
            {
                float v = (float)y / Taille;
                for (int x = 0; x < Taille; x++)
                {
                    float u = (float)x / Taille;
                    float warpU = u + (FbmPer(u, v, 5, 4, 809u) - 0.5f) * 0.085f;
                    float warpV = v + (FbmPer(u, v, 5, 4, 907u) - 0.5f) * 0.085f;

                    // Roche stratifiée sédimentaire/granitique naturelle (fissures douces sans craquelures noires).
                    WorleyPer(warpU, warpV, 9, 1013u, out float f1a, out float f2a);
                    float fissureMacro = Mathf.SmoothStep(0f, 1f, Mathf.Clamp01((f2a - f1a) * 3.6f));
                    WorleyPer(warpU, warpV, 20, 1061u, out float f1b, out float f2b);
                    float fissureMicro = Mathf.SmoothStep(0f, 1f, Mathf.Clamp01((f2b - f1b) * 4.2f));
                    float fissure = fissureMacro * (0.80f + 0.20f * fissureMicro);

                    float strate = Mathf.Sin((warpV * 14f + FbmPer(u, v, 8, 3, 1103u) * 2.4f) * Mathf.PI * 2f) * 0.5f + 0.5f;
                    float sousStrate = Mathf.Sin((warpV * 30f + FbmPer(u, v, 12, 3, 1151u) * 1.8f) * Mathf.PI * 2f) * 0.5f + 0.5f;
                    float detail = FbmPer(u, v, 24, 4, 1217u);
                    float grain = HashPer(x, y, Taille, 1301u);

                    float h = Mathf.Lerp(0.32f, 1.0f, fissure) * (0.36f + 0.28f * strate + 0.12f * sousStrate + 0.20f * detail) + 0.05f * grain;
                    haut[y * Taille + x] = h;

                    float l = Mathf.Lerp(0.68f, 1.06f, fissure)
                        * (0.82f + 0.20f * strate + 0.08f * sousStrate + 0.14f * (detail - 0.5f) + 0.06f * (grain - 0.5f));
                    // Nuances minérales ocre/ardoise subtiles le long des strates.
                    float nuance = (detail - 0.5f) * 0.07f + (strate - 0.5f) * 0.05f;
                    col[y * Taille + x] = VersColor32(l * (1.01f + nuance), l * 0.99f, l * (0.96f - nuance * 0.65f));
                }
            }

            albedo = CreerTextureCouleur("TexRoche1024", col);
            normal = CreerNormalMap("NormRoche1024", haut, 4.2f);
        }

        private static void GenererNeige(out Texture2D albedo, out Texture2D normal)
        {
            var haut = new float[Taille * Taille];
            var col = new Color32[Taille * Taille];

            for (int y = 0; y < Taille; y++)
            {
                float v = (float)y / Taille;
                for (int x = 0; x < Taille; x++)
                {
                    float u = (float)x / Taille;
                    // Sastrugi (congères sculptées par le vent) + poudreuse fine + cristaux diamant.
                    float congere = FbmPer(u * 0.8f, v * 1.8f, 6, 4, 1409u);
                    float poudre = FbmPer(u, v, 28, 3, 1511u);
                    float cristal = HashPer(x, y, Taille, 1607u);
                    float eclat = cristal > 0.992f ? 0.08f : 0f;

                    float h = 0.62f * congere + 0.28f * poudre + 0.10f * cristal;
                    haut[y * Taille + x] = h;

                    float l = 0.89f + 0.13f * (congere - 0.5f) + 0.07f * (poudre - 0.5f) + eclat;
                    col[y * Taille + x] = VersColor32(l * 0.97f, l * 0.99f, Mathf.Min(1.10f, l * 1.03f));
                }
            }

            albedo = CreerTextureCouleur("TexNeige1024", col);
            normal = CreerNormalMap("NormNeige1024", haut, 2.2f);
        }

        private static float Hasard(ref uint etat)
        {
            etat = etat * 1664525u + 1013904223u;
            return ((etat >> 8) & 0xFFFFFFu) / 16777216f;
        }

        private static Color32 VersColor32(float r, float g, float b)
        {
            return new Color32(
                (byte)Mathf.Clamp(Mathf.RoundToInt(r * 255f), 0, 255),
                (byte)Mathf.Clamp(Mathf.RoundToInt(g * 255f), 0, 255),
                (byte)Mathf.Clamp(Mathf.RoundToInt(b * 255f), 0, 255),
                255);
        }

        private static Texture2D CreerTextureCouleur(string nom, Color32[] pixels)
        {
            var tex = new Texture2D(Taille, Taille, TextureFormat.RGBA32, true, false)
            {
                name = nom,
                wrapMode = TextureWrapMode.Repeat,
                filterMode = FilterMode.Trilinear,
                anisoLevel = 16
            };
            tex.SetPixels32(pixels);
            tex.Apply(true, true);
            return tex;
        }

        private static Texture2D CreerNormalMap(string nom, float[] haut, float force)
        {
            var pix = new Color32[Taille * Taille];
            for (int y = 0; y < Taille; y++)
            {
                int ym = (y - 1 + Taille) % Taille;
                int yp = (y + 1) % Taille;
                for (int x = 0; x < Taille; x++)
                {
                    int xm = (x - 1 + Taille) % Taille;
                    int xp = (x + 1) % Taille;

                    // Filtre de Sobel 3×3 périodique pour des normales propres et nettes.
                    float tl = haut[ym * Taille + xm], t = haut[ym * Taille + x], tr = haut[ym * Taille + xp];
                    float l = haut[y * Taille + xm], r = haut[y * Taille + xp];
                    float bl = haut[yp * Taille + xm], b = haut[yp * Taille + x], br = haut[yp * Taille + xp];

                    float dx = (tr + 2f * r + br) - (tl + 2f * l + bl);
                    float dy = (bl + 2f * b + br) - (tl + 2f * t + tr);

                    Vector3 n = new Vector3(-dx * force, -dy * force, 1f).normalized;
                    pix[y * Taille + x] = new Color32(
                        (byte)Mathf.Clamp(Mathf.RoundToInt((n.x * 0.5f + 0.5f) * 255f), 0, 255),
                        (byte)Mathf.Clamp(Mathf.RoundToInt((n.y * 0.5f + 0.5f) * 255f), 0, 255),
                        (byte)Mathf.Clamp(Mathf.RoundToInt((n.z * 0.5f + 0.5f) * 255f), 0, 255),
                        255);
                }
            }

            var tex = new Texture2D(Taille, Taille, TextureFormat.RGBA32, true, true)
            {
                name = nom,
                wrapMode = TextureWrapMode.Repeat,
                filterMode = FilterMode.Trilinear,
                anisoLevel = 16
            };
            tex.SetPixels32(pix);
            tex.Apply(true, true);
            return tex;
        }
    }
}
