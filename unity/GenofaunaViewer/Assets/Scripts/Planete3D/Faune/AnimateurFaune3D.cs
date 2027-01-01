// Animateur hybride 3 niveaux LOD pour la faune (Étape 19bis-c) :
// - LOD0 : pool fixe de rigs squelettiques 22 os (`SkinnedMeshRenderer` + IK 2-os)
//          réservé à la créature sélectionnée, aux plus proches (< 55 u) et à la Vitrine Studio 3D.
// - LOD1 : maillages organiques instanciés GPU (`Graphics.DrawMeshInstanced`) avec animation vertex shader.
// - LOD2 : silhouettes organiques légères instanciées GPU pour la vue planète.

using System.Collections.Generic;
using Genofauna.Continent;
using UnityEngine;
using UnityEngine.Rendering;

namespace Genofauna.Planete3D.Faune
{
    public sealed class AnimateurFaune3D : MonoBehaviour
    {
        private const int MaxInstancesParLot = 1023;
        private static readonly int IdCouleurCorps = Shader.PropertyToID("_CouleurCorps");
        private static readonly int IdCouleurDos = Shader.PropertyToID("_CouleurDos");
        private static readonly int IdCouleurVentre = Shader.PropertyToID("_CouleurVentre");
        private static readonly int IdParamsPeau = Shader.PropertyToID("_ParamsPeau");
        private static readonly int IdParamsAnim = Shader.PropertyToID("_ParamsAnim");

        private struct EtatAnimCreature
        {
            public float PhaseMarche;
            public float PhaseAile;
            public float Courbure;
            public float Tete;
            public float Queue;
            public float Roulis;
            public Vector3 DernierePosSol;
            public bool PosInitialisee;
            public int DerniereImage;
        }

        private struct CandidatLod0
        {
            public float DistSq;
            public bool Selectionnee;
            public GfCreature Creature;
            public ProfilMorphologique3D Profil;
            public Vector3 PosBase;
            public Quaternion RotBase;
            public Color CCorps;
            public Color CDos;
            public Color CVentre;
            public float Emissif;
            public bool EnVol;
            public bool DansEau;
            public float PhaseMarche;
            public float PhaseAile;
            public float Courbure;
            public float Tete;
            public float Queue;
        }

        private sealed class TamponLotInstancie
        {
            public JeuMaillagesCreature Jeu;
            public int Lod;
            public readonly Matrix4x4[] Matrices = new Matrix4x4[MaxInstancesParLot];
            public readonly Vector4[] Corps = new Vector4[MaxInstancesParLot];
            public readonly Vector4[] Dos = new Vector4[MaxInstancesParLot];
            public readonly Vector4[] Ventre = new Vector4[MaxInstancesParLot];
            public readonly Vector4[] Peau = new Vector4[MaxInstancesParLot];
            public readonly Vector4[] Anim = new Vector4[MaxInstancesParLot];
            public readonly MaterialPropertyBlock Props = new MaterialPropertyBlock();
            public int Count;
            public Vector3 Centre;
            public float Rayon;
            public Vector3 Normale;
        }

        private Material materiauFaune;
        private CacheMaillagesFaune3D cache;
        private readonly List<SqueletteCreature3D> poolRigs = new List<SqueletteCreature3D>(40);
        private SqueletteCreature3D rigVitrine;

        private readonly Dictionary<ulong, EtatAnimCreature> etatsAnim = new Dictionary<ulong, EtatAnimCreature>(1024);
        private readonly List<ulong> clesPerimees = new List<ulong>(128);
        private readonly List<CandidatLod0> candidatsLod0 = new List<CandidatLod0>(64);
        private readonly Dictionary<(ulong sig, int lod), TamponLotInstancie> lotsMap =
            new Dictionary<(ulong, int), TamponLotInstancie>(32);
        private readonly List<TamponLotInstancie> poolLots = new List<TamponLotInstancie>(32);
        private readonly List<TamponLotInstancie> lotsActifs = new List<TamponLotInstancie>(32);
        private readonly Plane[] plansFrustum = new Plane[6];

