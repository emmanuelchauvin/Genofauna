// Rendu 3D batché des créatures articulées (étape 8b.2), animation procédurale
// (pattes IK 2 segments, roulis en virage, ressorts secondaires tête/queue,
// mâchoires animées, yeux dérivés du génome), plantes 3D, carcasses et surcouches.
//
// Tout le vivant tient dans deux maillages dynamiques (IndexFormat.UInt32) avec
// niveau de détail automatique (LOD) selon la distance à la caméra pour garder
// 120–250 FPS aussi bien en vue satellite qu'en gros plan macro.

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
        Origine,
        Espece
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
        public GfEssaim[] Essaims;
        public int NbEssaims;
        public TerrainIlot Terrain;
    }

    public class RenduMonde3D : MonoBehaviour
    {
        public Material materiauOpaque;
        public Material materiauSurcouche;
        public ModeCouleur3D modeCouleur = ModeCouleur3D.Regime;
        public bool afficherSaisons = true;

        private struct EtatAnim
        {
            public float PhaseMarche;
            public float Roulis;
            public float Queue;
            public float Tete;
            public float Machoire;
            public int DerniereImage;
        }

        private Mesh maillageOpaque;
        private Mesh maillagePlantes;
        private Mesh maillageSurcouche;

        private List<Vector3> oSom = new List<Vector3>(131072);
        private List<Vector3> oNor = new List<Vector3>(131072);
        private List<Color> oCol = new List<Color>(131072);
        private List<Vector2> oUv = new List<Vector2>(131072);
        private List<int> oIdx = new List<int>(262144);

        private List<Vector3> pSom = new List<Vector3>(131072);
        private List<Vector3> pNor = new List<Vector3>(131072);
        private List<Color> pCol = new List<Color>(131072);
        private List<Vector2> pUv = new List<Vector2>(131072);
        private List<int> pIdx = new List<int>(262144);

        private List<Vector3> sSom = new List<Vector3>(8192);
        private List<Color> sCol = new List<Color>(8192);
        private List<int> sIdx = new List<int>(16384);

        private List<Vector3> pSurfSom = new List<Vector3>(1024);
        private List<Color> pSurfCol = new List<Color>(1024);
        private List<int> pSurfIdx = new List<int>(2048);

        private Vector3 dernierePosCamPlantes = new Vector3(1e9f, 1e9f, 1e9f);
        private float tempsDernierMaillagePlantes = -10f;
        private bool plantesSales = true;

        private readonly Dictionary<ulong, EtatAnim> anims = new Dictionary<ulong, EtatAnim>(2048);
        private readonly List<ulong> clesPerimees = new List<ulong>(256);
        private int compteurImages;

        private static readonly Color[] PaletteOrigine =
        {
            new Color(0.95f, 0.78f, 0.24f), // savane
            new Color(0.28f, 0.85f, 0.44f), // foret
            new Color(0.22f, 0.68f, 0.98f), // polaire / ocean
            new Color(0.95f, 0.46f, 0.24f), // aride
            new Color(0.76f, 0.88f, 1.00f), // arctique
            new Color(0.72f, 0.56f, 0.96f), // antarctique
        };

        private static readonly float[] Cos6 = { 1f, 0.5f, -0.5f, -1f, -0.5f, 0.5f };
        private static readonly float[] Sin6 = { 0f, 0.8660254f, 0.8660254f, 0f, -0.8660254f, -0.8660254f };

        private void EnsureMeshes()
        {
            if (maillageOpaque != null) return;
            maillageOpaque = CreerEnfant("VivantOpaque3D", materiauOpaque);
            maillagePlantes = CreerEnfant("PlantesOpaque3D", materiauOpaque);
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
            anims.Clear();
            pSurfSom.Clear();
            pSurfCol.Clear();
            pSurfIdx.Clear();
            plantesSales = true;
            dernierePosCamPlantes = new Vector3(1e9f, 1e9f, 1e9f);
            if (maillageOpaque != null) maillageOpaque.Clear();
            if (maillagePlantes != null) maillagePlantes.Clear();
            if (maillageSurcouche != null) maillageSurcouche.Clear();
        }

        public void MettreAJour(
            RenduTerrain3D terrain3D,
            EtatIlot3D[] ilots,
            Vector3 posCamera,
            float dtAnim,
            int ilotSelection,
            ulong idSelection,
            DetailCreature detailSelection,
            IReadOnlyList<Vector3> traceSelection,
            bool forcerPlantes = true)
        {
            EnsureMeshes();
            oSom.Clear(); oNor.Clear(); oCol.Clear(); oUv.Clear(); oIdx.Clear();
            sSom.Clear(); sCol.Clear(); sIdx.Clear();

            if (terrain3D == null || ilots == null)
            {
                Effacer();
                return;
            }

            compteurImages++;
            float dt = Mathf.Clamp(dtAnim, 0f, 0.08f);
            float tempsHorloge = Time.unscaledTime;
            const float SeuilLodDetailSq = 155f * 155f;
            const float SeuilLodPlanteSq = 135f * 135f;
            bool modeSphereGlobal = terrain3D.ModeSphere;
            float seuilHorizonGran = terrain3D.RayonSphere - 26f;
            float seuilHorizonCrea = terrain3D.RayonSphere - 44f;
            Vector3 dirCamNorm = (modeSphereGlobal && posCamera.sqrMagnitude > 1e-4f) ? posCamera.normalized : Vector3.up;

            bool doitReconstruirePlantes = plantesSales
                || forcerPlantes
                || (tempsHorloge - tempsDernierMaillagePlantes >= 0.14f)
                || (posCamera - dernierePosCamPlantes).sqrMagnitude > 2.25f;

            // Passe plantes & carcasses dans son propre maillage (rafraîchi à ~8 Hz ou sur mouvement caméra).
            if (doitReconstruirePlantes)
            {
                pSom.Clear(); pNor.Clear(); pCol.Clear(); pUv.Clear(); pIdx.Clear();
                pSurfSom.Clear(); pSurfCol.Clear(); pSurfIdx.Clear();
                (oSom, pSom) = (pSom, oSom);
                (oNor, pNor) = (pNor, oNor);
                (oCol, pCol) = (pCol, oCol);
                (oUv, pUv) = (pUv, oUv);
                (oIdx, pIdx) = (pIdx, oIdx);
                (sSom, pSurfSom) = (pSurfSom, sSom);
                (sCol, pSurfCol) = (pSurfCol, sCol);
                (sIdx, pSurfIdx) = (pSurfIdx, sIdx);

                for (int r = 0; r < ilots.Length; r++)
                {
                    EtatIlot3D ilot = ilots[r];
                    if (ilot.NbGranules <= 0) continue;
                    if (modeSphereGlobal)
                    {
                        terrain3D.ConvertirVersMonde3D(r, ilot.Stats.Largeur * 0.5f, ilot.Stats.Hauteur * 0.5f, 0f,
                            out _, out _, out _, out Vector3 hautCentre);
                        if (Vector3.Dot(hautCentre, dirCamNorm) < -0.85f)
                            continue;
                    }
                    Vector3 orig = terrain3D.OrigineIlot(r);
                    bool modeSphere = modeSphereGlobal;
                    float rGran = Mathf.Max(0.45f, ilot.Stats.RayonGranule * 1.15f);
                    int biomePlante = ClasserBiomePlante(ilot.Nom);
                    for (int k = 0; k < ilot.NbGranules; k++)
                    {
                        GfGranule g = ilot.Granules[k];
                        bool estAlgue = ilot.Terrain != null && ilot.Terrain.Actif && g.Altitude < ilot.Terrain.NiveauEau;
                        float wy = estAlgue ? (ilot.Terrain.NiveauEau - 0.04f) : g.Altitude;
                        Vector3 posG, estG = Vector3.right, nordG = Vector3.forward, hautG = Vector3.up;
                        if (modeSphere)
                        {
                            terrain3D.ConvertirVersMonde3D(r, g.X, g.Y, wy, out posG, out estG, out nordG, out hautG);
                            if (hautG.x * posCamera.x + hautG.y * posCamera.y + hautG.z * posCamera.z < seuilHorizonGran)
                                continue;
                        }
                        else
                        {
                            posG = new Vector3(orig.x + g.X, wy, orig.z + g.Y);
                        }
                        float dx = posG.x - posCamera.x;
                        float dy = posG.y - posCamera.y;
                        float dz = posG.z - posCamera.z;
                        bool proche = (dx * dx + dy * dy + dz * dz) <= SeuilLodPlanteSq;

                        if (modeSphere && !proche)
                        {
                            if (g.EstCarcasse != 0)
                            {
                                float f = Mathf.Clamp01(g.Fraicheur);
                                Color cCarc = Color.Lerp(new Color(0.42f, 0.30f, 0.24f), new Color(0.84f, 0.22f, 0.20f), f);
                                float ech = 0.72f + 0.48f * f;
                                AjouterPyramideOrientee(posG, estG, nordG, hautG, rGran * 1.35f * ech, rGran * 0.85f * ech, cCarc, 0f);
                            }
                            else
                            {
                                Color cPlante = CouleurEspecePlante(g.Espece);
                                if (estAlgue)
                                    cPlante = Color.Lerp(cPlante, new Color(0.14f, 0.78f, 0.66f), 0.48f);
                                float hautLoin = g.Espece == 0 ? rGran * 1.45f : rGran * 1.95f;
                                AjouterPyramideOrientee(posG, estG, nordG, hautG, rGran * (g.Espece == 0 ? 1f : 1.18f), hautLoin, cPlante, g.Espece == 0 ? 0.08f : 0.25f);
                            }
                            continue;
                        }

                        int debutO = oSom.Count;
                        float gx = modeSphere ? 0f : posG.x;
                        float gy = modeSphere ? 0f : posG.y;
                        float gz = modeSphere ? 0f : posG.z;

                        if (g.EstCarcasse != 0)
                        {
                            float f = Mathf.Clamp01(g.Fraicheur);
                            if (proche)
                            {
                                float hDet = Mathf.Abs(Mathf.Sin(g.X * 19.31f + g.Y * 47.17f) * 43758.5453f);
                                float rotC = (hDet - Mathf.Floor(hDet)) * (Mathf.PI * 2f);
                                AjouterCarcasseRealiste3D(new Vector3(gx, gy, gz), rGran, f, rotC);
                                if (f > 0.20f)
                                {
                                    AjouterAnneauSurcouche(posG + hautG * 0.05f, estG, nordG, 0.01f, rGran * (1.35f + 0.55f * f),
                                        new Color(0.32f, 0.04f, 0.04f, 0.32f * f));
                                }
                            }
                            else
                            {
                                Color cCarc = Color.Lerp(new Color(0.74f, 0.68f, 0.58f), new Color(0.68f, 0.14f, 0.14f), f);
                                float ech = 0.72f + 0.48f * f;
                                AjouterPyramideGranule(gx, gy, gz, rGran * 1.35f * ech, rGran * 0.85f * ech, cCarc, 0f);
                            }
                        }
                        else
                        {
                            Color cPlante = CouleurEspecePlante(g.Espece);
                            if (estAlgue)
                                cPlante = Color.Lerp(cPlante, new Color(0.14f, 0.78f, 0.66f), 0.48f);
                            if (proche)
                            {
                                float hDet = Mathf.Abs(Mathf.Sin(g.X * 12.9898f + g.Y * 78.233f) * 43758.5453f);
                                float rotPl = (hDet - Mathf.Floor(hDet)) * (Mathf.PI * 2f);
                                float echPl = (0.84f + 0.36f * Mathf.Repeat(hDet * 3.17f, 1f)) * 1.35f;
                                AjouterPlanteClimat3D(gx, gy, gz, rGran * echPl, g.Espece, cPlante, biomePlante, estAlgue, rotPl, tempsHorloge);
                            }
                            else
                            {
                                float hautLoin = g.Espece == 0 ? rGran * 1.45f : rGran * 1.95f;
                                AjouterPyramideGranule(gx, gy, gz, rGran * (g.Espece == 0 ? 1f : 1.18f), hautLoin, cPlante, g.Espece == 0 ? 0.08f : 0.25f);
                            }
                        }

                        if (modeSphere && oSom.Count > debutO)
                        {
                            Quaternion q = Quaternion.LookRotation(nordG, hautG);
                            for (int vi = debutO; vi < oSom.Count; vi++)
                            {
                                oSom[vi] = posG + q * oSom[vi];
                                oNor[vi] = (q * oNor[vi]).normalized;
                            }
                        }
                    }
                }

                maillagePlantes.Clear();
                maillagePlantes.SetVertices(oSom);
                maillagePlantes.SetNormals(oNor);
                maillagePlantes.SetColors(oCol);
                maillagePlantes.SetUVs(0, oUv);
                maillagePlantes.SetTriangles(oIdx, 0, true);
                maillagePlantes.RecalculateBounds();

                (oSom, pSom) = (pSom, oSom);
                (oNor, pNor) = (pNor, oNor);
                (oCol, pCol) = (pCol, oCol);
                (oUv, pUv) = (pUv, oUv);
                (oIdx, pIdx) = (pIdx, oIdx);
                (sSom, pSurfSom) = (pSurfSom, sSom);
                (sCol, pSurfCol) = (pSurfCol, sCol);
                (sIdx, pSurfIdx) = (pSurfIdx, sIdx);
                dernierePosCamPlantes = posCamera;
                tempsDernierMaillagePlantes = tempsHorloge;
                plantesSales = false;
            }

            // Passe créatures, essaims et surcouches dynamiques.
            for (int r = 0; r < ilots.Length; r++)
            {
                EtatIlot3D ilot = ilots[r];
                bool modeSphere = modeSphereGlobal;
                if (modeSphere && r != ilotSelection)
                {
                    terrain3D.ConvertirVersMonde3D(r, ilot.Stats.Largeur * 0.5f, ilot.Stats.Hauteur * 0.5f, 0f,
                        out _, out _, out _, out Vector3 hautCentre);
                    if (Vector3.Dot(hautCentre, dirCamNorm) < -0.85f)
                        continue;
                }
                Vector3 orig = terrain3D.OrigineIlot(r);
                float lumiere = ilot.Stats.Lumiere > 0f ? ilot.Stats.Lumiere : 1f;

                // 1. Zone fertile saisonnière drapée sur le relief.
                if (afficherSaisons && ilot.Stats.PeriodeSaisonNourriture > 0f)
                {
                    DessinerZoneSaison3D(terrain3D, r, orig, ilot);
                }

                // 2 bis. Essaims légers de micro-faune (insectes / plancton, étape 10c).
                if (ilot.Essaims != null && ilot.NbEssaims > 0)
                {
                    for (int k = 0; k < ilot.NbEssaims; k++)
                    {
                        GfEssaim e = ilot.Essaims[k];
                        bool estPlancton = e.EstPlancton != 0;
                        float altE = estPlancton ? (e.Altitude + 0.12f) : (e.Altitude + 2.2f);
                        terrain3D.ConvertirVersMonde3D(r, e.X, e.Y, altE, out Vector3 posE, out Vector3 estE, out Vector3 nordE, out Vector3 hautE);
                        if (modeSphere && (hautE.x * posCamera.x + hautE.y * posCamera.y + hautE.z * posCamera.z < seuilHorizonGran))
                            continue;
                        float d2 = (posE - posCamera).sqrMagnitude;
                        if (d2 > 220f * 220f) continue;

                        Color cEss = estPlancton ? new Color(0.24f, 0.92f, 0.96f) : new Color(0.96f, 0.86f, 0.34f);
                        float emEss = estPlancton ? 0.55f : 0.35f;
                        int nbPoints = d2 < 90f * 90f ? 6 : 3;
                        for (int m = 0; m < nbPoints; m++)
                        {
                            float a = tempsHorloge * (1.8f + 0.35f * m) + k * 2.1f + m * 1.05f;
                            float rad = 1.1f + 1.4f * Mathf.Sin(a * 0.7f + m);
                            float hOsc = Mathf.Sin(a * 1.9f + m) * (estPlancton ? 0.14f : 0.65f);
                            Vector3 pM = posE + estE * (Mathf.Cos(a) * rad) + nordE * (Mathf.Sin(a) * rad) + hautE * hOsc;
                            AjouterEllipsoide3D(pM, estE, hautE, nordE, 0.16f, 0.12f, 0.16f, cEss, cEss, cEss * 0.7f, emEss);
                        }
                    }
                }

                // 3. Créatures 3D articulées avec LOD automatique.
                for (int k = 0; k < ilot.NbCreatures; k++)
                {
                    GfCreature c = ilot.Creatures[k];
                    bool selectionnee = r == ilotSelection && c.Id == idSelection;
                    bool dansEau = ilot.Terrain != null && ilot.Terrain.Actif && c.Altitude < ilot.Terrain.NiveauEau;
                    float altSol = dansEau ? (ilot.Terrain.NiveauEau - 0.12f) : c.Altitude;
                    float hVol = Mathf.Max(0f, c.HauteurVol);
                    terrain3D.ConvertirVersMonde3D(r, c.X, c.Y, altSol, out Vector3 posSol, out Vector3 estC, out Vector3 nordC, out Vector3 hautC);
                    if (modeSphere && !selectionnee && (hautC.x * posCamera.x + hautC.y * posCamera.y + hautC.z * posCamera.z < seuilHorizonCrea))
                        continue;
                    Vector3 posC = posSol + hautC * hVol;
                    float dx = posC.x - posCamera.x;
                    float dy = posC.y - posCamera.y;
                    float dz = posC.z - posCamera.z;
                    bool detaille = selectionnee || (dx * dx + dy * dy + dz * dz) <= SeuilLodDetailSq;

                    if (detaille)
                        DessinerCreatureArticulee3D(terrain3D, orig, ilot, r, in c, posSol, posC, estC, nordC, hautC, lumiere, dt, tempsHorloge, selectionnee);
                    else
                        DessinerCreatureLointaine3D(posC, estC, nordC, hautC, in c, lumiere);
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
                                DessinerConesVision3D(terrain3D, r, orig, ilot, in ilot.Creatures[k], detailSelection, lumiere);
                                break;
                            }
                        }
                    }
                    if (traceSelection != null && traceSelection.Count >= 2)
                    {
                        DessinerTrace3D(traceSelection, modeSphere);
                    }
                }
            }

            // Nettoyage périodique des états d'animation des créatures sorties/mortes.
            if (compteurImages % 120 == 0 && anims.Count > 0)
            {
                clesPerimees.Clear();
                foreach (var kv in anims)
                {
                    if (compteurImages - kv.Value.DerniereImage > 90) clesPerimees.Add(kv.Key);
                }
                for (int i = 0; i < clesPerimees.Count; i++) anims.Remove(clesPerimees[i]);
            }

            maillageOpaque.Clear();
            maillageOpaque.SetVertices(oSom);
            maillageOpaque.SetNormals(oNor);
            maillageOpaque.SetColors(oCol);
            maillageOpaque.SetUVs(0, oUv);
            maillageOpaque.SetTriangles(oIdx, 0, true);
            maillageOpaque.RecalculateBounds();

            if (pSurfSom.Count > 0)
            {
                int baseS = sSom.Count;
                sSom.AddRange(pSurfSom);
                sCol.AddRange(pSurfCol);
                for (int i = 0; i < pSurfIdx.Count; i++)
                    sIdx.Add(baseS + pSurfIdx[i]);
            }

            maillageSurcouche.Clear();
            maillageSurcouche.SetVertices(sSom);
            maillageSurcouche.SetColors(sCol);
            maillageSurcouche.SetTriangles(sIdx, 0, true);
            maillageSurcouche.RecalculateBounds();
        }

        // -------------------------------------------------------------------
        // Créature 3D articulée (LOD proche/moyen — étape 8b.2)
        // -------------------------------------------------------------------

        private void DessinerCreatureArticulee3D(
            RenduTerrain3D terrain3D, Vector3 orig, EtatIlot3D ilot, int rangIlot, in GfCreature c,
            Vector3 posSol, Vector3 posC, Vector3 estC, Vector3 nordC, Vector3 hautC,
            float lumiere, float dt, float tempsHorloge, bool selectionnee)
        {
            ulong cle = ((ulong)(uint)rangIlot << 48) | c.Id;
            if (!anims.TryGetValue(cle, out EtatAnim anim))
            {
                anim = new EtatAnim { PhaseMarche = (c.Id % 628) * 0.01f };
            }
            if (dt > 0f)
            {
                float vit = Mathf.Clamp(c.Vitesse, 0f, 18f);
                float freq = vit > 0.25f ? (1.25f + vit * 1.15f) : 0.45f;
                anim.PhaseMarche = (anim.PhaseMarche + freq * dt) % (Mathf.PI * 200f);

                float kRessort = 1f - Mathf.Exp(-9f * dt);
                float kQueue = 1f - Mathf.Exp(-5.5f * dt);
                float roulisCible = Mathf.Clamp(-c.VitesseAngulaire * 0.22f, -0.38f, 0.38f);
                float queueCible = Mathf.Clamp(-c.VitesseAngulaire * 0.42f, -0.65f, 0.65f);
                float teteCible = Mathf.Clamp(c.VitesseAngulaire * 0.22f, -0.35f, 0.35f);
                anim.Roulis = Mathf.Lerp(anim.Roulis, roulisCible, kRessort);
                anim.Queue = Mathf.Lerp(anim.Queue, queueCible, kQueue);
                anim.Tete = Mathf.Lerp(anim.Tete, teteCible, kRessort);

                float vitMach = c.Machoire > 0.05f ? (2.2f + Mathf.Clamp01(c.Effort) * 8.5f) : 0f;
                anim.Machoire = (anim.Machoire + vitMach * dt) % (Mathf.PI * 200f);
            }
            anim.DerniereImage = compteurImages;
            anims[cle] = anim;

            bool dansEau = ilot.Terrain != null && ilot.Terrain.Actif && c.Altitude < ilot.Terrain.NiveauEau;
            float hVol = Mathf.Max(0f, c.HauteurVol);
            bool enVol = hVol > 0.35f;
            float r = Mathf.Max(0.45f, c.Rayon);
            float force = c.ForceMoteur > 0.1f ? c.ForceMoteur : 1f;
            float portee = c.PorteeOeil > 1f ? c.PorteeOeil : 15f;
            float aq = Mathf.Clamp01(c.Aquatique);
            float volG = Mathf.Clamp01(c.Vol);

            // Normale locale du terrain (radiale en nage ou en vol).
            Vector3 upSol = (dansEau || enVol) ? hautC : NormaleTerrain(ilot, c.X, c.Y, estC, nordC, hautC);
            Vector3 dirHoriz = estC * Mathf.Cos(c.Orientation) + nordC * Mathf.Sin(c.Orientation);
            Vector3 fwd = Vector3.ProjectOnPlane(dirHoriz, upSol);
            if (fwd.sqrMagnitude < 1e-4f) fwd = dirHoriz;
            fwd.Normalize();
            Vector3 rightBase = Vector3.Cross(upSol, fwd).normalized;
            Vector3 upBase = Vector3.Cross(fwd, rightBase).normalized;

            // Roulis dynamique en virage (banking) autour de l'axe avant.
            float cr = Mathf.Cos(anim.Roulis);
            float sr = Mathf.Sin(anim.Roulis);
            Vector3 right = rightBase * cr + upBase * sr;
            Vector3 up = upBase * cr - rightBase * sr;

            // Morphologie héritable & dérivée du génome.
            bool estCarn = c.Classe == 2;
            bool estNageur = aq > 0.68f;
            bool estRampant = !estNageur && c.PairesPattes == 0;
            bool estBipede = !estNageur && c.PairesPattes == 1;
            float elanc = Mathf.Clamp01(c.Elancement);
            float lCou = Mathf.Clamp01(c.LongueurCou);
            float lQueue = Mathf.Clamp01(c.LongueurQueue);
            float segm = Mathf.Clamp01(c.Segmentation);

            // Hauteur de caisse, balancement de foulée, abaissement en fatigue et frémissement de peur.
            float vitFact = Mathf.Clamp01(c.Vitesse / 7.5f);
            float rebond = Mathf.Abs(Mathf.Sin(anim.PhaseMarche)) * ((estBipede ? 0.16f : 0.09f) * r * vitFact);
            float respiration = Mathf.Sin(tempsHorloge * 2.4f + (c.Id % 31)) * (0.025f * r);
            float affaissementFatigue = Mathf.Clamp01(c.Fatigue) * (0.14f * r);
            float baseGarde = estRampant ? r * 0.24f : (estBipede ? r * 0.72f : r * (0.34f + 0.18f * elanc));
            float gardeAuSol = baseGarde + rebond + respiration - affaissementFatigue;
            Vector3 centre = posC + upSol * Mathf.Max(r * 0.18f, gardeAuSol);

            // Posture bipède : redresse légèrement le torse vers l'avant-haut.
            Vector3 fwdCorps = estBipede ? (fwd * 0.84f + up * 0.54f).normalized : fwd;
            Vector3 upCorps = Vector3.Cross(fwdCorps, right).normalized;

            Color coul = CouleurCreature(in c);
            if (aq > 0.30f)
                coul = Color.Lerp(coul, new Color(0.18f, 0.72f, 0.96f), (aq - 0.30f) * 0.38f);
            // Camouflage visible (étape 10b) : à l'arrêt/approche lente, la peau se fond dans le sol du biome.
            if (modeCouleur == ModeCouleur3D.Regime && c.Camouflage > 0.12f)
            {
                float immob = Mathf.Clamp01(1f - c.Vitesse / 4.0f);
                float tCam = Mathf.Clamp01(c.Camouflage) * immob * 0.78f;
                bool dansEauC = ilot.Terrain != null && ilot.Terrain.Actif && c.Altitude < ilot.Terrain.NiveauEau;
                Color cSol = CouleurCamouflageBiome(ClasserBiomePlante(ilot.Nom), dansEauC);
                coul = Color.Lerp(coul, cSol, tCam);
            }
            // Empoisonnement visible (étape 10c) : teinte toxique + halo surcouche.
            if (c.Empoisonnement > 0.08f)
            {
                float pPois = Mathf.Clamp01(c.Empoisonnement);
                coul = Color.Lerp(coul, new Color(0.54f, 0.18f, 0.76f), pPois * 0.55f);
                AjouterAnneauSurcouche(posC + hautC * 0.08f, estC, nordC, r * 0.95f, r * (1.25f + 0.35f * pPois),
                    new Color(0.62f, 0.18f, 0.88f, 0.45f * pPois));
            }
            Color coulVentre = c.Motif == 3 ? Color.Lerp(coul, new Color(0.92f, 0.90f, 0.82f), 0.50f) : coul * 0.68f;
            Color coulDos = c.Motif == 1
                ? Color.Lerp(coul * 0.45f, new Color(0.14f, 0.14f, 0.16f), 0.45f)
                : Color.Lerp(coul, Color.white, c.Motif == 3 ? 0.32f : 0.18f);
            Color coulRayure = Color.Lerp(coul * 0.52f, new Color(0.12f, 0.12f, 0.14f), 0.35f);
            Color coulMembre = Color.Lerp(coul * 0.58f, new Color(0.16f, 0.15f, 0.14f), 0.35f);
            float emissifCorps = selectionnee ? 0.25f : 0f;

            // 1. Torse sculpté selon morphologie (rampant ondulant, segmenté/squelettique, svelte ou trapu).
            float multLong = Mathf.Lerp(0.86f, 1.32f, elanc) * (1f + 0.20f * aq);
            float multLarg = Mathf.Lerp(1.16f, 0.62f, elanc) * (1f - 0.18f * aq);
            float multHaut = Mathf.Lerp(1.14f, 0.68f, elanc);
            float longCorps = r * (estCarn ? 1.12f : 1.00f) * multLong;
            float largCorps = r * (0.76f + 0.08f * Mathf.Clamp01(force - 0.5f)) * multLarg;
            float hautCorps = r * (estCarn ? 0.54f : 0.62f) * multHaut;

            if (estRampant)
            {
                // Corps serpentiforme / anguilliforme en 5 segments qui ondulent latéralement.
                Vector3 prevSeg = centre + fwd * (longCorps * 0.72f);
                for (int s = 0; s < 5; s++)
                {
                    float tS = s / 4f;
                    float ond = Mathf.Sin(anim.PhaseMarche * 1.4f - s * 1.15f) * (0.22f + 0.28f * vitFact) * r;
                    Vector3 posS = centre + fwd * (longCorps * (0.55f - tS * 1.65f)) + right * ond;
                    float rSeg = Mathf.Lerp(largCorps * 0.88f, largCorps * 0.36f, tS);
                    Color cSeg = (c.Motif == 2 && (s % 2 == 1)) ? coulRayure : coul;
                    AjouterEllipsoide3D(posS, fwd, up, right, longCorps * 0.34f, hautCorps * (0.95f - 0.35f * tS), rSeg,
                        coulDos, cSeg, coulVentre, emissifCorps);
                    if (s > 0) AjouterSegment3D(prevSeg, posS, rSeg * 0.62f, cSeg * 0.9f, emissifCorps);
                    prevSeg = posS;
                }
            }
            else if (segm > 0.50f)
            {
                // Corps segmenté / squelettique en 3 anneaux (thorax, taille fine, abdomen).
                float pincement = Mathf.Lerp(0.76f, 0.44f, (segm - 0.50f) * 2f);
                Vector3 pAv = centre + fwdCorps * (longCorps * 0.42f);
                Vector3 pAr = centre - fwdCorps * (longCorps * 0.48f);
                AjouterEllipsoide3D(pAv, fwdCorps, upCorps, right, longCorps * 0.46f, hautCorps * 0.96f, largCorps * 0.96f,
                    coulDos, coul, coulVentre, emissifCorps);
                AjouterEllipsoide3D(centre, fwdCorps, upCorps, right, longCorps * 0.32f, hautCorps * pincement, largCorps * pincement,
                    coulDos, c.Motif == 2 ? coulRayure : coul * 0.92f, coulVentre, emissifCorps);
                AjouterEllipsoide3D(pAr, fwdCorps, upCorps, right, longCorps * 0.50f, hautCorps * 0.90f, largCorps * 0.92f,
                    coulDos, coul, coulVentre, emissifCorps);
                if (elanc > 0.55f)
                {
                    // Côtes / arceaux dorsaux visibles pour un aspect squelettique / insectoïde.
                    Color cOs = Color.Lerp(coulDos, new Color(0.92f, 0.88f, 0.78f), 0.45f);
                    for (int k = -1; k <= 1; k++)
                    {
                        Vector3 pC = centre + fwdCorps * (longCorps * 0.28f * k) + upCorps * (hautCorps * 0.30f);
                        AjouterSegment3D(pC - right * (largCorps * 0.85f), pC + upCorps * (hautCorps * 0.55f), r * 0.06f, cOs, emissifCorps);
                        AjouterSegment3D(pC + right * (largCorps * 0.85f), pC + upCorps * (hautCorps * 0.55f), r * 0.06f, cOs, emissifCorps);
                    }
                }
            }
            else
            {
                AjouterEllipsoide3D(centre, fwdCorps, upCorps, right, longCorps, hautCorps, largCorps, coulDos, coul, coulVentre, emissifCorps);
                if (c.Motif == 1 || c.Motif == 2)
                {
                    // Bande dorsale ou rayures contrastées.
                    Vector3 pB = centre + upCorps * (hautCorps * 0.76f);
                    AjouterEllipsoide3D(pB, fwdCorps, upCorps, right, longCorps * 0.78f, hautCorps * 0.24f, largCorps * 0.32f,
                        coulRayure, coulRayure, coulDos, emissifCorps);
                }
            }

            // 1b. Carapace dorsale 3D (étape 8b.3b : bouclier chitineux proportionnel au gène `carapace`).
            float carapace = Mathf.Clamp01(c.Carapace);
            if (carapace > 0.12f)
            {
                Color cCarBase = Color.Lerp(new Color(0.46f, 0.42f, 0.34f), coul * 0.72f, 0.35f);
                Color cCarHaut = Color.Lerp(cCarBase, new Color(0.76f, 0.72f, 0.62f), 0.30f);
                Color cCarBas = cCarBase * 0.62f;
                Vector3 pCar = centre + upCorps * (hautCorps * (0.34f + 0.18f * carapace)) - fwdCorps * (longCorps * 0.06f);
                float longCar = longCorps * (0.86f + 0.22f * carapace);
                float hautCar = hautCorps * (0.48f + 0.42f * carapace);
                float largCar = largCorps * (0.94f + 0.26f * carapace);
                AjouterEllipsoide3D(pCar, fwdCorps, upCorps, right, longCar, hautCar, largCar, cCarHaut, cCarBase, cCarBas, emissifCorps, 1.0f);
                if (carapace > 0.45f)
                {
                    Color cPlaque = Color.Lerp(cCarHaut, new Color(0.88f, 0.84f, 0.72f), 0.35f);
                    Vector3 pP1 = pCar + upCorps * (hautCar * 0.78f) + fwdCorps * (longCar * 0.24f);
                    Vector3 pP2 = pCar + upCorps * (hautCar * 0.74f) - fwdCorps * (longCar * 0.24f);
                    AjouterAileron(pP1, fwdCorps, upCorps, right, r * (0.16f + 0.14f * carapace), r * (0.18f + 0.20f * carapace), cPlaque, 0.05f);
                    AjouterAileron(pP2, fwdCorps, upCorps, right, r * (0.14f + 0.12f * carapace), r * (0.15f + 0.18f * carapace), cPlaque * 0.92f, 0.05f);
                }
            }

            // 1c. Nageoire dorsale en voile pour les nageurs aquatiques purs.
            if (estNageur)
            {
                Color cVoile = Color.Lerp(coul, new Color(0.55f, 0.90f, 1.0f), 0.45f);
                Vector3 pDors = centre + upCorps * (hautCorps * 0.88f) - fwdCorps * (longCorps * 0.05f);
                AjouterAileron(pDors, fwdCorps, upCorps, right, longCorps * 0.55f, r * 0.58f, cVoile, 0.12f);
            }

            // 1c bis. Marques aposématiques venimeuses (étape 10c : glandes violet-magenta lumineuses).
            if (c.Venin > 0.25f)
            {
                float vG = Mathf.Clamp01(c.Venin);
                Color cVen = new Color(0.76f, 0.16f, 0.96f);
                Vector3 pV1 = centre + upCorps * (hautCorps * 0.92f) + fwdCorps * (longCorps * 0.18f);
                Vector3 pV2 = centre + upCorps * (hautCorps * 0.88f) - fwdCorps * (longCorps * 0.22f);
                float rV = r * (0.12f + 0.10f * vG);
                AjouterEllipsoide3D(pV1, fwdCorps, upCorps, right, rV * 1.2f, rV, rV * 1.4f, cVen, cVen, cVen * 0.6f, 0.42f * vG);
                AjouterEllipsoide3D(pV2, fwdCorps, upCorps, right, rV, rV * 0.85f, rV * 1.2f, cVen, cVen, cVen * 0.6f, 0.35f * vG);
            }

            // 1d. Ailes battantes 3D (étape 9a : oiseaux & rapaces dès `vol >= 0,25`).
            if (volG >= 0.25f)
            {
                float envergure = r * (1.25f + 1.55f * volG);
                float batt = enVol
                    ? Mathf.Sin(tempsHorloge * (7.2f + 2.8f * vitFact) + (c.Id % 23) * 0.4f)
                    : -0.65f;
                Color cAileBase = Color.Lerp(coulDos, Color.white, 0.24f);
                Color cAileBout = Color.Lerp(coul, new Color(0.14f, 0.14f, 0.18f), 0.42f);
                for (int sIdx = 0; sIdx < 2; sIdx++)
                {
                    float cote = sIdx == 0 ? -1f : 1f;
                    Vector3 epaule = centre + fwdCorps * (longCorps * 0.20f) + right * (cote * largCorps * 0.78f) + upCorps * (hautCorps * 0.35f);
                    if (enVol)
                    {
                        float elev1 = batt * 0.55f + 0.12f;
                        float elev2 = batt * 0.85f - 0.08f;
                        Vector3 coude = epaule + right * (cote * envergure * 0.52f) + up * (envergure * elev1) - fwd * (envergure * 0.10f);
                        Vector3 pointe = coude + right * (cote * envergure * 0.56f) + up * (envergure * elev2) - fwd * (envergure * 0.28f);
                        Vector3 bordAr = epaule - fwd * (longCorps * 0.65f) + right * (cote * envergure * 0.18f);
                        Vector3 bordAr2 = coude - fwd * (longCorps * 0.52f);
                        AjouterSegment3D(epaule, coude, r * 0.11f, cAileBase, emissifCorps);
                        AjouterSegment3D(coude, pointe, r * 0.07f, cAileBout, emissifCorps);
                        // Voilure double-face (visible dessus et dessous).
                        AjouterTrianglePlat(epaule, coude, bordAr, cAileBase, emissifCorps);
                        AjouterTrianglePlat(epaule, bordAr, coude, cAileBase * 0.85f, emissifCorps);
                        AjouterTrianglePlat(coude, bordAr2, bordAr, cAileBase, emissifCorps);
                        AjouterTrianglePlat(coude, bordAr, bordAr2, cAileBase * 0.85f, emissifCorps);
                        AjouterTrianglePlat(coude, pointe, bordAr2, cAileBout, emissifCorps);
                        AjouterTrianglePlat(coude, bordAr2, pointe, cAileBout * 0.85f, emissifCorps);
                    }
                    else
                    {
                        // Ailes repliées le long des flancs au sol.
                        Vector3 pointeRep = epaule - fwdCorps * (longCorps * 0.92f) + right * (cote * r * 0.22f) + upCorps * (r * 0.10f);
                        AjouterAileron((epaule + pointeRep) * 0.5f, -fwdCorps, upCorps, right * cote, longCorps * 0.48f, r * 0.28f, cAileBase, emissifCorps);
                    }
                }
            }

            // 2. Crête dorsale CTRNN (petits cristaux dorés sur l'échine si récurrent).
            if (c.EstRecurrent != 0)
            {
                Color cCrete = new Color(0.98f, 0.82f, 0.24f);
                Vector3 pC1 = centre + upCorps * (hautCorps * 0.92f) + fwdCorps * (longCorps * 0.18f);
                Vector3 pC2 = centre + upCorps * (hautCorps * 0.86f) - fwdCorps * (longCorps * 0.26f);
                AjouterAileron(pC1, fwdCorps, upCorps, right, r * 0.24f, r * 0.34f, cCrete, 0.35f);
                AjouterAileron(pC2, fwdCorps, upCorps, right, r * 0.18f, r * 0.24f, cCrete * 0.9f, 0.25f);
            }

            // 3. Cou & tête articulée (place de la tête selon `longueur_cou`, baisse en fatigue, frémit en peur).
            float frissonPeur = c.Peur > 0.25f
                ? Mathf.Sin(tempsHorloge * 28f + (c.Id % 19)) * (0.07f * c.Peur)
                : 0f;
            float yawTete = anim.Tete + frissonPeur;
            float cyT = Mathf.Cos(yawTete), syT = Mathf.Sin(yawTete);
            Vector3 fwdTete = (fwd * cyT + right * syT).normalized;
            Vector3 rightTete = Vector3.Cross(up, fwdTete).normalized;
            float baisseTete = Mathf.Clamp01(c.Fatigue) * 0.22f * r;
            Vector3 attacheCou = centre + fwdCorps * (longCorps * 0.86f) + upCorps * (hautCorps * 0.18f);
            float distCou = estNageur ? r * 0.06f : r * (0.04f + 0.82f * lCou);
            float elevCou = estNageur ? 0f : r * (0.10f + 0.52f * lCou) - baisseTete;
            Vector3 centreTete = attacheCou + fwdTete * distCou + up * elevCou;
            if (distCou > r * 0.20f)
            {
                AjouterSegment3D(attacheCou, centreTete, r * Mathf.Lerp(0.24f, 0.15f, elanc), coul, emissifCorps);
            }
            float rTete = r * (estCarn ? 0.50f : 0.44f) * Mathf.Lerp(1.12f, 0.86f, elanc);
            float emissifTete = Mathf.Max(emissifCorps, Mathf.Clamp01(c.Cri) * 0.55f);
            Color cTete = c.Cri > 0.15f
                ? Color.Lerp(coul, estCarn ? new Color(1f, 0.48f, 0.18f) : new Color(0.28f, 0.92f, 0.98f), Mathf.Clamp01(c.Cri) * 0.45f)
                : coul;
            AjouterEllipsoide3D(centreTete, fwdTete, up, rightTete, rTete * 1.08f, rTete * 0.86f, rTete * 0.92f,
                Color.Lerp(coulDos, Color.white, 0.10f), cTete, coulVentre, emissifTete);

            // 4. Yeux 3D dérivés du génome (`nb_yeux` 1–3 paires, taille selon `portee_oeil` + nocturne,
            //    placement réel selon `AngleOeilPrincipal` : frontal → latéral).
            int nbPaires = Mathf.Clamp((c.NbYeux + 1) / 2, 1, 3);
            float factPortee = Mathf.Clamp01((portee - 5f) / 20f);
            float noct = Mathf.Clamp01(c.VisionNocturne);
            float rOeil = r * (0.09f + 0.14f * factPortee + 0.07f * noct);
            float lueurNuit = Mathf.Clamp01(noct * Mathf.Clamp01((0.82f - lumiere) * 2.4f));
            if (modeCouleur == ModeCouleur3D.Nocturne) lueurNuit = Mathf.Max(lueurNuit, noct);
            Color cOeil = Color.Lerp(new Color(0.06f, 0.08f, 0.12f), new Color(1.0f, 0.86f, 0.22f), lueurNuit);
            float angleO = Mathf.Clamp(c.AngleOeilPrincipal, 0.05f, 1.50f);

            for (int pIdx = 0; pIdx < nbPaires; pIdx++)
            {
                float ang = pIdx == 0 ? angleO : Mathf.Clamp(angleO + pIdx * 0.45f, 0.2f, 1.85f);
                float av = Mathf.Cos(ang) * 0.82f;
                float lat = Mathf.Max(0.26f, Mathf.Sin(ang) * 0.88f);
                float hO = pIdx == 0 ? 0.42f : 0.34f;
                float rP = pIdx == 0 ? rOeil : rOeil * 0.72f;
                Vector3 pG = centreTete + fwdTete * (rTete * av) - rightTete * (rTete * lat) + up * (rTete * hO);
                Vector3 pD = centreTete + fwdTete * (rTete * av) + rightTete * (rTete * lat) + up * (rTete * hO);
                AjouterOeil3D(pG, fwdTete, up, rightTete, rP, cOeil, lueurNuit);
                AjouterOeil3D(pD, fwdTete, up, rightTete, rP, cOeil, lueurNuit);
            }

            // 5. Organe buccal (`type_bouche` : mandibules, bec, ventouse/trompe ou museau) + antennes DeltaNet.
            if (c.Machoire > 0.08f || c.TypeBouche == 2)
            {
                float tailleM = c.Machoire > 0.08f ? Mathf.Clamp01(c.Machoire) : 0.45f;
                float ouverture = 0.18f + 0.34f * (0.5f + 0.5f * Mathf.Sin(anim.Machoire));
                float longM = r * (0.46f + 0.50f * tailleM);
                Color cCrocs = c.Machoire > 0.08f ? new Color(0.96f, 0.90f, 0.76f) : coulDos;
                Vector3 baseMG = centreTete + fwdTete * (rTete * 0.80f) - rightTete * (rTete * 0.36f) - up * (rTete * 0.10f);
                Vector3 baseMD = centreTete + fwdTete * (rTete * 0.80f) + rightTete * (rTete * 0.36f) - up * (rTete * 0.10f);
                Vector3 tipG = baseMG + fwdTete * longM - rightTete * (longM * ouverture * 0.55f);
                Vector3 tipD = baseMD + fwdTete * longM + rightTete * (longM * ouverture * 0.55f);
                AjouterSegment3D(baseMG, tipG, r * (0.10f + 0.06f * tailleM), cCrocs, emissifCorps);
                AjouterSegment3D(baseMD, tipD, r * (0.10f + 0.06f * tailleM), cCrocs, emissifCorps);
            }
            else if (c.TypeBouche == 1)
            {
                // Bec conique pointu.
                Color cBec = new Color(0.92f, 0.72f, 0.24f);
                Vector3 baseBec = centreTete + fwdTete * (rTete * 0.88f) - up * (rTete * 0.08f);
                AjouterSegment3D(baseBec, baseBec + fwdTete * (r * 0.58f) - up * (r * 0.10f), r * 0.16f, cBec, emissifCorps);
            }
            else if (c.TypeBouche == 3)
            {
                // Ventouse / trompe + 2 courts palpes buccaux.
                Color cVent = Color.Lerp(coulVentre, new Color(0.88f, 0.62f, 0.68f), 0.55f);
                Vector3 baseV = centreTete + fwdTete * (rTete * 0.84f) - up * (rTete * 0.14f);
                Vector3 boutV = baseV + fwdTete * (r * 0.42f) - up * (r * 0.18f);
                AjouterSegment3D(baseV, boutV, r * 0.14f, cVent, emissifCorps);
                AjouterEllipsoide3D(boutV, fwdTete, up, rightTete, r * 0.10f, r * 0.22f, r * 0.22f, cVent, cVent * 0.88f, cVent * 0.75f, emissifCorps);
            }
            else
            {
                // Oreilles mobiles chez les herbivores à museau.
                float repliPeur = Mathf.Clamp01(c.Peur);
                Vector3 dirOreille = (up * (1f - 0.65f * repliPeur) - fwdTete * (0.25f + 0.75f * repliPeur)).normalized;
                float longO = r * 0.46f;
                Vector3 bOG = centreTete - fwdTete * (rTete * 0.25f) - rightTete * (rTete * 0.48f) + up * (rTete * 0.55f);
                Vector3 bOD = centreTete - fwdTete * (rTete * 0.25f) + rightTete * (rTete * 0.48f) + up * (rTete * 0.55f);
                AjouterSegment3D(bOG, bOG + (dirOreille - rightTete * 0.35f) * longO, r * 0.09f, coulDos, emissifCorps);
                AjouterSegment3D(bOD, bOD + (dirOreille + rightTete * 0.35f) * longO, r * 0.09f, coulDos, emissifCorps);
            }

            // Antennes gustatives DeltaNet (organe sensoriel d'apprentissage gustatif).
            if (c.PlasticiteDelta > 0.45f)
            {
                float frim = Mathf.Sin(tempsHorloge * 7f + (c.Id % 11)) * 0.18f;
                float longA = r * (0.35f + 0.35f * c.PlasticiteDelta);
                Color cAnt = Color.Lerp(coulDos, new Color(0.95f, 0.78f, 0.32f), 0.55f);
                Vector3 aG = centreTete + fwdTete * (rTete * 0.55f) - rightTete * (rTete * 0.25f) + up * (rTete * 0.68f);
                Vector3 aD = centreTete + fwdTete * (rTete * 0.55f) + rightTete * (rTete * 0.25f) + up * (rTete * 0.68f);
                AjouterSegment3D(aG, aG + (fwdTete * 0.7f + up * 0.6f - rightTete * (0.35f + frim)).normalized * longA, r * 0.045f, cAnt, 0.15f);
                AjouterSegment3D(aD, aD + (fwdTete * 0.7f + up * 0.6f + rightTete * (0.35f - frim)).normalized * longA, r * 0.045f, cAnt, 0.15f);
            }

            // 6. Queue articulée (`longueur_queue` : 0 = sans queue, 1 = longue queue / balancier).
            if (!estRampant && (lQueue >= 0.12f || estNageur))
            {
                float longQ = r * (estNageur ? Mathf.Max(0.85f, 1.35f * lQueue) : (0.35f + 1.45f * lQueue));
                float balai = Mathf.Sin(anim.PhaseMarche) * (0.22f * vitFact) + anim.Queue;
                Vector3 q0 = centre - fwdCorps * (longCorps * 0.90f) + upCorps * (hautCorps * 0.05f);
                Vector3 dirQ1 = (-fwd + right * (balai * 0.55f) - up * (estBipede ? 0.02f : 0.10f)).normalized;
                Vector3 q1 = q0 + dirQ1 * (longQ * 0.55f);
                Vector3 dirQ2 = (-fwd + right * (balai * 1.15f) + up * 0.06f).normalized;
                Vector3 q2 = q1 + dirQ2 * (longQ * 0.50f);
                AjouterSegment3D(q0, q1, r * (estCarn ? 0.20f : 0.24f) * Mathf.Lerp(1.1f, 0.75f, elanc), coul, emissifCorps);
                AjouterSegment3D(q1, q2, r * (estCarn ? 0.11f : 0.13f) * Mathf.Lerp(1.1f, 0.75f, elanc), coulVentre, emissifCorps);
                if (aq > 0.30f)
                {
                    Color cNag = Color.Lerp(coul, new Color(0.55f, 0.90f, 1.0f), 0.45f);
                    AjouterAileron(q2, dirQ2, up, right, r * (0.28f + 0.24f * aq), r * (0.36f + 0.32f * aq), cNag, 0.10f);
                }
            }

            // 7. Nageoires pectorales (nageurs), 0 patte (rampants), bipède (2 pattes) ou 2–4 paires IK.
            if (estNageur)
            {
                Color cNag = Color.Lerp(coul, new Color(0.55f, 0.90f, 1.0f), 0.45f);
                float battement = Mathf.Sin(anim.PhaseMarche * 1.3f) * 0.32f;
                for (int sIdx = 0; sIdx < 2; sIdx++)
                {
                    float cote = sIdx == 0 ? -1f : 1f;
                    Vector3 baseNag = centre + fwd * (longCorps * 0.18f) + right * (cote * largCorps * 0.85f) - up * (hautCorps * 0.10f);
                    Vector3 dirNag = (right * cote - fwd * (0.35f + battement * cote)).normalized;
                    AjouterAileron(baseNag, dirNag, up, fwd * cote, r * 0.42f, r * 0.18f, cNag, 0.08f);
                }
            }
            else if (!estRampant && !enVol)
            {
                int nbPairesPattes = Mathf.Clamp(c.PairesPattes, 1, 4);
                float epPatte = r * Mathf.Lerp(0.14f, 0.07f, elanc) * (estBipede ? 1.25f : 1f);
                float ampFoule = r * ((estBipede ? 0.62f : 0.42f) * vitFact);
                float levePied = r * ((estBipede ? 0.40f : 0.28f) * vitFact);
                float ecartPied = largCorps + r * (estBipede ? 0.22f : Mathf.Lerp(0.32f, 0.52f, elanc));

                for (int pIdx = 0; pIdx < nbPairesPattes; pIdx++)
                {
                    float tLong = nbPairesPattes == 1 ? -0.18f : Mathf.Lerp(0.55f, -0.55f, (float)pIdx / (nbPairesPattes - 1));
                    for (int sIdx = 0; sIdx < 2; sIdx++)
                    {
                        float cote = sIdx == 0 ? -1f : 1f;
                        float phasePatte = anim.PhaseMarche + pIdx * 2.15f + (sIdx == 1 ? Mathf.PI : 0f);
                        float swing = Mathf.Cos(phasePatte) * ampFoule;
                        float lift = Mathf.Max(0f, Mathf.Sin(phasePatte)) * levePied;

                        Vector3 hanche = centre + fwdCorps * (longCorps * tLong) + right * (cote * largCorps * 0.72f) - upCorps * (hautCorps * 0.24f);
                        Vector3 piedBase = posC
                            + fwd * (longCorps * tLong + swing)
                            + rightBase * (cote * ecartPied);
                        Vector3 pied;
                        if (terrain3D.ModeSphere || dansEau || enVol)
                        {
                            pied = piedBase + hautC * (0.04f + lift);
                        }
                        else
                        {
                            float altPied = AltitudeSure(ilot, piedBase.x - orig.x, piedBase.z - orig.z);
                            pied = new Vector3(piedBase.x, altPied + 0.04f + lift, piedBase.z);
                        }

                        Vector3 genou = estBipede
                            ? (hanche + pied) * 0.5f - fwd * (r * 0.28f) + upSol * (r * 0.14f)
                            : (hanche + pied) * 0.5f + right * (cote * r * 0.24f) + upSol * (r * 0.26f);

                        AjouterSegment3D(hanche, genou, epPatte * 1.15f, coulMembre, emissifCorps);
                        AjouterSegment3D(genou, pied, epPatte * 0.82f, coulMembre * 0.85f, emissifCorps);
                    }
                }
            }

            // Ombre de contact douce au sol sous chaque créature (ou ombre portée plus large en vol).
            if (enVol)
            {
                float atten = Mathf.Clamp01(1f - hVol / 26f);
                float rOmb = r * (0.65f + 0.35f * atten);
                AjouterAnneauSurcouche(posSol + hautC * 0.16f, estC, nordC, 0.01f, rOmb, new Color(0.03f, 0.05f, 0.08f, 0.18f + 0.24f * atten));
            }
            else if (!dansEau)
            {
                AjouterAnneauSurcouche(posSol + hautC * 0.07f, estC, nordC, 0.01f, r * 1.12f, new Color(0.02f, 0.03f, 0.05f, 0.25f));
            }

            // Onde / halo de cri bioluminescent (étape 8b.3b).
            if (c.Cri > 0.10f)
            {
                float intensiteCri = Mathf.Clamp01(c.Cri);
                float phaseOnde = Mathf.Repeat(tempsHorloge * 2.1f + (c.Id % 17) * 0.13f, 1f);
                float rOnde = r * (1.25f + phaseOnde * (2.2f + 2.6f * intensiteCri));
                float epOnde = r * (0.16f + 0.14f * (1f - phaseOnde));
                float alpha = (1f - phaseOnde) * (0.28f + 0.55f * intensiteCri);
                Color colCri = estCarn
                    ? new Color(1.0f, 0.45f, 0.18f, alpha)
                    : new Color(0.28f, 0.92f, 0.98f, alpha);
                AjouterAnneauSurcouche(posC + hautC * 0.28f, estC, nordC, rOnde, rOnde + epOnde, colCri);
            }

            // Anneau fin de sélection au sol.
            if (selectionnee)
            {
                AjouterAnneauSurcouche(posC + hautC * 0.32f, estC, nordC, r * 1.48f, r * 1.72f, new Color(1f, 0.94f, 0.48f, 0.88f));
            }
        }

        // -------------------------------------------------------------------
        // Créature 3D légère (LOD satellite — 200+ FPS en vue planète)
        // -------------------------------------------------------------------

        private void DessinerCreatureLointaine3D(
            Vector3 posC, Vector3 estC, Vector3 nordC, Vector3 hautC, in GfCreature c, float lumiere)
        {
            float r = Mathf.Max(0.45f, c.Rayon);
            Vector3 fwd = (estC * Mathf.Cos(c.Orientation) + nordC * Mathf.Sin(c.Orientation)).normalized;
            Vector3 right = Vector3.Cross(hautC, fwd).normalized;

            Color coul = CouleurCreature(in c);
            Color coulSombre = coul * 0.72f;
            Color coulClair = Color.Lerp(coul, Color.white, 0.22f);

            Vector3 pBas = posC + hautC * 0.04f;
            Vector3 pTaille = posC + hautC * (r * 0.44f);
            Vector3 pDos = posC + hautC * (r * 1.04f);

            int baseIdx = oSom.Count;
            Vector2 uvCrea = new Vector2(0f, 0.75f);
            oSom.Add(pDos + fwd * (r * 0.08f));
            oNor.Add(hautC); oCol.Add(coulClair); oUv.Add(uvCrea);

            for (int i = 0; i < 6; i++)
            {
                Vector3 dir = fwd * (Cos6[i] * r * 1.15f) + right * (Sin6[i] * r * 0.90f);
                Vector3 n = (fwd * Cos6[i] + right * Sin6[i] + hautC * 0.55f).normalized;
                oSom.Add(pTaille + dir);
                oNor.Add(n); oCol.Add(coul); oUv.Add(uvCrea);
            }
            for (int i = 0; i < 6; i++)
            {
                Vector3 dir = fwd * (Cos6[i] * r * 0.85f) + right * (Sin6[i] * r * 0.68f);
                Vector3 n = (fwd * Cos6[i] + right * Sin6[i] - hautC * 0.25f).normalized;
                oSom.Add(pBas + dir);
                oNor.Add(n); oCol.Add(coulSombre); oUv.Add(uvCrea);
            }
            for (int i = 0; i < 6; i++)
            {
                int iNext = (i + 1) % 6;
                int m0 = baseIdx + 1 + i, m1 = baseIdx + 1 + iNext;
                int b0 = baseIdx + 7 + i, b1 = baseIdx + 7 + iNext;
                oIdx.Add(baseIdx); oIdx.Add(m0); oIdx.Add(m1);
                oIdx.Add(m0); oIdx.Add(b1); oIdx.Add(m1);
                oIdx.Add(m0); oIdx.Add(b0); oIdx.Add(b1);
            }

            // Yeux luisants visibles de loin la nuit pour repérer les troupeaux nocturnes !
            float noct = Mathf.Clamp01(c.VisionNocturne);
            float lueurNuit = Mathf.Clamp01(noct * Mathf.Clamp01((0.80f - lumiere) * 2.2f));
            if (modeCouleur == ModeCouleur3D.Nocturne) lueurNuit = Mathf.Max(lueurNuit, noct);
            if (lueurNuit > 0.15f)
            {
                Color cOeil = new Color(1.0f, 0.88f, 0.25f);
                AjouterEllipsoide3D(posC + fwd * (r * 0.6f) + hautC * (r * 0.92f), fwd, hautC, right,
                    r * 0.28f, r * 0.28f, r * 0.28f, cOeil, cOeil, cOeil, lueurNuit);
            }
        }

        // -------------------------------------------------------------------
        // Primitives 3D rapides (toutes normales sortantes / Cull Back)
        // -------------------------------------------------------------------

        private void AjouterEllipsoide3D(
            Vector3 c, Vector3 fwd, Vector3 up, Vector3 right,
            float rx, float ry, float rz, Color cHaut, Color cMil, Color cBas, float emissif, float matId = 0.75f)
        {
            Vector2 uv = new Vector2(emissif, matId);
            int b = oSom.Count;
            // 0 : sommet haut, 1 : sommet bas, 2..7 : anneau médian
            oSom.Add(c + up * ry); oNor.Add(up); oCol.Add(cHaut); oUv.Add(uv);
            oSom.Add(c - up * ry); oNor.Add(-up); oCol.Add(cBas); oUv.Add(uv);
            for (int i = 0; i < 6; i++)
            {
                Vector3 dir = fwd * (Cos6[i] * rx) + right * (Sin6[i] * rz);
                Vector3 n = (fwd * Cos6[i] + right * Sin6[i] + up * 0.25f).normalized;
                oSom.Add(c + dir); oNor.Add(n); oCol.Add(cMil); oUv.Add(uv);
            }
            // Remarque repère (fwd, up, right) : cross(up, fwd) = +right (main gauche Unity),
            // donc i croissant tourne de fwd vers +right = sens HORAIRE vu de +up !
            // Pour une normale sortante vers +up : (top, m0, m1) ; vers -up : (bot, m1, m0).
            for (int i = 0; i < 6; i++)
            {
                int next = (i + 1) % 6;
                int m0 = b + 2 + i, m1 = b + 2 + next;
                oIdx.Add(b); oIdx.Add(m0); oIdx.Add(m1);
                oIdx.Add(b + 1); oIdx.Add(m1); oIdx.Add(m0);
            }
        }

        private void AjouterSegment3D(Vector3 a, Vector3 bPt, float r, Color col, float emissif)
        {
            Vector3 axe = bPt - a;
            float len = axe.magnitude;
            if (len < 1e-4f) return;
            Vector3 f = axe / len;
            Vector3 refUp = Mathf.Abs(f.y) < 0.92f ? Vector3.up : Vector3.forward;
            Vector3 rt = Vector3.Cross(refUp, f).normalized * r;
            Vector3 up = Vector3.Cross(f, rt).normalized * r;

            Vector2 uv = new Vector2(emissif, 0.75f);
            int k = oSom.Count;
            // 4 sommets à la base a, 4 sommets à l'extrémité bPt (légèrement effilé ×0,72).
            Vector3[] off = { up, rt, -up, -rt };
            for (int i = 0; i < 4; i++)
            {
                Vector3 n = off[i].normalized;
                oSom.Add(a + off[i]); oNor.Add(n); oCol.Add(col); oUv.Add(uv);
                oSom.Add(bPt + off[i] * 0.72f); oNor.Add(n); oCol.Add(col * 0.92f); oUv.Add(uv);
            }
            for (int i = 0; i < 4; i++)
            {
                int next = (i + 1) % 4;
                int a0 = k + i * 2, b0 = a0 + 1;
                int a1 = k + next * 2, b1 = a1 + 1;
                // cross(off[0]=up, off[1]=rt) = +f, donc (a0, b0, b1) a normale sortante !
                oIdx.Add(a0); oIdx.Add(b0); oIdx.Add(b1);
                oIdx.Add(a0); oIdx.Add(b1); oIdx.Add(a1);
            }
        }

        private void AjouterOeil3D(Vector3 p, Vector3 fwd, Vector3 up, Vector3 latOut, float r, Color c, float emissif)
        {
            AjouterEllipsoide3D(p, fwd, up, latOut, r, r, r,
                Color.Lerp(c, Color.white, 0.25f), c, c * 0.7f, emissif, 1.0f);
        }

        private void AjouterAileron(Vector3 p, Vector3 fwd, Vector3 up, Vector3 right, float demiL, float h, Color c, float emissif)
        {
            Vector3 top = p + up * h - fwd * (demiL * 0.2f);
            Vector3 av = p + fwd * demiL;
            Vector3 ar = p - fwd * demiL;
            Vector3 l = p - right * (demiL * 0.35f);
            Vector3 d = p + right * (demiL * 0.35f);
            AjouterTrianglePlat(top, av, d, c, emissif);
            AjouterTrianglePlat(top, d, ar, c * 0.9f, emissif);
            AjouterTrianglePlat(top, ar, l, c * 0.9f, emissif);
            AjouterTrianglePlat(top, l, av, c, emissif);
        }

        private static Color CouleurEspecePlante(byte espece)
        {
            switch (espece)
            {
                case 1: return new Color(0.98f, 0.72f, 0.14f); // Or-Ambre
                case 2: return new Color(0.76f, 0.24f, 0.86f); // Pourpre-Violet
                case 3: return new Color(0.16f, 0.88f, 0.92f); // Cyan-Turquoise
                default: return new Color(0.24f, 0.82f, 0.34f); // Herbe verte
            }
        }

        private void AjouterCarcasseRealiste3D(Vector3 p, float r, float fraicheur, float rot)
        {
            // Décomposition réaliste pilotée par `fraicheur` (1.0 = proie fraîche -> 0.0 = squelette blanchi).
            Vector3 fwd = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 right = new Vector3(-fwd.z, 0f, fwd.x);
            Color cOs = Color.Lerp(new Color(0.84f, 0.80f, 0.72f), new Color(0.95f, 0.91f, 0.82f), 1f - fraicheur);
            Color cChair = Color.Lerp(new Color(0.36f, 0.16f, 0.14f), new Color(0.68f, 0.12f, 0.12f), fraicheur);
            Color cChairSombre = cChair * 0.62f;

            // 1. Masse de chair qui diminue et s'assombrit au fil de la consommation / décomposition.
            if (fraicheur > 0.18f)
            {
                float echChair = Mathf.Lerp(0.42f, 1.08f, fraicheur);
                Vector3 centreChair = p + Vector3.up * (r * 0.34f * echChair) - fwd * (r * 0.10f);
                AjouterEllipsoide3D(centreChair, fwd, Vector3.up, right,
                    r * 1.45f * echChair, r * 0.48f * echChair, r * 0.88f * echChair,
                    cChair * 1.15f, cChair, cChairSombre, 0f, 0.75f);
            }

            // 2. Colonne vertébrale courbée + 3 paires de côtes arquées en ivoire.
            Vector3 pQueue = p - fwd * (r * 1.45f) + right * (r * 0.35f) + Vector3.up * (r * 0.12f);
            Vector3 pMil = p + Vector3.up * (r * 0.24f);
            Vector3 pCou = p + fwd * (r * 1.20f) - right * (r * 0.22f) + Vector3.up * (r * 0.20f);
            AjouterSegment3D(pQueue, pMil, r * 0.13f, cOs, 0f);
            AjouterSegment3D(pMil, pCou, r * 0.14f, cOs, 0f);

            for (int i = -1; i <= 1; i++)
            {
                float t = i * 0.42f;
                Vector3 baseCote = pMil + fwd * (r * t);
                float hautCote = r * (0.76f - 0.12f * Mathf.Abs(i));
                float largCote = r * (0.72f - 0.10f * Mathf.Abs(i));
                // Côtes gauches & droites courbées vers le haut puis refermées en cage thoracique.
                Vector3 midG = baseCote - right * largCote + Vector3.up * (hautCote * 0.62f);
                Vector3 topG = baseCote - right * (largCote * 0.32f) + Vector3.up * hautCote;
                Vector3 midD = baseCote + right * largCote + Vector3.up * (hautCote * 0.56f);
                Vector3 topD = baseCote + right * (largCote * 0.28f) + Vector3.up * (hautCote * 0.92f);
                AjouterSegment3D(baseCote, midG, r * 0.08f, cOs, 0f);
                AjouterSegment3D(midG, topG, r * 0.065f, cOs * 0.96f, 0f);
                AjouterSegment3D(baseCote, midD, r * 0.08f, cOs, 0f);
                AjouterSegment3D(midD, topD, r * 0.065f, cOs * 0.96f, 0f);
            }

            // 3. Crâne / mâchoire blanchi posé sur le côté à l'avant.
            Vector3 pCrane = pCou + fwd * (r * 0.42f) + Vector3.up * (r * 0.08f);
            AjouterEllipsoide3D(pCrane, fwd, Vector3.up, right, r * 0.42f, r * 0.30f, r * 0.34f,
                Color.Lerp(cOs, Color.white, 0.2f), cOs, cOs * 0.72f, 0f, 0.75f);
            AjouterSegment3D(pCrane + fwd * (r * 0.20f), pCrane + fwd * (r * 0.62f) - Vector3.up * (r * 0.08f), r * 0.12f, cOs * 0.92f, 0f);
        }

        private static int ClasserBiomePlante(string nomIlot)
        {
            if (string.IsNullOrEmpty(nomIlot)) return 0;
            string n = nomIlot.ToLowerInvariant();
            if (n.Contains("foret")) return 1;
            if (n.Contains("polaire") || n.Contains("arctique") || n.Contains("antarctique")) return 2;
            if (n.Contains("aride")) return 3;
            if (n.Contains("ocean")) return 4;
            return 0; // savane
        }

        private void AjouterPlanteClimat3D(
            float x, float y, float z, float r, byte espece, Color cEsp, int biome, bool estAlgue, float rot, float temps)
        {
            Vector3 p = new Vector3(x, y, z);
            if (estAlgue)
            {
                AjouterAlgueKelp3D(p, r, espece, cEsp, rot, temps);
                return;
            }

            if (espece == 0)
            {
                switch (biome)
                {
                    case 1: AjouterFougere3D(p, r, rot, new Color(0.14f, 0.48f, 0.20f), new Color(0.32f, 0.72f, 0.28f)); break;
                    case 2: AjouterMousseArctique3D(p, r, rot); break;
                    case 3: AjouterAgaveDesert3D(p, r, rot); break;
                    case 4: AjouterFougere3D(p, r * 1.15f, rot, new Color(0.12f, 0.56f, 0.28f), new Color(0.36f, 0.82f, 0.34f)); break;
                    default: AjouterHerbeSavane3D(p, r, rot); break;
                }
                return;
            }

            // Espèces riches/toxiques (1 = Or, 2 = Pourpre, 3 = Cyan) : flore distincte par climat.
            switch (biome)
            {
                case 3: // Aride : figuier de Barbarie / cactus fleuri
                    AjouterCactusFleuri3D(p, r, cEsp, rot);
                    break;
                case 1: // Forêt : champignons lumineux (espèces 2/3) ou buisson de baies (espèce 1)
                    if (espece >= 2 || rot > Mathf.PI)
                        AjouterChampignon3D(p, r, cEsp, rot);
                    else
                        AjouterArbusteBaies3D(p, r, cEsp, rot, new Color(0.14f, 0.42f, 0.20f));
                    break;
                case 2: // Polaire : rosette givrée à baies alpines éclatantes
                    AjouterBaiesPolaires3D(p, r, cEsp, rot);
                    break;
                case 4: // Océan / îles tropicales : fleur / hibiscus tropical à cœur fruité
                    AjouterFleurTropicale3D(p, r, cEsp, rot);
                    break;
                default: // Savane : buisson fleuri / baies de savane
                    AjouterArbusteBaies3D(p, r, cEsp, rot, new Color(0.36f, 0.52f, 0.20f));
                    break;
            }
        }

        private void AjouterFeuilleCourbe3D(
            Vector3 basePt, Vector3 dirHoriz, float longueur, float largeur, float hauteur, float retombe,
            Color cBase, Color cPointe, float emissif)
        {
            Vector3 lat = new Vector3(-dirHoriz.z, 0f, dirHoriz.x) * (largeur * 0.5f);
            Vector3 pMid = basePt + dirHoriz * (longueur * 0.52f) + Vector3.up * hauteur;
            Vector3 pTip = basePt + dirHoriz * longueur + Vector3.up * Mathf.Max(0.05f, hauteur - retombe);
            AjouterTrianglePlante(basePt, pMid + lat, pMid - lat, cBase, emissif);
            AjouterTrianglePlante(basePt, pMid - lat, pMid + lat, cBase * 0.90f, emissif);
            AjouterTrianglePlante(pMid - lat, pMid + lat, pTip, cPointe, emissif);
            AjouterTrianglePlante(pMid + lat, pMid - lat, pTip, cPointe * 0.90f, emissif);
        }

        private void AjouterTrianglePlante(Vector3 a, Vector3 b, Vector3 c, Color col, float emissif)
        {
            Vector3 n = Vector3.Cross(b - a, c - a).normalized;
            if (n.sqrMagnitude < 0.01f) n = Vector3.up;
            Vector2 uv = new Vector2(emissif, 0.50f);
            int k = oSom.Count;
            oSom.Add(a); oSom.Add(b); oSom.Add(c);
            oNor.Add(n); oNor.Add(n); oNor.Add(n);
            oCol.Add(col); oCol.Add(col); oCol.Add(col);
            oUv.Add(uv); oUv.Add(uv); oUv.Add(uv);
            oIdx.Add(k); oIdx.Add(k + 1); oIdx.Add(k + 2);
        }

        private void AjouterHerbeSavane3D(Vector3 p, float r, float rot)
        {
            Color cBas = new Color(0.42f, 0.52f, 0.18f);
            Color cHaut = new Color(0.76f, 0.74f, 0.28f);
            for (int i = 0; i < 5; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                float ech = 0.82f + 0.34f * ((i * 37) % 5) / 4f;
                AjouterFeuilleCourbe3D(p, d, r * 1.45f * ech, r * 0.38f, r * 1.75f * ech, r * 0.45f, cBas, cHaut, 0.04f);
            }
        }

        private void AjouterFougere3D(Vector3 p, float r, float rot, Color cBas, Color cPointe)
        {
            for (int i = 0; i < 5; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuilleCourbe3D(p + Vector3.up * (r * 0.08f), d, r * 1.95f, r * 0.72f, r * 1.05f, r * 0.52f, cBas, cPointe, 0.05f);
            }
        }

        private void AjouterMousseArctique3D(Vector3 p, float r, float rot)
        {
            // Coussinet bas de mousse arctique + brins givrés bleu-vert.
            Color cMousse = new Color(0.32f, 0.56f, 0.48f);
            Color cGivre = new Color(0.70f, 0.86f, 0.84f);
            AjouterEllipsoide3D(p + Vector3.up * (r * 0.28f), Vector3.forward, Vector3.up, Vector3.right,
                r * 1.05f, r * 0.42f, r * 0.92f, cGivre, cMousse, cMousse * 0.72f, 0.04f, 0.50f);
            for (int i = 0; i < 3; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuilleCourbe3D(p + Vector3.up * (r * 0.32f), d, r * 0.95f, r * 0.34f, r * 0.75f, r * 0.22f, cMousse, cGivre, 0.06f);
            }
        }

        private void AjouterAgaveDesert3D(Vector3 p, float r, float rot)
        {
            // Rosette d'agave / aloès rigide vert-glauque.
            Color cBas = new Color(0.24f, 0.46f, 0.34f);
            Color cTip = new Color(0.56f, 0.74f, 0.52f);
            for (int i = 0; i < 6; i++)
            {
                float a = rot + i * (Mathf.PI / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                bool interieur = (i % 2) == 0;
                AjouterFeuilleCourbe3D(p, d,
                    r * (interieur ? 1.15f : 1.75f),
                    r * 0.52f,
                    r * (interieur ? 1.55f : 0.95f),
                    r * 0.12f,
                    cBas, cTip, 0.04f);
            }
        }

        private void AjouterAlgueKelp3D(Vector3 p, float r, byte espece, Color cEsp, float rot, float temps)
        {
            // 3 rubans d'algues ondulant doucement dans le courant.
            Color cBase = new Color(0.08f, 0.44f, 0.38f);
            Color cHaut = Color.Lerp(new Color(0.18f, 0.82f, 0.62f), cEsp, espece > 0 ? 0.52f : 0.15f);
            float ondul = Mathf.Sin(temps * 2.0f + rot) * (r * 0.42f);
            for (int i = 0; i < 3; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 pBase = p + d * (r * 0.25f) - Vector3.up * (r * 0.65f);
                Vector3 dOnd = (d * 0.55f + new Vector3(ondul, 0f, -ondul * 0.7f)).normalized;
                AjouterFeuilleCourbe3D(pBase, dOnd, r * 1.15f, r * 0.44f, r * 1.35f, r * 0.15f, cBase, cHaut, espece > 0 ? 0.28f : 0.12f);
            }
            if (espece > 0)
            {
                AjouterEllipsoide3D(p + Vector3.up * (r * 0.35f), Vector3.forward, Vector3.up, Vector3.right,
                    r * 0.36f, r * 0.36f, r * 0.36f, Color.Lerp(cEsp, Color.white, 0.3f), cEsp, cEsp * 0.75f, 0.42f, 0.50f);
            }
        }

        private void AjouterChampignon3D(Vector3 p, float r, Color cChapeau, float rot)
        {
            // Grand champignon forestier + petit voisin.
            Color pied = new Color(0.88f, 0.84f, 0.74f);
            Vector3 cime = p + Vector3.up * (r * 1.25f);
            AjouterSegment3D(p, cime, r * 0.24f, pied, 0.04f);
            AjouterEllipsoide3D(cime + Vector3.up * (r * 0.12f), Vector3.forward, Vector3.up, Vector3.right,
                r * 0.96f, r * 0.46f, r * 0.96f, Color.Lerp(cChapeau, Color.white, 0.25f), cChapeau, cChapeau * 0.62f, 0.36f, 0.50f);

            Vector3 off = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot)) * (r * 0.78f);
            Vector3 cime2 = p + off + Vector3.up * (r * 0.78f);
            AjouterSegment3D(p + off, cime2, r * 0.16f, pied * 0.94f, 0.04f);
            AjouterEllipsoide3D(cime2 + Vector3.up * (r * 0.08f), Vector3.forward, Vector3.up, Vector3.right,
                r * 0.58f, r * 0.30f, r * 0.58f, Color.Lerp(cChapeau, Color.white, 0.20f), cChapeau * 0.94f, cChapeau * 0.60f, 0.30f, 0.50f);
        }

        private void AjouterCactusFleuri3D(Vector3 p, float r, Color cFleur, float rot)
        {
            // Figuier de Barbarie : raquettes ovales vertes + fleurs/figues colorées au sommet.
            Vector3 fwd = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 right = new Vector3(-fwd.z, 0f, fwd.x);
            Color cCact = new Color(0.20f, 0.52f, 0.26f);
            Vector3 p1 = p + Vector3.up * (r * 0.68f);
            AjouterEllipsoide3D(p1, fwd, Vector3.up, right, r * 0.72f, r * 0.82f, r * 0.26f, cCact * 1.1f, cCact, cCact * 0.72f, 0.04f, 0.50f);
            Vector3 p2 = p1 + fwd * (r * 0.55f) + Vector3.up * (r * 0.72f);
            AjouterEllipsoide3D(p2, fwd, Vector3.up, right, r * 0.52f, r * 0.60f, r * 0.22f, cCact * 1.15f, cCact, cCact * 0.74f, 0.04f, 0.50f);
            // Fleurs / fruits lumineux au sommet des raquettes.
            AjouterEllipsoide3D(p2 + Vector3.up * (r * 0.62f), fwd, Vector3.up, right, r * 0.38f, r * 0.34f, r * 0.38f,
                Color.Lerp(cFleur, Color.white, 0.32f), cFleur, cFleur * 0.75f, 0.40f, 0.50f);
            AjouterEllipsoide3D(p1 - fwd * (r * 0.35f) + Vector3.up * (r * 0.82f), fwd, Vector3.up, right, r * 0.30f, r * 0.28f, r * 0.30f,
                Color.Lerp(cFleur, Color.white, 0.28f), cFleur, cFleur * 0.75f, 0.36f, 0.50f);
        }

        private void AjouterBaiesPolaires3D(Vector3 p, float r, Color cBaie, float rot)
        {
            // Rosette basse de feuilles sombres givrées + 3 baies alpines bien contrastées sur la neige.
            Color cFeuille = new Color(0.16f, 0.34f, 0.32f);
            Color cPointe = new Color(0.48f, 0.68f, 0.68f);
            for (int i = 0; i < 4; i++)
            {
                float a = rot + i * (Mathf.PI * 0.5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuilleCourbe3D(p, d, r * 1.35f, r * 0.55f, r * 0.62f, r * 0.26f, cFeuille, cPointe, 0.04f);
            }
            for (int b = 0; b < 3; b++)
            {
                float a = rot + b * (Mathf.PI * 2f / 3f) + 0.4f;
                Vector3 pb = p + new Vector3(Mathf.Cos(a) * r * 0.42f, r * (0.62f + 0.14f * (b % 2)), Mathf.Sin(a) * r * 0.42f);
                AjouterEllipsoide3D(pb, Vector3.forward, Vector3.up, Vector3.right, r * 0.34f, r * 0.34f, r * 0.34f,
                    Color.Lerp(cBaie, Color.white, 0.35f), cBaie, cBaie * 0.72f, 0.42f, 0.50f);
            }
        }

        private void AjouterFleurTropicale3D(Vector3 p, float r, Color cFleur, float rot)
        {
            // Feuilles larges + grande corolle tropicale à 5 pétales et cœur fruité.
            Color cFeuille = new Color(0.14f, 0.54f, 0.26f);
            for (int i = 0; i < 3; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuilleCourbe3D(p, d, r * 1.65f, r * 0.78f, r * 0.75f, r * 0.35f, cFeuille, cFeuille * 1.25f, 0.04f);
            }
            Vector3 coeur = p + Vector3.up * (r * 0.95f);
            for (int i = 0; i < 5; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuilleCourbe3D(coeur, d, r * 0.95f, r * 0.56f, r * 0.38f, r * 0.18f, cFleur, Color.Lerp(cFleur, Color.white, 0.32f), 0.32f);
            }
            AjouterEllipsoide3D(coeur + Vector3.up * (r * 0.15f), Vector3.forward, Vector3.up, Vector3.right,
                r * 0.34f, r * 0.28f, r * 0.34f, Color.white, new Color(1.0f, 0.88f, 0.30f), cFleur, 0.46f, 0.50f);
        }

        private void AjouterArbusteBaies3D(Vector3 p, float r, Color cBaie, float rot, Color cFeuillage)
        {
            // Tige courte + 4 feuilles étalées + grappe de 3 fruits lumineux.
            Vector3 cime = p + Vector3.up * (r * 0.72f);
            AjouterSegment3D(p, cime, r * 0.14f, new Color(0.42f, 0.28f, 0.18f), 0.02f);
            for (int i = 0; i < 4; i++)
            {
                float a = rot + i * (Mathf.PI * 0.5f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                AjouterFeuilleCourbe3D(cime, d, r * 1.45f, r * 0.68f, r * 0.65f, r * 0.30f, cFeuillage, cFeuillage * 1.28f, 0.05f);
            }
            for (int b = 0; b < 3; b++)
            {
                float a = rot + b * (Mathf.PI * 2f / 3f) + 0.35f;
                Vector3 pb = cime + new Vector3(Mathf.Cos(a) * r * 0.48f, r * (0.48f + 0.18f * (b == 0 ? 1f : 0f)), Mathf.Sin(a) * r * 0.48f);
                AjouterEllipsoide3D(pb, Vector3.forward, Vector3.up, Vector3.right, r * 0.34f, r * 0.34f, r * 0.34f,
                    Color.Lerp(cBaie, Color.white, 0.35f), cBaie, cBaie * 0.72f, 0.40f, 0.50f);
            }
        }

        // -------------------------------------------------------------------
        // Surcouches 3D (saisons, cônes de vue, trace continue)
        // -------------------------------------------------------------------

        private void DessinerZoneSaison3D(RenduTerrain3D terrain3D, int rangIlot, Vector3 orig, EtatIlot3D ilot)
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

            Color col = richesse >= 1f
                ? new Color(0.32f, 0.90f, 0.38f, 0.16f)
                : new Color(0.45f, 0.72f, 0.88f, 0.12f);

            const int segs = 40;
            float rInt = rayon * 0.90f;
            for (int i = 0; i < segs; i++)
            {
                float a0 = i * Mathf.PI * 2f / segs;
                float a1 = (i + 1) * Mathf.PI * 2f / segs;
                float x0a = cx + Mathf.Cos(a0) * rInt, y0a = cy + Mathf.Sin(a0) * rInt;
                float x0b = cx + Mathf.Cos(a0) * rayon, y0b = cy + Mathf.Sin(a0) * rayon;
                float x1a = cx + Mathf.Cos(a1) * rInt, y1a = cy + Mathf.Sin(a1) * rInt;
                float x1b = cx + Mathf.Cos(a1) * rayon, y1b = cy + Mathf.Sin(a1) * rayon;

                // Ne dessine pas l'anneau saisonnier au-dessus des lacs et rivières.
                if (ilot.Terrain != null && ilot.Terrain.Actif)
                {
                    float hm = ilot.Terrain.Hauteur(0.5f * (x0b + x1b), 0.5f * (y0b + y1b), l, h);
                    if (hm < ilot.Terrain.NiveauEau + 0.1f) continue;
                }

                float h0a = AltitudeSure(ilot, x0a, y0a) + 0.45f;
                float h0b = AltitudeSure(ilot, x0b, y0b) + 0.45f;
                float h1a = AltitudeSure(ilot, x1a, y1a) + 0.45f;
                float h1b = AltitudeSure(ilot, x1b, y1b) + 0.45f;

                terrain3D.ConvertirVersMonde3D(rangIlot, x0a, y0a, h0a, out Vector3 p0a, out _, out _, out _);
                terrain3D.ConvertirVersMonde3D(rangIlot, x0b, y0b, h0b, out Vector3 p0b, out _, out _, out _);
                terrain3D.ConvertirVersMonde3D(rangIlot, x1b, y1b, h1b, out Vector3 p1b, out _, out _, out _);
                terrain3D.ConvertirVersMonde3D(rangIlot, x1a, y1a, h1a, out Vector3 p1a, out _, out _, out _);

                int b = sSom.Count;
                sSom.Add(p0a);
                sSom.Add(p0b);
                sSom.Add(p1b);
                sSom.Add(p1a);
                sCol.Add(col); sCol.Add(col); sCol.Add(col); sCol.Add(col);
                sIdx.Add(b); sIdx.Add(b + 1); sIdx.Add(b + 2);
                sIdx.Add(b); sIdx.Add(b + 2); sIdx.Add(b + 3);
            }
        }

        private void DessinerConesVision3D(
            RenduTerrain3D terrain3D, int rangIlot, Vector3 orig, EtatIlot3D ilot, in GfCreature c, DetailCreature d, float lumiere)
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
                float y0 = Mathf.Max(AltitudeSure(ilot, ox, oy), ilot.Terrain != null && ilot.Terrain.Actif ? ilot.Terrain.NiveauEau : float.MinValue) + 0.65f + Mathf.Max(0f, c.HauteurVol);

                const int tranches = 10;
                int bCentre = sSom.Count;
                terrain3D.ConvertirVersMonde3D(rangIlot, ox, oy, y0, out Vector3 pCentre, out _, out _, out _);
                sSom.Add(pCentre);
                sCol.Add(col);
                for (int i = 0; i <= tranches; i++)
                {
                    float a = dir - org.demi_angle + (2f * org.demi_angle * i / tranches);
                    float px = ox + Mathf.Cos(a) * portee;
                    float py = oy + Mathf.Sin(a) * portee;
                    float altPt = AltitudeSure(ilot, px, py);
                    if (ilot.Terrain != null && ilot.Terrain.Actif && altPt < ilot.Terrain.NiveauEau)
                        altPt = ilot.Terrain.NiveauEau;
                    float pyAlt = altPt + 0.55f + Mathf.Max(0f, c.HauteurVol);
                    terrain3D.ConvertirVersMonde3D(rangIlot, px, py, pyAlt, out Vector3 pBord, out _, out _, out _);
                    sSom.Add(pBord);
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

        private void DessinerTrace3D(IReadOnlyList<Vector3> pts, bool modeSphere)
        {
            int n = pts.Count;
            if (n < 2) return;

            int debutRuban = -1;
            for (int i = 0; i < n; i++)
            {
                Vector3 p = pts[i];
                if (i > 0 && (p - pts[i - 1]).sqrMagnitude > 2500f) debutRuban = -1;

                Vector3 tangente = Vector3.zero;
                if (i > 0) tangente += p - pts[i - 1];
                if (i + 1 < n) tangente += pts[i + 1] - p;
                Vector3 up = modeSphere && p.sqrMagnitude > 1e-4f ? p.normalized : Vector3.up;
                tangente = Vector3.ProjectOnPlane(tangente, up);
                if (tangente.sqrMagnitude < 1e-6f) tangente = Vector3.forward;
                tangente.Normalize();

                float t = (float)i / (n - 1);
                float demiLarg = Mathf.Lerp(0.05f, 0.14f, t);
                Vector3 perp = Vector3.Cross(up, tangente).normalized * demiLarg;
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

        private void AjouterAnneauSurcouche(Vector3 centre, Vector3 est, Vector3 nord, float rInt, float rExt, Color c)
        {
            const int segs = 20;
            for (int i = 0; i < segs; i++)
            {
                float a0 = i * Mathf.PI * 2f / segs;
                float a1 = (i + 1) * Mathf.PI * 2f / segs;
                Vector3 d0 = est * Mathf.Cos(a0) + nord * Mathf.Sin(a0);
                Vector3 d1 = est * Mathf.Cos(a1) + nord * Mathf.Sin(a1);
                int k = sSom.Count;
                sSom.Add(centre + d0 * rInt);
                sSom.Add(centre + d0 * rExt);
                sSom.Add(centre + d1 * rExt);
                sSom.Add(centre + d1 * rInt);
                sCol.Add(c); sCol.Add(c); sCol.Add(c); sCol.Add(c);
                sIdx.Add(k); sIdx.Add(k + 1); sIdx.Add(k + 2);
                sIdx.Add(k); sIdx.Add(k + 2); sIdx.Add(k + 3);
            }
        }

        private void AjouterPyramideGranule(float x, float y, float z, float r, float h, Color c, float emissif)
        {
            int b = oSom.Count;
            Vector2 uv = new Vector2(emissif, 0.50f);
            Vector3 pTop = new Vector3(x, y + h, z);
            oSom.Add(pTop); oNor.Add(Vector3.up); oCol.Add(Color.Lerp(c, Color.white, 0.25f)); oUv.Add(uv);
            oSom.Add(new Vector3(x + r, y, z)); oNor.Add(new Vector3(0.8f, 0.6f, 0f)); oCol.Add(c * 0.85f); oUv.Add(uv);
            oSom.Add(new Vector3(x, y, z + r)); oNor.Add(new Vector3(0f, 0.6f, 0.8f)); oCol.Add(c * 0.85f); oUv.Add(uv);
            oSom.Add(new Vector3(x - r, y, z)); oNor.Add(new Vector3(-0.8f, 0.6f, 0f)); oCol.Add(c * 0.85f); oUv.Add(uv);
            oSom.Add(new Vector3(x, y, z - r)); oNor.Add(new Vector3(0f, 0.6f, -0.8f)); oCol.Add(c * 0.85f); oUv.Add(uv);

            oIdx.Add(b); oIdx.Add(b + 2); oIdx.Add(b + 1);
            oIdx.Add(b); oIdx.Add(b + 3); oIdx.Add(b + 2);
            oIdx.Add(b); oIdx.Add(b + 4); oIdx.Add(b + 3);
            oIdx.Add(b); oIdx.Add(b + 1); oIdx.Add(b + 4);
        }

        private void AjouterPyramideOrientee(
            Vector3 p, Vector3 est, Vector3 nord, Vector3 haut, float r, float h, Color c, float emissif)
        {
            int b = oSom.Count;
            Vector2 uv = new Vector2(emissif, 0.50f);
            Color cBase = c * 0.85f;
            oSom.Add(p + haut * h); oNor.Add(haut); oCol.Add(Color.Lerp(c, Color.white, 0.25f)); oUv.Add(uv);
            oSom.Add(p + est * r); oNor.Add(est * 0.8f + haut * 0.6f); oCol.Add(cBase); oUv.Add(uv);
            oSom.Add(p + nord * r); oNor.Add(nord * 0.8f + haut * 0.6f); oCol.Add(cBase); oUv.Add(uv);
            oSom.Add(p - est * r); oNor.Add(-est * 0.8f + haut * 0.6f); oCol.Add(cBase); oUv.Add(uv);
            oSom.Add(p - nord * r); oNor.Add(-nord * 0.8f + haut * 0.6f); oCol.Add(cBase); oUv.Add(uv);

            oIdx.Add(b); oIdx.Add(b + 2); oIdx.Add(b + 1);
            oIdx.Add(b); oIdx.Add(b + 3); oIdx.Add(b + 2);
            oIdx.Add(b); oIdx.Add(b + 4); oIdx.Add(b + 3);
            oIdx.Add(b); oIdx.Add(b + 1); oIdx.Add(b + 4);
        }

        private void AjouterTrianglePlat(Vector3 a, Vector3 b, Vector3 c, Color col, float emissif)
        {
            Vector3 n = Vector3.Cross(b - a, c - a).normalized;
            if (n.sqrMagnitude < 0.01f) n = Vector3.up;
            Vector2 uv = new Vector2(emissif, 0.75f);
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
                    return Color.Lerp(new Color(0.95f, 0.78f, 0.28f), new Color(0.32f, 0.56f, 1.0f), Mathf.Clamp01(c.VisionNocturne));
                case ModeCouleur3D.Origine:
                {
                    int idx = Mathf.Clamp(c.IlotOrigine - 1, 0, PaletteOrigine.Length - 1);
                    return PaletteOrigine[idx];
                }
                case ModeCouleur3D.Espece:
                    return CouleurPourEspece(c.EspeceId);
                default:
                {
                    float t = Mathf.Clamp01(c.Teinte);
                    float noctAssombri = 1f - 0.24f * Mathf.Clamp01(c.VisionNocturne);
                    if (c.Classe == 2)
                    {
                        // Carnivores : palette chaude variée (cramoisi, corail, orange brûlé, bordeaux, pourpre).
                        float h = Mathf.Repeat(0.95f + t * 0.14f, 1f);
                        return Color.HSVToRGB(h, 0.72f, 0.86f * noctAssombri);
                    }
                    if (c.Classe == 1)
                    {
                        float h = 0.08f + t * 0.07f;
                        return Color.HSVToRGB(h, 0.74f, 0.90f * noctAssombri);
                    }
                    // Herbivores : riche palette naturelle par lignée (ocre, olive, émeraude, menthe, turquoise, azur, glacier).
                    float hH = 0.14f + t * 0.44f;
                    float sat = 0.46f + 0.28f * Mathf.Sin(t * Mathf.PI);
                    return Color.HSVToRGB(hH, sat, 0.86f * noctAssombri);
                }
            }
        }

        public static Color CouleurPourEspece(uint especeId)
        {
            if (especeId == 0)
                return new Color(0.62f, 0.66f, 0.72f);
            float h = Mathf.Repeat(especeId * 0.61803398875f + 0.13f, 1f);
            float sat = 0.72f + 0.16f * ((especeId % 3u) * 0.5f);
            float val = 0.88f - 0.10f * ((especeId / 3u) % 2u);
            return Color.HSVToRGB(h, Mathf.Clamp01(sat), val);
        }

        private static Color CouleurCamouflageBiome(int biome, bool dansEau)
        {
            if (dansEau) return new Color(0.14f, 0.36f, 0.48f);
            switch (biome)
            {
                case 1: return new Color(0.24f, 0.42f, 0.22f); // forêt
                case 2: return new Color(0.76f, 0.82f, 0.88f); // polaire / neige
                case 3: return new Color(0.68f, 0.56f, 0.36f); // aride / sable
                case 4: return new Color(0.32f, 0.48f, 0.34f); // océan / atoll
                default: return new Color(0.46f, 0.54f, 0.30f); // savane
            }
        }

        private static Vector3 NormaleTerrain(EtatIlot3D ilot, float x, float y, Vector3 est, Vector3 nord, Vector3 haut)
        {
            if (ilot.Terrain == null || !ilot.Terrain.Actif) return haut;
            float l = ilot.Stats.Largeur;
            float h = ilot.Stats.Hauteur;
            float dx = 1.6f;
            float hx = ilot.Terrain.Hauteur(x + dx, y, l, h) - ilot.Terrain.Hauteur(x - dx, y, l, h);
            float hz = ilot.Terrain.Hauteur(x, y + dx, l, h) - ilot.Terrain.Hauteur(x, y - dx, l, h);
            Vector3 n = (haut - est * (hx / (2f * dx)) - nord * (hz / (2f * dx))).normalized;
            return Vector3.Lerp(haut, n, 0.75f).normalized;
        }

        private static float AltitudeSure(EtatIlot3D ilot, float x, float y)
        {
            if (ilot.Terrain != null && ilot.Terrain.Actif)
                return Mathf.Max(ilot.Terrain.NiveauEau, ilot.Terrain.Hauteur(x, y, ilot.Stats.Largeur, ilot.Stats.Hauteur));
            return 0.6f;
        }

        public bool TrouverCreatureSousRayon(
            RenduTerrain3D terrain3D, EtatIlot3D[] ilots, Ray rayon, float distanceCam,
            out int rangIlot, out ulong id, out float distanceRayon)
        {
            rangIlot = -1;
            id = 0;
            distanceRayon = float.MaxValue;
            if (terrain3D == null || ilots == null) return false;

            float meilleurDistRayon = float.MaxValue;
            float meilleurDistCam = float.MaxValue;
            float margeZoom = Mathf.Clamp(distanceCam * 0.016f, 0.6f, 10f);
            bool modeSphere = terrain3D.ModeSphere;

            for (int r = 0; r < ilots.Length; r++)
            {
                EtatIlot3D ilot = ilots[r];
                for (int k = 0; k < ilot.NbCreatures; k++)
                {
                    GfCreature c = ilot.Creatures[k];
                    float altSol = (ilot.Terrain != null && ilot.Terrain.Actif && c.Altitude < ilot.Terrain.NiveauEau)
                        ? (ilot.Terrain.NiveauEau - 0.12f)
                        : c.Altitude;
                    float altVisuelle = altSol + Mathf.Max(0f, c.HauteurVol);
                    terrain3D.ConvertirVersMonde3D(r, c.X, c.Y, altVisuelle + c.Rayon * 0.6f, out Vector3 centre, out _, out _, out Vector3 haut);
                    if (modeSphere && Vector3.Dot(haut, rayon.direction) > 0.12f) continue;
                    Vector3 vers = centre - rayon.origin;
                    float proj = Vector3.Dot(vers, rayon.direction);
                    if (proj <= 0f) continue;
                    Vector3 plusProche = rayon.origin + rayon.direction * proj;
                    float dRay = Vector3.Distance(centre, plusProche);
                    float seuil = Mathf.Max(c.Rayon * 1.65f, margeZoom);
                    if (dRay <= seuil && (proj < meilleurDistCam || (Mathf.Abs(proj - meilleurDistCam) < 0.01f && dRay < meilleurDistRayon)))
                    {
                        meilleurDistRayon = dRay;
                        meilleurDistCam = proj;
                        rangIlot = r;
                        id = c.Id;
                    }
                }
            }
            distanceRayon = meilleurDistCam;
            return id != 0;
        }

        public bool TrouverGranuleSousRayon(
            RenduTerrain3D terrain3D, EtatIlot3D[] ilots, Ray rayon, float distanceCam,
            out int rangIlot, out int indexGranule, out GfGranule granule, out float distanceRayon)
        {
            rangIlot = -1;
            indexGranule = -1;
            granule = default;
            distanceRayon = float.MaxValue;
            if (terrain3D == null || ilots == null) return false;

            float meilleurDistRayon = float.MaxValue;
            float meilleurDistCam = float.MaxValue;
            float margeZoom = Mathf.Clamp(distanceCam * 0.014f, 0.5f, 6f);
            bool modeSphere = terrain3D.ModeSphere;

            for (int r = 0; r < ilots.Length; r++)
            {
                EtatIlot3D ilot = ilots[r];
                float rGran = Mathf.Max(0.45f, ilot.Stats.RayonGranule * 1.15f);
                float seuil = Mathf.Max(rGran * 2.2f, margeZoom);
                Vector3 orig = terrain3D.OrigineIlot(r);

                for (int k = 0; k < ilot.NbGranules; k++)
                {
                    GfGranule g = ilot.Granules[k];
                    bool estAlgue = ilot.Terrain != null && ilot.Terrain.Actif && g.Altitude < ilot.Terrain.NiveauEau;
                    float wy = estAlgue ? (ilot.Terrain.NiveauEau - 0.04f) : g.Altitude;
                    Vector3 posG;
                    if (modeSphere)
                    {
                        terrain3D.ConvertirVersMonde3D(r, g.X, g.Y, wy, out posG, out _, out _, out Vector3 hautG);
                        if (Vector3.Dot(hautG, rayon.direction) > 0.12f) continue;
                    }
                    else
                    {
                        posG = new Vector3(orig.x + g.X, wy, orig.z + g.Y);
                    }

                    Vector3 centre = posG + (modeSphere ? posG.normalized : Vector3.up) * (rGran * 0.6f);
                    Vector3 vers = centre - rayon.origin;
                    float proj = Vector3.Dot(vers, rayon.direction);
                    if (proj <= 0f) continue;
                    Vector3 plusProche = rayon.origin + rayon.direction * proj;
                    float dRay = Vector3.Distance(centre, plusProche);
                    if (dRay <= seuil && (proj < meilleurDistCam || (Mathf.Abs(proj - meilleurDistCam) < 0.01f && dRay < meilleurDistRayon)))
                    {
                        meilleurDistRayon = dRay;
                        meilleurDistCam = proj;
                        rangIlot = r;
                        indexGranule = k;
                        granule = g;
                    }
                }
            }
            distanceRayon = meilleurDistCam;
            return rangIlot >= 0;
        }
    }
}
