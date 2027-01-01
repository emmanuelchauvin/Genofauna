// Carte planétaire Cubed Sphere à 96 parcelles (4 × 4 îlots par face × 6 faces).
//
// Seules les parcelles attribuées au joueur local (ici un domaine de 2 × 2 = 4 îlots
// au cœur du continent principal) sont simulées dans le cœur Rust (`0 %` CPU pour les
// 92 parcelles verrouillées, destinées à être distribuées aux autres joueurs ou à
// former les corridors océaniques et calottes polaires entre continents).

using UnityEngine;

namespace Genofauna.Planete3D
{
    public enum BiomeParcelle
    {
        Ocean,
        Savane,
        Foret,
        Aride,
        Polaire,
        Archipel
    }

    public struct InfoParcelle96
    {
        public int Id;            // 0..95
        public int Face;          // 0..5
        public int Gx;            // 0..3 (Ouest -> Est)
        public int Gy;            // 0..3 (Sud -> Nord)
        public BiomeParcelle Biome;
        public int RangIlotActif; // 0..3 si simulé localement, -1 si verrouillé
        public bool EstOcean;
        public bool AdjacenteActif;
        public string NomRegion;
        public string Statut;
    }

    public static class CartePlanete96
    {
        public const int GrilleParFace = 4;
        public const int ParcellesParFace = GrilleParFace * GrilleParFace; // 16
        public const int TotalParcelles = 6 * ParcellesParFace;            // 96
        public const float HauteurBordActif = 1.80f;

        private static readonly string[] NomsFaces =
        {
            "Continent Central",
            "Terres d'Émeraude",
            "Océan Pacifika",
            "Continent des Dunes",
            "Calotte Arctique",
            "Calotte Antarctique"
        };

        /// <summary>
        /// Coordonnées `(face, gx, gy)` des 4 îlots simulés localement (`rang 0..3`),
        /// correspondant exactement à la topologie 2×2 :
        /// 0 = savane (SO), 1 = foret (SE), 2 = polaire (NO), 3 = aride (NE).
        /// </summary>
        public static void CoordonneesIlotActif(int rang, out int face, out int gx, out int gy)
        {
            face = 0;
            switch (rang)
            {
                case 0: gx = 1; gy = 1; break; // savane
                case 1: gx = 2; gy = 1; break; // foret
                case 2: gx = 1; gy = 2; break; // polaire
                default: gx = 2; gy = 2; break; // aride
            }
        }

        public static InfoParcelle96[] ConstruireCarte()
        {
            var carte = new InfoParcelle96[TotalParcelles];
            for (int face = 0; face < 6; face++)
            {
                for (int gy = 0; gy < GrilleParFace; gy++)
                {
                    for (int gx = 0; gx < GrilleParFace; gx++)
                    {
                        int id = face * ParcellesParFace + gy * GrilleParFace + gx;
                        int rangActif = RangActifPour(face, gx, gy);
                        BiomeParcelle biome = DeterminerBiome(face, gx, gy, rangActif);
                        bool ocean = biome == BiomeParcelle.Ocean;
                        bool adjacente = face == 0 && rangActif < 0
                            && ((gx == 0 || gx == 3) && (gy == 1 || gy == 2)
                                || (gy == 0 || gy == 3) && (gx == 1 || gx == 2));

                        string statut;
                        if (rangActif >= 0)
                            statut = "Actif (simulé localement — votre domaine)";
                        else if (ocean)
                            statut = "Océan ouvert (non simulé — corridor marin & aérien)";
                        else if (adjacente)
                            statut = "Verrouillé · Frontière directe (prêt pour un joueur voisin)";
                        else
                            statut = "Verrouillé · Disponible (à distribuer à un joueur)";

                        carte[id] = new InfoParcelle96
                        {
                            Id = id,
                            Face = face,
                            Gx = gx,
                            Gy = gy,
                            Biome = biome,
                            RangIlotActif = rangActif,
                            EstOcean = ocean,
                            AdjacenteActif = adjacente,
                            NomRegion = $"{NomsFaces[face]} ({(char)('A' + gx)}{gy + 1})",
                            Statut = statut
                        };
                    }
                }
            }
            return carte;
        }