        private int compteurImages;
        private int maxRigsLod0 = 20;
        private float seuilLod0 = 72f;
        private QualiteGraphique3D qualiteCourante = QualiteGraphique3D.Eleve;
        private bool modeSphere;
        private float rayonSphere = 255f;
        private bool enVitrineSolo;

        public int MaxRigsLod0 => maxRigsLod0;
        public int NbRigsLod0Actifs { get; private set; }
        public int NbInstancesLod1 { get; private set; }
        public int NbInstancesLod2 { get; private set; }
        public int NbMaillagesEnCache => cache != null ? cache.NombreEntrees : 0;

        public void Initialiser()
        {
            if (cache == null) cache = new CacheMaillagesFaune3D();
            if (materiauFaune == null)
            {
                Shader sh = Shader.Find("Genofauna/FaunePBR");
                if (sh != null && sh.isSupported)
                {
                    materiauFaune = new Material(sh) { name = "FaunePBR", enableInstancing = true };
                }
            }
            AssurerPoolRigs();
        }

        public void AppliquerQualite(QualiteGraphique3D qualite)
        {
            qualiteCourante = qualite;
            switch (qualite)
            {
                case QualiteGraphique3D.Bas: maxRigsLod0 = 8; seuilLod0 = 45f; break;
                case QualiteGraphique3D.Moyen: maxRigsLod0 = 14; seuilLod0 = 60f; break;
                case QualiteGraphique3D.Ultra: maxRigsLod0 = 44; seuilLod0 = 120f; break;
                default: maxRigsLod0 = 20; seuilLod0 = 72f; break;
            }
            AssurerPoolRigs();
        }

        private void AssurerPoolRigs()
        {
            if (materiauFaune == null) return;
            while (poolRigs.Count < maxRigsLod0)
                poolRigs.Add(new SqueletteCreature3D(transform, $"RigLOD0_{poolRigs.Count}", materiauFaune));
            if (rigVitrine == null)
                rigVitrine = new SqueletteCreature3D(transform, "RigVitrineSolo", materiauFaune);
        }

        public void Effacer()
        {
            for (int i = 0; i < poolRigs.Count; i++) poolRigs[i].Cacher();
            rigVitrine?.Cacher();
            lotsActifs.Clear();
            lotsMap.Clear();
            candidatsLod0.Clear();
            NbRigsLod0Actifs = 0;
            NbInstancesLod1 = 0;
            NbInstancesLod2 = 0;
        }

        public void DebutFrame(bool sphere, float rayon)
        {
            Initialiser();
            enVitrineSolo = false;
            modeSphere = sphere;
            rayonSphere = rayon;
            compteurImages++;
            candidatsLod0.Clear();
            lotsActifs.Clear();
            lotsMap.Clear();
            NbInstancesLod1 = 0;
            NbInstancesLod2 = 0;
            rigVitrine?.Cacher();
        }

