// Dessin du monde rejoué, vu de dessus : fond et murs, granules (vertes, brunes
// pour les carcasses), billes (grises), créatures (couleur du rouge au bleu
// selon l'énergie, couleur de leur lignée, ou de leur classe selon le régime ;
// organes d'après le plan du corps, mâchoire à l'avant), fondu de 0,5 s à la
// mort, éclair bref au point de chaque morsure ;
// pour la créature sélectionnée : cônes de vision, trace des 10 dernières
// secondes et anneau de sélection.
//
// Tout est rangé dans un seul maillage coloré par sommet, reconstruit à chaque
// image ; le matériau utilise le shader de sprite non éclairé d'URP.

using UnityEngine;

namespace Genofauna.Visionneuse
{
    /// <summary>Couleur des créatures.</summary>
    public enum ModeCouleur
    {
        /// <summary>Du rouge (réserve vide) au bleu (réserve pleine).</summary>
        Energie,
        /// <summary>Une teinte par lignée, tirée du fondateur.</summary>
        Lignee,
        /// <summary>Selon la classe : vert herbivore, jaune omnivore, rouge carnivore.</summary>
        Regime,
    }

    [RequireComponent(typeof(MeshFilter), typeof(MeshRenderer))]
    public class RenduMonde : MonoBehaviour
    {
        /// <summary>Durée du fondu à la mort, en secondes simulées.</summary>
        public const float DureeFondu = 0.5f;
        /// <summary>Durée de la trace de la créature sélectionnée, en secondes simulées.</summary>
        public const float DureeTrace = 10f;

        /// <summary>Durée de l'éclair d'une morsure, en secondes simulées.</summary>
        public const float DureeEclair = 0.3f;

        /// <summary>Couleur des créatures : énergie, lignée ou régime.</summary>
        public ModeCouleur Couleur;

        private static readonly Color32 CouleurFond = new Color32(30, 35, 42, 255);
        private static readonly Color32 CouleurMur = new Color32(150, 160, 170, 255);
        private static readonly Color32 CouleurGranule = new Color32(90, 200, 90, 255);
        private static readonly Color32 CouleurCarcasse = new Color32(150, 95, 55, 255);
        private static readonly Color32 CouleurBille = new Color32(140, 140, 140, 255);
        private static readonly Color CouleurFaible = new Color(0.90f, 0.25f, 0.20f);
        private static readonly Color CouleurForte = new Color(0.25f, 0.50f, 0.95f);

        private Mesh maillage;
        private readonly TamponMaillage tampon = new TamponMaillage();

        /// <summary>Nombre de sommets du dernier dessin (affiché pour les mesures).</summary>
        public int NombreSommets => tampon.NombreSommets;

        private void Awake()
        {
            maillage = new Mesh { name = "Monde rejoué" };
            maillage.MarkDynamic();
            GetComponent<MeshFilter>().sharedMesh = maillage;
            var rendu = GetComponent<MeshRenderer>();
            if (rendu.sharedMaterial == null)
            {
                // Matériau de secours (l'éditeur en assigne un, inclus dans le build).
                var shader = Shader.Find("Universal Render Pipeline/2D/Sprite-Unlit-Default");
                if (shader != null) rendu.sharedMaterial = new Material(shader);
            }
        }

        private void OnDestroy()
        {
            if (maillage != null) Destroy(maillage);
        }

        /// <summary>Efface le dessin (aucun rejeu chargé).</summary>
        public void Effacer()
        {
            tampon.Vider();
            if (maillage != null) tampon.Remplir(maillage);
        }

