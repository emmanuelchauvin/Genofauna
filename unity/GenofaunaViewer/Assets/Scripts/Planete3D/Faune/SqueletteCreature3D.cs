// Rig hiérarchique animé à 22 os pour les créatures `LOD0` et la Vitrine Studio
// 3D (Étape 19bis-c) : colonne ondulante, respiration, cou/tête orientés,
// mâchoire articulée, queue dynamique, ailes repliables/battantes, nage caudale
// et cinématique inverse (IK) analytique 2-os sur les membres.

using Genofauna.Continent;
using UnityEngine;

namespace Genofauna.Planete3D.Faune
{
    public sealed class SqueletteCreature3D
    {
        private static readonly int IdCouleurCorps = Shader.PropertyToID("_CouleurCorps");
        private static readonly int IdCouleurDos = Shader.PropertyToID("_CouleurDos");
        private static readonly int IdCouleurVentre = Shader.PropertyToID("_CouleurVentre");
        private static readonly int IdParamsPeau = Shader.PropertyToID("_ParamsPeau");
        private static readonly int IdParamsAnim = Shader.PropertyToID("_ParamsAnim");

        public readonly GameObject RacineObjet;
        public readonly Transform[] Os;
        public readonly SkinnedMeshRenderer Renderer;
        public readonly MaterialPropertyBlock Proprietes;
        public SignatureMorphologique3D SignatureActuelle;
        public bool Actif => RacineObjet != null && RacineObjet.activeSelf;

        public const float DutyStance = 0.56f;

        private Vector3[] posRest = System.Array.Empty<Vector3>();
        private JeuMaillagesCreature jeuActuel;

        /// <summary>
        /// Cycle de pas asymétrique sans glissement :
        /// - appui au sol (`u < DutyStance`) : balayage linéaire arrière `+1 → -1`, pied posé (`lift = 0`) ;
        /// - phase aérienne (`u >= DutyStance`) : retour lissé `-1 → +1` avec levée sinusoïdale (`lift ∈ [0..1]`).
        /// </summary>
        public static void CalculerCyclePas(float phase, out float swingNorm, out float liftNorm)
        {
            float u = Mathf.Repeat(phase / (Mathf.PI * 2f), 1f);
            if (u < DutyStance)
            {
                float t = u / DutyStance;
                swingNorm = 1f - 2f * t;
                liftNorm = 0f;
            }
            else
            {
                float t = (u - DutyStance) / (1f - DutyStance);
                float s = t * t * (3f - 2f * t);
                swingNorm = -1f + 2f * s;
                liftNorm = Mathf.Sin(t * Mathf.PI);
            }
        }

        public static Vector3 CalculerPoleMembre(ArchetypeLocomotion archetype, float cote, bool estAvant, bool ecarte)
        {
            if (ecarte)
                return new Vector3(cote, 0.72f, 0f);
            if (archetype == ArchetypeLocomotion.Volant)
                return new Vector3(0f, 0.20f, -1f);
            if (archetype == ArchetypeLocomotion.Bipede)
                return new Vector3(0f, 0.25f, 1f);
            return estAvant ? new Vector3(0f, 0.20f, -1f) : new Vector3(0f, 0.25f, 1f);
        }

        public static void CalculerParametresFoulee(
            in ProfilMorphologique3D p, float vitesse,
            out float facteurMarche, out float ampFoule, out float leve)
        {
            facteurMarche = Mathf.SmoothStep(0f, 1f, Mathf.Clamp01((vitesse - 0.12f) / 2.2f));
            float facteurSprint = Mathf.Clamp01((vitesse - 2.5f) / 5.5f);
            float echGarde = Mathf.Clamp(p.GardeAuSol, 0.65f, 1.30f);
            ampFoule = facteurMarche * Mathf.Lerp(0.46f, 0.64f, facteurSprint) * echGarde;
            leve = facteurMarche * Mathf.Lerp(0.30f, 0.44f, facteurSprint) * echGarde;
        }

