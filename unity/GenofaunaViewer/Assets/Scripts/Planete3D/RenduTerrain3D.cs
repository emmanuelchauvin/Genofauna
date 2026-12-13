// Générateur de relief 3D, hydrologie, fourrés 3D, ponts inter-îlots et
// atmosphère jour/nuit pour la scène Planete3D (étape 8b.1).
//
// Lit directement la carte d'altitude déterministe du cœur Rust (`TerrainIlot`)
// pour bâtir 4 îlots 3D sculptés + leurs plans d'eau (lacs, rivière, oasis,
// océan environnant) + les murs 3D des fourrés + les ponts dynamiques.

using System.Collections.Generic;
using Genofauna.Continent;
using UnityEngine;
using UnityEngine.Rendering;

namespace Genofauna.Planete3D
{
    public class RenduTerrain3D : MonoBehaviour
    {
        private static readonly int IdSoleilDir = Shader.PropertyToID("_GfSoleilDir");
        private static readonly int IdSoleilCouleur = Shader.PropertyToID("_GfSoleilCouleur");
        private static readonly int IdCielCouleur = Shader.PropertyToID("_GfCielCouleur");
        private static readonly int IdSolCouleur = Shader.PropertyToID("_GfSolCouleur");
        private static readonly int IdBrouillardCouleur = Shader.PropertyToID("_GfBrouillardCouleur");
        private static readonly int IdBrouillardDensite = Shader.PropertyToID("_GfBrouillardDensite");

        public Material materiauTerrain;
        public Material materiauEau;

        public float LargeurIlot { get; private set; } = 400f;
        public float HauteurIlot { get; private set; } = 400f;
        public float EcartIlots { get; private set; } = 32f;

        private MeshFilter filtreTerrain;
        private MeshFilter filtreEau;
        private MeshFilter filtrePonts;
        private Mesh maillageTerrain;
        private Mesh maillageEau;
        private Mesh maillagePonts;

        private readonly List<Vector3> pSom = new List<Vector3>(2048);
        private readonly List<Vector3> pNor = new List<Vector3>(2048);
        private readonly List<Color> pCol = new List<Color>(2048);
        private readonly List<Vector2> pUv = new List<Vector2>(2048);
        private readonly List<int> pIdx = new List<int>(4096);

        private void EnsureMeshes()
        {
            if (filtreTerrain == null)
            {
                filtreTerrain = CreerEnfantMaillage("ReliefContinent", materiauTerrain, out maillageTerrain);
                filtreEau = CreerEnfantMaillage("EauContinent", materiauEau, out maillageEau);
                filtrePonts = CreerEnfantMaillage("PontsEtPassages", materiauTerrain, out maillagePonts);
            }
        }

        private MeshFilter CreerEnfantMaillage(string nom, Material mat, out Mesh mesh)
        {
            var existant = transform.Find(nom);
            GameObject go = existant != null ? existant.gameObject : new GameObject(nom);
            go.transform.SetParent(transform, false);
            var mf = go.GetComponent<MeshFilter>();
            if (mf == null) mf = go.AddComponent<MeshFilter>();
            var mr = go.GetComponent<MeshRenderer>();
            if (mr == null) mr = go.AddComponent<MeshRenderer>();
            if (mat != null) mr.sharedMaterial = mat;
            mesh = new Mesh { name = nom, indexFormat = IndexFormat.UInt32 };
            mesh.MarkDynamic();
            mf.sharedMesh = mesh;
            return mf;
        }

        public Vector3 OrigineIlot(int rang)
        {
            int col = rang % 2;
            int lig = rang / 2;
            return new Vector3(
                col * (LargeurIlot + EcartIlots),
                0f,
                lig * (HauteurIlot + EcartIlots));
        }

        public Bounds LimitesContinent()
        {
            float totX = 2f * LargeurIlot + EcartIlots;
            float totZ = 2f * HauteurIlot + EcartIlots;
            return new Bounds(new Vector3(totX * 0.5f, 4f, totZ * 0.5f), new Vector3(totX, 40f, totZ));
        }

        public void Effacer()
        {
            if (maillageTerrain != null) maillageTerrain.Clear();
            if (maillageEau != null) maillageEau.Clear();
            if (maillagePonts != null) maillagePonts.Clear();
        }