        /// <summary>Dessine le monde au pas (fractionnaire) donné. taillePixel :
        /// taille d'un pixel de l'écran en unités du monde (pour les traits).</summary>
        public void Dessiner(Rejeu rejeu, EtatGranules granules, double pas, ulong selection, float taillePixel)
        {
            EnteteRejeu e = rejeu.Entete;
            rejeu.Situer(pas, out int numero, out float fraction);
            ImageRejeu image = rejeu.Images[numero];
            ImageRejeu suivante = numero + 1 < rejeu.NombreImages ? rejeu.Images[numero + 1] : null;
            granules.AllerA(numero);

            tampon.Vider();

            // Fond et murs.
            var coinMin = Vector2.zero;
            var coinMax = new Vector2(e.Largeur, e.Hauteur);
            tampon.Rectangle(coinMin, coinMax, CouleurFond);
            float mur = 2f * taillePixel;
            tampon.Trait(new Vector2(0, 0), new Vector2(e.Largeur, 0), mur, CouleurMur);
            tampon.Trait(new Vector2(e.Largeur, 0), new Vector2(e.Largeur, e.Hauteur), mur, CouleurMur);
            tampon.Trait(new Vector2(e.Largeur, e.Hauteur), new Vector2(0, e.Hauteur), mur, CouleurMur);
            tampon.Trait(new Vector2(0, e.Hauteur), new Vector2(0, 0), mur, CouleurMur);
            // Obstacles (murs des fourrés, étape 5c), calculés par le cœur.
            float[] o = rejeu.Obstacles;
            for (int i = 0; i + 3 < o.Length; i += 4)
            {
                tampon.Rectangle(new Vector2(o[i], o[i + 1]), new Vector2(o[i + 2], o[i + 3]), CouleurMur);
            }

            // Granules : moins de segments quand elles sont minuscules à l'écran.
            int segmentsGranule = e.RayonGranule / taillePixel < 2f ? 4 : 8;
            foreach (GranuleRejeu g in granules.Granules)
            {
                tampon.Disque(g.Position, e.RayonGranule,
                    g.Origine == OrigineGranule.Carcasse ? CouleurCarcasse : CouleurGranule, segmentsGranule);
            }

            // Créature sélectionnée : cônes de vision et trace, sous les corps.
            if (selection != 0)
            {
                DessinerTrace(rejeu, selection, pas, numero, fraction, taillePixel);
                DessinerCones(rejeu, selection, image, numero, fraction);
            }

            // Billes (mêmes identifiants dans toutes les images, dans le même ordre).
            for (int i = 0; i < image.Billes.Length; i++)
            {
                Vector2 p = image.Billes[i].Position;
                if (suivante != null && i < suivante.Billes.Length && suivante.Billes[i].Id == image.Billes[i].Id)
                {
                    p = Vector2.Lerp(p, suivante.Billes[i].Position, fraction);
                }
                tampon.Disque(p, e.RayonBille, CouleurBille, 12);
            }

            // Créatures mortes depuis moins de DureeFondu : elles s'effacent.
            double pasFondu = DureeFondu / e.PasDeTemps;
            foreach (VieCreature vie in rejeu.Morts)
            {
                if (!vie.DernierEtat.HasValue || vie.PasMort.Value > pas || pas - vie.PasMort.Value >= pasFondu) continue;
                float alpha = 1f - (float)((pas - vie.PasMort.Value) / pasFondu);
                EtatCreature d = vie.DernierEtat.Value;
                DessinerCreature(vie.Description, LecteurRejeu.RayonActuel(d, vie.Description), d.Position,
                    d.Orientation, 0f, null, 0, 0, alpha, taillePixel, e);
            }

            // Créatures vivantes.
            for (int i = 0; i < image.Creatures.Length; i++)
            {
                EtatCreature c = image.Creatures[i];
                if (!rejeu.Vies.TryGetValue(c.Id, out VieCreature vie)) continue;
                rejeu.PoseCreature(c.Id, numero, fraction, out Vector2 position, out float orientation);
                float ratio = e.EnergieMaxCreature > 0 ? Mathf.Clamp01((float)c.Energie / e.EnergieMaxCreature) : 0f;
                float rayon = LecteurRejeu.RayonActuel(c, vie.Description);
                DessinerCreature(vie.Description, rayon, position, orientation, ratio, image.ValeursCerveau,
                    c.DebutSorties, c.NombreSorties, 1f, taillePixel, e);
                if (c.Id == selection)
                {
                    float r = rayon;
                    tampon.Anneau(position, r * 1.5f, 2f * taillePixel, new Color32(255, 255, 255, 230), 32);
                }
            }

            DessinerEclairs(rejeu, pas, numero, fraction);

            tampon.Remplir(maillage);
            // Limites larges : le maillage n'est jamais écarté par la caméra.
            maillage.bounds = new Bounds(new Vector3(e.Largeur / 2f, e.Hauteur / 2f, 0f),
                new Vector3(e.Largeur * 4f, e.Hauteur * 4f, 10f));
        }

        /// <summary>Rapport entre le rayon actuel et celui de la description :
        /// les positions des organes de la description sont à sa taille.</summary>
        private static float Echelle(DescriptionCreature d, float rayon)
        {
            return d.Rayon > 0f ? rayon / d.Rayon : 1f;
        }

        private static Vector2 Tourner(Vector2 v, float angle)
        {
            float c = Mathf.Cos(angle), s = Mathf.Sin(angle);
            return new Vector2(v.x * c - v.y * s, v.x * s + v.y * c);
        }