        public SqueletteCreature3D(Transform parent, string nom, Material matPartage)
        {
            RacineObjet = new GameObject(nom);
            RacineObjet.transform.SetParent(parent, false);
            Os = new Transform[IndicesOsFaune.NombreOs];
            for (int i = 0; i < IndicesOsFaune.NombreOs; i++)
            {
                var go = new GameObject(IndicesOsFaune.Noms[i]);
                int p = IndicesOsFaune.Parents[i];
                go.transform.SetParent(p >= 0 ? Os[p] : RacineObjet.transform, false);
                Os[i] = go.transform;
            }

            var meshGo = new GameObject("Maillage");
            meshGo.transform.SetParent(RacineObjet.transform, false);
            Renderer = meshGo.AddComponent<SkinnedMeshRenderer>();
            Renderer.sharedMaterial = matPartage;
            Renderer.bones = Os;
            Renderer.rootBone = Os[IndicesOsFaune.Racine];
            Renderer.updateWhenOffscreen = false;
            Renderer.localBounds = new Bounds(new Vector3(0f, 1.0f, 0f), new Vector3(8f, 6f, 10f));

            Proprietes = new MaterialPropertyBlock();
            RacineObjet.SetActive(false);
        }

        /// <summary>
        /// Résolution analytique exacte de cinématique inverse 2-os (loi des cosinus),
        /// garantie sans NaN et respectant la direction de pôle (`dirPole`).
        /// </summary>
        public static Vector3 ResoudreIk2Os(
            Vector3 hanche, Vector3 ciblePied, float longCuisse, float longTibia, Vector3 dirPole)
        {
            float l1 = Mathf.Max(0.01f, longCuisse);
            float l2 = Mathf.Max(0.01f, longTibia);
            Vector3 vers = ciblePied - hanche;
            float distRaw = vers.magnitude;
            if (distRaw < 1e-4f)
            {
                Vector3 upRef = dirPole.sqrMagnitude > 1e-5f ? dirPole.normalized : Vector3.forward;
                return hanche + upRef * l1;
            }

            float minDist = Mathf.Abs(l1 - l2) + 0.005f;
            float maxDist = (l1 + l2) - 0.005f;
            float dist = Mathf.Clamp(distRaw, minDist, maxDist);
            Vector3 dir = vers / distRaw;

            float cosA = Mathf.Clamp((l1 * l1 + dist * dist - l2 * l2) / (2f * l1 * dist), -1f, 1f);
            float sinA = Mathf.Sqrt(Mathf.Max(0f, 1f - cosA * cosA));

            Vector3 poleProj = dirPole - dir * Vector3.Dot(dirPole, dir);
            if (poleProj.sqrMagnitude < 1e-5f)
            {
                Vector3 fallback = Mathf.Abs(dir.y) < 0.9f ? Vector3.up : Vector3.forward;
                poleProj = Vector3.Cross(dir, fallback);
            }
            poleProj.Normalize();

            return hanche + dir * (l1 * cosA) + poleProj * (l1 * sinA);
        }