        /// <summary>Construit une seule fois les 4 terrains 3D, les plans d'eau et les fourrés.</summary>
        public void ConstruireContinent(ArchipelNatif archipel, GfStatIlot[] stats)
        {
            EnsureMeshes();
            if (archipel == null || stats == null || stats.Length == 0)
            {
                Effacer();
                return;
            }

            LargeurIlot = Mathf.Max(50f, stats[0].Largeur);
            HauteurIlot = Mathf.Max(50f, stats[0].Hauteur);
            EcartIlots = Mathf.Max(16f, LargeurIlot * 0.075f);

            var som = new List<Vector3>(32768);
            var nor = new List<Vector3>(32768);
            var col = new List<Color>(32768);
            var uv = new List<Vector2>(32768);
            var idx = new List<int>(131072);

            var eauSom = new List<Vector3>(1024);
            var eauCol = new List<Color>(1024);
            var eauIdx = new List<int>(2048);

            // Grand océan calme autour et sous les 4 îlots (diorama insulaire).
            float totX = 2f * LargeurIlot + EcartIlots;
            float totZ = 2f * HauteurIlot + EcartIlots;
            float marge = Mathf.Max(360f, totX * 0.65f);
            AjouterPlanEau(eauSom, eauCol, eauIdx,
                -marge, -marge, totX + marge, totZ + marge, -0.35f,
                new Color(0.75f, 0.85f, 0.96f, 0.94f));

            for (int r = 0; r < archipel.NombreIlots && r < stats.Length; r++)
            {
                Vector3 orig = OrigineIlot(r);
                TerrainIlot t = archipel.TerrainsParIlot[r];
                float l = stats[r].Largeur;
                float h = stats[r].Hauteur;
                string nom = archipel.NomsIlots[r].ToLowerInvariant();

                ConstruireIlot(som, nor, col, uv, idx, orig, l, h, t, nom, stats[r].CoutFroidNord);

                // Plan d'eau interne de l'îlot (lac, rivière, oasis) si le terrain a de l'eau.
                if (t != null && t.Actif)
                {
                    Color teinteEau = nom.Contains("polaire")
                        ? new Color(0.82f, 0.92f, 1.0f, 0.88f)
                        : nom.Contains("aride")
                            ? new Color(0.65f, 0.98f, 0.92f, 0.86f)
                            : new Color(0.88f, 0.98f, 1.0f, 0.86f);
                    AjouterPlanEau(eauSom, eauCol, eauIdx,
                        orig.x + 1f, orig.z + 1f, orig.x + l - 1f, orig.z + h - 1f,
                        t.NiveauEau, teinteEau);
                }

                // Murs 3D des fourrés (forêt).
                float[] obs = archipel.ObstaclesParIlot[r];
                if (obs != null && obs.Length >= 4)
                {
                    Color cMur = new Color(0.32f, 0.44f, 0.22f);
                    for (int k = 0; k + 3 < obs.Length; k += 4)
                    {
                        float x0 = obs[k];
                        float y0 = obs[k + 1];
                        float x1 = obs[k + 2];
                        float y1 = obs[k + 3];
                        float baseY = t != null && t.Actif
                            ? t.Hauteur(0.5f * (x0 + x1), 0.5f * (y0 + y1), l, h) - 0.8f
                            : 0f;
                        AjouterBoite(som, nor, col, uv, idx,
                            new Vector3(orig.x + x0, baseY, orig.z + y0),
                            new Vector3(orig.x + x1, baseY + 5.2f, orig.z + y1),
                            cMur, 0f);
                    }
                }
            }

            maillageTerrain.Clear();
            maillageTerrain.SetVertices(som);
            maillageTerrain.SetNormals(nor);
            maillageTerrain.SetColors(col);
            maillageTerrain.SetUVs(0, uv);
            maillageTerrain.SetTriangles(idx, 0, true);
            maillageTerrain.RecalculateBounds();

            maillageEau.Clear();
            maillageEau.SetVertices(eauSom);
            maillageEau.SetColors(eauCol);
            maillageEau.SetTriangles(eauIdx, 0, true);
            maillageEau.RecalculateBounds();
        }

