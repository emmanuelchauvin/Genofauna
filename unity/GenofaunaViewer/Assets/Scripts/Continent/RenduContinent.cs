// Rendu 2D temps réel du continent 2 × 2 dans un seul maillage dynamique
// (étape 8a). Réutilise TamponMaillage : zéro GameObject par créature ou granule.
//
// Disposition spatiale du continent 2 × 2 (cohérente avec la topologie TOML) :
//   - haut-gauche  : polaire (rang 2, Nord de savane, Ouest d'aride)
//   - haut-droite  : aride   (rang 3, Nord de foret, Est de polaire)
//   - bas-gauche   : savane  (rang 0, Ouest de foret, Sud de polaire)
//   - bas-droite   : foret   (rang 1, Est de savane, Sud d'aride)

using System.Collections.Generic;
using Genofauna.Visionneuse;
using UnityEngine;

namespace Genofauna.Continent
{
    public enum ModeCouleurContinent
    {
        Regime,
        Energie,
        Peur,
        Fatigue,
        Origine,
    }

    public struct EtatIlotRendu
    {
        public string Nom;
        public Vector2 OrigineMonde;
        public GfStatIlot Stats;
        public float[] Obstacles;
        public GfLienFrontiere[] Liens;
        public int NbLiens;
        public GfGranule[] Granules;
        public int NbGranules;
        public GfCreature[] Creatures;
        public int NbCreatures;
    }

    [RequireComponent(typeof(MeshFilter), typeof(MeshRenderer))]
    public class RenduContinent : MonoBehaviour
    {
        /// <summary>Espace visuel entre deux îlots adjacents sur la carte 2 × 2.</summary>
        public const float EcartEntreIlots = 14f;

        public ModeCouleurContinent ModeCouleur = ModeCouleurContinent.Regime;
        public bool AfficherSaisons = true;

        private Mesh maillage;
        private readonly TamponMaillage tampon = new TamponMaillage();

        public int NombreSommets => tampon.NombreSommets;

        // Palette lisible par biome (tons sombres pour faire ressortir créatures & granules).
        private static readonly Color32 FondSavane = new Color32(42, 46, 32, 255);
        private static readonly Color32 FondForet = new Color32(24, 42, 32, 255);
        private static readonly Color32 FondPolaire = new Color32(28, 39, 52, 255);
        private static readonly Color32 FondAride = new Color32(52, 42, 30, 255);
        private static readonly Color32 FondDefaut = new Color32(30, 35, 42, 255);

        private static readonly Color32 CouleurBord = new Color32(130, 145, 160, 255);
        private static readonly Color32 CouleurBordActif = new Color32(245, 220, 110, 255);
        private static readonly Color32 CouleurFourre = new Color32(110, 128, 108, 255);
        private static readonly Color32 CouleurGranule = new Color32(95, 210, 95, 255);
        private static readonly Color32 CouleurCarcasse = new Color32(165, 105, 60, 255);
        private static readonly Color32 CouleurPontOuvert = new Color32(80, 225, 255, 230);
        private static readonly Color32 CouleurPontFerme = new Color32(100, 110, 125, 120);
        private static readonly Color32 CouleurFrontiereOuverte = new Color32(75, 185, 165, 170);

        private static readonly Color32[] CouleursOrigine =
        {
            new Color32(235, 195, 70, 255),  // 1: savane
            new Color32(70, 200, 110, 255),  // 2: foret
            new Color32(95, 185, 250, 255),  // 3: polaire
            new Color32(235, 120, 70, 255),  // 4: aride
        };

        private void Awake()
        {
            maillage = new Mesh { name = "Continent 2x2" };
            maillage.MarkDynamic();
            GetComponent<MeshFilter>().sharedMesh = maillage;
            var renderer = GetComponent<MeshRenderer>();
            if (renderer.sharedMaterial == null)
            {
                var shader = Shader.Find("Universal Render Pipeline/2D/Sprite-Unlit-Default");
                if (shader != null) renderer.sharedMaterial = new Material(shader);
            }
        }

        private void OnDestroy()
        {
            if (maillage != null) Destroy(maillage);
        }

        /// <summary>Position d'affichage (coin bas-gauche) de l'îlot `rang` sur la grille 2 × 2.</summary>
        public static Vector2 OrigineIlot(int rang, float largeur, float hauteur)
        {
            int col = rang % 2;
            int lig = rang / 2;
            return new Vector2(col * (largeur + EcartEntreIlots), lig * (hauteur + EcartEntreIlots));
        }

        public void Effacer()
        {
            tampon.Vider();
            if (maillage != null) tampon.Remplir(maillage);
        }

