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
        /// Altitude procédurale légère (en unités monde) pour les 92 parcelles verrouillées,
        /// afin que toute la planète présente un vrai relief 3D continu (0 % simulation Rust).
        /// </summary>
        public static float AltitudeParcelleVerrouillee(in InfoParcelle96 p, float u01, float v01)
        {
            if (p.EstOcean)
            {
                // Fond océanique sous le niveau 0.
                float ond = Mathf.Sin((p.Gx + u01) * 5.2f + p.Face * 1.7f) * Mathf.Cos((p.Gy + v01) * 4.8f);
                return -4.5f + ond * 1.4f;
            }

            float bordU = Mathf.Min(u01, 1f - u01);
            float bordV = Mathf.Min(v01, 1f - v01);
            float fondu = Mathf.Clamp01(Mathf.Min(bordU, bordV) / 0.14f);
            float s = fondu * fondu * (3f - 2f * fondu);

            float wx = (p.Gx + u01) * 2.1f + p.Face * 7.3f;
            float wy = (p.Gy + v01) * 2.1f + p.Face * 3.9f;
            float n1 = Mathf.Sin(wx * 2.4f + Mathf.Cos(wy * 1.9f)) * 0.5f + 0.5f;
            float n2 = Mathf.Cos(wx * 4.7f - wy * 3.8f) * 0.5f + 0.5f;
            float colline = n1 * 0.65f + n2 * 0.35f;

            if (p.Biome == BiomeParcelle.Archipel)
            {
                float d = Vector2.Distance(new Vector2(u01, v01), new Vector2(0.5f, 0.5f));
                float ile = Mathf.Clamp01(1f - (d - 0.16f) / 0.24f);
                float pic = ile * ile * (14f + 6f * n2);
                return -2.4f + pic;
            }

            float hMax = p.Biome == BiomeParcelle.Polaire ? 17f : (p.Biome == BiomeParcelle.Aride ? 13f : 9.5f);
            float hBrut = 1.6f + colline * hMax;
            return 1.8f + (hBrut - 1.8f) * s;
        }
    }
}