        private static void ConstruireIlot(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 orig, float l, float h, TerrainIlot terrain, string nom, float froidNord)
        {
            bool actif = terrain != null && terrain.Actif;
            int res = actif ? terrain.Resolution : 16;
            int cote = res + 1;
            float dx = l / res;
            float dz = h / res;
            float eau = actif ? terrain.NiveauEau : -5f;
            float hmax = actif ? Mathf.Max(1f, terrain.HauteurMax) : 10f;

            var grilleH = new float[cote * cote];
            for (int iz = 0; iz < cote; iz++)
            {
                for (int ix = 0; ix < cote; ix++)
                {
                    grilleH[iz * cote + ix] = actif ? terrain.Hauteurs[iz * cote + ix] : 0.6f;
                }
            }

            int baseIdx = som.Count;
            for (int iz = 0; iz < cote; iz++)
            {
                float v = (float)iz / res;
                float wz = orig.z + iz * dz;
                for (int ix = 0; ix < cote; ix++)
                {
                    float u = (float)ix / res;
                    float wx = orig.x + ix * dx;
                    float alt = grilleH[iz * cote + ix];

                    // Normale analytique par différences centrées pour un éclairage 3D net.
                    int xm = Mathf.Max(0, ix - 1);
                    int xp = Mathf.Min(res, ix + 1);
                    int zm = Mathf.Max(0, iz - 1);
                    int zp = Mathf.Min(res, iz + 1);
                    float dhdx = (grilleH[iz * cote + xp] - grilleH[iz * cote + xm]) / ((xp - xm) * dx);
                    float dhdz = (grilleH[zp * cote + ix] - grilleH[zm * cote + ix]) / ((zp - zm) * dz);
                    Vector3 n = new Vector3(-dhdx, 1f, -dhdz).normalized;

                    float fert = (actif && terrain.Fertilites != null && terrain.Fertilites.Length == cote * cote)
                        ? terrain.Fertilites[iz * cote + ix]
                        : 0.5f;
                    Color c = CouleurTerrain(nom, u, v, alt, eau, hmax, n.y, froidNord, fert);

                    som.Add(new Vector3(wx, alt, wz));
                    nor.Add(n);
                    col.Add(c);
                    uv.Add(Vector2.zero);
                }
            }

            // Triangles horaires vus de +Y (normale +Y, face visible avec Cull Back).
            for (int iz = 0; iz < res; iz++)
            {
                for (int ix = 0; ix < res; ix++)
                {
                    int i00 = baseIdx + iz * cote + ix;
                    int i10 = i00 + 1;
                    int i01 = i00 + cote;
                    int i11 = i01 + 1;
                    idx.Add(i00); idx.Add(i01); idx.Add(i11);
                    idx.Add(i00); idx.Add(i11); idx.Add(i10);
                }
            }

            // Socle côtier (falaises plongeant dans l'océan sur les 4 bords de l'îlot).
            Color cSocle = new Color(0.24f, 0.22f, 0.20f);
            float yBas = -7f;
            // Sud (iz = 0, normale -Z)
            for (int ix = 0; ix < res; ix++)
            {
                AjouterQuadJupe(som, nor, col, uv, idx,
                    new Vector3(orig.x + ix * dx, grilleH[ix], orig.z),
                    new Vector3(orig.x + (ix + 1) * dx, grilleH[ix + 1], orig.z),
                    yBas, Vector3.back, cSocle);
            }
            // Nord (iz = res, normale +Z)
            for (int ix = 0; ix < res; ix++)
            {
                int row = res * cote;
                AjouterQuadJupe(som, nor, col, uv, idx,
                    new Vector3(orig.x + (ix + 1) * dx, grilleH[row + ix + 1], orig.z + h),
                    new Vector3(orig.x + ix * dx, grilleH[row + ix], orig.z + h),
                    yBas, Vector3.forward, cSocle);
            }
            // Ouest (ix = 0, normale -X)
            for (int iz = 0; iz < res; iz++)
            {
                AjouterQuadJupe(som, nor, col, uv, idx,
                    new Vector3(orig.x, grilleH[(iz + 1) * cote], orig.z + (iz + 1) * dz),
                    new Vector3(orig.x, grilleH[iz * cote], orig.z + iz * dz),
                    yBas, Vector3.left, cSocle);
            }
            // Est (ix = res, normale +X)
            for (int iz = 0; iz < res; iz++)
            {
                AjouterQuadJupe(som, nor, col, uv, idx,
                    new Vector3(orig.x + l, grilleH[iz * cote + res], orig.z + iz * dz),
                    new Vector3(orig.x + l, grilleH[(iz + 1) * cote + res], orig.z + (iz + 1) * dz),
                    yBas, Vector3.right, cSocle);
            }
        }

