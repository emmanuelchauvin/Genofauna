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
        public Light soleilDirectionnel;

        private float forceOmbresQualite = 0.90f;

        public float LargeurIlot { get; private set; } = 400f;
        public float HauteurIlot { get; private set; } = 400f;
        public float EcartIlots { get; private set; } = 32f;
        public bool ModeSphere { get; private set; }
        public bool ModePlanete96 { get; private set; }
        public float RayonSphere { get; private set; } = 255f;
        public InfoParcelle96[] Parcelles96 { get; private set; }
        public int ParcelleSelectionnee96 { get; private set; } = -1;
        private float[] largeursIlots = System.Array.Empty<float>();
        private float[] hauteursIlots = System.Array.Empty<float>();

        private MeshFilter filtreTerrain;
        private MeshFilter filtreEau;
        private MeshFilter filtrePonts;
        private MeshFilter filtreDecors;
        private Mesh maillageTerrain;
        private Mesh maillageEau;
        private Mesh maillagePonts;
        private Mesh maillageDecors;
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

        private void EnsureMeshes()
        {
            if (packTextures == null)
            {
                packTextures = GenerateurTexturesTerrain.ConstruirePack();
                AppliquerTexturesGlobales(packTextures);
            }
            if (filtreTerrain == null)
            {
                filtreTerrain = CreerEnfantMaillage("ReliefContinent", materiauTerrain, out maillageTerrain);
                filtreEau = CreerEnfantMaillage("EauContinent", materiauEau, out maillageEau);
                filtrePonts = CreerEnfantMaillage("PontsEtPassages", materiauTerrain, out maillagePonts);
                filtreDecors = CreerEnfantMaillage("DecorsContinent", materiauTerrain, out maillageDecors);
                filtreDecors.gameObject.SetActive(afficherDecors);
            }
            AssurerSoleilDirectionnel();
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
        }

        public bool AfficherDecors
        {
            get => afficherDecors;
            set
            {
                afficherDecors = value;
                if (filtreDecors != null) filtreDecors.gameObject.SetActive(value);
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
                float altVer = Mathf.Max(0f, CartePlanete96.AltitudeParcelleVerrouillee(in p, lu, lv));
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
            if (ModePlanete96) ConstruireQuadrillagePlanete96();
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
            if (maillageTerrain != null) maillageTerrain.Clear();
            if (maillageEau != null) maillageEau.Clear();
            if (maillagePonts != null) maillagePonts.Clear();
            if (maillageDecors != null) maillageDecors.Clear();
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

            var decSom = new List<Vector3>(ModeSphere ? 49152 : 32768);
            var decNor = new List<Vector3>(ModeSphere ? 49152 : 32768);
            var decCol = new List<Color>(ModeSphere ? 49152 : 32768);
            var decUv = new List<Vector2>(ModeSphere ? 49152 : 32768);
            var decIdx = new List<int>(ModeSphere ? 98304 : 65536);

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
                // 1. Océan sphérique global sur les 6 faces.
                for (int f = 0; f < 6; f++)
                {
                    Color cEau = (f == 4 || f == 5)
                        ? new Color(0.32f, 0.56f, 0.78f, 0.90f)
                        : new Color(0.10f, 0.36f, 0.66f, 0.90f);
                    AjouterEauFaceSphere(eauSom, eauCol, eauIdx, f, 0.0f, cEau, 24);
                }

                // 2. Les 4 îlots actifs (simulés localement en haute résolution 64×64 + décors 3D).
                for (int r = 0; r < archipel.NombreIlots && r < stats.Length; r++)
                {
                    TerrainIlot t = archipel.TerrainsParIlot[r];
                    float l = stats[r].Largeur;
                    float h = stats[r].Hauteur;
                    string nom = archipel.NomsIlots[r].ToLowerInvariant();
                    ConstruireFaceSphere(som, nor, col, uv, idx, r, l, h, t, nom, stats[r].CoutFroidNord);
                    if (t != null && t.Actif)
                    {
                        ConstruireDecorsIlot(decSom, decNor, decCol, decUv, decIdx, Vector3.zero, l, h, t, nom, (uint)(r + 1), r);
                    }
                }

                // 3. Les 92 parcelles verrouillées (basse résolution 8×8, 0 % CPU simulation).
                for (int id = 0; id < Parcelles96.Length; id++)
                {
                    if (Parcelles96[id].RangIlotActif >= 0) continue;
                    ConstruireParcelleVerrouillee96(som, nor, col, uv, idx, in Parcelles96[id]);
                }

                ConstruireQuadrillagePlanete96();
            }
            else for (int r = 0; r < archipel.NombreIlots && r < stats.Length; r++)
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
                    }
                    if (t != null && t.Actif)
                    {
                        ConstruireDecorsIlot(decSom, decNor, decCol, decUv, decIdx, orig, l, h, t, nom, (uint)(r + 1), r);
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
                    // Décors 3D procéduraux par biome (arbres, acacias, sapins, palmiers, cactus et rochers).
                    if (t != null && t.Actif)
                    {
                        ConstruireDecorsIlot(decSom, decNor, decCol, decUv, decIdx, orig, l, h, t, nom, (uint)(r + 1), -1);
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

            // Conserve uv.y = 0.0f (roche PBR 512×512) sur les affleurements rocheux et
            // 0.50f (feuillage subsurface) sur les arbres.
            maillageDecors.Clear();
            maillageDecors.SetVertices(decSom);
            maillageDecors.SetNormals(decNor);
            maillageDecors.SetColors(decCol);
            maillageDecors.SetUVs(0, decUv);
            maillageDecors.SetTriangles(decIdx, 0, true);
            maillageDecors.RecalculateBounds();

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

                    som.Add(pos);
                    nor.Add(n);
                    col.Add(c);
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

        private void ConstruireParcelleVerrouillee96(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            in InfoParcelle96 p)
        {
            const int res = 8;
            const int cote = res + 1;
            var grilleH = new float[cote * cote];
            for (int iz = 0; iz < cote; iz++)
            {
                float v01 = (float)iz / res;
                for (int ix = 0; ix < cote; ix++)
                {
                    float u01 = (float)ix / res;
                    grilleH[iz * cote + ix] = CartePlanete96.AltitudeParcelleVerrouillee(in p, u01, v01);
                }
            }

            float pasMonde = LargeurIlot / res;
            Color teinteVoile = p.AdjacenteActif
                ? new Color(0.24f, 0.36f, 0.44f)
                : new Color(0.22f, 0.27f, 0.34f);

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

                    Color baseCol = CouleurParcelleVerrouillee(p.Biome, alt);
                    // Voile doux « territoire verrouillé / non simulé » pour faire ressortir le domaine actif.
                    Color c = p.EstOcean ? baseCol : Color.Lerp(baseCol, teinteVoile, p.AdjacenteActif ? 0.34f : 0.48f);

                    som.Add(pos);
                    nor.Add(n);
                    col.Add(c);
                    uv.Add(new Vector2(0f, 0.25f));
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

        private static Color CouleurParcelleVerrouillee(BiomeParcelle biome, float alt)
        {
            if (alt < 0f)
                return Color.Lerp(new Color(0.14f, 0.30f, 0.44f), new Color(0.05f, 0.12f, 0.24f), Mathf.Clamp01(-alt / 5.5f));
            float tAlt = Mathf.Clamp01(alt / 18f);
            switch (biome)
            {
                case BiomeParcelle.Savane:
                    return Color.Lerp(new Color(0.56f, 0.50f, 0.28f), new Color(0.46f, 0.38f, 0.24f), tAlt);
                case BiomeParcelle.Foret:
                    return Color.Lerp(new Color(0.20f, 0.44f, 0.22f), new Color(0.26f, 0.34f, 0.25f), tAlt);
                case BiomeParcelle.Aride:
                    return Color.Lerp(new Color(0.68f, 0.44f, 0.24f), new Color(0.48f, 0.26f, 0.16f), tAlt);
                case BiomeParcelle.Polaire:
                    return Color.Lerp(new Color(0.58f, 0.68f, 0.78f), new Color(0.90f, 0.94f, 0.98f), tAlt);
                case BiomeParcelle.Archipel:
                    return alt < 2.2f
                        ? new Color(0.76f, 0.68f, 0.46f)
                        : Color.Lerp(new Color(0.20f, 0.52f, 0.26f), new Color(0.30f, 0.28f, 0.30f), tAlt);
                default:
                    return new Color(0.10f, 0.24f, 0.42f);
            }
        }

        private void ConstruireQuadrillagePlanete96()
        {
            EnsureMeshes();
            pSom.Clear(); pNor.Clear(); pCol.Clear(); pUv.Clear(); pIdx.Clear();
            if (!ModePlanete96 || Parcelles96 == null)
            {
                maillagePonts.Clear();
                return;
            }

            // 1. Quadrillage subtil de toutes les 96 parcelles sur les 6 faces.
            Color cGrille = new Color(0.48f, 0.60f, 0.72f);
            float pas = 2f / CartePlanete96.GrilleParFace;
            for (int face = 0; face < 6; face++)
            {
                for (int g = 0; g <= CartePlanete96.GrilleParFace; g++)
                {
                    float coord = -1f + g * pas;
                    AjouterRubanCube(face, coord, -1f, coord, 1f, 3.0f, 1.8f, cGrille, 0.15f, 20);
                    AjouterRubanCube(face, -1f, coord, 1f, coord, 3.0f, 1.8f, cGrille, 0.15f, 20);
                }
            }

            // 2. Cadre lumineux émeraude autour du domaine actif 2×2 (Face 0, u ∈ [-0.5, 0.5], v ∈ [-0.5, 0.5]).
            Color cActif = new Color(0.20f, 0.96f, 0.78f);
            AjouterRubanCube(0, -0.5f, -0.5f, 0.5f, -0.5f, 3.6f, 3.8f, cActif, 0.85f, 16);
            AjouterRubanCube(0, -0.5f, 0.5f, 0.5f, 0.5f, 3.6f, 3.8f, cActif, 0.85f, 16);
            AjouterRubanCube(0, -0.5f, -0.5f, -0.5f, 0.5f, 3.6f, 3.8f, cActif, 0.85f, 16);
            AjouterRubanCube(0, 0.5f, -0.5f, 0.5f, 0.5f, 3.6f, 3.8f, cActif, 0.85f, 16);

            // 3. Cadre doré si une parcelle verrouillée est sélectionnée.
            if (ParcelleSelectionnee96 >= 0 && ParcelleSelectionnee96 < Parcelles96.Length)
            {
                InfoParcelle96 ps = Parcelles96[ParcelleSelectionnee96];
                float u0 = -1f + ps.Gx * pas;
                float u1 = u0 + pas;
                float v0 = -1f + ps.Gy * pas;
                float v1 = v0 + pas;
                Color cSel = new Color(1.0f, 0.86f, 0.24f);
                AjouterRubanCube(ps.Face, u0, v0, u1, v0, 4.4f, 4.2f, cSel, 0.95f, 10);
                AjouterRubanCube(ps.Face, u0, v1, u1, v1, 4.4f, 4.2f, cSel, 0.95f, 10);
                AjouterRubanCube(ps.Face, u0, v0, u0, v1, 4.4f, 4.2f, cSel, 0.95f, 10);
                AjouterRubanCube(ps.Face, u1, v0, u1, v1, 4.4f, 4.2f, cSel, 0.95f, 10);
            }

            maillagePonts.Clear();
            maillagePonts.SetVertices(pSom);
            maillagePonts.SetNormals(pNor);
            maillagePonts.SetColors(pCol);
            maillagePonts.SetUVs(0, pUv);
            maillagePonts.SetTriangles(pIdx, 0, true);
            maillagePonts.RecalculateBounds();
        }

        private void AjouterRubanCube(
            int face, float u0, float v0, float u1, float v1,
            float altitude, float demiLargeur, Color c, float emissif, int segs)
        {
            Vector2 uvE = new Vector2(emissif, 0f);
            int baseIdx = pSom.Count;
            for (int i = 0; i <= segs; i++)
            {
                float t = (float)i / segs;
                float u = Mathf.Lerp(u0, u1, t);
                float v = Mathf.Lerp(v0, v1, t);
                ConvertirCubeVersMonde3D(face, u, v, altitude, out Vector3 pos, out Vector3 est, out Vector3 nord, out Vector3 haut);
                Vector3 tang = (est * (u1 - u0) + nord * (v1 - v0));
                if (tang.sqrMagnitude < 1e-6f) tang = est;
                tang.Normalize();
                Vector3 perp = Vector3.Cross(haut, tang).normalized * demiLargeur;

                pSom.Add(pos - perp); pNor.Add(haut); pCol.Add(c); pUv.Add(uvE);
                pSom.Add(pos + perp); pNor.Add(haut); pCol.Add(c); pUv.Add(uvE);
            }
            for (int i = 0; i < segs; i++)
            {
                int k = baseIdx + i * 2;
                pIdx.Add(k); pIdx.Add(k + 1); pIdx.Add(k + 3);
                pIdx.Add(k); pIdx.Add(k + 3); pIdx.Add(k + 2);
                // Double face pour garantir la visibilité quel que soit le sens du ruban.
                pIdx.Add(k); pIdx.Add(k + 3); pIdx.Add(k + 1);
                pIdx.Add(k); pIdx.Add(k + 2); pIdx.Add(k + 3);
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
            else if (nom.Contains("polaire") || nom.Contains("arctique") || nom.Contains("antarctique"))
            {
                plaineSeche = new Color(0.86f, 0.92f, 0.97f);   // manteau neigeux lumineux
                prairieFertile = new Color(0.56f, 0.76f, 0.82f); // toundra givrée / glace bleutée
                colline = new Color(0.74f, 0.88f, 0.98f);       // glacier bleu-cyan
                roche = new Color(0.36f, 0.46f, 0.58f);         // schiste glacé
                sommet = new Color(0.95f, 0.98f, 1.00f);        // névé éclatant
            }
            else if (nom.Contains("ocean"))
            {
                plaineSeche = new Color(0.76f, 0.68f, 0.46f);   // sable doré corallien
                prairieFertile = new Color(0.18f, 0.58f, 0.28f); // jungle insulaire
                colline = new Color(0.36f, 0.44f, 0.26f);
                roche = new Color(0.26f, 0.25f, 0.27f);          // basalte volcanique
                sommet = new Color(0.42f, 0.38f, 0.36f);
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
            if (nom.Contains("ocean") && auDessus < 2.2f)
            {
                // Plages de sable doré le long des côtes et atolls de la face océanique.
                float plage = 1f - Mathf.SmoothStep(0.4f, 2.2f, auDessus);
                baseSol = Color.Lerp(baseSol, new Color(0.82f, 0.74f, 0.50f), plage * 0.85f);
            }
            Color c = Color.Lerp(baseSol, colline, Mathf.SmoothStep(0.12f, 0.55f, ratioAlt) * (1f - tFert * 0.5f));

            // Falaises rocheuses sur pentes raides (signale les zones impraticables).
            c = Color.Lerp(c, roche, Mathf.SmoothStep(0.15f, 0.72f, pente));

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
        /// Planète 96 : le quadrillage des parcelles et le cadre de sélection sont des
        /// repères de vue orbitale. Près du sol, ils formeraient de larges « routes »
        /// flottantes qui coupent le relief : on les masque sous ~90 u d'altitude.
        /// À appeler à chaque image (fonctionne aussi en pause).
        /// </summary>
        public void MettreAJourVisibiliteQuadrillage(Camera cam)
        {
            if (filtrePonts == null) return;
            bool visible = true;
            if (ModePlanete96 && cam != null)
                visible = cam.transform.position.magnitude - RayonSphere > 90f;
            if (filtrePonts.gameObject.activeSelf != visible)
                filtrePonts.gameObject.SetActive(visible);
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
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 orig, float l, float h, TerrainIlot terrain, string nom, uint graine, int faceSphere)
        {
            uint rng = 0x8B20_1000u ^ (graine * 7919u);
            bool estForet = nom.Contains("foret");
            bool estPolaire = nom.Contains("polaire") || nom.Contains("arctique") || nom.Contains("antarctique");
            bool estSavane = nom.Contains("savane");
            bool estOcean = nom.Contains("ocean");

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

                    float alt = terrain.Hauteur(lx, lz, l, h);

                    // --- POLAIRE SUR L'EAU : BANQUISE FLOTTANTE & ICEBERGS SCULPTÉS ---
                    if (estPolaire && alt < terrain.NiveauEau + 0.10f)
                    {
                        if (tirage < 0.52f)
                        {
                            int debutEau = som.Count;
                            float altEau = terrain.NiveauEau + 0.06f;
                            Vector3 posEau = faceSphere >= 0 ? Vector3.zero : new Vector3(orig.x + lx, altEau, orig.z + lz);
                            if (tirage < 0.18f)
                                AjouterIceberg(som, nor, col, uv, idx, posEau, (2.6f + 3.2f * echelle), (2.4f + 3.8f * echelle), rot);
                            else
                                AjouterBanquise(som, nor, col, uv, idx, posEau, (2.8f + 3.4f * echelle), 0.42f + 0.32f * echelle, rot);
                            for (int k = debutEau; k < uv.Count; k++)
                                uv[k] = new Vector2(0.06f, 1.0f); // matière glace brillante
                            if (faceSphere >= 0 && som.Count > debutEau)
                            {
                                ConvertirVersMonde3D(faceSphere, lx, lz, altEau, out Vector3 posSph, out _, out Vector3 nordSph, out Vector3 hautSph);
                                Quaternion q = Quaternion.LookRotation(nordSph, hautSph);
                                for (int k = debutEau; k < som.Count; k++)
                                {
                                    som[k] = posSph + q * som[k];
                                    nor[k] = (q * nor[k]).normalized;
                                }
                            }
                        }
                        continue;
                    }

                    // Garde-fou strict : aucune végétation terrestre ne pousse sous la surface de l'eau.
                    if (alt < terrain.NiveauEau + 0.14f) continue;

                    // Pente locale estimée.
                    float hx = terrain.Hauteur(Mathf.Min(l, lx + 3f), lz, l, h) - terrain.Hauteur(Mathf.Max(0f, lx - 3f), lz, l, h);
                    float hz = terrain.Hauteur(lx, Mathf.Min(h, lz + 3f), l, h) - terrain.Hauteur(lx, Mathf.Max(0f, lz - 3f), l, h);
                    float pente = Mathf.Sqrt(hx * hx + hz * hz) / 6f;

                    float fert = 0.5f;
                    if (aFert)
                    {
                        int gx = Mathf.Clamp(Mathf.RoundToInt(lx / l * terrain.Resolution), 0, terrain.Resolution);
                        int gz = Mathf.Clamp(Mathf.RoundToInt(lz / h * terrain.Resolution), 0, terrain.Resolution);
                        fert = terrain.Fertilites[gz * cote + gx];
                    }

                    int debutSom = som.Count;
                    Vector3 pos = faceSphere >= 0 ? Vector3.zero : new Vector3(orig.x + lx, alt - 0.18f, orig.z + lz);
                    float echArbre = echelle * 1.62f;
                    float matTag = 0.50f; // 0.0 roche PBR, 0.50 végétation (vent), 1.0 glace cristalline
                    string nomVegetation = null;
                    float hauteurVegetation = 0f;
                    float rayonVegetation = 0f;

                    // Roseaux et joncs uniquement sur les berges émergées (hors polaire).
                    if (alt <= terrain.NiveauEau + 1.25f && pente < 0.24f && !estPolaire)
                    {
                        if (tirage < 0.65f)
                        {
                            AjouterRoseauxBerge(som, nor, col, uv, idx, pos, echelle * 1.25f, rot, !estForet && !estOcean);
                            nomVegetation = "Roseaux";
                            hauteurVegetation = 2.8f * echelle;
                            rayonVegetation = 1.8f * echelle;
                        }
                    }
                    else if (alt < terrain.NiveauEau + 0.28f)
                    {
                        // Bande très basse de rivage : rien de terrestre ne traverse la surface de l'eau.
                        continue;
                    }
                    else if (alt < terrain.NiveauEau + 0.35f)
                    {
                        // Bord de glace cristalline le long des berges polaires.
                        if (estPolaire && tirage < 0.55f)
                        {
                            AjouterCreteGlace(som, nor, col, uv, idx, pos, 1.8f + 1.6f * echelle, 1.4f + 1.8f * echelle, rot);
                            matTag = 1.0f;
                        }
                    }
                    // Pentes raides & crêtes : glaciers bleus en polaire, affleurements rocheux ailleurs.
                    else if (pente > 0.28f || alt > terrain.HauteurMax * 0.56f)
                    {
                        if (estPolaire && tirage < 0.55f)
                        {
                            AjouterCreteGlace(som, nor, col, uv, idx, pos, 2.2f + 2.4f * echelle, 2.6f + 3.2f * echelle, rot);
                            matTag = 1.0f;
                        }
                        else if (tirage < 0.36f)
                        {
                            matTag = 0.0f;
                            Color cRoc = nom.Contains("aride")
                                ? new Color(0.56f, 0.30f, 0.20f)
                                : estPolaire
                                    ? new Color(0.46f, 0.54f, 0.64f)
                                    : estOcean
                                        ? new Color(0.28f, 0.28f, 0.31f)
                                        : estSavane
                                            ? new Color(0.46f, 0.41f, 0.34f)
                                            : new Color(0.36f, 0.38f, 0.35f);
                            AjouterAffleurementRocheux(som, nor, col, uv, idx, pos, (1.8f + 1.8f * echelle), (1.3f + 1.4f * echelle), rot, cRoc);
                        }
                    }
                    else if (estSavane)
                    {
                        // SAVANE : vaste mer de hautes herbes dorées ondulant au vent + grands acacias tabulaires + termitières.
                        if (fert > 0.24f && tirage < 0.16f)
                        {
                            float echAc = echArbre * 1.28f;
                            AjouterAcacia(som, nor, col, uv, idx, pos, echAc, rot);
                            AjouterChampHautesHerbesSavane(som, nor, col, uv, idx, pos, echelle * 1.15f, rot + 0.7f);
                            nomVegetation = "Grand Acacia";
                            hauteurVegetation = 7.4f * echAc;
                            rayonVegetation = 4.6f * echAc;
                        }
                        else if (tirage < 0.82f)
                        {
                            // Tapis dense de hautes herbes dorées/ocre (1,8 à 3,6 u de haut !) où la faune se faufile.
                            AjouterChampHautesHerbesSavane(som, nor, col, uv, idx, pos, echelle * 1.32f, rot);
                            nomVegetation = "Hautes herbes";
                            hauteurVegetation = 2.8f * echelle;
                            rayonVegetation = 3.2f * echelle;
                        }
                        else if (tirage < 0.90f)
                        {
                            AjouterTermitiere(som, nor, col, uv, idx, pos, echelle * 1.15f, rot);
                            matTag = 0.0f;
                        }
                        else if (fert > 0.28f)
                        {
                            AjouterBuissonSousBois(som, nor, col, uv, idx, pos, echelle * 1.15f, rot,
                                new Color(0.40f, 0.50f, 0.20f), new Color(0.96f, 0.78f, 0.24f));
                            nomVegetation = "Buisson de savane";
                            hauteurVegetation = 2.0f * echelle;
                            rayonVegetation = 2.0f * echelle;
                        }
                    }
                    else if (estForet)
                    {
                        // FORÊT : vraie forêt dense en massifs multi-étages (chênes, grands sapins, jeunes arbres)
                        // avec sentiers/clairières discrets pour voir la faune + fougères fines de sous-bois.
                        float clairiere = Mathf.Sin(lx * 0.042f + 0.6f) * Mathf.Cos(lz * 0.040f - 0.4f);
                        bool zoneDense = clairiere > -0.58f;

                        if (zoneDense && fert > 0.12f && tirage < 0.78f)
                        {
                            float echF = echArbre * 1.28f;
                            if (tirage < 0.34f)
                            {
                                AjouterSapin(som, nor, col, uv, idx, pos, echF * 1.15f, rot, false);
                                Vector3 off2 = new Vector3(Mathf.Cos(rot + 1.7f), 0f, Mathf.Sin(rot + 1.7f)) * (3.2f * echelle);
                                AjouterSapin(som, nor, col, uv, idx, pos + off2, echF * 0.82f, rot + 1.2f, false);
                                nomVegetation = "Sapin géant";
                                hauteurVegetation = 8.4f * echF;
                                rayonVegetation = 4.6f * echF;
                            }
                            else
                            {
                                AjouterFeuillu(som, nor, col, uv, idx, pos, echF, rot);
                                if (tirage > 0.46f)
                                {
                                    Vector3 off2 = new Vector3(Mathf.Cos(rot + 2.3f), 0f, Mathf.Sin(rot + 2.3f)) * (3.5f * echelle);
                                    AjouterFeuillu(som, nor, col, uv, idx, pos + off2, echF * 0.76f, rot + 2.1f);
                                }
                                nomVegetation = "Chêne forestier";
                                hauteurVegetation = 7.8f * echF;
                                rayonVegetation = 4.8f * echF;
                            }
                        }
                        else if (tirage < 0.92f)
                        {
                            if (tirage < 0.84f)
                            {
                                AjouterFougereSousBois(som, nor, col, uv, idx, pos, echelle * 1.20f, rot);
                                nomVegetation = "Fougères de sous-bois";
                            }
                            else
                            {
                                AjouterBuissonSousBois(som, nor, col, uv, idx, pos, echelle * 1.25f, rot,
                                    new Color(0.14f, 0.44f, 0.19f), new Color(0.86f, 0.36f, 0.62f));
                                nomVegetation = "Sous-bois fleuri";
                            }
                            hauteurVegetation = 2.0f * echelle;
                            rayonVegetation = 2.4f * echelle;
                        }
                    }
                    else if (estPolaire)
                    {
                        // POLAIRE : glaciers cristallins bleu-cyan, congères sculptées et sapins chargés de neige.
                        if (tirage < 0.26f)
                        {
                            AjouterCreteGlace(som, nor, col, uv, idx, pos, 2.0f + 2.2f * echelle, 2.2f + 2.8f * echelle, rot);
                            matTag = 1.0f;
                        }
                        else if (fert > 0.16f && alt < terrain.HauteurMax * 0.46f && tirage < 0.62f)
                        {
                            AjouterSapin(som, nor, col, uv, idx, pos, echArbre * 1.08f, rot, true);
                            nomVegetation = "Sapin enneigé";
                            hauteurVegetation = 7.8f * echArbre;
                            rayonVegetation = 4.0f * echArbre;
                        }
                        else if (tirage < 0.76f)
                        {
                            AjouterBanquise(som, nor, col, uv, idx, pos + Vector3.up * 0.12f, 2.0f + 1.8f * echelle, 0.45f + 0.35f * echelle, rot);
                            matTag = 1.0f;
                        }
                    }
                    else if (estOcean)
                    {
                        if (fert > 0.24f && tirage < 0.60f)
                        {
                            AjouterPalmier(som, nor, col, uv, idx, pos, echArbre * 1.05f, rot);
                            nomVegetation = "Palmier";
                            hauteurVegetation = 6.0f * echArbre;
                            rayonVegetation = 4.6f * echArbre;
                        }
                        else if (fert > 0.24f && tirage < 0.80f)
                        {
                            AjouterBuissonSousBois(som, nor, col, uv, idx, pos, echelle * 1.25f, rot,
                                new Color(0.14f, 0.54f, 0.26f), new Color(0.98f, 0.42f, 0.30f));
                            nomVegetation = "Hibiscus tropical";
                            hauteurVegetation = 2.0f * echelle;
                            rayonVegetation = 2.0f * echelle;
                        }
                    }
                    else // aride
                    {
                        if (fert > 0.40f && tirage < 0.64f)
                        {
                            AjouterPalmier(som, nor, col, uv, idx, pos, echArbre * 1.02f, rot);
                            nomVegetation = "Palmier d'oasis";
                            hauteurVegetation = 5.8f * echArbre;
                            rayonVegetation = 4.5f * echArbre;
                        }
                        else if (fert <= 0.36f && tirage < 0.28f)
                        {
                            AjouterCactus(som, nor, col, uv, idx, pos, echArbre * 1.05f, rot);
                            nomVegetation = "Cactus";
                            hauteurVegetation = 5.0f * echArbre;
                            rayonVegetation = 1.6f * echArbre;
                        }
                        else if (fert > 0.32f && tirage < 0.76f)
                        {
                            AjouterBuissonSousBois(som, nor, col, uv, idx, pos, echelle * 0.95f, rot,
                                new Color(0.46f, 0.48f, 0.24f), new Color(0.94f, 0.62f, 0.22f));
                            nomVegetation = "Épineux d'oasis";
                            hauteurVegetation = 1.5f * echelle;
                            rayonVegetation = 1.7f * echelle;
                        }
                    }

                    if (nomVegetation != null && som.Count > debutSom)
                    {
                        Vector3 ancre;
                        Vector3 haut;
                        if (faceSphere >= 0)
                        {
                            ConvertirVersMonde3D(faceSphere, lx, lz, alt - 0.18f, out ancre, out _, out _, out haut);
                        }
                        else
                        {
                            ancre = pos;
                            haut = Vector3.up;
                        }
                        vegetations.Add(new InfoVegetation3D
                        {
                            RangIlot = (int)graine - 1,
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

                    // Tag matière : 0.0f roche PBR, 0.50f feuillage/herbes (vent), 1.0f glace cristalline brillante.
                    float emissifTag = matTag > 0.9f ? 0.06f : 0.0f;
                    for (int k = debutSom; k < uv.Count; k++)
                    {
                        uv[k] = new Vector2(Mathf.Max(uv[k].x, emissifTag), matTag);
                    }

                    // En mode sphère, oriente le décor radialement le long de la normale planétaire.
                    if (faceSphere >= 0 && som.Count > debutSom)
                    {
                        ConvertirVersMonde3D(faceSphere, lx, lz, alt - 0.18f, out Vector3 posSph, out _, out Vector3 nordSph, out Vector3 hautSph);
                        Quaternion q = Quaternion.LookRotation(nordSph, hautSph);
                        for (int k = debutSom; k < som.Count; k++)
                        {
                            som[k] = posSph + q * som[k];
                            nor[k] = (q * nor[k]).normalized;
                        }
                    }
                }
            }
        }

        private static void AjouterBranche(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 a, Vector3 bPt, float rA, float rB, int cotes, Color c)
        {
            Vector3 axe = bPt - a;
            float len = axe.magnitude;
            if (len < 1e-4f) return;
            Vector3 f = axe / len;
            Vector3 refUp = Mathf.Abs(f.y) < 0.92f ? Vector3.up : Vector3.forward;
            Vector3 rt = Vector3.Cross(refUp, f).normalized;
            Vector3 up = Vector3.Cross(f, rt).normalized;

            int k = som.Count;
            for (int i = 0; i < cotes; i++)
            {
                float ang = i * (Mathf.PI * 2f / cotes);
                Vector3 dir = rt * Mathf.Cos(ang) + up * Mathf.Sin(ang);
                som.Add(a + dir * rA); nor.Add(dir); col.Add(c * 0.84f); uv.Add(Vector2.zero);
                som.Add(bPt + dir * rB); nor.Add(dir); col.Add(c); uv.Add(Vector2.zero);
            }
            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                int a0 = k + i * 2, b0 = a0 + 1;
                int a1 = k + next * 2, b1 = a1 + 1;
                idx.Add(a0); idx.Add(b0); idx.Add(b1);
                idx.Add(a0); idx.Add(b1); idx.Add(a1);
            }
        }

        private static void AjouterEtoileConifere(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 baseCentre, float r, float hauteur, int pointes, float rot, Color c)
        {
            // Couronne découpée en étoile (alternance de rameaux saillants et creux) → silhouette naturelle de sapin.
            int cotes = pointes * 2;
            int b = som.Count;
            som.Add(baseCentre + Vector3.up * hauteur);
            nor.Add(Vector3.up); col.Add(Color.Lerp(c, Color.white, 0.18f)); uv.Add(Vector2.zero);
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                bool saillant = (i % 2) == 0;
                float rad = saillant ? r : r * 0.62f;
                float chute = saillant ? -hauteur * 0.12f : hauteur * 0.08f;
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                som.Add(baseCentre + new Vector3(ca * rad, chute, sa * rad));
                nor.Add(new Vector3(ca, saillant ? 0.42f : 0.65f, sa).normalized);
                col.Add(saillant ? c * 0.94f : c * 0.72f);
                uv.Add(Vector2.zero);
            }
            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                idx.Add(b); idx.Add(b + 1 + next); idx.Add(b + 1 + i);
            }
        }

        private static void AjouterSapin(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot, bool enneige)
        {
            // Conifère naturel à racines ancrées + 7 étages de branches découpées en étoile.
            Color tronc = new Color(0.32f, 0.21f, 0.13f);
            Color bas = enneige ? new Color(0.13f, 0.27f, 0.25f) : new Color(0.09f, 0.29f, 0.14f);
            Color mil = enneige ? new Color(0.24f, 0.44f, 0.42f) : new Color(0.16f, 0.42f, 0.19f);
            Color haut = enneige ? new Color(0.86f, 0.93f, 0.98f) : new Color(0.24f, 0.54f, 0.23f);

            AjouterPrisme(som, nor, col, uv, idx, p, 0.44f * s, 0.14f * s, 3.8f * s, 6, rot, tronc);
            for (int r = 0; r < 3; r++)
            {
                float ar = rot + r * (Mathf.PI * 2f / 3f);
                Vector3 d = new Vector3(Mathf.Cos(ar), 0f, Mathf.Sin(ar));
                AjouterBranche(som, nor, col, uv, idx, p + Vector3.up * (0.45f * s), p + d * (0.85f * s) - Vector3.up * (0.12f * s), 0.18f * s, 0.08f * s, 4, tronc * 0.85f);
            }

            const int etages = 7;
            for (int e = 0; e < etages; e++)
            {
                float t = (float)e / (etages - 1);
                float yE = (1.35f + t * 5.25f) * s;
                float rE = Mathf.Lerp(2.45f, 0.52f, Mathf.Pow(t, 0.88f)) * s;
                float hE = Mathf.Lerp(2.25f, 1.45f, t) * s;
                Color cE = t < 0.5f ? Color.Lerp(bas, mil, t * 2f) : Color.Lerp(mil, haut, (t - 0.5f) * 2f);
                AjouterEtoileConifere(som, nor, col, uv, idx, p + Vector3.up * yE, rE, hE, e < 5 ? 6 : 5, rot + e * 0.55f, cE);
                if (enneige && e >= 1)
                {
                    // Fine couche de neige posée sur le dessus des branches alpines.
                    AjouterEtoileConifere(som, nor, col, uv, idx, p + Vector3.up * (yE + hE * 0.36f), rE * 0.72f, hE * 0.68f, 5, rot + e * 0.55f + 0.25f, haut);
                }
            }
        }

        private static void AjouterFeuillu(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot)
        {
            // Grand chêne/hêtre forestier : racines-contreforts, tronc ramifié en 3 branches maîtresses,
            // 9 grappes de feuillage asymétriques multi-tons et buisson de sous-bois au pied.
            Color tronc = new Color(0.36f, 0.24f, 0.15f);
            Vector3 fourche = p + Vector3.up * (3.15f * s);
            AjouterPrisme(som, nor, col, uv, idx, p, 0.54f * s, 0.28f * s, 3.25f * s, 7, rot, tronc);
            for (int r = 0; r < 4; r++)
            {
                float ar = rot + r * (Mathf.PI * 0.5f) + 0.35f;
                Vector3 d = new Vector3(Mathf.Cos(ar), 0f, Mathf.Sin(ar));
                AjouterBranche(som, nor, col, uv, idx, p + Vector3.up * (0.65f * s), p + d * (1.05f * s) - Vector3.up * (0.12f * s), 0.22f * s, 0.09f * s, 4, tronc * 0.85f);
            }

            Color cOmbre = new Color(0.11f, 0.34f, 0.15f);
            Color cMil = new Color(0.18f, 0.49f, 0.20f);
            Color cClair = new Color(0.28f, 0.62f, 0.24f);
            Color cSoleil = new Color(0.38f, 0.70f, 0.27f);

            // Cime centrale haute ensoleillée.
            AjouterCouronne(som, nor, col, uv, idx, p + Vector3.up * (5.35f * s), 2.35f * s, 2.05f * s, 9, rot, cClair);
            AjouterCouronne(som, nor, col, uv, idx, p + Vector3.up * (6.20f * s), 1.45f * s, 1.30f * s, 8, rot + 0.4f, cSoleil);

            // 3 branches maîtresses fourchues portant chacune 2 houppiers secondaires.
            for (int b = 0; b < 3; b++)
            {
                float ab = rot + b * (Mathf.PI * 2f / 3f);
                Vector3 dir = new Vector3(Mathf.Cos(ab), 0f, Mathf.Sin(ab));
                Vector3 bout = fourche + dir * (1.85f * s) + Vector3.up * ((1.25f + 0.28f * (b % 2)) * s);
                AjouterBranche(som, nor, col, uv, idx, fourche - Vector3.up * (0.25f * s), bout, 0.21f * s, 0.11f * s, 5, tronc);
                AjouterCouronne(som, nor, col, uv, idx, bout + Vector3.up * (0.45f * s), (1.75f + 0.18f * (b % 2)) * s, 1.55f * s, 8, rot + b * 0.7f, b == 1 ? cMil : cClair);
                AjouterCouronne(som, nor, col, uv, idx, bout + dir * (0.75f * s) - Vector3.up * (0.20f * s), 1.32f * s, 1.15f * s, 7, rot + b * 1.1f, cOmbre);
            }
            // Fougère / petit buisson d'ombre au pied du tronc.
            Vector3 dPied = new Vector3(Mathf.Cos(rot + 1.2f), 0f, Mathf.Sin(rot + 1.2f));
            AjouterCouronne(som, nor, col, uv, idx, p + dPied * (0.95f * s) + Vector3.up * (0.45f * s), 0.92f * s, 0.65f * s, 6, rot, cOmbre * 1.15f);
        }

        private static void AjouterAcacia(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot)
        {
            // Grand acacia africain : tronc incliné, fourche en Y à 3 branches fines et 5 ombrelles plates étagées.
            Color tronc = new Color(0.40f, 0.29f, 0.18f);
            Vector3 penche = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 fourche = p + Vector3.up * (3.25f * s) + penche * (0.48f * s);
            AjouterBranche(som, nor, col, uv, idx, p, fourche, 0.36f * s, 0.21f * s, 6, tronc);

            Color cOmbre = new Color(0.24f, 0.42f, 0.16f);
            Color cBase = new Color(0.32f, 0.51f, 0.20f);
            Color cClair = new Color(0.44f, 0.61f, 0.24f);

            for (int b = 0; b < 3; b++)
            {
                float ab = rot + b * (Mathf.PI * 2f / 3f) + 0.25f;
                Vector3 dir = new Vector3(Mathf.Cos(ab), 0f, Mathf.Sin(ab));
                float hBr = (1.65f + 0.38f * (b % 2)) * s;
                float lBr = (1.65f + 0.35f * ((b + 1) % 2)) * s;
                Vector3 cime = fourche + dir * lBr + Vector3.up * hBr;
                AjouterBranche(som, nor, col, uv, idx, fourche - Vector3.up * (0.15f * s), cime, 0.16f * s, 0.08f * s, 5, tronc);
                AjouterCouronne(som, nor, col, uv, idx, cime + Vector3.up * (0.18f * s), (2.45f + 0.35f * (b % 2)) * s, 0.62f * s, 9, rot + b * 0.6f, b == 0 ? cBase : (b == 1 ? cClair : cOmbre));
            }
            // Grande ombrelle centrale haute qui unifie la silhouette tabulaire caractéristique.
            AjouterCouronne(som, nor, col, uv, idx, fourche + Vector3.up * (2.25f * s), 3.35f * s, 0.68f * s, 9, rot, cBase);
            AjouterCouronne(som, nor, col, uv, idx, fourche + penche * (0.55f * s) + Vector3.up * (2.62f * s), 2.15f * s, 0.48f * s, 8, rot + 0.4f, cClair);
        }

        private static void AjouterPalmier(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot)
        {
            // Tronc courbé continu en 6 anneaux soudés + grappe de noix de coco + 11 palmes finement arquées à 3 segments.
            const int segs = 5;
            const int cotes = 7;
            Vector3 dirPenche = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            float hautTot = 5.6f * s;
            float fleche = 1.25f * s;

            int baseIdx = som.Count;
            Vector3 cime = p;
            for (int ring = 0; ring <= segs; ring++)
            {
                float t = (float)ring / segs;
                float rAnneau = Mathf.Lerp(0.38f * s, 0.15f * s, t);
                Vector3 centre = p + Vector3.up * (hautTot * t) + dirPenche * (fleche * t * t);
                if (ring == segs) cime = centre;

                Color cTronc = (ring % 2 == 0)
                    ? new Color(0.46f, 0.33f, 0.20f)
                    : new Color(0.58f, 0.43f, 0.27f);

                for (int i = 0; i < cotes; i++)
                {
                    float a = rot + i * (Mathf.PI * 2f / cotes);
                    float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                    Vector3 rad = new Vector3(ca, 0f, sa);
                    som.Add(centre + rad * rAnneau);
                    nor.Add((rad + Vector3.up * 0.12f).normalized);
                    col.Add(cTronc);
                    uv.Add(Vector2.zero);
                }
            }
            for (int ring = 0; ring < segs; ring++)
            {
                int r0 = baseIdx + ring * cotes;
                int r1 = r0 + cotes;
                for (int i = 0; i < cotes; i++)
                {
                    int next = (i + 1) % cotes;
                    int b0 = r0 + i, b1 = r0 + next;
                    int t0 = r1 + i, t1 = r1 + next;
                    idx.Add(t0); idx.Add(t1); idx.Add(b1);
                    idx.Add(t0); idx.Add(b1); idx.Add(b0);
                }
            }

            // Grappe de noix de coco sous la couronne.
            AjouterCouronne(som, nor, col, uv, idx, cime - Vector3.up * (0.22f * s), 0.36f * s, 0.34f * s, 6, rot, new Color(0.36f, 0.22f, 0.11f));

            // 11 palmes sur deux couronnes (basse retombante + haute dressée), chacune en 3 segments courbés.
            Color palmeBase = new Color(0.16f, 0.52f, 0.20f);
            Color palmeMil = new Color(0.24f, 0.66f, 0.24f);
            Color palmeTip = new Color(0.38f, 0.76f, 0.29f);
            for (int k = 0; k < 11; k++)
            {
                bool haute = k >= 7;
                float a = rot + (haute ? (k - 7) * (Mathf.PI * 0.5f) + 0.4f : k * (Mathf.PI * 2f / 7f));
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 lat1 = new Vector3(-dir.z, 0f, dir.x) * ((haute ? 0.36f : 0.48f) * s);
                Vector3 lat2 = lat1 * 0.65f;
                float echP = haute ? 0.76f : 1.0f;
                Vector3 p1 = cime + dir * (1.15f * s * echP) + Vector3.up * ((haute ? 0.85f : 0.52f) * s);
                Vector3 p2 = cime + dir * (2.30f * s * echP) + Vector3.up * ((haute ? 0.62f : 0.08f) * s);
                Vector3 pTip = cime + dir * (3.35f * s * echP) - Vector3.up * ((haute ? 0.05f : 0.72f) * s);
                AjouterTriangleSimple(som, nor, col, uv, idx, cime, p1 + lat1, p1 - lat1, palmeBase);
                AjouterTriangleSimple(som, nor, col, uv, idx, p1 - lat1, p1 + lat1, p2 + lat2, palmeMil);
                AjouterTriangleSimple(som, nor, col, uv, idx, p1 - lat1, p2 + lat2, p2 - lat2, palmeMil);
                AjouterTriangleSimple(som, nor, col, uv, idx, p2 - lat2, p2 + lat2, pTip, palmeTip);
            }
        }

        private static void AjouterBuissonSousBois(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot, Color cFeuille, Color cFleur)
        {
            // Buisson dense à 4 lobes + touches de fleurs/baies lumineuses.
            AjouterCouronne(som, nor, col, uv, idx, p + Vector3.up * (0.72f * s), 1.25f * s, 1.05f * s, 7, rot, cFeuille);
            for (int k = 0; k < 3; k++)
            {
                float a = rot + k * (Mathf.PI * 2f / 3f);
                Vector3 off = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a)) * (0.68f * s);
                Color cLobe = k == 0 ? cFeuille * 1.16f : cFeuille * 0.86f;
                AjouterCouronne(som, nor, col, uv, idx, p + off + Vector3.up * (0.52f * s), 0.85f * s, 0.72f * s, 6, rot + k, cLobe);
                // Petite touche florale au sommet de chaque lobe.
                AjouterCouronne(som, nor, col, uv, idx, p + off * 0.85f + Vector3.up * (0.95f * s), 0.24f * s, 0.22f * s, 5, rot, cFleur);
            }
        }

        private static void AjouterRoseauxBerge(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot, bool chaud)
        {
            // Touffe de 9 joncs et roseaux élancés avec épis brun-doré (oscillent au vent dans le shader).
            Color cBase = chaud ? new Color(0.36f, 0.46f, 0.18f) : new Color(0.16f, 0.44f, 0.20f);
            Color cHaut = chaud ? new Color(0.68f, 0.66f, 0.26f) : new Color(0.36f, 0.68f, 0.26f);
            Color cEpi = new Color(0.42f, 0.24f, 0.12f);
            for (int i = 0; i < 9; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 9f) + (i % 2) * 0.25f;
                float dist = (0.18f + 0.52f * ((i * 37) % 7) / 6f) * s;
                float hBrin = (1.35f + 1.15f * ((i * 53) % 5) / 4f) * s;
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 lat = new Vector3(-dir.z, 0f, dir.x) * (0.12f * s);
                Vector3 p0 = p + dir * dist;
                Vector3 pMid = p0 + dir * (0.28f * s) + Vector3.up * (hBrin * 0.58f);
                Vector3 pTip = p0 + dir * (0.72f * s) + Vector3.up * hBrin;
                AjouterTriangleSimple(som, nor, col, uv, idx, p0 - lat, p0 + lat, pMid, cBase);
                AjouterTriangleSimple(som, nor, col, uv, idx, pMid - lat * 0.7f, pMid + lat * 0.7f, pTip, cHaut);
                if (i % 3 == 0)
                {
                    AjouterCouronne(som, nor, col, uv, idx, pMid + (pTip - pMid) * 0.65f, 0.12f * s, 0.36f * s, 5, a, cEpi);
                }
            }
        }

        private static void AjouterChampHautesHerbesSavane(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot)
        {
            // Touffe souple de 12 hautes herbes dorées de savane à normales relevées vers le ciel.
            Color cBase = new Color(0.56f, 0.58f, 0.24f);
            Color cMil = new Color(0.82f, 0.74f, 0.32f);
            Color cEpi = new Color(0.98f, 0.88f, 0.46f);
            int debut = nor.Count;
            for (int i = 0; i < 12; i++)
            {
                float a = rot + i * 2.39996f;
                float dist = (0.35f + 2.65f * Mathf.Sqrt((i + 0.5f) / 12f)) * s;
                float hBrin = (1.15f + 0.95f * ((i * 53 + 17) % 7) / 6f) * s;
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                Vector3 lat = new Vector3(-dir.z, 0f, dir.x) * (0.14f * s);
                Vector3 p0 = p + dir * dist;
                Vector3 pMid = p0 + dir * (0.45f * s) + Vector3.up * (hBrin * 0.62f);
                Vector3 pTip = p0 + dir * (1.15f * s) + Vector3.up * (hBrin * 0.92f);
                Color cT = (i % 3 == 0) ? cEpi : cMil;
                AjouterTriangleSimple(som, nor, col, uv, idx, p0 - lat, p0 + lat, pMid, cBase);
                AjouterTriangleSimple(som, nor, col, uv, idx, pMid - lat * 0.65f, pMid + lat * 0.65f, pTip, cT);
            }
            for (int k = debut; k < nor.Count; k++)
                nor[k] = Vector3.Lerp(nor[k], Vector3.up, 0.72f).normalized;
        }

        private static void AjouterTermitiere(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot)
        {
            // Tertre de terre ocre-chaude naturel de la savane (proportions réalistes).
            float sc = s * 0.62f;
            Color cTerre = new Color(0.74f, 0.44f, 0.24f);
            AjouterPrisme(som, nor, col, uv, idx, p, 1.40f * sc, 0.55f * sc, 2.2f * sc, 9, rot, cTerre);
            AjouterCone(som, nor, col, uv, idx, p + Vector3.up * (2.10f * sc), 0.56f * sc, 0.95f * sc, 8, rot, cTerre * 1.08f);
            Vector3 d = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            AjouterCone(som, nor, col, uv, idx, p + d * (0.72f * sc) + Vector3.up * (0.15f * sc), 0.58f * sc, 1.45f * sc, 7, rot + 0.8f, cTerre * 0.95f);
            AjouterCone(som, nor, col, uv, idx, p - d * (0.62f * sc) + Vector3.up * (0.10f * sc), 0.50f * sc, 1.15f * sc, 7, rot + 2.1f, cTerre * 0.92f);
        }

        private static void AjouterFougereSousBois(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot)
        {
            // Bouquet fin de 11 frondes arquées en 3 segments (zéro gros triangle plat).
            Color cBase = new Color(0.10f, 0.34f, 0.14f);
            Color cMil = new Color(0.18f, 0.50f, 0.19f);
            Color cTip = new Color(0.32f, 0.68f, 0.25f);
            for (int i = 0; i < 11; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / 11f);
                Vector3 dir = new Vector3(Mathf.Cos(a), 0f, Mathf.Sin(a));
                bool intF = (i % 2) == 1;
                float ech = intF ? 0.72f : 1.05f;
                Vector3 lat1 = new Vector3(-dir.z, 0f, dir.x) * (0.24f * s * ech);
                Vector3 lat2 = lat1 * 0.60f;
                Vector3 p1 = p + dir * (0.72f * s * ech) + Vector3.up * ((intF ? 0.85f : 0.68f) * s * ech);
                Vector3 p2 = p + dir * (1.48f * s * ech) + Vector3.up * ((intF ? 0.92f : 0.62f) * s * ech);
                Vector3 pTip = p + dir * (2.15f * s * ech) + Vector3.up * (0.18f * s * ech);
                AjouterTriangleSimple(som, nor, col, uv, idx, p, p1 + lat1, p1 - lat1, cBase);
                AjouterTriangleSimple(som, nor, col, uv, idx, p1 - lat1, p1 + lat1, p2 + lat2, cMil);
                AjouterTriangleSimple(som, nor, col, uv, idx, p1 - lat1, p2 + lat2, p2 - lat2, cMil);
                AjouterTriangleSimple(som, nor, col, uv, idx, p2 - lat2, p2 + lat2, pTip, cTip);
            }
        }

        private static void AjouterBanquise(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float r, float h, float rot)
        {
            // Plaque de banquise flottante polygonale : bords bleu-glacier + dessus blanc neigeux.
            Color cBord = new Color(0.54f, 0.84f, 0.98f);
            Color cNeige = new Color(0.92f, 0.97f, 1.00f);
            const int cotes = 7;
            int b = som.Count;
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                float asym = 0.72f + 0.42f * Mathf.Abs(Mathf.Sin(a * 2.1f + rot));
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                Vector3 n = new Vector3(ca, 0.18f, sa).normalized;
                som.Add(p + new Vector3(ca * r * asym, -h * 0.45f, sa * r * asym));
                nor.Add(n); col.Add(cBord * 0.78f); uv.Add(Vector2.zero);
                som.Add(p + new Vector3(ca * r * asym * 0.92f, h, sa * r * asym * 0.92f));
                nor.Add(Vector3.up); col.Add(cNeige); uv.Add(Vector2.zero);
            }
            int iTop = som.Count;
            som.Add(p + Vector3.up * (h * 1.12f));
            nor.Add(Vector3.up); col.Add(Color.white); uv.Add(Vector2.zero);

            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                int b0 = b + i * 2, t0 = b0 + 1;
                int b1 = b + next * 2, t1 = b1 + 1;
                idx.Add(t0); idx.Add(t1); idx.Add(b1);
                idx.Add(t0); idx.Add(b1); idx.Add(b0);
                idx.Add(iTop); idx.Add(t1); idx.Add(t0);
            }
        }

        private static void AjouterBlocGlace(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 baseCentre, float rBas, float rHaut, float hauteur, float inclinaison, float rot, Color cFlanc, Color cSommet)
        {
            // Bloc glaciaire fracturé asymétrique à sommet plat biseauté (sérac / banquise tabulaire, zéro cône pointu).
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
                nor.Add(n); col.Add(cFlanc * 0.74f); uv.Add(Vector2.zero);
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
                int b0 = b + i * 2, t0 = b0 + 1;
                int b1 = b + next * 2, t1 = b1 + 1;
                idx.Add(t0); idx.Add(t1); idx.Add(b1);
                idx.Add(t0); idx.Add(b1); idx.Add(b0);
                idx.Add(iTop); idx.Add(t1); idx.Add(t0);
            }
        }

        private static void AjouterIceberg(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float r, float h, float rot)
        {
            // Grand iceberg tabulaire à terrasses et falaises bleu-turquoise + dessus neigeux.
            AjouterBanquise(som, nor, col, uv, idx, p, r * 1.25f, h * 0.22f, rot);
            Color cGlace = new Color(0.50f, 0.84f, 0.99f);
            Color cGlaceProf = new Color(0.28f, 0.68f, 0.92f);
            Color cNeige = new Color(0.92f, 0.97f, 1.00f);
            Vector3 d1 = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 d2 = new Vector3(-d1.z, 0f, d1.x);
            AjouterBlocGlace(som, nor, col, uv, idx, p, r * 0.82f, r * 0.56f, h * 0.92f, 0.22f, rot, cGlace, cNeige);
            AjouterBlocGlace(som, nor, col, uv, idx, p + d1 * (r * 0.52f), r * 0.58f, r * 0.42f, h * 0.56f, -0.18f, rot + 1.3f, cGlaceProf, cNeige);
            AjouterBlocGlace(som, nor, col, uv, idx, p + d2 * (r * 0.48f), r * 0.46f, r * 0.34f, h * 0.38f, 0.25f, rot + 2.4f, cGlace, cNeige);
        }

        private static void AjouterCreteGlace(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float r, float h, float rot)
        {
            // Blocs glaciaires fracturés et dalles inclinées bleu-glacier (aspect glacier naturel).
            Color cGlace = new Color(0.46f, 0.82f, 0.98f);
            Color cGlaceClair = new Color(0.68f, 0.90f, 0.99f);
            Color cNeige = new Color(0.92f, 0.97f, 1.00f);
            Vector3 d = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            AjouterBlocGlace(som, nor, col, uv, idx, p, r * 0.92f, r * 0.58f, h * 0.72f, 0.30f, rot, cGlace, cNeige);
            AjouterBlocGlace(som, nor, col, uv, idx, p + d * (r * 0.65f), r * 0.68f, r * 0.46f, h * 0.48f, -0.22f, rot + 1.0f, cGlaceClair, cNeige);
            AjouterBlocGlace(som, nor, col, uv, idx, p - d * (r * 0.58f), r * 0.56f, r * 0.42f, h * 0.34f, 0.16f, rot + 2.1f, cGlace * 0.90f, cNeige);
        }

        private static void AjouterCactus(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float s, float rot)
        {
            Color c = new Color(0.22f, 0.50f, 0.24f);
            AjouterPrisme(som, nor, col, uv, idx, p, 0.36f * s, 0.30f * s, 3.2f * s, 5, rot, c);
            AjouterCouronne(som, nor, col, uv, idx, p + Vector3.up * (3.2f * s), 0.30f * s, 0.30f * s, 5, rot, c * 1.06f);
            Vector3 d = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            // Bras soudés au tronc par un coude net.
            AjouterCouronne(som, nor, col, uv, idx, p + d * (0.34f * s) + Vector3.up * (1.35f * s), 0.24f * s, 0.24f * s, 5, rot, c * 0.94f);
            AjouterPrisme(som, nor, col, uv, idx, p + d * (0.50f * s) + Vector3.up * (1.35f * s), 0.21f * s, 0.18f * s, 1.35f * s, 5, rot, c * 0.95f);
            AjouterCouronne(som, nor, col, uv, idx, p - d * (0.32f * s) + Vector3.up * (1.70f * s), 0.22f * s, 0.22f * s, 5, rot, c * 0.94f);
            AjouterPrisme(som, nor, col, uv, idx, p - d * (0.46f * s) + Vector3.up * (1.70f * s), 0.19f * s, 0.16f * s, 1.05f * s, 5, rot, c * 0.95f);
        }

        private static void AjouterAffleurementRocheux(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 p, float r, float h, float rot, Color c)
        {
            // Affleurement rocheux enfoncé dans la pente (bloc principal biseauté + 2 blocs satellites)
            // avec uv.y = 0.0f pour recevoir la texture PBR 512×512 de roche fracturée !
            Vector3 d1 = new Vector3(Mathf.Cos(rot), 0f, Mathf.Sin(rot));
            Vector3 d2 = new Vector3(-d1.z, 0f, d1.x);
            AjouterBlocRocheux(som, nor, col, uv, idx, p - Vector3.up * (h * 0.35f), r, r * 0.62f, h, 7, rot, c);
            AjouterBlocRocheux(som, nor, col, uv, idx, p + d1 * (r * 0.72f) - Vector3.up * (h * 0.45f), r * 0.62f, r * 0.38f, h * 0.64f, 6, rot + 1.1f, c * 0.90f);
            AjouterBlocRocheux(som, nor, col, uv, idx, p + d2 * (r * 0.65f) - Vector3.up * (h * 0.48f), r * 0.48f, r * 0.30f, h * 0.48f, 5, rot + 2.3f, c * 0.84f);
        }

        private static void AjouterBlocRocheux(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 baseCentre, float rBas, float rHaut, float hauteur, int cotes, float rot, Color c)
        {
            int b = som.Count;
            // Anneau inférieur ancré dans le sol + anneau supérieur asymétrique biseauté + plateau supérieur.
            for (int i = 0; i < cotes; i++)
            {
                float a = rot + i * (Mathf.PI * 2f / cotes);
                float asym = 0.78f + 0.36f * Mathf.Abs(Mathf.Sin(a * 2.3f + rot));
                float ca = Mathf.Cos(a), sa = Mathf.Sin(a);
                Vector3 n = new Vector3(ca, 0.35f, sa).normalized;
                som.Add(baseCentre + new Vector3(ca * rBas * asym, 0f, sa * rBas * asym));
                nor.Add(n); col.Add(c * 0.76f); uv.Add(Vector2.zero);
                float hVar = hauteur * (0.85f + 0.25f * Mathf.Cos(a * 1.7f));
                som.Add(baseCentre + new Vector3(ca * rHaut * asym, hVar, sa * rHaut * asym));
                nor.Add(n); col.Add(c); uv.Add(Vector2.zero);
            }
            int iTop = som.Count;
            som.Add(baseCentre + Vector3.up * (hauteur * 1.06f));
            nor.Add(Vector3.up); col.Add(Color.Lerp(c, Color.white, 0.10f)); uv.Add(Vector2.zero);

            for (int i = 0; i < cotes; i++)
            {
                int next = (i + 1) % cotes;
                int b0 = b + i * 2, t0 = b0 + 1;
                int b1 = b + next * 2, t1 = b1 + 1;
                idx.Add(t0); idx.Add(t1); idx.Add(b1);
                idx.Add(t0); idx.Add(b1); idx.Add(b0);
                idx.Add(iTop); idx.Add(t1); idx.Add(t0);
            }
        }

        private static void AjouterPrisme(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 baseCentre, float rBas, float rHaut, float hauteur, int cotes, float rot, Color c)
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
                int b0 = b + i * 2, t0 = b0 + 1;
                int b1 = b + next * 2, t1 = b1 + 1;
                idx.Add(t0); idx.Add(t1); idx.Add(b1);
                idx.Add(t0); idx.Add(b1); idx.Add(b0);
            }
        }

        private static void AjouterCone(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 baseCentre, float r, float hauteur, int cotes, float rot, Color c)
        {
            int b = som.Count;
            som.Add(baseCentre + Vector3.up * hauteur);
            nor.Add(Vector3.up); col.Add(Color.Lerp(c, Color.white, 0.16f)); uv.Add(Vector2.zero);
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

        private static void AjouterCouronne(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 centre, float r, float h, int cotes, float rot, Color c)
        {
            int b = som.Count;
            float demiH = h * 0.5f;
            // 0 : sommet haut, 1 : sommet bas, 2.. : anneau central
            som.Add(centre + Vector3.up * demiH);
            nor.Add(Vector3.up); col.Add(Color.Lerp(c, Color.white, 0.18f)); uv.Add(Vector2.zero);
            som.Add(centre - Vector3.up * demiH);
            nor.Add(Vector3.down); col.Add(c * 0.65f); uv.Add(Vector2.zero);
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

        private static void AjouterTriangleSimple(
            List<Vector3> som, List<Vector3> nor, List<Color> col, List<Vector2> uv, List<int> idx,
            Vector3 a, Vector3 b, Vector3 c, Color coul)
        {
            Vector3 n = Vector3.Cross(b - a, c - a).normalized;
            if (n.sqrMagnitude < 0.01f) n = Vector3.up;
            int k = som.Count;
            som.Add(a); som.Add(b); som.Add(c);
            nor.Add(n); nor.Add(n); nor.Add(n);
            col.Add(coul); col.Add(coul); col.Add(coul);
            uv.Add(Vector2.zero); uv.Add(Vector2.zero); uv.Add(Vector2.zero);
            idx.Add(k); idx.Add(k + 1); idx.Add(k + 2);
            // Double face pour les palmes fines
            int k2 = som.Count;
            som.Add(a); som.Add(c); som.Add(b);
            nor.Add(-n); nor.Add(-n); nor.Add(-n);
            col.Add(coul * 0.85f); col.Add(coul * 0.85f); col.Add(coul * 0.85f);
            uv.Add(Vector2.zero); uv.Add(Vector2.zero); uv.Add(Vector2.zero);
            idx.Add(k2); idx.Add(k2 + 1); idx.Add(k2 + 2);
        }
    }
}
