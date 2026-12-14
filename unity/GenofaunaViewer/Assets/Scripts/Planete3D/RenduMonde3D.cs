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
        private Mesh maillageSurcouche;

        private readonly List<Vector3> oSom = new List<Vector3>(196608);
        private readonly List<Vector3> oNor = new List<Vector3>(196608);
        private readonly List<Color> oCol = new List<Color>(196608);
        private readonly List<Vector2> oUv = new List<Vector2>(196608);
        private readonly List<int> oIdx = new List<int>(393216);

        private readonly List<Vector3> sSom = new List<Vector3>(8192);
        private readonly List<Color> sCol = new List<Color>(8192);
        private readonly List<int> sIdx = new List<int>(16384);

        private readonly Dictionary<ulong, EtatAnim> anims = new Dictionary<ulong, EtatAnim>(2048);
        private readonly List<ulong> clesPerimees = new List<ulong>(256);
        private int compteurImages;

        private static readonly Color[] PaletteOrigine =
        {
            new Color(0.95f, 0.78f, 0.24f), // savane
            new Color(0.28f, 0.85f, 0.44f), // foret
            new Color(0.36f, 0.74f, 0.98f), // polaire
            new Color(0.95f, 0.46f, 0.24f), // aride
        };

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
            anims.Clear();
            if (maillageOpaque != null) maillageOpaque.Clear();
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

            compteurImages++;
            float dt = Mathf.Clamp(dtAnim, 0f, 0.08f);
            float tempsHorloge = Time.unscaledTime;
            const float SeuilLodDetailSq = 155f * 155f;
            const float SeuilLodPlanteSq = 135f * 135f;

            for (int r = 0; r < ilots.Length; r++)
            {
                EtatIlot3D ilot = ilots[r];
                Vector3 orig = terrain3D.OrigineIlot(r);
                float lumiere = ilot.Stats.Lumiere > 0f ? ilot.Stats.Lumiere : 1f;

                // 1. Zone fertile saisonnière drapée sur le relief.
                if (afficherSaisons && ilot.Stats.PeriodeSaisonNourriture > 0f)
                {
                    DessinerZoneSaison3D(orig, ilot);
                }

                // 2. Granules (touffes feuillues 3D de près, bourgeon léger de loin, carcasses).
                float rGran = Mathf.Max(0.45f, ilot.Stats.RayonGranule * 1.15f);
                for (int k = 0; k < ilot.NbGranules; k++)
                {
                    GfGranule g = ilot.Granules[k];
                    float wx = orig.x + g.X;
                    bool estAlgue = ilot.Terrain != null && ilot.Terrain.Actif && g.Altitude < ilot.Terrain.NiveauEau;
                    float wy = estAlgue ? (ilot.Terrain.NiveauEau - 0.04f) : g.Altitude;
                    float wz = orig.z + g.Y;
                    float dx = wx - posCamera.x;
                    float dy = wy - posCamera.y;
                    float dz = wz - posCamera.z;
                    bool proche = (dx * dx + dy * dy + dz * dz) <= SeuilLodPlanteSq;

                    if (g.EstCarcasse != 0)
                    {
                        float f = Mathf.Clamp01(g.Fraicheur);
                        Color cCarc = Color.Lerp(new Color(0.42f, 0.30f, 0.24f), new Color(0.84f, 0.22f, 0.20f), f);
                        float ech = 0.72f + 0.48f * f;
                        AjouterPyramideGranule(wx, wy, wz, rGran * 1.35f * ech, rGran * 0.85f * ech, cCarc, 0f);
                        if (proche && f > 0.25f)
                        {
                            // Petit os ivoire posé sur la carcasse fraîche.
                            AjouterSegment3D(
                                new Vector3(wx - rGran * 0.6f, wy + rGran * 0.45f * ech, wz - rGran * 0.25f),
                                new Vector3(wx + rGran * 0.6f, wy + rGran * 0.55f * ech, wz + rGran * 0.25f),
                                rGran * 0.18f, new Color(0.94f, 0.90f, 0.80f), 0f);
                        }
                    }
                    else
                    {
                        Color cPlante = CouleurEspecePlante(g.Espece);
                        if (estAlgue)
                            cPlante = Color.Lerp(cPlante, new Color(0.14f, 0.78f, 0.66f), 0.48f);
                        if (proche)
                        {
                            if (g.Espece == 0)
                                AjouterTouffePlante3D(wx, wy, wz, rGran, cPlante);
                            else
                                AjouterBuissonBaies3D(wx, wy, wz, rGran, cPlante);
                        }
                        else
                        {
                            float hautLoin = g.Espece == 0 ? rGran * 1.45f : rGran * 1.95f;
                            AjouterPyramideGranule(wx, wy, wz, rGran * (g.Espece == 0 ? 1f : 1.18f), hautLoin, cPlante, g.Espece == 0 ? 0.08f : 0.25f);
                        }
                    }
                }

                // 3. Créatures 3D articulées avec LOD automatique.
                for (int k = 0; k < ilot.NbCreatures; k++)
                {
                    GfCreature c = ilot.Creatures[k];
                    bool selectionnee = r == ilotSelection && c.Id == idSelection;
                    float wx = orig.x + c.X;
                    float wz = orig.z + c.Y;
                    float dx = wx - posCamera.x;
                    float dy = c.Altitude - posCamera.y;
                    float dz = wz - posCamera.z;
                    bool detaille = selectionnee || (dx * dx + dy * dy + dz * dz) <= SeuilLodDetailSq;

                    if (detaille)
                        DessinerCreatureArticulee3D(orig, ilot, r, in c, lumiere, dt, tempsHorloge, selectionnee);
                    else
                        DessinerCreatureLointaine3D(orig, ilot, in c, lumiere);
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
            Vector3 orig, EtatIlot3D ilot, int rangIlot, in GfCreature c,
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

            float cx = orig.x + c.X;
            bool dansEau = ilot.Terrain != null && ilot.Terrain.Actif && c.Altitude < ilot.Terrain.NiveauEau;
            float cy = dansEau ? (ilot.Terrain.NiveauEau - 0.12f) : c.Altitude;
            float cz = orig.z + c.Y;
            float r = Mathf.Max(0.45f, c.Rayon);
            float force = c.ForceMoteur > 0.1f ? c.ForceMoteur : 1f;
            float portee = c.PorteeOeil > 1f ? c.PorteeOeil : 15f;
            float aq = Mathf.Clamp01(c.Aquatique);

            // Normale locale du terrain (verticale en nage dans l'eau).
            Vector3 upSol = dansEau ? Vector3.up : NormaleTerrain(ilot, c.X, c.Y);
            Vector3 dirHoriz = new Vector3(Mathf.Cos(c.Orientation), 0f, Mathf.Sin(c.Orientation));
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

            // Hauteur de caisse, balancement de foulée, abaissement en fatigue et frémissement de peur.
            float vitFact = Mathf.Clamp01(c.Vitesse / 7.5f);
            float rebond = Mathf.Abs(Mathf.Sin(anim.PhaseMarche)) * (0.09f * r * vitFact);
            float respiration = Mathf.Sin(tempsHorloge * 2.4f + (c.Id % 31)) * (0.025f * r);
            float affaissementFatigue = Mathf.Clamp01(c.Fatigue) * (0.14f * r);
            float gardeAuSol = r * 0.38f + rebond + respiration - affaissementFatigue;
            Vector3 centre = new Vector3(cx, cy, cz) + upSol * Mathf.Max(r * 0.22f, gardeAuSol);

            Color coul = CouleurCreature(in c);
            if (aq > 0.30f)
                coul = Color.Lerp(coul, new Color(0.18f, 0.72f, 0.96f), (aq - 0.30f) * 0.45f);
            Color coulVentre = coul * 0.68f;
            Color coulDos = Color.Lerp(coul, Color.white, 0.18f);
            Color coulMembre = Color.Lerp(coul * 0.58f, new Color(0.16f, 0.15f, 0.14f), 0.35f);
            float emissifCorps = selectionnee ? 0.25f : 0f;

            // 1. Torse sculpté (ellipsoïde 3D fuselé selon régime, force et aquatique).
            bool estCarn = c.Classe == 2;
            float longCorps = r * (estCarn ? 1.16f : 1.02f) * (1f + 0.20f * aq);
            float largCorps = r * (0.76f + 0.10f * Mathf.Clamp01(force - 0.5f)) * (1f - 0.16f * aq);
            float hautCorps = r * (estCarn ? 0.54f : 0.62f);
            AjouterEllipsoide3D(centre, fwd, up, right, longCorps, hautCorps, largCorps, coulDos, coul, coulVentre, emissifCorps);

            // 1b. Carapace dorsale 3D (étape 8b.3b : bouclier chitineux proportionnel au gène `carapace`).
            float carapace = Mathf.Clamp01(c.Carapace);
            if (carapace > 0.12f)
            {
                Color cCarBase = Color.Lerp(new Color(0.46f, 0.42f, 0.34f), coul * 0.72f, 0.35f);
                Color cCarHaut = Color.Lerp(cCarBase, new Color(0.76f, 0.72f, 0.62f), 0.30f);
                Color cCarBas = cCarBase * 0.62f;
                Vector3 pCar = centre + up * (hautCorps * (0.34f + 0.18f * carapace)) - fwd * (longCorps * 0.06f);
                float longCar = longCorps * (0.86f + 0.22f * carapace);
                float hautCar = hautCorps * (0.48f + 0.42f * carapace);
                float largCar = largCorps * (0.94f + 0.26f * carapace);
                AjouterEllipsoide3D(pCar, fwd, up, right, longCar, hautCar, largCar, cCarHaut, cCarBase, cCarBas, emissifCorps);
                if (carapace > 0.45f)
                {
                    // Plaques / épines dorsales renforçant la silhouette blindée.
                    Color cPlaque = Color.Lerp(cCarHaut, new Color(0.88f, 0.84f, 0.72f), 0.35f);
                    Vector3 pP1 = pCar + up * (hautCar * 0.78f) + fwd * (longCar * 0.24f);
                    Vector3 pP2 = pCar + up * (hautCar * 0.74f) - fwd * (longCar * 0.24f);
                    AjouterAileron(pP1, fwd, up, right, r * (0.16f + 0.14f * carapace), r * (0.18f + 0.20f * carapace), cPlaque, 0.05f);
                    AjouterAileron(pP2, fwd, up, right, r * (0.14f + 0.12f * carapace), r * (0.15f + 0.18f * carapace), cPlaque * 0.92f, 0.05f);
                }
            }

            // 2. Crête dorsale CTRNN (petits cristaux dorés sur l'échine si récurrent).
            if (c.EstRecurrent != 0)
            {
                Color cCrete = new Color(0.98f, 0.82f, 0.24f);
                Vector3 pC1 = centre + up * (hautCorps * 0.92f) + fwd * (longCorps * 0.18f);
                Vector3 pC2 = centre + up * (hautCorps * 0.86f) - fwd * (longCorps * 0.26f);
                AjouterAileron(pC1, fwd, up, right, r * 0.24f, r * 0.34f, cCrete, 0.35f);
                AjouterAileron(pC2, fwd, up, right, r * 0.18f, r * 0.24f, cCrete * 0.9f, 0.25f);
            }

            // 3. Tête articulée (tourne dans le virage, s'abaisse en fatigue, frémit en peur).
            float frissonPeur = c.Peur > 0.25f
                ? Mathf.Sin(tempsHorloge * 28f + (c.Id % 19)) * (0.07f * c.Peur)
                : 0f;
            float yawTete = anim.Tete + frissonPeur;
            float cyT = Mathf.Cos(yawTete), syT = Mathf.Sin(yawTete);
            Vector3 fwdTete = (fwd * cyT + right * syT).normalized;
            Vector3 rightTete = Vector3.Cross(up, fwdTete).normalized;
            float baisseTete = Mathf.Clamp01(c.Fatigue) * 0.20f * r;
            Vector3 centreTete = centre + fwd * (longCorps * 0.96f) + up * (hautCorps * 0.22f - baisseTete);
            float rTete = r * (estCarn ? 0.50f : 0.46f);
            float emissifTete = Mathf.Max(emissifCorps, Mathf.Clamp01(c.Cri) * 0.55f);
            Color cTete = c.Cri > 0.15f
                ? Color.Lerp(coul, estCarn ? new Color(1f, 0.48f, 0.18f) : new Color(0.28f, 0.92f, 0.98f), Mathf.Clamp01(c.Cri) * 0.45f)
                : coul;
            AjouterEllipsoide3D(centreTete, fwdTete, up, rightTete, rTete * 1.08f, rTete * 0.86f, rTete * 0.92f,
                Color.Lerp(coulDos, Color.white, 0.10f), cTete, coulVentre, emissifTete);

            // 4. Yeux 3D dérivés du génome (`nb_yeux` : 1 à 3 paires, taille selon `portee_oeil`).
            int nbPaires = Mathf.Clamp((c.NbYeux + 1) / 2, 1, 3);
            float factPortee = Mathf.Clamp01((portee - 6f) / 19f);
            float rOeil = r * (0.13f + 0.09f * factPortee);
            float noct = Mathf.Clamp01(c.VisionNocturne);
            float lueurNuit = Mathf.Clamp01(noct * Mathf.Clamp01((0.82f - lumiere) * 2.4f));
            if (modeCouleur == ModeCouleur3D.Nocturne) lueurNuit = Mathf.Max(lueurNuit, noct);
            Color cOeil = Color.Lerp(new Color(0.06f, 0.08f, 0.12f), new Color(1.0f, 0.86f, 0.22f), lueurNuit);

            for (int pIdx = 0; pIdx < nbPaires; pIdx++)
            {
                float av = pIdx == 0 ? 0.58f : (pIdx == 1 ? 0.12f : -0.35f);
                float lat = pIdx == 0 ? 0.52f : (pIdx == 1 ? 0.78f : 0.68f);
                float hO = pIdx == 0 ? 0.44f : 0.36f;
                float rP = pIdx == 0 ? rOeil : rOeil * 0.76f;
                Vector3 pG = centreTete + fwdTete * (rTete * av) - rightTete * (rTete * lat) + up * (rTete * hO);
                Vector3 pD = centreTete + fwdTete * (rTete * av) + rightTete * (rTete * lat) + up * (rTete * hO);
                AjouterOeil3D(pG, fwdTete, up, rightTete, rP, cOeil, lueurNuit);
                AjouterOeil3D(pD, fwdTete, up, rightTete, rP, cOeil, lueurNuit);
            }

            // 5. Mâchoires / mandibules animées (carnivores) ou oreilles/museau (herbivores).
            if (c.Machoire > 0.08f)
            {
                float tailleM = Mathf.Clamp01(c.Machoire);
                float ouverture = 0.18f + 0.34f * (0.5f + 0.5f * Mathf.Sin(anim.Machoire));
                float longM = r * (0.52f + 0.48f * tailleM);
                Color cCrocs = new Color(0.96f, 0.90f, 0.76f);
                Vector3 baseMG = centreTete + fwdTete * (rTete * 0.80f) - rightTete * (rTete * 0.36f) - up * (rTete * 0.10f);
                Vector3 baseMD = centreTete + fwdTete * (rTete * 0.80f) + rightTete * (rTete * 0.36f) - up * (rTete * 0.10f);
                Vector3 tipG = baseMG + fwdTete * longM - rightTete * (longM * ouverture * 0.55f);
                Vector3 tipD = baseMD + fwdTete * longM + rightTete * (longM * ouverture * 0.55f);
                AjouterSegment3D(baseMG, tipG, r * (0.11f + 0.06f * tailleM), cCrocs, emissifCorps);
                AjouterSegment3D(baseMD, tipD, r * (0.11f + 0.06f * tailleM), cCrocs, emissifCorps);
            }
            else
            {
                // Petites oreilles/antennes qui se couchent en arrière quand la peur monte !
                float repliPeur = Mathf.Clamp01(c.Peur);
                Vector3 dirOreille = (up * (1f - 0.65f * repliPeur) - fwdTete * (0.25f + 0.75f * repliPeur)).normalized;
                float longO = r * 0.46f;
                Vector3 bOG = centreTete - fwdTete * (rTete * 0.25f) - rightTete * (rTete * 0.48f) + up * (rTete * 0.55f);
                Vector3 bOD = centreTete - fwdTete * (rTete * 0.25f) + rightTete * (rTete * 0.48f) + up * (rTete * 0.55f);
                AjouterSegment3D(bOG, bOG + (dirOreille - rightTete * 0.35f) * longO, r * 0.09f, coulDos, emissifCorps);
                AjouterSegment3D(bOD, bOD + (dirOreille + rightTete * 0.35f) * longO, r * 0.09f, coulDos, emissifCorps);
            }

            // 6. Queue articulée à 2 segments avec ressort secondaire (oscillation + inertie virage).
            float longQ = r * (estCarn ? 1.25f : 0.68f);
            float balai = Mathf.Sin(anim.PhaseMarche) * (0.22f * vitFact) + anim.Queue;
            Vector3 q0 = centre - fwd * (longCorps * 0.90f) + up * (hautCorps * 0.05f);
            Vector3 dirQ1 = (-fwd + right * (balai * 0.55f) - up * 0.10f).normalized;
            Vector3 q1 = q0 + dirQ1 * (longQ * 0.55f);
            Vector3 dirQ2 = (-fwd + right * (balai * 1.15f) + up * 0.06f).normalized;
            Vector3 q2 = q1 + dirQ2 * (longQ * 0.50f);
            AjouterSegment3D(q0, q1, r * (estCarn ? 0.22f : 0.26f), coul, emissifCorps);
            AjouterSegment3D(q1, q2, r * (estCarn ? 0.12f : 0.14f), coulVentre, emissifCorps);
            if (aq > 0.30f)
            {
                // Nageoire caudale verticale (étape 8b.3c : amphibiens et poissons).
                Color cNag = Color.Lerp(coul, new Color(0.55f, 0.90f, 1.0f), 0.45f);
                AjouterAileron(q2, dirQ2, up, right, r * (0.28f + 0.22f * aq), r * (0.34f + 0.30f * aq), cNag, 0.10f);
            }

            // 7. Nageoires pectorales (aquatiques purs) ou pattes articulées IK (terrestres & amphibiens).
            if (aq > 0.68f)
            {
                Color cNag = Color.Lerp(coul, new Color(0.55f, 0.90f, 1.0f), 0.45f);
                float battement = Mathf.Sin(anim.PhaseMarche * 1.3f) * 0.32f;
                for (int sIdx = 0; sIdx < 2; sIdx++)
                {
                    float cote = sIdx == 0 ? -1f : 1f;
                    Vector3 baseNag = centre + fwd * (longCorps * 0.18f) + right * (cote * largCorps * 0.85f) - up * (hautCorps * 0.10f);
                    Vector3 dirNag = (right * cote - fwd * (0.35f + battement * cote)).normalized;
                    AjouterAileron(baseNag, dirNag, up, fwd * cote, r * 0.36f, r * 0.16f, cNag, 0.08f);
                }
            }
            else
            {
            int nbPairesPattes = (r >= 1.38f || force >= 1.22f) ? 4 : (r >= 1.08f ? 3 : 2);
            float epPatte = r * (0.10f + 0.04f * Mathf.Clamp01(force - 0.5f));
            float ampFoule = r * (0.42f * vitFact);
            float levePied = r * (0.30f * vitFact);
            float ecartPied = largCorps + r * 0.42f;

            for (int pIdx = 0; pIdx < nbPairesPattes; pIdx++)
            {
                float tLong = nbPairesPattes == 1 ? 0f : Mathf.Lerp(0.55f, -0.55f, (float)pIdx / (nbPairesPattes - 1));
                for (int sIdx = 0; sIdx < 2; sIdx++)
                {
                    float cote = sIdx == 0 ? -1f : 1f;
                    float phasePatte = anim.PhaseMarche + pIdx * 2.15f + (sIdx == 1 ? Mathf.PI : 0f);
                    float swing = Mathf.Cos(phasePatte) * ampFoule;
                    float lift = Mathf.Max(0f, Mathf.Sin(phasePatte)) * levePied;

                    Vector3 hanche = centre + fwd * (longCorps * tLong) + right * (cote * largCorps * 0.72f) - up * (hautCorps * 0.18f);
                    Vector3 piedBase = new Vector3(cx, cy, cz)
                        + fwd * (longCorps * tLong + swing)
                        + rightBase * (cote * ecartPied);
                    float altPied = dansEau ? cy : AltitudeSure(ilot, piedBase.x - orig.x, piedBase.z - orig.z);
                    Vector3 pied = new Vector3(piedBase.x, altPied + 0.04f + lift, piedBase.z);

                    // Genou analytique (IK simple 2 segments : poussé vers l'extérieur et le haut).
                    Vector3 genou = (hanche + pied) * 0.5f + right * (cote * r * 0.24f) + upSol * (r * 0.26f);

                    AjouterSegment3D(hanche, genou, epPatte * 1.15f, coulMembre, emissifCorps);
                    AjouterSegment3D(genou, pied, epPatte * 0.82f, coulMembre * 0.85f, emissifCorps);
                }
            }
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
                AjouterAnneauSurcouche(cx, cy + 0.28f, cz, rOnde, rOnde + epOnde, colCri);
            }

            // Anneau fin de sélection au sol.
            if (selectionnee)
            {
                AjouterAnneauSurcouche(cx, cy + 0.32f, cz, r * 1.48f, r * 1.72f, new Color(1f, 0.94f, 0.48f, 0.88f));
            }
        }

        // -------------------------------------------------------------------
        // Créature 3D légère (LOD satellite — 200+ FPS en vue planète)
        // -------------------------------------------------------------------

        private void DessinerCreatureLointaine3D(Vector3 orig, EtatIlot3D ilot, in GfCreature c, float lumiere)
        {
            float cx = orig.x + c.X;
            bool dansEau = ilot.Terrain != null && ilot.Terrain.Actif && c.Altitude < ilot.Terrain.NiveauEau;
            float cy = dansEau ? (ilot.Terrain.NiveauEau - 0.08f) : c.Altitude;
            float cz = orig.z + c.Y;
            float r = Mathf.Max(0.45f, c.Rayon);
            float cos = Mathf.Cos(c.Orientation);
            float sin = Mathf.Sin(c.Orientation);

            Color coul = CouleurCreature(in c);
            Color coulSombre = coul * 0.72f;
            Color coulClair = Color.Lerp(coul, Color.white, 0.22f);

            float yBas = cy + 0.04f;
            float yTaille = cy + r * 0.44f;
            float yDos = cy + r * 1.04f;

            int baseIdx = oSom.Count;
            oSom.Add(new Vector3(cx + cos * r * 0.08f, yDos, cz + sin * r * 0.08f));
            oNor.Add(Vector3.up); oCol.Add(coulClair); oUv.Add(Vector2.zero);

            for (int i = 0; i < 6; i++)
            {
                float lx = Cos6[i] * r * 1.15f;
                float lz = Sin6[i] * r * 0.90f;
                Vector3 n = new Vector3(cos * Cos6[i] - sin * Sin6[i], 0.55f, sin * Cos6[i] + cos * Sin6[i]).normalized;
                oSom.Add(new Vector3(cx + cos * lx - sin * lz, yTaille, cz + sin * lx + cos * lz));
                oNor.Add(n); oCol.Add(coul); oUv.Add(Vector2.zero);
            }
            for (int i = 0; i < 6; i++)
            {
                float lx = Cos6[i] * r * 0.85f;
                float lz = Sin6[i] * r * 0.68f;
                Vector3 n = new Vector3(cos * Cos6[i] - sin * Sin6[i], -0.25f, sin * Cos6[i] + cos * Sin6[i]).normalized;
                oSom.Add(new Vector3(cx + cos * lx - sin * lz, yBas, cz + sin * lx + cos * lz));
                oNor.Add(n); oCol.Add(coulSombre); oUv.Add(Vector2.zero);
            }
            for (int i = 0; i < 6; i++)
            {
                int iNext = (i + 1) % 6;
                int m0 = baseIdx + 1 + i, m1 = baseIdx + 1 + iNext;
                int b0 = baseIdx + 7 + i, b1 = baseIdx + 7 + iNext;
                oIdx.Add(baseIdx); oIdx.Add(m1); oIdx.Add(m0);
                oIdx.Add(m0); oIdx.Add(m1); oIdx.Add(b1);
                oIdx.Add(m0); oIdx.Add(b1); oIdx.Add(b0);
            }

            // Yeux luisants visibles de loin la nuit pour repérer les troupeaux nocturnes !
            float noct = Mathf.Clamp01(c.VisionNocturne);
            float lueurNuit = Mathf.Clamp01(noct * Mathf.Clamp01((0.80f - lumiere) * 2.2f));
            if (modeCouleur == ModeCouleur3D.Nocturne) lueurNuit = Mathf.Max(lueurNuit, noct);
            if (lueurNuit > 0.15f)
            {
                Color cOeil = new Color(1.0f, 0.88f, 0.25f);
                AjouterPyramideGranule(cx + cos * r * 0.6f, cy + r * 0.82f, cz + sin * r * 0.6f, r * 0.28f, r * 0.35f, cOeil, lueurNuit);
            }
        }

        // -------------------------------------------------------------------
        // Primitives 3D rapides (toutes normales sortantes / Cull Back)
        // -------------------------------------------------------------------

        private void AjouterEllipsoide3D(
            Vector3 c, Vector3 fwd, Vector3 up, Vector3 right,
            float rx, float ry, float rz, Color cHaut, Color cMil, Color cBas, float emissif)
        {
            Vector2 uv = new Vector2(emissif, 0f);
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

            Vector2 uv = new Vector2(emissif, 0f);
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
                Color.Lerp(c, Color.white, 0.25f), c, c * 0.7f, emissif);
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

        private void AjouterBuissonBaies3D(float x, float y, float z, float r, Color couleurBaie)
        {
            Color feuillage = new Color(0.16f, 0.44f, 0.22f);
            AjouterTouffePlante3D(x, y, z, r * 0.95f, feuillage);
            float rb = r * 0.44f;
            float hb = r * 1.05f;
            AjouterPyramideGranule(x, y + hb, z, rb, rb * 1.4f, couleurBaie, 0.32f);
            AjouterPyramideGranule(x + r * 0.42f, y + hb * 0.72f, z + r * 0.25f, rb * 0.82f, rb * 1.1f, couleurBaie * 0.94f, 0.28f);
            AjouterPyramideGranule(x - r * 0.38f, y + hb * 0.76f, z - r * 0.28f, rb * 0.82f, rb * 1.1f, couleurBaie * 0.94f, 0.28f);
        }

        private void AjouterTouffePlante3D(float x, float y, float z, float r, Color c)
        {
            // 3 brins feuillus inclinés + bourgeon central vert tendre.
            Color cClair = Color.Lerp(c, new Color(0.72f, 0.98f, 0.38f), 0.35f);
            AjouterPyramideGranule(x, y, z, r * 0.85f, r * 1.55f, cClair, 0.08f);
            AjouterPyramideGranule(x + r * 0.55f, y, z + r * 0.30f, r * 0.58f, r * 1.05f, c * 0.92f, 0.04f);
            AjouterPyramideGranule(x - r * 0.45f, y, z + r * 0.42f, r * 0.54f, r * 0.95f, c * 0.88f, 0.04f);
        }

        // -------------------------------------------------------------------
        // Surcouches 3D (saisons, cônes de vue, trace continue)
        // -------------------------------------------------------------------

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

            int debutRuban = -1;
            for (int i = 0; i < n; i++)
            {
                Vector3 p = pts[i];
                if (i > 0 && (p - pts[i - 1]).sqrMagnitude > 2500f) debutRuban = -1;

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
                    return Color.Lerp(new Color(0.95f, 0.78f, 0.28f), new Color(0.32f, 0.56f, 1.0f), Mathf.Clamp01(c.VisionNocturne));
                case ModeCouleur3D.Origine:
                {
                    int idx = Mathf.Clamp(c.IlotOrigine - 1, 0, PaletteOrigine.Length - 1);
                    return PaletteOrigine[idx];
                }
                default:
                {
                    if (c.Classe == 2) return new Color(0.92f, 0.28f, 0.24f);
                    if (c.Classe == 1) return new Color(0.94f, 0.66f, 0.22f);
                    return new Color(0.26f, 0.84f, 0.48f);
                }
            }
        }

        private static Vector3 NormaleTerrain(EtatIlot3D ilot, float x, float y)
        {
            if (ilot.Terrain == null || !ilot.Terrain.Actif) return Vector3.up;
            float l = ilot.Stats.Largeur;
            float h = ilot.Stats.Hauteur;
            float dx = 1.6f;
            float hx = ilot.Terrain.Hauteur(x + dx, y, l, h) - ilot.Terrain.Hauteur(x - dx, y, l, h);
            float hz = ilot.Terrain.Hauteur(x, y + dx, l, h) - ilot.Terrain.Hauteur(x, y - dx, l, h);
            Vector3 n = new Vector3(-hx / (2f * dx), 1f, -hz / (2f * dx)).normalized;
            return Vector3.Lerp(Vector3.up, n, 0.75f).normalized;
        }

        private static float AltitudeSure(EtatIlot3D ilot, float x, float y)
        {
            if (ilot.Terrain != null && ilot.Terrain.Actif)
                return Mathf.Max(ilot.Terrain.NiveauEau, ilot.Terrain.Hauteur(x, y, ilot.Stats.Largeur, ilot.Stats.Hauteur));
            return 0.6f;
        }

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
                    Vector3 centre = new Vector3(orig.x + c.X, c.Altitude + c.Rayon * 0.6f, orig.z + c.Y);
                    Vector3 vers = centre - rayon.origin;
                    float proj = Vector3.Dot(vers, rayon.direction);
                    if (proj <= 0f) continue;
                    Vector3 plusProche = rayon.origin + rayon.direction * proj;
                    float dRay = Vector3.Distance(centre, plusProche);
                    float seuil = Mathf.Max(c.Rayon * 1.65f, margeZoom);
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