        private static Color CouleurTerrain(
            string nom, float u, float v, float alt, float eau, float hmax, float ny, float froidNord, float fertilite)
        {
            // Fond sous-marin (lac, rivière, oasis).
            if (alt < eau)
            {
                float prof = Mathf.Clamp01((eau - alt) / 4.5f);
                return Color.Lerp(new Color(0.42f, 0.44f, 0.34f), new Color(0.08f, 0.16f, 0.24f), prof);
            }

            float auDessus = alt - eau;
            float ratioAlt = Mathf.Clamp01(auDessus / hmax);
            float pente = Mathf.Clamp01((0.96f - ny) * 5.2f);

            Color plaineSeche, prairieFertile, colline, roche, sommet;
            if (nom.Contains("savane"))
            {
                plaineSeche = new Color(0.62f, 0.53f, 0.30f);
                prairieFertile = new Color(0.28f, 0.54f, 0.22f);
                colline = new Color(0.56f, 0.43f, 0.23f);
                roche = new Color(0.38f, 0.33f, 0.28f);
                sommet = new Color(0.56f, 0.50f, 0.43f);
            }
            else if (nom.Contains("foret"))
            {
                plaineSeche = new Color(0.28f, 0.35f, 0.22f);
                prairieFertile = new Color(0.14f, 0.48f, 0.22f);
                colline = new Color(0.18f, 0.28f, 0.18f);
                roche = new Color(0.30f, 0.32f, 0.30f);
                sommet = new Color(0.46f, 0.48f, 0.45f);
            }
            else if (nom.Contains("polaire"))
            {
                plaineSeche = new Color(0.36f, 0.43f, 0.50f);
                prairieFertile = new Color(0.24f, 0.46f, 0.36f);
                colline = new Color(0.44f, 0.52f, 0.61f);
                roche = new Color(0.26f, 0.31f, 0.38f);
                sommet = new Color(0.84f, 0.90f, 0.96f);
            }
            else // aride
            {
                plaineSeche = new Color(0.68f, 0.47f, 0.27f);
                prairieFertile = new Color(0.24f, 0.56f, 0.26f); // oasis et canyons fertiles !
                colline = new Color(0.58f, 0.34f, 0.19f);
                roche = new Color(0.44f, 0.22f, 0.15f);
                sommet = new Color(0.68f, 0.48f, 0.32f);
            }

            // Teinte pilotée par la carte de fertilité réelle du cœur Rust (patchs/enclaves/berges).
            float tFert = Mathf.SmoothStep(0.18f, 0.85f, fertilite);
            Color baseSol = Color.Lerp(plaineSeche, prairieFertile, tFert);
            Color c = Color.Lerp(baseSol, colline, Mathf.SmoothStep(0.12f, 0.55f, ratioAlt) * (1f - tFert * 0.5f));

            // Falaises rocheuses sur pentes raides (signale les zones impraticables).
            c = Color.Lerp(c, roche, Mathf.SmoothStep(0.15f, 0.72f, pente));

            // Neige / crêtes en haute altitude.
            float seuilSommet = nom.Contains("polaire") ? 0.36f : 0.62f;
            if (ratioAlt > seuilSommet)
            {
                float tSom = Mathf.Clamp01((ratioAlt - seuilSommet) / (1f - seuilSommet));
                c = Color.Lerp(c, sommet, Mathf.SmoothStep(0f, 1f, tSom));
            }

            // Givre au nord de l'îlot polaire.
            if (froidNord > 0f && v > 0.52f)
            {
                float givre = Mathf.SmoothStep(0.52f, 0.92f, v);
                c = Color.Lerp(c, new Color(0.76f, 0.86f, 0.96f), givre * 0.52f);
            }

            // Légère micro-variation déterministe pour casser l'aspect lisse.
            float grain = (Mathf.Sin(u * 91.3f + v * 53.7f) * 0.5f + 0.5f - 0.5f) * 0.045f;
            return new Color(
                Mathf.Clamp01(c.r + grain),
                Mathf.Clamp01(c.g + grain),
                Mathf.Clamp01(c.b + grain),
                1f);
        }

