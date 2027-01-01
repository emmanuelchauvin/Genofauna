// Caméra 3D orbitale libre pour la planète Genofauna (étapes 8b.1 & 9b).
//
// Contrôles fluides et intuitifs (diorama plat 2×2 ET globe 3D Cubed Sphere) :
// - Clic droit + glisser : orbiter localement (lacet 360° + tangage 8°..88°
//   au-dessus du sol local — permet de poser la caméra à l'horizontale sur le sol) ;
// - Clic milieu + glisser (ou Shift + clic droit) : glisser le long de la surface
//   (en mode sphère, roule le long de la courbure du globe sans jamais entrer dedans) ;
// - ZQSD / WASD / Flèches : se déplacer tangentiellement sur le sol ;
// - Molette : zoom continu de la macro (10 m au-dessus du sol) jusqu'à l'orbite
//   complète du globe, sans jamais pouvoir pénétrer sous la croûte planétaire ;
// - Mode Suivi : suit la créature sélectionnée en 3D en gardant toujours le sol
//   horizontal sous elle.

using System;
using UnityEngine;
using UnityEngine.InputSystem;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace Genofauna.Planete3D
{
    [RequireComponent(typeof(Camera))]
    public class Camera3D : MonoBehaviour
    {
        public Func<Vector2, bool> SourisSurInterface;
        public Func<Vector3, float> HauteurSolMonde;

        public Vector3 Cible { get; private set; } = new Vector3(416f, 4f, 416f);
        public float Distance { get; private set; } = 640f;
        public float LacetDeg { get; private set; } = 0f;
        public float TangageDeg { get; private set; } = 48f;
        public bool Suivre { get; set; }
        public bool ModeSphere { get; private set; }
        public bool ModeVitrine { get; private set; }
        public float RayonSphere { get; private set; } = 255f;

        public void ActiverModeVitrine(bool actif, Vector3 centreSocle = default, float distance = 8.5f)
        {
            ModeVitrine = actif;
            if (actif)
            {
                Suivre = false;
                tailleMinZoom = 3.2f;
                tailleMaxZoom = 26f;
                cibleVisee = centreSocle;
                distanceVisee = Mathf.Clamp(distance, tailleMinZoom, tailleMaxZoom);
                tangageVise = 20f;
                lacetVise = 32f;
                AppliquerTransform(true);
            }
            else
            {
                ConfigurerLimites(limitesMonde, ModeSphere, RayonSphere);
            }
        }

        private Vector3 cibleVisee;
        private float distanceVisee;
        private float lacetVise;
        private float tangageVise;
        private Quaternion repereSurface = Quaternion.identity;
        private Quaternion repereSurfaceVise = Quaternion.identity;

        private bool enOrbite;
        private bool enDeplacement;
        private Vector2 derniereSouris;
        private float tailleMinZoom = 10f;
        private float tailleMaxZoom = 1200f;
        private Bounds limitesMonde = new Bounds(new Vector3(416f, 0f, 416f), new Vector3(1000f, 100f, 1000f));
        private UniversalAdditionalCameraData urpCamData;
        private Volume volumePostTraitement;
        private Bloom bloomPost;
        private Vignette vignettePost;

        public Camera CameraUnity { get; private set; }

        private void Awake()
        {
            CameraUnity = GetComponent<Camera>();
            CameraUnity.orthographic = false;
            CameraUnity.fieldOfView = 45f;
            CameraUnity.nearClipPlane = 0.8f;
            CameraUnity.farClipPlane = 9500f;
            CameraUnity.allowHDR = true;
            ConfigurerPostTraitementUrp();
            cibleVisee = Cible;
            distanceVisee = Distance;
            lacetVise = LacetDeg;
            tangageVise = TangageDeg;
            AppliquerTransform(true);
        }

        private void ConfigurerPostTraitementUrp()
        {
            urpCamData = GetComponent<UniversalAdditionalCameraData>();
            if (urpCamData == null) urpCamData = gameObject.AddComponent<UniversalAdditionalCameraData>();
            urpCamData.renderPostProcessing = true;
            urpCamData.requiresDepthOption = CameraOverrideOption.On;
            urpCamData.requiresColorOption = CameraOverrideOption.On;
            urpCamData.antialiasing = AntialiasingMode.SubpixelMorphologicalAntiAliasing;
            urpCamData.antialiasingQuality = AntialiasingQuality.High;

            var existant = transform.Find("PostTraitementCinema");
            if (existant != null)
            {
                volumePostTraitement = existant.GetComponent<Volume>();
                if (volumePostTraitement != null && volumePostTraitement.sharedProfile != null)
                {
                    volumePostTraitement.sharedProfile.TryGet(out bloomPost);
                    volumePostTraitement.sharedProfile.TryGet(out vignettePost);
                }
                return;
            }
            var go = new GameObject("PostTraitementCinema");
            go.transform.SetParent(transform, false);
            volumePostTraitement = go.AddComponent<Volume>();
            volumePostTraitement.isGlobal = true;
            volumePostTraitement.priority = 10f;

            var profil = ScriptableObject.CreateInstance<VolumeProfile>();
            var tone = profil.Add<Tonemapping>(true);
            tone.mode.overrideState = true;
            tone.mode.value = TonemappingMode.ACES;

            bloomPost = profil.Add<Bloom>(true);
            bloomPost.threshold.overrideState = true;
            bloomPost.threshold.value = 1.18f;
            bloomPost.intensity.overrideState = true;
            bloomPost.intensity.value = 0.22f;
            bloomPost.scatter.overrideState = true;
            bloomPost.scatter.value = 0.58f;

            var couleur = profil.Add<ColorAdjustments>(true);
            couleur.postExposure.overrideState = true;
            couleur.postExposure.value = 0.08f;
            couleur.contrast.overrideState = true;
            couleur.contrast.value = 8f;
            couleur.saturation.overrideState = true;
            couleur.saturation.value = 4f;

            vignettePost = profil.Add<Vignette>(true);
            vignettePost.intensity.overrideState = true;
            vignettePost.intensity.value = 0.10f;
            vignettePost.smoothness.overrideState = true;
            vignettePost.smoothness.value = 0.52f;

            volumePostTraitement.sharedProfile = profil;
        }

        public void AppliquerQualitePostTraitement(QualiteGraphique3D qualite)
        {
            if (urpCamData == null) urpCamData = GetComponent<UniversalAdditionalCameraData>();
            if (urpCamData != null)
            {
                urpCamData.renderPostProcessing = true;
                urpCamData.requiresDepthOption = CameraOverrideOption.On;
                urpCamData.requiresColorOption = qualite >= QualiteGraphique3D.Moyen
                    ? CameraOverrideOption.On
                    : CameraOverrideOption.Off;
                switch (qualite)
                {
                    case QualiteGraphique3D.Bas:
                        urpCamData.antialiasing = AntialiasingMode.None;
                        break;
                    case QualiteGraphique3D.Moyen:
                        urpCamData.antialiasing = AntialiasingMode.SubpixelMorphologicalAntiAliasing;
                        urpCamData.antialiasingQuality = AntialiasingQuality.Medium;
                        break;
                    default:
                        urpCamData.antialiasing = AntialiasingMode.SubpixelMorphologicalAntiAliasing;
                        urpCamData.antialiasingQuality = AntialiasingQuality.High;
                        break;
                }
            }
            if (bloomPost != null)
            {
                bloomPost.active = qualite >= QualiteGraphique3D.Moyen;
            }
            if (vignettePost != null)
            {
                vignettePost.active = qualite >= QualiteGraphique3D.Moyen;
            }
        }

        public void ConfigurerLimites(Bounds limites, bool modeSphere = false, float rayonSphere = 255f)
        {
            ModeSphere = modeSphere;
            RayonSphere = Mathf.Max(50f, rayonSphere);
            limitesMonde = limites;
            if (ModeSphere)
            {
                tailleMinZoom = 10f;
                tailleMaxZoom = RayonSphere * 2.55f;
            }
            else
            {
                float diag = Mathf.Max(limites.size.x, limites.size.z);
                tailleMaxZoom = Mathf.Max(450f, diag * 1.45f);
                tailleMinZoom = 10f;
            }
        }

        public void Cadrer(Vector3 centre, float distance, float tangage = 46f, float lacet = 0f, bool instantane = false)
        {
            Suivre = false;
            if (ModeSphere)
            {
                Vector3 up = centre.sqrMagnitude > 1e-4f ? centre.normalized : Vector3.forward;
                CadrerPointSphere(up * (RayonSphere + 4f), distance, tangage, lacet, instantane);
                return;
            }
            cibleVisee = centre;
            distanceVisee = Mathf.Clamp(distance, tailleMinZoom, tailleMaxZoom);
            tangageVise = Mathf.Clamp(tangage, 12f, 86f);
            lacetVise = lacet;
            if (instantane)
            {
                Cible = cibleVisee;
                Distance = distanceVisee;
                TangageDeg = tangageVise;
                LacetDeg = lacetVise;
                AppliquerTransform(true);
            }
        }

        /// <summary>
        /// Cadre un point à la surface du globe en alignant le repère local `(nord, haut)`
        /// pour que le sol soit parfaitement horizontal à l'écran.
        /// </summary>
        public void CadrerPointSphere(
            Vector3 pointSurface, float distance, float tangage = 42f, float lacet = 0f, bool instantane = false)
        {
            Suivre = false;
            Vector3 up = pointSurface.sqrMagnitude > 1e-4f ? pointSurface.normalized : Vector3.forward;
            Vector3 nord = Mathf.Abs(up.y) < 0.92f
                ? Vector3.ProjectOnPlane(Vector3.up, up).normalized
                : (up.y > 0f ? Vector3.back : Vector3.forward);
            repereSurfaceVise = Quaternion.LookRotation(nord, up);
            float rayon = Mathf.Max(RayonSphere + 2f, pointSurface.magnitude);
            cibleVisee = up * rayon;
            distanceVisee = Mathf.Clamp(distance, tailleMinZoom, tailleMaxZoom);
            tangageVise = Mathf.Clamp(tangage, 8f, 88f);
            lacetVise = lacet;
            if (instantane)
            {
                repereSurface = repereSurfaceVise;
                Cible = cibleVisee;
                Distance = distanceVisee;
                TangageDeg = tangageVise;
                LacetDeg = lacetVise;
                AppliquerTransform(true);
            }
        }

        public void ZoomerSur(Vector3 position, float distanceSouhaitee = 48f)
        {
            cibleVisee = position;
            distanceVisee = Mathf.Clamp(Mathf.Min(distanceVisee, distanceSouhaitee), tailleMinZoom, tailleMaxZoom);
            if (ModeSphere && position.sqrMagnitude > 1e-4f)
            {
                AlignerRepereSurNormale(position.normalized);
                if (tangageVise > 52f) tangageVise = 28f;
            }
            else if (tangageVise > 62f)
            {
                tangageVise = 38f;
            }
        }

        public void MettreAJourSuivi(Vector3 positionCreature)
        {
            if (!Suivre) return;
            cibleVisee = positionCreature;
            if (ModeSphere && positionCreature.sqrMagnitude > 1e-4f)
            {
                AlignerRepereSurNormale(positionCreature.normalized);
            }
        }

        private void AlignerRepereSurNormale(Vector3 nouvelleNormale)
        {
            Vector3 ancienHaut = repereSurfaceVise * Vector3.up;
            Quaternion rot = Quaternion.FromToRotation(ancienHaut, nouvelleNormale);
            repereSurfaceVise = (rot * repereSurfaceVise).normalized;
        }

        private void Update()
        {
            var souris = Mouse.current;
            var clavier = Keyboard.current;
            bool surUi = souris != null && SourisSurInterface != null && SourisSurInterface(souris.position.ReadValue());

            if (souris != null)
            {
                Vector2 pos = souris.position.ReadValue();
                bool shift = clavier != null && (clavier.leftShiftKey.isPressed || clavier.rightShiftKey.isPressed);

                if (souris.rightButton.wasPressedThisFrame && !surUi)
                {
                    if (shift) enDeplacement = true;
                    else enOrbite = true;
                    derniereSouris = pos;
                }
                if (souris.middleButton.wasPressedThisFrame && !surUi)
                {
                    enDeplacement = true;
                    derniereSouris = pos;
                }
                if (!souris.rightButton.isPressed) enOrbite = false;
                if (!souris.middleButton.isPressed && !(souris.rightButton.isPressed && shift))
                    enDeplacement = false;

                Vector2 delta = pos - derniereSouris;
                derniereSouris = pos;

                if (enOrbite && delta.sqrMagnitude > 0f)
                {
                    lacetVise += delta.x * 0.28f;
                    float tangMin = ModeSphere ? 8f : 12f;
                    float tangMax = ModeSphere ? 88f : 86f;
                    tangageVise = Mathf.Clamp(tangageVise - delta.y * 0.24f, tangMin, tangMax);
                }
                else if (enDeplacement && delta.sqrMagnitude > 0f)
                {
                    Suivre = false;
                    DeplacerPlan(-delta.x, -delta.y, 0.0018f * distanceVisee);
                }

                float molette = souris.scroll.ReadValue().y;
                if (Mathf.Abs(molette) > 0.01f && !surUi)
                {
                    float facteur = Mathf.Pow(0.86f, Mathf.Sign(molette));
                    distanceVisee = Mathf.Clamp(distanceVisee * facteur, tailleMinZoom, tailleMaxZoom);
                }
            }

            // Déplacement au clavier (WASD / ZQSD via touches physiques + flèches) si aucun champ texte n'est actif.
            if (clavier != null && GUIUtility.keyboardControl == 0)
            {
                float dx = 0f;
                float dz = 0f;
                if (clavier.dKey.isPressed || clavier.rightArrowKey.isPressed) dx += 1f;
                if (clavier.aKey.isPressed || clavier.leftArrowKey.isPressed) dx -= 1f;
                if (clavier.wKey.isPressed || clavier.upArrowKey.isPressed) dz += 1f;
                if (clavier.sKey.isPressed || clavier.downArrowKey.isPressed) dz -= 1f;
                if (dx != 0f || dz != 0f)
                {
                    Suivre = false;
                    float vitesse = Mathf.Max(22f, distanceVisee * 0.72f) * Time.unscaledDeltaTime;
                    DeplacerPlan(dx, dz, vitesse);
                }
                if (clavier.qKey.isPressed) lacetVise -= 65f * Time.unscaledDeltaTime;
                if (clavier.eKey.isPressed) lacetVise += 65f * Time.unscaledDeltaTime;
            }

            if (ModeVitrine)
            {
                AppliquerTransform(false);
                return;
            }

            if (ModeSphere)
            {
                if (!Suivre)
                {
                    // Garde la cible posée au-dessus du relief réel (montagnes, mesas, collines).
                    Vector3 up = repereSurfaceVise * Vector3.up;
                    float rSolCible = HauteurSolMonde != null ? HauteurSolMonde(up * RayonSphere) : RayonSphere;
                    cibleVisee = up * (Mathf.Max(RayonSphere, rSolCible) + 3.0f);
                }
            }
            else
            {
                // Borne la cible au voisinage du continent plat et au-dessus du relief réel.
                Vector3 mn = limitesMonde.min;
                Vector3 mx = limitesMonde.max;
                cibleVisee.x = Mathf.Clamp(cibleVisee.x, mn.x - 40f, mx.x + 40f);
                cibleVisee.z = Mathf.Clamp(cibleVisee.z, mn.z - 40f, mx.z + 40f);
                float ySol = HauteurSolMonde != null ? HauteurSolMonde(cibleVisee) : 0f;
                cibleVisee.y = Suivre ? Mathf.Clamp(cibleVisee.y, ySol, 60f) : Mathf.Clamp(ySol + 2.5f, 0f, 45f);
            }

            AppliquerTransform(false);
        }

        private void DeplacerPlan(float droite, float avant, float echelle)
        {
            if (ModeSphere)
            {
                float rad = lacetVise * Mathf.Deg2Rad;
                Vector3 fwdLocale = new Vector3(Mathf.Sin(rad), 0f, Mathf.Cos(rad));
                Vector3 rightLocale = new Vector3(Mathf.Cos(rad), 0f, -Mathf.Sin(rad));
                Vector3 depl = repereSurfaceVise * (rightLocale * droite + fwdLocale * avant) * echelle;
                float dist = depl.magnitude;
                if (dist > 1e-5f)
                {
                    Vector3 up = repereSurfaceVise * Vector3.up;
                    Vector3 axe = Vector3.Cross(up, depl / dist);
                    if (axe.sqrMagnitude > 1e-6f)
                    {
                        float angleDeg = (dist / RayonSphere) * Mathf.Rad2Deg;
                        Quaternion deltaRot = Quaternion.AngleAxis(angleDeg, axe.normalized);
                        repereSurfaceVise = (deltaRot * repereSurfaceVise).normalized;
                        cibleVisee = (repereSurfaceVise * Vector3.up) * (RayonSphere + 4f);
                    }
                }
                return;
            }
            float radPlat = lacetVise * Mathf.Deg2Rad;
            Vector3 fwd = new Vector3(Mathf.Sin(radPlat), 0f, Mathf.Cos(radPlat));
            Vector3 right = new Vector3(Mathf.Cos(radPlat), 0f, -Mathf.Sin(radPlat));
            cibleVisee += (right * droite + fwd * avant) * echelle;
        }

        private void AppliquerTransform(bool instantane)
        {
            float k = instantane ? 1f : (1f - Mathf.Exp(-12f * Time.unscaledDeltaTime));
            Cible = Vector3.Lerp(Cible, cibleVisee, k);
            Distance = Mathf.Lerp(Distance, distanceVisee, k);
            LacetDeg = Mathf.Lerp(LacetDeg, lacetVise, k);
            TangageDeg = Mathf.Lerp(TangageDeg, tangageVise, k);

            float radLacet = LacetDeg * Mathf.Deg2Rad;
            float radTangage = TangageDeg * Mathf.Deg2Rad;
            float cosT = Mathf.Cos(radTangage);
            Vector3 dirLocale = new Vector3(
                -Mathf.Sin(radLacet) * cosT,
                Mathf.Sin(radTangage),
                -Mathf.Cos(radLacet) * cosT);

            if (ModeVitrine)
            {
                Vector3 posCam = Cible + dirLocale * Distance;
                transform.position = posCam;
                transform.LookAt(Cible, Vector3.up);
                return;
            }

            if (ModeSphere)
            {
                repereSurface = instantane ? repereSurfaceVise : Quaternion.Slerp(repereSurface, repereSurfaceVise, k);
                Vector3 upLocal = repereSurface * Vector3.up;
                Vector3 dirMonde = repereSurface * dirLocale;
                Vector3 posCam = Cible + dirMonde * Distance;
                // Collision réelle avec le relief (montagnes, falaises, mesas) + croûte planétaire.
                float rSolCam = HauteurSolMonde != null ? HauteurSolMonde(posCam) : RayonSphere;
                float rayonMinCam = Mathf.Max(RayonSphere + 4.0f, rSolCam + 4.5f);
                float rCam = posCam.magnitude;
                if (rCam < rayonMinCam)
                {
                    posCam = (rCam > 1e-4f ? posCam / rCam : upLocal) * rayonMinCam;
                }
                transform.position = posCam;
                transform.LookAt(Cible, upLocal);
            }
            else
            {
                Vector3 posCam = Cible + dirLocale * Distance;
                if (HauteurSolMonde != null)
                {
                    float yMin = HauteurSolMonde(posCam) + 3.8f;
                    if (posCam.y < yMin) posCam.y = yMin;
                }
                transform.position = posCam;
                transform.LookAt(Cible, Vector3.up);
            }
        }
    }
}
