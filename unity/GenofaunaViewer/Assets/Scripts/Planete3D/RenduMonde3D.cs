// Rendu 3D batché des créatures, granules, cônes de vision, traces et zones
// fertiles saisonnières sur le relief 3D (étape 8b.1).
//
// Tout le vivant tient dans deux maillages dynamiques (IndexFormat.UInt32) :
// 1. Opaque (Genofauna/Monde3D) : corps 3D sculptés, museaux/mâchoires, yeux
//    lumineux la nuit (vision_nocturne), crêtes CTRNN, plantes et carcasses ;
// 2. Surcouche (Genofauna/Surcouche3D) : zones fertiles drapées sur le relief,
//    cônes de vue 3D et trace de la créature sélectionnée.

using System.Collections.Generic;
using Genofauna.Continent;
using UnityEngine;
using UnityEngine.Rendering;

namespace Genofauna.Planete3D
{
    public enum ModeCouleur3D
    {
        Regime,
        Energie,
        Peur,
        Fatigue,
        Nocturne,
        Origine
    }

    public sealed class EtatIlot3D
    {
        public int Rang;
        public string Nom;
        public GfStatIlot Stats;
        public GfLienFrontiere[] Liens;
        public int NbLiens;
        public GfCreature[] Creatures;
        public int NbCreatures;
        public GfGranule[] Granules;
        public int NbGranules;
        public TerrainIlot Terrain;
    }

    public class RenduMonde3D : MonoBehaviour
    {
        public Material materiauOpaque;
        public Material materiauSurcouche;
        public ModeCouleur3D modeCouleur = ModeCouleur3D.Regime;
        public bool afficherSaisons = true;

        private Mesh maillageOpaque;
        private Mesh maillageSurcouche;

        private readonly List<Vector3> oSom = new List<Vector3>(131072);
        private readonly List<Vector3> oNor = new List<Vector3>(131072);
        private readonly List<Color> oCol = new List<Color>(131072);
        private readonly List<Vector2> oUv = new List<Vector2>(131072);
        private readonly List<int> oIdx = new List<int>(262144);

        private readonly List<Vector3> sSom = new List<Vector3>(8192);
        private readonly List<Color> sCol = new List<Color>(8192);
        private readonly List<int> sIdx = new List<int>(16384);

        private static readonly Color[] PaletteOrigine =
        {
            new Color(0.95f, 0.78f, 0.24f), // savane
            new Color(0.28f, 0.85f, 0.44f), // foret
            new Color(0.36f, 0.74f, 0.98f), // polaire
            new Color(0.95f, 0.46f, 0.24f), // aride
        };

        // 6 directions sur le cercle unité (hexagone sculpté pour corps 3D fluide à 120+ FPS).
        private static readonly float[] Cos6 = { 1f, 0.5f, -0.5f, -1f, -0.5f, 0.5f };
        private static readonly float[] Sin6 = { 0f, 0.8660254f, 0.8660254f, 0f, -0.8660254f, -0.8660254f };

        private void EnsureMeshes()
        {
            if (maillageOpaque != null) return;
            maillageOpaque = CreerEnfant("VivantOpaque3D", materiauOpaque);
            maillageSurcouche = CreerEnfant("Surcouche3D", materiauSurcouche);
        }

        private Mesh CreerEnfant(string nom, Material mat)
        {
            var existant = transform.Find(nom);
            GameObject go = existant != null ? existant.gameObject : new GameObject(nom);
            go.transform.SetParent(transform, false);
            var mf = go.GetComponent<MeshFilter>();
            if (mf == null) mf = go.AddComponent<MeshFilter>();
            var mr = go.GetComponent<MeshRenderer>();
            if (mr == null) mr = go.AddComponent<MeshRenderer>();
            if (mat != null) mr.sharedMaterial = mat;
            var mesh = new Mesh { name = nom, indexFormat = IndexFormat.UInt32 };
            mesh.MarkDynamic();
            mf.sharedMesh = mesh;
            return mesh;
        }

        public void Effacer()
        {
            if (maillageOpaque != null) maillageOpaque.Clear();
            if (maillageSurcouche != null) maillageSurcouche.Clear();
        }