        public static string NomBiome(BiomeParcelle b)
        {
            switch (b)
            {
                case BiomeParcelle.Ocean: return "Océan profond";
                case BiomeParcelle.Savane: return "Savane & lacs";
                case BiomeParcelle.Foret: return "Forêt & rivières";
                case BiomeParcelle.Aride: return "Désert & oasis";
                case BiomeParcelle.Polaire: return "Toundra & monts polaires";
                default: return "Archipel volcanique";
            }
        }

        private static int RangActifPour(int face, int gx, int gy)
        {
            if (face != 0) return -1;
            if (gx == 1 && gy == 1) return 0; // savane
            if (gx == 2 && gy == 1) return 1; // foret
            if (gx == 1 && gy == 2) return 2; // polaire
            if (gx == 2 && gy == 2) return 3; // aride
            return -1;
        }

        private static BiomeParcelle DeterminerBiome(int face, int gx, int gy, int rangActif)
        {
            if (rangActif == 0) return BiomeParcelle.Savane;
            if (rangActif == 1) return BiomeParcelle.Foret;
            if (rangActif == 2) return BiomeParcelle.Polaire;
            if (rangActif == 3) return BiomeParcelle.Aride;

            switch (face)
            {
                case 0: // Continent principal (entouré de côtes & détroits)
                    if ((gx == 0 && gy == 0) || (gx == 3 && gy == 0) || (gx == 3 && gy == 3))
                        return BiomeParcelle.Ocean;
                    if (gy == 3) return BiomeParcelle.Polaire;
                    if (gx == 0) return BiomeParcelle.Savane;
                    if (gx == 3) return BiomeParcelle.Aride;
                    return gx == 1 ? BiomeParcelle.Savane : BiomeParcelle.Foret;

                case 1: // Terres d'Émeraude (-X) : grand continent forestier + mer au sud/est
                    if (gy == 0 && gx >= 2) return BiomeParcelle.Ocean;
                    if (gx == 3 && gy <= 2) return BiomeParcelle.Ocean;
                    if (gy == 3 && gx == 0) return BiomeParcelle.Polaire;
                    if (gy == 3) return BiomeParcelle.Foret;
                    if (gx == 0 && gy == 0) return BiomeParcelle.Savane;
                    return (gx + gy) % 3 == 0 ? BiomeParcelle.Savane : BiomeParcelle.Foret;

                case 2: // Océan Pacifika (-Z) : vaste océan + 5 îles/archipels volcaniques
                    if ((gx == 1 && gy == 1) || (gx == 2 && gy == 2) || (gx == 0 && gy == 2)
                        || (gx == 3 && gy == 1) || (gx == 1 && gy == 3))
                        return BiomeParcelle.Archipel;
                    return BiomeParcelle.Ocean;

                case 3: // Continent des Dunes (+X) : vaste continent aride/savane + mer à l'ouest
                    if (gx == 0 && (gy == 0 || gy == 1 || gy == 3)) return BiomeParcelle.Ocean;
                    if (gy == 0 && gx == 3) return BiomeParcelle.Ocean;
                    if (gy == 3 && gx >= 2) return BiomeParcelle.Savane;
                    if (gx == 3 && gy == 2) return BiomeParcelle.Foret;
                    return (gx == 1 && gy == 2) || (gx == 2 && gy == 1) || (gx == 2 && gy == 2)
                        ? BiomeParcelle.Aride
                        : BiomeParcelle.Savane;

                case 4: // Calotte Arctique (+Y, Pôle Nord)
                    if ((gx == 0 && gy == 3) || (gx == 3 && gy == 3) || (gx == 3 && gy == 0) || (gx == 0 && gy == 0))
                        return BiomeParcelle.Ocean;
                    return BiomeParcelle.Polaire;

                default: // Calotte Antarctique (-Y, Pôle Sud)
                    if (gx == 0 || gx == 3)
                    {
                        if (gy == 0 || gy == 3) return BiomeParcelle.Ocean;
                        if (gx == 3 && gy == 1) return BiomeParcelle.Ocean;
                        if (gx == 0 && gy == 2) return BiomeParcelle.Ocean;
                    }
                    return BiomeParcelle.Polaire;
            }
        }