        private static Color32 AvecAlpha(Color c, float alpha)
        {
            c.a *= alpha;
            return c;
        }

        /// <summary>Corps, marque de l'avant et organes. Les flammes des déplaceurs
        /// montrent leur commande (sorties du cerveau). Le corps est dessiné au
        /// rayon r donné par le rejeu (un juvénile grandit) ; les organes de la
        /// description sont mis à la même échelle.</summary>
        private void DessinerCreature(DescriptionCreature d, float r, Vector2 position, float orientation,
            float ratioEnergie, float[] valeurs, int debutSorties, int nombreSorties, float alpha, float taillePixel,
            EnteteRejeu e)
        {
            float echelle = Echelle(d, r);
            Color corps;
            switch (Couleur)
            {
                case ModeCouleur.Lignee: corps = Reseau.CouleurLignee(d.Fondateur); break;
                case ModeCouleur.Regime: corps = Reseau.CouleursClasses[Reseau.Classe(d)]; break;
                default: corps = Color.Lerp(CouleurFaible, CouleurForte, ratioEnergie); break;
            }
            bool detaille = r / taillePixel >= 3f;
            Vector2 avant = Tourner(Vector2.right, orientation);
            tampon.Disque(position, r, AvecAlpha(corps, alpha), detaille ? 20 : 10);
            // Mâchoire : deux crocs clairs cernés de sombre, de part et d'autre
            // de la bouche, qui partent du bord du corps et dépassent devant,
            // d'autant plus qu'elle est grande. Dessinés par-dessus le corps,
            // même de loin ; le contour les détache du sol et des cônes de vision.
            if (d.Machoire > 0f)
            {
                Vector2 cote = new Vector2(-avant.y, avant.x);
                float longueur = r * (0.45f + 0.8f * d.Machoire);
                var couleurCroc = AvecAlpha(new Color(0.97f, 0.95f, 0.88f), alpha);
                var couleurContour = AvecAlpha(new Color(0.12f, 0.10f, 0.10f), alpha);
                for (int i = 0; i < 2; i++)
                {
                    float signe = i == 0 ? 1f : -1f;
                    Vector2 exterieur = position + avant * (0.62f * r) + cote * (signe * 0.80f * r);
                    Vector2 interieur = position + avant * (0.95f * r) + cote * (signe * 0.30f * r);
                    Vector2 pointe = position + avant * (r + longueur) + cote * (signe * 0.32f * r);
                    Vector2 centre = (exterieur + interieur + pointe) / 3f;
                    // Contour : le même triangle agrandi autour de son centre.
                    tampon.Triangle(centre + (exterieur - centre) * 1.35f, centre + (interieur - centre) * 1.35f,
                        centre + (pointe - centre) * 1.25f, couleurContour);
                    tampon.Triangle(exterieur, interieur, pointe, couleurCroc);
                }
            }
            if (!detaille) return;

            // Avant : un trait clair du centre vers l'avant.
            tampon.Trait(position, position + avant * (0.75f * r), 0.12f * r, AvecAlpha(new Color(1f, 1f, 1f, 0.6f), alpha));

            int numeroDeplaceur = 0;
            foreach (OrganeRejeu organe in d.Organes)
            {
                Vector2 p = position + Tourner(organe.Position * echelle, orientation);
                float direction = orientation + organe.Orientation;
                Vector2 dir = new Vector2(Mathf.Cos(direction), Mathf.Sin(direction));
                switch (organe.Type)
                {
                    case TypeOrgane.Oeil:
                        tampon.Disque(p, 0.28f * r, AvecAlpha(Color.white, alpha), 10);
                        tampon.Disque(p + dir * (0.12f * r), 0.13f * r, AvecAlpha(Color.black, alpha), 8);
                        break;
                    case TypeOrgane.Deplaceur:
                        // Flamme vers l'arrière, longueur proportionnelle à la commande.
                        float commande = 0f;
                        if (valeurs != null && numeroDeplaceur < nombreSorties)
                        {
                            commande = valeurs[debutSorties + numeroDeplaceur];
                        }
                        if (commande > 0.01f)
                        {
                            Vector2 n = new Vector2(-dir.y, dir.x) * (0.18f * r);
                            Vector2 bout = p - dir * (r * (0.3f + 0.9f * commande));
                            tampon.Triangle(p + n, p - n, bout, AvecAlpha(new Color(1f, 0.65f, 0.2f, 0.85f), alpha));
                        }
                        Vector2 l = dir * (0.3f * r), w = new Vector2(-dir.y, dir.x) * (0.15f * r);
                        tampon.Quad(p - l - w, p + l - w, p + l + w, p - l + w, AvecAlpha(new Color(0.2f, 0.2f, 0.22f), alpha));
                        numeroDeplaceur++;
                        break;
                    case TypeOrgane.Bouche:
                        tampon.Disque(p, 0.25f * r, AvecAlpha(new Color(0.45f, 0.05f, 0.08f), alpha), 10);
                        break;
                }
            }
        }