        public void MettreAJour(
            RenduTerrain3D terrain3D,
            EtatIlot3D[] ilots,
            int ilotSelection,
            ulong idSelection,
            DetailCreature detailSelection,
            IReadOnlyList<Vector3> traceSelection)
        {
            EnsureMeshes();
            oSom.Clear(); oNor.Clear(); oCol.Clear(); oUv.Clear(); oIdx.Clear();
            sSom.Clear(); sCol.Clear(); sIdx.Clear();

            if (terrain3D == null || ilots == null)
            {
                Effacer();
                return;
            }

            for (int r = 0; r < ilots.Length; r++)
            {
                EtatIlot3D ilot = ilots[r];
                Vector3 orig = terrain3D.OrigineIlot(r);
                float lumiere = ilot.Stats.Lumiere > 0f ? ilot.Stats.Lumiere : 1f;

                // 1. Zone fertile saisonnière drapée sur le relief (si demandée).
                if (afficherSaisons && ilot.Stats.PeriodeSaisonNourriture > 0f)
                {
                    DessinerZoneSaison3D(orig, ilot);
                }

                // 2. Granules (touffes végétales 3D et carcasses).
                float rGran = Mathf.Max(0.45f, ilot.Stats.RayonGranule * 1.15f);
                for (int k = 0; k < ilot.NbGranules; k++)
                {
                    GfGranule g = ilot.Granules[k];
                    float wx = orig.x + g.X;
                    float wy = g.Altitude;
                    float wz = orig.z + g.Y;
                    if (g.EstCarcasse != 0)
                    {
                        float f = Mathf.Clamp01(g.Fraicheur);
                        Color cCarc = Color.Lerp(new Color(0.42f, 0.30f, 0.24f), new Color(0.84f, 0.22f, 0.20f), f);
                        AjouterPyramideGranule(wx, wy, wz, rGran * 1.3f, rGran * 0.85f, cCarc, 0f);
                    }
                    else
                    {
                        Color cPlante = new Color(0.24f, 0.84f, 0.36f);
                        AjouterPyramideGranule(wx, wy, wz, rGran, rGran * 1.45f, cPlante, 0.08f);
                    }
                }

                // 3. Créatures 3D sculptées.
                for (int k = 0; k < ilot.NbCreatures; k++)
                {
                    GfCreature c = ilot.Creatures[k];
                    bool selectionnee = r == ilotSelection && c.Id == idSelection;
                    DessinerCreature3D(orig, in c, lumiere, selectionnee);
                }

                // 4. Cônes de vision & trace 3D de la créature sélectionnée.
                if (r == ilotSelection && idSelection != 0)
                {
                    if (detailSelection != null && detailSelection.organes != null)
                    {
                        for (int k = 0; k < ilot.NbCreatures; k++)
                        {
                            if (ilot.Creatures[k].Id == idSelection)
                            {
                                DessinerConesVision3D(orig, ilot, in ilot.Creatures[k], detailSelection, lumiere);
                                break;
                            }
                        }
                    }
                    if (traceSelection != null && traceSelection.Count >= 2)
                    {
                        DessinerTrace3D(traceSelection);
                    }
                }
            }

            maillageOpaque.Clear();
            maillageOpaque.SetVertices(oSom);
            maillageOpaque.SetNormals(oNor);
            maillageOpaque.SetColors(oCol);
            maillageOpaque.SetUVs(0, oUv);
            maillageOpaque.SetTriangles(oIdx, 0, true);
            maillageOpaque.RecalculateBounds();

            maillageSurcouche.Clear();
            maillageSurcouche.SetVertices(sSom);
            maillageSurcouche.SetColors(sCol);
            maillageSurcouche.SetTriangles(sIdx, 0, true);
            maillageSurcouche.RecalculateBounds();
        }

