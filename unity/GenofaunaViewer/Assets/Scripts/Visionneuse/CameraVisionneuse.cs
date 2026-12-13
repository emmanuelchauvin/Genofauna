// Caméra de la visionneuse (orthographique, vue de dessus) :
// - molette : zoom vers le point sous la souris ;
// - glisser avec le bouton droit ou du milieu : déplacer la vue ;
// - F : recadrer sur tout le monde ;
// - option « suivre » : la vue reste centrée sur la créature sélectionnée.
// Utilise le nouveau Input System (le projet n'active pas l'ancien).

using System;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Genofauna.Visionneuse
{
    [RequireComponent(typeof(Camera))]
    public class CameraVisionneuse : MonoBehaviour
    {
        [Tooltip("Facteur de zoom par cran de molette.")]
        public float facteurZoom = 1.15f;

        /// <summary>Vrai quand la souris est au-dessus d'un panneau : la caméra
        /// ignore alors la molette et les clics.</summary>
        public Func<bool> SourisSurInterface = () => false;

        /// <summary>Vue centrée sur Cible (désactivé quand on glisse la vue).</summary>
        public bool Suivre;

        /// <summary>Position suivie quand Suivre est vrai (mise à jour par la visionneuse).</summary>
        public Vector2 Cible;

        private Camera cam;
        private Vector2 largeurHauteurMonde = new Vector2(200f, 200f);
        private Vector3? dernierPointGlisse;

        public Camera Camera => cam;

        private void Awake()
        {
            cam = GetComponent<Camera>();
            cam.orthographic = true;
        }

        /// <summary>Taille d'un pixel de l'écran en unités du monde.</summary>
        public float TaillePixel => 2f * cam.orthographicSize / Mathf.Max(1, Screen.height);

        /// <summary>Cadre tout le monde (avec une petite marge).</summary>
        public void Recadrer(float largeur, float hauteur)
        {
            RecadrerZone(new Vector2(largeur / 2f, hauteur / 2f), largeur, hauteur);
        }

        /// <summary>Cadre une zone arbitraire centrée en `centre` (continent ou îlot).</summary>
        public void RecadrerZone(Vector2 centre, float largeur, float hauteur)
        {
            largeurHauteurMonde = new Vector2(largeur, hauteur);
            centreRecadrage = centre;
            float aspect = Mathf.Max(0.1f, cam.aspect);
            cam.orthographicSize = 0.55f * Mathf.Max(hauteur, largeur / aspect);
            transform.position = new Vector3(centre.x, centre.y, -10f);
        }

        private Vector2 centreRecadrage = new Vector2(100f, 100f);

        /// <summary>Point du monde sous la souris.</summary>
        public Vector2 PointSouris()
        {
            Vector2 ecran = Mouse.current != null ? Mouse.current.position.ReadValue() : Vector2.zero;
            return cam.ScreenToWorldPoint(new Vector3(ecran.x, ecran.y, -transform.position.z));
        }

        private void Update()
        {
            var souris = Mouse.current;
            var clavier = Keyboard.current;
            bool surInterface = SourisSurInterface();

            if (clavier != null && clavier.fKey.wasPressedThisFrame && GUIUtility.keyboardControl == 0)
            {
                RecadrerZone(centreRecadrage, largeurHauteurMonde.x, largeurHauteurMonde.y);
            }

            if (souris != null)
            {
                // Zoom vers le point sous la souris : ce point reste fixe à l'écran.
                float molette = souris.scroll.ReadValue().y;
                if (Mathf.Abs(molette) > 0.01f && !surInterface)
                {
                    Vector2 avant = PointSouris();
                    float facteur = molette > 0 ? 1f / facteurZoom : facteurZoom;
                    float maxi = 2f * Mathf.Max(largeurHauteurMonde.x, largeurHauteurMonde.y);
                    cam.orthographicSize = Mathf.Clamp(cam.orthographicSize * facteur, 1f, maxi);
                    if (!Suivre)
                    {
                        Vector2 apres = PointSouris();
                        transform.position += (Vector3)(avant - apres);
                    }
                }

                // Glisser avec le bouton droit ou du milieu (désactive le suivi).
                bool glisse = souris.rightButton.isPressed || souris.middleButton.isPressed;
                bool debut = souris.rightButton.wasPressedThisFrame || souris.middleButton.wasPressedThisFrame;
                if (glisse && (dernierPointGlisse.HasValue || (debut && !surInterface)))
                {
                    Vector3 point = PointSouris();
                    if (dernierPointGlisse.HasValue)
                    {
                        transform.position += dernierPointGlisse.Value - point;
                        Suivre = false;
                    }
                    dernierPointGlisse = PointSouris();
                }
                else
                {
                    dernierPointGlisse = null;
                }
            }

            if (Suivre)
            {
                transform.position = new Vector3(Cible.x, Cible.y, -10f);
            }
        }
    }
}