        /// <summary>Cônes de vision de la créature sélectionnée, chacun avec la
        /// portée et l'ouverture de son œil : plus lumineux quand l'œil voit de
        /// la nourriture (son entrée).</summary>
        private void DessinerCones(Rejeu rejeu, ulong id, ImageRejeu image, int numero, float fraction)
        {
            int rang = image.RangCreature(id);
            if (rang < 0 || !rejeu.Vies.TryGetValue(id, out VieCreature vie)) return;
            rejeu.PoseCreature(id, numero, fraction, out Vector2 position, out float orientation);
            EtatCreature c = image.Creatures[rang];
            float echelle = Echelle(vie.Description, LecteurRejeu.RayonActuel(c, vie.Description));
            // Entrée du canal nourriture (le premier) de chaque œil.
            int canaux = Reseau.NombreCanaux(vie.Description);
            int numeroOeil = 0;
            foreach (OrganeRejeu organe in vie.Description.Organes)
            {
                if (organe.Type != TypeOrgane.Oeil) continue;
                int k = numeroOeil * canaux;
                float vu = k < c.NombreEntrees ? image.ValeursCerveau[c.DebutEntrees + k] : 0f;
                Vector2 p = position + Tourner(organe.Position * echelle, orientation);
                var couleur = new Color(1f, 0.9f, 0.3f, 0.07f + 0.30f * Mathf.Clamp01(vu));
                tampon.Secteur(p, orientation + organe.Orientation, organe.DemiAngle, organe.Portee, couleur, 24);
                numeroOeil++;
            }
        }

        /// <summary>Éclairs des morsures des DureeEclair dernières secondes :
        /// un disque jaune clair à l'avant du mordeur, qui pâlit et rétrécit.</summary>
        private void DessinerEclairs(Rejeu rejeu, double pas, int numero, float fraction)
        {
            double pasEclair = DureeEclair / rejeu.Entete.PasDeTemps;
            for (int j = numero; j >= 0; j--)
            {
                ImageRejeu image = rejeu.Images[j];
                double age = pas - image.Pas;
                if (age > pasEclair) break;
                float force = 1f - (float)(age / pasEclair);
                foreach (Evenement e in image.Evenements)
                {
                    if (e.Type != TypeEvenement.Morsure || !rejeu.Vies.TryGetValue(e.Id, out VieCreature vie)) continue;
                    if (!rejeu.PoseCreature(e.Id, numero, fraction, out Vector2 position, out float orientation)) continue;
                    // Rayon actuel du mordeur, dans l'image affichée.
                    ImageRejeu affichee = rejeu.Images[numero];
                    int rang = affichee.RangCreature(e.Id);
                    float r = rang >= 0
                        ? LecteurRejeu.RayonActuel(affichee.Creatures[rang], vie.Description)
                        : vie.Description.Rayon;
                    Vector2 point = position + Tourner(Vector2.right, orientation) * (1.4f * r);
                    tampon.Disque(point, r * (0.3f + 0.5f * force), new Color(1f, 0.95f, 0.55f, 0.85f * force), 12);
                }
            }
        }

        /// <summary>Trace des DureeTrace dernières secondes : un trait qui s'estompe.</summary>
        private void DessinerTrace(Rejeu rejeu, ulong id, double pas, int numero, float fraction, float taillePixel)
        {
            if (!rejeu.PoseCreature(id, numero, fraction, out Vector2 precedent, out _)) return;
            double pasTrace = DureeTrace / rejeu.Entete.PasDeTemps;
            float epaisseur = 1.5f * taillePixel;
            for (int j = numero; j >= 0; j--)
            {
                ImageRejeu image = rejeu.Images[j];
                double age = pas - image.Pas;
                if (age > pasTrace) break;
                int rang = image.RangCreature(id);
                if (rang < 0) break;
                Vector2 p = image.Creatures[rang].Position;
                float alpha = 0.8f * (1f - (float)(age / pasTrace));
                tampon.Trait(precedent, p, epaisseur, new Color(0.85f, 0.85f, 1f, alpha));
                precedent = p;
            }
        }
    }
}
