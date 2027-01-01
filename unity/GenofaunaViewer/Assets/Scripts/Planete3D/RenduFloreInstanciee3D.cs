// Rendu GPU Instancing (`Graphics.DrawMeshInstanced`) multi-matériaux avec LOD0/LOD1
// des éléments de flore botanique CC0 (*alpha-cutout*) et décors répétés
// (Étapes 19bis-b et 19bis-b+).

using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace Genofauna.Planete3D
{
    public sealed class RenduFloreInstanciee3D : MonoBehaviour
    {
        public const int MaxInstancesParLot = 1023;
        private static readonly int IdCouleurInstance = Shader.PropertyToID("_CouleurInstance");

        private sealed class TamponCellule
        {
            public TypeDecorInstancie Type;
            public readonly List<Matrix4x4> Matrices = new List<Matrix4x4>(64);
            public readonly List<Vector4> Couleurs = new List<Vector4>(64);
        }

        private sealed class LotInstancie
        {
            public TypeDecorInstancie Type;
            public Matrix4x4[] Matrices;
            public int Count;
            public MaterialPropertyBlock Proprietes;
            public Vector3 Centre;
            public float Rayon;
            public Vector3 NormaleSurface;
            public bool EstBasseVeg;
        }

        private struct CleCellule : System.IEquatable<CleCellule>
        {
            public int Groupe;
            public int Cx;
            public int Cz;
            public TypeDecorInstancie Type;

            public bool Equals(CleCellule o) => Groupe == o.Groupe && Cx == o.Cx && Cz == o.Cz && Type == o.Type;

            public override int GetHashCode()
            {
                unchecked
                {
                    int h = Groupe * 397;
                    h = (h * 397) ^ Cx;
                    h = (h * 397) ^ Cz;
                    h = (h * 397) ^ (int)Type;
                    return h;
                }
            }
        }

        private Material materiauBase;
        private Material materiauInstancie;
        private readonly Material[] materiauxFlore = new Material[6];
        private bool florePbrDisponible;
        private BibliothequeMaillagesFlore3D bibliotheque;
        private readonly Dictionary<CleCellule, TamponCellule> cellulesEnConstruction = new Dictionary<CleCellule, TamponCellule>(128);
        private readonly List<LotInstancie> lots = new List<LotInstancie>(256);
        private readonly HashSet<TypeDecorInstancie> typesUtilises = new HashSet<TypeDecorInstancie>();
        private readonly Plane[] plansFrustum = new Plane[6];

        private bool actif = true;
        private bool modeSphere;
        private float rayonSphere = 255f;
        private QualiteGraphique3D qualiteCourante = QualiteGraphique3D.Eleve;

        public bool Actif { get => actif; set => actif = value; }
        public int NombreInstancesTotales { get; private set; }
        public int NombreLots => lots.Count;
        public int NombreTypesUtilises => typesUtilises.Count;
        public Material MateriauInstancie => materiauInstancie;
        public bool FlorePbrActive => florePbrDisponible;

        public int ObtenirCompteurLot(int index) => (index >= 0 && index < lots.Count) ? lots[index].Count : 0;

        public void InitialiserMateriau(Material baseMat)
        {
            if (bibliotheque == null)
                bibliotheque = new BibliothequeMaillagesFlore3D();

            if (materiauInstancie == null || materiauBase != baseMat)
            {
                if (materiauInstancie != null)
                {
                    Detruire(materiauInstancie);
                    materiauInstancie = null;
                }
                materiauBase = baseMat;
                Shader sh = materiauBase != null ? materiauBase.shader : Shader.Find("Genofauna/Monde3D");
                if (sh != null)
                {
                    materiauInstancie = materiauBase != null
                        ? new Material(materiauBase) { name = "FloreInstanciee3D", enableInstancing = true }
                        : new Material(sh) { name = "FloreInstanciee3D", enableInstancing = true };
                }
            }

            if (!florePbrDisponible)
            {
                InitialiserMateriauxFlorePbr();
            }
        }

        private void InitialiserMateriauxFlorePbr()
        {
            Shader shFlore = Shader.Find("Genofauna/FlorePBR");
            if (shFlore == null || !shFlore.isSupported) return;

            florePbrDisponible = true;
            materiauxFlore[(int)CategorieMateriauFlore.Ecorce] =
                CreerMatFlore(shFlore, "Flore_Ecorce", "Flore/EcorceDiff", "Flore/EcorceNorm", false, 0.72f, 0.14f, 0.40f);
            materiauxFlore[(int)CategorieMateriauFlore.Feuilles] =
                CreerMatFlore(shFlore, "Flore_Feuilles", "Flore/FeuillesAtlas", "Flore/FeuillesNorm", true, 0.70f, 0.28f, 0.38f);
            materiauxFlore[(int)CategorieMateriauFlore.Conifere] =
                CreerMatFlore(shFlore, "Flore_Conifere", "Flore/ConifereAtlas", "Flore/ConifereNorm", true, 0.65f, 0.20f, 0.36f);
            materiauxFlore[(int)CategorieMateriauFlore.Fougere] =
                CreerMatFlore(shFlore, "Flore_Fougere", "Flore/FougereAtlas", "Flore/FougereNorm", true, 0.65f, 0.30f, 0.38f);
            materiauxFlore[(int)CategorieMateriauFlore.HerbeSavane] =
                CreerMatFlore(shFlore, "Flore_HerbeSavane", "Flore/HerbeSavaneAtlas", "Flore/HerbeNorm", true, 0.55f, 0.34f, 0.35f);
            materiauxFlore[(int)CategorieMateriauFlore.HerbeVerte] =
                CreerMatFlore(shFlore, "Flore_HerbeVerte", "Flore/HerbeVerteAtlas", "Flore/HerbeNorm", true, 0.55f, 0.32f, 0.35f);
        }

        private static Material CreerMatFlore(
            Shader sh, string nom, string cheminDiff, string cheminNorm,
            bool feuillage, float forceNorm, float forceVent, float cutoff)
        {
            Texture2D texDiff = Resources.Load<Texture2D>(cheminDiff);
            if (texDiff == null) return null;
            Texture2D texNorm = Resources.Load<Texture2D>(cheminNorm);

            var mat = new Material(sh) { name = nom, enableInstancing = true };
            mat.SetTexture("_MainTex", texDiff);
            if (texNorm != null) mat.SetTexture("_BumpMap", texNorm);
            mat.SetFloat("_EstFeuillage", feuillage ? 1f : 0f);
            mat.SetFloat("_Cutoff", cutoff);
            mat.SetFloat("_ForceNormale", forceNorm);
            mat.SetFloat("_ForceVent", forceVent);
            mat.SetFloat("_ModeCull", feuillage ? 0f : 2f);
            return mat;
        }

        public void AppliquerQualite(QualiteGraphique3D qualite)
        {
            qualiteCourante = qualite;
        }

        public void Effacer()
        {
            cellulesEnConstruction.Clear();
            lots.Clear();
            typesUtilises.Clear();
            NombreInstancesTotales = 0;
        }

        public void AjouterInstance(
            int groupeId, float u01, float v01, TypeDecorInstancie type,
            Matrix4x4 matrice, Color teinteInstance)
        {
            int cx = Mathf.Clamp(Mathf.FloorToInt(u01 * 2f), 0, 1);
            int cz = Mathf.Clamp(Mathf.FloorToInt(v01 * 2f), 0, 1);
            var cle = new CleCellule { Groupe = groupeId, Cx = cx, Cz = cz, Type = type };
            if (!cellulesEnConstruction.TryGetValue(cle, out TamponCellule tampon))
            {
                tampon = new TamponCellule { Type = type };
                cellulesEnConstruction.Add(cle, tampon);
            }
            tampon.Matrices.Add(matrice);
            tampon.Couleurs.Add(new Vector4(teinteInstance.r, teinteInstance.g, teinteInstance.b, 1f));
        }

        public void FinaliserConstruction(bool sphere, float rayon)
        {
            if (bibliotheque == null)
                bibliotheque = new BibliothequeMaillagesFlore3D();
            if (materiauInstancie == null)
                InitialiserMateriau(null);

            modeSphere = sphere;
            rayonSphere = rayon;
            lots.Clear();
            typesUtilises.Clear();
            NombreInstancesTotales = 0;

            foreach (KeyValuePair<CleCellule, TamponCellule> kv in cellulesEnConstruction)
            {
                TamponCellule t = kv.Value;
                int total = t.Matrices.Count;
                if (total == 0) continue;

                typesUtilises.Add(t.Type);
                NombreInstancesTotales += total;
                bool estBasse = BibliothequeMaillagesFlore3D.EstBasseVegetation(t.Type);

                int offset = 0;
                while (offset < total)
                {
                    int nb = Mathf.Min(MaxInstancesParLot, total - offset);
                    var mats = new Matrix4x4[nb];
                    var cols = new Vector4[nb];
                    Vector3 sommePos = Vector3.zero;
                    for (int i = 0; i < nb; i++)
                    {
                        Matrix4x4 m = t.Matrices[offset + i];
                        mats[i] = m;
                        cols[i] = t.Couleurs[offset + i];
                        sommePos += new Vector3(m.m03, m.m13, m.m23);
                    }
                    Vector3 centre = sommePos / nb;
                    float maxDistSq = 0f;
                    for (int i = 0; i < nb; i++)
                    {
                        Vector3 p = new Vector3(mats[i].m03, mats[i].m13, mats[i].m23);
                        float d2 = (p - centre).sqrMagnitude;
                        if (d2 > maxDistSq) maxDistSq = d2;
                    }

                    var bloc = new MaterialPropertyBlock();
                    bloc.SetVectorArray(IdCouleurInstance, cols);

                    lots.Add(new LotInstancie
                    {
                        Type = t.Type,
                        Matrices = mats,
                        Count = nb,
                        Proprietes = bloc,
                        Centre = centre,
                        Rayon = Mathf.Sqrt(maxDistSq) + 12f,
                        NormaleSurface = (modeSphere && centre.sqrMagnitude > 1e-4f) ? centre.normalized : Vector3.up,
                        EstBasseVeg = estBasse,
                    });
                    offset += nb;
                }
            }
            cellulesEnConstruction.Clear();
        }

        private void LateUpdate()
        {
            if (!actif || lots.Count == 0 || bibliotheque == null) return;
            if (qualiteCourante == QualiteGraphique3D.Bas) return;

            Camera cam = Camera.main;
            if (cam == null) return;
            GeometryUtility.CalculateFrustumPlanes(cam, plansFrustum);
            Vector3 posCam = cam.transform.position;
            float distMax = qualiteCourante == QualiteGraphique3D.Ultra
                ? 540f
                : (qualiteCourante == QualiteGraphique3D.Moyen ? 240f : 360f);
            float distMaxBasse = distMax * 0.62f;
            float seuilLod1Sq = 165f * 165f;
            float seuilHorizon = rayonSphere - 36f;
            float distOmbreMax = qualiteCourante == QualiteGraphique3D.Ultra
                ? 280f
                : (qualiteCourante == QualiteGraphique3D.Moyen ? 120f : 140f);

            for (int i = 0; i < lots.Count; i++)
            {
                LotInstancie lot = lots[i];
                if (lot.Count <= 0) continue;

                float distSq = (lot.Centre - posCam).sqrMagnitude;
                float limDist = (lot.EstBasseVeg ? distMaxBasse : distMax) + lot.Rayon;
                if (distSq > limDist * limDist) continue;

                if (modeSphere)
                {
                    float dotCam = Vector3.Dot(lot.NormaleSurface, posCam);
                    if (dotCam < seuilHorizon - lot.Rayon) continue;
                }

                if (!TestSphereContreFrustum(lot.Centre, lot.Rayon, plansFrustum)) continue;

                float limOmbre = distOmbreMax + lot.Rayon;
                ShadowCastingMode ombres = (!lot.EstBasseVeg
                    && distSq <= limOmbre * limOmbre
                    && BibliothequeMaillagesFlore3D.DoitProjeterOmbre(lot.Type, qualiteCourante))
                    ? ShadowCastingMode.On
                    : ShadowCastingMode.Off;

                CategorieMateriauFlore cat = BibliothequeMaillagesFlore3D.ObtenirCategorieDecor(lot.Type);
                Material matFeuillage = (florePbrDisponible && cat != CategorieMateriauFlore.RocheGlace)
                    ? materiauxFlore[(int)cat]
                    : null;

                if (matFeuillage != null)
                {
                    bool lodLoin = distSq >= seuilLod1Sq;
                    bibliotheque.ObtenirDecorParties(lot.Type, lodLoin, out Mesh meshTronc, out Mesh meshFeuillage, out _);
                    if (meshTronc != null)
                    {
                        Material matEcorce = materiauxFlore[(int)CategorieMateriauFlore.Ecorce] ?? materiauInstancie;
                        Graphics.DrawMeshInstanced(
                            meshTronc, 0, matEcorce, lot.Matrices, lot.Count,
                            lot.Proprietes, ombres, true, 0, cam);
                    }
                    if (meshFeuillage != null)
                    {
                        Graphics.DrawMeshInstanced(
                            meshFeuillage, 0, matFeuillage, lot.Matrices, lot.Count,
                            lot.Proprietes, ombres, true, 0, cam);
                    }
                }
                else if (materiauInstancie != null)
                {
                    Mesh mesh = bibliotheque.ObtenirDecor(lot.Type);
                    if (mesh == null) continue;
                    Graphics.DrawMeshInstanced(
                        mesh, 0, materiauInstancie, lot.Matrices, lot.Count,
                        lot.Proprietes, ombres, true, 0, cam);
                }
            }
        }

        private static bool TestSphereContreFrustum(Vector3 centre, float rayon, Plane[] plans)
        {
            for (int i = 0; i < 6; i++)
            {
                if (plans[i].GetDistanceToPoint(centre) < -rayon)
                    return false;
            }
            return true;
        }

        private void OnDestroy()
        {
            lots.Clear();
            cellulesEnConstruction.Clear();
            bibliotheque?.Dispose();
            bibliotheque = null;
            Detruire(materiauInstancie);
            materiauInstancie = null;
            for (int i = 0; i < materiauxFlore.Length; i++)
            {
                Detruire(materiauxFlore[i]);
                materiauxFlore[i] = null;
            }
            florePbrDisponible = false;
        }

        private static void Detruire(Object o)
        {
            if (o == null) return;
            if (Application.isPlaying) Destroy(o);
            else DestroyImmediate(o);
        }
    }
}