        /// <summary>
        /// Poids de raccord `[0..1]` vers la bordure du domaine actif 2×2 sur la face 0
        /// (`1,0` sur toute arête/coin touchant `[1, 3] × [1, 3]`, puis fondu doux vers `0`
        /// à distance `0,45` parcelle).
        /// </summary>
        public static float PoidsBordDomaineActif(int face, float fx, float fy)
        {
            if (face != 0) return 0f;
            float dx = fx < 1f ? (1f - fx) : (fx > 3f ? (fx - 3f) : 0f);
            float dy = fy < 1f ? (1f - fy) : (fy > 3f ? (fy - 3f) : 0f);
            float dist = Mathf.Sqrt(dx * dx + dy * dy);
            return 1f - SmoothStep01(dist / 0.45f);
        }

        /// <summary>
        /// Altitude procédurale continue en coordonnées sphériques normalisées pour les
        /// 92 parcelles verrouillées (0 % simulation Rust) : mélange bilinéaire lissé
        /// entre les 4 centres de parcelles voisins et raccord exact sur la bordure du
        /// domaine actif (aucune marche entre biomes, côtes ou faces du cube).
        /// </summary>
        public static float AltitudeParcelleVerrouillee(in InfoParcelle96 p, float u01, float v01)
        {
            return AltitudeParcelleVerrouillee(in p, u01, v01, HauteurBordActif);
        }

        public static float AltitudeParcelleVerrouillee(in InfoParcelle96 p, float u01, float v01, float altBordActif)
        {
            u01 = Mathf.Clamp01(u01);
            v01 = Mathf.Clamp01(v01);

            float pas = 2f / GrilleParFace;
            float fx = p.Gx + u01;
            float fy = p.Gy + v01;
            float u = -1f + fx * pas;
            float v = -1f + fy * pas;
            Vector3 dir = DirectionCube(p.Face, u, v);

            float fbmMacro = FbmSpherique(dir * 3.8f + new Vector3(1.7f, -2.3f, 0.9f), 3);
            float fbmDetail = FbmSpherique(dir * 10.5f + new Vector3(-4.1f, 3.2f, 5.7f), 3);
            float fbmCrete = 1f - Mathf.Abs(FbmSpherique(dir * 7.2f + new Vector3(2.9f, 1.4f, -3.6f), 2) * 2f - 1f);

            // Interpolation bilinéaire lissée entre les 4 centres de parcelles entourant (fx, fy).
            float sx = fx - 0.5f;
            float sy = fy - 0.5f;
            int ix0 = Mathf.FloorToInt(sx);
            int iy0 = Mathf.FloorToInt(sy);
            float tx = SmoothStep01(sx - ix0);
            float ty = SmoothStep01(sy - iy0);

            float h00 = EvaluerCelluleAltitude(p.Face, ix0, iy0, p.Gx, p.Gy, u01, v01, fbmMacro, fbmDetail, fbmCrete);
            float h10 = EvaluerCelluleAltitude(p.Face, ix0 + 1, iy0, p.Gx, p.Gy, u01, v01, fbmMacro, fbmDetail, fbmCrete);
            float h01 = EvaluerCelluleAltitude(p.Face, ix0, iy0 + 1, p.Gx, p.Gy, u01, v01, fbmMacro, fbmDetail, fbmCrete);
            float h11 = EvaluerCelluleAltitude(p.Face, ix0 + 1, iy0 + 1, p.Gx, p.Gy, u01, v01, fbmMacro, fbmDetail, fbmCrete);
            float altCont = Mathf.Lerp(Mathf.Lerp(h00, h10, tx), Mathf.Lerp(h01, h11, tx), ty);

            float wDom = PoidsBordDomaineActif(p.Face, fx, fy);
            return Mathf.Lerp(altCont, altBordActif, wDom);
        }

