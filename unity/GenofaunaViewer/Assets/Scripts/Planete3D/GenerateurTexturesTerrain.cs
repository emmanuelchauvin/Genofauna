// Générateur procédural déterministe de textures PBR haute définition (512 × 512,
// sans couture, avec mipmaps et filtrage anisotrope ×8) + normal maps Sobel pour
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
        private const int Taille = 512;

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

            // Fond de terre organique + mousses.
            for (int y = 0; y < Taille; y++)
            {
                float v = (float)y / Taille;
                for (int x = 0; x < Taille; x++)
                {
                    float u = (float)x / Taille;
                    float macro = FbmPer(u, v, 6, 4, 101u);
                    float fin = FbmPer(u, v, 24, 3, 203u);
                    float micro = HashPer(x, y, Taille, 307u);
                    float h = 0.25f * macro + 0.35f * fin + 0.12f * micro;
                    haut[y * Taille + x] = h;
                    // Albedo neutre centré autour de ~0.95 (multiplié par la teinte biome du terrain !).
                    float l = 0.72f + 0.32f * macro + 0.16f * (fin - 0.5f) + 0.08f * (micro - 0.5f);
                    float teinteChaude = (macro - 0.5f) * 0.12f;
                    col[y * Taille + x] = VersColor32(
                        l * (0.94f + teinteChaude),
                        l * (1.03f - teinteChaude * 0.3f),
                        l * (0.86f - teinteChaude * 0.4f));
                }
            }

            // Sème 14 000 brins d'herbe nets et orientés sans couture (bouclage torique).
            uint rng = 0x51A7_1234u;
            for (int b = 0; b < 14000; b++)
            {
                float bx = Hasard(ref rng) * Taille;
                float by = Hasard(ref rng) * Taille;
                float ang = Hasard(ref rng) * Mathf.PI * 2f;
                float len = 5f + Hasard(ref rng) * 11f;
                float courb = (Hasard(ref rng) - 0.5f) * 0.55f;
                float lum = 0.84f + Hasard(ref rng) * 0.38f;
                bool sec = Hasard(ref rng) < 0.22f;

                int pas = Mathf.CeilToInt(len);
                for (int s = 0; s <= pas; s++)
                {
                    float t = (float)s / pas;
                    float a = ang + courb * t;
                    int px = ((Mathf.RoundToInt(bx + Mathf.Cos(a) * (t * len)) % Taille) + Taille) % Taille;
                    int py = ((Mathf.RoundToInt(by + Mathf.Sin(a) * (t * len)) % Taille) + Taille) % Taille;
                    int idx = py * Taille + px;
                    float hBrin = 0.42f + 0.56f * t;
                    if (hBrin > haut[idx])
                    {
                        haut[idx] = hBrin;
                        float grad = Mathf.Lerp(0.68f, 1.18f, t) * lum;
                        if (sec)
                            col[idx] = VersColor32(grad * 1.12f, grad * 1.02f, grad * 0.78f);
                        else
                            col[idx] = VersColor32(grad * 0.88f, grad * 1.10f, grad * 0.78f);
                    }
                }
            }

            albedo = CreerTextureCouleur("TexHerbe512", col);
            normal = CreerNormalMap("NormHerbe512", haut, 3.8f);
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
                    float warp = FbmPer(u, v, 4, 3, 401u) * 0.28f;
                    // Rides de vent asymétriques sans couture (exactement 14 vagues par tuile).
                    float phase = (u * 14f + v * 3f + warp * 5.0f) * Mathf.PI * 2f;
                    float ride = Mathf.Sin(phase) * 0.5f + 0.5f;
                    ride = Mathf.Pow(ride, 0.75f); // crête plus vive, creux plus doux

                    float macro = FbmPer(u, v, 5, 3, 509u);
                    float grain = HashPer(x, y, Taille, 613u);
                    float caillou = HashPer(x / 2, y / 2, Taille / 2, 719u);
                    float picCaillou = caillou > 0.965f ? (caillou - 0.965f) * 18f : 0f;

                    float h = 0.56f * ride + 0.20f * macro + 0.14f * grain + picCaillou;
                    haut[y * Taille + x] = h;

                    float l = 0.84f + 0.22f * (ride - 0.5f) + 0.12f * (macro - 0.5f) + 0.14f * (grain - 0.5f);
                    if (picCaillou > 0.05f) l *= 0.78f;
                    col[y * Taille + x] = VersColor32(l * 1.04f, l * 0.98f, l * 0.88f);
                }
            }

            albedo = CreerTextureCouleur("TexSable512", col);
            normal = CreerNormalMap("NormSable512", haut, 3.4f);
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
                    float warpU = u + (FbmPer(u, v, 4, 3, 809u) - 0.5f) * 0.08f;
                    float warpV = v + (FbmPer(u, v, 4, 3, 907u) - 0.5f) * 0.08f;

                    // Plaques rocheuses fracturées (Worley f2 - f1) + strates sédimentaires.
                    WorleyPer(warpU, warpV, 8, 1013u, out float f1, out float f2);
                    float fissure = Mathf.Clamp01((f2 - f1) * 4.5f);
                    fissure = Mathf.SmoothStep(0f, 1f, fissure);

                    float strate = Mathf.Sin((warpV * 12f + FbmPer(u, v, 6, 3, 1103u) * 1.8f) * Mathf.PI * 2f) * 0.5f + 0.5f;
                    float detail = FbmPer(u, v, 16, 4, 1217u);
                    float grain = HashPer(x, y, Taille, 1301u);

                    float h = fissure * (0.45f + 0.30f * detail + 0.18f * strate) + 0.07f * grain;
                    haut[y * Taille + x] = h;

                    // Fissures sombres, arêtes plus claires (occlusion naturelle).
                    float l = Mathf.Lerp(0.46f, 1.08f, fissure) * (0.82f + 0.24f * strate + 0.18f * (detail - 0.5f) + 0.08f * (grain - 0.5f));
                    col[y * Taille + x] = VersColor32(l * 1.00f, l * 0.99f, l * 0.96f);
                }
            }

            albedo = CreerTextureCouleur("TexRoche512", col);
            normal = CreerNormalMap("NormRoche512", haut, 5.4f);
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
                    // Congères douces sculptées par le vent + cristaux étincelants.
                    float congere = FbmPer(u * 0.8f, v * 1.6f, 5, 4, 1409u);
                    float poudre = FbmPer(u, v, 20, 3, 1511u);
                    float cristal = HashPer(x, y, Taille, 1607u);
                    float eclat = cristal > 0.975f ? 0.18f : 0f;

                    float h = 0.62f * congere + 0.26f * poudre + 0.12f * cristal;
                    haut[y * Taille + x] = h;

                    float l = 0.88f + 0.16f * (congere - 0.5f) + 0.09f * (poudre - 0.5f) + eclat;
                    col[y * Taille + x] = VersColor32(l * 0.97f, l * 0.99f, Mathf.Min(1.2f, l * 1.03f));
                }
            }

            albedo = CreerTextureCouleur("TexNeige512", col);
            normal = CreerNormalMap("NormNeige512", haut, 2.4f);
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
                anisoLevel = 8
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
                anisoLevel = 8
            };
            tex.SetPixels32(pix);
            tex.Apply(true, true);
            return tex;
        }
    }
}