        public void Dessiner(
            EtatIlotRendu[] ilots,
            int ilotActif,
            int ilotSelection,
            ulong idSelection,
            DetailCreature detailSelection,
            List<Vector2> traceSelection,
            float taillePixel)
        {
            tampon.Vider();
            if (ilots == null || ilots.Length == 0)
            {
                if (maillage != null) tampon.Remplir(maillage);
                return;
            }

            // 1. Fonds de biomes, zone froide, saison tournante, bordures et fourrés.
            for (int r = 0; r < ilots.Length; r++)
            {
                ref readonly EtatIlotRendu ilot = ref ilots[r];
                Vector2 o = ilot.OrigineMonde;
                float w = ilot.Stats.Largeur;
                float h = ilot.Stats.Hauteur;

                tampon.Rectangle(o, o + new Vector2(w, h), CouleurFondBiome(ilot.Nom));

                // Bande froide visuelle au nord pour les îlots polaires (cout_froid_nord > 0).
                if (ilot.Stats.CoutFroidNord > 0.01f)
                {
                    tampon.Rectangle(
                        o + new Vector2(0f, h * 0.62f),
                        o + new Vector2(w, h),
                        new Color32(110, 175, 235, 38));
                    tampon.Rectangle(
                        o + new Vector2(0f, h * 0.82f),
                        o + new Vector2(w, h),
                        new Color32(160, 215, 255, 42));
                }

                // Halo doux montrant le pic courant de la zone fertile tournante (saison rapide).
                if (AfficherSaisons && ilot.Stats.PeriodeSaisonNourriture > 0.01f && ilot.Stats.GradientNordSud > 0.01f)
                {
                    float phase = (float)((2.0 * System.Math.PI * ilot.Stats.TempsS) / ilot.Stats.PeriodeSaisonNourriture);
                    // À t = 0, le gradient Nord-Sud privilégie le Sud (angle = -π/2).
                    float angle = -Mathf.PI * 0.5f + phase;
                    float rayonHalo = Mathf.Min(w, h) * 0.21f;
                    Vector2 pic = o + new Vector2(w * 0.5f, h * 0.5f)
                        + new Vector2(Mathf.Cos(angle) * w * 0.26f, Mathf.Sin(angle) * h * 0.26f);
                    tampon.Disque(pic, rayonHalo, new Color32(120, 235, 120, 22), 20);
                    tampon.Anneau(pic, rayonHalo, Mathf.Max(0.4f, taillePixel * 1.2f),
                        new Color32(120, 235, 120, 55), 24);
                }

                // Cadre de l'îlot.
                float ep = (r == ilotActif ? 2.6f : 1.6f) * taillePixel;
                Color32 cb = r == ilotActif ? CouleurBordActif : CouleurBord;
                tampon.Trait(o, o + new Vector2(w, 0f), ep, cb);
                tampon.Trait(o + new Vector2(w, 0f), o + new Vector2(w, h), ep, cb);
                tampon.Trait(o + new Vector2(w, h), o + new Vector2(0f, h), ep, cb);
                tampon.Trait(o + new Vector2(0f, h), o, ep, cb);

                // Passages frontaliers (ouverts ou ponts cycliques ouverts/fermés).
                DessinerFrontieres(ilot, taillePixel);

                // Obstacles (murs des fourrés).
                if (ilot.Obstacles != null)
                {
                    for (int i = 0; i + 3 < ilot.Obstacles.Length; i += 4)
                    {
                        tampon.Rectangle(
                            o + new Vector2(ilot.Obstacles[i], ilot.Obstacles[i + 1]),
                            o + new Vector2(ilot.Obstacles[i + 2], ilot.Obstacles[i + 3]),
                            CouleurFourre);
                    }
                }
            }

            // 2. Granules (plantes et carcasses qui pâlissent en pourrissant).
            for (int r = 0; r < ilots.Length; r++)
            {
                ref readonly EtatIlotRendu ilot = ref ilots[r];
                Vector2 o = ilot.OrigineMonde;
                float rg = Mathf.Max(0.35f, ilot.Stats.RayonGranule);
                int seg = rg / taillePixel < 2f ? 4 : 6;
                for (int i = 0; i < ilot.NbGranules; i++)
                {
                    GfGranule g = ilot.Granules[i];
                    Color32 col = g.EstCarcasse != 0
                        ? new Color32(
                            CouleurCarcasse.r,
                            CouleurCarcasse.g,
                            CouleurCarcasse.b,
                            (byte)Mathf.Clamp(Mathf.RoundToInt(70f + 185f * g.Fraicheur), 50, 255))
                        : CouleurGranule;
                    tampon.Disque(o + new Vector2(g.X, g.Y), rg, col, seg);
                }
            }

            // 3. Trace et cônes de vision de la créature sélectionnée (sous les corps).
            if (idSelection != 0 && ilotSelection >= 0 && ilotSelection < ilots.Length)
            {
                if (traceSelection != null && traceSelection.Count > 1)
                {
                    float epTrace = Mathf.Max(0.25f, 1.5f * taillePixel);
                    for (int i = 1; i < traceSelection.Count; i++)
                    {
                        float alpha = (float)i / traceSelection.Count;
                        tampon.Trait(traceSelection[i - 1], traceSelection[i], epTrace,
                            new Color32(255, 240, 150, (byte)(alpha * 190f)));
                    }
                }
                if (detailSelection != null && detailSelection.organes != null)
                {
                    if (TrouverCreature(ilots[ilotSelection], idSelection, out GfCreature cSel))
                    {
                        Vector2 posMonde = ilots[ilotSelection].OrigineMonde + new Vector2(cSel.X, cSel.Y);
                        float cos = Mathf.Cos(cSel.Orientation);
                        float sin = Mathf.Sin(cSel.Orientation);
                        foreach (DetailOrgane org in detailSelection.organes)
                        {
                            if (org.kind != "oeil") continue;
                            Vector2 posOeil = posMonde + new Vector2(
                                cos * org.x - sin * org.y,
                                sin * org.x + cos * org.y);
                            tampon.Secteur(posOeil, cSel.Orientation + org.orientation, org.demi_angle,
                                org.portee, new Color32(255, 245, 175, 36), 14);
                        }
                    }
                }
            }

            // 4. Créatures vivantes des 4 îlots.
            for (int r = 0; r < ilots.Length; r++)
            {
                ref readonly EtatIlotRendu ilot = ref ilots[r];
                Vector2 o = ilot.OrigineMonde;
                for (int i = 0; i < ilot.NbCreatures; i++)
                {
                    GfCreature c = ilot.Creatures[i];
                    Vector2 p = o + new Vector2(c.X, c.Y);
                    DessinerCreature(c, p, taillePixel);
                    if (r == ilotSelection && c.Id == idSelection)
                    {
                        tampon.Anneau(p, c.Rayon * 1.65f, Mathf.Max(0.35f, 2.2f * taillePixel),
                            new Color32(255, 255, 255, 240), 28);
                    }
                }
            }

            if (maillage != null) tampon.Remplir(maillage);
        }