        private static float EvaluerCelluleAltitude(
            int face, int ix, int iy, int gxCourant, int gyCourant,
            float u01Courant, float v01Courant,
            float fbmMacro, float fbmDetail, float fbmCrete)
        {
            BiomeParcelle biome = BiomeCellule(face, ix, iy);
            bool estParcelleCourante = (ix == gxCourant && iy == gyCourant);
            if (biome == BiomeParcelle.Archipel && !estParcelleCourante)
                return -2.2f;
            return EvaluerHauteurBiome(biome, fbmMacro, fbmDetail, fbmCrete, u01Courant, v01Courant);
        }

        private static float EvaluerHauteurBiome(
            BiomeParcelle biome, float fbmMacro, float fbmDetail, float fbmCrete,
            float u01Archipel, float v01Archipel)
        {
            switch (biome)
            {
                case BiomeParcelle.Ocean:
                    return Mathf.Clamp(-1.8f - fbmMacro * 3.0f - (1f - fbmDetail) * 1.1f, -6.0f, -1.2f);
                case BiomeParcelle.Archipel:
                {
                    float d = Vector2.Distance(new Vector2(u01Archipel, v01Archipel), new Vector2(0.5f, 0.5f));
                    float cone = Mathf.Clamp01(1f - (d - 0.08f) / 0.34f);
                    float masque = cone * cone * (3f - 2f * cone);
                    return -2.2f + masque * (9.5f + 7.5f * fbmCrete + 3.5f * fbmDetail);
                }
                case BiomeParcelle.Savane:
                    return 1.8f + fbmMacro * 4.8f + fbmDetail * 2.1f;
                case BiomeParcelle.Foret:
                    return 2.4f + fbmMacro * 6.8f + fbmDetail * 3.0f + fbmCrete * 1.6f;
                case BiomeParcelle.Aride:
                {
                    float rawMesa = fbmMacro * 0.72f + fbmDetail * 0.28f;
                    float mesa = Mathf.Floor(rawMesa * 4f) * 0.25f
                        + Mathf.SmoothStep(0.18f, 0.82f, Mathf.Repeat(rawMesa * 4f, 1f)) * 0.25f;
                    return 2.2f + mesa * 11.2f + fbmCrete * 1.8f;
                }
                case BiomeParcelle.Polaire:
                    return 2.0f + fbmMacro * 8.5f + fbmCrete * fbmCrete * 8.2f + fbmDetail * 2.4f;
                default:
                    return 2.0f + fbmMacro * 5.0f + fbmDetail * 2.0f;
            }
        }

        private static BiomeParcelle BiomeCellule(int face, int ix, int iy)
        {
            if (ix >= 0 && ix < GrilleParFace && iy >= 0 && iy < GrilleParFace)
                return DeterminerBiome(face, ix, iy, RangActifPour(face, ix, iy));

            float pas = 2f / GrilleParFace;
            float uC = -1f + (ix + 0.5f) * pas;
            float vC = -1f + (iy + 0.5f) * pas;
            Vector3 dir = DirectionCube(face, uC, vC);
            DirectionVersCube(dir, out int nFace, out float nu, out float nv);
            int nGx = Mathf.Clamp(Mathf.FloorToInt((nu + 1f) * 0.5f * GrilleParFace), 0, GrilleParFace - 1);
            int nGy = Mathf.Clamp(Mathf.FloorToInt((nv + 1f) * 0.5f * GrilleParFace), 0, GrilleParFace - 1);
            return DeterminerBiome(nFace, nGx, nGy, RangActifPour(nFace, nGx, nGy));
        }