        public void SoumettreCreature(
            int rangIlot,
            in GfCreature c,
            Vector3 posSol,
            Vector3 posC,
            Vector3 estC,
            Vector3 nordC,
            Vector3 hautC,
            Vector3 posCamera,
            float seuilLodDetailSq,
            float dt,
            float tempsHorloge,
            Color cCorps, Color cDos, Color cVentre,
            float emissif,
            bool dansEau,
            bool selectionnee)
        {
            if (cache == null || materiauFaune == null) return;

            ulong cle = ((ulong)(uint)rangIlot << 48) | c.Id;
            if (!etatsAnim.TryGetValue(cle, out EtatAnimCreature anim))
            {
                anim = new EtatAnimCreature
                {
                    PhaseMarche = (c.Id % 628) * 0.01f,
                    PhaseAile = (c.Id % 314) * 0.02f,
                };
            }

            ProfilMorphologique3D profil = MorphologieCreature3D.Construire(in c);
            float hVol = Mathf.Max(0f, c.HauteurVol);
            bool enVol = hVol > 0.35f;
            float vit = Mathf.Clamp(c.Vitesse, 0f, 18f);
            float vitFact = Mathf.Clamp01(vit / 7.5f);
            float echelle = Mathf.Max(0.35f, c.Rayon);
            SqueletteCreature3D.CalculerParametresFoulee(in profil, vit, out float facteurMarche, out float ampFoule, out _);

            if (dt > 0f)
            {
                bool marcheTerrestre = !enVol && !dansEau
                    && profil.Archetype != ArchetypeLocomotion.Nageur
                    && profil.Archetype != ArchetypeLocomotion.Rampant;

                if (marcheTerrestre)
                {
                    float distReelle = vit * dt;
                    if (anim.PosInitialisee)
                    {
                        float dMag = (posSol - anim.DernierePosSol).magnitude;
                        if (dMag <= Mathf.Max(6f, vit * dt * 3.5f + 2f))
                            distReelle = dMag;
                    }
                    // Légère avancée de phase lors des rotations sur place.
                    distReelle += Mathf.Abs(c.VitesseAngulaire) * 0.40f * echelle * dt;
                    float ampPhase = Mathf.Max(0.28f, ampFoule);
                    float dPhase = (Mathf.PI * SqueletteCreature3D.DutyStance * distReelle) / (ampPhase * echelle);
                    anim.PhaseMarche = (anim.PhaseMarche + Mathf.Clamp(dPhase, 0f, 2.2f)) % (Mathf.PI * 200f);
                }
                else
                {
                    float freq = vit > 0.2f ? (1.8f + vit * 1.1f) : 0.45f;
                    anim.PhaseMarche = (anim.PhaseMarche + Mathf.Min(freq * dt, 2.2f)) % (Mathf.PI * 200f);
                }

                float k = 1f - Mathf.Exp(-9f * dt);
                anim.Roulis = Mathf.Lerp(anim.Roulis, Mathf.Clamp(-c.VitesseAngulaire * (enVol ? 0.42f : 0.22f), -0.5f, 0.5f), k);
                anim.Courbure = Mathf.Lerp(anim.Courbure, Mathf.Clamp(-c.VitesseAngulaire * 0.35f, -0.55f, 0.55f), k);
                anim.Tete = Mathf.Lerp(anim.Tete, Mathf.Clamp(c.VitesseAngulaire * 0.28f, -0.45f, 0.45f), k);
                anim.Queue = Mathf.Lerp(anim.Queue, Mathf.Clamp(-c.VitesseAngulaire * 0.50f, -0.75f, 0.75f), k);
                float vitAile = enVol ? (hVol > 4.5f && c.Effort < 0.45f ? 2.0f : (7.8f + 3.4f * vitFact)) : 0f;
                anim.PhaseAile = (anim.PhaseAile + vitAile * dt) % (Mathf.PI * 200f);
                anim.DernierePosSol = posSol;
                anim.PosInitialisee = true;
            }
            else if (!anim.PosInitialisee)
            {
                anim.DernierePosSol = posSol;
                anim.PosInitialisee = true;
            }
            anim.DerniereImage = compteurImages;
            etatsAnim[cle] = anim;

            Vector3 fwd = (estC * Mathf.Cos(c.Orientation) + nordC * Mathf.Sin(c.Orientation)).normalized;
            if (fwd.sqrMagnitude < 1e-4f) fwd = nordC;
            Quaternion rotBase = Quaternion.LookRotation(fwd, hautC) * Quaternion.AngleAxis(anim.Roulis * Mathf.Rad2Deg, Vector3.forward);

            float distSq = (posC - posCamera).sqrMagnitude;
            float seuilLod0Sq = seuilLod0 * seuilLod0;

            if (selectionnee || distSq <= seuilLod0Sq)
            {
                candidatsLod0.Add(new CandidatLod0
                {
                    DistSq = selectionnee ? -1f : distSq,
                    Selectionnee = selectionnee,
                    Creature = c,
                    Profil = profil,
                    PosBase = enVol || dansEau ? posC : posSol,
                    RotBase = rotBase,
                    CCorps = cCorps,
                    CDos = cDos,
                    CVentre = cVentre,
                    Emissif = emissif,
                    EnVol = enVol,
                    DansEau = dansEau,
                    PhaseMarche = anim.PhaseMarche,
                    PhaseAile = anim.PhaseAile,
                    Courbure = anim.Courbure,
                    Tete = anim.Tete,
                    Queue = anim.Queue,
                });
            }
            else
            {
                int lod = distSq <= seuilLodDetailSq ? 1 : 2;
                float modeAnim = enVol ? 2f : (dansEau || profil.Archetype == ArchetypeLocomotion.Nageur ? 1f : 0f);
                float paramY = modeAnim < 0.5f ? facteurMarche : vitFact;
                float paramZ = modeAnim > 1.5f ? anim.PhaseAile : ampFoule;
                Vector3 posInst = enVol || dansEau ? posC : posSol;
                AjouterInstance(in profil, lod, posInst, rotBase, echelle,
                    cCorps, cDos, cVentre, emissif, anim.PhaseMarche, paramY, paramZ, modeAnim);
            }
        }

