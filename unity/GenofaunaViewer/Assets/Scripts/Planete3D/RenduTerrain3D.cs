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
    public struct InfoVegetation3D
    {
        public int RangIlot;
        public string Nom;
        public string Biome;
        public float X;
        public float Y;
        public float Altitude;
        public float Fertilite;
        public Vector3 PositionMonde;
        public Vector3 CentreSelection;
        public float RayonSelection;
    }

    public class RenduTerrain3D : MonoBehaviour
    {
        private static readonly int IdSoleilDir = Shader.PropertyToID("_GfSoleilDir");
        private static readonly int IdSoleilCouleur = Shader.PropertyToID("_GfSoleilCouleur");
        private static readonly int IdCielCouleur = Shader.PropertyToID("_GfCielCouleur");
        private static readonly int IdSolCouleur = Shader.PropertyToID("_GfSolCouleur");
        private static readonly int IdBrouillardCouleur = Shader.PropertyToID("_GfBrouillardCouleur");
        private static readonly int IdBrouillardDensite = Shader.PropertyToID("_GfBrouillardDensite");
        private static readonly int IdModeSphere = Shader.PropertyToID("_GfModeSphere");
        private static readonly int IdRayonSphere = Shader.PropertyToID("_GfRayonSphere");
        private static readonly int IdTexturesActives = Shader.PropertyToID("_GfTexturesActives");
        private static readonly int IdCielJourCouleur = Shader.PropertyToID("_GfCielJourCouleur");
        private static readonly int IdHorizonJourCouleur = Shader.PropertyToID("_GfHorizonJourCouleur");
        private static readonly int IdLumiereJour = Shader.PropertyToID("_GfLumiereJour");
        private static readonly int IdOmbresForce = Shader.PropertyToID("_GfOmbresForce");

        public Material materiauTerrain;
        public Material materiauEau;
        public Material materiauCielEtoile;
        public Material materiauAtmosphere;
        public Material materiauNuages;
        public Material materiauSurcouche;
        public Light soleilDirectionnel;

        private float forceOmbresQualite = 0.90f;
        private Material materiauSurcoucheCree;

        public float LargeurIlot { get; private set; } = 400f;
        public float HauteurIlot { get; private set; } = 400f;
        public float EcartIlots { get; private set; } = 32f;
        public bool ModeSphere { get; private set; }
        public bool ModePlanete96 { get; private set; }
        public float RayonSphere { get; private set; } = 255f;
        public InfoParcelle96[] Parcelles96 { get; private set; }
        public int ParcelleSelectionnee96 { get; private set; } = -1;
        public int ParcelleSurvolee96 { get; private set; } = -1;
        public RenduFloreInstanciee3D FloreInstanciee { get; private set; }
        private float[] largeursIlots = System.Array.Empty<float>();
        private float[] hauteursIlots = System.Array.Empty<float>();
        private TerrainIlot[] terrainsActifs96;
        private GfStatIlot[] statsActifs96;

        private MeshFilter filtreTerrain;
        private MeshFilter filtreEau;
        private MeshFilter filtrePonts;
        private MeshFilter filtreDecors;
        private MeshFilter filtreDemarcationOrbite;
        private MeshFilter filtreSurbrillance96;
        private Mesh maillageTerrain;
        private Mesh maillageEau;
        private Mesh maillagePonts;
        private Mesh maillageDecors;
        private Mesh maillageDemarcationOrbite;
        private Mesh maillageSurbrillance96;
        private GameObject objetAtmosphere;
        private GameObject objetNuages;
        private GameObject objetEtoiles;
        private PackTexturesTerrain packTextures;
        private bool afficherDecors = true;
        private readonly List<InfoVegetation3D> vegetations = new List<InfoVegetation3D>(256);

        private readonly List<Vector3> pSom = new List<Vector3>(2048);
        private readonly List<Vector3> pNor = new List<Vector3>(2048);
        private readonly List<Color> pCol = new List<Color>(2048);
        private readonly List<Vector2> pUv = new List<Vector2>(2048);
        private readonly List<int> pIdx = new List<int>(4096);

        private Material ObtenirMateriauSurcouche()
        {
            if (materiauSurcouche != null) return materiauSurcouche;
            var monde = FindFirstObjectByType<RenduMonde3D>();
            if (monde != null && monde.materiauSurcouche != null)
            {
                materiauSurcouche = monde.materiauSurcouche;
                return materiauSurcouche;
            }
            if (materiauSurcoucheCree == null)
            {
                Shader sh = Shader.Find("Genofauna/Surcouche3D");
                if (sh != null)
                    materiauSurcoucheCree = new Material(sh) { name = "SurcoucheTerrain96" };
            }
            return materiauSurcoucheCree;
        }

        private void EnsureMeshes()
        {
            if (packTextures == null)
            {
                packTextures = GenerateurTexturesTerrain.ConstruirePack();
                AppliquerTexturesGlobales(packTextures);
            }
            if (filtreTerrain == null)
            {
                Material matSurc = ObtenirMateriauSurcouche();
                filtreTerrain = CreerEnfantMaillage("ReliefContinent", materiauTerrain, out maillageTerrain);
                filtreEau = CreerEnfantMaillage("EauContinent", materiauEau, out maillageEau);
                filtrePonts = CreerEnfantMaillage("PontsEtPassages", materiauTerrain, out maillagePonts);
                filtreDecors = CreerEnfantMaillage("DecorsContinent", materiauTerrain, out maillageDecors);
                filtreDecors.gameObject.SetActive(false);

                filtreDemarcationOrbite = CreerEnfantMaillage("DemarcationOrbite96", matSurc, out maillageDemarcationOrbite);
                filtreSurbrillance96 = CreerEnfantMaillage("SurbrillanceParcelle96", matSurc, out maillageSurbrillance96);
                DesactiverOmbres(filtreDemarcationOrbite);
                DesactiverOmbres(filtreSurbrillance96);
                filtreDemarcationOrbite.gameObject.SetActive(false);
                filtreSurbrillance96.gameObject.SetActive(false);
            }
            if (FloreInstanciee == null)
            {
                Transform existant = transform.Find("FloreInstanciee3D");
                GameObject go = existant != null ? existant.gameObject : new GameObject("FloreInstanciee3D");
                go.transform.SetParent(transform, false);
                FloreInstanciee = go.GetComponent<RenduFloreInstanciee3D>();
                if (FloreInstanciee == null) FloreInstanciee = go.AddComponent<RenduFloreInstanciee3D>();
                FloreInstanciee.InitialiserMateriau(materiauTerrain);
                FloreInstanciee.Actif = afficherDecors;
            }
            AssurerSoleilDirectionnel();
        }

        private static void DesactiverOmbres(MeshFilter mf)
        {
            if (mf == null) return;
            var mr = mf.GetComponent<MeshRenderer>();
            if (mr == null) return;
            mr.shadowCastingMode = ShadowCastingMode.Off;
            mr.receiveShadows = false;
        }

        private void AssurerSoleilDirectionnel()
        {
            if (soleilDirectionnel != null) return;
            var existant = transform.Find("SoleilDirectionnel");
            if (existant != null)
            {
                soleilDirectionnel = existant.GetComponent<Light>();
                if (soleilDirectionnel != null) return;
            }
            var lumieres = FindObjectsByType<Light>(FindObjectsInactive.Exclude, FindObjectsSortMode.None);
            foreach (Light lum in lumieres)
            {
                if (lum.type == LightType.Directional)
                {
                    soleilDirectionnel = lum;
                    return;
                }
            }
            var go = new GameObject("SoleilDirectionnel");
            go.transform.SetParent(transform, false);
            soleilDirectionnel = go.AddComponent<Light>();
            soleilDirectionnel.type = LightType.Directional;
            soleilDirectionnel.shadows = LightShadows.Soft;
            soleilDirectionnel.shadowStrength = 0.80f;
            soleilDirectionnel.shadowBias = 0.05f;
            soleilDirectionnel.shadowNormalBias = 0.55f;
            soleilDirectionnel.intensity = 1.15f;
            soleilDirectionnel.color = new Color(1.0f, 0.96f, 0.88f);
        }

        public void AppliquerQualiteLumiere(QualiteGraphique3D qualite)
        {
            AssurerSoleilDirectionnel();
            switch (qualite)
            {
                case QualiteGraphique3D.Bas:
                    forceOmbresQualite = 0f;
                    if (soleilDirectionnel != null) soleilDirectionnel.shadows = LightShadows.None;
                    break;
                case QualiteGraphique3D.Moyen:
                    forceOmbresQualite = 0.75f;
                    if (soleilDirectionnel != null)
                    {
                        soleilDirectionnel.shadows = LightShadows.Hard;
                        soleilDirectionnel.shadowStrength = 0.72f;
                    }
                    break;
                case QualiteGraphique3D.Ultra:
                    forceOmbresQualite = 1.0f;
                    if (soleilDirectionnel != null)
                    {
                        soleilDirectionnel.shadows = LightShadows.Soft;
                        soleilDirectionnel.shadowStrength = 0.86f;
                    }
                    break;
                default:
                    forceOmbresQualite = 0.90f;
                    if (soleilDirectionnel != null)
                    {
                        soleilDirectionnel.shadows = LightShadows.Soft;
                        soleilDirectionnel.shadowStrength = 0.80f;
                    }
                    break;
            }
            Shader.SetGlobalFloat(IdOmbresForce, forceOmbresQualite);
            FloreInstanciee?.AppliquerQualite(qualite);
        }

        private static void AppliquerTexturesGlobales(PackTexturesTerrain pack)
        {
            if (pack == null) return;
            Shader.SetGlobalTexture("_TexHerbe", pack.HerbeAlbedo);
            Shader.SetGlobalTexture("_NormHerbe", pack.HerbeNormal);
            Shader.SetGlobalTexture("_TexSable", pack.SableAlbedo);
            Shader.SetGlobalTexture("_NormSable", pack.SableNormal);
            Shader.SetGlobalTexture("_TexRoche", pack.RocheAlbedo);
            Shader.SetGlobalTexture("_NormRoche", pack.RocheNormal);
            Shader.SetGlobalTexture("_TexNeige", pack.NeigeAlbedo);
            Shader.SetGlobalTexture("_NormNeige", pack.NeigeNormal);
            Shader.SetGlobalFloat(IdTexturesActives, 1f);
        }

        private void OnDestroy()
        {
            packTextures?.Dispose();
            packTextures = null;
            if (materiauSurcoucheCree != null)
            {
                if (Application.isPlaying) Destroy(materiauSurcoucheCree);
                else DestroyImmediate(materiauSurcoucheCree);
                materiauSurcoucheCree = null;
            }
        }

        public bool AfficherDecors
        {
            get => afficherDecors;
            set
            {
                afficherDecors = value;
                if (FloreInstanciee != null) FloreInstanciee.Actif = value;
                if (filtreDecors != null) filtreDecors.gameObject.SetActive(false);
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

        private static Vector3 PointCube(int face, float u, float v)
        {
            switch (face)
            {
                case 0: return new Vector3(-u, v, 1f);   // savane (+Z)
                case 1: return new Vector3(-1f, v, -u);  // foret (-X)
                case 2: return new Vector3(u, v, -1f);   // ocean (-Z)
                case 3: return new Vector3(1f, v, u);    // aride (+X)
                case 4: return new Vector3(-u, 1f, -v);  // arctique (+Y)
                default: return new Vector3(-u, -1f, v); // antarctique (-Y)
            }
        }

        private static Vector3 DeriveeCubeU(int face)
        {
            switch (face)
            {
                case 0: return new Vector3(-1f, 0f, 0f);
                case 1: return new Vector3(0f, 0f, -1f);
                case 2: return new Vector3(1f, 0f, 0f);
                case 3: return new Vector3(0f, 0f, 1f);
                case 4: return new Vector3(-1f, 0f, 0f);
                default: return new Vector3(-1f, 0f, 0f);
            }
        }

        private static Vector3 DeriveeCubeV(int face)
        {
            switch (face)
            {
                case 0: return new Vector3(0f, 1f, 0f);
                case 1: return new Vector3(0f, 1f, 0f);
                case 2: return new Vector3(0f, 1f, 0f);
                case 3: return new Vector3(0f, 1f, 0f);
                case 4: return new Vector3(0f, 0f, -1f);
                default: return new Vector3(0f, 0f, 1f);
            }
        }

        private void ConvertirCubeVersMonde3D(
            int face, float u, float v, float altitude,
            out Vector3 pos, out Vector3 est, out Vector3 nord, out Vector3 haut)
        {
            Vector3 p = PointCube(face, u, v);
            haut = p.normalized;
            pos = haut * (RayonSphere + altitude);

            Vector3 du = DeriveeCubeU(face);
            Vector3 dv = DeriveeCubeV(face);
            est = (du - haut * Vector3.Dot(du, haut)).normalized;
            nord = (dv - haut * Vector3.Dot(dv, haut)).normalized;
        }

        /// <summary>
        /// Convertit une position locale `(x, y, altitude)` sur l'îlot `rangIlot` en
        /// coordonnées 3D monde et repère local `(est, nord, haut)` — plat 2×2,
        /// sphère *Cubed Sphere* 6 faces (9b) ou planète 96 îlots (`4 × 4 × 6`).
        /// </summary>
        public void ConvertirVersMonde3D(
            int rangIlot, float x, float y, float altitude,
            out Vector3 pos, out Vector3 est, out Vector3 nord, out Vector3 haut)
        {
            if (!ModeSphere)
            {
                Vector3 orig = OrigineIlot(rangIlot);
                pos = new Vector3(orig.x + x, altitude, orig.z + y);
                est = Vector3.right;
                nord = Vector3.forward;
                haut = Vector3.up;
                return;
            }

            float l = (rangIlot >= 0 && rangIlot < largeursIlots.Length) ? largeursIlots[rangIlot] : LargeurIlot;
            float h = (rangIlot >= 0 && rangIlot < hauteursIlots.Length) ? hauteursIlots[rangIlot] : HauteurIlot;
            float u01 = x / Mathf.Max(1f, l);
            float v01 = y / Mathf.Max(1f, h);

            if (ModePlanete96)
            {
                CartePlanete96.CoordonneesIlotActif(rangIlot, out int face, out int gx, out int gy);
                float pas = 2f / CartePlanete96.GrilleParFace;
                float u = -1f + (gx + u01) * pas;
                float v = -1f + (gy + v01) * pas;
                ConvertirCubeVersMonde3D(face, u, v, altitude, out pos, out est, out nord, out haut);
                return;
            }

            ConvertirCubeVersMonde3D(rangIlot, u01 * 2f - 1f, v01 * 2f - 1f, altitude, out pos, out est, out nord, out haut);
        }

        public void ConvertirParcelle96VersMonde3D(
            int idParcelle, float u01, float v01, float altitude,
            out Vector3 pos, out Vector3 est, out Vector3 nord, out Vector3 haut)
        {
            int face = idParcelle / CartePlanete96.ParcellesParFace;
            int local = idParcelle % CartePlanete96.ParcellesParFace;
            int gy = local / CartePlanete96.GrilleParFace;
            int gx = local % CartePlanete96.GrilleParFace;
            float pas = 2f / CartePlanete96.GrilleParFace;
            float u = -1f + (gx + u01) * pas;
            float v = -1f + (gy + v01) * pas;
            ConvertirCubeVersMonde3D(face, u, v, altitude, out pos, out est, out nord, out haut);
        }

        public Vector3 PositionCentreParcelle96(int idParcelle, float altitude = 6f)
        {
            ConvertirParcelle96VersMonde3D(idParcelle, 0.5f, 0.5f, altitude, out Vector3 pos, out _, out _, out _);
            return pos;
        }

        public bool TrouverVegetationSousRayon(
            Ray rayon, float distanceCam, out InfoVegetation3D vegetation, out float distanceRayon)
        {
            vegetation = default;
            distanceRayon = float.MaxValue;
            if (!afficherDecors) return false;

            float marge = Mathf.Clamp(distanceCam * 0.006f, 0.35f, 3.5f);
            float meilleureDistance = float.MaxValue;
            float meilleureProximite = float.MaxValue;
            bool trouvee = false;
            for (int i = 0; i < vegetations.Count; i++)
            {
                InfoVegetation3D candidate = vegetations[i];
                if (ModeSphere && Vector3.Dot(candidate.PositionMonde.normalized, rayon.direction) > 0.12f)
                    continue;
                if (!RayonIntersecteSphereSelection(
                    rayon, candidate.CentreSelection, candidate.RayonSelection, marge, out float projection, out float proximite))
                    continue;
                if (projection < meilleureDistance || (Mathf.Abs(projection - meilleureDistance) < 0.01f && proximite < meilleureProximite))
                {
                    vegetation = candidate;
                    distanceRayon = projection;
                    meilleureDistance = projection;
                    meilleureProximite = proximite;
                    trouvee = true;
                }
            }
            return trouvee;
        }

        public static bool RayonIntersecteSphereSelection(
            Ray rayon, Vector3 centre, float rayonObjet, float marge, out float distanceRayon, out float proximite)
        {
            distanceRayon = float.MaxValue;
            proximite = float.MaxValue;
            Vector3 vers = centre - rayon.origin;
            float projection = Vector3.Dot(vers, rayon.direction);
            if (projection <= 0f) return false;

            float ecart = Vector3.Distance(centre, rayon.origin + rayon.direction * projection);
            if (ecart > rayonObjet + marge) return false;
            distanceRayon = projection;
            proximite = ecart;
            return true;
        }

        /// <summary>Intersection rayon-sphère analytique → identifiant de parcelle 0..95.</summary>
        public bool TrouverParcelle96SousRayon(Ray rayon, out int idParcelle)
        {
            idParcelle = -1;
            if (!ModePlanete96 || Parcelles96 == null) return false;
            float r = RayonSphere + 2f;
            float b = Vector3.Dot(rayon.origin, rayon.direction);
            float c = Vector3.Dot(rayon.origin, rayon.origin) - r * r;
            float disc = b * b - c;
            if (disc < 0f) return false;
            float t = -b - Mathf.Sqrt(disc);
            if (t <= 0f) return false;

            Vector3 p = (rayon.origin + rayon.direction * t).normalized;
            DirectionVersCube(p, out int face, out float u, out float v);
            int gx = Mathf.Clamp(Mathf.FloorToInt((u + 1f) * 0.5f * CartePlanete96.GrilleParFace), 0, CartePlanete96.GrilleParFace - 1);
            int gy = Mathf.Clamp(Mathf.FloorToInt((v + 1f) * 0.5f * CartePlanete96.GrilleParFace), 0, CartePlanete96.GrilleParFace - 1);
            idParcelle = face * CartePlanete96.ParcellesParFace + gy * CartePlanete96.GrilleParFace + gx;
            return idParcelle >= 0 && idParcelle < Parcelles96.Length;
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

        /// <summary>
        /// Renvoie la hauteur réelle du sol (ou le rayon planétaire réel en mode sphère)
        /// sous `posMonde` pour empêcher la caméra de traverser montagnes et mesas.
        /// </summary>
        public float HauteurSolSousPoint3D(Vector3 posMonde, EtatIlot3D[] ilots)
        {
            if (ilots == null || ilots.Length == 0) return ModeSphere ? RayonSphere : 0f;

            if (!ModeSphere)
            {
                float altMax = 0f;
                for (int r = 0; r < ilots.Length; r++)
                {
                    Vector3 orig = OrigineIlot(r);
                    float l = ilots[r].Stats.Largeur;
                    float h = ilots[r].Stats.Hauteur;
                    if (posMonde.x >= orig.x && posMonde.x <= orig.x + l && posMonde.z >= orig.z && posMonde.z <= orig.z + h)
                    {
                        TerrainIlot t = ilots[r].Terrain;
                        if (t != null && t.Actif)
                            altMax = Mathf.Max(t.NiveauEau, t.Hauteur(posMonde.x - orig.x, posMonde.z - orig.z, l, h));
                        return altMax;
                    }
                }
                return 0f;
            }

            if (posMonde.sqrMagnitude < 1e-4f) return RayonSphere;
            DirectionVersCube(posMonde.normalized, out int face, out float u, out float v);
            float u01 = Mathf.Clamp01((u + 1f) * 0.5f);
            float v01 = Mathf.Clamp01((v + 1f) * 0.5f);

            if (ModePlanete96 && Parcelles96 != null)
            {
                int gx = Mathf.Clamp(Mathf.FloorToInt(u01 * CartePlanete96.GrilleParFace), 0, CartePlanete96.GrilleParFace - 1);
                int gy = Mathf.Clamp(Mathf.FloorToInt(v01 * CartePlanete96.GrilleParFace), 0, CartePlanete96.GrilleParFace - 1);
                int id = face * CartePlanete96.ParcellesParFace + gy * CartePlanete96.GrilleParFace + gx;
                InfoParcelle96 p = Parcelles96[id];
                float lu = u01 * CartePlanete96.GrilleParFace - gx;
                float lv = v01 * CartePlanete96.GrilleParFace - gy;
                if (p.RangIlotActif >= 0 && p.RangIlotActif < ilots.Length)
                {
                    EtatIlot3D il = ilots[p.RangIlotActif];
                    if (il.Terrain != null && il.Terrain.Actif)
                    {
                        float alt = Mathf.Max(il.Terrain.NiveauEau, il.Terrain.Hauteur(lu * il.Stats.Largeur, lv * il.Stats.Hauteur, il.Stats.Largeur, il.Stats.Hauteur));
                        return RayonSphere + alt;
                    }
                }
                float altVer = Mathf.Max(0f, EvaluerAltitudeParcelleVerrouillee96(in p, lu, lv));
                return RayonSphere + altVer;
            }

            if (face >= 0 && face < ilots.Length)
            {
                EtatIlot3D il = ilots[face];
                if (il.Terrain != null && il.Terrain.Actif)
                {
                    float alt = Mathf.Max(il.Terrain.NiveauEau, il.Terrain.Hauteur(u01 * il.Stats.Largeur, v01 * il.Stats.Hauteur, il.Stats.Largeur, il.Stats.Hauteur));
                    return RayonSphere + alt;
                }
            }
            return RayonSphere;
        }

        public void SelectionnerParcelle96(int idParcelle)
        {
            if (ParcelleSelectionnee96 == idParcelle) return;
            ParcelleSelectionnee96 = idParcelle;
            if (ModePlanete96) ConstruireSurbrillanceParcelle96();
        }

        public void SurvolerParcelle96(int idParcelle)
        {
            if (ParcelleSurvolee96 == idParcelle) return;
            ParcelleSurvolee96 = idParcelle;
            if (ModePlanete96) ConstruireSurbrillanceParcelle96();
        }

        public Vector3 PositionCentreIlot3D(int rangIlot, float altitude = 4f)
        {
            float l = (rangIlot >= 0 && rangIlot < largeursIlots.Length) ? largeursIlots[rangIlot] : LargeurIlot;
            float h = (rangIlot >= 0 && rangIlot < hauteursIlots.Length) ? hauteursIlots[rangIlot] : HauteurIlot;
            ConvertirVersMonde3D(rangIlot, l * 0.5f, h * 0.5f, altitude, out Vector3 pos, out _, out _, out _);
            return pos;
        }

        public Bounds LimitesContinent()
        {
            if (ModeSphere)
            {
                float d = (RayonSphere + 40f) * 2.2f;
                return new Bounds(Vector3.zero, new Vector3(d, d, d));
            }
            float totX = 2f * LargeurIlot + EcartIlots;
            float totZ = 2f * HauteurIlot + EcartIlots;
            return new Bounds(new Vector3(totX * 0.5f, 4f, totZ * 0.5f), new Vector3(totX, 40f, totZ));
        }

        public void Effacer()
        {
            vegetations.Clear();
            FloreInstanciee?.Effacer();
            terrainsActifs96 = null;
            statsActifs96 = null;
            if (maillageTerrain != null) maillageTerrain.Clear();
            if (maillageEau != null) maillageEau.Clear();
            if (maillagePonts != null) maillagePonts.Clear();
            if (maillageDecors != null) maillageDecors.Clear();
            if (maillageDemarcationOrbite != null) maillageDemarcationOrbite.Clear();
            if (maillageSurbrillance96 != null) maillageSurbrillance96.Clear();
            if (objetAtmosphere != null) objetAtmosphere.SetActive(false);
            if (objetNuages != null) objetNuages.SetActive(false);
            if (objetEtoiles != null) objetEtoiles.SetActive(false);
        }

        private void MettreAJourCouchesPlaneteSphere()
        {
            if (objetEtoiles == null)
            {
                Mesh sphCiel = ConstruireSphereUv(32, 20);
                sphCiel.bounds = new Bounds(Vector3.zero, Vector3.one * 25000f);
                objetEtoiles = CreerCoucheSphere("CielEtoile", sphCiel, "Genofauna/Etoiles3D", materiauCielEtoile);
            }
            if (objetEtoiles != null)
            {
                objetEtoiles.SetActive(true);
                objetEtoiles.transform.localScale = Vector3.one;
            }

            if (!ModeSphere)
            {
                if (objetAtmosphere != null) objetAtmosphere.SetActive(false);
                if (objetNuages != null) objetNuages.SetActive(false);
                return;
            }

            if (objetAtmosphere == null)
            {
                Mesh sph = ConstruireSphereUv(44, 28);
                objetAtmosphere = CreerCoucheSphere("AtmospherePlanete", sph, "Genofauna/Atmosphere3D", materiauAtmosphere);
                objetNuages = CreerCoucheSphere("NuagesPlanete", sph, "Genofauna/Nuages3D", materiauNuages);
            }

            if (objetAtmosphere != null)
            {
                objetAtmosphere.SetActive(true);
                float rAtmo = RayonSphere * (ModePlanete96 ? 1.042f : 1.068f);
                objetAtmosphere.transform.localScale = Vector3.one * rAtmo;
            }
            if (objetNuages != null)
            {
                objetNuages.SetActive(true);
                float rNuages = RayonSphere + (ModePlanete96 ? 34f : 22f);
                objetNuages.transform.localScale = Vector3.one * rNuages;
            }
        }

        private GameObject CreerCoucheSphere(string nom, Mesh mesh, string nomShader, Material materiauPrefere = null)
        {
            Material mat = materiauPrefere;
            if (mat == null)
            {
                Shader sh = Shader.Find(nomShader);
                if (sh == null) return null;
                mat = new Material(sh);
            }
            var existant = transform.Find(nom);
            GameObject go = existant != null ? existant.gameObject : new GameObject(nom);
            go.transform.SetParent(transform, false);
            var mf = go.GetComponent<MeshFilter>();
            if (mf == null) mf = go.AddComponent<MeshFilter>();
            mf.sharedMesh = mesh;
            var mr = go.GetComponent<MeshRenderer>();
            if (mr == null) mr = go.AddComponent<MeshRenderer>();
            mr.sharedMaterial = mat;
            mr.shadowCastingMode = ShadowCastingMode.Off;
            mr.receiveShadows = false;
            return go;
        }

        private static Mesh ConstruireSphereUv(int segLon, int segLat)
        {
            var som = new List<Vector3>((segLon + 1) * (segLat + 1));
            var nor = new List<Vector3>((segLon + 1) * (segLat + 1));
            var idx = new List<int>(segLon * segLat * 6);
            for (int lat = 0; lat <= segLat; lat++)
            {
                float phi = Mathf.PI * lat / segLat;
                float sinP = Mathf.Sin(phi);
                float cosP = Mathf.Cos(phi);
                for (int lon = 0; lon <= segLon; lon++)
                {
                    float theta = Mathf.PI * 2f * lon / segLon;
                    Vector3 n = new Vector3(sinP * Mathf.Cos(theta), cosP, sinP * Mathf.Sin(theta));
                    som.Add(n);
                    nor.Add(n);
                }
            }
            int stride = segLon + 1;
            for (int lat = 0; lat < segLat; lat++)
            {
                for (int lon = 0; lon < segLon; lon++)
                {
                    int i00 = lat * stride + lon;
                    int i10 = i00 + 1;
                    int i01 = i00 + stride;
                    int i11 = i01 + 1;
                    idx.Add(i00); idx.Add(i10); idx.Add(i11);
                    idx.Add(i00); idx.Add(i11); idx.Add(i01);
                }
            }
            var mesh = new Mesh { name = "SphereUvProc" };
            mesh.SetVertices(som);
            mesh.SetNormals(nor);
            mesh.SetTriangles(idx, 0, true);
            mesh.RecalculateBounds();
            return mesh;
        }

        /// <summary>Construit une seule fois les terrains 3D, les plans d'eau et les décors.</summary>
        public void ConstruireContinent(ArchipelNatif archipel, GfStatIlot[] stats, bool forcerPlanete96 = false)
        {
            EnsureMeshes();
            vegetations.Clear();
            FloreInstanciee?.Effacer();
            if (archipel == null || stats == null || stats.Length == 0)
            {
                Effacer();
                return;
            }

            LargeurIlot = Mathf.Max(50f, stats[0].Largeur);
            HauteurIlot = Mathf.Max(50f, stats[0].Hauteur);
            EcartIlots = Mathf.Max(16f, LargeurIlot * 0.075f);
            ModePlanete96 = forcerPlanete96;
            ModeSphere = forcerPlanete96 || archipel.NombreIlots == 6;
            RayonSphere = ModePlanete96
                ? (LargeurIlot * CartePlanete96.GrilleParFace * 2f / Mathf.PI)
                : (LargeurIlot * 2f / Mathf.PI);
            Parcelles96 = ModePlanete96 ? CartePlanete96.ConstruireCarte() : null;
            ParcelleSelectionnee96 = -1;
            ParcelleSurvolee96 = -1;
            largeursIlots = new float[stats.Length];
            hauteursIlots = new float[stats.Length];
            for (int i = 0; i < stats.Length; i++)
            {
                largeursIlots[i] = Mathf.Max(50f, stats[i].Largeur);
                hauteursIlots[i] = Mathf.Max(50f, stats[i].Hauteur);
            }

            var som = new List<Vector3>(ModeSphere ? 65536 : 32768);
            var nor = new List<Vector3>(ModeSphere ? 65536 : 32768);
            var col = new List<Color>(ModeSphere ? 65536 : 32768);
            var uv = new List<Vector2>(ModeSphere ? 65536 : 32768);
            var idx = new List<int>(ModeSphere ? 262144 : 131072);

            var eauSom = new List<Vector3>(ModeSphere ? 8192 : 1024);
            var eauCol = new List<Color>(ModeSphere ? 8192 : 1024);
            var eauIdx = new List<int>(ModeSphere ? 32768 : 2048);

            if (!ModeSphere)
            {
                // Grand océan calme autour et sous les 4 îlots (diorama insulaire).
                float totX = 2f * LargeurIlot + EcartIlots;
                float totZ = 2f * HauteurIlot + EcartIlots;
                float marge = Mathf.Max(360f, totX * 0.65f);
                AjouterPlanEau(eauSom, eauCol, eauIdx,
                    -marge, -marge, totX + marge, totZ + marge, -0.35f,
                    new Color(0.75f, 0.85f, 0.96f, 0.94f));
            }

            if (ModePlanete96)
            {
                int nbActifs = Mathf.Min(archipel.NombreIlots, stats.Length);
                terrainsActifs96 = new TerrainIlot[nbActifs];
                statsActifs96 = new GfStatIlot[nbActifs];
                for (int r = 0; r < nbActifs; r++)
                {
                    terrainsActifs96[r] = archipel.TerrainsParIlot[r];
                    statsActifs96[r] = stats[r];
                }

                // 1. Océan sphérique global sur les 6 faces.
                for (int f = 0; f < 6; f++)
                {
                    Color cEau = (f == 4 || f == 5)
                        ? new Color(0.32f, 0.56f, 0.78f, 0.90f)
                        : new Color(0.10f, 0.36f, 0.66f, 0.90f);
                    AjouterEauFaceSphere(eauSom, eauCol, eauIdx, f, 0.0f, cEau, 24);
                }

                // 2. Les 4 îlots actifs (simulés localement en haute résolution 64×64 + flore GPU Instancing).
                for (int r = 0; r < archipel.NombreIlots && r < stats.Length; r++)
                {
                    TerrainIlot t = archipel.TerrainsParIlot[r];
                    float l = stats[r].Largeur;
                    float h = stats[r].Hauteur;
                    string nom = archipel.NomsIlots[r].ToLowerInvariant();
                    ConstruireFaceSphere(som, nor, col, uv, idx, r, l, h, t, nom, stats[r].CoutFroidNord);
                    if (t != null && t.Actif)
                    {
                        ConstruireDecorsIlot(Vector3.zero, l, h, t, nom, (uint)(r + 1), r);
                    }
                }

                // 3. Les 92 parcelles verrouillées (maillage raccordé + flore légère sur les 8 voisines).
                for (int id = 0; id < Parcelles96.Length; id++)
                {
                    if (Parcelles96[id].RangIlotActif >= 0) continue;
                    ConstruireParcelleVerrouillee96(som, nor, col, uv, idx, in Parcelles96[id]);
                    if (Parcelles96[id].AdjacenteActif && !Parcelles96[id].EstOcean)
                    {
                        ConstruireFloreParcelleAdjacente96(in Parcelles96[id]);
                    }
                }

                maillagePonts.Clear();
                ConstruireDemarcationOrbite96();
                ConstruireSurbrillanceParcelle96();
            }
            else
            {
                terrainsActifs96 = null;
                statsActifs96 = null;
                if (maillageDemarcationOrbite != null) maillageDemarcationOrbite.Clear();
                if (maillageSurbrillance96 != null) maillageSurbrillance96.Clear();
                if (filtreDemarcationOrbite != null) filtreDemarcationOrbite.gameObject.SetActive(false);
                if (filtreSurbrillance96 != null) filtreSurbrillance96.gameObject.SetActive(false);

                for (int r = 0; r < archipel.NombreIlots && r < stats.Length; r++)
                {
                    Vector3 orig = OrigineIlot(r);
                    TerrainIlot t = archipel.TerrainsParIlot[r];
                    float l = stats[r].Largeur;
                    float h = stats[r].Hauteur;
                    string nom = archipel.NomsIlots[r].ToLowerInvariant();

                    if (ModeSphere)
                    {
                        ConstruireFaceSphere(som, nor, col, uv, idx, r, l, h, t, nom, stats[r].CoutFroidNord);
                        if (t != null && t.Actif)
                        {
                            Color teinteEau = (nom.Contains("polaire") || nom.Contains("arctique") || nom.Contains("antarctique"))
                                ? new Color(0.82f, 0.92f, 1.0f, 0.88f)
                                : nom.Contains("aride")
                                    ? new Color(0.65f, 0.98f, 0.92f, 0.86f)
                                    : nom.Contains("ocean")
                                        ? new Color(0.14f, 0.46f, 0.78f, 0.88f)
                                        : new Color(0.24f, 0.56f, 0.82f, 0.86f);
                            AjouterEauFaceSphere(eauSom, eauCol, eauIdx, r, t.NiveauEau, teinteEau, 20);
                            ConstruireDecorsIlot(orig, l, h, t, nom, (uint)(r + 1), r);
                        }
                    }
                    else
                    {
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
                        // Décors 3D instanciés par biome.
                        if (t != null && t.Actif)
                        {
                            ConstruireDecorsIlot(orig, l, h, t, nom, (uint)(r + 1), -1);
                        }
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

            // Les décors répétés passent désormais en GPU Instancing (RenduFloreInstanciee3D).
            maillageDecors.Clear();
            if (filtreDecors != null) filtreDecors.gameObject.SetActive(false);
            FloreInstanciee?.FinaliserConstruction(ModeSphere, RayonSphere);

            Shader.SetGlobalFloat(IdModeSphere, ModeSphere ? 1f : 0f);
            Shader.SetGlobalFloat(IdRayonSphere, RayonSphere);
            MettreAJourCouchesPlaneteSphere();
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
                    float humiditeBerge = CalculerHumiditeBerge(alt, eau, fert);

                    som.Add(new Vector3(wx, alt, wz));
                    nor.Add(n);
                    col.Add(new Color(c.r, c.g, c.b, 1f - humiditeBerge));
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

        private void ConstruireFaceSphere(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            int face, float l, float h, TerrainIlot terrain, string nom, float froidNord)
        {
            bool actif = terrain != null && terrain.Actif;
            int res = actif ? terrain.Resolution : 24;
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
                float v01 = (float)iz / res;
                float ly = iz * dz;
                for (int ix = 0; ix < cote; ix++)
                {
                    float u01 = (float)ix / res;
                    float lx = ix * dx;
                    float alt = grilleH[iz * cote + ix];

                    ConvertirVersMonde3D(face, lx, ly, alt, out Vector3 pos, out Vector3 est, out Vector3 nord, out Vector3 haut);

                    int xm = Mathf.Max(0, ix - 1);
                    int xp = Mathf.Min(res, ix + 1);
                    int zm = Mathf.Max(0, iz - 1);
                    int zp = Mathf.Min(res, iz + 1);
                    float dhdx = (grilleH[iz * cote + xp] - grilleH[iz * cote + xm]) / ((xp - xm) * dx);
                    float dhdz = (grilleH[zp * cote + ix] - grilleH[zm * cote + ix]) / ((zp - zm) * dz);
                    // Normale locale dans le repère tangent (est, nord, haut).
                    Vector3 n = (haut - est * dhdx - nord * dhdz).normalized;
                    float penteNorm = Mathf.Clamp01(Vector3.Dot(n, haut));

                    float fert = (actif && terrain.Fertilites != null && terrain.Fertilites.Length == cote * cote)
                        ? terrain.Fertilites[iz * cote + ix]
                        : 0.5f;
                    Color c = CouleurTerrain(nom, u01, v01, alt, eau, hmax, penteNorm, froidNord, fert);
                    float humiditeBerge = CalculerHumiditeBerge(alt, eau, fert);

                    som.Add(pos);
                    nor.Add(n);
                    col.Add(new Color(c.r, c.g, c.b, 1f - humiditeBerge));
                    uv.Add(Vector2.zero);
                }
            }

            // Même ordre de triangles que ConstruireIlot : Cross(nord, est) = +haut (normal sortante !).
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
        }

        private void AjouterEauFaceSphere(
            List<Vector3> som, List<Color> col, List<int> idx,
            int face, float niveauEau, Color c, int res)
        {
            int cote = res + 1;
            int baseIdx = som.Count;
            float rEau = RayonSphere + niveauEau;
            for (int iz = 0; iz < cote; iz++)
            {
                float v = (float)iz / res * 2f - 1f;
                for (int ix = 0; ix < cote; ix++)
                {
                    float u = (float)ix / res * 2f - 1f;
                    Vector3 dir = PointCube(face, u, v).normalized;
                    som.Add(dir * rEau);
                    col.Add(c);
                }
            }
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
        }

        private float EvaluerAltitudeParcelleVerrouillee96(in InfoParcelle96 p, float u01, float v01)
        {
            float altBord = CartePlanete96.HauteurBordActif;
            if (p.Face == 0 && terrainsActifs96 != null && statsActifs96 != null)
            {
                float fx = p.Gx + Mathf.Clamp01(u01);
                float fy = p.Gy + Mathf.Clamp01(v01);
                float cx = Mathf.Clamp(fx, 1f, 3f);
                float cy = Mathf.Clamp(fy, 1f, 3f);
                int agx = cx < 2f ? 1 : 2;
                int agy = cy < 2f ? 1 : 2;
                int rang = (agy - 1) * 2 + (agx - 1);
                if (rang >= 0 && rang < terrainsActifs96.Length
                    && terrainsActifs96[rang] != null && terrainsActifs96[rang].Actif)
                {
                    float lu = Mathf.Clamp01(cx - agx);
                    float lv = Mathf.Clamp01(cy - agy);
                    altBord = terrainsActifs96[rang].Hauteur(
                        lu * statsActifs96[rang].Largeur,
                        lv * statsActifs96[rang].Hauteur,
                        statsActifs96[rang].Largeur,
                        statsActifs96[rang].Hauteur);
                }
            }
            return CartePlanete96.AltitudeParcelleVerrouillee(in p, u01, v01, altBord);
        }

        private void ConstruireParcelleVerrouillee96(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            in InfoParcelle96 p)
        {
            // Sur la face 0, aligne la résolution sur celle des îlots actifs (zéro T-junction).
            int res = 16;
            if (p.Face == 0)
            {
                res = (terrainsActifs96 != null && terrainsActifs96.Length > 0
                    && terrainsActifs96[0] != null && terrainsActifs96[0].Actif)
                    ? Mathf.Clamp(terrainsActifs96[0].Resolution, 16, 64)
                    : 48;
            }
            int cote = res + 1;
            var grilleH = new float[cote * cote];
            for (int iz = 0; iz < cote; iz++)
            {
                float v01 = (float)iz / res;
                for (int ix = 0; ix < cote; ix++)
                {
                    float u01 = (float)ix / res;
                    grilleH[iz * cote + ix] = EvaluerAltitudeParcelleVerrouillee96(in p, u01, v01);
                }
            }

            // Aligne linéairement le bord externe de la face 0 sur les faces voisines (résolution 16).
            if (p.Face == 0 && res > 16 && res % 16 == 0)
            {
                int step = res / 16;
                if (p.Gx == 0)
                {
                    for (int iz = 0; iz <= res; iz++)
                    {
                        int iz0 = (iz / step) * step;
                        int iz1 = Mathf.Min(res, iz0 + step);
                        if (iz0 == iz1 || iz == iz0) continue;
                        float t = (float)(iz - iz0) / (iz1 - iz0);
                        grilleH[iz * cote] = Mathf.Lerp(grilleH[iz0 * cote], grilleH[iz1 * cote], t);
                    }
                }
                if (p.Gx == CartePlanete96.GrilleParFace - 1)
                {
                    for (int iz = 0; iz <= res; iz++)
                    {
                        int iz0 = (iz / step) * step;
                        int iz1 = Mathf.Min(res, iz0 + step);
                        if (iz0 == iz1 || iz == iz0) continue;
                        float t = (float)(iz - iz0) / (iz1 - iz0);
                        grilleH[iz * cote + res] = Mathf.Lerp(grilleH[iz0 * cote + res], grilleH[iz1 * cote + res], t);
                    }
                }
                if (p.Gy == 0)
                {
                    for (int ix = 0; ix <= res; ix++)
                    {
                        int ix0 = (ix / step) * step;
                        int ix1 = Mathf.Min(res, ix0 + step);
                        if (ix0 == ix1 || ix == ix0) continue;
                        float t = (float)(ix - ix0) / (ix1 - ix0);
                        grilleH[ix] = Mathf.Lerp(grilleH[ix0], grilleH[ix1], t);
                    }
                }
                if (p.Gy == CartePlanete96.GrilleParFace - 1)
                {
                    int row = res * cote;
                    for (int ix = 0; ix <= res; ix++)
                    {
                        int ix0 = (ix / step) * step;
                        int ix1 = Mathf.Min(res, ix0 + step);
                        if (ix0 == ix1 || ix == ix0) continue;
                        float t = (float)(ix - ix0) / (ix1 - ix0);
                        grilleH[row + ix] = Mathf.Lerp(grilleH[row + ix0], grilleH[row + ix1], t);
                    }
                }
            }

            float pasMonde = LargeurIlot / res;
            Color brumeAtmo = new Color(0.46f, 0.56f, 0.66f);
            bool pleinDetail = p.Face == 0 && p.AdjacenteActif && !p.EstOcean;
            Vector2 uvCoord = pleinDetail ? Vector2.zero : new Vector2(0f, 0.25f);

            int baseIdx = som.Count;
            for (int iz = 0; iz < cote; iz++)
            {
                float v01 = (float)iz / res;
                for (int ix = 0; ix < cote; ix++)
                {
                    float u01 = (float)ix / res;
                    float alt = grilleH[iz * cote + ix];
                    ConvertirParcelle96VersMonde3D(p.Id, u01, v01, alt, out Vector3 pos, out Vector3 est, out Vector3 nord, out Vector3 haut);

                    int xm = Mathf.Max(0, ix - 1), xp = Mathf.Min(res, ix + 1);
                    int zm = Mathf.Max(0, iz - 1), zp = Mathf.Min(res, iz + 1);
                    float dhdx = (grilleH[iz * cote + xp] - grilleH[iz * cote + xm]) / ((xp - xm) * pasMonde);
                    float dhdz = (grilleH[zp * cote + ix] - grilleH[zm * cote + ix]) / ((zp - zm) * pasMonde);
                    Vector3 n = (haut - est * dhdx - nord * dhdz).normalized;
                    float ny = Mathf.Clamp01(Vector3.Dot(n, haut));

                    float fx = p.Gx + u01;
                    float fy = p.Gy + v01;
                    float wDom = CartePlanete96.PoidsBordDomaineActif(p.Face, fx, fy);
                    float forceVoile = p.AdjacenteActif ? Mathf.Lerp(0.0f, 0.06f, 1f - wDom) : 0.12f;

                    Color baseCol = CouleurParcelleVerrouillee(p.Biome, alt, ny, fx, fy);
                    Color c = p.EstOcean ? baseCol : Color.Lerp(baseCol, brumeAtmo, forceVoile);
                    float humiditeCote = CalculerHumiditeBerge(alt, 0f, 0.45f);

                    som.Add(pos);
                    nor.Add(n);
                    col.Add(new Color(c.r, c.g, c.b, 1f - humiditeCote));
                    uv.Add(uvCoord);
                }
            }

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
        }

        private static float CalculerHumiditeBerge(float alt, float eau, float fertilite)
        {
            float ecart = alt - eau;
            if (ecart < -2.6f || ecart > 1.85f) return 0f;
            float bande = (1f - Mathf.SmoothStep(-0.10f, 1.85f, ecart)) * Mathf.SmoothStep(-2.6f, -0.15f, ecart);
            return Mathf.Clamp01(bande * (0.78f + 0.22f * fertilite));
        }

        private static Color CouleurParcelleVerrouillee(BiomeParcelle biome, float alt, float ny, float fx = 0f, float fy = 0f)
        {
            if (alt < 0f)
                return Color.Lerp(new Color(0.24f, 0.34f, 0.36f), new Color(0.06f, 0.14f, 0.22f), Mathf.Clamp01(-alt / 5.5f));

            float tAlt = Mathf.Clamp01(alt / 16f);
            float pente = Mathf.Clamp01((0.95f - ny) * 4.8f);
            float tFert = Mathf.Clamp01(0.48f + 0.34f * Mathf.Sin(fx * 2.7f + fy * 1.9f) * Mathf.Cos(fx * 1.4f - fy * 2.3f));
            Color plaineSeche, prairieFertile, colline, roche, sommet, sableBerge;
            switch (biome)
            {
                case BiomeParcelle.Savane:
                    plaineSeche = new Color(0.58f, 0.50f, 0.31f);
                    prairieFertile = new Color(0.32f, 0.46f, 0.23f);
                    colline = new Color(0.52f, 0.42f, 0.26f);
                    roche = new Color(0.41f, 0.36f, 0.31f);
                    sommet = new Color(0.56f, 0.51f, 0.45f);
                    sableBerge = new Color(0.54f, 0.47f, 0.36f);
                    break;
                case BiomeParcelle.Foret:
                    plaineSeche = new Color(0.28f, 0.34f, 0.22f);
                    prairieFertile = new Color(0.18f, 0.40f, 0.22f);
                    colline = new Color(0.21f, 0.29f, 0.19f);
                    roche = new Color(0.34f, 0.35f, 0.33f);
                    sommet = new Color(0.48f, 0.50f, 0.47f);
                    sableBerge = new Color(0.44f, 0.41f, 0.33f);
                    break;
                case BiomeParcelle.Aride:
                    plaineSeche = new Color(0.64f, 0.47f, 0.31f);
                    prairieFertile = new Color(0.36f, 0.46f, 0.27f);
                    colline = new Color(0.54f, 0.36f, 0.23f);
                    roche = new Color(0.45f, 0.28f, 0.20f);
                    sommet = new Color(0.66f, 0.51f, 0.38f);
                    sableBerge = new Color(0.60f, 0.50f, 0.37f);
                    break;
                case BiomeParcelle.Polaire:
                    plaineSeche = new Color(0.84f, 0.89f, 0.94f);
                    prairieFertile = new Color(0.54f, 0.69f, 0.76f);
                    colline = new Color(0.72f, 0.84f, 0.93f);
                    roche = new Color(0.38f, 0.45f, 0.53f);
                    sommet = new Color(0.92f, 0.95f, 0.98f);
                    sableBerge = new Color(0.56f, 0.66f, 0.74f);
                    break;
                case BiomeParcelle.Archipel:
                    plaineSeche = new Color(0.70f, 0.63f, 0.46f);
                    prairieFertile = new Color(0.20f, 0.47f, 0.27f);
                    colline = new Color(0.35f, 0.41f, 0.27f);
                    roche = new Color(0.29f, 0.28f, 0.29f);
                    sommet = new Color(0.44f, 0.40f, 0.38f);
                    sableBerge = new Color(0.72f, 0.66f, 0.49f);
                    break;
                default:
                    return new Color(0.10f, 0.22f, 0.36f);
            }

            Color baseCol = Color.Lerp(plaineSeche, prairieFertile, tFert);
            if (alt < 1.85f)
            {
                float berge = 1f - Mathf.SmoothStep(0.15f, 1.85f, alt);
                baseCol = Color.Lerp(baseCol, sableBerge, berge * 0.68f);
            }
            baseCol = Color.Lerp(baseCol, colline, Mathf.SmoothStep(0.14f, 0.58f, tAlt) * (1f - tFert * 0.45f));
            baseCol = Color.Lerp(baseCol, roche, Mathf.SmoothStep(0.22f, 0.78f, pente));
            float seuilNeige = biome == BiomeParcelle.Polaire ? 0.20f : 0.64f;
            if (tAlt > seuilNeige)
            {
                float tN = Mathf.Clamp01((tAlt - seuilNeige) / (1f - seuilNeige));
                baseCol = Color.Lerp(baseCol, sommet, Mathf.SmoothStep(0f, 1f, tN));
            }
            return baseCol;
        }

        private void ConstruireDemarcationOrbite96()
        {
            EnsureMeshes();
            pSom.Clear(); pNor.Clear(); pCol.Clear(); pUv.Clear(); pIdx.Clear();
            if (!ModePlanete96 || Parcelles96 == null)
            {
                if (maillageDemarcationOrbite != null) maillageDemarcationOrbite.Clear();
                return;
            }

            // Quadrillage orbital ultra-discret des 96 parcelles (masqué près du sol).
            Color cGrille = new Color(0.76f, 0.84f, 0.90f, 0.09f);
            float pas = 2f / CartePlanete96.GrilleParFace;
            for (int face = 0; face < 6; face++)
            {
                for (int g = 0; g <= CartePlanete96.GrilleParFace; g++)
                {
                    float coord = -1f + g * pas;
                    AjouterRubanCubeTransparent(face, coord, -1f, coord, 1f, 3.2f, 0.85f, cGrille, 20, false);
                    AjouterRubanCubeTransparent(face, -1f, coord, 1f, coord, 3.2f, 0.85f, cGrille, 20, false);
                }
            }

            // Filet perle/sauge très doux autour du domaine actif 2×2 (plus aucun cadre turquoise criard).
            Color cActif = new Color(0.84f, 0.92f, 0.86f, 0.22f);
            AjouterRubanCubeTransparent(0, -0.5f, -0.5f, 0.5f, -0.5f, 3.5f, 1.15f, cActif, 16, false);
            AjouterRubanCubeTransparent(0, -0.5f, 0.5f, 0.5f, 0.5f, 3.5f, 1.15f, cActif, 16, false);
            AjouterRubanCubeTransparent(0, -0.5f, -0.5f, -0.5f, 0.5f, 3.5f, 1.15f, cActif, 16, false);
            AjouterRubanCubeTransparent(0, 0.5f, -0.5f, 0.5f, 0.5f, 3.5f, 1.15f, cActif, 16, false);

            maillageDemarcationOrbite.Clear();
            maillageDemarcationOrbite.SetVertices(pSom);
            maillageDemarcationOrbite.SetColors(pCol);
            maillageDemarcationOrbite.SetTriangles(pIdx, 0, true);
            maillageDemarcationOrbite.RecalculateBounds();
        }

        private void ConstruireSurbrillanceParcelle96()
        {
            EnsureMeshes();
            pSom.Clear(); pNor.Clear(); pCol.Clear(); pUv.Clear(); pIdx.Clear();
            if (!ModePlanete96 || Parcelles96 == null)
            {
                if (maillageSurbrillance96 != null) maillageSurbrillance96.Clear();
                if (filtreSurbrillance96 != null) filtreSurbrillance96.gameObject.SetActive(false);
                return;
            }

            float pas = 2f / CartePlanete96.GrilleParFace;
            if (ParcelleSurvolee96 >= 0 && ParcelleSurvolee96 < Parcelles96.Length && ParcelleSurvolee96 != ParcelleSelectionnee96)
            {
                InfoParcelle96 ph = Parcelles96[ParcelleSurvolee96];
                float u0 = -1f + ph.Gx * pas;
                float v0 = -1f + ph.Gy * pas;
                Color cHover = new Color(0.96f, 0.94f, 0.86f, 0.45f);
                AjouterCadreParcelleDrape(in ph, u0, v0, pas, 1.35f, cHover);
            }

            if (ParcelleSelectionnee96 >= 0 && ParcelleSelectionnee96 < Parcelles96.Length)
            {
                InfoParcelle96 ps = Parcelles96[ParcelleSelectionnee96];
                float u0 = -1f + ps.Gx * pas;
                float v0 = -1f + ps.Gy * pas;
                Color cSel = new Color(0.96f, 0.82f, 0.36f, 0.78f);
                AjouterCadreParcelleDrape(in ps, u0, v0, pas, 1.75f, cSel);
            }

            maillageSurbrillance96.Clear();
            maillageSurbrillance96.SetVertices(pSom);
            maillageSurbrillance96.SetColors(pCol);
            maillageSurbrillance96.SetTriangles(pIdx, 0, true);
            maillageSurbrillance96.RecalculateBounds();
            if (filtreSurbrillance96 != null)
                filtreSurbrillance96.gameObject.SetActive(pSom.Count > 0);
        }

        private void AjouterCadreParcelleDrape(in InfoParcelle96 p, float u0, float v0, float pas, float demiLargeur, Color c)
        {
            float u1 = u0 + pas;
            float v1 = v0 + pas;
            AjouterRubanParcelleDrape(in p, 0f, 0f, 1f, 0f, u0, v0, u1, v0, demiLargeur, c, 14);
            AjouterRubanParcelleDrape(in p, 0f, 1f, 1f, 1f, u0, v1, u1, v1, demiLargeur, c, 14);
            AjouterRubanParcelleDrape(in p, 0f, 0f, 0f, 1f, u0, v0, u0, v1, demiLargeur, c, 14);
            AjouterRubanParcelleDrape(in p, 1f, 0f, 1f, 1f, u1, v0, u1, v1, demiLargeur, c, 14);
        }

        private void AjouterRubanParcelleDrape(
            in InfoParcelle96 p, float lu0, float lv0, float lu1, float lv1,
            float u0, float v0, float u1, float v1, float demiLargeur, Color c, int segs)
        {
            int baseIdx = pSom.Count;
            for (int i = 0; i <= segs; i++)
            {
                float t = (float)i / segs;
                float u = Mathf.Lerp(u0, u1, t);
                float v = Mathf.Lerp(v0, v1, t);
                float lu = Mathf.Lerp(lu0, lu1, t);
                float lv = Mathf.Lerp(lv0, lv1, t);
                float altSol;
                if (p.RangIlotActif >= 0)
                {
                    altSol = CartePlanete96.HauteurBordActif;
                    if (terrainsActifs96 != null && statsActifs96 != null
                        && p.RangIlotActif < terrainsActifs96.Length
                        && terrainsActifs96[p.RangIlotActif] != null
                        && terrainsActifs96[p.RangIlotActif].Actif)
                    {
                        altSol = Mathf.Max(
                            terrainsActifs96[p.RangIlotActif].NiveauEau,
                            terrainsActifs96[p.RangIlotActif].Hauteur(
                                lu * statsActifs96[p.RangIlotActif].Largeur,
                                lv * statsActifs96[p.RangIlotActif].Hauteur,
                                statsActifs96[p.RangIlotActif].Largeur,
                                statsActifs96[p.RangIlotActif].Hauteur));
                    }
                }
                else
                {
                    altSol = Mathf.Max(0f, EvaluerAltitudeParcelleVerrouillee96(in p, lu, lv));
                }
                float alt = altSol + 0.75f;
                ConvertirCubeVersMonde3D(p.Face, u, v, alt, out Vector3 pos, out Vector3 est, out Vector3 nord, out Vector3 haut);
                Vector3 tang = est * (u1 - u0) + nord * (v1 - v0);
                if (tang.sqrMagnitude < 1e-6f) tang = est;
                tang.Normalize();
                Vector3 perp = Vector3.Cross(haut, tang).normalized * demiLargeur;
                pSom.Add(pos - perp); pCol.Add(c);
                pSom.Add(pos + perp); pCol.Add(c);
            }
            for (int i = 0; i < segs; i++)
            {
                int k = baseIdx + i * 2;
                pIdx.Add(k); pIdx.Add(k + 1); pIdx.Add(k + 3);
                pIdx.Add(k); pIdx.Add(k + 3); pIdx.Add(k + 2);
            }
        }

        private void AjouterRubanCubeTransparent(
            int face, float u0, float v0, float u1, float v1,
            float altitude, float demiLargeur, Color c, int segs, bool _)
        {
            int baseIdx = pSom.Count;
            for (int i = 0; i <= segs; i++)
            {
                float t = (float)i / segs;
                float u = Mathf.Lerp(u0, u1, t);
                float v = Mathf.Lerp(v0, v1, t);
                ConvertirCubeVersMonde3D(face, u, v, altitude, out Vector3 pos, out Vector3 est, out Vector3 nord, out Vector3 haut);
                Vector3 tang = est * (u1 - u0) + nord * (v1 - v0);
                if (tang.sqrMagnitude < 1e-6f) tang = est;
                tang.Normalize();
                Vector3 perp = Vector3.Cross(haut, tang).normalized * demiLargeur;
                pSom.Add(pos - perp); pCol.Add(c);
                pSom.Add(pos + perp); pCol.Add(c);
            }
            for (int i = 0; i < segs; i++)
            {
                int k = baseIdx + i * 2;
                pIdx.Add(k); pIdx.Add(k + 1); pIdx.Add(k + 3);
                pIdx.Add(k); pIdx.Add(k + 3); pIdx.Add(k + 2);
            }
        }

        private static Color CouleurTerrain(
            string nom, float u, float v, float alt, float eau, float hmax, float ny, float froidNord, float fertilite)
        {
            // Fond sous-marin (lac, rivière, oasis).
            if (alt < eau)
            {
                float prof = Mathf.Clamp01((eau - alt) / 4.5f);
                return Color.Lerp(new Color(0.40f, 0.39f, 0.32f), new Color(0.09f, 0.16f, 0.22f), prof);
            }

            float auDessus = alt - eau;
            float ratioAlt = Mathf.Clamp01(auDessus / hmax);
            float pente = Mathf.Clamp01((0.95f - ny) * 4.8f);

            // Palettes naturalistes calibrées en linéaire/ACES HDR (« documentaire nature vivant »).
            Color plaineSeche, prairieFertile, colline, roche, sommet, bergeSable;
            if (nom.Contains("savane"))
            {
                plaineSeche = new Color(0.58f, 0.50f, 0.31f);
                prairieFertile = new Color(0.32f, 0.46f, 0.23f);
                colline = new Color(0.52f, 0.42f, 0.26f);
                roche = new Color(0.41f, 0.36f, 0.31f);
                sommet = new Color(0.56f, 0.51f, 0.45f);
                bergeSable = new Color(0.54f, 0.47f, 0.36f);
            }
            else if (nom.Contains("foret"))
            {
                plaineSeche = new Color(0.28f, 0.34f, 0.22f);
                prairieFertile = new Color(0.18f, 0.40f, 0.22f);
                colline = new Color(0.21f, 0.29f, 0.19f);
                roche = new Color(0.34f, 0.35f, 0.33f);
                sommet = new Color(0.48f, 0.50f, 0.47f);
                bergeSable = new Color(0.44f, 0.41f, 0.33f);
            }
            else if (nom.Contains("polaire") || nom.Contains("arctique") || nom.Contains("antarctique"))
            {
                plaineSeche = new Color(0.84f, 0.89f, 0.94f);   // manteau neigeux doux
                prairieFertile = new Color(0.54f, 0.69f, 0.76f); // toundra givrée
                colline = new Color(0.72f, 0.84f, 0.93f);       // névé/glacier naturel
                roche = new Color(0.38f, 0.45f, 0.53f);         // schiste glacé
                sommet = new Color(0.92f, 0.95f, 0.98f);
                bergeSable = new Color(0.56f, 0.66f, 0.74f);
            }
            else if (nom.Contains("ocean"))
            {
                plaineSeche = new Color(0.70f, 0.63f, 0.46f);   // sable corallien naturel
                prairieFertile = new Color(0.20f, 0.47f, 0.27f); // végétation insulaire
                colline = new Color(0.35f, 0.41f, 0.27f);
                roche = new Color(0.29f, 0.28f, 0.29f);          // basalte volcanique
                sommet = new Color(0.44f, 0.40f, 0.38f);
                bergeSable = new Color(0.72f, 0.66f, 0.49f);
            }
            else // aride
            {
                plaineSeche = new Color(0.64f, 0.47f, 0.31f);
                prairieFertile = new Color(0.28f, 0.49f, 0.26f); // oasis naturelles
                colline = new Color(0.54f, 0.36f, 0.23f);
                roche = new Color(0.45f, 0.28f, 0.20f);
                sommet = new Color(0.66f, 0.51f, 0.38f);
                bergeSable = new Color(0.60f, 0.50f, 0.37f);
            }

            // Teinte pilotée par la carte de fertilité réelle du cœur Rust (patchs/enclaves/berges).
            float tFert = Mathf.SmoothStep(0.18f, 0.85f, fertilite);
            Color baseSol = Color.Lerp(plaineSeche, prairieFertile, tFert);
            // Transition douce de galets/sable/limon sur les 1.8 premières unités au-dessus de l'eau.
            if (auDessus < 1.85f)
            {
                float berge = 1f - Mathf.SmoothStep(0.15f, 1.85f, auDessus);
                baseSol = Color.Lerp(baseSol, bergeSable, berge * (nom.Contains("ocean") ? 0.88f : 0.68f));
            }
            Color c = Color.Lerp(baseSol, colline, Mathf.SmoothStep(0.14f, 0.58f, ratioAlt) * (1f - tFert * 0.45f));

            // Falaises rocheuses sur pentes raides (seuil adouci pour préserver les berges).
            c = Color.Lerp(c, roche, Mathf.SmoothStep(0.22f, 0.78f, pente));

            // Neige / crêtes en haute altitude.
            float seuilSommet = (nom.Contains("polaire") || nom.Contains("arctique") || nom.Contains("antarctique")) ? 0.16f : 0.62f;
            if (ratioAlt > seuilSommet)
            {
                float tSom = Mathf.Clamp01((ratioAlt - seuilSommet) / (1f - seuilSommet));
                c = Color.Lerp(c, sommet, Mathf.SmoothStep(0f, 1f, tSom));
            }

            // Givre et verglas brillant au nord / sur le biome polaire.
            if (nom.Contains("polaire") || nom.Contains("arctique") || nom.Contains("antarctique"))
            {
                float bordEau = 1f - Mathf.SmoothStep(0.0f, 3.2f, auDessus);
                c = Color.Lerp(c, new Color(0.64f, 0.88f, 0.98f), bordEau * 0.65f);
            }
            if (froidNord > 0f && v > 0.38f)
            {
                float givre = Mathf.SmoothStep(0.38f, 0.88f, v);
                c = Color.Lerp(c, new Color(0.88f, 0.94f, 0.99f), givre * 0.68f);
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
            if (ModePlanete96) return;
            pSom.Clear(); pNor.Clear(); pCol.Clear(); pUv.Clear(); pIdx.Clear();

            if (ModeSphere || liensParIlot == null || nbLiensParIlot == null)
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
        /// <summary>
        /// Planète 96 : le quadrillage orbital discret n'est visible qu'à haute altitude
        /// (`> 150 u`), et la surbrillance de survol/sélection reste disponible partout.
        /// </summary>
        public void MettreAJourVisibiliteQuadrillage(Camera cam)
        {
            if (ModePlanete96)
            {
                if (filtrePonts != null && filtrePonts.gameObject.activeSelf)
                    filtrePonts.gameObject.SetActive(false);
                bool enOrbite = cam != null && (cam.transform.position.magnitude - RayonSphere > 150f);
                if (filtreDemarcationOrbite != null && filtreDemarcationOrbite.gameObject.activeSelf != enOrbite)
                    filtreDemarcationOrbite.gameObject.SetActive(enOrbite);
                bool aSurbrillance = ParcelleSurvolee96 >= 0 || ParcelleSelectionnee96 >= 0;
                if (filtreSurbrillance96 != null && filtreSurbrillance96.gameObject.activeSelf != aSurbrillance)
                    filtreSurbrillance96.gameObject.SetActive(aSurbrillance);
            }
            else
            {
                if (filtrePonts != null && !filtrePonts.gameObject.activeSelf)
                    filtrePonts.gameObject.SetActive(true);
                if (filtreDemarcationOrbite != null && filtreDemarcationOrbite.gameObject.activeSelf)
                    filtreDemarcationOrbite.gameObject.SetActive(false);
                if (filtreSurbrillance96 != null && filtreSurbrillance96.gameObject.activeSelf)
                    filtreSurbrillance96.gameObject.SetActive(false);
            }
        }

        public void MettreAJourAtmosphere(Camera cam, float phaseJour, float lumiere)
        {
            AssurerSoleilDirectionnel();

            float angle = phaseJour * Mathf.PI * 2f;
            float sinA = Mathf.Sin(angle); // +1 à midi, -1 à minuit
            float cosA = Mathf.Cos(angle);

            float altCam = (ModeSphere && cam != null)
                ? Mathf.Max(0f, cam.transform.position.magnitude - RayonSphere)
                : 0f;
            float tAlt = Mathf.InverseLerp(75f, 240f, altCam);
            float facteurSol = ModeSphere ? (1f - Mathf.SmoothStep(0f, 1f, tAlt)) : 1f;

            Vector3 upCam = Vector3.up;
            Vector3 dir;
            if (ModeSphere)
            {
                Vector3 posCam = cam != null ? cam.transform.position : Vector3.forward * RayonSphere;
                upCam = posCam.sqrMagnitude > 1e-4f ? posCam.normalized : Vector3.up;
                Vector3 refA = Mathf.Abs(upCam.y) < 0.92f ? Vector3.up : Vector3.forward;
                Vector3 estCam = Vector3.Cross(refA, upCam).normalized;
                Vector3 nordCam = Vector3.Cross(upCam, estCam).normalized;

                // Soleil local le jour, lune haute la nuit (avec garde-fou non nul).
                Vector3 dirLocal = sinA >= -0.05f
                    ? (estCam * (cosA * 0.85f) + upCam * Mathf.Max(0.20f, sinA) + nordCam * 0.34f)
                    : (-estCam * (cosA * 0.68f) + upCam * Mathf.Max(0.30f, -sinA * 0.82f) - nordCam * 0.28f);
                Vector3 dirOrbite = new Vector3(cosA, 0.26f, sinA);
                if (dirLocal.sqrMagnitude < 1e-5f) dirLocal = upCam;
                if (dirOrbite.sqrMagnitude < 1e-5f) dirOrbite = Vector3.forward;

                Vector3 melange = Vector3.Lerp(dirOrbite.normalized, dirLocal.normalized, facteurSol);
                dir = melange.sqrMagnitude > 1e-5f ? melange.normalized : upCam;
            }
            else if (sinA >= -0.05f)
            {
                dir = new Vector3(cosA * 0.85f, Mathf.Max(0.20f, sinA), 0.35f).normalized;
            }
            else
            {
                dir = new Vector3(-cosA * 0.7f, Mathf.Max(0.30f, -sinA * 0.85f), -0.30f).normalized;
            }

            float jour = Mathf.Clamp01((sinA + 0.16f) / 0.82f);
            float crepuscule = Mathf.Exp(-Mathf.Pow(sinA / 0.26f, 2f));

            // Palettes naturalistes calibrées en linéaire HDR pour Tonemapping ACES.
            Color soleilJour = new Color(1.00f, 0.94f, 0.84f);
            Color soleilCrep = new Color(1.00f, 0.56f, 0.30f);
            Color luneNuit = new Color(0.34f, 0.46f, 0.72f);
            Color colSoleilAtmo = Color.Lerp(luneNuit, soleilJour, jour);
            colSoleilAtmo = Color.Lerp(colSoleilAtmo, soleilCrep, crepuscule * 0.72f);
            colSoleilAtmo *= Mathf.Lerp(0.55f, 1.05f, lumiere);

            Color cielJour = new Color(0.42f, 0.56f, 0.72f);
            Color cielCrep = new Color(0.48f, 0.32f, 0.38f);
            Color cielNuit = new Color(0.10f, 0.15f, 0.28f);
            Color colCielAtmo = Color.Lerp(cielNuit, cielJour, jour);
            colCielAtmo = Color.Lerp(colCielAtmo, cielCrep, crepuscule * 0.58f);

            Color solJour = new Color(0.22f, 0.21f, 0.17f);
            Color solNuit = new Color(0.06f, 0.08f, 0.14f);
            Color colSolAtmo = Color.Lerp(solNuit, solJour, jour);

            Color fondJour = new Color(0.46f, 0.64f, 0.82f);
            Color fondCrep = new Color(0.56f, 0.34f, 0.30f);
            Color fondNuit = new Color(0.04f, 0.07f, 0.14f);
            Color colFondAtmo = Color.Lerp(fondNuit, fondJour, jour);
            colFondAtmo = Color.Lerp(colFondAtmo, fondCrep, crepuscule * 0.65f);

            // Ambiance orbitale douce (uniquement en haute altitude en mode sphère).
            Color colSoleilOrbite = new Color(1.02f, 0.96f, 0.86f);
            Color colCielOrbite = new Color(0.36f, 0.44f, 0.56f);
            Color colSolOrbite = new Color(0.18f, 0.22f, 0.30f);
            Color colFondOrbite = new Color(0.015f, 0.025f, 0.060f);

            Color colSoleil = Color.Lerp(colSoleilOrbite, colSoleilAtmo, facteurSol);
            Color colCiel = Color.Lerp(colCielOrbite, colCielAtmo, facteurSol);
            Color colSol = Color.Lerp(colSolOrbite, colSolAtmo, facteurSol);
            Color colFond = Color.Lerp(colFondOrbite, colFondAtmo, facteurSol);

            float densiteBrouillard = ModeSphere
                ? Mathf.Lerp(0.000025f, 0.00058f, facteurSol)
                : 0.00052f;

            Color colCielJourAtmo = Color.Lerp(new Color(0.04f, 0.08f, 0.18f), new Color(0.20f, 0.46f, 0.82f), jour);
            colCielJourAtmo = Color.Lerp(colCielJourAtmo, new Color(0.44f, 0.26f, 0.38f), crepuscule * 0.62f);
            Color colHorizAtmo = Color.Lerp(new Color(0.08f, 0.12f, 0.24f), new Color(0.68f, 0.80f, 0.92f), jour);
            colHorizAtmo = Color.Lerp(colHorizAtmo, new Color(0.98f, 0.58f, 0.34f), crepuscule * 0.78f);

            // Synchronise la DirectionalLight URP pour les ombres cascadées temps réel.
            if (soleilDirectionnel != null)
            {
                Vector3 upRef = Mathf.Abs(Vector3.Dot(dir, upCam)) < 0.98f ? upCam : Vector3.forward;
                if (Mathf.Abs(Vector3.Dot(dir, upRef)) >= 0.98f) upRef = Vector3.right;
                soleilDirectionnel.transform.rotation = Quaternion.LookRotation(-dir, upRef);
                soleilDirectionnel.color = colSoleil;
                float intensiteAtmo = Mathf.Lerp(0.32f, 1.25f, jour) * Mathf.Lerp(0.70f, 1.05f, lumiere);
                soleilDirectionnel.intensity = Mathf.Max(0.25f, Mathf.Lerp(1.05f, intensiteAtmo, facteurSol));
            }

            Shader.SetGlobalVector(IdSoleilDir, new Vector4(dir.x, dir.y, dir.z, 0f));
            Shader.SetGlobalColor(IdSoleilCouleur, colSoleil);
            Shader.SetGlobalColor(IdCielCouleur, colCiel);
            Shader.SetGlobalColor(IdSolCouleur, colSol);
            Shader.SetGlobalColor(IdBrouillardCouleur, colFond);
            Shader.SetGlobalFloat(IdBrouillardDensite, densiteBrouillard);
            Shader.SetGlobalFloat(IdModeSphere, ModeSphere ? 1f : 0f);
            Shader.SetGlobalFloat(IdRayonSphere, RayonSphere);
            Shader.SetGlobalColor(IdCielJourCouleur, colCielJourAtmo);
            Shader.SetGlobalColor(IdHorizonJourCouleur, colHorizAtmo);
            Shader.SetGlobalFloat(IdLumiereJour, Mathf.Clamp01(jour));
            Shader.SetGlobalFloat(IdOmbresForce, forceOmbresQualite * facteurSol);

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

        // -------------------------------------------------------------------
        // Décors 3D procéduraux par biome (étape 8b.2 : arbres, palmiers, rochers)
        // -------------------------------------------------------------------

        private static float HasardDet(ref uint etat)
        {
            etat = etat * 1664525u + 1013904223u;
            return ((etat >> 8) & 0xFFFFFFu) / 16777216f;
        }

        private void ConstruireDecorsIlot(
            Vector3 orig, float l, float h, TerrainIlot terrain, string nom, uint graine, int faceSphere)
        {
            if (FloreInstanciee == null) return;
            uint rng = 0x8B20_1000u ^ (graine * 7919u);
            int groupeId = (int)graine - 1;
            bool estForet = nom.Contains("foret");
            bool estPolaire = nom.Contains("polaire") || nom.Contains("arctique") || nom.Contains("antarctique");
            bool estSavane = nom.Contains("savane");
            bool estOcean = nom.Contains("ocean");
            bool estAride = nom.Contains("aride");

            int grille = estForet
                ? (l >= 300f ? 36 : 25)
                : (estSavane
                    ? (l >= 300f ? 34 : 24)
                    : (l >= 300f ? 30 : 20));
            float pasX = l / grille;
            float pasZ = h / grille;
            int cote = terrain.Resolution + 1;
            bool aFert = terrain.Fertilites != null && terrain.Fertilites.Length == cote * cote;

            for (int iz = 1; iz < grille - 1; iz++)
            {
                for (int ix = 1; ix < grille - 1; ix++)
                {
                    float lx = (ix + 0.14f + 0.72f * HasardDet(ref rng)) * pasX;
                    float lz = (iz + 0.14f + 0.72f * HasardDet(ref rng)) * pasZ;
                    float tirage = HasardDet(ref rng);
                    float echelle = 0.78f + 0.56f * HasardDet(ref rng);
                    float rot = HasardDet(ref rng) * Mathf.PI * 2f;
                    bool varB = HasardDet(ref rng) >= 0.5f;
                    float tirEspece = HasardDet(ref rng);
                    float teinteRand = (HasardDet(ref rng) - 0.5f) * 0.18f;
                    Color teinte = new Color(
                        Mathf.Clamp01(1f + teinteRand),
                        Mathf.Clamp01(1f + teinteRand * 0.7f),
                        Mathf.Clamp01(1f - teinteRand * 0.5f),
                        1f);
                    float u01 = Mathf.Clamp01(lx / Mathf.Max(1f, l));
                    float v01 = Mathf.Clamp01(lz / Mathf.Max(1f, h));

                    float alt = terrain.Hauteur(lx, lz, l, h);

                    // --- POLAIRE SUR L'EAU : BANQUISE FLOTTANTE & ICEBERGS SCULPTÉS ---
                    if (estPolaire && alt < terrain.NiveauEau + 0.10f)
                    {
                        if (tirage < 0.52f)
                        {
                            float altEau = terrain.NiveauEau + 0.06f;
                            TypeDecorInstancie typeEau = tirage < 0.18f ? TypeDecorInstancie.Iceberg : TypeDecorInstancie.Banquise;
                            Vector3 scaleEau = tirage < 0.18f
                                ? new Vector3(0.95f + 0.65f * echelle, 0.85f + 0.85f * echelle, 0.95f + 0.65f * echelle)
                                : new Vector3(1.0f + 0.85f * echelle, 0.9f + 0.6f * echelle, 1.0f + 0.85f * echelle);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altEau, typeEau, rot, scaleEau, Color.white);
                        }
                        continue;
                    }

                    // Garde-fou strict : aucune végétation terrestre ne pousse sous la surface de l'eau.
                    if (alt < terrain.NiveauEau + 0.14f) continue;

                    float hx = terrain.Hauteur(Mathf.Min(l, lx + 3f), lz, l, h) - terrain.Hauteur(Mathf.Max(0f, lx - 3f), lz, l, h);
                    float hz = terrain.Hauteur(lx, Mathf.Min(h, lz + 3f), l, h) - terrain.Hauteur(lx, Mathf.Max(0f, lz - 3f), l, h);
                    float pente = Mathf.Sqrt(hx * hx + hz * hz) / 6f;

                    float fert = 0.5f;
                    if (aFert)
                    {
                        int gx = Mathf.Clamp(Mathf.RoundToInt(u01 * terrain.Resolution), 0, terrain.Resolution);
                        int gz = Mathf.Clamp(Mathf.RoundToInt(v01 * terrain.Resolution), 0, terrain.Resolution);
                        fert = terrain.Fertilites[gz * cote + gx];
                    }

                    float echArbre = echelle * 1.55f;
                    float altBase = alt - 0.18f;
                    string nomVegetation = null;
                    float hauteurVegetation = 0f;
                    float rayonVegetation = 0f;

                    // Roseaux et joncs uniquement sur les berges émergées (hors polaire).
                    if (alt <= terrain.NiveauEau + 1.25f && pente < 0.24f && !estPolaire)
                    {
                        if (tirage < 0.65f)
                        {
                            TypeDecorInstancie typeRos = (!estForet && !estOcean)
                                ? TypeDecorInstancie.RoseauxChauds
                                : TypeDecorInstancie.RoseauxFrais;
                            Vector3 sc = new Vector3(echelle * 1.22f, echelle * (1.05f + 0.25f * (varB ? 1f : 0f)), echelle * 1.22f);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase, typeRos, rot, sc, teinte);
                            nomVegetation = "Roseaux";
                            hauteurVegetation = 2.8f * echelle;
                            rayonVegetation = 1.8f * echelle;
                        }
                    }
                    else if (alt < terrain.NiveauEau + 0.28f)
                    {
                        continue;
                    }
                    else if (alt < terrain.NiveauEau + 0.35f)
                    {
                        if (estPolaire && tirage < 0.55f)
                        {
                            Vector3 sc = Vector3.one * (0.85f + 0.60f * echelle);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase, TypeDecorInstancie.CreteGlace, rot, sc, Color.white);
                        }
                    }
                    else if (pente > 0.28f || alt > terrain.HauteurMax * 0.56f)
                    {
                        if (estPolaire && tirage < 0.55f)
                        {
                            Vector3 sc = new Vector3(0.95f + 0.75f * echelle, 1.0f + 0.90f * echelle, 0.95f + 0.75f * echelle);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase, TypeDecorInstancie.CreteGlace, rot, sc, Color.white);
                        }
                        else if (tirage < 0.36f)
                        {
                            Color cRoc = estAride
                                ? new Color(1.06f, 0.66f, 0.52f)
                                : estPolaire
                                    ? new Color(0.86f, 0.94f, 1.04f)
                                    : estOcean
                                        ? new Color(0.68f, 0.68f, 0.72f)
                                        : estSavane
                                            ? new Color(0.98f, 0.88f, 0.76f)
                                            : new Color(0.82f, 0.84f, 0.79f);
                            cRoc *= (1f + teinteRand * 0.5f);
                            Vector3 sc = new Vector3(0.85f + 0.72f * echelle, 0.75f + 0.68f * echelle, 0.85f + 0.72f * echelle);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                varB ? TypeDecorInstancie.RocherB : TypeDecorInstancie.RocherA, rot, sc, cRoc);
                        }
                    }
                    else if (estSavane)
                    {
                        if (fert > 0.24f && tirage < 0.16f)
                        {
                            if (tirEspece < 0.48f)
                            {
                                float echAc = echArbre * 1.24f;
                                Vector3 scAc = new Vector3(echAc, echAc * (0.94f + 0.14f * (varB ? 1f : 0f)), echAc);
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    varB ? TypeDecorInstancie.AcaciaB : TypeDecorInstancie.AcaciaA, rot, scAc, teinte);
                                nomVegetation = "Grand Acacia";
                                hauteurVegetation = 7.4f * echAc;
                                rayonVegetation = 4.6f * echAc;
                            }
                            else if (tirEspece < 0.74f)
                            {
                                float echBao = echArbre * 1.38f;
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.Baobab, rot, Vector3.one * echBao, teinte);
                                nomVegetation = "Baobab";
                                hauteurVegetation = 7.6f * echBao;
                                rayonVegetation = 4.8f * echBao;
                            }
                            else
                            {
                                float echDr = echArbre * 1.18f;
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.ArbreDragonnier, rot, Vector3.one * echDr, teinte);
                                nomVegetation = "Arbre dragonnier";
                                hauteurVegetation = 6.2f * echDr;
                                rayonVegetation = 4.0f * echDr;
                            }
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                TypeDecorInstancie.HerbeSavaneA, rot + 0.7f, Vector3.one * (echelle * 1.25f), teinte);
                        }
                        else if (tirage < 0.82f)
                        {
                            Vector3 scH = new Vector3(echelle * 1.75f, echelle * (1.28f + 0.30f * (varB ? 1f : 0f)), echelle * 1.75f);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                varB ? TypeDecorInstancie.HerbeSavaneB : TypeDecorInstancie.HerbeSavaneA, rot, scH, teinte);
                            nomVegetation = "Hautes herbes";
                            hauteurVegetation = 2.8f * echelle;
                            rayonVegetation = 3.2f * echelle;
                        }
                        else if (tirage < 0.90f)
                        {
                            Vector3 scT = Vector3.one * (echelle * 1.15f);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                TypeDecorInstancie.Termitiere, rot, scT, teinte);
                        }
                        else if (fert > 0.28f)
                        {
                            if (tirEspece < 0.45f)
                            {
                                Color cFleurSav = new Color(1.08f, 0.96f, 0.68f, 1f) * teinte;
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.BuissonFleuri, rot, Vector3.one * (echelle * 1.12f), cFleurSav);
                                nomVegetation = "Buisson fleuri de savane";
                            }
                            else
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.BuissonSavane, rot, Vector3.one * (echelle * 1.15f), teinte);
                                nomVegetation = "Buisson de savane";
                            }
                            hauteurVegetation = 2.0f * echelle;
                            rayonVegetation = 2.0f * echelle;
                        }
                    }
                    else if (estForet)
                    {
                        float clairiere = Mathf.Sin(lx * 0.042f + 0.6f) * Mathf.Cos(lz * 0.040f - 0.4f);
                        bool zoneDense = clairiere > -0.58f;

                        if (alt <= terrain.NiveauEau + 2.4f && fert > 0.35f && tirage < 0.42f)
                        {
                            float echS = echArbre * 1.18f;
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                TypeDecorInstancie.SaulePleureur, rot, Vector3.one * echS, teinte);
                            nomVegetation = "Saule pleureur";
                            hauteurVegetation = 7.4f * echS;
                            rayonVegetation = 4.6f * echS;
                        }
                        else if (zoneDense && fert > 0.12f && tirage < 0.78f)
                        {
                            float echF = echArbre * 1.24f;
                            TypeDecorInstancie typeArbre;
                            if (tirEspece < 0.30f)
                            {
                                typeArbre = varB ? TypeDecorInstancie.CheneB : TypeDecorInstancie.CheneA;
                                nomVegetation = "Chêne forestier";
                                hauteurVegetation = 7.8f * echF;
                                rayonVegetation = 4.8f * echF;
                            }
                            else if (tirEspece < 0.52f)
                            {
                                typeArbre = varB ? TypeDecorInstancie.SapinB : TypeDecorInstancie.SapinA;
                                echF *= 1.12f;
                                nomVegetation = "Sapin géant";
                                hauteurVegetation = 8.4f * echF;
                                rayonVegetation = 4.6f * echF;
                            }
                            else if (tirEspece < 0.70f)
                            {
                                typeArbre = TypeDecorInstancie.Bouleau;
                                nomVegetation = "Bouleau argenté";
                                hauteurVegetation = 8.0f * echF;
                                rayonVegetation = 3.8f * echF;
                            }
                            else if (tirEspece < 0.86f)
                            {
                                typeArbre = TypeDecorInstancie.ErableAutomne;
                                nomVegetation = "Érable d'automne";
                                hauteurVegetation = 7.6f * echF;
                                rayonVegetation = 4.6f * echF;
                            }
                            else
                            {
                                typeArbre = TypeDecorInstancie.Cypres;
                                echF *= 1.14f;
                                nomVegetation = "Cyprès élancé";
                                hauteurVegetation = 9.0f * echF;
                                rayonVegetation = 3.0f * echF;
                            }

                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                typeArbre, rot, Vector3.one * echF, teinte);

                            if (tirage > 0.42f)
                            {
                                float lx2 = Mathf.Clamp(lx + Mathf.Cos(rot + 2.3f) * (3.5f * echelle), 1f, l - 1f);
                                float lz2 = Mathf.Clamp(lz + Mathf.Sin(rot + 2.3f) * (3.5f * echelle), 1f, h - 1f);
                                float alt2 = terrain.Hauteur(lx2, lz2, l, h);
                                if (alt2 >= terrain.NiveauEau + 0.28f)
                                {
                                    TypeDecorInstancie compagnon;
                                    if (tirEspece < 0.30f) compagnon = TypeDecorInstancie.Bouleau;
                                    else if (tirEspece < 0.52f) compagnon = TypeDecorInstancie.Cypres;
                                    else if (tirEspece < 0.70f) compagnon = TypeDecorInstancie.ErableAutomne;
                                    else compagnon = varB ? TypeDecorInstancie.CheneA : TypeDecorInstancie.SapinB;
                                    AjouterDecorInstancie(groupeId, faceSphere, orig, lx2, lz2,
                                        Mathf.Clamp01(lx2 / l), Mathf.Clamp01(lz2 / h), alt2 - 0.18f,
                                        compagnon, rot + 2.1f, Vector3.one * (echF * 0.78f), teinte);
                                }
                            }
                        }
                        else if (tirage < 0.92f)
                        {
                            if (tirEspece < 0.42f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    varB ? TypeDecorInstancie.FougereB : TypeDecorInstancie.FougereA, rot, Vector3.one * (echelle * 1.20f), teinte);
                                nomVegetation = "Fougères de sous-bois";
                                hauteurVegetation = 2.0f * echelle;
                                rayonVegetation = 2.4f * echelle;
                            }
                            else if (tirEspece < 0.62f)
                            {
                                float echFg = echArbre * 0.88f;
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.FougereGeante, rot, Vector3.one * echFg, teinte);
                                nomVegetation = "Fougère géante";
                                hauteurVegetation = 5.4f * echFg;
                                rayonVegetation = 3.8f * echFg;
                            }
                            else if (tirEspece < 0.82f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.BuissonForet, rot, Vector3.one * (echelle * 1.25f), teinte);
                                nomVegetation = "Sous-bois fleuri";
                                hauteurVegetation = 2.0f * echelle;
                                rayonVegetation = 2.4f * echelle;
                            }
                            else
                            {
                                Color cFleurFor = new Color(1.06f, 0.90f, 0.92f, 1f) * teinte;
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.BuissonFleuri, rot, Vector3.one * (echelle * 1.22f), cFleurFor);
                                nomVegetation = "Arbuste en fleurs";
                                hauteurVegetation = 2.2f * echelle;
                                rayonVegetation = 2.4f * echelle;
                            }
                        }
                    }
                    else if (estPolaire)
                    {
                        if (tirage < 0.26f)
                        {
                            Vector3 sc = new Vector3(0.95f + 0.7f * echelle, 0.9f + 0.85f * echelle, 0.95f + 0.7f * echelle);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase, TypeDecorInstancie.CreteGlace, rot, sc, Color.white);
                        }
                        else if (fert > 0.16f && alt < terrain.HauteurMax * 0.46f && tirage < 0.62f)
                        {
                            if (tirEspece < 0.60f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.SapinEnneige, rot, Vector3.one * (echArbre * 1.06f), teinte);
                                nomVegetation = "Sapin enneigé";
                                hauteurVegetation = 7.8f * echArbre;
                                rayonVegetation = 4.0f * echArbre;
                            }
                            else
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.PinTordu, rot, Vector3.one * (echArbre * 1.02f), teinte);
                                nomVegetation = "Pin boréal tordu";
                                hauteurVegetation = 6.4f * echArbre;
                                rayonVegetation = 3.8f * echArbre;
                            }
                        }
                        else if (fert > 0.20f && tirage < 0.70f)
                        {
                            Color cToundra = new Color(1.04f, 0.68f, 0.44f, 1f) * teinte;
                            Vector3 scT = new Vector3(echelle * 1.15f, echelle * 0.72f, echelle * 1.15f);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                TypeDecorInstancie.BuissonFleuri, rot, scT, cToundra);
                            nomVegetation = "Buisson de toundra";
                            hauteurVegetation = 1.4f * echelle;
                            rayonVegetation = 1.8f * echelle;
                        }
                        else if (tirage < 0.80f)
                        {
                            Vector3 sc = new Vector3(0.75f + 0.6f * echelle, 0.95f + 0.6f * echelle, 0.75f + 0.6f * echelle);
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase + 0.12f, TypeDecorInstancie.Banquise, rot, sc, Color.white);
                        }
                    }
                    else if (estOcean)
                    {
                        if (fert > 0.24f && tirage < 0.60f)
                        {
                            if (tirEspece < 0.55f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    varB ? TypeDecorInstancie.PalmierB : TypeDecorInstancie.PalmierA, rot, Vector3.one * (echArbre * 1.04f), teinte);
                                nomVegetation = "Palmier";
                                hauteurVegetation = 6.0f * echArbre;
                                rayonVegetation = 4.6f * echArbre;
                            }
                            else if (tirEspece < 0.80f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.BanyanExotique, rot, Vector3.one * (echArbre * 1.12f), teinte);
                                nomVegetation = "Banyan exotique";
                                hauteurVegetation = 6.8f * echArbre;
                                rayonVegetation = 5.2f * echArbre;
                            }
                            else
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.FougereGeante, rot, Vector3.one * (echArbre * 0.94f), teinte);
                                nomVegetation = "Fougère géante";
                                hauteurVegetation = 5.4f * echArbre;
                                rayonVegetation = 3.8f * echArbre;
                            }
                        }
                        else if (fert > 0.24f && tirage < 0.80f)
                        {
                            if (tirEspece < 0.5f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.BuissonTropical, rot, Vector3.one * (echelle * 1.22f), teinte);
                                nomVegetation = "Hibiscus tropical";
                            }
                            else
                            {
                                Color cFleurTr = new Color(1.14f, 0.86f, 0.78f, 1f) * teinte;
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.BuissonFleuri, rot, Vector3.one * (echelle * 1.26f), cFleurTr);
                                nomVegetation = "Buisson tropical fleuri";
                            }
                            hauteurVegetation = 2.0f * echelle;
                            rayonVegetation = 2.0f * echelle;
                        }
                    }
                    else // aride
                    {
                        if (fert > 0.40f && tirage < 0.64f)
                        {
                            if (tirEspece < 0.65f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    varB ? TypeDecorInstancie.PalmierB : TypeDecorInstancie.PalmierA, rot, Vector3.one * echArbre, teinte);
                                nomVegetation = "Palmier d'oasis";
                                hauteurVegetation = 5.8f * echArbre;
                                rayonVegetation = 4.5f * echArbre;
                            }
                            else
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.ArbreDragonnier, rot, Vector3.one * (echArbre * 1.08f), teinte);
                                nomVegetation = "Dragonnier d'oasis";
                                hauteurVegetation = 6.0f * echArbre;
                                rayonVegetation = 4.0f * echArbre;
                            }
                        }
                        else if (fert <= 0.36f && tirage < 0.32f)
                        {
                            if (tirEspece < 0.35f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.Cactus, rot, Vector3.one * (echArbre * 1.02f), teinte);
                                nomVegetation = "Cactus";
                                hauteurVegetation = 5.0f * echArbre;
                                rayonVegetation = 1.6f * echArbre;
                            }
                            else if (tirEspece < 0.60f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.CactusCierge, rot, Vector3.one * (echArbre * 1.04f), teinte);
                                nomVegetation = "Cactus cierge";
                                hauteurVegetation = 5.2f * echArbre;
                                rayonVegetation = 2.0f * echArbre;
                            }
                            else if (tirEspece < 0.85f)
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.Yucca, rot, Vector3.one * (echArbre * 1.06f), teinte);
                                nomVegetation = "Yucca du désert";
                                hauteurVegetation = 4.8f * echArbre;
                                rayonVegetation = 2.8f * echArbre;
                            }
                            else
                            {
                                AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                    TypeDecorInstancie.ArbreDragonnier, rot, Vector3.one * (echArbre * 0.96f), teinte);
                                nomVegetation = "Dragonnier aride";
                                hauteurVegetation = 5.6f * echArbre;
                                rayonVegetation = 3.8f * echArbre;
                            }
                        }
                        else if (fert > 0.32f && tirage < 0.76f)
                        {
                            Color cSauge = new Color(0.88f, 0.96f, 0.80f, 1f) * teinte;
                            AjouterDecorInstancie(groupeId, faceSphere, orig, lx, lz, u01, v01, altBase,
                                TypeDecorInstancie.BuissonAride, rot, Vector3.one * (echelle * 0.95f), cSauge);
                            nomVegetation = "Épineux d'oasis";
                            hauteurVegetation = 1.5f * echelle;
                            rayonVegetation = 1.7f * echelle;
                        }
                    }

                    if (nomVegetation != null)
                    {
                        Vector3 ancre;
                        Vector3 haut;
                        if (faceSphere >= 0)
                        {
                            ConvertirVersMonde3D(faceSphere, lx, lz, altBase, out ancre, out _, out _, out haut);
                        }
                        else
                        {
                            ancre = new Vector3(orig.x + lx, altBase, orig.z + lz);
                            haut = Vector3.up;
                        }
                        vegetations.Add(new InfoVegetation3D
                        {
                            RangIlot = groupeId,
                            Nom = nomVegetation,
                            Biome = nom,
                            X = lx,
                            Y = lz,
                            Altitude = alt,
                            Fertilite = fert,
                            PositionMonde = ancre,
                            CentreSelection = ancre + haut * (hauteurVegetation * 0.5f),
                            RayonSelection = rayonVegetation,
                        });
                    }
                }
            }
        }

        private void ConstruireFloreParcelleAdjacente96(in InfoParcelle96 p)
        {
            if (FloreInstanciee == null || p.EstOcean) return;
            uint rng = 0x96B0_3000u ^ (uint)((p.Id + 1) * 6151);
            int groupeId = 100 + p.Id;
            const int grille = 11;

            for (int iz = 1; iz < grille; iz++)
            {
                for (int ix = 1; ix < grille; ix++)
                {
                    float u01 = Mathf.Clamp01((ix + 0.15f + 0.70f * HasardDet(ref rng)) / (grille + 1f));
                    float v01 = Mathf.Clamp01((iz + 0.15f + 0.70f * HasardDet(ref rng)) / (grille + 1f));
                    float alt = EvaluerAltitudeParcelleVerrouillee96(in p, u01, v01);
                    if (alt <= 0.5f) continue;

                    float tir = HasardDet(ref rng);
                    float echelle = 0.85f + 0.65f * HasardDet(ref rng);
                    float rot = HasardDet(ref rng) * Mathf.PI * 2f;
                    bool varB = HasardDet(ref rng) >= 0.5f;
                    float tv = (HasardDet(ref rng) - 0.5f) * 0.14f;
                    Color teinte = new Color(Mathf.Clamp01(0.96f + tv), Mathf.Clamp01(0.96f + tv * 0.7f), Mathf.Clamp01(0.94f - tv * 0.4f), 1f);

                    TypeDecorInstancie type;
                    if (tir < 0.16f)
                    {
                        type = p.Biome == BiomeParcelle.Polaire
                            ? TypeDecorInstancie.CreteGlace
                            : (varB ? TypeDecorInstancie.RocherB : TypeDecorInstancie.RocherA);
                        if (p.Biome == BiomeParcelle.Aride) teinte = new Color(1.04f, 0.70f, 0.54f, 1f);
                        else if (p.Biome == BiomeParcelle.Polaire) teinte = Color.white;
                    }
                    else
                    {
                        switch (p.Biome)
                        {
                            case BiomeParcelle.Savane:
                                if (tir < 0.30f) type = varB ? TypeDecorInstancie.AcaciaB : TypeDecorInstancie.AcaciaA;
                                else if (tir < 0.40f) type = TypeDecorInstancie.Baobab;
                                else if (tir < 0.48f) type = TypeDecorInstancie.ArbreDragonnier;
                                else if (tir < 0.56f) { type = TypeDecorInstancie.BuissonFleuri; teinte *= new Color(1.08f, 0.96f, 0.68f, 1f); }
                                else type = varB ? TypeDecorInstancie.HerbeSavaneB : TypeDecorInstancie.HerbeSavaneA;
                                break;
                            case BiomeParcelle.Foret:
                                if (tir < 0.34f) type = varB ? TypeDecorInstancie.CheneB : TypeDecorInstancie.CheneA;
                                else if (tir < 0.50f) type = TypeDecorInstancie.Bouleau;
                                else if (tir < 0.64f) type = TypeDecorInstancie.ErableAutomne;
                                else if (tir < 0.80f) type = varB ? TypeDecorInstancie.SapinB : TypeDecorInstancie.SapinA;
                                else if (tir < 0.90f) type = TypeDecorInstancie.Cypres;
                                else type = TypeDecorInstancie.FougereGeante;
                                break;
                            case BiomeParcelle.Aride:
                                if (tir < 0.28f) type = TypeDecorInstancie.Cactus;
                                else if (tir < 0.46f) type = TypeDecorInstancie.CactusCierge;
                                else if (tir < 0.64f) type = TypeDecorInstancie.Yucca;
                                else if (tir < 0.78f) type = TypeDecorInstancie.ArbreDragonnier;
                                else type = TypeDecorInstancie.BuissonAride;
                                break;
                            case BiomeParcelle.Polaire:
                                if (tir < 0.44f) type = TypeDecorInstancie.SapinEnneige;
                                else if (tir < 0.68f) type = TypeDecorInstancie.PinTordu;
                                else if (tir < 0.80f) { type = TypeDecorInstancie.BuissonFleuri; teinte *= new Color(1.04f, 0.68f, 0.44f, 1f); }
                                else type = TypeDecorInstancie.Banquise;
                                break;
                            default:
                                type = TypeDecorInstancie.BuissonSavane;
                                break;
                        }
                    }

                    ConvertirParcelle96VersMonde3D(p.Id, u01, v01, alt - 0.22f, out Vector3 posSph, out _, out Vector3 nordSph, out Vector3 hautSph);
                    Quaternion qBase = Quaternion.LookRotation(nordSph, hautSph);
                    Quaternion qRot = qBase * Quaternion.AngleAxis(rot * Mathf.Rad2Deg, Vector3.up);
                    float scMul = (type == TypeDecorInstancie.HerbeSavaneA || type == TypeDecorInstancie.HerbeSavaneB) ? 1.85f : 1.38f;
                    Matrix4x4 mat = Matrix4x4.TRS(posSph, qRot, Vector3.one * (echelle * scMul));
                    FloreInstanciee.AjouterInstance(groupeId, u01, v01, type, mat, teinte);
                }
            }
        }

        private void AjouterDecorInstancie(
            int groupeId, int faceSphere, Vector3 orig, float lx, float lz, float u01, float v01, float alt,
            TypeDecorInstancie type, float rotRad, Vector3 echelle, Color teinte)
        {
            Vector3 pos;
            Quaternion qRot;
            if (faceSphere >= 0)
            {
                ConvertirVersMonde3D(faceSphere, lx, lz, alt, out pos, out _, out Vector3 nordSph, out Vector3 hautSph);
                qRot = Quaternion.LookRotation(nordSph, hautSph) * Quaternion.AngleAxis(rotRad * Mathf.Rad2Deg, Vector3.up);
            }
            else
            {
                pos = new Vector3(orig.x + lx, alt, orig.z + lz);
                qRot = Quaternion.AngleAxis(rotRad * Mathf.Rad2Deg, Vector3.up);
            }
            FloreInstanciee.AjouterInstance(groupeId, u01, v01, type, Matrix4x4.TRS(pos, qRot, echelle), teinte);
        }
    }
}