        private static void DirectionVersCube(Vector3 dir, out int face, out float u, out float v)
        {
            float ax = Mathf.Abs(dir.x), ay = Mathf.Abs(dir.y), az = Mathf.Abs(dir.z);
            if (az >= ax && az >= ay)
            {
                if (dir.z >= 0f) { face = 0; u = -dir.x / az; v = dir.y / az; }
                else { face = 2; u = dir.x / az; v = dir.y / az; }
            }
            else if (ax >= ay)
            {
                if (dir.x < 0f) { face = 1; u = -dir.z / ax; v = dir.y / ax; }
                else { face = 3; u = dir.z / ax; v = dir.y / ax; }
            }
            else
            {
                if (dir.y >= 0f) { face = 4; u = -dir.x / ay; v = -dir.z / ay; }
                else { face = 5; u = -dir.x / ay; v = dir.z / ay; }
            }
        }

        private static float SmoothStep01(float t)
        {
            t = Mathf.Clamp01(t);
            return t * t * (3f - 2f * t);
        }

        private static Vector3 DirectionCube(int face, float u, float v)
        {
            Vector3 p;
            switch (face)
            {
                case 0: p = new Vector3(-u, v, 1f); break;
                case 1: p = new Vector3(-1f, v, -u); break;
                case 2: p = new Vector3(u, v, -1f); break;
                case 3: p = new Vector3(1f, v, u); break;
                case 4: p = new Vector3(-u, 1f, -v); break;
                default: p = new Vector3(-u, -1f, v); break;
            }
            float m = p.magnitude;
            return m > 1e-5f ? p / m : Vector3.up;
        }

        private static float BruitSpherique3D(Vector3 p)
        {
            int ix = Mathf.FloorToInt(p.x);
            int iy = Mathf.FloorToInt(p.y);
            int iz = Mathf.FloorToInt(p.z);
            float fx = p.x - ix;
            float fy = p.y - iy;
            float fz = p.z - iz;
            float sx = fx * fx * (3f - 2f * fx);
            float sy = fy * fy * (3f - 2f * fy);
            float sz = fz * fz * (3f - 2f * fz);

            float c000 = Hash3(ix, iy, iz);
            float c100 = Hash3(ix + 1, iy, iz);
            float c010 = Hash3(ix, iy + 1, iz);
            float c110 = Hash3(ix + 1, iy + 1, iz);
            float c001 = Hash3(ix, iy, iz + 1);
            float c101 = Hash3(ix + 1, iy, iz + 1);
            float c011 = Hash3(ix, iy + 1, iz + 1);
            float c111 = Hash3(ix + 1, iy + 1, iz + 1);

            float x00 = Mathf.Lerp(c000, c100, sx);
            float x10 = Mathf.Lerp(c010, c110, sx);
            float x01 = Mathf.Lerp(c001, c101, sx);
            float x11 = Mathf.Lerp(c011, c111, sx);
            return Mathf.Lerp(Mathf.Lerp(x00, x10, sy), Mathf.Lerp(x01, x11, sy), sz);
        }

        private static float FbmSpherique(Vector3 p, int octaves)
        {
            float som = 0f, amp = 0.5f, norm = 0f;
            float freq = 1f;
            for (int i = 0; i < octaves; i++)
            {
                som += amp * BruitSpherique3D(p * freq);
                norm += amp;
                amp *= 0.5f;
                freq *= 2.07f;
            }
            return norm > 0f ? som / norm : 0.5f;
        }

        private static float Hash3(int x, int y, int z)
        {
            uint h = (uint)(x * 374761393 + y * 668265263 + z * 2147483647);
            h = (h ^ (h >> 13)) * 1274126177u;
            return ((h ^ (h >> 16)) & 0xFFFFu) / 65535f;
        }
    }
}