        public void FinFrame(float tempsHorloge)
        {
            if (candidatsLod0.Count > 1)
                candidatsLod0.Sort((a, b) => a.DistSq.CompareTo(b.DistSq));

            int nbRigs = Mathf.Min(candidatsLod0.Count, maxRigsLod0);
            for (int i = 0; i < nbRigs; i++)
            {
                CandidatLod0 cand = candidatsLod0[i];
                JeuMaillagesCreature jeu = cache.Obtenir(in cand.Profil);
                poolRigs[i].AppliquerPose(
                    jeu, in cand.Profil, in cand.Creature,
                    cand.PosBase, cand.RotBase, Mathf.Max(0.35f, cand.Creature.Rayon),
                    cand.PhaseMarche, cand.PhaseAile, cand.Courbure, cand.Tete, cand.Queue,
                    tempsHorloge, cand.CCorps, cand.CDos, cand.CVentre, cand.Emissif,
                    cand.EnVol, cand.DansEau, cand.Selectionnee);
            }
            for (int i = nbRigs; i < poolRigs.Count; i++)
                poolRigs[i].Cacher();
            NbRigsLod0Actifs = nbRigs;

            // Surplus au-delà du budget LOD0 -> basculé proprement en LOD1 GPU Instancing.
            for (int i = nbRigs; i < candidatsLod0.Count; i++)
            {
                CandidatLod0 cand = candidatsLod0[i];
                float vitFact = Mathf.Clamp01(cand.Creature.Vitesse / 7.5f);
                float modeAnim = cand.EnVol ? 2f : (cand.DansEau || cand.Profil.Archetype == ArchetypeLocomotion.Nageur ? 1f : 0f);
                SqueletteCreature3D.CalculerParametresFoulee(in cand.Profil, cand.Creature.Vitesse, out float facteurMarche, out float ampFoule, out _);
                float paramY = modeAnim < 0.5f ? facteurMarche : vitFact;
                float paramZ = modeAnim > 1.5f ? cand.PhaseAile : ampFoule;
                AjouterInstance(in cand.Profil, 1, cand.PosBase, cand.RotBase, Mathf.Max(0.35f, cand.Creature.Rayon),
                    cand.CCorps, cand.CDos, cand.CVentre, cand.Emissif, cand.PhaseMarche, paramY, paramZ, modeAnim);
            }

            // Finalise les PropertyBlocks et sphères englobantes des lots GPU.
            for (int i = 0; i < lotsActifs.Count; i++)
            {
                TamponLotInstancie lot = lotsActifs[i];
                int n = lot.Count;
                if (n <= 0) continue;
                Vector3 somme = Vector3.zero;
                for (int k = 0; k < n; k++)
                    somme += new Vector3(lot.Matrices[k].m03, lot.Matrices[k].m13, lot.Matrices[k].m23);
                Vector3 centre = somme / n;
                float maxD2 = 0f;
                for (int k = 0; k < n; k++)
                {
                    Vector3 p = new Vector3(lot.Matrices[k].m03, lot.Matrices[k].m13, lot.Matrices[k].m23);
                    float d2 = (p - centre).sqrMagnitude;
                    if (d2 > maxD2) maxD2 = d2;
                }
                lot.Centre = centre;
                lot.Rayon = Mathf.Sqrt(maxD2) + 8f;
                lot.Normale = (modeSphere && centre.sqrMagnitude > 1e-4f) ? centre.normalized : Vector3.up;

                lot.Props.SetVectorArray(IdCouleurCorps, lot.Corps);
                lot.Props.SetVectorArray(IdCouleurDos, lot.Dos);
                lot.Props.SetVectorArray(IdCouleurVentre, lot.Ventre);
                lot.Props.SetVectorArray(IdParamsPeau, lot.Peau);
                lot.Props.SetVectorArray(IdParamsAnim, lot.Anim);
            }

            if (compteurImages % 120 == 0 && etatsAnim.Count > 0)
            {
                clesPerimees.Clear();
                foreach (KeyValuePair<ulong, EtatAnimCreature> kv in etatsAnim)
                {
                    if (compteurImages - kv.Value.DerniereImage > 90) clesPerimees.Add(kv.Key);
                }
                for (int i = 0; i < clesPerimees.Count; i++) etatsAnim.Remove(clesPerimees[i]);
            }
        }

