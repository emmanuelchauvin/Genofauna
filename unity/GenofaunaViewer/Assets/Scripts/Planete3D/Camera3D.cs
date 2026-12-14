// Caméra 3D orbitale libre pour la planète Genofauna (étape 8b.1).
//
// Contrôles fluides et intuitifs :
// - Clic droit + glisser : orbiter (lacet 360° + tangage 16°..86°) ;
// - Clic milieu + glisser (ou Shift + clic droit) : glisser le sol (pan) ;
// - ZQSD / WASD / Flèches : déplacer la cible sur le plan du monde ;
// - Molette : zoom continu de la macro (distance 14) jusqu'au satellite (1 100) ;
// - Mode Suivi : suit la créature sélectionnée en 3D tout en laissant orbiter
//   et zoomer librement autour d'elle.

using System;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Genofauna.Planete3D
{
    [RequireComponent(typeof(Camera))]
    public class Camera3D : MonoBehaviour
    {
        public Func<Vector2, bool> SourisSurInterface;

        public Vector3 Cible { get; private set; } = new Vector3(416f, 4f, 416f);
        public float Distance { get; private set; } = 640f;
        public float LacetDeg { get; private set; } = 0f;
        public float TangageDeg { get; private set; } = 48f;
        public bool Suivre { get; set; }
        public bool ModeSphere { get; set; }

        private Vector3 cibleVisee;
        private float distanceVisee;
        private float lacetVise;
        private float tangageVise;
        private bool enOrbite;
        private bool enDeplacement;
        private Vector2 derniereSouris;
        private float tailleMinZoom = 12f;
        private float tailleMaxZoom = 1200f;
        private Bounds limitesMonde = new Bounds(new Vector3(416f, 0f, 416f), new Vector3(1000f, 100f, 1000f));

        public Camera CameraUnity { get; private set; }

        private void Awake()
        {
            CameraUnity = GetComponent<Camera>();
            CameraUnity.orthographic = false;
            CameraUnity.fieldOfView = 45f;
            CameraUnity.nearClipPlane = 0.8f;
            CameraUnity.farClipPlane = 3500f;
            cibleVisee = Cible;
            distanceVisee = Distance;
            lacetVise = LacetDeg;
            tangageVise = TangageDeg;
            AppliquerTransform(true);
        }

        public void ConfigurerLimites(Bounds limites, bool modeSphere = false)
        {
            ModeSphere = modeSphere;
            limitesMonde = limites;
            float diag = Mathf.Max(limites.size.x, limites.size.z);
            tailleMaxZoom = Mathf.Max(450f, diag * 1.45f);
            tailleMinZoom = 10f;
        }

        public void Cadrer(Vector3 centre, float distance, float tangage = 46f, float lacet = 0f, bool instantane = false)
        {
            Suivre = false;
            cibleVisee = centre;
            distanceVisee = Mathf.Clamp(distance, tailleMinZoom, tailleMaxZoom);
            tangageVise = Mathf.Clamp(tangage, ModeSphere ? -85f : 16f, 86f);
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

        /// <summary>Positionne la caméra à l'extérieur de la sphère face à `pointSurface`.</summary>
        public void CadrerPointSphere(Vector3 pointSurface, float distance, bool instantane = false)
        {
            Suivre = false;
            cibleVisee = pointSurface;
            distanceVisee = Mathf.Clamp(distance, tailleMinZoom, tailleMaxZoom);
            Vector3 dir = pointSurface.sqrMagnitude > 1e-4f ? pointSurface.normalized : Vector3.forward;
            float tang = Mathf.Asin(Mathf.Clamp(dir.y, -0.996f, 0.996f)) * Mathf.Rad2Deg;
            float lacet = Mathf.Atan2(-dir.x, -dir.z) * Mathf.Rad2Deg;
            tangageVise = Mathf.Clamp(tang, -85f, 85f);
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

        public void ZoomerSur(Vector3 position, float distanceSouhaitee = 48f)
        {
            cibleVisee = position;
            distanceVisee = Mathf.Clamp(Mathf.Min(distanceVisee, distanceSouhaitee), tailleMinZoom, tailleMaxZoom);
            if (ModeSphere && position.sqrMagnitude > 1e-4f)
            {
                Vector3 dir = position.normalized;
                tangageVise = Mathf.Clamp(Mathf.Asin(Mathf.Clamp(dir.y, -0.996f, 0.996f)) * Mathf.Rad2Deg, -85f, 85f);
                lacetVise = Mathf.Atan2(-dir.x, -dir.z) * Mathf.Rad2Deg;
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
                    tangageVise = Mathf.Clamp(tangageVise - delta.y * 0.24f, ModeSphere ? -85f : 16f, 86f);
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

            // Borne la cible au voisinage du continent ou de la sphère.
            Vector3 mn = limitesMonde.min;
            Vector3 mx = limitesMonde.max;
            cibleVisee.x = Mathf.Clamp(cibleVisee.x, mn.x - 40f, mx.x + 40f);
            cibleVisee.z = Mathf.Clamp(cibleVisee.z, mn.z - 40f, mx.z + 40f);
            cibleVisee.y = ModeSphere
                ? Mathf.Clamp(cibleVisee.y, mn.y - 40f, mx.y + 40f)
                : Mathf.Clamp(cibleVisee.y, -4f, 45f);

            AppliquerTransform(false);
        }

        private void DeplacerPlan(float droite, float avant, float echelle)
        {
            if (ModeSphere)
            {
                Vector3 rightCam = transform.right;
                Vector3 upCam = transform.up;
                cibleVisee += (rightCam * droite + upCam * avant) * echelle;
                return;
            }
            float rad = lacetVise * Mathf.Deg2Rad;
            Vector3 fwd = new Vector3(Mathf.Sin(rad), 0f, Mathf.Cos(rad));
            Vector3 right = new Vector3(Mathf.Cos(rad), 0f, -Mathf.Sin(rad));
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
            // Caméra placée au sud (-Z) pour lacet = 0, regardant vers le nord (+Z).
            Vector3 dirDepuisCible = new Vector3(
                -Mathf.Sin(radLacet) * cosT,
                Mathf.Sin(radTangage),
                -Mathf.Cos(radLacet) * cosT);

            transform.position = Cible + dirDepuisCible * Distance;
            transform.LookAt(Cible, Vector3.up);
        }
    }
}