        public void AppliquerPose(
            JeuMaillagesCreature jeu,
            in ProfilMorphologique3D p,
            in GfCreature c,
            Vector3 posBase,
            Quaternion rotBase,
            float echelle,
            float phaseMarche,
            float phaseAile,
            float courbureColonne,
            float lacetTete,
            float lacetQueue,
            float tempsHorloge,
            Color cCorps, Color cDos, Color cVentre, float emissif,
            bool enVol, bool dansEau, bool selectionnee)
        {
            if (jeu == null || jeu.MeshLod0Skinned == null) return;
            if (!RacineObjet.activeSelf) RacineObjet.SetActive(true);

            if (jeuActuel != jeu || Renderer.sharedMesh != jeu.MeshLod0Skinned)
            {
                Renderer.sharedMesh = jeu.MeshLod0Skinned;
                jeuActuel = jeu;
                posRest = jeu.PosOsBind;
                SignatureActuelle = jeu.Signature;
            }

            float ech = Mathf.Max(0.25f, echelle);
            RacineObjet.transform.position = posBase;
            RacineObjet.transform.rotation = rotBase;
            RacineObjet.transform.localScale = Vector3.one * ech;

            float vitFact = Mathf.Clamp01(c.Vitesse / 7.5f);
            bool marcheSol = !enVol && !dansEau
                && p.Archetype != ArchetypeLocomotion.Nageur
                && p.Archetype != ArchetypeLocomotion.Rampant;
            CalculerParametresFoulee(in p, c.Vitesse, out float facteurMarche, out float ampFoule, out float leve);
            if (!marcheSol)
            {
                facteurMarche = 0f;
                ampFoule = 0f;
                leve = 0f;
            }

            float resp = Mathf.Sin(tempsHorloge * (2.6f + 1.8f * Mathf.Clamp01(c.Fatigue)) + (c.Id % 31)) * 0.035f;
            float rebond = enVol
                ? Mathf.Sin(phaseAile) * 0.08f
                : (dansEau
                    ? Mathf.Sin(phaseMarche * 1.4f) * 0.04f
                    : (p.Archetype == ArchetypeLocomotion.Rampant ? 0f : Mathf.Sin(phaseMarche * 2f) * 0.065f * facteurMarche));
            float decalageLat = marcheSol
                ? Mathf.Sin(phaseMarche) * (p.Archetype == ArchetypeLocomotion.Bipede ? 0.055f : 0.028f) * facteurMarche
                : 0f;
            float rollCorps = marcheSol
                ? Mathf.Sin(phaseMarche) * (p.Archetype == ArchetypeLocomotion.Bipede ? 6.5f : 3.5f) * facteurMarche
                : 0f;
            float yawMarche = marcheSol ? Mathf.Sin(phaseMarche) * 5.5f * facteurMarche : 0f;
            float stabTete = marcheSol ? Mathf.Sin(phaseMarche * 2f) * 3.5f * facteurMarche : 0f;
            float embuscade = (c.Camouflage > 0.25f && c.Vitesse < 2.2f && !enVol && !dansEau) ? -0.16f * c.Camouflage : 0f;

            // Réinitialise les positions/rotations locales au repos avant d'appliquer l'animation.
            Vector3 offsetY = new Vector3(0f, rebond + resp + embuscade, 0f);
            Os[IndicesOsFaune.Racine].localPosition = Vector3.zero;
            Os[IndicesOsFaune.Racine].localRotation = Quaternion.identity;

            // Colonne vertébrale ondulante + transfert de poids latéral / roulis naturel.
            float ondNage = (p.Archetype == ArchetypeLocomotion.Nageur || dansEau) ? Mathf.Sin(phaseMarche * 1.6f) * (0.14f + 0.16f * vitFact) : 0f;
            float ondRamp = p.Archetype == ArchetypeLocomotion.Rampant ? Mathf.Sin(phaseMarche * 1.4f) * 0.24f * (0.4f + vitFact) : 0f;
            float bend = courbureColonne * 0.45f + ondNage + ondRamp;

            Vector3 offsetBassin = offsetY + new Vector3(decalageLat, 0f, 0f);
            Vector3 offsetThorax = offsetY + new Vector3(-decalageLat * 0.65f - bend * 0.05f, resp, 0f);

            Os[IndicesOsFaune.Bassin].localPosition = posRest[IndicesOsFaune.Bassin] + offsetBassin;
            Os[IndicesOsFaune.Bassin].localRotation = Quaternion.Euler(0f, bend * 18f + yawMarche, rollCorps);

            Os[IndicesOsFaune.Colonne].position = RacineObjet.transform.TransformPoint(posRest[IndicesOsFaune.Colonne] + offsetY + new Vector3(bend * 0.06f, resp * 0.5f, 0f));
            Os[IndicesOsFaune.Colonne].rotation = rotBase * Quaternion.Euler(0f, bend * 10f, rollCorps * 0.4f);

            Os[IndicesOsFaune.Thorax].position = RacineObjet.transform.TransformPoint(posRest[IndicesOsFaune.Thorax] + offsetThorax);
            Os[IndicesOsFaune.Thorax].rotation = rotBase * Quaternion.Euler(0f, -bend * 14f - yawMarche * 0.7f, -rollCorps * 0.55f);

            // Cou & tête orientés (baisse en construction de nid ou fatigue + légère stabilisation de pas).
            float baisseTete = Mathf.Clamp01(c.Fatigue) * 14f + (c.ActionNiche >= 0.72f ? 22f : 0f);
            float yawTeteDeg = Mathf.Clamp(lacetTete * Mathf.Rad2Deg, -28f, 28f);
            Os[IndicesOsFaune.Cou].position = RacineObjet.transform.TransformPoint(posRest[IndicesOsFaune.Cou] + offsetY);
            Os[IndicesOsFaune.Cou].rotation = rotBase * Quaternion.Euler(baisseTete * 0.5f - stabTete * 0.5f, yawTeteDeg * 0.45f, 0f);

            Os[IndicesOsFaune.Tete].position = RacineObjet.transform.TransformPoint(posRest[IndicesOsFaune.Tete] + offsetY + new Vector3(0f, -baisseTete * 0.008f, 0f));
            Os[IndicesOsFaune.Tete].rotation = rotBase * Quaternion.Euler(baisseTete + stabTete, yawTeteDeg, 0f);

            // Mâchoire articulée (cri, chasse, transport nourriture).
            float ouvMach = (c.Machoire > 0.08f ? (6f + 16f * (0.5f + 0.5f * Mathf.Sin(tempsHorloge * (3f + 8f * c.Effort) + c.Id))) : 0f)
                + Mathf.Clamp01(c.Cri) * 18f
                + (c.EnergieTransportee > 0.05f ? 10f : 0f);
            Os[IndicesOsFaune.Machoire].position = RacineObjet.transform.TransformPoint(posRest[IndicesOsFaune.Machoire] + offsetY);
            Os[IndicesOsFaune.Machoire].rotation = Os[IndicesOsFaune.Tete].rotation * Quaternion.Euler(ouvMach, 0f, 0f);

            // Queue dynamique 3 segments.
            float ampQ = p.Archetype == ArchetypeLocomotion.Nageur ? (20f + 22f * vitFact) : (8f + 14f * vitFact);
            float fQ = p.Archetype == ArchetypeLocomotion.Nageur ? 1.6f : 1.0f;
            float qYaw1 = Mathf.Sin(phaseMarche * fQ - 0.6f) * ampQ + lacetQueue * 22f;
            float qYaw2 = Mathf.Sin(phaseMarche * fQ - 1.4f) * ampQ * 1.25f + lacetQueue * 32f;
            float qYaw3 = Mathf.Sin(phaseMarche * fQ - 2.2f) * ampQ * 1.50f + lacetQueue * 42f;
            PoserOsLocal(IndicesOsFaune.Queue1, posRest[IndicesOsFaune.Queue1] + offsetY, Quaternion.Euler(0f, qYaw1, 0f));
            PoserOsLocal(IndicesOsFaune.Queue2, posRest[IndicesOsFaune.Queue2] + offsetY, Quaternion.Euler(0f, qYaw2, 0f));
            PoserOsLocal(IndicesOsFaune.Queue3, posRest[IndicesOsFaune.Queue3] + offsetY, Quaternion.Euler(0f, qYaw3, 0f));

            // Membres locomoteurs avec IK 2-os appariée aux longueurs de repos et cycle sans glissement.
            if (p.Archetype == ArchetypeLocomotion.Bipede || p.Archetype == ArchetypeLocomotion.Quadrupede
                || p.Archetype == ArchetypeLocomotion.ExotiquePrehensile || p.Archetype == ArchetypeLocomotion.Hexapode
                || p.Archetype == ArchetypeLocomotion.Volant)
            {
                bool ecarte = p.Archetype == ArchetypeLocomotion.Hexapode;
                if (p.Archetype == ArchetypeLocomotion.Bipede || p.Archetype == ArchetypeLocomotion.Volant)
                {
                    bool replieVol = p.Archetype == ArchetypeLocomotion.Volant && enVol;
                    AnimerMembreIk(IndicesOsFaune.ArHancheG, IndicesOsFaune.ArGenouG, p, phaseMarche, -1f, false, false, ampFoule, leve, offsetBassin, replieVol);
                    AnimerMembreIk(IndicesOsFaune.ArHancheD, IndicesOsFaune.ArGenouD, p, phaseMarche + Mathf.PI, 1f, false, false, ampFoule, leve, offsetBassin, replieVol);
                }
                else if (ecarte)
                {
                    // Tripode alterné : Groupe A (AvG, SupD, ArG) / Groupe B (AvD, SupG, ArD).
                    Vector3 offsetMil = 0.5f * (offsetBassin + offsetThorax);
                    AnimerMembreIk(IndicesOsFaune.AvHancheG, IndicesOsFaune.AvGenouG, p, phaseMarche, -1f, true, true, ampFoule, leve, offsetThorax, false);
                    AnimerMembreIk(IndicesOsFaune.AvHancheD, IndicesOsFaune.AvGenouD, p, phaseMarche + Mathf.PI, 1f, true, true, ampFoule, leve, offsetThorax, false);
                    AnimerMembreIk(IndicesOsFaune.ArHancheG, IndicesOsFaune.ArGenouG, p, phaseMarche, -1f, false, true, ampFoule, leve, offsetBassin, false);
                    AnimerMembreIk(IndicesOsFaune.ArHancheD, IndicesOsFaune.ArGenouD, p, phaseMarche + Mathf.PI, 1f, false, true, ampFoule, leve, offsetBassin, false);
                    AnimerMembreIk(IndicesOsFaune.SupBaseG, IndicesOsFaune.SupBoutG, p, phaseMarche + Mathf.PI, -1f, false, true, ampFoule, leve, offsetMil, false);
                    AnimerMembreIk(IndicesOsFaune.SupBaseD, IndicesOsFaune.SupBoutD, p, phaseMarche, 1f, false, true, ampFoule, leve, offsetMil, false);
                }
                else
                {
                    // Quadrupède / ExotiquePrehensile : marche 4 temps qui fusionne en trot diagonal avec la vitesse.
                    float lagDiag = Mathf.Lerp(0.32f * Mathf.PI, 0.08f * Mathf.PI, Mathf.Clamp01((c.Vitesse - 2.5f) / 5.5f));
                    AnimerMembreIk(IndicesOsFaune.AvHancheG, IndicesOsFaune.AvGenouG, p, phaseMarche, -1f, true, false, ampFoule, leve, offsetThorax, false);
                    AnimerMembreIk(IndicesOsFaune.AvHancheD, IndicesOsFaune.AvGenouD, p, phaseMarche + Mathf.PI, 1f, true, false, ampFoule, leve, offsetThorax, false);
                    AnimerMembreIk(IndicesOsFaune.ArHancheG, IndicesOsFaune.ArGenouG, p, phaseMarche + Mathf.PI + lagDiag, -1f, false, false, ampFoule, leve, offsetBassin, false);
                    AnimerMembreIk(IndicesOsFaune.ArHancheD, IndicesOsFaune.ArGenouD, p, phaseMarche + lagDiag, 1f, false, false, ampFoule, leve, offsetBassin, false);
                }
            }

            // Ailes, bras préhensiles ou nageoires pectorales (articulation hiérarchique propre).
            if (p.Archetype == ArchetypeLocomotion.Volant)
            {
                float sA = Mathf.Sin(phaseAile);
                float angleBatt = enVol ? (sA >= 0f ? Mathf.Pow(sA, 0.72f) * 34f : -Mathf.Pow(-sA, 1.25f) * 28f) : -46f;
                float foldY = enVol ? 0f : -42f;
                Quaternion qBaseG = Quaternion.Euler(0f, -foldY, -angleBatt);
                Quaternion qBaseD = Quaternion.Euler(0f, foldY, angleBatt);
                Vector3 pBaseG = posRest[IndicesOsFaune.SupBaseG] + offsetY;
                Vector3 pBaseD = posRest[IndicesOsFaune.SupBaseD] + offsetY;
                Vector3 deltaG = posRest[IndicesOsFaune.SupBoutG] - posRest[IndicesOsFaune.SupBaseG];
                Vector3 deltaD = posRest[IndicesOsFaune.SupBoutD] - posRest[IndicesOsFaune.SupBaseD];
                PoserOsLocal(IndicesOsFaune.SupBaseG, pBaseG, qBaseG);
                PoserOsLocal(IndicesOsFaune.SupBoutG, pBaseG + qBaseG * deltaG, qBaseG * Quaternion.Euler(0f, 0f, -angleBatt * 0.65f));
                PoserOsLocal(IndicesOsFaune.SupBaseD, pBaseD, qBaseD);
                PoserOsLocal(IndicesOsFaune.SupBoutD, pBaseD + qBaseD * deltaD, qBaseD * Quaternion.Euler(0f, 0f, angleBatt * 0.65f));
            }
            else if (p.Archetype == ArchetypeLocomotion.ExotiquePrehensile)
            {
                bool porte = c.EnergieTransportee > 0.05f || c.ActionNiche >= 0.72f;
                float bal = Mathf.Sin(phaseMarche) * 10f * vitFact;
                float avance = porte ? -28f : bal;
                Quaternion qBaseG = Quaternion.Euler(avance, porte ? 16f : 0f, 0f);
                Quaternion qBaseD = Quaternion.Euler(porte ? -28f : -bal, porte ? -16f : 0f, 0f);
                Vector3 pBaseG = posRest[IndicesOsFaune.SupBaseG] + offsetY;
                Vector3 pBaseD = posRest[IndicesOsFaune.SupBaseD] + offsetY;
                Vector3 deltaG = posRest[IndicesOsFaune.SupBoutG] - posRest[IndicesOsFaune.SupBaseG];
                Vector3 deltaD = posRest[IndicesOsFaune.SupBoutD] - posRest[IndicesOsFaune.SupBaseD];
                PoserOsLocal(IndicesOsFaune.SupBaseG, pBaseG, qBaseG);
                PoserOsLocal(IndicesOsFaune.SupBoutG, pBaseG + qBaseG * deltaG, qBaseG * Quaternion.Euler(porte ? -18f : 0f, porte ? 18f : 0f, 0f));
                PoserOsLocal(IndicesOsFaune.SupBaseD, pBaseD, qBaseD);
                PoserOsLocal(IndicesOsFaune.SupBoutD, pBaseD + qBaseD * deltaD, qBaseD * Quaternion.Euler(porte ? -18f : 0f, porte ? -18f : 0f, 0f));
            }
            else if (p.Archetype == ArchetypeLocomotion.Nageur)
            {
                float godille = Mathf.Sin(phaseMarche * 1.45f) * 22f;
                Quaternion qBaseG = Quaternion.Euler(0f, godille, 0f);
                Quaternion qBaseD = Quaternion.Euler(0f, -godille, 0f);
                Vector3 pBaseG = posRest[IndicesOsFaune.SupBaseG] + offsetY;
                Vector3 pBaseD = posRest[IndicesOsFaune.SupBaseD] + offsetY;
                Vector3 deltaG = posRest[IndicesOsFaune.SupBoutG] - posRest[IndicesOsFaune.SupBaseG];
                Vector3 deltaD = posRest[IndicesOsFaune.SupBoutD] - posRest[IndicesOsFaune.SupBaseD];
                PoserOsLocal(IndicesOsFaune.SupBaseG, pBaseG, qBaseG);
                PoserOsLocal(IndicesOsFaune.SupBoutG, pBaseG + qBaseG * deltaG, qBaseG * Quaternion.Euler(0f, godille * 0.45f, 0f));
                PoserOsLocal(IndicesOsFaune.SupBaseD, pBaseD, qBaseD);
                PoserOsLocal(IndicesOsFaune.SupBoutD, pBaseD + qBaseD * deltaD, qBaseD * Quaternion.Euler(0f, -godille * 0.45f, 0f));
            }

            // Propriétés PBR du matériau.
            Proprietes.SetColor(IdCouleurCorps, cCorps);
            Proprietes.SetColor(IdCouleurDos, cDos);
            Proprietes.SetColor(IdCouleurVentre, cVentre);
            Proprietes.SetVector(IdParamsPeau, new Vector4((float)p.TypePeau, p.Motif, p.VisionNocturne, selectionnee ? Mathf.Max(emissif, 0.25f) : emissif));
            Proprietes.SetVector(IdParamsAnim, Vector4.zero);
            Renderer.SetPropertyBlock(Proprietes);
        }