        private void DessinerCreature3D(Vector3 orig, in GfCreature c, float lumiere, bool selectionnee)
        {
            float cx = orig.x + c.X;
            float cy = c.Altitude;
            float cz = orig.z + c.Y;
            float r = Mathf.Max(0.45f, c.Rayon);
            float cos = Mathf.Cos(c.Orientation);
            float sin = Mathf.Sin(c.Orientation);

            // Base locale : avant = (cos, 0, sin), gauche = (-sin, 0, cos).
            Color coul = CouleurCreature(in c);
            Color coulSombre = coul * 0.72f;
            Color coulClair = Color.Lerp(coul, Color.white, 0.22f);
            float emissifCorps = selectionnee ? 0.28f : 0f;

            float yBas = cy + 0.04f;
            float yTaille = cy + r * 0.44f;
            float yDos = cy + r * 1.04f;

            // 6 sommets ceinture (légèrement allongé vers l'avant pour une silhouette animale).
            int baseIdx = oSom.Count;
            // 0 : sommet dorsal
            oSom.Add(new Vector3(cx + cos * r * 0.08f, yDos, cz + sin * r * 0.08f));
            oNor.Add(Vector3.up);
            oCol.Add(coulClair);
            oUv.Add(new Vector2(emissifCorps, 0f));

            // 1..6 : anneau médian
            for (int i = 0; i < 6; i++)
            {
                float lx = Cos6[i] * r * 1.15f;
                float lz = Sin6[i] * r * 0.90f;
                float wx = cx + cos * lx - sin * lz;
                float wz = cz + sin * lx + cos * lz;
                Vector3 n = new Vector3(cos * Cos6[i] - sin * Sin6[i], 0.55f, sin * Cos6[i] + cos * Sin6[i]).normalized;
                oSom.Add(new Vector3(wx, yTaille, wz));
                oNor.Add(n);
                oCol.Add(coul);
                oUv.Add(new Vector2(emissifCorps, 0f));
            }
            // 7..12 : anneau bas ancré au sol
            for (int i = 0; i < 6; i++)
            {
                float lx = Cos6[i] * r * 0.85f;
                float lz = Sin6[i] * r * 0.68f;
                float wx = cx + cos * lx - sin * lz;
                float wz = cz + sin * lx + cos * lz;
                Vector3 n = new Vector3(cos * Cos6[i] - sin * Sin6[i], -0.25f, sin * Cos6[i] + cos * Sin6[i]).normalized;
                oSom.Add(new Vector3(wx, yBas, wz));
                oNor.Add(n);
                oCol.Add(coulSombre);
                oUv.Add(new Vector2(emissifCorps, 0f));
            }

            // Triangles horaires vus de l'extérieur :
            // Remarque : (lx = cos, lz = sin) dans le plan XZ où avant=+X, gauche=+Z -> i augmente en sens anti-horaire vu de +Y.
            // Donc pour une normale sortante vers +Y, on prend (apex, iNext, i).
            for (int i = 0; i < 6; i++)
            {
                int iNext = (i + 1) % 6;
                int m0 = baseIdx + 1 + i;
                int m1 = baseIdx + 1 + iNext;
                int b0 = baseIdx + 7 + i;
                int b1 = baseIdx + 7 + iNext;
                // Calotte dorsale
                oIdx.Add(baseIdx); oIdx.Add(m1); oIdx.Add(m0);
                // Flancs
                oIdx.Add(m0); oIdx.Add(m1); oIdx.Add(b1);
                oIdx.Add(m0); oIdx.Add(b1); oIdx.Add(b0);
            }

            // Museau / mâchoire orientée vers l'avant (+cos, +sin).
            float longNez = r * (1.28f + 0.42f * Mathf.Clamp01(c.Machoire));
            float largNez = r * (0.28f + 0.16f * Mathf.Clamp01(c.Machoire));
            Color cNez = c.Classe == 2
                ? new Color(0.98f, 0.86f, 0.72f) // crocs ivoire des carnivores
                : Color.Lerp(coul, Color.white, 0.35f);
            Vector3 pPointe = new Vector3(cx + cos * longNez, cy + r * 0.42f, cz + sin * longNez);
            Vector3 pGauche = new Vector3(cx + cos * r * 0.75f - sin * largNez, cy + r * 0.45f, cz + sin * r * 0.75f + cos * largNez);
            Vector3 pDroite = new Vector3(cx + cos * r * 0.75f + sin * largNez, cy + r * 0.45f, cz + sin * r * 0.75f - cos * largNez);
            Vector3 pHaut = new Vector3(cx + cos * r * 0.70f, cy + r * 0.76f, cz + sin * r * 0.70f);
            AjouterTrianglePlat(pHaut, pGauche, pPointe, cNez, emissifCorps);
            AjouterTrianglePlat(pHaut, pPointe, pDroite, cNez, emissifCorps);

            // Paire d'yeux 3D sur le front : luisants la nuit pour les espèces nocturnes !
            float noct = Mathf.Clamp01(c.VisionNocturne);
            float lueurNuit = Mathf.Clamp01(noct * Mathf.Clamp01((0.78f - lumiere) * 2.2f));
            if (modeCouleur == ModeCouleur3D.Nocturne) lueurNuit = Mathf.Max(lueurNuit, noct);
            Color cOeil = Color.Lerp(new Color(0.08f, 0.09f, 0.12f), new Color(1.0f, 0.88f, 0.25f), lueurNuit);
            float rOeil = Mathf.Max(0.14f, r * 0.20f);
            float avOeil = r * 0.66f;
            float ecOeil = r * 0.36f;
            float yOeil = cy + r * 0.76f;
            AjouterPyramideGranule(
                cx + cos * avOeil - sin * ecOeil, yOeil - rOeil * 0.3f, cz + sin * avOeil + cos * ecOeil,
                rOeil, rOeil * 1.1f, cOeil, lueurNuit);
            AjouterPyramideGranule(
                cx + cos * avOeil + sin * ecOeil, yOeil - rOeil * 0.3f, cz + sin * avOeil - cos * ecOeil,
                rOeil, rOeil * 1.1f, cOeil, lueurNuit);

            // Petite crête dorsale dorée si cerveau CTRNN récurrent actif.
            if (c.EstRecurrent != 0)
            {
                AjouterPyramideGranule(
                    cx - cos * r * 0.12f, yDos - 0.08f, cz - sin * r * 0.12f,
                    r * 0.22f, r * 0.36f, new Color(0.98f, 0.82f, 0.22f), 0.35f);
            }

            // Anneau lumineux fin de sélection au sol autour de la créature.
            if (selectionnee)
            {
                AjouterAnneauSurcouche(cx, cy + 0.32f, cz, r * 1.38f, r * 1.62f, new Color(1f, 0.94f, 0.48f, 0.88f));
            }
        }

