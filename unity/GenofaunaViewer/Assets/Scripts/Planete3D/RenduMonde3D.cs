// Rendu 3D batché des créatures articulées (étape 8b.2), animation procédurale
// (pattes IK 2 segments, roulis en virage, ressorts secondaires tête/queue,
// mâchoires animées, yeux dérivés du génome), plantes 3D, carcasses et surcouches.
//
// Tout le vivant tient dans deux maillages dynamiques (IndexFormat.UInt32) avec
// niveau de détail automatique (LOD) selon la distance à la caméra pour garder
// 120–250 FPS aussi bien en vue satellite qu'en gros plan macro.

using System.Collections.Generic;
using Genofauna.Continent;
using Genofauna.Planete3D.Faune;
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
        Espece,
        SignauxAB,
        NicheHebb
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
        public GfNid[] Nids;
        public int NbNids;
        public GfObjetPhysique[] ObjetsPhysiques;
        public int NbObjetsPhysiques;
        public float[] SolVivant;
        public int SolVivantResolution;
        public TerrainIlot Terrain;
    }

    public class RenduMonde3D : MonoBehaviour
    {
        public Material materiauOpaque;
        public Material materiauSurcouche;
        public ModeCouleur3D modeCouleur = ModeCouleur3D.Regime;
        public bool afficherSaisons = true;
        public bool afficherOndesCommunication = true;
        public bool afficherLiensMeute = true;
        public bool afficherSolVivant = false;

        private float seuilLodDetail = 165f;
        private float seuilLodMacro = 100f;
        private float seuilLodPlante = 140f;
        private float intervallePlantesS = 0.13f;
        private QualiteGraphique3D qualiteGranules = QualiteGraphique3D.Eleve;

        public void AppliquerReglages(ReglagesGraphiques3D r)
        {
            if (r == null) return;
            qualiteGranules = r.Qualite;
            seuilLodDetail = r.SeuilLodDetail;
            seuilLodMacro = r.SeuilLodMacro;
            seuilLodPlante = r.SeuilLodPlante;
            intervallePlantesS = r.IntervallePlantesS;
            afficherOndesCommunication = r.AfficherOndesCommunication;
            afficherLiensMeute = r.AfficherLiensMeute;
            afficherSolVivant = r.AfficherSolVivant;
            AnimateurFaune?.AppliquerQualite(r.Qualite);
            plantesSales = true;
        }

        private struct EtatAnim
        {
            public float PhaseMarche;
            public float Roulis;
            public float Tangage;
            public float SpineBend;
            public float Queue;
            public float Tete;
            public float Machoire;
            public float PhaseAile;
            public float Embuscade;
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

        // GPU Instancing des granules végétales vivantes (Étape 19bis-b).
        private static readonly int IdCouleurInstance = Shader.PropertyToID("_CouleurInstance");
        private sealed class LotGranule
        {
            public TypePlanteGranuleInstanciee Type;
            public readonly Matrix4x4[] Matrices = new Matrix4x4[RenduFloreInstanciee3D.MaxInstancesParLot];
            public readonly Vector4[] Couleurs = new Vector4[RenduFloreInstanciee3D.MaxInstancesParLot];
            public readonly MaterialPropertyBlock Props = new MaterialPropertyBlock();
            public int Count;
            public Vector3 Centre;
            public float Rayon;
            public Vector3 Normale;
        }

        private Material materiauGranulesInstancie;
        private BibliothequeMaillagesFlore3D biblioGranules;
        private readonly List<Matrix4x4>[] matsGranules = new List<Matrix4x4>[BibliothequeMaillagesFlore3D.NombreGranules];
        private readonly List<Vector4>[] colsGranules = new List<Vector4>[BibliothequeMaillagesFlore3D.NombreGranules];
        private readonly List<LotGranule> poolLotsGranules = new List<LotGranule>(64);
        private int nbLotsGranulesActifs;
        private readonly Plane[] plansFrustumGranules = new Plane[6];
        private bool enVitrineSolo;
        private bool modeSphereGranules;
        private float rayonSphereGranules = 255f;
        public AnimateurFaune3D AnimateurFaune { get; private set; }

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
        private static readonly float[] Cos10 =
        {
            1f, 0.809017f, 0.309017f, -0.309017f, -0.809017f,
            -1f, -0.809017f, -0.309017f, 0.309017f, 0.809017f
        };
        private static readonly float[] Sin10 =
        {
            0f, 0.587785f, 0.951057f, 0.951057f, 0.587785f,
            0f, -0.587785f, -0.951057f, -0.951057f, -0.587785f
        };

        private void EnsureMeshes()
        {
            if (biblioGranules == null)
            {
                biblioGranules = new BibliothequeMaillagesFlore3D();
                for (int i = 0; i < matsGranules.Length; i++)
                {
                    matsGranules[i] = new List<Matrix4x4>(128);
                    colsGranules[i] = new List<Vector4>(128);
                }
            }
            if (materiauGranulesInstancie == null && materiauOpaque != null)
            {
                materiauGranulesInstancie = new Material(materiauOpaque)
                {
                    name = "GranulesInstanciees3D",
                    enableInstancing = true,
                };
            }
            if (AnimateurFaune == null)
            {
                Transform existant = transform.Find("AnimateurFaune3D");
                GameObject go = existant != null ? existant.gameObject : new GameObject("AnimateurFaune3D");
                go.transform.SetParent(transform, false);
                AnimateurFaune = go.GetComponent<AnimateurFaune3D>();
                if (AnimateurFaune == null) AnimateurFaune = go.AddComponent<AnimateurFaune3D>();
                AnimateurFaune.Initialiser();
                AnimateurFaune.AppliquerQualite(qualiteGranules);
            }
            if (maillageOpaque != null) return;
            maillageOpaque = CreerEnfant("VivantOpaque3D", materiauOpaque);
            maillagePlantes = CreerEnfant("PlantesOpaque3D", materiauOpaque);
            maillageSurcouche = CreerEnfant("Surcouche3D", materiauSurcouche);
        }

        private void OnDestroy()
        {
            nbLotsGranulesActifs = 0;
            poolLotsGranules.Clear();
            biblioGranules?.Dispose();
            biblioGranules = null;
            if (materiauGranulesInstancie != null)
            {
                if (Application.isPlaying) Destroy(materiauGranulesInstancie);
                else DestroyImmediate(materiauGranulesInstancie);
                materiauGranulesInstancie = null;
            }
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

        /// <summary>
        /// Rendu studio haute définition d'une unique créature sur un socle 3D
        /// tournant (« Fiche Personnage / Diorama », Étape 16).
        /// </summary>
        public void DessinerVitrineSolo(
            RenduTerrain3D terrain3D,
            EtatIlot3D ilotSource,
            in GfCreature creatureSource,
            float angleSocleRad,
            float dtAnim,
            int modeAnim)
        {
            EnsureMeshes();
            enVitrineSolo = true;
            oSom.Clear(); oNor.Clear(); oCol.Clear(); oUv.Clear(); oIdx.Clear();
            sSom.Clear(); sCol.Clear(); sIdx.Clear();
            if (maillagePlantes != null) maillagePlantes.Clear();
            plantesSales = true;

            compteurImages++;
            float dt = Mathf.Clamp(dtAnim, 0f, 0.25f);
            float tempsHorloge = Time.unscaledTime;

            // Copie animée sur le socle (0 = marche, 1 = sprint/action, 2 = repos).
            GfCreature c = creatureSource;
            c.X = 0f;
            c.Y = 0f;
            c.Altitude = 0f;
            c.Orientation = angleSocleRad;
            bool estNageur = c.Aquatique > 0.68f;
            bool estVolant = c.Vol >= 0.30f;
            if (modeAnim == 0)
            {
                c.Vitesse = 3.8f;
                c.Effort = 0.45f;
                c.HauteurVol = estVolant ? (1.2f + 0.35f * Mathf.Sin(tempsHorloge * 2.2f)) : 0f;
            }
            else if (modeAnim == 1)
            {
                c.Vitesse = 8.2f;
                c.Effort = 0.88f;
                c.HauteurVol = estVolant ? (1.8f + 0.45f * Mathf.Sin(tempsHorloge * 3.4f)) : 0f;
            }
            else
            {
                c.Vitesse = 0.05f;
                c.Effort = 0.05f;
                c.HauteurVol = 0f;
            }

            float r = Mathf.Max(0.75f, c.Rayon);
            float rSocle = Mathf.Clamp(r * 2.15f, 2.2f, 5.5f);
            DessinerSocleStudio3D(rSocle, angleSocleRad, c.Classe);

            var ilotStudio = new EtatIlot3D
            {
                Rang = 0,
                Nom = ilotSource != null ? ilotSource.Nom : "studio",
                Stats = new GfStatIlot { Largeur = 40f, Hauteur = 40f },
                Terrain = new TerrainIlot
                {
                    Resolution = 1,
                    NiveauEau = -10f,
                    HauteurMax = 1f,
                    Hauteurs = new[] { 0f, 0f, 0f, 0f },
                },
            };

            Vector3 posSol = new Vector3(0f, 0.02f, 0f);
            bool enVolVitrine = estVolant && c.HauteurVol > 0.35f;
            if (AnimateurFaune != null)
            {
                CalculerPaletteCreature(ilotStudio, in c, false, out Color cCorps, out Color cDos, out Color cVentre, out _);
                AnimateurFaune.DessinerVitrineSolo(in c, angleSocleRad, tempsHorloge, cCorps, cDos, cVentre, enVolVitrine, estNageur);
            }
            else
            {
                Vector3 posC = posSol + Vector3.up * (estNageur ? (r * 0.72f) : Mathf.Max(0f, c.HauteurVol));
                DessinerCreatureArticulee3D(
                    terrain3D, Vector3.zero, ilotStudio, 0, in c,
                    posSol, posC, Vector3.right, Vector3.forward, Vector3.up,
                    1.0f, dt, tempsHorloge, false, true);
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

        private void DessinerSocleStudio3D(float rSocle, float angleRot, byte classe)
        {
            const int segs = 24;
            Color cTop = new Color(0.11f, 0.16f, 0.24f);
            Color cFlanc = new Color(0.06f, 0.09f, 0.15f);
            Color cBase = new Color(0.04f, 0.06f, 0.10f);
            Color cAccent = classe == 2
                ? new Color(0.96f, 0.42f, 0.28f)
                : (classe == 1 ? new Color(0.96f, 0.74f, 0.22f) : new Color(0.22f, 0.88f, 0.96f));

            float hHaut = 0f;
            float hBas = -0.52f;
            float rBase = rSocle * 1.12f;
            Vector2 uvMetal = new Vector2(0.04f, 1.0f);

            int idxCentre = oSom.Count;
            oSom.Add(new Vector3(0f, hHaut, 0f));
            oNor.Add(Vector3.up);
            oCol.Add(Color.Lerp(cTop, cAccent, 0.08f));
            oUv.Add(uvMetal);

            int debHaut = oSom.Count;
            for (int i = 0; i < segs; i++)
            {
                float a = angleRot + i * (Mathf.PI * 2f / segs);
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                oSom.Add(new Vector3(ca * rSocle, hHaut, sa * rSocle));
                oNor.Add(Vector3.up);
                oCol.Add(cTop);
                oUv.Add(uvMetal);
            }
            for (int i = 0; i < segs; i++)
            {
                int next = (i + 1) % segs;
                oIdx.Add(idxCentre);
                oIdx.Add(debHaut + next);
                oIdx.Add(debHaut + i);
            }

            // Flanc biseauté du socle tournant.
            int debFlanc = oSom.Count;
            for (int i = 0; i < segs; i++)
            {
                float a = angleRot + i * (Mathf.PI * 2f / segs);
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                Vector3 n = new Vector3(ca, 0.25f, sa).normalized;
                oSom.Add(new Vector3(ca * rSocle, hHaut, sa * rSocle));
                oNor.Add(n); oCol.Add(cFlanc); oUv.Add(uvMetal);
                oSom.Add(new Vector3(ca * rBase, hBas, sa * rBase));
                oNor.Add(n); oCol.Add(cBase); oUv.Add(uvMetal);
            }
            for (int i = 0; i < segs; i++)
            {
                int next = (i + 1) % segs;
                int a0 = debFlanc + i * 2;
                int a1 = a0 + 1;
                int b0 = debFlanc + next * 2;
                int b1 = b0 + 1;
                oIdx.Add(a0); oIdx.Add(b0); oIdx.Add(b1);
                oIdx.Add(a0); oIdx.Add(b1); oIdx.Add(a1);
            }

            // Anneau lumineux périphérique + graduations rotatives du plateau.
            AjouterAnneauSurcouche(new Vector3(0f, 0.02f, 0f), Vector3.right, Vector3.forward,
                rSocle * 0.92f, rSocle * 0.99f, new Color(cAccent.r, cAccent.g, cAccent.b, 0.78f));
            AjouterAnneauSurcouche(new Vector3(0f, 0.015f, 0f), Vector3.right, Vector3.forward,
                rSocle * 0.56f, rSocle * 0.59f, new Color(cAccent.r, cAccent.g, cAccent.b, 0.28f));
        }

        public void Effacer()
        {
            anims.Clear();
            AnimateurFaune?.Effacer();
            pSurfSom.Clear();
            pSurfCol.Clear();
            pSurfIdx.Clear();
            nbLotsGranulesActifs = 0;
            for (int i = 0; i < matsGranules.Length; i++)
            {
                matsGranules[i]?.Clear();
                colsGranules[i]?.Clear();
            }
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
            enVitrineSolo = false;
            oSom.Clear(); oNor.Clear(); oCol.Clear(); oUv.Clear(); oIdx.Clear();
            sSom.Clear(); sCol.Clear(); sIdx.Clear();

            if (terrain3D == null || ilots == null)
            {
                Effacer();
                return;
            }

            compteurImages++;
            float dt = Mathf.Clamp(dtAnim, 0f, 0.25f);
            float tempsHorloge = Time.unscaledTime;
            float seuilLodDetailSq = seuilLodDetail * seuilLodDetail;
            bool modeSphereGlobal = terrain3D.ModeSphere;
            modeSphereGranules = modeSphereGlobal;
            rayonSphereGranules = terrain3D.RayonSphere;
            float seuilHorizonGran = terrain3D.RayonSphere - 26f;
            float seuilHorizonCrea = terrain3D.RayonSphere - 44f;
            Vector3 dirCamNorm = (modeSphereGlobal && posCamera.sqrMagnitude > 1e-4f) ? posCamera.normalized : Vector3.up;

            // Les plantes vivantes sont en GPU Instancing : plus de reconstruction CPU sur mouvement caméra.
            bool doitReconstruirePlantes = plantesSales
                || forcerPlantes
                || (tempsHorloge - tempsDernierMaillagePlantes >= intervallePlantesS);

            // Passe carcasses (CPU, peu nombreuses) + mise à jour des lots GPU de plantes vivantes.
            if (doitReconstruirePlantes)
            {
                for (int i = 0; i < matsGranules.Length; i++)
                {
                    matsGranules[i]?.Clear();
                    colsGranules[i]?.Clear();
                }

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
                    Vector3 orig = terrain3D.OrigineIlot(r);
                    bool modeSphere = modeSphereGlobal;
                    float rGran = Mathf.Max(0.45f, ilot.Stats.RayonGranule * 1.15f);
                    int biomePlante = ClasserBiomePlante(ilot.Nom);
                    for (int k = 0; k < ilot.NbGranules; k++)
                    {
                        GfGranule g = ilot.Granules[k];
                        bool estAlgue = ilot.Terrain != null && ilot.Terrain.Actif && g.Altitude < ilot.Terrain.NiveauEau;
                        float profEau = estAlgue ? Mathf.Max(0f, ilot.Terrain.NiveauEau - g.Altitude) : 0f;
                        bool estNenuphar = estAlgue && profEau <= 0.42f;
                        float wy = estAlgue ? (estNenuphar ? ilot.Terrain.NiveauEau + 0.015f : g.Altitude) : g.Altitude;
                        Vector3 posG, estG = Vector3.right, nordG = Vector3.forward, hautG = Vector3.up;
                        if (modeSphere)
                        {
                            terrain3D.ConvertirVersMonde3D(r, g.X, g.Y, wy, out posG, out estG, out nordG, out hautG);
                        }
                        else
                        {
                            posG = new Vector3(orig.x + g.X, wy, orig.z + g.Y);
                        }

                        if (g.EstCarcasse != 0)
                        {
                            if (modeSphere && (hautG.x * posCamera.x + hautG.y * posCamera.y + hautG.z * posCamera.z < seuilHorizonGran))
                                continue;
                            float dx = posG.x - posCamera.x;
                            float dy = posG.y - posCamera.y;
                            float dz = posG.z - posCamera.z;
                            bool proche = (dx * dx + dy * dy + dz * dz) <= seuilLodPlante * seuilLodPlante;
                            float f = Mathf.Clamp01(g.Fraicheur);
                            int debutO = oSom.Count;
                            float gx = modeSphere ? 0f : posG.x;
                            float gy = modeSphere ? 0f : posG.y;
                            float gz = modeSphere ? 0f : posG.z;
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
                                Color cCarc = Color.Lerp(new Color(0.42f, 0.30f, 0.24f), new Color(0.84f, 0.22f, 0.20f), f);
                                float ech = 0.72f + 0.48f * f;
                                AjouterPyramideGranule(gx, gy, gz, rGran * 1.35f * ech, rGran * 0.85f * ech, cCarc, 0f);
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
                        else
                        {
                            float hDet = Mathf.Abs(Mathf.Sin(g.X * 12.9898f + g.Y * 78.233f) * 43758.5453f);
                            float frac = hDet - Mathf.Floor(hDet);
                            float rotPl = frac * (Mathf.PI * 2f);
                            float echPl = (0.84f + 0.36f * Mathf.Repeat(hDet * 3.17f, 1f)) * 1.28f;
                            TypePlanteGranuleInstanciee typeG = BibliothequeMaillagesFlore3D.ChoisirTypeGranule(
                                biomePlante, g.Espece, estAlgue, estNenuphar, frac >= 0.5f);

                            Quaternion qBase = modeSphere ? Quaternion.LookRotation(nordG, hautG) : Quaternion.identity;
                            Quaternion qRot = qBase * Quaternion.AngleAxis(rotPl * Mathf.Rad2Deg, Vector3.up);
                            Vector3 sc;
                            Vector4 teinte;
                            if (estAlgue && !estNenuphar)
                            {
                                float hKelp = CalculerHauteurKelpImmergee(rGran, profEau);
                                sc = new Vector3(rGran * echPl * 0.92f, hKelp, rGran * echPl * 0.92f);
                                teinte = new Vector4(0.84f, 0.94f, 0.88f, 1f);
                            }
                            else if (estNenuphar)
                            {
                                sc = new Vector3(rGran * 1.15f, 1.0f, rGran * 1.15f);
                                teinte = new Vector4(0.92f, 0.98f, 0.90f, 1f);
                            }
                            else
                            {
                                sc = Vector3.one * (rGran * echPl);
                                float varT = (Mathf.Repeat(hDet * 7.13f, 1f) - 0.5f) * 0.16f;
                                teinte = new Vector4(1f + varT, 1f + varT * 0.7f, 1f - varT * 0.5f, 1f);
                            }

                            int idxT = (int)typeG;
                            if (idxT >= 0 && idxT < matsGranules.Length && matsGranules[idxT] != null)
                            {
                                matsGranules[idxT].Add(Matrix4x4.TRS(posG, qRot, sc));
                                colsGranules[idxT].Add(teinte);
                            }
                        }
                    }
                }

                ReconstruireLotsGranules();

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

            // Passe créatures (squelettes LOD0 + GPU Instancing LOD1/LOD2), essaims et surcouches dynamiques.
            bool faunePbrActive = AnimateurFaune != null;
            if (faunePbrActive)
                AnimateurFaune.DebutFrame(modeSphereGlobal, terrain3D.RayonSphere);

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

                // 1. Zone fertile saisonnière drapée sur le relief + sol vivant (étape 16).
                if (afficherSaisons && ilot.Stats.PeriodeSaisonNourriture > 0f)
                {
                    DessinerZoneSaison3D(terrain3D, r, orig, ilot);
                }
                if (afficherSolVivant && ilot.SolVivant != null && ilot.SolVivantResolution > 0)
                {
                    DessinerSolVivant3D(terrain3D, r, ilot);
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

                // 2 ter. Nids & abris physiques construits par la faune (étape 12).
                if (ilot.Nids != null && ilot.NbNids > 0)
                {
                    for (int k = 0; k < ilot.NbNids; k++)
                    {
                        GfNid nid = ilot.Nids[k];
                        terrain3D.ConvertirVersMonde3D(r, nid.X, nid.Y, nid.Altitude,
                            out Vector3 posN, out Vector3 estN, out Vector3 nordN, out Vector3 hautN);
                        if (modeSphere && (hautN.x * posCamera.x + hautN.y * posCamera.y + hautN.z * posCamera.z < seuilHorizonGran))
                            continue;
                        float d2 = (posN - posCamera).sqrMagnitude;
                        if (d2 > 340f * 340f) continue;
                        DessinerNid3D(posN, estN, nordN, hautN, in nid, d2 < 140f * 140f, lumiere, ilot.Stats.CoutFroidNord);
                    }
                }

                // 2 quater. Objets physiques unifiés V2.3 & outils/coques V1 (Étapes 17c & 18c).
                if (ilot.ObjetsPhysiques != null && ilot.NbObjetsPhysiques > 0)
                {
                    for (int k = 0; k < ilot.NbObjetsPhysiques; k++)
                    {
                        GfObjetPhysique obj = ilot.ObjetsPhysiques[k];
                        terrain3D.ConvertirVersMonde3D(r, obj.X, obj.Y, obj.Altitude,
                            out Vector3 posO, out Vector3 estO, out Vector3 nordO, out Vector3 hautO);
                        if (modeSphere && (hautO.x * posCamera.x + hautO.y * posCamera.y + hautO.z * posCamera.z < seuilHorizonGran))
                            continue;
                        float d2 = (posO - posCamera).sqrMagnitude;
                        if (d2 > 340f * 340f) continue;
                        DessinerObjetPhysique3D(posO, estO, nordO, hautO, in obj, d2 < 140f * 140f);
                    }
                }

                // 3. Créatures 3D articulées avec LOD automatique.
                float seuilLodMacroSq = seuilLodMacro * seuilLodMacro;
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
                    float distSq = dx * dx + dy * dy + dz * dz;
                    bool detaille = selectionnee || distSq <= seuilLodDetailSq;
                    bool hauteDef = selectionnee || distSq <= seuilLodMacroSq;

                    if (faunePbrActive)
                    {
                        CalculerPaletteCreature(ilot, in c, selectionnee, out Color cCorps, out Color cDos, out Color cVentre, out float emissifC);
                        AnimateurFaune.SoumettreCreature(
                            r, in c, posSol, posC, estC, nordC, hautC, posCamera,
                            seuilLodDetailSq, dt, tempsHorloge, cCorps, cDos, cVentre, emissifC, dansEau, selectionnee);
                        if (detaille)
                        {
                            DessinerSurcouchesCreature(in c, posSol, posC, estC, nordC, hautC, tempsHorloge, dansEau, hVol > 0.35f, selectionnee);
                        }
                    }
                    else if (detaille)
                        DessinerCreatureArticulee3D(terrain3D, orig, ilot, r, in c, posSol, posC, estC, nordC, hautC, lumiere, dt, tempsHorloge, selectionnee, hauteDef);
                    else
                        DessinerCreatureLointaine3D(posC, estC, nordC, hautC, in c, lumiere);
                }

                // 3 bis. Arcs tactiques de chasse coordonnée en meute (étape 16).
                if (afficherLiensMeute && ilot.NbCreatures >= 2)
                {
                    DessinerLiensMeute3D(terrain3D, r, ilot, posCamera, seuilLodDetailSq);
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

            if (faunePbrActive)
                AnimateurFaune.FinFrame(tempsHorloge);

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

        private void DessinerNid3D(
            Vector3 pos, Vector3 est, Vector3 nord, Vector3 haut, in GfNid nid, bool proche,
            float lumiere, float coutFroidNord)
        {
            float integ = Mathf.Clamp01(nid.Integrite);
            float rVis = Mathf.Clamp(nid.Rayon * 0.42f, 1.4f, 4.2f) * (0.65f + 0.35f * integ);
            float hBord = (0.38f + 0.65f * integ);

            Color cBrindille1 = new Color(0.46f, 0.34f, 0.20f);
            Color cBrindille2 = new Color(0.58f, 0.46f, 0.28f);
            Color cEsp = CouleurPourEspece(nid.EspeceId);
            Color cCoussin = Color.Lerp(new Color(0.32f, 0.46f, 0.22f), cEsp, 0.35f);

            // Rembourrage central douillet au creux du nid (chaleur accrue la nuit / en polaire).
            float facteurFroid = Mathf.Clamp01((0.78f - lumiere) * 1.4f + coutFroidNord * 0.45f);
            AjouterEllipsoide3D(pos + haut * (hBord * 0.24f), nord, haut, est,
                rVis * 0.78f, hBord * 0.28f, rVis * 0.78f,
                Color.Lerp(cCoussin, Color.white, 0.14f), cCoussin, cCoussin * 0.65f, 0.04f + 0.22f * facteurFroid * integ, 0.50f);

            // Rempart circulaire tressé de brindilles/terre en relief.
            int segs = proche ? 12 : 8;
            float rTube = 0.22f + 0.24f * integ;
            for (int i = 0; i < segs; i++)
            {
                float a0 = i * (Mathf.PI * 2f / segs);
                float a1 = (i + 1) * (Mathf.PI * 2f / segs);
                float aMid = 0.5f * (a0 + a1);
                float varR = 1f + 0.08f * Mathf.Sin(i * 2.7f);
                Vector3 p0 = pos + (est * Mathf.Cos(a0) + nord * Mathf.Sin(a0)) * (rVis * varR) + haut * (hBord * 0.45f);
                Vector3 p1 = pos + (est * Mathf.Cos(a1) + nord * Mathf.Sin(a1)) * (rVis * (1f + 0.08f * Mathf.Sin((i + 1) * 2.7f))) + haut * (hBord * 0.48f);
                AjouterSegment3D(p0, p1, rTube, (i % 2 == 0) ? cBrindille1 : cBrindille2, 0.02f);
                if (proche && i % 2 == 0)
                {
                    // Brindilles saillantes entrecroisées pour un aspect de vrai nid tressé.
                    Vector3 tang = (est * (-Mathf.Sin(aMid)) + nord * Mathf.Cos(aMid));
                    Vector3 rad = (est * Mathf.Cos(aMid) + nord * Mathf.Sin(aMid));
                    Vector3 pA = (p0 + p1) * 0.5f - tang * (rVis * 0.34f) - rad * (rTube * 0.4f) + haut * (rTube * 0.35f);
                    Vector3 pB = (p0 + p1) * 0.5f + tang * (rVis * 0.34f) + rad * (rTube * 0.6f) + haut * (rTube * 0.55f);
                    AjouterSegment3D(pA, pB, rTube * 0.42f, cBrindille2 * 0.92f, 0.02f);
                }
            }

            // Caches alimentaires visibles empilées au cœur du nid (proportionnel à `DepotsCaches`).
            int nbCaches = Mathf.Min((int)nid.DepotsCaches, proche ? 7 : 3);
            for (int cIdx = 0; cIdx < nbCaches; cIdx++)
            {
                float ac = cIdx * 2.39996f;
                float rc = (cIdx == 0) ? 0f : (rVis * (0.20f + 0.07f * cIdx));
                Vector3 pc = pos + (est * Mathf.Cos(ac) + nord * Mathf.Sin(ac)) * rc + haut * (hBord * 0.52f + 0.14f);
                Color cFruit = CouleurEspecePlante((byte)(1 + (cIdx % 3)));
                AjouterEllipsoide3D(pc, nord, haut, est, 0.34f, 0.28f, 0.34f,
                    Color.Lerp(cFruit, Color.white, 0.32f), cFruit, cFruit * 0.72f, 0.36f, 1.0f);
            }

            // Auréole thermique chaude la nuit ou en polaire (visualise l'abri thermique -75 % froid).
            if (facteurFroid > 0.20f && integ > 0.15f)
            {
                AjouterAnneauSurcouche(pos + haut * 0.07f, est, nord, 0.15f, nid.Rayon * 0.88f,
                    new Color(1.0f, 0.62f, 0.20f, 0.11f * facteurFroid * integ));
            }

            // Halo territorial discret au sol montrant le rayon d'abri du nid.
            AjouterAnneauSurcouche(pos + haut * 0.09f, est, nord, nid.Rayon * 0.92f, nid.Rayon,
                new Color(cEsp.r, cEsp.g, cEsp.b, 0.14f + 0.18f * integ));
        }

        private void DessinerObjetPhysique3D(
            Vector3 pos, Vector3 est, Vector3 nord, Vector3 haut, in GfObjetPhysique obj, bool proche)
        {
            float r = Mathf.Clamp(obj.Rayon * 0.72f, 0.45f, 2.2f);
            float integ = Mathf.Clamp01(obj.Integrite);
            bool porte = obj.PorteurId != 0;
            bool ancre = obj.Ancre != 0;
            Vector3 centre = pos + haut * (porte ? (r * 0.95f + 0.45f) : (r * 0.46f));

            if (obj.Genre == 1 || (obj.Genre == 0 && obj.Masse <= 2.0f))
            {
                // Objet léger portable (pierre / outil simple) : galet gris chaud facetté.
                Color cRoche = porte ? new Color(0.84f, 0.76f, 0.56f) : new Color(0.58f, 0.60f, 0.64f);
                AjouterEllipsoide3D(centre, nord, haut, est, r * 1.05f, r * 0.65f, r * 0.88f,
                    Color.Lerp(cRoche, Color.white, 0.18f), cRoche, cRoche * 0.55f,
                    porte ? 0.25f : 0.02f, 0.55f);
                if (porte)
                {
                    AjouterAnneauSurcouche(pos + haut * 0.12f, est, nord, r * 0.9f, r * 1.35f,
                        new Color(1.0f, 0.82f, 0.24f, 0.45f));
                }
            }
            else if (obj.Genre == 2 || (obj.EnergieInterne > 0f && obj.Masse <= 4.5f))
            {
                // Coque dure / bloc moyen énergétique fracturable à l'outil : ambre doré cristallin.
                Color cCoque = Color.Lerp(new Color(0.45f, 0.28f, 0.12f), new Color(0.95f, 0.68f, 0.20f), integ);
                AjouterEllipsoide3D(centre, nord, haut, est, r * 1.1f, r * 0.88f, r * 1.05f,
                    Color.Lerp(cCoque, Color.white, 0.26f), cCoque, cCoque * 0.52f,
                    0.18f * integ, 0.78f);
                if (proche)
                {
                    AjouterEllipsoide3D(centre + haut * (r * 0.45f), nord, haut, est, r * 0.55f, r * 0.42f, r * 0.55f,
                        new Color(1.0f, 0.90f, 0.52f), new Color(0.96f, 0.72f, 0.22f), cCoque * 0.7f,
                        0.32f * integ, 0.92f);
                }
            }
            else
            {
                // Bloc lourd coopératif (V2.3, masse > masse_solo_max) : monolithe ardoise + veines d'énergie.
                Color cBloc = ancre
                    ? new Color(0.28f, 0.50f, 0.58f)
                    : Color.Lerp(new Color(0.26f, 0.24f, 0.28f), new Color(0.42f, 0.46f, 0.54f), integ);
                AjouterEllipsoide3D(centre, nord, haut, est, r * 1.18f, r * 0.95f, r * 1.12f,
                    Color.Lerp(cBloc, Color.white, 0.14f), cBloc, cBloc * 0.50f,
                    0.04f, 0.62f);
                if (obj.EnergieInterne > 0f && integ > 0.05f)
                {
                    Color cVeine = ancre ? new Color(0.24f, 0.92f, 0.98f) : new Color(1.0f, 0.72f, 0.22f);
                    AjouterEllipsoide3D(centre + haut * (r * 0.55f), nord, haut, est, r * 0.52f, r * 0.32f, r * 0.52f,
                        Color.Lerp(cVeine, Color.white, 0.3f), cVeine, cVeine * 0.6f,
                        0.36f * integ, 0.95f);
                }
            }

            if (ancre)
            {
                // Abri thermique créé par liaison/ancrage d'un objet (V2.3).
                AjouterAnneauSurcouche(pos + haut * 0.08f, est, nord, r * 1.15f, r * 2.2f,
                    new Color(0.24f, 0.88f, 0.98f, 0.26f));
            }
        }

        private void CalculerPaletteCreature(
            EtatIlot3D ilot, in GfCreature c, bool selectionnee,
            out Color coul, out Color coulDos, out Color coulVentre, out float emissif)
        {
            coul = CouleurCreature(in c);
            float aq = Mathf.Clamp01(c.Aquatique);
            if (aq > 0.30f)
                coul = Color.Lerp(coul, new Color(0.18f, 0.72f, 0.96f), (aq - 0.30f) * 0.38f);
            if (modeCouleur == ModeCouleur3D.Regime && c.Camouflage > 0.12f)
            {
                float immob = Mathf.Clamp01(1f - c.Vitesse / 4.0f);
                float tCam = Mathf.Clamp01(c.Camouflage) * immob * 0.78f;
                bool dansEauC = ilot != null && ilot.Terrain != null && ilot.Terrain.Actif && c.Altitude < ilot.Terrain.NiveauEau;
                Color cSol = CouleurCamouflageBiome(ClasserBiomePlante(ilot != null ? ilot.Nom : ""), dansEauC);
                coul = Color.Lerp(coul, cSol, tCam);
            }
            if (c.Empoisonnement > 0.08f)
                coul = Color.Lerp(coul, new Color(0.54f, 0.18f, 0.76f), Mathf.Clamp01(c.Empoisonnement) * 0.55f);

            coulVentre = c.Motif == 3 ? Color.Lerp(coul, new Color(0.92f, 0.90f, 0.82f), 0.50f) : coul * 0.72f;
            coulDos = c.Motif == 1
                ? Color.Lerp(coul * 0.45f, new Color(0.14f, 0.14f, 0.16f), 0.45f)
                : Color.Lerp(coul, Color.white, c.Motif == 3 ? 0.24f : 0.12f);
            emissif = selectionnee ? 0.28f : 0f;
        }

        private void DessinerSurcouchesCreature(
            in GfCreature c, Vector3 posSol, Vector3 posC, Vector3 estC, Vector3 nordC, Vector3 hautC,
            float tempsHorloge, bool dansEau, bool enVol, bool selectionnee)
        {
            float r = Mathf.Max(0.45f, c.Rayon);
            bool estCarn = c.Classe == 2;
            float hVol = Mathf.Max(0f, c.HauteurVol);

            if (c.Empoisonnement > 0.08f)
            {
                float pPois = Mathf.Clamp01(c.Empoisonnement);
                AjouterAnneauSurcouche(posC + hautC * 0.08f, estC, nordC, r * 0.95f, r * (1.25f + 0.35f * pPois),
                    new Color(0.62f, 0.18f, 0.88f, 0.45f * pPois));
            }
            if (c.ActionNiche >= 0.72f && !enVol)
            {
                float pulse = 0.5f + 0.5f * Mathf.Sin(tempsHorloge * 7f + c.Id);
                AjouterAnneauSurcouche(posSol + hautC * 0.12f, estC, nordC, r * 1.1f, r * (1.35f + 0.35f * pulse),
                    new Color(0.95f, 0.72f, 0.26f, 0.28f + 0.22f * pulse));
            }
            if (enVol)
            {
                float atten = Mathf.Clamp01(1f - hVol / 26f);
                AjouterAnneauSurcouche(posSol + hautC * 0.16f, estC, nordC, 0.01f, r * (0.65f + 0.35f * atten),
                    new Color(0.03f, 0.05f, 0.08f, 0.18f + 0.22f * atten));
            }
            else if (!dansEau)
            {
                AjouterAnneauSurcouche(posSol + hautC * 0.07f, estC, nordC, 0.01f, r * 1.12f,
                    new Color(0.02f, 0.03f, 0.05f, 0.24f));
            }

            if (afficherOndesCommunication)
            {
                if (c.Cri > 0.10f)
                {
                    float intensiteCri = Mathf.Clamp01(c.Cri);
                    float phaseOnde = Mathf.Repeat(tempsHorloge * 2.1f + (c.Id % 17) * 0.13f, 1f);
                    float rOnde = r * (1.25f + phaseOnde * (2.2f + 2.6f * intensiteCri));
                    float epOnde = r * (0.16f + 0.14f * (1f - phaseOnde));
                    float alpha = (1f - phaseOnde) * (0.28f + 0.55f * intensiteCri);
                    Color colCri = estCarn ? new Color(1.0f, 0.45f, 0.18f, alpha) : new Color(0.28f, 0.92f, 0.98f, alpha);
                    AjouterAnneauSurcouche(posC + hautC * 0.28f, estC, nordC, rOnde, rOnde + epOnde, colCri);
                }
                if (c.SignalA > 0.18f)
                {
                    float sA = Mathf.Clamp01(c.SignalA);
                    float ph = Mathf.Repeat(tempsHorloge * 2.6f + (c.Id % 23) * 0.11f, 1f);
                    float rO = r * (1.15f + ph * (2.8f + 3.2f * sA));
                    float ep = r * (0.18f + 0.12f * (1f - ph));
                    AjouterAnneauSurcouche(posC + hautC * 0.42f, estC, nordC, rO, rO + ep, new Color(1.0f, 0.68f, 0.16f, (1f - ph) * (0.26f + 0.52f * sA)));
                }
                if (c.SignalB > 0.18f)
                {
                    float sB = Mathf.Clamp01(c.SignalB);
                    float ph = Mathf.Repeat(tempsHorloge * 1.9f + (c.Id % 29) * 0.17f + 0.35f, 1f);
                    float rO = r * (1.20f + ph * (3.1f + 3.4f * sB));
                    float ep = r * (0.15f + 0.12f * (1f - ph));
                    AjouterAnneauSurcouche(posC + hautC * 0.36f, estC, nordC, rO, rO + ep, new Color(0.16f, 0.96f, 0.80f, (1f - ph) * (0.24f + 0.50f * sB)));
                }
            }
            if (selectionnee)
            {
                AjouterAnneauSurcouche(posC + hautC * 0.32f, estC, nordC, r * 1.48f, r * 1.72f, new Color(1f, 0.94f, 0.48f, 0.88f));
            }
        }

        private void DessinerCreatureArticulee3D(
            RenduTerrain3D terrain3D, Vector3 orig, EtatIlot3D ilot, int rangIlot, in GfCreature c,
            Vector3 posSol, Vector3 posC, Vector3 estC, Vector3 nordC, Vector3 hautC,
            float lumiere, float dt, float tempsHorloge, bool selectionnee, bool hauteDef)
        {
            ulong cle = ((ulong)(uint)rangIlot << 48) | c.Id;
            if (!anims.TryGetValue(cle, out EtatAnim anim))
            {
                anim = new EtatAnim
                {
                    PhaseMarche = (c.Id % 628) * 0.01f,
                    PhaseAile = (c.Id % 314) * 0.02f
                };
            }
            bool dansEau = ilot.Terrain != null && ilot.Terrain.Actif && c.Altitude < ilot.Terrain.NiveauEau;
            float hVol = Mathf.Max(0f, c.HauteurVol);
            bool enVol = hVol > 0.35f;
            float vit = Mathf.Clamp(c.Vitesse, 0f, 18f);
            float vitFact = Mathf.Clamp01(vit / 7.5f);

            if (dt > 0f)
            {
                float freq = vit > 0.20f ? (1.45f + vit * 1.25f) : 0.42f;
                anim.PhaseMarche = (anim.PhaseMarche + freq * dt) % (Mathf.PI * 200f);

                float kRessort = 1f - Mathf.Exp(-10f * dt);
                float kQueue = 1f - Mathf.Exp(-6.0f * dt);
                float roulisCible = Mathf.Clamp(-c.VitesseAngulaire * (enVol ? 0.42f : 0.24f), -0.58f, 0.58f);
                float spineCible = Mathf.Clamp(-c.VitesseAngulaire * 0.34f, -0.52f, 0.52f);
                float queueCible = Mathf.Clamp(-c.VitesseAngulaire * 0.52f, -0.78f, 0.78f);
                float teteCible = Mathf.Clamp(c.VitesseAngulaire * 0.28f, -0.42f, 0.42f);
                float tangageCible = enVol
                    ? Mathf.Clamp((c.Effort - 0.5f) * 0.25f, -0.18f, 0.24f)
                    : (Mathf.Sin(anim.PhaseMarche * 2f) * 0.065f * vitFact + Mathf.Clamp01(c.Effort - 0.55f) * 0.14f);
                float embuscadeCible = (c.Camouflage > 0.25f && vit < 2.2f && !enVol && !dansEau)
                    ? Mathf.Clamp01(c.Camouflage) * Mathf.Clamp01(1f - vit / 2.2f)
                    : 0f;

                anim.Roulis = Mathf.Lerp(anim.Roulis, roulisCible, kRessort);
                anim.Tangage = Mathf.Lerp(anim.Tangage, tangageCible, kRessort);
                anim.SpineBend = Mathf.Lerp(anim.SpineBend, spineCible, kRessort);
                anim.Queue = Mathf.Lerp(anim.Queue, queueCible, kQueue);
                anim.Tete = Mathf.Lerp(anim.Tete, teteCible, kRessort);
                anim.Embuscade = Mathf.Lerp(anim.Embuscade, embuscadeCible, 1f - Mathf.Exp(-4.5f * dt));

                float vitAile = enVol ? (hVol > 4.5f && c.Effort < 0.45f ? 1.8f : (7.8f + 3.4f * vitFact)) : 0f;
                anim.PhaseAile = (anim.PhaseAile + vitAile * dt) % (Mathf.PI * 200f);

                float vitMach = c.Machoire > 0.05f ? (2.4f + Mathf.Clamp01(c.Effort) * 10.5f) : 0f;
                anim.Machoire = (anim.Machoire + vitMach * dt) % (Mathf.PI * 200f);
            }
            anim.DerniereImage = compteurImages;
            anims[cle] = anim;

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

            // Roulis dynamique en virage (banking) + tangage subtil de foulée/piqué.
            float cr = Mathf.Cos(anim.Roulis), sr = Mathf.Sin(anim.Roulis);
            Vector3 right = rightBase * cr + upBase * sr;
            Vector3 upRoll = upBase * cr - rightBase * sr;
            float cp = Mathf.Cos(anim.Tangage), sp = Mathf.Sin(anim.Tangage);
            Vector3 fwdAnim = (fwd * cp - upRoll * sp).normalized;
            Vector3 up = Vector3.Cross(fwdAnim, right).normalized;

            // Morphologie héritable & dérivée du génome.
            bool estCarn = c.Classe == 2;
            bool estNageur = aq > 0.68f;
            bool estRampant = !estNageur && c.PairesPattes == 0;
            bool estBipede = !estNageur && c.PairesPattes == 1;
            float elanc = Mathf.Clamp01(c.Elancement);
            float lCou = Mathf.Clamp01(c.LongueurCou);
            float lQueue = Mathf.Clamp01(c.LongueurQueue);
            float segm = Mathf.Clamp01(c.Segmentation);

            // Respiration thoracique visible même à l'arrêt + posture d'embuscade accroupie + foulée vivante.
            float respPhase = tempsHorloge * (2.6f + 1.8f * Mathf.Clamp01(c.Fatigue) + 1.6f * Mathf.Clamp01(c.Peur)) + (c.Id % 31);
            float respOnde = Mathf.Sin(respPhase);
            float rebond = Mathf.Abs(Mathf.Sin(anim.PhaseMarche)) * ((estBipede ? 0.17f : 0.10f) * r * vitFact);
            float respiration = respOnde * (0.030f * r);
            float affaissementFatigue = Mathf.Clamp01(c.Fatigue) * (0.14f * r);
            float accroupiEmbuscade = anim.Embuscade * (0.24f * r);
            float baseGarde = estRampant ? r * 0.24f : (estBipede ? r * 0.72f : r * (0.35f + 0.18f * elanc));
            float gardeAuSol = baseGarde + rebond + respiration - affaissementFatigue - accroupiEmbuscade;
            Vector3 centre = posC + upSol * Mathf.Max(r * 0.17f, gardeAuSol);

            // Posture bipède : redresse légèrement le torse vers l'avant-haut (s'incline en sprint).
            Vector3 fwdCorps = estBipede
                ? (fwdAnim * (0.80f + 0.12f * vitFact) + up * (0.60f - 0.16f * vitFact)).normalized
                : fwdAnim;
            Vector3 upCorps = Vector3.Cross(fwdCorps, right).normalized;

            // Expansion thoracique douce à la respiration.
            float scaleResp = 1f + respOnde * 0.045f;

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
                // Corps serpentiforme / anguilliforme en 6 segments fluides ondulant latéralement.
                Vector3 prevSeg = centre + fwd * (longCorps * 0.72f);
                for (int s = 0; s < 6; s++)
                {
                    float tS = s / 5f;
                    float ond = Mathf.Sin(anim.PhaseMarche * 1.45f - s * 1.05f) * (0.20f + 0.30f * vitFact) * r;
                    Vector3 posS = centre + fwd * (longCorps * (0.58f - tS * 1.75f)) + right * (ond + anim.SpineBend * tS * r * 0.6f);
                    float rSeg = Mathf.Lerp(largCorps * 0.90f, largCorps * 0.30f, tS);
                    Color cSeg = (c.Motif == 2 && (s % 2 == 1)) ? coulRayure : coul;
                    AjouterEllipsoideAuto3D(posS, fwd, up, right, longCorps * 0.30f, hautCorps * (0.95f - 0.38f * tS), rSeg,
                        coulDos, cSeg, coulVentre, emissifCorps, 0.75f, hauteDef);
                    if (s > 0) AjouterSegmentOrganique3D(prevSeg, posS, rSeg * 0.72f, rSeg * 0.58f, cSeg * 0.92f, cSeg * 0.88f, emissifCorps, hauteDef);
                    prevSeg = posS;
                }
            }
            else if (segm > 0.50f)
            {
                // Corps segmenté / squelettique en 3 anneaux avec flexion vertébrale en virage.
                float pincement = Mathf.Lerp(0.76f, 0.44f, (segm - 0.50f) * 2f);
                float flexAr = anim.SpineBend * r * 0.45f;
                Vector3 pAv = centre + fwdCorps * (longCorps * 0.44f);
                Vector3 pAr = centre - fwdCorps * (longCorps * 0.50f) + right * flexAr;
                AjouterEllipsoideAuto3D(pAv, fwdCorps, upCorps, right, longCorps * 0.48f, hautCorps * 0.98f * scaleResp, largCorps * 0.98f * scaleResp,
                    coulDos, coul, coulVentre, emissifCorps, 0.75f, hauteDef);
                AjouterEllipsoideAuto3D(centre, fwdCorps, upCorps, right, longCorps * 0.32f, hautCorps * pincement, largCorps * pincement,
                    coulDos, c.Motif == 2 ? coulRayure : coul * 0.92f, coulVentre, emissifCorps, 0.75f, hauteDef);
                AjouterEllipsoideAuto3D(pAr, fwdCorps, upCorps, right, longCorps * 0.52f, hautCorps * 0.92f, largCorps * 0.92f,
                    coulDos, coul, coulVentre, emissifCorps, 0.75f, hauteDef);
                if (elanc > 0.55f)
                {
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
                // Torse organique articulé : poitrail respirant + croupe flexible en virage / nage ondulante.
                float ondeNage = (estNageur || dansEau) ? Mathf.Sin(anim.PhaseMarche * 1.6f) * (0.18f + 0.16f * vitFact) * r : 0f;
                float flexAr = anim.SpineBend * r * 0.42f + ondeNage;
                Vector3 pPoitrail = centre + fwdCorps * (longCorps * 0.22f) - right * (ondeNage * 0.35f);
                Vector3 pCroupe = centre - fwdCorps * (longCorps * 0.36f) + right * flexAr;
                Vector3 fwdAr = (fwdCorps - right * (anim.SpineBend * 0.35f + ondeNage * 0.25f)).normalized;
                Vector3 rightAr = Vector3.Cross(upCorps, fwdAr).normalized;

                AjouterEllipsoideAuto3D(pPoitrail, fwdCorps, upCorps, right, longCorps * 0.78f, hautCorps * 1.02f * scaleResp, largCorps * 1.02f * scaleResp,
                    coulDos, coul, coulVentre, emissifCorps, 0.75f, hauteDef);
                AjouterEllipsoideAuto3D(pCroupe, fwdAr, upCorps, rightAr, longCorps * 0.66f, hautCorps * 0.88f, largCorps * 0.88f,
                    coulDos, coul * 0.96f, coulVentre, emissifCorps, 0.75f, hauteDef);

                if (c.Motif == 1 || c.Motif == 2)
                {
                    Vector3 pB = centre + upCorps * (hautCorps * 0.76f);
                    AjouterEllipsoide3D(pB, fwdCorps, upCorps, right, longCorps * 0.76f, hautCorps * 0.24f, largCorps * 0.32f,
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

            // 1d. Ailes battantes 3D asymétriques + vol plané + rémiges (étape 9a : oiseaux & rapaces).
            if (volG >= 0.25f)
            {
                float envergure = r * (1.35f + 1.65f * volG);
                bool enPlane = enVol && hVol > 4.5f && c.Effort < 0.45f;
                // Battement asymétrique : descente puissante rapide, remontée pliée.
                float sA = Mathf.Sin(anim.PhaseAile);
                float batt = enVol
                    ? (enPlane ? (0.14f + 0.08f * sA) : (sA >= 0f ? Mathf.Pow(sA, 0.72f) : -Mathf.Pow(-sA, 1.25f)))
                    : -0.65f;
                float pliCoude = enVol && !enPlane ? Mathf.Clamp01(-batt) * 0.26f : 0f;
                Color cAileBase = Color.Lerp(coulDos, Color.white, 0.24f);
                Color cAileBout = Color.Lerp(coul, new Color(0.12f, 0.12f, 0.16f), 0.46f);
                for (int sIdx = 0; sIdx < 2; sIdx++)
                {
                    float cote = sIdx == 0 ? -1f : 1f;
                    Vector3 epaule = centre + fwdCorps * (longCorps * 0.22f) + right * (cote * largCorps * 0.78f) + upCorps * (hautCorps * 0.35f);
                    if (enVol)
                    {
                        float elev1 = batt * 0.52f + 0.14f;
                        float elev2 = batt * 0.88f - 0.06f;
                        Vector3 coude = epaule + right * (cote * envergure * (0.52f - pliCoude * 0.25f)) + up * (envergure * elev1) - fwd * (envergure * (0.08f + pliCoude * 0.15f));
                        Vector3 pointe = coude + right * (cote * envergure * (0.58f - pliCoude * 0.35f)) + up * (envergure * elev2) - fwd * (envergure * (0.28f + pliCoude * 0.22f));
                        Vector3 bordAr = epaule - fwd * (longCorps * 0.72f) + right * (cote * envergure * 0.20f);
                        Vector3 bordAr2 = coude - fwd * (longCorps * 0.56f);
                        AjouterSegmentOrganique3D(epaule, coude, r * 0.12f, r * 0.09f, cAileBase, cAileBase, emissifCorps, hauteDef);
                        AjouterSegmentOrganique3D(coude, pointe, r * 0.08f, r * 0.045f, cAileBase, cAileBout, emissifCorps, hauteDef);
                        // Voilure double-face + rémiges primaires en éventail au bout d'aile.
                        AjouterTrianglePlat(epaule, coude, bordAr, cAileBase, emissifCorps);
                        AjouterTrianglePlat(epaule, bordAr, coude, cAileBase * 0.85f, emissifCorps);
                        AjouterTrianglePlat(coude, bordAr2, bordAr, cAileBase, emissifCorps);
                        AjouterTrianglePlat(coude, bordAr, bordAr2, cAileBase * 0.85f, emissifCorps);
                        AjouterTrianglePlat(coude, pointe, bordAr2, cAileBout, emissifCorps);
                        AjouterTrianglePlat(coude, bordAr2, pointe, cAileBout * 0.85f, emissifCorps);
                        if (hauteDef)
                        {
                            for (int pl = 0; pl < 3; pl++)
                            {
                                float fPl = (pl + 1) / 3f;
                                Vector3 basePl = Vector3.Lerp(coude, pointe, 0.55f + 0.14f * pl);
                                Vector3 tipPl = pointe + right * (cote * r * (0.34f - 0.08f * pl)) - fwd * (r * (0.14f + 0.22f * fPl)) + up * (r * 0.08f);
                                AjouterSegment3D(basePl, tipPl, r * 0.032f, cAileBout, emissifCorps);
                            }
                        }
                    }
                    else
                    {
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

            // 3. Cou & tête articulée (inclinaison en construction de nid, allonge de chasse, frisson peur).
            float frissonPeur = c.Peur > 0.25f
                ? Mathf.Sin(tempsHorloge * 28f + (c.Id % 19)) * (0.07f * c.Peur)
                : 0f;
            bool enConstructionNid = c.ActionNiche >= 0.72f && !enVol;
            float picConstruction = enConstructionNid
                ? (0.28f + 0.18f * Mathf.Abs(Mathf.Sin(tempsHorloge * 9.5f + (c.Id % 13)))) * r
                : 0f;
            float allongeChasse = (estCarn && c.Effort > 0.60f) ? (r * 0.22f * (c.Effort - 0.60f) / 0.40f) : 0f;
            float headBob = estBipede ? Mathf.Sin(anim.PhaseMarche * 2f) * (0.08f * r * vitFact) : 0f;

            float yawTete = anim.Tete + frissonPeur;
            float cyT = Mathf.Cos(yawTete), syT = Mathf.Sin(yawTete);
            Vector3 fwdTete = (fwdAnim * cyT + right * syT).normalized;
            Vector3 rightTete = Vector3.Cross(up, fwdTete).normalized;
            float baisseTete = Mathf.Clamp01(c.Fatigue) * 0.22f * r + picConstruction + anim.Embuscade * 0.12f * r;
            Vector3 attacheCou = centre + fwdCorps * (longCorps * 0.84f) + upCorps * (hautCorps * 0.18f);
            float distCou = estNageur ? r * 0.08f : (r * (0.06f + 0.82f * lCou) + allongeChasse + headBob);
            float elevCou = estNageur ? 0f : (r * (0.10f + 0.52f * lCou) - baisseTete);
            Vector3 centreTete = attacheCou + fwdTete * distCou + up * elevCou;
            if (distCou > r * 0.18f)
            {
                AjouterSegmentOrganique3D(attacheCou, centreTete, r * Mathf.Lerp(0.28f, 0.18f, elanc), r * Mathf.Lerp(0.22f, 0.14f, elanc),
                    coul, coul * 0.96f, emissifCorps, hauteDef);
            }
            float rTete = r * (estCarn ? 0.52f : 0.45f) * Mathf.Lerp(1.12f, 0.86f, elanc);
            float emissifTete = Mathf.Max(emissifCorps, Mathf.Clamp01(c.Cri) * 0.55f);
            Color cTete = c.Cri > 0.15f
                ? Color.Lerp(coul, estCarn ? new Color(1f, 0.48f, 0.18f) : new Color(0.28f, 0.92f, 0.98f), Mathf.Clamp01(c.Cri) * 0.45f)
                : coul;
            AjouterEllipsoideAuto3D(centreTete, fwdTete, up, rightTete, rTete * 1.10f, rTete * 0.88f, rTete * 0.92f,
                Color.Lerp(coulDos, Color.white, 0.12f), cTete, coulVentre, emissifTete, 0.75f, hauteDef);

            // Étape 12 : nourriture portée visible directement dans la gueule/poche !
            if (c.EnergieTransportee > 0.05f)
            {
                Color cPorte = CouleurEspecePlante(c.EspeceTransportee);
                float rPorte = r * (0.26f + 0.16f * Mathf.Clamp01(c.EnergieTransportee / 25f));
                Vector3 posPorte = centreTete + fwdTete * (rTete * 1.28f) - up * (rTete * 0.10f);
                AjouterEllipsoide3D(posPorte, fwdTete, up, rightTete, rPorte * 1.15f, rPorte * 0.95f, rPorte * 1.05f,
                    Color.Lerp(cPorte, Color.white, 0.35f), cPorte, cPorte * 0.70f, 0.42f, 1.0f);
            }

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

            // Étape 16 : pavillons acoustiques stéréo (14e) & lueur synaptique Hebb (11).
            float ecoMax = Mathf.Max(c.EcouteA, c.EcouteB);
            float sigMax = Mathf.Max(c.SignalA, c.SignalB);
            if (hauteDef && (ecoMax > 0.15f || sigMax > 0.18f))
            {
                Color cAcoust = c.SignalA >= c.SignalB
                    ? new Color(1.0f, 0.72f, 0.20f)
                    : new Color(0.20f, 0.96f, 0.84f);
                float emAc = Mathf.Clamp01(Mathf.Max(ecoMax, sigMax) * 0.85f);
                float rPav = r * (0.14f + 0.10f * emAc);
                Vector3 pavG = centreTete - rightTete * (rTete * 0.94f) + up * (rTete * 0.30f);
                Vector3 pavD = centreTete + rightTete * (rTete * 0.94f) + up * (rTete * 0.30f);
                AjouterEllipsoide3D(pavG, fwdTete, up, rightTete, rPav * 0.75f, rPav * 1.15f, rPav * 0.55f, cAcoust, cAcoust, cAcoust * 0.7f, emAc, 1.0f);
                AjouterEllipsoide3D(pavD, fwdTete, up, rightTete, rPav * 0.75f, rPav * 1.15f, rPav * 0.55f, cAcoust, cAcoust, cAcoust * 0.7f, emAc, 1.0f);
            }
            if (Mathf.Abs(c.Neuromodulateur) > 0.14f)
            {
                float mag = Mathf.Clamp01(Mathf.Abs(c.Neuromodulateur));
                Color cNeu = c.Neuromodulateur > 0f
                    ? new Color(0.32f, 0.98f, 0.56f)
                    : new Color(0.98f, 0.24f, 0.62f);
                Vector3 pSyn = centreTete + up * (rTete * 1.18f);
                AjouterEllipsoide3D(pSyn, fwdTete, up, rightTete, r * 0.14f * mag, r * 0.14f * mag, r * 0.14f * mag,
                    Color.white, cNeu, cNeu * 0.7f, 0.85f * mag, 1.0f);
            }
            if (c.GraineTransportee != 0)
            {
                Color cGraine = new Color(0.45f, 0.96f, 0.36f);
                Vector3 pGr = centre - fwdCorps * (longCorps * 0.45f) + upCorps * (hautCorps * 0.95f);
                AjouterEllipsoide3D(pGr, fwdCorps, upCorps, right, r * 0.18f, r * 0.14f, r * 0.16f,
                    Color.white, cGraine, cGraine * 0.7f, 0.50f, 1.0f);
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

            // 6. Queue fluide à 3 segments ondulants (`longueur_queue`) + éventail caudal pour oiseaux/poissons.
            if (!estRampant && (lQueue >= 0.12f || estNageur || volG >= 0.25f))
            {
                float longQ = r * (estNageur ? Mathf.Max(0.95f, 1.45f * lQueue) : (0.40f + 1.55f * lQueue));
                float ampOnd = estNageur ? (0.34f + 0.36f * vitFact) : (0.20f * vitFact + 0.05f);
                float w1 = Mathf.Sin(anim.PhaseMarche * (estNageur ? 1.6f : 1.0f) - 0.6f) * ampOnd + anim.Queue * 0.45f;
                float w2 = Mathf.Sin(anim.PhaseMarche * (estNageur ? 1.6f : 1.0f) - 1.4f) * ampOnd * 1.35f + anim.Queue * 0.95f;
                float w3 = Mathf.Sin(anim.PhaseMarche * (estNageur ? 1.6f : 1.0f) - 2.2f) * ampOnd * 1.75f + anim.Queue * 1.35f;

                Vector3 q0 = centre - fwdCorps * (longCorps * 0.88f) + right * (anim.SpineBend * r * 0.40f) + upCorps * (hautCorps * 0.05f);
                Vector3 dirQ1 = (-fwdAnim + right * w1 - up * (estBipede ? 0.02f : 0.08f)).normalized;
                Vector3 q1 = q0 + dirQ1 * (longQ * 0.38f);
                Vector3 dirQ2 = (-fwdAnim + right * w2 + up * 0.04f).normalized;
                Vector3 q2 = q1 + dirQ2 * (longQ * 0.34f);
                Vector3 dirQ3 = (-fwdAnim + right * w3 + up * 0.08f).normalized;
                Vector3 q3 = q2 + dirQ3 * (longQ * 0.30f);

                float rQ0 = r * (estCarn ? 0.22f : 0.25f) * Mathf.Lerp(1.1f, 0.75f, elanc);
                AjouterSegmentOrganique3D(q0, q1, rQ0, rQ0 * 0.70f, coul, coul * 0.96f, emissifCorps, hauteDef);
                AjouterSegmentOrganique3D(q1, q2, rQ0 * 0.70f, rQ0 * 0.42f, coul * 0.94f, coulVentre, emissifCorps, hauteDef);
                AjouterSegmentOrganique3D(q2, q3, rQ0 * 0.42f, rQ0 * 0.18f, coulVentre, coulDos, emissifCorps, hauteDef);
                if (aq > 0.30f)
                {
                    // Nageoire caudale en croissant (2 lobes haut/bas).
                    Color cNag = Color.Lerp(coul, new Color(0.55f, 0.90f, 1.0f), 0.45f);
                    AjouterAileron(q3, dirQ3, up, right, r * (0.34f + 0.26f * aq), r * (0.44f + 0.34f * aq), cNag, 0.12f);
                    AjouterAileron(q3, dirQ3, -up, right, r * (0.28f + 0.20f * aq), r * (0.34f + 0.24f * aq), cNag * 0.88f, 0.08f);
                }
                else if (volG >= 0.25f)
                {
                    // Queue d'oiseau en éventail stabilisateur.
                    Vector3 qFin = q1 + dirQ2 * (r * 0.55f);
                    AjouterTrianglePlat(q1, qFin - right * (r * 0.45f), qFin + right * (r * 0.45f), coulDos, emissifCorps);
                    AjouterTrianglePlat(q1, qFin + right * (r * 0.45f), qFin - right * (r * 0.45f), coulVentre, emissifCorps);
                }
            }

            // 7. Nageoires pectorales godillantes (nageurs), 0 patte (rampants), bipède ou 2–4 paires IK avec pieds/griffes.
            if (estNageur)
            {
                Color cNag = Color.Lerp(coul, new Color(0.55f, 0.90f, 1.0f), 0.45f);
                float battement = Mathf.Sin(anim.PhaseMarche * 1.45f) * 0.38f;
                for (int sIdx = 0; sIdx < 2; sIdx++)
                {
                    float cote = sIdx == 0 ? -1f : 1f;
                    Vector3 baseNag = centre + fwdAnim * (longCorps * 0.18f) + right * (cote * largCorps * 0.85f) - up * (hautCorps * 0.10f);
                    Vector3 dirNag = (right * cote - fwdAnim * (0.35f + battement * cote) + up * (battement * 0.28f)).normalized;
                    AjouterAileron(baseNag, dirNag, up, fwdAnim * cote, r * 0.48f, r * 0.20f, cNag, 0.08f);
                }
            }
            else if (!estRampant && !enVol)
            {
                int nbPairesPattes = Mathf.Clamp(c.PairesPattes, 1, 4);
                float epPatte = r * Mathf.Lerp(0.14f, 0.075f, elanc) * (estBipede ? 1.25f : 1f);
                float ampFoule = r * ((estBipede ? 0.65f : 0.46f) * vitFact);
                float levePied = r * ((estBipede ? 0.44f : 0.30f) * vitFact);
                float ecartPied = largCorps + r * (estBipede ? 0.22f : Mathf.Lerp(0.32f, 0.54f, elanc));

                for (int pIdx = 0; pIdx < nbPairesPattes; pIdx++)
                {
                    float tLong = nbPairesPattes == 1 ? -0.18f : Mathf.Lerp(0.54f, -0.54f, (float)pIdx / (nbPairesPattes - 1));
                    for (int sIdx = 0; sIdx < 2; sIdx++)
                    {
                        float cote = sIdx == 0 ? -1f : 1f;
                        // Démarche diagonale naturelle pour quadrupèdes / trépied pour insectes.
                        float phasePatte = anim.PhaseMarche + pIdx * (nbPairesPattes == 2 ? Mathf.PI : 2.15f) + (sIdx == 1 ? Mathf.PI : 0f);
                        float swing = Mathf.Cos(phasePatte) * ampFoule;
                        float lift = Mathf.Max(0f, Mathf.Sin(phasePatte)) * levePied;

                        Vector3 hanche = centre + fwdCorps * (longCorps * tLong) + right * (cote * largCorps * 0.74f) - upCorps * (hautCorps * 0.22f);
                        Vector3 piedBase = posC
                            + fwd * (longCorps * tLong + swing)
                            + rightBase * (cote * ecartPied);
                        Vector3 pied;
                        if (terrain3D.ModeSphere || dansEau || enVol)
                        {
                            pied = piedBase + hautC * (0.05f + lift);
                        }
                        else
                        {
                            float altPied = AltitudeSure(ilot, piedBase.x - orig.x, piedBase.z - orig.z);
                            pied = new Vector3(piedBase.x, altPied + 0.05f + lift, piedBase.z);
                        }

                        Vector3 genou = estBipede
                            ? (hanche + pied) * 0.5f - fwd * (r * 0.28f) + upSol * (r * 0.16f)
                            : (hanche + pied) * 0.5f + right * (cote * r * 0.25f) + upSol * (r * 0.28f);

                        AjouterSegmentOrganique3D(hanche, genou, epPatte * 0.98f, epPatte * 0.68f, coul * 0.92f, coulMembre, emissifCorps, hauteDef);
                        AjouterSegmentOrganique3D(genou, pied, epPatte * 0.66f, epPatte * 0.44f, coulMembre, coulMembre * 0.76f, emissifCorps, hauteDef);
                        if (hauteDef)
                        {
                            // Articulation du genou + patte / sabot / griffe au contact du sol.
                            AjouterEllipsoide3D(genou, fwd, upSol, rightBase,
                                epPatte * 0.74f, epPatte * 0.72f, epPatte * 0.74f,
                                coulMembre * 0.95f, coulMembre * 0.78f, coulMembre * 0.60f, emissifCorps);
                            AjouterEllipsoide3D(pied + fwd * (epPatte * 0.40f), fwd, upSol, rightBase,
                                epPatte * 1.15f, epPatte * 0.45f, epPatte * 0.80f,
                                coulMembre * 0.82f, coulMembre * 0.64f, coulMembre * 0.46f, emissifCorps);
                        }
                    }
                }
            }

            // Halo discret de construction active de nid (étape 12).
            if (enConstructionNid)
            {
                float pulse = 0.5f + 0.5f * Mathf.Sin(tempsHorloge * 7f + c.Id);
                AjouterAnneauSurcouche(posSol + hautC * 0.12f, estC, nordC, r * 1.1f, r * (1.35f + 0.35f * pulse),
                    new Color(0.95f, 0.72f, 0.26f, 0.28f + 0.22f * pulse));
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

            // Onde / halo de cri bioluminescent (étape 8b.3b) & communication stéréo multi-canaux SigA / SigB (étape 13/14e/16).
            if (afficherOndesCommunication)
            {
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
                if (c.SignalA > 0.18f)
                {
                    float sA = Mathf.Clamp01(c.SignalA);
                    float ph = Mathf.Repeat(tempsHorloge * 2.6f + (c.Id % 23) * 0.11f, 1f);
                    float rO = r * (1.15f + ph * (2.8f + 3.2f * sA));
                    float ep = r * (0.18f + 0.12f * (1f - ph));
                    float a = (1f - ph) * (0.26f + 0.52f * sA);
                    AjouterAnneauSurcouche(posC + hautC * 0.42f, estC, nordC, rO, rO + ep, new Color(1.0f, 0.68f, 0.16f, a));
                }
                if (c.SignalB > 0.18f)
                {
                    float sB = Mathf.Clamp01(c.SignalB);
                    float ph = Mathf.Repeat(tempsHorloge * 1.9f + (c.Id % 29) * 0.17f + 0.35f, 1f);
                    float rO = r * (1.20f + ph * (3.1f + 3.4f * sB));
                    float ep = r * (0.15f + 0.12f * (1f - ph));
                    float a = (1f - ph) * (0.24f + 0.50f * sB);
                    AjouterAnneauSurcouche(posC + hautC * 0.36f, estC, nordC, rO, rO + ep, new Color(0.16f, 0.96f, 0.80f, a));
                }
            }

            // Aura discrète d'embuscade pour un prédateur camouflé immobile (étape 10b/16).
            if (anim.Embuscade > 0.35f && estCarn)
            {
                AjouterAnneauSurcouche(posSol + hautC * 0.08f, estC, nordC, r * 1.05f, r * 1.24f,
                    new Color(0.32f, 0.56f, 0.36f, 0.24f * anim.Embuscade));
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

        private void AjouterEllipsoideAuto3D(
            Vector3 c, Vector3 fwd, Vector3 up, Vector3 right,
            float rx, float ry, float rz, Color cHaut, Color cMil, Color cBas, float emissif, float matId, bool hauteDef)
        {
            if (hauteDef)
                AjouterEllipsoideLisse3D(c, fwd, up, right, rx, ry, rz, cHaut, cMil, cBas, emissif, matId);
            else
                AjouterEllipsoide3D(c, fwd, up, right, rx, ry, rz, cHaut, cMil, cBas, emissif, matId);
        }

        private void AjouterEllipsoideLisse3D(
            Vector3 c, Vector3 fwd, Vector3 up, Vector3 right,
            float rx, float ry, float rz, Color cHaut, Color cMil, Color cBas, float emissif, float matId = 0.75f)
        {
            // Ellipsoïde organique haute définition : 10 méridiens × 3 anneaux de latitude (zéro facette anguleuse en gros plan !).
            Vector2 uv = new Vector2(emissif, matId);
            int b = oSom.Count;
            // 0 : pôle haut, 1 : pôle bas
            oSom.Add(c + up * ry); oNor.Add(up); oCol.Add(cHaut); oUv.Add(uv);
            oSom.Add(c - up * ry); oNor.Add(-up); oCol.Add(cBas); oUv.Add(uv);

            const float SinLat = 0.62f;
            const float CosLat = 0.7846f;
            Color cRingHaut = Color.Lerp(cMil, cHaut, 0.55f);
            Color cRingBas = Color.Lerp(cMil, cBas, 0.55f);

            // Anneau supérieur (b + 2..11), équateur (b + 12..21), anneau inférieur (b + 22..31)
            for (int i = 0; i < 10; i++)
            {
                float ca = Cos10[i], sa = Sin10[i];
                Vector3 dir = fwd * (ca * rx * CosLat) + right * (sa * rz * CosLat) + up * (ry * SinLat);
                Vector3 n = (fwd * (ca * CosLat) + right * (sa * CosLat) + up * SinLat).normalized;
                oSom.Add(c + dir); oNor.Add(n); oCol.Add(cRingHaut); oUv.Add(uv);
            }
            for (int i = 0; i < 10; i++)
            {
                float ca = Cos10[i], sa = Sin10[i];
                Vector3 dir = fwd * (ca * rx) + right * (sa * rz);
                Vector3 n = (fwd * ca + right * sa).normalized;
                oSom.Add(c + dir); oNor.Add(n); oCol.Add(cMil); oUv.Add(uv);
            }
            for (int i = 0; i < 10; i++)
            {
                float ca = Cos10[i], sa = Sin10[i];
                Vector3 dir = fwd * (ca * rx * CosLat) + right * (sa * rz * CosLat) - up * (ry * SinLat);
                Vector3 n = (fwd * (ca * CosLat) + right * (sa * CosLat) - up * SinLat).normalized;
                oSom.Add(c + dir); oNor.Add(n); oCol.Add(cRingBas); oUv.Add(uv);
            }

            for (int i = 0; i < 10; i++)
            {
                int next = (i + 1) % 10;
                int u0 = b + 2 + i, u1 = b + 2 + next;
                int m0 = b + 12 + i, m1 = b + 12 + next;
                int d0 = b + 22 + i, d1 = b + 22 + next;
                // Calotte haute
                oIdx.Add(b); oIdx.Add(u0); oIdx.Add(u1);
                // Bande haute-équateur
                oIdx.Add(u0); oIdx.Add(m0); oIdx.Add(m1);
                oIdx.Add(u0); oIdx.Add(m1); oIdx.Add(u1);
                // Bande équateur-basse
                oIdx.Add(m0); oIdx.Add(d0); oIdx.Add(d1);
                oIdx.Add(m0); oIdx.Add(d1); oIdx.Add(m1);
                // Calotte basse
                oIdx.Add(b + 1); oIdx.Add(d1); oIdx.Add(d0);
            }
        }

        private void AjouterSegmentOrganique3D(
            Vector3 a, Vector3 bPt, float rA, float rB, Color colA, Color colB, float emissif, bool hauteDef)
        {
            if (!hauteDef)
            {
                AjouterSegment3D(a, bPt, 0.5f * (rA + rB), colA, emissif);
                return;
            }
            Vector3 axe = bPt - a;
            float len = axe.magnitude;
            if (len < 1e-4f) return;
            Vector3 f = axe / len;
            Vector3 refUp = Mathf.Abs(f.y) < 0.92f ? Vector3.up : Vector3.forward;
            Vector3 rt = Vector3.Cross(refUp, f).normalized;
            Vector3 up = Vector3.Cross(f, rt).normalized;

            Vector2 uv = new Vector2(emissif, 0.75f);
            int k = oSom.Count;
            for (int i = 0; i < 6; i++)
            {
                Vector3 n = (up * Cos6[i] + rt * Sin6[i]).normalized;
                oSom.Add(a + n * rA); oNor.Add(n); oCol.Add(colA); oUv.Add(uv);
                oSom.Add(bPt + n * rB); oNor.Add(n); oCol.Add(colB); oUv.Add(uv);
            }
            for (int i = 0; i < 6; i++)
            {
                int next = (i + 1) % 6;
                int a0 = k + i * 2, b0 = a0 + 1;
                int a1 = k + next * 2, b1 = a1 + 1;
                oIdx.Add(a0); oIdx.Add(b0); oIdx.Add(b1);
                oIdx.Add(a0); oIdx.Add(b1); oIdx.Add(a1);
            }
        }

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
            // Sclère claire / iris lumineux la nuit + pupille noire brillante orientée vers l'avant.
            Color cSclere = emissif > 0.15f
                ? Color.Lerp(new Color(0.95f, 0.94f, 0.88f), c, Mathf.Clamp01(emissif))
                : new Color(0.92f, 0.91f, 0.86f);
            AjouterEllipsoide3D(p, fwd, up, latOut, r, r, r,
                Color.Lerp(cSclere, Color.white, 0.22f), cSclere, cSclere * 0.78f, emissif * 0.85f, 1.0f);
            Color cPupille = emissif > 0.35f ? c : new Color(0.05f, 0.06f, 0.09f);
            Vector3 pPup = p + fwd * (r * 0.58f);
            AjouterEllipsoide3D(pPup, fwd, up, latOut, r * 0.56f, r * 0.58f, r * 0.56f,
                Color.Lerp(cPupille, Color.white, 0.18f), cPupille, cPupille * 0.7f, emissif, 1.0f);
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

        /// <summary>
        /// Calcule une hauteur d'algue strictement contenue sous la surface de l'eau
        /// (Étape 19bis-a : zéro touffe aquatique ne perce plus les rivières et lacs).
        /// </summary>
        public static float CalculerHauteurKelpImmergee(float rayon, float profondeurEau)
        {
            float maxSousSurface = Mathf.Max(0.10f, profondeurEau - 0.28f);
            return Mathf.Clamp(rayon * 0.85f, 0.10f, maxSousSurface);
        }

        private void AjouterPlanteClimat3D(
            float x, float y, float z, float r, byte espece, Color cEsp, int biome, bool estAlgue, float profondeurEau, float rot, float temps)
        {
            Vector3 p = new Vector3(x, y, z);
            if (estAlgue)
            {
                if (profondeurEau <= 0.42f)
                    AjouterNenuphar3D(p, r, espece, cEsp, rot);
                else
                    AjouterAlgueKelp3D(p, r, espece, cEsp, profondeurEau, rot, temps);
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
            // Fronde / brin botanique fin et arqué en 3 segments effilés (zéro gros triangle plat !).
            float larg = largeur * 0.56f;
            Vector3 lat1 = new Vector3(-dirHoriz.z, 0f, dirHoriz.x) * (larg * 0.52f);
            Vector3 lat2 = lat1 * 0.68f;
            Vector3 p1 = basePt + dirHoriz * (longueur * 0.34f) + Vector3.up * (hauteur * 0.78f);
            Vector3 p2 = basePt + dirHoriz * (longueur * 0.70f) + Vector3.up * (hauteur * 0.98f - retombe * 0.28f);
            Vector3 pTip = basePt + dirHoriz * longueur + Vector3.up * Mathf.Max(0.04f, hauteur - retombe);
            Color cMil = Color.Lerp(cBase, cPointe, 0.52f);
            Color cBaseS = cBase * 0.84f;

            AjouterTrianglePlante(basePt, p1 + lat1, p1 - lat1, cBaseS, emissif);
            AjouterTrianglePlante(basePt, p1 - lat1, p1 + lat1, cBaseS * 0.88f, emissif);

            AjouterTrianglePlante(p1 - lat1, p1 + lat1, p2 + lat2, cMil, emissif);
            AjouterTrianglePlante(p1 - lat1, p2 + lat2, p2 - lat2, cMil, emissif);
            AjouterTrianglePlante(p1 + lat1, p1 - lat1, p2 + lat2, cMil * 0.88f, emissif);
            AjouterTrianglePlante(p1 - lat1, p2 - lat2, p2 + lat2, cMil * 0.88f, emissif);

            AjouterTrianglePlante(p2 - lat2, p2 + lat2, pTip, cPointe, emissif);
            AjouterTrianglePlante(p2 + lat2, p2 - lat2, pTip, cPointe * 0.88f, emissif);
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
            Color cBas = new Color(0.36f, 0.48f, 0.16f);
            Color cHaut = new Color(0.82f, 0.76f, 0.28f);
            for (int i = 0; i < 7; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 7f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                float ech = 0.78f + 0.42f * ((i * 37) % 7) / 6f;
                AjouterFeuilleCourbe3D(p, d, r * 1.55f * ech, r * 0.34f, r * 1.90f * ech, r * 0.52f, cBas, cHaut, 0.04f);
            }
        }

        private void AjouterFougere3D(Vector3 p, float r, float rot, Color cBas, Color cPointe)
        {
            for (int i = 0; i < 9; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 9f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                bool interieur = (i % 2) == 1;
                float ech = interieur ? 0.72f : 1.05f;
                AjouterFeuilleCourbe3D(p + Vector3.up * (r * 0.05f), d,
                    r * 1.75f * ech, r * 0.48f, r * (interieur ? 1.25f : 0.95f) * ech, r * 0.52f,
                    cBas, cPointe, 0.04f);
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

        private void AjouterNenuphar3D(Vector3 p, float r, byte espece, Color cEsp, float rot)
        {
            // Feuille flottante plate posée juste à la surface des eaux peu profondes (berges/mares).
            Color cFeuille = Color.Lerp(new Color(0.16f, 0.38f, 0.22f), cEsp, espece > 0 ? 0.25f : 0.08f);
            float rad = Mathf.Clamp(r * 0.68f, 0.28f, 0.95f);
            AjouterEllipsoide3D(p, Vector3.forward, Vector3.up, Vector3.right,
                rad, 0.02f, rad * 0.92f, cFeuille * 1.06f, cFeuille, cFeuille * 0.72f, 0.0f, 0.50f);
            if (espece > 0)
            {
                Vector3 pFleur = p + new Vector3(Mathf.Cos(rot) * rad * 0.18f, 0.05f, Mathf.Sin(rot) * rad * 0.18f);
                Color cPetale = Color.Lerp(cEsp, new Color(0.95f, 0.92f, 0.84f), 0.45f);
                AjouterEllipsoide3D(pFleur, Vector3.forward, Vector3.up, Vector3.right,
                    rad * 0.26f, 0.045f, rad * 0.26f, cPetale, cPetale * 0.90f, cPetale * 0.72f, 0.06f, 0.50f);
            }
        }

        private void AjouterAlgueKelp3D(Vector3 p, float r, byte espece, Color cEsp, float profondeurEau, float rot, float temps)
        {
            // Rubans d'algues naturalistement immergés et ancrés au fond (strictement sous la surface).
            float hKelp = CalculerHauteurKelpImmergee(r, profondeurEau);
            Color cBase = new Color(0.08f, 0.24f, 0.18f);
            Color cHaut = Color.Lerp(new Color(0.18f, 0.42f, 0.28f), cEsp, espece > 0 ? 0.35f : 0.10f);
            float ondul = Mathf.Sin(temps * 1.8f + rot) * Mathf.Min(0.32f, r * 0.28f);
            for (int i = 0; i < 3; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 pBase = p + d * (r * 0.20f);
                Vector3 dOnd = (d * 0.55f + new Vector3(ondul, 0f, -ondul * 0.7f)).normalized;
                AjouterFeuilleCourbe3D(pBase, dOnd, r * 0.65f, r * 0.28f, hKelp, hKelp * 0.16f, cBase, cHaut, 0.0f);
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
            // Tige courte + 6 feuilles étalées + grappe de 5 fruits brillants juteux.
            Vector3 cime = p + Vector3.up * (r * 0.76f);
            AjouterSegment3D(p, cime, r * 0.14f, new Color(0.42f, 0.28f, 0.18f), 0.02f);
            for (int i = 0; i < 6; i++)
            {
                float a = rot + i * (Mathf.PI / 3f);
                Vector3 d = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                float ech = (i % 2 == 0) ? 1.05f : 0.82f;
                AjouterFeuilleCourbe3D(cime, d, r * 1.50f * ech, r * 0.64f, r * 0.68f * ech, r * 0.32f, cFeuillage, cFeuillage * 1.32f, 0.05f);
            }
            for (int b = 0; b < 5; b++)
            {
                float a = rot + b * (Mathf.PI * 2f / 5f) + 0.35f;
                float distB = b == 0 ? r * 0.14f : r * 0.52f;
                Vector3 pb = cime + new Vector3(Mathf.Cos(a) * distB, r * (0.46f + 0.22f * (b == 0 ? 1f : (b % 2) * 0.5f)), Mathf.Sin(a) * distB);
                AjouterEllipsoide3D(pb, Vector3.forward, Vector3.up, Vector3.right, r * 0.32f, r * 0.32f, r * 0.32f,
                    Color.Lerp(cBaie, Color.white, 0.38f), cBaie, cBaie * 0.70f, 0.42f, 1.0f);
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

        private void DessinerSolVivant3D(RenduTerrain3D terrain3D, int rangIlot, EtatIlot3D ilot)
        {
            int res = ilot.SolVivantResolution;
            if (res <= 0 || ilot.SolVivant == null || ilot.SolVivant.Length < res * res) return;
            float l = ilot.Stats.Largeur;
            float h = ilot.Stats.Hauteur;
            float cellW = l / res;
            float cellH = h / res;
            float eau = (ilot.Terrain != null && ilot.Terrain.Actif) ? ilot.Terrain.NiveauEau : -999f;

            for (int cy = 0; cy < res; cy++)
            {
                for (int cx = 0; cx < res; cx++)
                {
                    float f = ilot.SolVivant[cy * res + cx];
                    if (Mathf.Abs(f - 1.0f) < 0.08f) continue;

                    float x0 = cx * cellW + cellW * 0.08f;
                    float x1 = (cx + 1) * cellW - cellW * 0.08f;
                    float y0 = cy * cellH + cellH * 0.08f;
                    float y1 = (cy + 1) * cellH - cellH * 0.08f;
                    float altM = AltitudeSure(ilot, (x0 + x1) * 0.5f, (y0 + y1) * 0.5f);
                    if (altM <= eau + 0.05f) continue;

                    Color col;
                    if (f < 1.0f)
                    {
                        float t = Mathf.Clamp01((1.0f - f) / 0.75f);
                        col = new Color(0.86f, 0.44f, 0.16f, 0.10f + 0.24f * t);
                    }
                    else
                    {
                        float t = Mathf.Clamp01((f - 1.0f) / 0.55f);
                        col = new Color(0.18f, 0.88f, 0.46f, 0.10f + 0.24f * t);
                    }

                    terrain3D.ConvertirVersMonde3D(rangIlot, x0, y0, AltitudeSure(ilot, x0, y0) + 0.32f, out Vector3 p00, out _, out _, out _);
                    terrain3D.ConvertirVersMonde3D(rangIlot, x1, y0, AltitudeSure(ilot, x1, y0) + 0.32f, out Vector3 p10, out _, out _, out _);
                    terrain3D.ConvertirVersMonde3D(rangIlot, x1, y1, AltitudeSure(ilot, x1, y1) + 0.32f, out Vector3 p11, out _, out _, out _);
                    terrain3D.ConvertirVersMonde3D(rangIlot, x0, y1, AltitudeSure(ilot, x0, y1) + 0.32f, out Vector3 p01, out _, out _, out _);

                    int b = sSom.Count;
                    sSom.Add(p00); sSom.Add(p10); sSom.Add(p11); sSom.Add(p01);
                    sCol.Add(col); sCol.Add(col); sCol.Add(col); sCol.Add(col);
                    sIdx.Add(b); sIdx.Add(b + 1); sIdx.Add(b + 2);
                    sIdx.Add(b); sIdx.Add(b + 2); sIdx.Add(b + 3);
                }
            }
        }

        private void DessinerLiensMeute3D(
            RenduTerrain3D terrain3D, int rangIlot, EtatIlot3D ilot, Vector3 posCamera, float seuilDistSq)
        {
            const float PorteeMeuteSq = 24f * 24f;
            int liensTraces = 0;
            for (int i = 0; i < ilot.NbCreatures && liensTraces < 24; i++)
            {
                GfCreature a = ilot.Creatures[i];
                if (a.Classe != 2 || a.Effort < 0.42f) continue;

                float altA = (ilot.Terrain != null && ilot.Terrain.Actif && a.Altitude < ilot.Terrain.NiveauEau)
                    ? ilot.Terrain.NiveauEau : a.Altitude;
                terrain3D.ConvertirVersMonde3D(rangIlot, a.X, a.Y, altA + 0.55f + Mathf.Max(0f, a.HauteurVol),
                    out Vector3 pA, out _, out _, out Vector3 upA);
                if ((pA - posCamera).sqrMagnitude > seuilDistSq) continue;

                for (int j = i + 1; j < ilot.NbCreatures && liensTraces < 24; j++)
                {
                    GfCreature b = ilot.Creatures[j];
                    if (b.Classe != 2 || b.Effort < 0.42f) continue;
                    bool memeMeute = (a.EspeceId != 0 && a.EspeceId == b.EspeceId) || a.Fondateur == b.Fondateur;
                    if (!memeMeute) continue;

                    float dx = a.X - b.X;
                    float dy = a.Y - b.Y;
                    if (dx * dx + dy * dy > PorteeMeuteSq) continue;

                    float altB = (ilot.Terrain != null && ilot.Terrain.Actif && b.Altitude < ilot.Terrain.NiveauEau)
                        ? ilot.Terrain.NiveauEau : b.Altitude;
                    terrain3D.ConvertirVersMonde3D(rangIlot, b.X, b.Y, altB + 0.55f + Mathf.Max(0f, b.HauteurVol),
                        out Vector3 pB, out _, out _, out _);

                    Vector3 dir = pB - pA;
                    if (dir.sqrMagnitude < 0.25f) continue;
                    Vector3 perp = Vector3.Cross(upA, dir.normalized).normalized * 0.14f;
                    Color col = new Color(1.0f, 0.42f, 0.20f, 0.36f);
                    int k = sSom.Count;
                    sSom.Add(pA - perp); sSom.Add(pA + perp); sSom.Add(pB + perp); sSom.Add(pB - perp);
                    sCol.Add(col); sCol.Add(col); sCol.Add(col); sCol.Add(col);
                    sIdx.Add(k); sIdx.Add(k + 1); sIdx.Add(k + 2);
                    sIdx.Add(k); sIdx.Add(k + 2); sIdx.Add(k + 3);
                    liensTraces++;
                }
            }
        }

        private void AjouterAnneauSurcouche(Vector3 centre, Vector3 est, Vector3 nord, float rInt, float rExt, Color c)
        {
            const int segs = 14;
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
                case ModeCouleur3D.SignauxAB:
                {
                    float a = Mathf.Clamp01(c.SignalA);
                    float b = Mathf.Clamp01(c.SignalB);
                    float e = Mathf.Clamp01(Mathf.Max(c.EcouteA, c.EcouteB));
                    Color baseCol = new Color(0.22f, 0.28f, 0.36f);
                    baseCol = Color.Lerp(baseCol, new Color(1.0f, 0.70f, 0.16f), a);
                    baseCol = Color.Lerp(baseCol, new Color(0.16f, 0.96f, 0.80f), b);
                    if (e > 0.25f && a < 0.15f && b < 0.15f)
                        baseCol = Color.Lerp(baseCol, new Color(0.70f, 0.82f, 1.0f), e * 0.6f);
                    return baseCol;
                }
                case ModeCouleur3D.NicheHebb:
                {
                    if (c.EnergieTransportee > 0.05f || c.ActionNiche >= 0.72f)
                        return new Color(0.98f, 0.78f, 0.22f);
                    return Color.Lerp(new Color(0.24f, 0.36f, 0.48f), new Color(0.68f, 0.32f, 0.96f), Mathf.Clamp01(c.PlasticiteHebb));
                }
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
                    float seuil = Mathf.Max(c.Rayon * 2.05f, margeZoom);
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

        private void ReconstruireLotsGranules()
        {
            nbLotsGranulesActifs = 0;
            for (int t = 0; t < matsGranules.Length; t++)
            {
                List<Matrix4x4> ms = matsGranules[t];
                List<Vector4> cs = colsGranules[t];
                if (ms == null || ms.Count == 0) continue;

                int offset = 0;
                while (offset < ms.Count)
                {
                    int nb = Mathf.Min(RenduFloreInstanciee3D.MaxInstancesParLot, ms.Count - offset);
                    LotGranule lot;
                    if (nbLotsGranulesActifs < poolLotsGranules.Count)
                    {
                        lot = poolLotsGranules[nbLotsGranulesActifs];
                    }
                    else
                    {
                        lot = new LotGranule();
                        poolLotsGranules.Add(lot);
                    }
                    lot.Type = (TypePlanteGranuleInstanciee)t;
                    lot.Count = nb;
                    Vector3 somme = Vector3.zero;
                    for (int i = 0; i < nb; i++)
                    {
                        Matrix4x4 m = ms[offset + i];
                        lot.Matrices[i] = m;
                        lot.Couleurs[i] = cs[offset + i];
                        somme += new Vector3(m.m03, m.m13, m.m23);
                    }
                    Vector3 centre = somme / nb;
                    float maxD2 = 0f;
                    for (int i = 0; i < nb; i++)
                    {
                        Vector3 p = new Vector3(lot.Matrices[i].m03, lot.Matrices[i].m13, lot.Matrices[i].m23);
                        float d2 = (p - centre).sqrMagnitude;
                        if (d2 > maxD2) maxD2 = d2;
                    }
                    lot.Centre = centre;
                    lot.Rayon = Mathf.Sqrt(maxD2) + 4f;
                    lot.Normale = (modeSphereGranules && centre.sqrMagnitude > 1e-4f) ? centre.normalized : Vector3.up;
                    lot.Props.SetVectorArray(IdCouleurInstance, lot.Couleurs);
                    nbLotsGranulesActifs++;
                    offset += nb;
                }
            }
        }

        private void LateUpdate()
        {
            if (enVitrineSolo || nbLotsGranulesActifs == 0 || materiauGranulesInstancie == null || biblioGranules == null)
                return;

            Camera cam = Camera.main;
            if (cam == null) return;
            GeometryUtility.CalculateFrustumPlanes(cam, plansFrustumGranules);
            Vector3 posCam = cam.transform.position;
            float distMax = qualiteGranules == QualiteGraphique3D.Ultra
                ? 420f
                : (qualiteGranules == QualiteGraphique3D.Bas ? 160f : 280f);
            float seuilHorizon = rayonSphereGranules - 32f;

            for (int i = 0; i < nbLotsGranulesActifs; i++)
            {
                LotGranule lot = poolLotsGranules[i];
                if (lot.Count <= 0) continue;
                float lim = distMax + lot.Rayon;
                if ((lot.Centre - posCam).sqrMagnitude > lim * lim) continue;
                if (modeSphereGranules && Vector3.Dot(lot.Normale, posCam) < seuilHorizon - lot.Rayon) continue;

                bool visible = true;
                for (int p = 0; p < 6; p++)
                {
                    if (plansFrustumGranules[p].GetDistanceToPoint(lot.Centre) < -lot.Rayon)
                    {
                        visible = false;
                        break;
                    }
                }
                if (!visible) continue;

                Mesh mesh = biblioGranules.ObtenirGranule(lot.Type);
                if (mesh == null) continue;
                ShadowCastingMode ombres = (qualiteGranules >= QualiteGraphique3D.Ultra
                    && lot.Type >= TypePlanteGranuleInstanciee.ArbusteBaiesOr
                    && lot.Type < TypePlanteGranuleInstanciee.Nenuphar)
                    ? ShadowCastingMode.On
                    : ShadowCastingMode.Off;

                Graphics.DrawMeshInstanced(
                    mesh, 0, materiauGranulesInstancie, lot.Matrices, lot.Count,
                    lot.Props, ombres, true, 0, cam);
            }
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
                    float profEau = estAlgue ? Mathf.Max(0f, ilot.Terrain.NiveauEau - g.Altitude) : 0f;
                    float wy = estAlgue
                        ? (profEau <= 0.42f ? ilot.Terrain.NiveauEau : g.Altitude + CalculerHauteurKelpImmergee(0.6f, profEau) * 0.5f)
                        : g.Altitude;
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