        private void DessinerFrontieres(in EtatIlotRendu ilot, float taillePixel)
        {
            if (ilot.Liens == null) return;
            Vector2 o = ilot.OrigineMonde;
            float w = ilot.Stats.Largeur;
            float h = ilot.Stats.Hauteur;
            float ep = Mathf.Max(1.6f, 4.5f * taillePixel);
            float pontProf = EcartEntreIlots * 0.5f;

            for (int i = 0; i < ilot.NbLiens; i++)
            {
                GfLienFrontiere l = ilot.Liens[i];
                Color32 col = l.Cyclique == 0
                    ? CouleurFrontiereOuverte
                    : (l.Ouvert != 0 ? CouleurPontOuvert : CouleurPontFerme);
                Vector2 a, b, normalExt;
                switch (l.BordDepart)
                {
                    case 0: // Nord
                        a = o + new Vector2(l.TMin * w, h);
                        b = o + new Vector2(l.TMax * w, h);
                        normalExt = Vector2.up;
                        break;
                    case 1: // Sud
                        a = o + new Vector2(l.TMin * w, 0f);
                        b = o + new Vector2(l.TMax * w, 0f);
                        normalExt = Vector2.down;
                        break;
                    case 2: // Est
                        a = o + new Vector2(w, l.TMin * h);
                        b = o + new Vector2(w, l.TMax * h);
                        normalExt = Vector2.right;
                        break;
                    default: // Ouest
                        a = o + new Vector2(0f, l.TMin * h);
                        b = o + new Vector2(0f, l.TMax * h);
                        normalExt = Vector2.left;
                        break;
                }
                tampon.Trait(a, b, ep, col);
                // Pont visuel qui traverse l'écart entre deux îlots lorsque ouvert.
                if (l.Ouvert != 0)
                {
                    Color32 colPont = l.Cyclique != 0
                        ? new Color32(80, 225, 255, 85)
                        : new Color32(75, 185, 165, 40);
                    Vector2 a2 = a + normalExt * pontProf;
                    Vector2 b2 = b + normalExt * pontProf;
                    tampon.Quad(a, b, b2, a2, colPont);
                }
            }
        }