        private void DessinerZoneSaison3D(Vector3 orig, EtatIlot3D ilot)
        {
            float periode = ilot.Stats.PeriodeSaisonNourriture;
            float phase = (float)((ilot.Stats.TempsS / periode) % 1.0);
            float angle = phase * Mathf.PI * 2f;
            float l = ilot.Stats.Largeur;
            float h = ilot.Stats.Hauteur;
            float cy = h * (0.5f + 0.25f * Mathf.Sin(angle));
            float cx = l * 0.5f;
            float rayon = Mathf.Min(l, h) * 0.24f;
            float richesse = ilot.Stats.SaisonFacteur > 0f ? ilot.Stats.SaisonFacteur : 1f;

            // Teinte plus dorée/riche en été (>1), plus pâle/bleutée en hiver (<1).
            Color col = richesse >= 1f
                ? new Color(0.32f, 0.90f, 0.38f, 0.18f)
                : new Color(0.45f, 0.72f, 0.88f, 0.14f);

            const int segs = 40;
            float rInt = rayon * 0.88f;
            for (int i = 0; i < segs; i++)
            {
                float a0 = i * Mathf.PI * 2f / segs;
                float a1 = (i + 1) * Mathf.PI * 2f / segs;
                float x0a = cx + Mathf.Cos(a0) * rInt, y0a = cy + Mathf.Sin(a0) * rInt;
                float x0b = cx + Mathf.Cos(a0) * rayon, y0b = cy + Mathf.Sin(a0) * rayon;
                float x1a = cx + Mathf.Cos(a1) * rInt, y1a = cy + Mathf.Sin(a1) * rInt;
                float x1b = cx + Mathf.Cos(a1) * rayon, y1b = cy + Mathf.Sin(a1) * rayon;

                float h0a = AltitudeSure(ilot, x0a, y0a) + 0.45f;
                float h0b = AltitudeSure(ilot, x0b, y0b) + 0.45f;
                float h1a = AltitudeSure(ilot, x1a, y1a) + 0.45f;
                float h1b = AltitudeSure(ilot, x1b, y1b) + 0.45f;

                int b = sSom.Count;
                sSom.Add(new Vector3(orig.x + x0a, h0a, orig.z + y0a));
                sSom.Add(new Vector3(orig.x + x0b, h0b, orig.z + y0b));
                sSom.Add(new Vector3(orig.x + x1b, h1b, orig.z + y1b));
                sSom.Add(new Vector3(orig.x + x1a, h1a, orig.z + y1a));
                sCol.Add(col); sCol.Add(col); sCol.Add(col); sCol.Add(col);
                sIdx.Add(b); sIdx.Add(b + 1); sIdx.Add(b + 2);
                sIdx.Add(b); sIdx.Add(b + 2); sIdx.Add(b + 3);
            }
        }

