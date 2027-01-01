// Bibliothèque procédurale de maillages botaniques texturés PBR + roches/glace
// pour le GPU Instancing (`Graphics.DrawMeshInstanced`) avec LOD0 / LOD1 (Étapes
// 19bis-b et 19bis-b+).
//
// - Arbres (chênes, acacias, sapins, palmiers) : tronc/branches (UV cylindriques
//   écorce PBR) + grappes de cartes botaniques *alpha-cutout* (atlas CC0 Poly Haven).
// - Herbes, roseaux, fougères, buissons : cartes botaniques courbées/croisées en étoile.
// - Sur les matériaux `Genofauna/FlorePBR` : `uv0` = coordonnées texture [0..1],
//   `color.a` = poids de vent ancré à la racine (0.0 au sol -> 1.0 aux cimes).
// - Les roches/glaces/cactus conservent le shader `Genofauna/Monde3D`.

using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace Genofauna.Planete3D
{
    public enum CategorieMateriauFlore
    {
        Ecorce = 0,
        Feuilles = 1,
        Conifere = 2,
        Fougere = 3,
        HerbeSavane = 4,
        HerbeVerte = 5,
        RocheGlace = 6,
    }

    public enum TypeDecorInstancie
    {
        HerbeSavaneA = 0,
        HerbeSavaneB = 1,
        RoseauxChauds = 2,
        RoseauxFrais = 3,
        FougereA = 4,
        FougereB = 5,
        BuissonSavane = 6,
        BuissonForet = 7,
        BuissonTropical = 8,
        BuissonAride = 9,
        AcaciaA = 10,
        AcaciaB = 11,
        CheneA = 12,
        CheneB = 13,
        SapinA = 14,
        SapinB = 15,
        SapinEnneige = 16,
        PalmierA = 17,
        PalmierB = 18,
        Cactus = 19,
        RocherA = 20,
        RocherB = 21,
        Termitiere = 22,
        Banquise = 23,
        Iceberg = 24,
        CreteGlace = 25,
        Baobab = 26,
        ArbreDragonnier = 27,
        Bouleau = 28,
        ErableAutomne = 29,
        SaulePleureur = 30,
        Cypres = 31,
        PinTordu = 32,
        BanyanExotique = 33,
        FougereGeante = 34,
        Yucca = 35,
        CactusCierge = 36,
        BuissonFleuri = 37,
    }

    public enum TypePlanteGranuleInstanciee
    {
        HerbeSavane = 0,
        FougereForet = 1,
        MousseArctique = 2,
        AgaveDesert = 3,
        FougereTropicale = 4,
        ArbusteBaiesOr = 5,
        ArbusteBaiesPourpre = 6,
        ArbusteBaiesCyan = 7,
        ChampignonOr = 8,
        ChampignonPourpre = 9,
        ChampignonCyan = 10,
        CactusFleuriOr = 11,
        CactusFleuriPourpre = 12,
        CactusFleuriCyan = 13,
        BaiesPolairesOr = 14,
        BaiesPolairesPourpre = 15,
        BaiesPolairesCyan = 16,
        FleurTropicaleOr = 17,
        FleurTropicalePourpre = 18,
        FleurTropicaleCyan = 19,
        Nenuphar = 20,
        AlgueKelp = 21,
    }

    public sealed class BibliothequeMaillagesFlore3D : IDisposable
    {
        public const int NombreDecors = 38;
        public const int NombreGranules = 22;
        public const float MatIdFloreInstanciee = 0.45f;
        public const float MatIdRochePbr = 0.0f;
        public const float MatIdGlace = 1.0f;

        private readonly Mesh[] decorsCompat = new Mesh[NombreDecors];
        private readonly Mesh[] troncsLod0 = new Mesh[NombreDecors];
        private readonly Mesh[] feuillagesLod0 = new Mesh[NombreDecors];
        private readonly Mesh[] feuillagesLod1 = new Mesh[NombreDecors];
        private readonly Mesh[] granules = new Mesh[NombreGranules];

        private readonly List<Vector3> som = new List<Vector3>(2048);
        private readonly List<Vector3> nor = new List<Vector3>(2048);
        private readonly List<Color> col = new List<Color>(2048);
        private readonly List<Vector2> uv = new List<Vector2>(2048);
        private readonly List<int> idx = new List<int>(4096);

        public static bool EstArbre(TypeDecorInstancie type)
        {
            switch (type)
            {
                case TypeDecorInstancie.AcaciaA:
                case TypeDecorInstancie.AcaciaB:
                case TypeDecorInstancie.CheneA:
                case TypeDecorInstancie.CheneB:
                case TypeDecorInstancie.SapinA:
                case TypeDecorInstancie.SapinB:
                case TypeDecorInstancie.SapinEnneige:
                case TypeDecorInstancie.PalmierA:
                case TypeDecorInstancie.PalmierB:
                case TypeDecorInstancie.Baobab:
                case TypeDecorInstancie.ArbreDragonnier:
                case TypeDecorInstancie.Bouleau:
                case TypeDecorInstancie.ErableAutomne:
                case TypeDecorInstancie.SaulePleureur:
                case TypeDecorInstancie.Cypres:
                case TypeDecorInstancie.PinTordu:
                case TypeDecorInstancie.BanyanExotique:
                case TypeDecorInstancie.FougereGeante:
                case TypeDecorInstancie.Yucca:
                    return true;
                default:
                    return false;
            }
        }

        public static bool EstFlore(TypeDecorInstancie type)
        {
            switch (type)
            {
                case TypeDecorInstancie.RocherA:
                case TypeDecorInstancie.RocherB:
                case TypeDecorInstancie.Termitiere:
                case TypeDecorInstancie.Banquise:
                case TypeDecorInstancie.Iceberg:
                case TypeDecorInstancie.CreteGlace:
                    return false;
                default:
                    return true;
            }
        }

        public static CategorieMateriauFlore ObtenirCategorieDecor(TypeDecorInstancie type)
        {
            switch (type)
            {
                case TypeDecorInstancie.HerbeSavaneA:
                case TypeDecorInstancie.HerbeSavaneB:
                case TypeDecorInstancie.RoseauxChauds:
                case TypeDecorInstancie.Yucca:
                    return CategorieMateriauFlore.HerbeSavane;
                case TypeDecorInstancie.RoseauxFrais:
                    return CategorieMateriauFlore.HerbeVerte;
                case TypeDecorInstancie.FougereA:
                case TypeDecorInstancie.FougereB:
                case TypeDecorInstancie.PalmierA:
                case TypeDecorInstancie.PalmierB:
                case TypeDecorInstancie.ArbreDragonnier:
                case TypeDecorInstancie.FougereGeante:
                    return CategorieMateriauFlore.Fougere;
                case TypeDecorInstancie.SapinA:
                case TypeDecorInstancie.SapinB:
                case TypeDecorInstancie.SapinEnneige:
                case TypeDecorInstancie.Cypres:
                case TypeDecorInstancie.PinTordu:
                    return CategorieMateriauFlore.Conifere;
                case TypeDecorInstancie.BuissonSavane:
                case TypeDecorInstancie.BuissonForet:
                case TypeDecorInstancie.BuissonTropical:
                case TypeDecorInstancie.BuissonAride:
                case TypeDecorInstancie.BuissonFleuri:
                case TypeDecorInstancie.AcaciaA:
                case TypeDecorInstancie.AcaciaB:
                case TypeDecorInstancie.CheneA:
                case TypeDecorInstancie.CheneB:
                case TypeDecorInstancie.Baobab:
                case TypeDecorInstancie.Bouleau:
                case TypeDecorInstancie.ErableAutomne:
                case TypeDecorInstancie.SaulePleureur:
                case TypeDecorInstancie.BanyanExotique:
                    return CategorieMateriauFlore.Feuilles;
                default:
                    return CategorieMateriauFlore.RocheGlace;
            }
        }

        /// <summary>
        /// Renvoie le couple (tronc écorce PBR, feuillage alpha-cutout) en LOD0 ou LOD1.
        /// Pour un élément sans tronc (herbe, buisson, rocher), `meshTronc` vaut null.
        /// </summary>
        public void ObtenirDecorParties(
            TypeDecorInstancie type, bool lodLoin,
            out Mesh meshTronc, out Mesh meshFeuillage, out CategorieMateriauFlore catFeuillage)
        {
            int i = (int)type;
            catFeuillage = ObtenirCategorieDecor(type);
            if (i < 0 || i >= NombreDecors)
            {
                meshTronc = null;
                meshFeuillage = null;
                return;
            }

            if (EstArbre(type))
            {
                if (troncsLod0[i] == null) ConstruireArbreParties(type, i);
                meshTronc = troncsLod0[i];
                meshFeuillage = lodLoin ? feuillagesLod1[i] : feuillagesLod0[i];
            }
            else if (catFeuillage != CategorieMateriauFlore.RocheGlace)
            {
                if (feuillagesLod0[i] == null) ConstruirePlanteCarteParties(type, i);
                meshTronc = null;
                meshFeuillage = lodLoin ? feuillagesLod1[i] : feuillagesLod0[i];
            }
            else
            {
                meshTronc = null;
                meshFeuillage = ObtenirDecor(type);
            }
        }

        /// <summary>
        /// Rétrocompatibilité (`TestsTerrainFlore19BisB`) : retourne un maillage non vide
        /// avec racines ancrées (`uv.x <= 0.05` à `y <= 0.05` pour la flore).
        /// </summary>
        public Mesh ObtenirDecor(TypeDecorInstancie type)
        {
            int i = (int)type;
            if (i < 0 || i >= NombreDecors) return null;
            if (decorsCompat[i] == null)
                decorsCompat[i] = ConstruireDecorCompat(type);
            return decorsCompat[i];
        }

        public Mesh ObtenirGranule(TypePlanteGranuleInstanciee type)
        {
            int i = (int)type;
            if (i < 0 || i >= NombreGranules) return null;
            if (granules[i] == null)
                granules[i] = ConstruireGranule(type);
            return granules[i];
        }

        public static bool EstBasseVegetation(TypeDecorInstancie type)
        {
            switch (type)
            {
                case TypeDecorInstancie.HerbeSavaneA:
                case TypeDecorInstancie.HerbeSavaneB:
                case TypeDecorInstancie.RoseauxChauds:
                case TypeDecorInstancie.RoseauxFrais:
                case TypeDecorInstancie.FougereA:
                case TypeDecorInstancie.FougereB:
                    return true;
                default:
                    return false;
            }
        }

        public static bool EstBuissonOuCactus(TypeDecorInstancie type)
        {
            switch (type)
            {
                case TypeDecorInstancie.BuissonSavane:
                case TypeDecorInstancie.BuissonForet:
                case TypeDecorInstancie.BuissonTropical:
                case TypeDecorInstancie.BuissonAride:
                case TypeDecorInstancie.BuissonFleuri:
                case TypeDecorInstancie.Cactus:
                case TypeDecorInstancie.CactusCierge:
                case TypeDecorInstancie.CreteGlace:
                    return true;
                default:
                    return false;
            }
        }

        public static bool DoitProjeterOmbre(TypeDecorInstancie type, QualiteGraphique3D qualite)
        {
            if (qualite <= QualiteGraphique3D.Bas) return false;
            if (EstBasseVegetation(type) || type == TypeDecorInstancie.Banquise)
                return qualite >= QualiteGraphique3D.Ultra;
            if (EstBuissonOuCactus(type))
                return qualite >= QualiteGraphique3D.Eleve;
            return qualite >= QualiteGraphique3D.Moyen;
        }

        public static TypePlanteGranuleInstanciee ChoisirTypeGranule(int biome, byte espece, bool estAlgue, bool estNenuphar, bool varianteAlt)
        {
            if (estAlgue) return estNenuphar ? TypePlanteGranuleInstanciee.Nenuphar : TypePlanteGranuleInstanciee.AlgueKelp;
            if (espece == 0)
            {
                switch (biome)
                {
                    case 1: return TypePlanteGranuleInstanciee.FougereForet;
                    case 2: return TypePlanteGranuleInstanciee.MousseArctique;
                    case 3: return TypePlanteGranuleInstanciee.AgaveDesert;
                    case 4: return TypePlanteGranuleInstanciee.FougereTropicale;
                    default: return TypePlanteGranuleInstanciee.HerbeSavane;
                }
            }

            int off = Mathf.Clamp(espece - 1, 0, 2);
            switch (biome)
            {
                case 3: return (TypePlanteGranuleInstanciee)((int)TypePlanteGranuleInstanciee.CactusFleuriOr + off);
                case 1:
                    if (espece >= 2 && varianteAlt)
                        return (TypePlanteGranuleInstanciee)((int)TypePlanteGranuleInstanciee.ChampignonOr + off);
                    return (TypePlanteGranuleInstanciee)((int)TypePlanteGranuleInstanciee.ArbusteBaiesOr + off);
                case 2: return (TypePlanteGranuleInstanciee)((int)TypePlanteGranuleInstanciee.BaiesPolairesOr + off);
                case 4: return (TypePlanteGranuleInstanciee)((int)TypePlanteGranuleInstanciee.FleurTropicaleOr + off);
                default: return (TypePlanteGranuleInstanciee)((int)TypePlanteGranuleInstanciee.ArbusteBaiesOr + off);
            }
        }

        public void Dispose()
        {
            DetruireTableau(decorsCompat);
            DetruireTableau(troncsLod0);
            DetruireTableau(feuillagesLod0);
            DetruireTableau(feuillagesLod1);
            DetruireTableau(granules);
        }

        private static void DetruireTableau(Mesh[] tab)
        {
            for (int i = 0; i < tab.Length; i++)
            {
                if (tab[i] == null) continue;
                if (Application.isPlaying) UnityEngine.Object.Destroy(tab[i]);
                else UnityEngine.Object.DestroyImmediate(tab[i]);
                tab[i] = null;
            }
        }

        private void Reinitialiser()
        {
            som.Clear(); nor.Clear(); col.Clear(); uv.Clear(); idx.Clear();
        }

        private Mesh CreerMeshBrut(string nom)
        {
            var mesh = new Mesh { name = nom };
            if (som.Count > 65000) mesh.indexFormat = IndexFormat.UInt32;
            mesh.SetVertices(som);
            mesh.SetNormals(nor);
            mesh.SetColors(col);
            mesh.SetUVs(0, uv);
            mesh.SetTriangles(idx, 0, true);
            mesh.RecalculateBounds();
            return mesh;
        }

        // -------------------------------------------------------------------
        // Arbres botaniques PBR (Tronc écorce + Cartes alpha-cutout LOD0/LOD1)
        // -------------------------------------------------------------------

        private void ConstruireArbreParties(TypeDecorInstancie type, int index)
        {
            float rot = ((int)type * 1.13f);
            switch (type)
            {
                case TypeDecorInstancie.CheneA:
                    ConstruireCheneBotanique(index, rot, 1.0f, 1.0f);
                    break;
                case TypeDecorInstancie.CheneB:
                    ConstruireCheneBotanique(index, rot + 0.9f, 0.90f, 1.15f);
                    break;
                case TypeDecorInstancie.AcaciaA:
                    ConstruireAcaciaBotanique(index, rot, 1.0f);
                    break;
                case TypeDecorInstancie.AcaciaB:
                    ConstruireAcaciaBotanique(index, rot + 1.2f, 0.92f);
                    break;
                case TypeDecorInstancie.SapinA:
                    ConstruireSapinBotanique(index, rot, 1.0f, false);
                    break;
                case TypeDecorInstancie.SapinB:
                    ConstruireSapinBotanique(index, rot + 0.8f, 0.88f, false);
                    break;
                case TypeDecorInstancie.SapinEnneige:
                    ConstruireSapinBotanique(index, rot + 0.4f, 1.0f, true);
                    break;
                case TypeDecorInstancie.PalmierA:
                    ConstruirePalmierBotanique(index, rot, 1.0f, 1.25f);
                    break;
                case TypeDecorInstancie.PalmierB:
                    ConstruirePalmierBotanique(index, rot + 1.1f, 0.92f, 1.70f);
                    break;
                case TypeDecorInstancie.Baobab:
                    ConstruireBaobabBotanique(index, rot + 0.5f, 1.0f);
                    break;
                case TypeDecorInstancie.ArbreDragonnier:
                    ConstruireDragonnierBotanique(index, rot + 1.4f, 1.0f);
                    break;
                case TypeDecorInstancie.Bouleau:
                    ConstruireBouleauBotanique(index, rot + 0.6f, 1.0f);
                    break;
                case TypeDecorInstancie.ErableAutomne:
                    ConstruireErableBotanique(index, rot + 1.9f, 1.0f);
                    break;
                case TypeDecorInstancie.SaulePleureur:
                    ConstruireSauleBotanique(index, rot + 0.3f, 1.0f);
                    break;
                case TypeDecorInstancie.Cypres:
                    ConstruireCypresBotanique(index, rot + 1.0f, 1.0f);
                    break;
                case TypeDecorInstancie.PinTordu:
                    ConstruirePinTorduBotanique(index, rot + 0.7f, 1.0f);
                    break;
                case TypeDecorInstancie.BanyanExotique:
                    ConstruireBanyanBotanique(index, rot + 1.3f, 1.0f);
                    break;
                case TypeDecorInstancie.FougereGeante:
                    ConstruireFougereGeanteBotanique(index, rot + 0.2f, 1.0f);
                    break;
                default:
                    ConstruireYuccaBotanique(index, rot + 0.8f, 1.0f);
                    break;
            }
        }

        private void ConstruireCheneBotanique(int index, float rot, float s, float ampleur)
        {
            // Tronc organique courbé + racines + 4 branches maîtresses.
            Reinitialiser();
            var pointsCime = new List<Vector3>(8);
            Vector3 p0 = Vector3.zero;
            Vector3 p1 = new Vector3(Mathf.Cos(rot) * 0.14f, 1.6f, Mathf.Sin(rot) * 0.14f) * s;
            Vector3 p2 = new Vector3(-Mathf.Sin(rot) * 0.12f, 3.3f, Mathf.Cos(rot) * 0.12f) * s;
            AjouterBrancheUv(p0, p1, 0.56f * s, 0.36f * s, 7, 6.5f * s, 1.2f);
            AjouterBrancheUv(p1, p2, 0.36f * s, 0.25f * s, 7, 6.5f * s, 1.0f);
            for (int r = 0; r < 4; r++)
            {
                float a = rot + r * (Mathf.PI * 0.5f) + 0.25f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterBrancheUv(Vector3.up * (0.65f * s), d * (1.05f * s) - Vector3.up * (0.15f * s), 0.22f * s, 0.09f * s, 5, 6.5f * s, 0.6f);
            }
            pointsCime.Add(p2 + Vector3.up * (2.6f * s));
            for (int b = 0; b < 4; b++)
            {
                float a = rot + b * (Mathf.PI * 0.5f) + 0.35f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 mid = p2 + d * (1.45f * s * ampleur) + Vector3.up * ((1.15f + 0.25f * (b % 2)) * s);
                Vector3 bout = mid + d * (1.05f * s * ampleur) + Vector3.up * (0.85f * s);
                AjouterBrancheUv(p2 - Vector3.up * (0.25f * s), mid, 0.20f * s, 0.12f * s, 5, 6.5f * s, 0.8f);
                AjouterBrancheUv(mid, bout, 0.12f * s, 0.06f * s, 4, 6.5f * s, 0.6f);
                pointsCime.Add(bout);
                pointsCime.Add(Vector3.Lerp(mid, bout, 0.6f) + Vector3.up * (0.6f * s));
            }
            troncsLod0[index] = CreerMeshBrut($"Tronc_Chene_{index}");

            Color cOmbre = new Color(0.70f, 0.80f, 0.64f);
            Color cClair = new Color(0.94f, 1.02f, 0.84f);
            feuillagesLod0[index] = ConstruireHouppierCartes(pointsCime, 2.35f * s * ampleur, 8, 7.6f * s, cOmbre, cClair, rot, $"Feuil_Chene_{index}_L0");
            feuillagesLod1[index] = ConstruireHouppierCartes(pointsCime, 2.65f * s * ampleur, 3, 7.6f * s, cOmbre, cClair, rot, $"Feuil_Chene_{index}_L1");
        }

        private void ConstruireAcaciaBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            var pointsCime = new List<Vector3>(6);
            Vector3 penche = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 pMid = Vector3.up * (1.8f * s) + penche * (0.28f * s);
            Vector3 fourche = Vector3.up * (3.4f * s) + penche * (0.62f * s);
            AjouterBrancheUv(Vector3.zero, pMid, 0.38f * s, 0.26f * s, 6, 6.5f * s, 1.1f);
            AjouterBrancheUv(pMid, fourche, 0.26f * s, 0.19f * s, 6, 6.5f * s, 1.0f);
            for (int b = 0; b < 4; b++)
            {
                float a = rot + b * (Mathf.PI * 0.5f) + 0.22f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 cime = fourche + d * ((2.15f + 0.35f * (b % 2)) * s) + Vector3.up * ((1.55f + 0.30f * ((b + 1) % 2)) * s);
                AjouterBrancheUv(fourche - Vector3.up * (0.12f * s), cime, 0.15f * s, 0.06f * s, 5, 6.5f * s, 0.8f);
                pointsCime.Add(cime);
            }
            pointsCime.Add(fourche + Vector3.up * (2.25f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_Acacia_{index}");

            Color cOmbre = new Color(0.78f, 0.82f, 0.56f);
            Color cClair = new Color(1.04f, 1.02f, 0.74f);
            feuillagesLod0[index] = ConstruirePlateauCartes(pointsCime, 2.75f * s, 0.78f * s, 8, 6.4f * s, cOmbre, cClair, rot, $"Feuil_Acacia_{index}_L0");
            feuillagesLod1[index] = ConstruirePlateauCartes(pointsCime, 3.05f * s, 0.85f * s, 3, 6.4f * s, cOmbre, cClair, rot, $"Feuil_Acacia_{index}_L1");
        }

        private void ConstruireSapinBotanique(int index, float rot, float s, bool enneige)
        {
            Reinitialiser();
            Vector3 sommet = Vector3.up * (7.2f * s);
            AjouterBrancheUv(Vector3.zero, Vector3.up * (3.2f * s), 0.40f * s, 0.22f * s, 6, 7.6f * s, 1.2f);
            AjouterBrancheUv(Vector3.up * (3.2f * s), sommet, 0.22f * s, 0.05f * s, 5, 7.6f * s, 1.0f);
            for (int r = 0; r < 3; r++)
            {
                float a = rot + r * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterBrancheUv(Vector3.up * (0.45f * s), d * (0.85f * s) - Vector3.up * (0.10f * s), 0.16f * s, 0.07f * s, 4, 7.6f * s, 0.5f);
            }
            troncsLod0[index] = CreerMeshBrut($"Tronc_Sapin_{index}");

            Color cBas = enneige ? new Color(0.70f, 0.84f, 0.86f) : new Color(0.68f, 0.82f, 0.68f);
            Color cHaut = enneige ? new Color(1.08f, 1.14f, 1.20f) : new Color(0.86f, 0.98f, 0.80f);
            feuillagesLod0[index] = ConstruireSapinCartes(s, rot, 7, 7, cBas, cHaut, enneige, $"Feuil_Sapin_{index}_L0");
            feuillagesLod1[index] = ConstruireSapinCartes(s, rot, 5, 4, cBas, cHaut, enneige, $"Feuil_Sapin_{index}_L1");
        }

        private void ConstruirePalmierBotanique(int index, float rot, float s, float flecheBase)
        {
            Reinitialiser();
            Vector3 penche = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            float hautTot = 5.6f * s;
            float fleche = flecheBase * s;
            Vector3 prev = Vector3.zero;
            Vector3 cime = Vector3.zero;
            const int segs = 5;
            for (int k = 1; k <= segs; k++)
            {
                float t = (float)k / segs;
                Vector3 cur = Vector3.up * (hautTot * t) + penche * (fleche * t * t);
                AjouterBrancheUv(prev, cur, Mathf.Lerp(0.36f * s, 0.16f * s, (k - 1f) / segs),
                    Mathf.Lerp(0.36f * s, 0.16f * s, t), 6, hautTot, 0.8f);
                prev = cur;
                cime = cur;
            }
            troncsLod0[index] = CreerMeshBrut($"Tronc_Palmier_{index}");

            Color cBase = new Color(0.60f, 0.78f, 0.52f);
            Color cTip = new Color(0.92f, 1.04f, 0.72f);
            feuillagesLod0[index] = ConstruirePalmesCartes(cime, s, rot, 11, hautTot, cBase, cTip, $"Feuil_Palmier_{index}_L0");
            feuillagesLod1[index] = ConstruirePalmesCartes(cime, s, rot, 6, hautTot, cBase, cTip, $"Feuil_Palmier_{index}_L1");
        }

        private void ConstruireBaobabBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceBaobab = new Color(1.22f, 1.08f, 0.96f);
            var pointsCime = new List<Vector3>(8);
            Vector3 p1 = new Vector3(Mathf.Cos(rot) * 0.08f, 1.6f, Mathf.Sin(rot) * 0.08f) * s;
            Vector3 p2 = new Vector3(-Mathf.Sin(rot) * 0.06f, 3.3f, Mathf.Cos(rot) * 0.06f) * s;
            Vector3 p3 = Vector3.up * (4.4f * s);
            AjouterBrancheUv(Vector3.zero, p1, 1.12f * s, 0.98f * s, 9, 6.8f * s, 1.0f, ecorceBaobab);
            AjouterBrancheUv(p1, p2, 0.98f * s, 0.80f * s, 8, 6.8f * s, 1.0f, ecorceBaobab);
            AjouterBrancheUv(p2, p3, 0.80f * s, 0.52f * s, 7, 6.8f * s, 0.8f, ecorceBaobab);
            for (int r = 0; r < 5; r++)
            {
                float a = rot + r * (Mathf.PI * 2f / 5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterBrancheUv(Vector3.up * (0.75f * s), d * (1.45f * s) - Vector3.up * (0.14f * s), 0.34f * s, 0.14f * s, 5, 6.8f * s, 0.6f, ecorceBaobab);
            }
            for (int b = 0; b < 5; b++)
            {
                float a = rot + b * (Mathf.PI * 2f / 5f) + 0.25f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 mid = p3 + d * (1.15f * s) + Vector3.up * (0.85f * s);
                Vector3 bout = mid + d * (1.25f * s) + Vector3.up * ((0.65f + 0.25f * (b % 2)) * s);
                AjouterBrancheUv(p3 - Vector3.up * (0.2f * s), mid, 0.28f * s, 0.16f * s, 5, 6.8f * s, 0.7f, ecorceBaobab);
                AjouterBrancheUv(mid, bout, 0.16f * s, 0.07f * s, 4, 6.8f * s, 0.5f, ecorceBaobab);
                pointsCime.Add(bout);
            }
            pointsCime.Add(p3 + Vector3.up * (1.85f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_Baobab_{index}");

            Color cOmbre = new Color(0.74f, 0.80f, 0.54f);
            Color cClair = new Color(1.00f, 0.98f, 0.72f);
            feuillagesLod0[index] = ConstruirePlateauCartes(pointsCime, 2.35f * s, 0.95f * s, 7, 7.2f * s, cOmbre, cClair, rot, $"Feuil_Baobab_{index}_L0");
            feuillagesLod1[index] = ConstruirePlateauCartes(pointsCime, 2.65f * s, 1.05f * s, 3, 7.2f * s, cOmbre, cClair, rot, $"Feuil_Baobab_{index}_L1");
        }

        private void ConstruireDragonnierBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceGres = new Color(1.18f, 1.00f, 0.84f);
            var pointsCime = new List<Vector3>(10);
            Vector3 pHaut = Vector3.up * (2.6f * s);
            AjouterBrancheUv(Vector3.zero, pHaut, 0.54f * s, 0.36f * s, 7, 6.2f * s, 1.1f, ecorceGres);
            for (int b = 0; b < 4; b++)
            {
                float a = rot + b * (Mathf.PI * 0.5f) + 0.18f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 coude = pHaut + d * (0.95f * s) + Vector3.up * (0.95f * s);
                AjouterBrancheUv(pHaut - Vector3.up * (0.12f * s), coude, 0.22f * s, 0.13f * s, 5, 6.2f * s, 0.7f, ecorceGres);
                for (int f = -1; f <= 1; f += 2)
                {
                    float af = a + f * 0.45f;
                    Vector3 df = new Vector3(Mathf.Cos(af), 0f, Mathf.Sin(af));
                    Vector3 bout = coude + df * (0.95f * s) + Vector3.up * (0.92f * s);
                    AjouterBrancheUv(coude, bout, 0.13f * s, 0.07f * s, 4, 6.2f * s, 0.6f, ecorceGres);
                    pointsCime.Add(bout);
                }
            }
            pointsCime.Add(pHaut + Vector3.up * (2.15f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_Dragonnier_{index}");

            Color cBase = new Color(0.68f, 0.82f, 0.58f);
            Color cTip = new Color(0.92f, 1.00f, 0.74f);
            feuillagesLod0[index] = ConstruireRosettesMultiple(pointsCime, 1.45f * s, 0.62f * s, 6, 5.8f * s, cBase, cTip, rot, $"Feuil_Dragonnier_{index}_L0");
            feuillagesLod1[index] = ConstruireRosettesMultiple(pointsCime, 1.60f * s, 0.68f * s, 3, 5.8f * s, cBase, cTip, rot, $"Feuil_Dragonnier_{index}_L1");
        }

        private void ConstruireBouleauBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceBouleau = new Color(1.55f, 1.52f, 1.46f);
            var pointsCime = new List<Vector3>(8);
            Vector3 p0 = Vector3.zero;
            Vector3 p1 = new Vector3(Mathf.Cos(rot) * 0.18f, 2.1f, Mathf.Sin(rot) * 0.18f) * s;
            Vector3 p2 = new Vector3(-Mathf.Sin(rot) * 0.22f, 4.4f, Mathf.Cos(rot) * 0.22f) * s;
            Vector3 p3 = p2 + new Vector3(Mathf.Cos(rot) * 0.10f, 2.0f, Mathf.Sin(rot) * 0.10f) * s;
            AjouterBrancheUv(p0, p1, 0.24f * s, 0.18f * s, 6, 7.6f * s, 1.4f, ecorceBouleau);
            AjouterBrancheUv(p1, p2, 0.18f * s, 0.12f * s, 6, 7.6f * s, 1.3f, ecorceBouleau);
            AjouterBrancheUv(p2, p3, 0.12f * s, 0.06f * s, 5, 7.6f * s, 1.1f, ecorceBouleau);
            for (int b = 0; b < 5; b++)
            {
                float t = 0.45f + b * 0.12f;
                Vector3 origB = Vector3.Lerp(p1, p3, t);
                float a = rot + b * 1.45f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 bout = origB + d * ((1.15f - t * 0.35f) * s) + Vector3.up * (0.95f * s);
                AjouterBrancheUv(origB, bout, 0.09f * s, 0.04f * s, 4, 7.6f * s, 0.7f, ecorceBouleau);
                pointsCime.Add(bout);
            }
            pointsCime.Add(p3 + Vector3.up * (0.65f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_Bouleau_{index}");

            Color cOmbre = new Color(0.86f, 0.94f, 0.56f);
            Color cClair = new Color(1.12f, 1.12f, 0.72f);
            feuillagesLod0[index] = ConstruireHouppierCartes(pointsCime, 1.65f * s, 7, 7.8f * s, cOmbre, cClair, rot, $"Feuil_Bouleau_{index}_L0");
            feuillagesLod1[index] = ConstruireHouppierCartes(pointsCime, 1.90f * s, 3, 7.8f * s, cOmbre, cClair, rot, $"Feuil_Bouleau_{index}_L1");
        }

        private void ConstruireErableBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceErable = new Color(1.12f, 0.86f, 0.72f);
            var pointsCime = new List<Vector3>(8);
            Vector3 p1 = new Vector3(Mathf.Sin(rot) * 0.12f, 1.6f, Mathf.Cos(rot) * 0.12f) * s;
            Vector3 p2 = new Vector3(-Mathf.Cos(rot) * 0.10f, 3.1f, Mathf.Sin(rot) * 0.10f) * s;
            AjouterBrancheUv(Vector3.zero, p1, 0.46f * s, 0.32f * s, 7, 6.8f * s, 1.1f, ecorceErable);
            AjouterBrancheUv(p1, p2, 0.32f * s, 0.22f * s, 6, 6.8f * s, 1.0f, ecorceErable);
            for (int b = 0; b < 5; b++)
            {
                float a = rot + b * (Mathf.PI * 2f / 5f) + 0.3f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 mid = p2 + d * (1.35f * s) + Vector3.up * (1.10f * s);
                Vector3 bout = mid + d * (0.95f * s) + Vector3.up * (0.85f * s);
                AjouterBrancheUv(p2 - Vector3.up * (0.18f * s), mid, 0.17f * s, 0.10f * s, 5, 6.8f * s, 0.8f, ecorceErable);
                AjouterBrancheUv(mid, bout, 0.10f * s, 0.05f * s, 4, 6.8f * s, 0.6f, ecorceErable);
                pointsCime.Add(bout);
            }
            pointsCime.Add(p2 + Vector3.up * (2.5f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_Erable_{index}");

            Color cOmbre = new Color(1.08f, 0.56f, 0.26f);
            Color cClair = new Color(1.24f, 0.90f, 0.36f);
            feuillagesLod0[index] = ConstruireHouppierCartes(pointsCime, 2.15f * s, 8, 7.2f * s, cOmbre, cClair, rot, $"Feuil_Erable_{index}_L0");
            feuillagesLod1[index] = ConstruireHouppierCartes(pointsCime, 2.45f * s, 3, 7.2f * s, cOmbre, cClair, rot, $"Feuil_Erable_{index}_L1");
        }

        private void ConstruireSauleBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceSaule = new Color(0.94f, 0.92f, 0.82f);
            var pointsDepart = new List<Vector3>(14);
            Vector3 p1 = new Vector3(Mathf.Cos(rot) * 0.20f, 1.8f, Mathf.Sin(rot) * 0.20f) * s;
            Vector3 p2 = p1 + new Vector3(Mathf.Cos(rot) * 0.24f, 1.9f, Mathf.Sin(rot) * 0.24f) * s;
            AjouterBrancheUv(Vector3.zero, p1, 0.56f * s, 0.38f * s, 7, 7.0f * s, 1.1f, ecorceSaule);
            AjouterBrancheUv(p1, p2, 0.38f * s, 0.24f * s, 6, 7.0f * s, 1.0f, ecorceSaule);
            for (int b = 0; b < 6; b++)
            {
                float a = rot + b * (Mathf.PI * 2f / 6f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 coude = p2 + d * (1.85f * s) + Vector3.up * (1.35f * s);
                Vector3 bout = coude + d * (1.05f * s) - Vector3.up * (0.25f * s);
                AjouterBrancheUv(p2 - Vector3.up * (0.2f * s), coude, 0.16f * s, 0.09f * s, 5, 7.0f * s, 0.8f, ecorceSaule);
                AjouterBrancheUv(coude, bout, 0.09f * s, 0.05f * s, 4, 7.0f * s, 0.6f, ecorceSaule);
                pointsDepart.Add(coude);
                pointsDepart.Add(bout);
            }
            pointsDepart.Add(p2 + Vector3.up * (1.6f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_Saule_{index}");

            Color cHaut = new Color(0.76f, 0.94f, 0.60f);
            Color cBas = new Color(0.60f, 0.78f, 0.48f);
            feuillagesLod0[index] = ConstruireRideauxSaule(pointsDepart, s, 3, 6.8f * s, cHaut, cBas, rot, $"Feuil_Saule_{index}_L0");
            feuillagesLod1[index] = ConstruireRideauxSaule(pointsDepart, s, 1, 6.8f * s, cHaut, cBas, rot, $"Feuil_Saule_{index}_L1");
        }

        private void ConstruireCypresBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceCypres = new Color(0.96f, 0.84f, 0.74f);
            AjouterBrancheUv(Vector3.zero, Vector3.up * (4.0f * s), 0.28f * s, 0.15f * s, 6, 8.8f * s, 1.4f, ecorceCypres);
            AjouterBrancheUv(Vector3.up * (4.0f * s), Vector3.up * (8.4f * s), 0.15f * s, 0.04f * s, 5, 8.8f * s, 1.2f, ecorceCypres);
            troncsLod0[index] = CreerMeshBrut($"Tronc_Cypres_{index}");

            Color cBas = new Color(0.62f, 0.78f, 0.60f);
            Color cHaut = new Color(0.82f, 0.96f, 0.74f);
            feuillagesLod0[index] = ConstruireColonneCypres(s, rot, 10, 5, cBas, cHaut, $"Feuil_Cypres_{index}_L0");
            feuillagesLod1[index] = ConstruireColonneCypres(s, rot, 6, 3, cBas, cHaut, $"Feuil_Cypres_{index}_L1");
        }

        private void ConstruirePinTorduBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceGivree = new Color(1.06f, 1.04f, 1.02f);
            Vector3 vent = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 p1 = Vector3.up * (1.7f * s) + vent * (0.45f * s);
            Vector3 p2 = Vector3.up * (3.5f * s) + vent * (1.05f * s);
            Vector3 p3 = Vector3.up * (4.9f * s) + vent * (1.42f * s);
            AjouterBrancheUv(Vector3.zero, p1, 0.36f * s, 0.26f * s, 6, 6.2f * s, 1.0f, ecorceGivree);
            AjouterBrancheUv(p1, p2, 0.26f * s, 0.18f * s, 5, 6.2f * s, 0.9f, ecorceGivree);
            AjouterBrancheUv(p2, p3, 0.18f * s, 0.08f * s, 5, 6.2f * s, 0.8f, ecorceGivree);

            var pointsCime = new List<Vector3>(6);
            for (int b = 0; b < 4; b++)
            {
                float a = rot + (b - 1.5f) * 0.85f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 origB = Vector3.Lerp(p1, p3, 0.35f + b * 0.20f);
                Vector3 bout = origB + d * (1.45f * s) + Vector3.up * (0.35f * s);
                AjouterBrancheUv(origB, bout, 0.11f * s, 0.05f * s, 4, 6.2f * s, 0.6f, ecorceGivree);
                pointsCime.Add(bout);
            }
            pointsCime.Add(p3 + Vector3.up * (0.35f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_PinTordu_{index}");

            Color cBas = new Color(0.66f, 0.84f, 0.86f);
            Color cHaut = new Color(1.02f, 1.10f, 1.16f);
            feuillagesLod0[index] = ConstruirePlateauCartes(pointsCime, 2.05f * s, 0.68f * s, 6, 6.2f * s, cBas, cHaut, rot, $"Feuil_PinTordu_{index}_L0");
            feuillagesLod1[index] = ConstruirePlateauCartes(pointsCime, 2.30f * s, 0.78f * s, 3, 6.2f * s, cBas, cHaut, rot, $"Feuil_PinTordu_{index}_L1");
        }

        private void ConstruireBanyanBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceBanyan = new Color(1.04f, 0.94f, 0.82f);
            var pointsCime = new List<Vector3>(10);
            Vector3 troncHaut = Vector3.up * (3.2f * s);
            AjouterBrancheUv(Vector3.zero, troncHaut, 0.66f * s, 0.42f * s, 7, 6.4f * s, 1.1f, ecorceBanyan);
            // Racines aériennes plongeantes caractéristiques du banyan.
            for (int r = 0; r < 6; r++)
            {
                float a = rot + r * (Mathf.PI * 2f / 6f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 br = troncHaut + d * (1.85f * s) + Vector3.up * (0.95f * s);
                AjouterBrancheUv(troncHaut - Vector3.up * (0.3f * s), br, 0.16f * s, 0.08f * s, 5, 6.4f * s, 0.7f, ecorceBanyan);
                AjouterBrancheUv(br + d * (-0.3f * s), d * (1.55f * s) - Vector3.up * (0.12f * s), 0.09f * s, 0.06f * s, 4, 6.4f * s, 1.0f, ecorceBanyan);
                pointsCime.Add(br + Vector3.up * (0.55f * s));
                pointsCime.Add(br + d * (0.75f * s) + Vector3.up * (0.25f * s));
            }
            pointsCime.Add(troncHaut + Vector3.up * (2.2f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_Banyan_{index}");

            Color cOmbre = new Color(0.56f, 0.84f, 0.62f);
            Color cClair = new Color(0.84f, 1.06f, 0.78f);
            feuillagesLod0[index] = ConstruirePlateauCartes(pointsCime, 2.65f * s, 0.90f * s, 6, 6.6f * s, cOmbre, cClair, rot, $"Feuil_Banyan_{index}_L0");
            feuillagesLod1[index] = ConstruirePlateauCartes(pointsCime, 2.95f * s, 0.95f * s, 2, 6.6f * s, cOmbre, cClair, rot, $"Feuil_Banyan_{index}_L1");
        }

        private void ConstruireFougereGeanteBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceFibre = new Color(0.88f, 0.74f, 0.62f);
            Vector3 p1 = new Vector3(Mathf.Cos(rot) * 0.16f, 2.0f, Mathf.Sin(rot) * 0.16f) * s;
            Vector3 cime = p1 + new Vector3(-Mathf.Sin(rot) * 0.14f, 2.1f, Mathf.Cos(rot) * 0.14f) * s;
            AjouterBrancheUv(Vector3.zero, p1, 0.28f * s, 0.20f * s, 6, 5.4f * s, 1.2f, ecorceFibre);
            AjouterBrancheUv(p1, cime, 0.20f * s, 0.15f * s, 6, 5.4f * s, 1.0f, ecorceFibre);
            troncsLod0[index] = CreerMeshBrut($"Tronc_FougereGeante_{index}");

            Color cBase = new Color(0.64f, 0.88f, 0.56f);
            Color cTip = new Color(0.96f, 1.08f, 0.78f);
            feuillagesLod0[index] = ConstruirePalmesCartes(cime, s * 0.92f, rot, 12, 5.2f * s, cBase, cTip, $"Feuil_FougereGeante_{index}_L0");
            feuillagesLod1[index] = ConstruirePalmesCartes(cime, s * 0.92f, rot, 6, 5.2f * s, cBase, cTip, $"Feuil_FougereGeante_{index}_L1");
        }

        private void ConstruireYuccaBotanique(int index, float rot, float s)
        {
            Reinitialiser();
            Color ecorceYucca = new Color(1.16f, 1.04f, 0.88f);
            var pointsCime = new List<Vector3>(5);
            Vector3 tronc = Vector3.up * (2.1f * s);
            AjouterBrancheUv(Vector3.zero, tronc, 0.26f * s, 0.18f * s, 6, 4.8f * s, 1.0f, ecorceYucca);
            for (int b = 0; b < 3; b++)
            {
                float a = rot + b * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 bout = tronc + d * (0.95f * s) + Vector3.up * ((1.15f + 0.35f * (b % 2)) * s);
                AjouterBrancheUv(tronc - Vector3.up * (0.12f * s), bout, 0.16f * s, 0.11f * s, 5, 4.8f * s, 0.7f, ecorceYucca);
                pointsCime.Add(bout);
            }
            pointsCime.Add(tronc + Vector3.up * (1.75f * s));
            troncsLod0[index] = CreerMeshBrut($"Tronc_Yucca_{index}");

            Color cBase = new Color(0.84f, 0.90f, 0.66f);
            Color cTip = new Color(1.06f, 1.04f, 0.80f);
            feuillagesLod0[index] = ConstruireRosettesMultiple(pointsCime, 1.15f * s, 0.72f * s, 6, 4.6f * s, cBase, cTip, rot, $"Feuil_Yucca_{index}_L0");
            feuillagesLod1[index] = ConstruireRosettesMultiple(pointsCime, 1.25f * s, 0.76f * s, 3, 4.6f * s, cBase, cTip, rot, $"Feuil_Yucca_{index}_L1");
        }

        private Mesh ConstruireRosettesMultiple(
            List<Vector3> centres, float longueur, float elev, int frondesParCentre, float hautRef,
            Color cBase, Color cTip, float rot, string nom)
        {
            Reinitialiser();
            float invH = 1f / Mathf.Max(0.5f, hautRef);
            for (int cIdx = 0; cIdx < centres.Count; cIdx++)
            {
                Vector3 c = centres[cIdx];
                for (int k = 0; k < frondesParCentre; k++)
                {
                    float a = rot + cIdx * 0.9f + k * (Mathf.PI * 2f / frondesParCentre);
                    Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                    AjouterCarteArquee(c, d, longueur, longueur * 0.52f, elev, elev * 0.45f, invH, cBase, cTip);
                }
            }
            return CreerMeshBrut(nom);
        }

        private Mesh ConstruireRideauxSaule(
            List<Vector3> departs, float s, int brinsParPoint, float hautRef,
            Color cHaut, Color cBas, float rot, string nom)
        {
            Reinitialiser();
            float invH = 1f / Mathf.Max(0.5f, hautRef);
            for (int i = 0; i < departs.Count; i++)
            {
                Vector3 c = departs[i];
                for (int k = 0; k < brinsParPoint; k++)
                {
                    float a = rot + i * 1.15f + k * (Mathf.PI * 2f / Mathf.Max(1, brinsParPoint));
                    Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                    float longBrin = (2.8f + 0.8f * ((i + k) % 2)) * s;
                    AjouterCarteArquee(c, d, 0.95f * s, 1.35f * s, 0.25f * s, longBrin, invH, cHaut, cBas);
                }
            }
            return CreerMeshBrut(nom);
        }

        private Mesh ConstruireColonneCypres(
            float s, float rot, int etages, int cartesParEtage, Color cBas, Color cHaut, string nom)
        {
            Reinitialiser();
            float hautRef = 8.8f * s;
            float invH = 1f / hautRef;
            for (int e = 0; e < etages; e++)
            {
                float t = (float)e / Mathf.Max(1, etages - 1);
                float y = (1.15f + t * 7.25f) * s;
                // Silhouette en flamme étroite typique du cyprès.
                float profil = Mathf.Sin(Mathf.Clamp01(0.14f + t * 0.86f) * Mathf.PI);
                float longBr = Mathf.Lerp(0.45f, 1.32f, profil) * s;
                float largBr = longBr * 0.95f;
                Color cE = Color.Lerp(cBas, cHaut, t);
                for (int b = 0; b < cartesParEtage; b++)
                {
                    float a = rot + e * 0.84f + b * (Mathf.PI * 2f / cartesParEtage);
                    Quaternion q = Quaternion.LookRotation(new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a)), Vector3.up)
                        * Quaternion.Euler(Mathf.Lerp(62f, 28f, t), 0f, 0f);
                    AjouterCarteRameau(new Vector3(0f, y, 0f), q, largBr, longBr, invH, cE);
                }
            }
            return CreerMeshBrut(nom);
        }

        private Mesh ConstruireHouppierCartes(
            List<Vector3> centres, float rayonGrappes, int cartesParPoint, float hautRef,
            Color cOmbre, Color cClair, float rot, string nom)
        {
            Reinitialiser();
            float invH = 1f / Mathf.Max(0.5f, hautRef);
            uint rng = 0x7A21u ^ (uint)(nom.GetHashCode());
            for (int cIdx = 0; cIdx < centres.Count; cIdx++)
            {
                Vector3 c = centres[cIdx];
                for (int k = 0; k < cartesParPoint; k++)
                {
                    float a = rot + k * 2.39996f + cIdx * 0.7f;
                    float rOff = rayonGrappes * (0.10f + 0.52f * Hasard(ref rng));
                    float yOff = rayonGrappes * (-0.28f + 0.65f * Hasard(ref rng));
                    Vector3 pos = c + new Vector3(Mathf.Cos(a) * rOff, yOff, Mathf.Sin(a) * rOff);

                    float tilt = (Hasard(ref rng) - 0.5f) * 1.15f;
                    float yaw = a + Hasard(ref rng) * 1.6f;
                    Quaternion q = Quaternion.Euler(tilt * Mathf.Rad2Deg, yaw * Mathf.Rad2Deg, (Hasard(ref rng) - 0.5f) * 38f);
                    float w = rayonGrappes * (0.90f + 0.42f * Hasard(ref rng));
                    float h = w * (0.82f + 0.28f * Hasard(ref rng));
                    float tLum = Mathf.Clamp01((pos.y - 2.2f) / Mathf.Max(1f, hautRef - 2.0f));
                    Color colC = Color.Lerp(cOmbre, cClair, tLum * 0.75f + 0.25f * Hasard(ref rng));
                    AjouterCarteBotanique(pos, q, w, h, invH, colC, true);
                }
            }
            return CreerMeshBrut(nom);
        }

        private Mesh ConstruirePlateauCartes(
            List<Vector3> centres, float rayon, float epaisseur, int cartesParPoint, float hautRef,
            Color cOmbre, Color cClair, float rot, string nom)
        {
            Reinitialiser();
            float invH = 1f / Mathf.Max(0.5f, hautRef);
            uint rng = 0xAC41u ^ (uint)(nom.GetHashCode());
            for (int cIdx = 0; cIdx < centres.Count; cIdx++)
            {
                Vector3 c = centres[cIdx];
                for (int k = 0; k < cartesParPoint; k++)
                {
                    float a = rot + k * 2.39996f + cIdx * 1.1f;
                    float rOff = rayon * 0.42f * Mathf.Sqrt(Hasard(ref rng));
                    float yOff = (Hasard(ref rng) - 0.35f) * epaisseur;
                    Vector3 pos = c + new Vector3(Mathf.Cos(a) * rOff, yOff, Mathf.Sin(a) * rOff);
                    Quaternion q = Quaternion.Euler(68f + (Hasard(ref rng) - 0.5f) * 28f, a * Mathf.Rad2Deg, (Hasard(ref rng) - 0.5f) * 22f);
                    float w = rayon * (0.76f + 0.34f * Hasard(ref rng));
                    float h = w * 0.78f;
                    Color colC = Color.Lerp(cOmbre, cClair, 0.35f + 0.65f * Hasard(ref rng));
                    AjouterCarteBotanique(pos, q, w, h, invH, colC, false);
                }
            }
            return CreerMeshBrut(nom);
        }

        private Mesh ConstruireSapinCartes(
            float s, float rot, int etages, int branchesParEtage, Color cBas, Color cHaut, bool enneige, string nom)
        {
            Reinitialiser();
            float hautRef = 7.6f * s;
            float invH = 1f / hautRef;
            for (int e = 0; e < etages; e++)
            {
                float t = (float)e / Mathf.Max(1, etages - 1);
                float y = (1.45f + t * 5.25f) * s;
                float longBr = Mathf.Lerp(2.85f, 0.85f, Mathf.Pow(t, 0.86f)) * s;
                float largBr = longBr * 0.78f;
                int nbBr = Mathf.Max(3, Mathf.RoundToInt(Mathf.Lerp(branchesParEtage, 3, t * 0.7f)));
                Color cE = Color.Lerp(cBas, cHaut, enneige ? Mathf.SmoothStep(0.15f, 0.75f, t) : t);
                for (int b = 0; b < nbBr; b++)
                {
                    float a = rot + e * 0.72f + b * (Mathf.PI * 2f / nbBr);
                    Quaternion q = Quaternion.LookRotation(new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a)), Vector3.up)
                        * Quaternion.Euler(Mathf.Lerp(108f, 64f, t), 0f, 0f);
                    Vector3 basePt = new Vector3(0f, y, 0f);
                    AjouterCarteRameau(basePt, q, largBr, longBr, invH, cE);
                }
            }
            return CreerMeshBrut(nom);
        }

        private Mesh ConstruirePalmesCartes(
            Vector3 cime, float s, float rot, int nbPalmes, float hautRef, Color cBase, Color cTip, string nom)
        {
            Reinitialiser();
            float invH = 1f / Mathf.Max(0.5f, hautRef);
            for (int k = 0; k < nbPalmes; k++)
            {
                bool haute = k >= (nbPalmes * 2 / 3);
                float a = rot + k * (Mathf.PI * 2f / nbPalmes) + (haute ? 0.35f : 0f);
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                float longP = (haute ? 2.6f : 3.4f) * s;
                float largP = (haute ? 1.05f : 1.25f) * s;
                float elev = haute ? 0.78f : 0.25f;
                float chute = haute ? 0.22f : 0.98f;
                AjouterCarteArquee(cime, dir, longP, largP, elev * s, chute * s, invH, cBase, cTip);
            }
            return CreerMeshBrut(nom);
        }

        // -------------------------------------------------------------------
        // Plantes basses en cartes alpha-cutout (Herbes, Roseaux, Fougères, Buissons)
        // -------------------------------------------------------------------

        private void ConstruirePlanteCarteParties(TypeDecorInstancie type, int index)
        {
            switch (type)
            {
                case TypeDecorInstancie.HerbeSavaneA:
                    feuillagesLod0[index] = ConstruireTouffeCroisee(5, 1.55f, 1.48f, new Color(0.88f, 0.86f, 0.74f), new Color(1.06f, 0.98f, 0.80f), 0f, $"HerbeSavA_{index}_L0");
                    feuillagesLod1[index] = ConstruireTouffeCroisee(2, 1.65f, 1.42f, new Color(0.88f, 0.86f, 0.74f), new Color(1.06f, 0.98f, 0.80f), 0f, $"HerbeSavA_{index}_L1");
                    break;
                case TypeDecorInstancie.HerbeSavaneB:
                    feuillagesLod0[index] = ConstruireTouffeCroisee(6, 1.85f, 1.72f, new Color(0.82f, 0.80f, 0.68f), new Color(1.02f, 0.94f, 0.76f), 0.7f, $"HerbeSavB_{index}_L0");
                    feuillagesLod1[index] = ConstruireTouffeCroisee(3, 1.90f, 1.65f, new Color(0.82f, 0.80f, 0.68f), new Color(1.02f, 0.94f, 0.76f), 0.7f, $"HerbeSavB_{index}_L1");
                    break;
                case TypeDecorInstancie.RoseauxChauds:
                    feuillagesLod0[index] = ConstruireTouffeCroisee(5, 1.15f, 2.55f, new Color(0.76f, 0.82f, 0.64f), new Color(1.05f, 0.95f, 0.68f), 0.3f, $"RosChaud_{index}_L0");
                    feuillagesLod1[index] = ConstruireTouffeCroisee(2, 1.25f, 2.40f, new Color(0.76f, 0.82f, 0.64f), new Color(1.05f, 0.95f, 0.68f), 0.3f, $"RosChaud_{index}_L1");
                    break;
                case TypeDecorInstancie.RoseauxFrais:
                    feuillagesLod0[index] = ConstruireTouffeCroisee(5, 1.15f, 2.55f, new Color(0.72f, 0.88f, 0.68f), new Color(0.95f, 1.05f, 0.80f), 0.9f, $"RosFrais_{index}_L0");
                    feuillagesLod1[index] = ConstruireTouffeCroisee(2, 1.25f, 2.40f, new Color(0.72f, 0.88f, 0.68f), new Color(0.95f, 1.05f, 0.80f), 0.9f, $"RosFrais_{index}_L1");
                    break;
                case TypeDecorInstancie.FougereA:
                    feuillagesLod0[index] = ConstruireRosetteFougere(8, 2.0f, 1.05f, new Color(0.68f, 0.86f, 0.62f), new Color(0.96f, 1.06f, 0.84f), 0f, $"FougA_{index}_L0");
                    feuillagesLod1[index] = ConstruireRosetteFougere(4, 2.1f, 1.00f, new Color(0.68f, 0.86f, 0.62f), new Color(0.96f, 1.06f, 0.84f), 0f, $"FougA_{index}_L1");
                    break;
                case TypeDecorInstancie.FougereB:
                    feuillagesLod0[index] = ConstruireRosetteFougere(7, 2.25f, 1.25f, new Color(0.62f, 0.82f, 0.64f), new Color(0.90f, 1.02f, 0.84f), 0.6f, $"FougB_{index}_L0");
                    feuillagesLod1[index] = ConstruireRosetteFougere(4, 2.30f, 1.18f, new Color(0.62f, 0.82f, 0.64f), new Color(0.90f, 1.02f, 0.84f), 0.6f, $"FougB_{index}_L1");
                    break;
                case TypeDecorInstancie.BuissonSavane:
                    feuillagesLod0[index] = ConstruireBuissonCartes(10, 1.65f, new Color(0.78f, 0.80f, 0.54f), new Color(1.04f, 0.98f, 0.70f), 0.2f, $"BuisSav_{index}_L0");
                    feuillagesLod1[index] = ConstruireBuissonCartes(4, 1.75f, new Color(0.78f, 0.80f, 0.54f), new Color(1.04f, 0.98f, 0.70f), 0.2f, $"BuisSav_{index}_L1");
                    break;
                case TypeDecorInstancie.BuissonForet:
                    feuillagesLod0[index] = ConstruireBuissonCartes(11, 1.75f, new Color(0.68f, 0.82f, 0.60f), new Color(0.92f, 1.02f, 0.82f), 0.9f, $"BuisFor_{index}_L0");
                    feuillagesLod1[index] = ConstruireBuissonCartes(5, 1.85f, new Color(0.68f, 0.82f, 0.60f), new Color(0.92f, 1.02f, 0.82f), 0.9f, $"BuisFor_{index}_L1");
                    break;
                case TypeDecorInstancie.BuissonTropical:
                    feuillagesLod0[index] = ConstruireBuissonCartes(11, 1.85f, new Color(0.62f, 0.86f, 0.58f), new Color(0.96f, 1.02f, 0.80f), 1.5f, $"BuisTrop_{index}_L0");
                    feuillagesLod1[index] = ConstruireBuissonCartes(5, 1.95f, new Color(0.62f, 0.86f, 0.58f), new Color(0.96f, 1.02f, 0.80f), 1.5f, $"BuisTrop_{index}_L1");
                    break;
                case TypeDecorInstancie.BuissonFleuri:
                    feuillagesLod0[index] = ConstruireBuissonCartes(12, 1.65f, new Color(0.78f, 0.84f, 0.64f), new Color(1.16f, 0.92f, 0.82f), 1.2f, $"BuisFleuri_{index}_L0");
                    feuillagesLod1[index] = ConstruireBuissonCartes(5, 1.75f, new Color(0.78f, 0.84f, 0.64f), new Color(1.16f, 0.92f, 0.82f), 1.2f, $"BuisFleuri_{index}_L1");
                    break;
                default:
                    feuillagesLod0[index] = ConstruireBuissonCartes(8, 1.45f, new Color(0.84f, 0.80f, 0.60f), new Color(1.04f, 0.96f, 0.76f), 2.1f, $"BuisAride_{index}_L0");
                    feuillagesLod1[index] = ConstruireBuissonCartes(4, 1.55f, new Color(0.84f, 0.80f, 0.60f), new Color(1.04f, 0.96f, 0.76f), 2.1f, $"BuisAride_{index}_L1");
                    break;
            }
        }

        private Mesh ConstruireTouffeCroisee(int nbPlans, float largeur, float hauteur, Color cBas, Color cHaut, float rot, string nom)
        {
            Reinitialiser();
            float demiL = largeur * 0.5f;
            for (int i = 0; i < nbPlans; i++)
            {
                float a = rot + i * (Mathf.PI / nbPlans);
                float off = (i - nbPlans * 0.5f) * 0.14f;
                Vector3 right = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 perp = new Vector3(-right.z, 0f, right.x) * off;
                Vector3 incl = perp * 0.25f;
                Vector3 n = (Vector3.up * 0.82f + new Vector3(-right.z, 0f, right.x) * 0.18f).normalized;

                float hVar = hauteur * (0.86f + 0.26f * ((i * 37) % 5) / 4f);
                Vector3 b0 = perp - right * demiL;
                Vector3 b1 = perp + right * demiL;
                Vector3 t0 = b0 + Vector3.up * hVar + incl;
                Vector3 t1 = b1 + Vector3.up * hVar + incl;

                int k = som.Count;
                som.Add(b0); som.Add(b1); som.Add(t1); som.Add(t0);
                nor.Add(n); nor.Add(n); nor.Add(n); nor.Add(n);
                col.Add(new Color(cBas.r, cBas.g, cBas.b, 0.0f));
                col.Add(new Color(cBas.r, cBas.g, cBas.b, 0.0f));
                col.Add(new Color(cHaut.r, cHaut.g, cHaut.b, 1.0f));
                col.Add(new Color(cHaut.r, cHaut.g, cHaut.b, 1.0f));
                uv.Add(new Vector2(0f, 0f)); uv.Add(new Vector2(1f, 0f));
                uv.Add(new Vector2(1f, 1f)); uv.Add(new Vector2(0f, 1f));
                idx.Add(k); idx.Add(k + 1); idx.Add(k + 2);
                idx.Add(k); idx.Add(k + 2); idx.Add(k + 3);
            }
            return CreerMeshBrut(nom);
        }

        private Mesh ConstruireRosetteFougere(int nbFrondes, float longueur, float hauteur, Color cBase, Color cTip, float rot, string nom)
        {
            Reinitialiser();
            float invH = 1f / Mathf.Max(0.4f, hauteur);
            for (int i = 0; i < nbFrondes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / nbFrondes);
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                float ech = (i % 2 == 0) ? 1.0f : 0.76f;
                AjouterCarteArquee(Vector3.up * 0.02f, dir, longueur * ech, longueur * 0.56f * ech,
                    hauteur * ech, hauteur * 0.58f * ech, invH, cBase, cTip);
            }
            return CreerMeshBrut(nom);
        }

        private Mesh ConstruireBuissonCartes(int nbCartes, float rayon, Color cOmbre, Color cClair, float rot, string nom)
        {
            Reinitialiser();
            float hautRef = rayon * 1.25f;
            float invH = 1f / Mathf.Max(0.4f, hautRef);
            uint rng = 0xB055u ^ (uint)(nom.GetHashCode());
            for (int k = 0; k < nbCartes; k++)
            {
                float a = rot + k * 2.39996f;
                float rOff = rayon * 0.42f * Hasard(ref rng);
                float y = rayon * (0.28f + 0.52f * Hasard(ref rng));
                Vector3 pos = new Vector3(Mathf.Cos(a) * rOff, y, Mathf.Sin(a) * rOff);
                Quaternion q = Quaternion.Euler((Hasard(ref rng) - 0.5f) * 80f, a * Mathf.Rad2Deg, (Hasard(ref rng) - 0.5f) * 35f);
                float w = rayon * (0.95f + 0.40f * Hasard(ref rng));
                Color c = Color.Lerp(cOmbre, cClair, Mathf.Clamp01(y / hautRef));
                AjouterCarteBotanique(pos, q, w, w * 0.90f, invH, c, true);
            }
            return CreerMeshBrut(nom);
        }

        // -------------------------------------------------------------------
        // Primitives botaniques UV
        // -------------------------------------------------------------------

        private void AjouterCarteBotanique(Vector3 centre, Quaternion rot, float largeur, float hauteur, float invHautVent, Color c, bool avecCroix)
        {
            AjouterQuadUv(centre, rot, largeur, hauteur, invHautVent, c);
            if (avecCroix)
            {
                AjouterQuadUv(centre, rot * Quaternion.Euler(0f, 90f, 0f), largeur * 0.92f, hauteur, invHautVent, c * 0.94f);
            }
        }

        private void AjouterQuadUv(Vector3 centre, Quaternion rot, float largeur, float hauteur, float invHautVent, Color c)
        {
            float dw = largeur * 0.5f;
            float dh = hauteur * 0.5f;
            Vector3 p0 = centre + rot * new Vector3(-dw, -dh, 0f);
            Vector3 p1 = centre + rot * new Vector3(dw, -dh, 0f);
            Vector3 p2 = centre + rot * new Vector3(dw, dh, 0f);
            Vector3 p3 = centre + rot * new Vector3(-dw, dh, 0f);
            Vector3 n = (rot * Vector3.back + Vector3.up * 0.55f).normalized;

            int k = som.Count;
            som.Add(p0); som.Add(p1); som.Add(p2); som.Add(p3);
            nor.Add(n); nor.Add(n); nor.Add(n); nor.Add(n);
            col.Add(new Color(c.r, c.g, c.b, Mathf.Clamp01(p0.y * invHautVent)));
            col.Add(new Color(c.r, c.g, c.b, Mathf.Clamp01(p1.y * invHautVent)));
            col.Add(new Color(c.r, c.g, c.b, Mathf.Clamp01(p2.y * invHautVent)));
            col.Add(new Color(c.r, c.g, c.b, Mathf.Clamp01(p3.y * invHautVent)));
            uv.Add(new Vector2(0f, 0f)); uv.Add(new Vector2(1f, 0f));
            uv.Add(new Vector2(1f, 1f)); uv.Add(new Vector2(0f, 1f));
            idx.Add(k); idx.Add(k + 1); idx.Add(k + 2);
            idx.Add(k); idx.Add(k + 2); idx.Add(k + 3);
        }

        private void AjouterCarteRameau(Vector3 basePt, Quaternion rot, float largeur, float longueur, float invHautVent, Color c)
        {
            float dw = largeur * 0.5f;
            Vector3 p0 = basePt + rot * new Vector3(-dw, 0f, 0f);
            Vector3 p1 = basePt + rot * new Vector3(dw, 0f, 0f);
            Vector3 p2 = basePt + rot * new Vector3(dw, longueur, 0f);
            Vector3 p3 = basePt + rot * new Vector3(-dw, longueur, 0f);
            Vector3 n = (rot * Vector3.back + Vector3.up * 0.45f).normalized;

            int k = som.Count;
            som.Add(p0); som.Add(p1); som.Add(p2); som.Add(p3);
            nor.Add(n); nor.Add(n); nor.Add(n); nor.Add(n);
            col.Add(new Color(c.r, c.g, c.b, Mathf.Clamp01(p0.y * invHautVent)));
            col.Add(new Color(c.r, c.g, c.b, Mathf.Clamp01(p1.y * invHautVent)));
            col.Add(new Color(c.r, c.g, c.b, Mathf.Clamp01(p2.y * invHautVent)));
            col.Add(new Color(c.r, c.g, c.b, Mathf.Clamp01(p3.y * invHautVent)));
            uv.Add(new Vector2(0f, 0f)); uv.Add(new Vector2(1f, 0f));
            uv.Add(new Vector2(1f, 1f)); uv.Add(new Vector2(0f, 1f));
            idx.Add(k); idx.Add(k + 1); idx.Add(k + 2);
            idx.Add(k); idx.Add(k + 2); idx.Add(k + 3);
        }

        private void AjouterCarteArquee(
            Vector3 basePt, Vector3 dir, float longueur, float largeur, float elev, float chute,
            float invHautVent, Color cBase, Color cTip)
        {
            Vector3 lat = new Vector3(-dir.z, 0f, dir.x) * (largeur * 0.5f);
            Vector3 p0 = basePt;
            Vector3 p1 = basePt + dir * (longueur * 0.48f) + Vector3.up * elev;
            Vector3 p2 = basePt + dir * longueur + Vector3.up * (elev - chute);
            Vector3 n1 = (Vector3.up * 0.85f + dir * 0.15f).normalized;
            Vector3 n2 = (Vector3.up * 0.72f + dir * 0.28f).normalized;
            Color cMid = Color.Lerp(cBase, cTip, 0.5f);

            int k = som.Count;
            som.Add(p0 - lat * 0.55f); som.Add(p0 + lat * 0.55f);
            som.Add(p1 - lat);         som.Add(p1 + lat);
            som.Add(p2 - lat * 0.70f); som.Add(p2 + lat * 0.70f);
            nor.Add(n1); nor.Add(n1); nor.Add(n1); nor.Add(n1); nor.Add(n2); nor.Add(n2);
            float w0 = Mathf.Clamp01(p0.y * invHautVent);
            float w1 = Mathf.Clamp01(p1.y * invHautVent);
            float w2 = Mathf.Clamp01(p2.y * invHautVent);
            col.Add(new Color(cBase.r, cBase.g, cBase.b, w0)); col.Add(new Color(cBase.r, cBase.g, cBase.b, w0));
            col.Add(new Color(cMid.r, cMid.g, cMid.b, w1));    col.Add(new Color(cMid.r, cMid.g, cMid.b, w1));
            col.Add(new Color(cTip.r, cTip.g, cTip.b, w2));    col.Add(new Color(cTip.r, cTip.g, cTip.b, w2));
            uv.Add(new Vector2(0f, 0f));  uv.Add(new Vector2(1f, 0f));
            uv.Add(new Vector2(0f, 0.5f)); uv.Add(new Vector2(1f, 0.5f));
            uv.Add(new Vector2(0f, 1f));  uv.Add(new Vector2(1f, 1f));
            idx.Add(k); idx.Add(k + 1); idx.Add(k + 3);
            idx.Add(k); idx.Add(k + 3); idx.Add(k + 2);
            idx.Add(k + 2); idx.Add(k + 3); idx.Add(k + 5);
            idx.Add(k + 2); idx.Add(k + 5); idx.Add(k + 4);
        }

        private void AjouterBrancheUv(Vector3 a, Vector3 bPt, float rA, float rB, int cotes, float hautVentRef, float vTile, Color? teinteEcorce = null)
        {
            Vector3 axe = bPt - a;
            float len = axe.magnitude;
            if (len < 1e-4f) return;
            Vector3 f = axe / len;
            Vector3 refUp = Mathf.Abs(f.y) < 0.92f ? Vector3.up : Vector3.forward;
            Vector3 rt = Vector3.Cross(refUp, f).normalized;
            Vector3 up = Vector3.Cross(f, rt).normalized;
            float invH = 1f / Mathf.Max(0.5f, hautVentRef);
            float wA = Mathf.Clamp01(a.y * invH) * 0.25f;
            float wB = Mathf.Clamp01(bPt.y * invH) * 0.25f;
            Color t = teinteEcorce ?? Color.white;
            Color cA = new Color(0.86f * t.r, 0.84f * t.g, 0.80f * t.b, wA);
            Color cB = new Color(0.95f * t.r, 0.93f * t.g, 0.90f * t.b, wB);

            int k = som.Count;
            for (int i = 0; i <= cotes; i++)
            {
                float u = (float)i / cotes;
                float ang = u * Mathf.PI * 2f;
                Vector3 dir = rt * Mathf.Cos(ang) + up * Mathf.Sin(ang);
                som.Add(a + dir * rA); nor.Add(dir); col.Add(cA); uv.Add(new Vector2(u, 0f));
                som.Add(bPt + dir * rB); nor.Add(dir); col.Add(cB); uv.Add(new Vector2(u, vTile));
            }
            for (int i = 0; i < cotes; i++)
            {
                int a0 = k + i * 2, b0 = a0 + 1, a1 = a0 + 2, b1 = a0 + 3;
                idx.Add(a0); idx.Add(b0); idx.Add(b1);
                idx.Add(a0); idx.Add(b1); idx.Add(a1);
            }
        }

        // -------------------------------------------------------------------
        // Maillages de compatibilité & roches/glaces/cactus (`Genofauna/Monde3D`)
        // -------------------------------------------------------------------

        private Mesh ConstruireDecorCompat(TypeDecorInstancie type)
        {
            Reinitialiser();
            switch (type)
            {
                case TypeDecorInstancie.Cactus:
                    ConstruireCactus(0f);
                    return FinaliserMonde3D("Decor_Cactus", MatIdFloreInstanciee, 4.2f);
                case TypeDecorInstancie.CactusCierge:
                    ConstruireCactusCierge(0.4f);
                    return FinaliserMonde3D("Decor_CactusCierge", MatIdFloreInstanciee, 5.2f);
                case TypeDecorInstancie.RocherA:
                    ConstruireRocher(0f, 1.0f, new Color(0.56f, 0.54f, 0.50f));
                    return FinaliserMonde3D("Decor_RocherA", MatIdRochePbr, 1f, 0f);
                case TypeDecorInstancie.RocherB:
                    ConstruireRocher(1.7f, 0.82f, new Color(0.50f, 0.49f, 0.46f));
                    return FinaliserMonde3D("Decor_RocherB", MatIdRochePbr, 1f, 0f);
                case TypeDecorInstancie.Termitiere:
                    ConstruireTermitiere(0f);
                    return FinaliserMonde3D("Decor_Termitiere", MatIdRochePbr, 1f, 0f);
                case TypeDecorInstancie.Banquise:
                    ConstruireBanquise(0f, 2.8f, 0.45f);
                    return FinaliserMonde3D("Decor_Banquise", MatIdGlace, 1f, 0.05f);
                case TypeDecorInstancie.Iceberg:
                    ConstruireIceberg(0f, 3.0f, 3.2f);
                    return FinaliserMonde3D("Decor_Iceberg", MatIdGlace, 1f, 0.06f);
                case TypeDecorInstancie.CreteGlace:
                    ConstruireCreteGlace(0f, 2.3f, 2.6f);
                    return FinaliserMonde3D("Decor_CreteGlace", MatIdGlace, 1f, 0.06f);
                default:
                    // Retourne un maillage flore valide ancré en y = 0 (compat tests EditMode 19bis-b).
                    ConstruireHautesHerbes(0f, 1.0f, 7,
                        new Color(0.32f, 0.48f, 0.20f), new Color(0.54f, 0.64f, 0.26f), new Color(0.74f, 0.78f, 0.36f));
                    return FinaliserMonde3D($"DecorCompat_{type}", MatIdFloreInstanciee, 2.4f);
            }
        }

        private Mesh FinaliserMonde3D(string nom, float matId, float hauteurVentRef, float emissifFixe = 0f)
        {
            if (matId > 0.42f && matId < 0.48f)
            {
                float invH = 1f / Mathf.Max(0.25f, hauteurVentRef);
                for (int i = 0; i < som.Count; i++)
                    uv[i] = new Vector2(Mathf.Clamp01(som[i].y * invH), MatIdFloreInstanciee);
            }
            else
            {
                Vector2 u = new Vector2(emissifFixe, matId);
                for (int i = 0; i < som.Count; i++) uv[i] = u;
            }
            return CreerMeshBrut(nom);
        }

        // -------------------------------------------------------------------
        // Granules végétales vivantes (`Genofauna/Monde3D`)
        // -------------------------------------------------------------------

        private Mesh ConstruireGranule(TypePlanteGranuleInstanciee type)
        {
            Reinitialiser();
            switch (type)
            {
                case TypePlanteGranuleInstanciee.HerbeSavane:
                    ConstruireHautesHerbes(0f, 0.48f, 7,
                        new Color(0.38f, 0.48f, 0.18f), new Color(0.66f, 0.62f, 0.26f), new Color(0.84f, 0.76f, 0.34f));
                    return FinaliserMonde3D("Gran_HerbeSavane", MatIdFloreInstanciee, 1.3f);
                case TypePlanteGranuleInstanciee.FougereForet:
                    ConstruireFougereLow(0f, 0.68f, 9,
                        new Color(0.14f, 0.44f, 0.20f), new Color(0.22f, 0.56f, 0.23f), new Color(0.32f, 0.68f, 0.28f));
                    return FinaliserMonde3D("Gran_FougereForet", MatIdFloreInstanciee, 0.9f);
                case TypePlanteGranuleInstanciee.MousseArctique:
                    ConstruireMousseArctique();
                    return FinaliserMonde3D("Gran_MousseArctique", MatIdFloreInstanciee, 0.6f);
                case TypePlanteGranuleInstanciee.AgaveDesert:
                    ConstruireAgave();
                    return FinaliserMonde3D("Gran_AgaveDesert", MatIdFloreInstanciee, 1.1f);
                case TypePlanteGranuleInstanciee.FougereTropicale:
                    ConstruireFougereLow(0.3f, 0.78f, 9,
                        new Color(0.12f, 0.48f, 0.26f), new Color(0.22f, 0.64f, 0.30f), new Color(0.34f, 0.76f, 0.34f));
                    return FinaliserMonde3D("Gran_FougereTropicale", MatIdFloreInstanciee, 1.0f);
                case TypePlanteGranuleInstanciee.ArbusteBaiesOr:
                case TypePlanteGranuleInstanciee.ArbusteBaiesPourpre:
                case TypePlanteGranuleInstanciee.ArbusteBaiesCyan:
                    ConstruireArbusteBaies(CouleurEspeceGranule(type - TypePlanteGranuleInstanciee.ArbusteBaiesOr + 1));
                    return FinaliserMonde3D($"Gran_{type}", MatIdFloreInstanciee, 1.1f);
                case TypePlanteGranuleInstanciee.ChampignonOr:
                case TypePlanteGranuleInstanciee.ChampignonPourpre:
                case TypePlanteGranuleInstanciee.ChampignonCyan:
                    ConstruireChampignon(CouleurEspeceGranule(type - TypePlanteGranuleInstanciee.ChampignonOr + 1));
                    return FinaliserMonde3D($"Gran_{type}", MatIdFloreInstanciee, 1.3f);
                case TypePlanteGranuleInstanciee.CactusFleuriOr:
                case TypePlanteGranuleInstanciee.CactusFleuriPourpre:
                case TypePlanteGranuleInstanciee.CactusFleuriCyan:
                    ConstruireCactusFleuri(CouleurEspeceGranule(type - TypePlanteGranuleInstanciee.CactusFleuriOr + 1));
                    return FinaliserMonde3D($"Gran_{type}", MatIdFloreInstanciee, 1.7f);
                case TypePlanteGranuleInstanciee.BaiesPolairesOr:
                case TypePlanteGranuleInstanciee.BaiesPolairesPourpre:
                case TypePlanteGranuleInstanciee.BaiesPolairesCyan:
                    ConstruireBaiesPolaires(CouleurEspeceGranule(type - TypePlanteGranuleInstanciee.BaiesPolairesOr + 1));
                    return FinaliserMonde3D($"Gran_{type}", MatIdFloreInstanciee, 0.8f);
                case TypePlanteGranuleInstanciee.FleurTropicaleOr:
                case TypePlanteGranuleInstanciee.FleurTropicalePourpre:
                case TypePlanteGranuleInstanciee.FleurTropicaleCyan:
                    ConstruireFleurTropicale(CouleurEspeceGranule(type - TypePlanteGranuleInstanciee.FleurTropicaleOr + 1));
                    return FinaliserMonde3D($"Gran_{type}", MatIdFloreInstanciee, 1.1f);
                case TypePlanteGranuleInstanciee.Nenuphar:
                    ConstruireNenuphar();
                    return FinaliserMonde3D("Gran_Nenuphar", MatIdFloreInstanciee, 1.2f);
                default:
                    ConstruireAlgueKelpUnitaire();
                    return FinaliserMonde3D("Gran_AlgueKelp", MatIdFloreInstanciee, 1.0f);
            }
        }

        private static Color CouleurEspeceGranule(int espece)
        {
            switch (espece)
            {
                case 1: return new Color(0.88f, 0.72f, 0.32f);
                case 2: return new Color(0.62f, 0.34f, 0.54f);
                default: return new Color(0.34f, 0.66f, 0.64f);
            }
        }

        private static float Hasard(ref uint etat)
        {
            etat = etat * 1664525u + 1013904223u;
            return ((etat >> 8) & 0xFFFFFFu) / 16777216f;
        }

        private void ConstruireHautesHerbes(float rot, float s, int brins, Color cBase, Color cMil, Color cEpi)
        {
            for (int i = 0; i < brins; i++)
            {
                float a = rot + i * 2.39996f;
                float dist = (0.18f + 1.35f * Mathf.Sqrt((i + 0.5f) / brins)) * s;
                float hBrin = (1.10f + 0.92f * ((i * 53 + 17) % 7) / 6f) * s;
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 lat = new Vector3(-dir.z, 0f, dir.x) * (0.12f * s);
                Vector3 p0 = dir * dist;
                Vector3 pMid = p0 + dir * (0.38f * s) + Vector3.up * (hBrin * 0.62f);
                Vector3 pTip = p0 + dir * (0.98f * s) + Vector3.up * (hBrin * 0.92f);
                Color cT = (i % 3 == 0) ? cEpi : cMil;
                int debut = nor.Count;
                AjouterTriangleDouble(p0 - lat, p0 + lat, pMid, cBase);
                AjouterTriangleDouble(pMid - lat * 0.65f, pMid + lat * 0.65f, pTip, cT);
                for (int k = debut; k < nor.Count; k++)
                    nor[k] = Vector3.Lerp(nor[k], Vector3.up, 0.72f).normalized;
            }
        }

        private void ConstruireFougereLow(float rot, float s, int frondes, Color cBase, Color cMil, Color cTip)
        {
            for (int i = 0; i < frondes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / frondes);
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                bool intF = (i % 2) == 1;
                float ech = intF ? 0.72f : 1.04f;
                Vector3 lat1 = new Vector3(-dir.z, 0f, dir.x) * (0.22f * s * ech);
                Vector3 lat2 = lat1 * 0.60f;
                Vector3 p1 = dir * (0.68f * s * ech) + Vector3.up * ((intF ? 0.80f : 0.62f) * s * ech);
                Vector3 p2 = dir * (1.42f * s * ech) + Vector3.up * ((intF ? 0.86f : 0.56f) * s * ech);
                Vector3 pTip = dir * (2.05f * s * ech) + Vector3.up * (0.16f * s * ech);
                AjouterTriangleDouble(Vector3.zero, p1 + lat1, p1 - lat1, cBase);
                AjouterTriangleDouble(p1 - lat1, p1 + lat1, p2 + lat2, cMil);
                AjouterTriangleDouble(p1 - lat1, p2 + lat2, p2 - lat2, cMil);
                AjouterTriangleDouble(p2 - lat2, p2 + lat2, pTip, cTip);
            }
        }

        private void ConstruireCactus(float rot)
        {
            Color c = new Color(0.22f, 0.48f, 0.24f);
            AjouterPrisme(Vector3.zero, 0.36f, 0.30f, 3.2f, 5, rot, c);
            AjouterCouronne(Vector3.up * 3.2f, 0.30f, 0.30f, 5, rot, c * 1.06f);
            Vector3 d = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            AjouterCouronne(d * 0.34f + Vector3.up * 1.35f, 0.24f, 0.24f, 5, rot, c * 0.94f);
            AjouterPrisme(d * 0.50f + Vector3.up * 1.35f, 0.21f, 0.18f, 1.35f, 5, rot, c * 0.95f);
            AjouterCouronne(-d * 0.32f + Vector3.up * 1.70f, 0.22f, 0.22f, 5, rot, c * 0.94f);
            AjouterPrisme(-d * 0.46f + Vector3.up * 1.70f, 0.19f, 0.16f, 1.05f, 5, rot, c * 0.95f);
        }

        private void ConstruireCactusCierge(float rot)
        {
            Color c = new Color(0.26f, 0.52f, 0.28f);
            Color cFleur = new Color(0.92f, 0.76f, 0.42f);
            for (int i = 0; i < 4; i++)
            {
                float a = rot + i * (Mathf.PI * 0.5f) + 0.2f;
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                float rOff = i == 0 ? 0f : 0.42f;
                float h = i == 0 ? 4.4f : (2.7f + 0.65f * (i % 2));
                Vector3 basePt = d * rOff;
                AjouterPrisme(basePt, 0.26f, 0.20f, h, 5, a, c * (i == 0 ? 1.04f : 0.94f));
                AjouterCouronne(basePt + Vector3.up * h, 0.22f, 0.24f, 5, a, c * 1.06f);
                if (i <= 1)
                    AjouterCouronne(basePt + Vector3.up * (h + 0.16f), 0.16f, 0.18f, 5, a, cFleur);
            }
        }

        private void ConstruireRocher(float rot, float s, Color c)
        {
            Vector3 d1 = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 d2 = new Vector3(-d1.z, 0f, d1.x);
            AjouterBlocRocheux(new Vector3(0f, -0.35f * s, 0f), 2.2f * s, 1.35f * s, 1.85f * s, 7, rot, c);
            AjouterBlocRocheux(d1 * (1.5f * s) + Vector3.up * (-0.42f * s), 1.35f * s, 0.84f * s, 1.2f * s, 6, rot + 1.1f, c * 0.92f);
            AjouterBlocRocheux(d2 * (1.3f * s) + Vector3.up * (-0.45f * s), 1.05f * s, 0.65f * s, 0.92f * s, 5, rot + 2.3f, c * 0.86f);
        }

        private void ConstruireTermitiere(float rot)
        {
            Color cTerre = new Color(0.68f, 0.44f, 0.26f);
            AjouterPrisme(Vector3.zero, 0.88f, 0.34f, 1.40f, 9, rot, cTerre);
            AjouterCone(Vector3.up * 1.32f, 0.35f, 0.60f, 8, rot, cTerre * 1.08f);
            Vector3 d = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            AjouterCone(d * 0.44f + Vector3.up * 0.10f, 0.36f, 0.90f, 7, rot + 0.8f, cTerre * 0.95f);
            AjouterCone(-d * 0.38f + Vector3.up * 0.08f, 0.31f, 0.72f, 7, rot + 2.1f, cTerre * 0.92f);
        }

        private void ConstruireBanquise(float rot, float r, float h)
        {
            Color cBord = new Color(0.56f, 0.84f, 0.96f);
            Color cNeige = new Color(0.92f, 0.96f, 0.99f);
            const int cotes = 7;
            int b = som.Count;
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                float asym = 0.72f + 0.42f * Mathf.Abs(Mathf.Sin(a * 2.1f + rot));
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                Vector3 n = new Vector3(ca, 0.18f, sa).normalized;
                som.Add(new Vector3(ca * r * asym, -h * 0.45f, sa * r * asym));
                nor.Add(n); col.Add(cBord * 0.78f); uv.Add(Vector2.zero);
                som.Add(new Vector3(ca * r * asym * 0.92f, h, sa * r * asym * 0.92f));
                nor.Add(Vector3.up); col.Add(cNeige); uv.Add(Vector2.zero);
            }
            int iTop = som.Count;
            som.Add(Vector3.up * (h * 1.12f));
            nor.Add(Vector3.up); col.Add(Color.white); uv.Add(Vector2.zero);
            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                int b0 = b + i * 2, t0 = b0 + 1, b1 = b + next * 2, t1 = b1 + 1;
                idx.Add(t0); idx.Add(t1); idx.Add(b1);
                idx.Add(t0); idx.Add(b1); idx.Add(b0);
                idx.Add(iTop); idx.Add(t1); idx.Add(t0);
            }
        }

        private void ConstruireIceberg(float rot, float r, float h)
        {
            ConstruireBanquise(rot, r * 1.22f, h * 0.22f);
            Color cGlace = new Color(0.52f, 0.84f, 0.98f);
            Color cGlaceProf = new Color(0.30f, 0.68f, 0.90f);
            Color cNeige = new Color(0.92f, 0.97f, 1.00f);
            Vector3 d1 = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 d2 = new Vector3(-d1.z, 0f, d1.x);
            AjouterBlocGlace(Vector3.zero, r * 0.82f, r * 0.56f, h * 0.92f, 0.22f, rot, cGlace, cNeige);
            AjouterBlocGlace(d1 * (r * 0.52f), r * 0.58f, r * 0.42f, h * 0.56f, -0.18f, rot + 1.3f, cGlaceProf, cNeige);
            AjouterBlocGlace(d2 * (r * 0.48f), r * 0.46f, r * 0.34f, h * 0.38f, 0.25f, rot + 2.4f, cGlace, cNeige);
        }

        private void ConstruireCreteGlace(float rot, float r, float h)
        {
            Color cGlace = new Color(0.48f, 0.82f, 0.97f);
            Color cGlaceClair = new Color(0.68f, 0.90f, 0.98f);
            Color cNeige = new Color(0.92f, 0.97f, 1.00f);
            Vector3 d = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            AjouterBlocGlace(Vector3.zero, r * 0.92f, r * 0.58f, h * 0.72f, 0.30f, rot, cGlace, cNeige);
            AjouterBlocGlace(d * (r * 0.65f), r * 0.68f, r * 0.46f, h * 0.48f, -0.22f, rot + 1.0f, cGlaceClair, cNeige);
            AjouterBlocGlace(-d * (r * 0.58f), r * 0.56f, r * 0.42f, h * 0.34f, 0.16f, rot + 2.1f, cGlace * 0.90f, cNeige);
        }

        private void ConstruireMousseArctique()
        {
            Color cMousse = new Color(0.32f, 0.54f, 0.46f);
            Color cGivre = new Color(0.70f, 0.84f, 0.82f);
            AjouterCouronne(Vector3.up * 0.24f, 0.88f, 0.42f, 7, 0f, cMousse);
            for (int i = 0; i < 4; i++)
            {
                float a = i * (Mathf.PI * 0.5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuille(Vector3.up * 0.22f, d, 0.78f, 0.26f, 0.58f, 0.18f, cMousse, cGivre);
            }
        }

        private void ConstruireAgave()
        {
            Color cBas = new Color(0.24f, 0.44f, 0.32f);
            Color cTip = new Color(0.54f, 0.70f, 0.48f);
            for (int i = 0; i < 6; i++)
            {
                float a = i * (Mathf.PI / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                bool intF = (i % 2) == 0;
                AjouterFeuille(Vector3.zero, d, intF ? 0.92f : 1.38f, 0.38f, intF ? 1.12f : 0.72f, 0.10f, cBas, cTip);
            }
        }

        private void ConstruireArbusteBaies(Color cBaie)
        {
            Color cFeuille = new Color(0.18f, 0.46f, 0.20f);
            AjouterPrisme(Vector3.zero, 0.11f, 0.08f, 0.60f, 5, 0f, new Color(0.38f, 0.26f, 0.17f));
            for (int i = 0; i < 6; i++)
            {
                float a = i * (Mathf.PI / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                float ech = (i % 2 == 0) ? 1.0f : 0.78f;
                AjouterFeuille(Vector3.up * 0.54f, d, 1.15f * ech, 0.46f, 0.52f * ech, 0.24f, cFeuille, cFeuille * 1.24f);
            }
            for (int b = 0; b < 5; b++)
            {
                float a = b * (Mathf.PI * 2f / 5f) + 0.35f;
                float distB = b == 0 ? 0.10f : 0.40f;
                Vector3 pb = new Vector3(Mathf.Cos(a) * distB, 0.88f + 0.14f * (b % 2), Mathf.Sin(a) * distB);
                AjouterCouronne(pb, 0.24f, 0.28f, 6, a, cBaie);
            }
        }

        private void ConstruireChampignon(Color cChapeau)
        {
            Color pied = new Color(0.84f, 0.78f, 0.68f);
            AjouterPrisme(Vector3.zero, 0.13f, 0.10f, 0.70f, 6, 0f, pied);
            AjouterCouronne(Vector3.up * 0.74f, 0.52f, 0.34f, 8, 0f, cChapeau);
            Vector3 off1 = new Vector3(0.42f, 0f, 0.20f);
            AjouterPrisme(off1, 0.09f, 0.07f, 0.46f, 5, 0.4f, pied * 0.94f);
            AjouterCouronne(off1 + Vector3.up * 0.50f, 0.34f, 0.24f, 7, 0.4f, cChapeau * 0.94f);
            Vector3 off2 = new Vector3(-0.30f, 0f, 0.24f);
            AjouterPrisme(off2, 0.07f, 0.05f, 0.34f, 5, 1.1f, pied * 0.88f);
            AjouterCouronne(off2 + Vector3.up * 0.37f, 0.26f, 0.19f, 6, 1.1f, cChapeau * 0.88f);
        }

        private void ConstruireCactusFleuri(Color cFleur)
        {
            Color cCact = new Color(0.20f, 0.48f, 0.25f);
            AjouterCouronne(Vector3.up * 0.52f, 0.48f, 1.04f, 6, 0f, cCact);
            AjouterCouronne(new Vector3(0.40f, 1.08f, 0f), 0.36f, 0.74f, 6, 0.3f, cCact * 1.08f);
            AjouterCouronne(new Vector3(0.40f, 1.56f, 0f), 0.28f, 0.30f, 6, 0f, cFleur);
            AjouterCouronne(new Vector3(-0.24f, 1.12f, 0.12f), 0.22f, 0.24f, 6, 0.5f, cFleur);
        }

        private void ConstruireBaiesPolaires(Color cBaie)
        {
            Color cFeuille = new Color(0.16f, 0.34f, 0.32f);
            Color cPointe = new Color(0.48f, 0.66f, 0.66f);
            for (int i = 0; i < 4; i++)
            {
                float a = i * (Mathf.PI * 0.5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuille(Vector3.zero, d, 1.05f, 0.42f, 0.48f, 0.20f, cFeuille, cPointe);
            }
            for (int b = 0; b < 3; b++)
            {
                float a = b * (Mathf.PI * 2f / 3f) + 0.4f;
                Vector3 pb = new Vector3(Mathf.Cos(a) * 0.34f, 0.50f + 0.12f * (b % 2), Mathf.Sin(a) * 0.34f);
                AjouterCouronne(pb, 0.26f, 0.28f, 6, a, cBaie);
            }
        }

        private void ConstruireFleurTropicale(Color cFleur)
        {
            Color cFeuille = new Color(0.15f, 0.50f, 0.25f);
            for (int i = 0; i < 3; i++)
            {
                float a = i * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuille(Vector3.zero, d, 1.25f, 0.56f, 0.58f, 0.26f, cFeuille, cFeuille * 1.22f);
            }
            Vector3 coeur = Vector3.up * 0.72f;
            for (int i = 0; i < 5; i++)
            {
                float a = i * (Mathf.PI * 2f / 5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuille(coeur, d, 0.76f, 0.42f, 0.30f, 0.14f, cFleur, Color.Lerp(cFleur, Color.white, 0.26f));
            }
            AjouterCouronne(coeur + Vector3.up * 0.14f, 0.26f, 0.22f, 6, 0f, new Color(0.96f, 0.84f, 0.30f));
        }

        private void ConstruireNenuphar()
        {
            AjouterCouronne(Vector3.up * 0.02f, 0.68f, 0.05f, 8, 0f, new Color(0.16f, 0.38f, 0.22f));
        }

        private void ConstruireAlgueKelpUnitaire()
        {
            Color cBase = new Color(0.08f, 0.24f, 0.18f);
            Color cHaut = new Color(0.20f, 0.46f, 0.30f);
            for (int i = 0; i < 3; i++)
            {
                float a = i * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuille(d * 0.12f, d, 0.32f, 0.22f, 1.0f, 0.10f, cBase, cHaut);
            }
        }

        private void AjouterFeuille(Vector3 basePt, Vector3 dirHoriz, float longueur, float largeur, float hauteur, float retombe, Color cBase, Color cPointe)
        {
            Vector3 lat1 = new Vector3(-dirHoriz.z, 0f, dirHoriz.x) * (largeur * 0.40f);
            Vector3 lat2 = lat1 * 0.68f;
            Vector3 p1 = basePt + dirHoriz * (longueur * 0.34f) + Vector3.up * (hauteur * 0.78f);
            Vector3 p2 = basePt + dirHoriz * (longueur * 0.70f) + Vector3.up * (hauteur * 0.98f - retombe * 0.28f);
            Vector3 pTip = basePt + dirHoriz * longueur + Vector3.up * Mathf.Max(0.03f, hauteur - retombe);
            Color cMil = Color.Lerp(cBase, cPointe, 0.52f);
            AjouterTriangleDouble(basePt, p1 + lat1, p1 - lat1, cBase * 0.86f);
            AjouterTriangleDouble(p1 - lat1, p1 + lat1, p2 + lat2, cMil);
            AjouterTriangleDouble(p1 - lat1, p2 + lat2, p2 - lat2, cMil);
            AjouterTriangleDouble(p2 - lat2, p2 + lat2, pTip, cPointe);
        }

        private void AjouterPrisme(Vector3 baseCentre, float rBas, float rHaut, float hauteur, int cotes, float rot, Color c)
        {
            int b = som.Count;
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                Vector3 n = new Vector3(ca, 0.15f, sa).normalized;
                som.Add(baseCentre + new Vector3(ca * rBas, 0f, sa * rBas));
                nor.Add(n); col.Add(c * 0.82f); uv.Add(Vector2.zero);
                som.Add(baseCentre + new Vector3(ca * rHaut, hauteur, sa * rHaut));
                nor.Add(n); col.Add(c); uv.Add(Vector2.zero);
            }
            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                int b0 = b + i * 2, t0 = b0 + 1, b1 = b + next * 2, t1 = b1 + 1;
                idx.Add(t0); idx.Add(t1); idx.Add(b1);
                idx.Add(t0); idx.Add(b1); idx.Add(b0);
            }
        }

        private void AjouterCone(Vector3 baseCentre, float r, float hauteur, int cotes, float rot, Color c)
        {
            int b = som.Count;
            som.Add(baseCentre + Vector3.up * hauteur);
            nor.Add(Vector3.up); col.Add(Color.Lerp(c, Color.white, 0.14f)); uv.Add(Vector2.zero);
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                som.Add(baseCentre + new Vector3(ca * r, 0f, sa * r));
                nor.Add(new Vector3(ca, 0.55f, sa).normalized);
                col.Add(c * 0.86f); uv.Add(Vector2.zero);
            }
            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                idx.Add(b); idx.Add(b + 1 + next); idx.Add(b + 1 + i);
            }
        }

        private void AjouterCouronne(Vector3 centre, float r, float h, int cotes, float rot, Color c)
        {
            int b = som.Count;
            float demiH = h * 0.5f;
            som.Add(centre + Vector3.up * demiH);
            nor.Add(Vector3.up); col.Add(Color.Lerp(c, Color.white, 0.15f)); uv.Add(Vector2.zero);
            som.Add(centre - Vector3.up * demiH);
            nor.Add(Vector3.down); col.Add(c * 0.68f); uv.Add(Vector2.zero);
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                som.Add(centre + new Vector3(ca * r, 0f, sa * r));
                nor.Add(new Vector3(ca, 0.35f, sa).normalized);
                col.Add(c); uv.Add(Vector2.zero);
            }
            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                int m0 = b + 2 + i, m1 = b + 2 + next;
                idx.Add(b); idx.Add(m1); idx.Add(m0);
                idx.Add(b + 1); idx.Add(m0); idx.Add(m1);
            }
        }

        private void AjouterBlocRocheux(Vector3 baseCentre, float rBas, float rHaut, float hauteur, int cotes, float rot, Color c)
        {
            int b = som.Count;
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                float asym = 0.78f + 0.36f * Mathf.Abs(Mathf.Sin(a * 2.3f + rot));
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                Vector3 n = new Vector3(ca, 0.35f, sa).normalized;
                som.Add(baseCentre + new Vector3(ca * rBas * asym, 0f, sa * rBas * asym));
                nor.Add(n); col.Add(c * 0.78f); uv.Add(Vector2.zero);
                float hVar = hauteur * (0.85f + 0.25f * Mathf.Cos(a * 1.7f));
                som.Add(baseCentre + new Vector3(ca * rHaut * asym, hVar, sa * rHaut * asym));
                nor.Add(n); col.Add(c); uv.Add(Vector2.zero);
            }
            int iTop = som.Count;
            som.Add(baseCentre + Vector3.up * (hauteur * 1.06f));
            nor.Add(Vector3.up); col.Add(Color.Lerp(c, Color.white, 0.08f)); uv.Add(Vector2.zero);
            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                int b0 = b + i * 2, t0 = b0 + 1, b1 = b + next * 2, t1 = b1 + 1;
                idx.Add(t0); idx.Add(t1); idx.Add(b1);
                idx.Add(t0); idx.Add(b1); idx.Add(b0);
                idx.Add(iTop); idx.Add(t1); idx.Add(t0);
            }
        }

        private void AjouterBlocGlace(Vector3 baseCentre, float rBas, float rHaut, float hauteur, float inclinaison, float rot, Color cFlanc, Color cSommet)
        {
            const int cotes = 6;
            Vector3 decalSommet = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot)) * (rBas * inclinaison);
            int b = som.Count;
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                float asym = 0.68f + 0.48f * Mathf.Abs(Mathf.Sin(a * 1.9f + rot * 1.3f));
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                Vector3 n = new Vector3(ca, 0.22f, sa).normalized;
                som.Add(baseCentre + new Vector3(ca * rBas * asym, -hauteur * 0.20f, sa * rBas * asym));
                nor.Add(n); col.Add(cFlanc * 0.76f); uv.Add(Vector2.zero);
                float hBord = hauteur * (0.76f + 0.30f * Mathf.Cos(a - rot));
                som.Add(baseCentre + decalSommet + new Vector3(ca * rHaut * asym, hBord, sa * rHaut * asym));
                nor.Add(n); col.Add(cFlanc); uv.Add(Vector2.zero);
            }
            int iTop = som.Count;
            som.Add(baseCentre + decalSommet + Vector3.up * (hauteur * 1.02f));
            nor.Add(Vector3.up); col.Add(cSommet); uv.Add(Vector2.zero);
            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                int b0 = b + i * 2, t0 = b0 + 1, b1 = b + next * 2, t1 = b1 + 1;
                idx.Add(t0); idx.Add(t1); idx.Add(b1);
                idx.Add(t0); idx.Add(b1); idx.Add(b0);
                idx.Add(iTop); idx.Add(t1); idx.Add(t0);
            }
        }

        private void AjouterTriangleDouble(Vector3 a, Vector3 b, Vector3 c, Color coul)
        {
            Vector3 n = Vector3.Cross(b - a, c - a).normalized;
            if (n.sqrMagnitude < 0.01f) n = Vector3.up;
            int k = som.Count;
            som.Add(a); som.Add(b); som.Add(c);
            nor.Add(n); nor.Add(n); nor.Add(n);
            col.Add(coul); col.Add(coul); col.Add(coul);
            uv.Add(Vector2.zero); uv.Add(Vector2.zero); uv.Add(Vector2.zero);
            idx.Add(k); idx.Add(k + 1); idx.Add(k + 2);

            int k2 = som.Count;
            som.Add(a); som.Add(c); som.Add(b);
            nor.Add(-n); nor.Add(-n); nor.Add(-n);
            col.Add(coul * 0.86f); col.Add(coul * 0.86f); col.Add(coul * 0.86f);
            uv.Add(Vector2.zero); uv.Add(Vector2.zero); uv.Add(Vector2.zero);
            idx.Add(k2); idx.Add(k2 + 1); idx.Add(k2 + 2);
        }
    }
}