        /// <summary>Met à jour les ponts / détroits 3D entre les 4 îlots selon les passages ouverts.</summary>
        public void MettreAJourPonts(GfLienFrontiere[][] liensParIlot, int[] nbLiensParIlot)
        {
            EnsureMeshes();
            pSom.Clear(); pNor.Clear(); pCol.Clear(); pUv.Clear(); pIdx.Clear();

            if (liensParIlot == null || nbLiensParIlot == null)
            {
                maillagePonts.Clear();
                return;
            }

            for (int r = 0; r < liensParIlot.Length && r < nbLiensParIlot.Length; r++)
            {
                Vector3 orig = OrigineIlot(r);
                GfLienFrontiere[] liens = liensParIlot[r];
                int nb = nbLiensParIlot[r];
                for (int k = 0; k < nb; k++)
                {
                    GfLienFrontiere ln = liens[k];
                    // On dessine chaque pont une seule fois (depuis le plus petit rang).
                    if (ln.VersIlot <= (uint)r) continue;
                    bool ouvert = ln.Ouvert != 0;
                    bool cyclique = ln.Cyclique != 0;
                    if (!ouvert && !cyclique) continue;

                    Color c = cyclique
                        ? (ouvert ? new Color(0.24f, 0.88f, 0.98f) : new Color(0.18f, 0.25f, 0.34f))
                        : new Color(0.28f, 0.58f, 0.52f);
                    float emissif = (cyclique && ouvert) ? 0.65f : 0.05f;
                    float yHaut = ouvert ? 1.55f : 0.15f;

                    // 0 = Nord, 1 = Sud, 2 = Est, 3 = Ouest
                    if (ln.BordDepart == 2) // Est -> voisin à droite
                    {
                        float z0 = orig.z + ln.TMin * HauteurIlot;
                        float z1 = orig.z + ln.TMax * HauteurIlot;
                        AjouterBoite(pSom, pNor, pCol, pUv, pIdx,
                            new Vector3(orig.x + LargeurIlot - 2f, -0.5f, z0),
                            new Vector3(orig.x + LargeurIlot + EcartIlots + 2f, yHaut, z1),
                            c, emissif);
                    }
                    else if (ln.BordDepart == 0) // Nord -> voisin en haut
                    {
                        float x0 = orig.x + ln.TMin * LargeurIlot;
                        float x1 = orig.x + ln.TMax * LargeurIlot;
                        AjouterBoite(pSom, pNor, pCol, pUv, pIdx,
                            new Vector3(x0, -0.5f, orig.z + HauteurIlot - 2f),
                            new Vector3(x1, yHaut, orig.z + HauteurIlot + EcartIlots + 2f),
                            c, emissif);
                    }
                }
            }

            maillagePonts.Clear();
            maillagePonts.SetVertices(pSom);
            maillagePonts.SetNormals(pNor);
            maillagePonts.SetColors(pCol);
            maillagePonts.SetUVs(0, pUv);
            maillagePonts.SetTriangles(pIdx, 0, true);
            maillagePonts.RecalculateBounds();
        }

        /// <summary>Met à jour le soleil/lune, le ciel et le brouillard selon le cycle jour/nuit Rust.</summary>
        public void MettreAJourAtmosphere(Camera cam, float phaseJour, float lumiere)
        {
            float angle = phaseJour * Mathf.PI * 2f;
            float sinA = Mathf.Sin(angle); // +1 à midi, -1 à minuit
            float cosA = Mathf.Cos(angle);

            // Direction de la source principale : soleil le jour, lune haute la nuit.
            Vector3 dir;
            if (sinA >= -0.05f)
            {
                dir = new Vector3(cosA * 0.85f, Mathf.Max(0.18f, sinA), 0.35f).normalized;
            }
            else
            {
                dir = new Vector3(-cosA * 0.7f, Mathf.Max(0.28f, -sinA * 0.85f), -0.30f).normalized;
            }

            float jour = Mathf.Clamp01((sinA + 0.15f) / 0.85f);
            float crepuscule = Mathf.Exp(-Mathf.Pow(sinA / 0.24f, 2f));

            Color soleilJour = new Color(0.84f, 0.80f, 0.70f);
            Color soleilCrep = new Color(0.92f, 0.50f, 0.26f);
            Color luneNuit = new Color(0.28f, 0.40f, 0.64f);
            Color colSoleil = Color.Lerp(luneNuit, soleilJour, jour);
            colSoleil = Color.Lerp(colSoleil, soleilCrep, crepuscule * 0.75f);
            colSoleil *= Mathf.Lerp(0.58f, 0.95f, lumiere);

            Color cielJour = new Color(0.34f, 0.48f, 0.64f);
            Color cielCrep = new Color(0.42f, 0.28f, 0.38f);
            Color cielNuit = new Color(0.07f, 0.11f, 0.22f);
            Color colCiel = Color.Lerp(cielNuit, cielJour, jour);
            colCiel = Color.Lerp(colCiel, cielCrep, crepuscule * 0.60f);

            Color solJour = new Color(0.18f, 0.17f, 0.15f);
            Color solNuit = new Color(0.05f, 0.07f, 0.13f);
            Color colSol = Color.Lerp(solNuit, solJour, jour);

            Color fondJour = new Color(0.28f, 0.48f, 0.70f);
            Color fondCrep = new Color(0.34f, 0.20f, 0.28f);
            Color fondNuit = new Color(0.03f, 0.05f, 0.11f);
            Color colFond = Color.Lerp(fondNuit, fondJour, jour);
            colFond = Color.Lerp(colFond, fondCrep, crepuscule * 0.65f);

            Shader.SetGlobalVector(IdSoleilDir, new Vector4(dir.x, dir.y, dir.z, 0f));
            Shader.SetGlobalColor(IdSoleilCouleur, colSoleil);
            Shader.SetGlobalColor(IdCielCouleur, colCiel);
            Shader.SetGlobalColor(IdSolCouleur, colSol);
            Shader.SetGlobalColor(IdBrouillardCouleur, colFond);
            Shader.SetGlobalFloat(IdBrouillardDensite, 0.00032f);

            if (cam != null)
            {
                cam.backgroundColor = colFond;
            }
        }