        private void DessinerConesVision3D(
            Vector3 orig, EtatIlot3D ilot, in GfCreature c, DetailCreature d, float lumiere)
        {
            float v = Mathf.Clamp01(c.VisionNocturne);
            float jourNorm = Mathf.Clamp01((lumiere - 0.35f) / 0.65f);
            float vueNoct = Mathf.Clamp(1f - 0.60f * jourNorm, 0.10f, 1f);
            float factVue = lumiere >= 0.999f && v <= 0.001f
                ? 1f
                : Mathf.Clamp(lumiere * (1f - v) + vueNoct * v, 0.05f, 1f);
            Color col = new Color(1.0f, 0.90f, 0.45f, 0.22f);
            float cosC = Mathf.Cos(c.Orientation);
            float sinC = Mathf.Sin(c.Orientation);
            float echelle = c.RayonAdulte > 0.01f ? c.Rayon / c.RayonAdulte : 1f;

            foreach (DetailOrgane org in d.organes)
            {
                if (org.kind != "oeil") continue;
                float ox = c.X + (org.x * cosC - org.y * sinC) * echelle;
                float oy = c.Y + (org.x * sinC + org.y * cosC) * echelle;
                float dir = c.Orientation + org.orientation;
                float portee = org.portee * factVue;
                float y0 = AltitudeSure(ilot, ox, oy) + 0.65f;

                const int tranches = 10;
                int bCentre = sSom.Count;
                sSom.Add(new Vector3(orig.x + ox, y0, orig.z + oy));
                sCol.Add(col);
                for (int i = 0; i <= tranches; i++)
                {
                    float a = dir - org.demi_angle + (2f * org.demi_angle * i / tranches);
                    float px = ox + Mathf.Cos(a) * portee;
                    float py = oy + Mathf.Sin(a) * portee;
                    float pyAlt = AltitudeSure(ilot, px, py) + 0.55f;
                    sSom.Add(new Vector3(orig.x + px, pyAlt, orig.z + py));
                    sCol.Add(new Color(col.r, col.g, col.b, col.a * 0.45f));
                }
                for (int i = 0; i < tranches; i++)
                {
                    sIdx.Add(bCentre);
                    sIdx.Add(bCentre + 1 + i);
                    sIdx.Add(bCentre + 2 + i);
                }
            }
        }

        private void DessinerTrace3D(IReadOnlyList<Vector3> pts)
        {
            int n = pts.Count;
            if (n < 2) return;

            // Ruban continu à sommets partagés (sans cassures ni escaliers en virage serré).
            int debutRuban = -1;
            for (int i = 0; i < n; i++)
            {
                Vector3 p = pts[i];
                if (i > 0 && (p - pts[i - 1]).sqrMagnitude > 2500f)
                {
                    debutRuban = -1;
                }

                Vector3 tangente = Vector3.zero;
                if (i > 0) tangente += p - pts[i - 1];
                if (i + 1 < n) tangente += pts[i + 1] - p;
                tangente.y = 0f;
                if (tangente.sqrMagnitude < 1e-6f) tangente = Vector3.forward;
                tangente.Normalize();

                float t = (float)i / (n - 1);
                float demiLarg = Mathf.Lerp(0.05f, 0.14f, t);
                Vector3 perp = new Vector3(-tangente.z, 0f, tangente.x) * demiLarg;
                Color col = new Color(1f, 0.92f, 0.45f, 0.12f + 0.72f * t);

                int idxCur = sSom.Count;
                sSom.Add(p - perp);
                sSom.Add(p + perp);
                sCol.Add(col);
                sCol.Add(col);

                if (debutRuban >= 0)
                {
                    int idxPrev = idxCur - 2;
                    sIdx.Add(idxPrev); sIdx.Add(idxPrev + 1); sIdx.Add(idxCur + 1);
                    sIdx.Add(idxPrev); sIdx.Add(idxCur + 1); sIdx.Add(idxCur);
                }
                debutRuban = idxCur;
            }
        }