        public Vector3 PositionBoucheMonde()
        {
            if (Os == null || Os.Length <= IndicesOsFaune.Tete) return Vector3.zero;
            return Os[IndicesOsFaune.Tete].position + Os[IndicesOsFaune.Tete].forward * (0.45f * RacineObjet.transform.localScale.x);
        }

        private void PoserOsLocal(int index, Vector3 localPos, Quaternion localRotRelatif)
        {
            Transform tr = Os[index];
            tr.position = RacineObjet.transform.TransformPoint(localPos);
            tr.rotation = RacineObjet.transform.rotation * localRotRelatif;
        }

        private void AnimerMembreIk(
            int osHanche, int osGenou, in ProfilMorphologique3D p,
            float phase, float cote, bool estAvant, bool ecarte,
            float ampFoule, float leve, Vector3 offsetHanche, bool replieVol)
        {
            if (jeuActuel == null || jeuActuel.PosPiedsBind == null
                || jeuActuel.LongCuisseBind == null || jeuActuel.LongTibiaBind == null)
                return;

            Vector3 hRest = posRest[osHanche];
            Vector3 gRest = posRest[osGenou];
            Vector3 piedRest = jeuActuel.PosPiedsBind[osGenou];
            float l1 = jeuActuel.LongCuisseBind[osHanche];
            float l2 = jeuActuel.LongTibiaBind[osGenou];

            Vector3 h = hRest + offsetHanche;
            Vector3 pied;
            if (replieVol)
            {
                pied = piedRest + new Vector3(0f, 0.16f, -0.22f);
            }
            else
            {
                CalculerCyclePas(phase, out float swingNorm, out float liftNorm);
                pied = new Vector3(piedRest.x, piedRest.y + liftNorm * leve, piedRest.z + swingNorm * ampFoule);
            }

            Vector3 pole = CalculerPoleMembre(p.Archetype, cote, estAvant, ecarte);
            Vector3 genou = ResoudreIk2Os(h, pied, l1, l2, pole);

            Vector3 dirCuisseRest = (gRest - hRest).normalized;
            Vector3 dirCuisse = (genou - h).normalized;
            Quaternion qCuisse = (dirCuisseRest.sqrMagnitude > 1e-4f && dirCuisse.sqrMagnitude > 1e-4f)
                ? Quaternion.FromToRotation(dirCuisseRest, dirCuisse)
                : Quaternion.identity;

            Vector3 dirTibiaRest = (piedRest - gRest).normalized;
            Vector3 dirTibia = (pied - genou).normalized;
            Quaternion qTibia = (dirTibiaRest.sqrMagnitude > 1e-4f && dirTibia.sqrMagnitude > 1e-4f)
                ? Quaternion.FromToRotation(dirTibiaRest, dirTibia)
                : Quaternion.identity;

            Os[osHanche].position = RacineObjet.transform.TransformPoint(h);
            Os[osHanche].rotation = RacineObjet.transform.rotation * qCuisse;
            Os[osGenou].position = RacineObjet.transform.TransformPoint(genou);
            Os[osGenou].rotation = RacineObjet.transform.rotation * qTibia;
        }

        public void Cacher()
        {
            if (RacineObjet != null && RacineObjet.activeSelf)
                RacineObjet.SetActive(false);
        }

        public void Detruire()
        {
            if (RacineObjet == null) return;
            if (Application.isPlaying) Object.Destroy(RacineObjet);
            else Object.DestroyImmediate(RacineObjet);
        }
    }
}