        public void DessinerVitrineSolo(
            in GfCreature c, float angleSocleRad, float tempsHorloge,
            Color cCorps, Color cDos, Color cVentre, bool enVol, bool dansEau)
        {
            Initialiser();
            if (rigVitrine == null || cache == null) return;
            enVitrineSolo = true;
            for (int i = 0; i < poolRigs.Count; i++) poolRigs[i].Cacher();
            lotsActifs.Clear();

            ProfilMorphologique3D profil = MorphologieCreature3D.Construire(in c);
            JeuMaillagesCreature jeu = cache.Obtenir(in profil);
            float echelle = Mathf.Max(0.75f, c.Rayon);
            SqueletteCreature3D.CalculerParametresFoulee(in profil, c.Vitesse, out _, out float ampFoule, out _);
            float freqVitrine;
            if (!enVol && !dansEau && profil.Archetype != ArchetypeLocomotion.Nageur && profil.Archetype != ArchetypeLocomotion.Rampant)
            {
                float ampPhase = Mathf.Max(0.28f, ampFoule);
                freqVitrine = c.Vitesse > 0.12f ? (Mathf.PI * SqueletteCreature3D.DutyStance * c.Vitesse) / (ampPhase * echelle) : 0f;
            }
            else
            {
                freqVitrine = c.Vitesse > 0.2f ? (2.2f + c.Vitesse * 0.7f) : 0.6f;
            }
            float phaseM = tempsHorloge * freqVitrine;
            float phaseA = tempsHorloge * 7.2f;
            Vector3 pos = Vector3.up * (enVol ? Mathf.Max(0.8f, c.HauteurVol) : (dansEau ? 0.6f : 0.02f));
            Quaternion rot = Quaternion.Euler(0f, angleSocleRad * Mathf.Rad2Deg, 0f);

            rigVitrine.AppliquerPose(
                jeu, in profil, in c, pos, rot, echelle,
                phaseM, phaseA, 0f, Mathf.Sin(tempsHorloge * 1.1f) * 0.14f, 0f,
                tempsHorloge, cCorps, cDos, cVentre, 0f, enVol, dansEau, false);
            NbRigsLod0Actifs = 1;
        }