        private void AjouterAnneauSurcouche(float cx, float cy, float cz, float rInt, float rExt, Color c)
        {
            const int segs = 20;
            for (int i = 0; i < segs; i++)
            {
                float a0 = i * Mathf.PI * 2f / segs;
                float a1 = (i + 1) * Mathf.PI * 2f / segs;
                int k = sSom.Count;
                sSom.Add(new Vector3(cx + Mathf.Cos(a0) * rInt, cy, cz + Mathf.Sin(a0) * rInt));
                sSom.Add(new Vector3(cx + Mathf.Cos(a0) * rExt, cy, cz + Mathf.Sin(a0) * rExt));
                sSom.Add(new Vector3(cx + Mathf.Cos(a1) * rExt, cy, cz + Mathf.Sin(a1) * rExt));
                sSom.Add(new Vector3(cx + Mathf.Cos(a1) * rInt, cy, cz + Mathf.Sin(a1) * rInt));
                sCol.Add(c); sCol.Add(c); sCol.Add(c); sCol.Add(c);
                sIdx.Add(k); sIdx.Add(k + 1); sIdx.Add(k + 2);
                sIdx.Add(k); sIdx.Add(k + 2); sIdx.Add(k + 3);
            }
        }

        private void AjouterPyramideGranule(float x, float y, float z, float r, float h, Color c, float emissif)
        {
            int b = oSom.Count;
            Vector2 uv = new Vector2(emissif, 0f);
            Vector3 pTop = new Vector3(x, y + h, z);
            Vector3 p0 = new Vector3(x + r, y, z);
            Vector3 p1 = new Vector3(x, y, z + r);
            Vector3 p2 = new Vector3(x - r, y, z);
            Vector3 p3 = new Vector3(x, y, z - r);

            oSom.Add(pTop); oNor.Add(Vector3.up); oCol.Add(Color.Lerp(c, Color.white, 0.25f)); oUv.Add(uv);
            oSom.Add(p0); oNor.Add(new Vector3(0.8f, 0.6f, 0f)); oCol.Add(c * 0.85f); oUv.Add(uv);
            oSom.Add(p1); oNor.Add(new Vector3(0f, 0.6f, 0.8f)); oCol.Add(c * 0.85f); oUv.Add(uv);
            oSom.Add(p2); oNor.Add(new Vector3(-0.8f, 0.6f, 0f)); oCol.Add(c * 0.85f); oUv.Add(uv);
            oSom.Add(p3); oNor.Add(new Vector3(0f, 0.6f, -0.8f)); oCol.Add(c * 0.85f); oUv.Add(uv);

            oIdx.Add(b); oIdx.Add(b + 2); oIdx.Add(b + 1);
            oIdx.Add(b); oIdx.Add(b + 3); oIdx.Add(b + 2);
            oIdx.Add(b); oIdx.Add(b + 4); oIdx.Add(b + 3);
            oIdx.Add(b); oIdx.Add(b + 1); oIdx.Add(b + 4);
        }

        private void AjouterTrianglePlat(Vector3 a, Vector3 b, Vector3 c, Color col, float emissif)
        {
            Vector3 n = Vector3.Cross(b - a, c - a).normalized;
            if (n.sqrMagnitude < 0.01f) n = Vector3.up;
            Vector2 uv = new Vector2(emissif, 0f);
            int k = oSom.Count;
            oSom.Add(a); oSom.Add(b); oSom.Add(c);
            oNor.Add(n); oNor.Add(n); oNor.Add(n);
            oCol.Add(col); oCol.Add(col); oCol.Add(col);
            oUv.Add(uv); oUv.Add(uv); oUv.Add(uv);
            oIdx.Add(k); oIdx.Add(k + 1); oIdx.Add(k + 2);
        }