        private void DessinerCreature(in GfCreature c, Vector2 pos, float taillePixel)
        {
            float px = c.Rayon / Mathf.Max(1e-4f, taillePixel);
            int seg = px < 3f ? 6 : (px < 8f ? 10 : 16);
            Color32 col = CouleurCreature(c);
            tampon.Disque(pos, c.Rayon, col, seg);

            // Petit repère directionnel (bouche / mâchoire) dès que la créature dépasse 2,5 px.
            if (px >= 2.5f)
            {
                Vector2 avant = new Vector2(Mathf.Cos(c.Orientation), Mathf.Sin(c.Orientation));
                Vector2 gauche = new Vector2(-avant.y, avant.x);
                if (c.Machoire > 0.01f)
                {
                    // Mâchoire triangulaire rouge/ivoire à l'avant.
                    float taille = c.Rayon * (0.45f + 0.35f * c.Machoire);
                    Vector2 pointe = pos + avant * (c.Rayon + taille * 0.7f);
                    Vector2 b1 = pos + avant * (c.Rayon * 0.75f) + gauche * (taille * 0.45f);
                    Vector2 b2 = pos + avant * (c.Rayon * 0.75f) - gauche * (taille * 0.45f);
                    tampon.Triangle(pointe, b1, b2, new Color32(250, 225, 215, 255));
                }
                else
                {
                    // Petit nez clair pour lire le sens de déplacement des herbivores.
                    tampon.Disque(pos + avant * (c.Rayon * 0.85f), c.Rayon * 0.22f,
                        new Color32(230, 245, 230, 235), 6);
                }

                // Deux points d'yeux simples quand assez zoomé.
                if (px >= 6f && c.NbYeux > 0)
                {
                    float rOeil = c.Rayon * 0.19f;
                    Vector2 oG = pos + avant * (c.Rayon * 0.52f) + gauche * (c.Rayon * 0.44f);
                    Vector2 oD = pos + avant * (c.Rayon * 0.52f) - gauche * (c.Rayon * 0.44f);
                    tampon.Disque(oG, rOeil, new Color32(250, 250, 250, 245), 6);
                    tampon.Disque(oD, rOeil, new Color32(250, 250, 250, 245), 6);
                }

                // Halo violet subtil si peur élevée en mode Régime.
                if (ModeCouleur == ModeCouleurContinent.Regime && c.Peur > 0.35f && px >= 5f)
                {
                    tampon.Anneau(pos, c.Rayon * 1.25f, Mathf.Max(0.18f, taillePixel * 1.2f),
                        new Color32(215, 110, 255, (byte)(c.Peur * 200f)), 14);
                }
            }
        }

        private Color32 CouleurCreature(in GfCreature c)
        {
            switch (ModeCouleur)
            {
                case ModeCouleurContinent.Regime:
                    return c.Classe == 2
                        ? new Color32(230, 75, 70, 255)   // carnivore
                        : (c.Classe == 1
                            ? new Color32(235, 200, 65, 255) // omnivore
                            : new Color32(75, 205, 125, 255)); // herbivore
                case ModeCouleurContinent.Energie:
                {
                    float ratio = c.EnergieMax > 0f ? Mathf.Clamp01(c.Energie / c.EnergieMax) : 0f;
                    return Color32.Lerp(new Color32(230, 65, 55, 255), new Color32(65, 145, 245, 255), ratio);
                }
                case ModeCouleurContinent.Peur:
                    return Color32.Lerp(new Color32(60, 95, 130, 255), new Color32(230, 60, 250, 255), Mathf.Clamp01(c.Peur));
                case ModeCouleurContinent.Fatigue:
                    return Color32.Lerp(new Color32(65, 195, 145, 255), new Color32(245, 130, 45, 255), Mathf.Clamp01(c.Fatigue));
                case ModeCouleurContinent.Origine:
                {
                    int idx = Mathf.Clamp(c.IlotOrigine - 1, 0, CouleursOrigine.Length - 1);
                    return CouleursOrigine[idx];
                }
                default:
                    return new Color32(200, 200, 200, 255);
            }
        }

        private static Color32 CouleurFondBiome(string nom)
        {
            if (string.IsNullOrEmpty(nom)) return FondDefaut;
            string n = nom.ToLowerInvariant();
            if (n.Contains("savane")) return FondSavane;
            if (n.Contains("foret")) return FondForet;
            if (n.Contains("polaire")) return FondPolaire;
            if (n.Contains("aride")) return FondAride;
            return FondDefaut;
        }

        private static bool TrouverCreature(in EtatIlotRendu ilot, ulong id, out GfCreature resultat)
        {
            for (int i = 0; i < ilot.NbCreatures; i++)
            {
                if (ilot.Creatures[i].Id == id)
                {
                    resultat = ilot.Creatures[i];
                    return true;
                }
            }
            resultat = default;
            return false;
        }
    }
}