        private void AjouterInstance(
            in ProfilMorphologique3D profil, int lod, Vector3 pos, Quaternion rot, float echelle,
            Color cCorps, Color cDos, Color cVentre, float emissif,
            float phaseMarche, float vitFact, float phaseAile, float modeAnim)
        {
            var cle = (profil.Signature.Cle, lod);
            if (!lotsMap.TryGetValue(cle, out TamponLotInstancie lot) || lot.Count >= MaxInstancesParLot)
            {
                if (lotsActifs.Count < poolLots.Count)
                {
                    lot = poolLots[lotsActifs.Count];
                }
                else
                {
                    lot = new TamponLotInstancie();
                    poolLots.Add(lot);
                }
                lot.Jeu = cache.Obtenir(in profil);
                lot.Lod = lod;
                lot.Count = 0;
                lotsActifs.Add(lot);
                lotsMap[cle] = lot;
            }

            int i = lot.Count;
            lot.Matrices[i] = Matrix4x4.TRS(pos, rot, Vector3.one * echelle);
            lot.Corps[i] = new Vector4(cCorps.r, cCorps.g, cCorps.b, 1f);
            lot.Dos[i] = new Vector4(cDos.r, cDos.g, cDos.b, 1f);
            lot.Ventre[i] = new Vector4(cVentre.r, cVentre.g, cVentre.b, 1f);
            lot.Peau[i] = new Vector4((float)profil.TypePeau, profil.Motif, profil.VisionNocturne, emissif);
            lot.Anim[i] = new Vector4(phaseMarche, vitFact, phaseAile, modeAnim);
            lot.Count = i + 1;

            if (lod == 1) NbInstancesLod1++;
            else NbInstancesLod2++;
        }

        private void LateUpdate()
        {
            if (enVitrineSolo || lotsActifs.Count == 0 || materiauFaune == null) return;
            Camera cam = Camera.main;
            if (cam == null) return;

            GeometryUtility.CalculateFrustumPlanes(cam, plansFrustum);
            Vector3 posCam = cam.transform.position;
            float seuilHorizon = rayonSphere - 44f;

            for (int i = 0; i < lotsActifs.Count; i++)
            {
                TamponLotInstancie lot = lotsActifs[i];
                if (lot.Count <= 0 || lot.Jeu == null) continue;
                if (modeSphere && Vector3.Dot(lot.Normale, posCam) < seuilHorizon - lot.Rayon) continue;

                bool visible = true;
                for (int p = 0; p < 6; p++)
                {
                    if (plansFrustum[p].GetDistanceToPoint(lot.Centre) < -lot.Rayon)
                    {
                        visible = false;
                        break;
                    }
                }
                if (!visible) continue;

                Mesh mesh = lot.Lod == 1 ? lot.Jeu.MeshLod1Instancie : lot.Jeu.MeshLod2Instancie;
                if (mesh == null) continue;
                ShadowCastingMode ombres = (lot.Lod == 1 && qualiteCourante >= QualiteGraphique3D.Moyen)
                    ? ShadowCastingMode.On
                    : ShadowCastingMode.Off;

                Graphics.DrawMeshInstanced(
                    mesh, 0, materiauFaune, lot.Matrices, lot.Count,
                    lot.Props, ombres, true, 0, cam);
            }
        }

        private void OnDestroy()
        {
            for (int i = 0; i < poolRigs.Count; i++) poolRigs[i]?.Detruire();
            poolRigs.Clear();
            rigVitrine?.Detruire();
            rigVitrine = null;
            cache?.Dispose();
            cache = null;
            if (materiauFaune != null)
            {
                if (Application.isPlaying) Destroy(materiauFaune);
                else DestroyImmediate(materiauFaune);
                materiauFaune = null;
            }
        }
    }
}