        private Color CouleurCreature(in GfCreature c)
        {
            switch (modeCouleur)
            {
                case ModeCouleur3D.Energie:
                {
                    float t = c.EnergieMax > 0f ? Mathf.Clamp01(c.Energie / c.EnergieMax) : 0f;
                    return Color.Lerp(new Color(0.88f, 0.20f, 0.18f), new Color(0.24f, 0.90f, 0.45f), t);
                }
                case ModeCouleur3D.Peur:
                    return Color.Lerp(new Color(0.32f, 0.62f, 0.72f), new Color(0.95f, 0.22f, 0.92f), Mathf.Clamp01(c.Peur));
                case ModeCouleur3D.Fatigue:
                    return Color.Lerp(new Color(0.24f, 0.80f, 0.64f), new Color(0.95f, 0.36f, 0.15f), Mathf.Clamp01(c.Fatigue));
                case ModeCouleur3D.Nocturne:
                    // Diurne = or solaire, Nocturne = indigo-cyan bioluminescent !
                    return Color.Lerp(new Color(0.95f, 0.78f, 0.28f), new Color(0.32f, 0.56f, 1.0f), Mathf.Clamp01(c.VisionNocturne));
                case ModeCouleur3D.Origine:
                {
                    int idx = Mathf.Clamp(c.IlotOrigine - 1, 0, PaletteOrigine.Length - 1);
                    return PaletteOrigine[idx];
                }
                default: // Regime
                {
                    if (c.Classe == 2) return new Color(0.92f, 0.28f, 0.24f);
                    if (c.Classe == 1) return new Color(0.94f, 0.66f, 0.22f);
                    return new Color(0.26f, 0.84f, 0.48f);
                }
            }
        }

        private static float AltitudeSure(EtatIlot3D ilot, float x, float y)
        {
            if (ilot.Terrain != null && ilot.Terrain.Actif)
                return Mathf.Max(ilot.Terrain.NiveauEau, ilot.Terrain.Hauteur(x, y, ilot.Stats.Largeur, ilot.Stats.Hauteur));
            return 0.6f;
        }

        /// <summary>Sélectionne la créature la plus proche d'un rayon 3D issu de la souris.</summary>
        public bool TrouverCreatureSousRayon(
            RenduTerrain3D terrain3D, EtatIlot3D[] ilots, Ray rayon, float distanceCam,
            out int rangIlot, out ulong id)
        {
            rangIlot = -1;
            id = 0;
            if (terrain3D == null || ilots == null) return false;

            float meilleurDistRayon = float.MaxValue;
            float meilleurDistCam = float.MaxValue;
            float margeZoom = Mathf.Clamp(distanceCam * 0.016f, 0.6f, 10f);

            for (int r = 0; r < ilots.Length; r++)
            {
                Vector3 orig = terrain3D.OrigineIlot(r);
                EtatIlot3D ilot = ilots[r];
                for (int k = 0; k < ilot.NbCreatures; k++)
                {
                    GfCreature c = ilot.Creatures[k];
                    Vector3 centre = new Vector3(orig.x + c.X, c.Altitude + c.Rayon * 0.5f, orig.z + c.Y);
                    Vector3 vers = centre - rayon.origin;
                    float proj = Vector3.Dot(vers, rayon.direction);
                    if (proj <= 0f) continue;
                    Vector3 plusProche = rayon.origin + rayon.direction * proj;
                    float dRay = Vector3.Distance(centre, plusProche);
                    float seuil = Mathf.Max(c.Rayon * 1.55f, margeZoom);
                    if (dRay <= seuil && (dRay < meilleurDistRayon || (Mathf.Abs(dRay - meilleurDistRayon) < 0.25f && proj < meilleurDistCam)))
                    {
                        meilleurDistRayon = dRay;
                        meilleurDistCam = proj;
                        rangIlot = r;
                        id = c.Id;
                    }
                }
            }
            return id != 0;
        }
    }
}