        private static void AjouterPlanEau(
            List<Vector3> som, List<Color> col, List<int> idx,
            float x0, float z0, float x1, float z1, float y, Color c)
        {
            int b = som.Count;
            som.Add(new Vector3(x0, y, z0));
            som.Add(new Vector3(x0, y, z1));
            som.Add(new Vector3(x1, y, z1));
            som.Add(new Vector3(x1, y, z0));
            col.Add(c); col.Add(c); col.Add(c); col.Add(c);
            idx.Add(b); idx.Add(b + 1); idx.Add(b + 2);
            idx.Add(b); idx.Add(b + 2); idx.Add(b + 3);
        }

        private static void AjouterQuadJupe(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 aHaut, Vector3 bHaut, float yBas, Vector3 n, Color c)
        {
            int b = som.Count;
            som.Add(aHaut);
            som.Add(bHaut);
            som.Add(new Vector3(bHaut.x, yBas, bHaut.z));
            som.Add(new Vector3(aHaut.x, yBas, aHaut.z));
            for (int i = 0; i < 4; i++) { nor.Add(n); col.Add(c); uv.Add(Vector2.zero); }
            idx.Add(b); idx.Add(b + 1); idx.Add(b + 2);
            idx.Add(b); idx.Add(b + 2); idx.Add(b + 3);
        }

        private static void AjouterBoite(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 min, Vector3 max, Color c, float emissif)
        {
            Vector2 e = new Vector2(emissif, 0f);
            Vector3 p000 = new Vector3(min.x, min.y, min.z);
            Vector3 p100 = new Vector3(max.x, min.y, min.z);
            Vector3 p010 = new Vector3(min.x, max.y, min.z);
            Vector3 p110 = new Vector3(max.x, max.y, min.z);
            Vector3 p001 = new Vector3(min.x, min.y, max.z);
            Vector3 p101 = new Vector3(max.x, min.y, max.z);
            Vector3 p011 = new Vector3(min.x, max.y, max.z);
            Vector3 p111 = new Vector3(max.x, max.y, max.z);

            AjouterFace(som, nor, col, uv, idx, p010, p011, p111, p110, Vector3.up, c, e);      // Haut
            AjouterFace(som, nor, col, uv, idx, p000, p010, p110, p100, Vector3.back, c, e);    // Sud
            AjouterFace(som, nor, col, uv, idx, p101, p111, p011, p001, Vector3.forward, c, e); // Nord
            AjouterFace(som, nor, col, uv, idx, p001, p011, p010, p000, Vector3.left, c, e);    // Ouest
            AjouterFace(som, nor, col, uv, idx, p100, p110, p111, p101, Vector3.right, c, e);   // Est
        }

        private static void AjouterFace(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 a, Vector3 b, Vector3 c, Vector3 d, Vector3 n, Color coul, Vector2 e)
        {
            int k = som.Count;
            som.Add(a); som.Add(b); som.Add(c); som.Add(d);
            nor.Add(n); nor.Add(n); nor.Add(n); nor.Add(n);
            col.Add(coul); col.Add(coul); col.Add(coul); col.Add(coul);
            uv.Add(e); uv.Add(e); uv.Add(e); uv.Add(e);
            idx.Add(k); idx.Add(k + 1); idx.Add(k + 2);
            idx.Add(k); idx.Add(k + 2); idx.Add(k + 3);
        }
    }
}
