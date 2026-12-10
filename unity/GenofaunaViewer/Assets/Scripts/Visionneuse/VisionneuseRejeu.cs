// Visionneuse de rejeu (étapes 4, 5a et 5b) : ouvre un fichier .gfrj écrit par l'atelier
// et le rejoue, sans exécuter aucune règle du monde.
//
// Contrôles :
// - Espace : lecture / pause ; flèches gauche et droite : image par image ;
// - vitesses de ×0,25 à ×32 ; barre de temps cliquable ;
// - clic gauche sur une créature : la sélectionner (clic dans le vide ou
//   Échap : désélectionner) ;
// - « Couleur » : par énergie (rouge → bleu), par lignée (une teinte par
//   fondateur) ou par régime (vert herbivore, jaune omnivore, rouge
//   carnivore) ;
// - molette, glisser (bouton droit ou du milieu), F : voir CameraVisionneuse.
//
// Le fichier s'ouvre par le champ « Fichier » et le bouton « Ouvrir », par
// l'argument de ligne de commande « -rejeu chemin », ou automatiquement : le
// dernier fichier ouvert est mémorisé.
//
// Interface en IMGUI (OnGUI) : tout est dans le code, sans fichier de mise en page.

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Genofauna.Visionneuse
{
    public class VisionneuseRejeu : MonoBehaviour
    {
        private const string CleDernierRejeu = "Genofauna.Visionneuse.DernierRejeu";
        private static readonly float[] Vitesses = { 0.25f, 0.5f, 1f, 2f, 4f, 8f, 16f, 32f };

        public RenduMonde rendu;
        public CameraVisionneuse cameraVisionneuse;

        // Rejeu chargé.
        private Rejeu rejeu;
        private EtatGranules granules;
        private string chemin = "";
        private string message = "";
        private bool messageEstErreur;
        private double secondesChargement;
        private long tailleFichier;
        private Texture2D courbePopulation;
        /// <summary>Population par classe (prédation) : herbivores, omnivores, carnivores.</summary>
        private Texture2D courbeClasses;
        private Texture2D courbeEnergie;

        // Lecture.
        private double pas;
        private bool lecture;
        private int indiceVitesse = 2; // ×1

        // Sélection.
        private ulong selection;

        // Images par seconde, mesurées sur des fenêtres de 0,5 s.
        private int imagesFenetre;
        private float debutFenetre;
        private float imagesParSeconde;

        // Zones de l'interface (pour que la caméra et la sélection ignorent la souris dessus).
        private readonly List<Rect> zonesInterface = new List<Rect>();

        /// <summary>Échelle de l'interface : elle garde la même taille apparente
        /// quelle que soit la définition de l'écran (référence : 720 pixels de haut),
        /// multipliée par un réglage (touches + et -, mémorisé).</summary>
        private float echelle = 1f;
        private const float HauteurDeReference = 720f;
        private const string CleTailleInterface = "Genofauna.Visionneuse.TailleInterface";
        private float tailleInterface = 1f;

        private GUIStyle styleTitre;
        private GUIStyle styleAvertissement;

        private void Start()
        {
            if (cameraVisionneuse != null) cameraVisionneuse.SourisSurInterface = SourisSurInterface;
            tailleInterface = Mathf.Clamp(PlayerPrefs.GetFloat(CleTailleInterface, 1f), 0.5f, 3f);

            string depuisLigneDeCommande = CheminDeLaLigneDeCommande();
            string memorise = PlayerPrefs.GetString(CleDernierRejeu, "");
            if (!string.IsNullOrEmpty(depuisLigneDeCommande))
            {
                chemin = depuisLigneDeCommande;
                Ouvrir();
            }
            else if (!string.IsNullOrEmpty(memorise) && File.Exists(memorise))
            {
                chemin = memorise;
                Ouvrir();
            }
            else
            {
                // Suggestion : le rejeu de démo, dans target/ à la racine du dépôt.
                chemin = Path.GetFullPath(Path.Combine(Application.dataPath, "..", "..", "..", "target", "demo.gfrj"));
                message = "Choisissez un fichier de rejeu (.gfrj), puis « Ouvrir ».";
            }
        }

        private static string CheminDeLaLigneDeCommande()
        {
            string[] arguments = Environment.GetCommandLineArgs();
            for (int i = 0; i + 1 < arguments.Length; i++)
            {
                if (arguments[i] == "-rejeu") return arguments[i + 1];
            }
            return null;
        }

        /// <summary>Charge le fichier du champ « Fichier ».</summary>
        private void Ouvrir()
        {
            string choisi = chemin.Trim().Trim('"');
            try
            {
                var chrono = Stopwatch.StartNew();
                Rejeu charge = Rejeu.Charger(choisi);
                secondesChargement = chrono.Elapsed.TotalSeconds;
                tailleFichier = new FileInfo(choisi).Length;

                rejeu = charge;
                granules = new EtatGranules(rejeu);
                pas = rejeu.PremierPas;
                lecture = true;
                selection = 0;
                ConstruireCourbes();
                if (cameraVisionneuse != null)
                {
                    cameraVisionneuse.Suivre = false;
                    cameraVisionneuse.Recadrer(rejeu.Entete.Largeur, rejeu.Entete.Hauteur);
                }
                PlayerPrefs.SetString(CleDernierRejeu, choisi);
                PlayerPrefs.Save();
                messageEstErreur = rejeu.Fichier.Avertissement != null;
                message = rejeu.Fichier.Avertissement != null
                    ? "Avertissement : " + rejeu.Fichier.Avertissement
                    : $"Chargé en {secondesChargement:0.00} s";
                UnityEngine.Debug.Log($"[Genofauna] Rejeu chargé : {choisi} ({rejeu.NombreImages} images, {secondesChargement:0.00} s)");
            }
            catch (Exception erreur) when (erreur is ExceptionRejeu || erreur is IOException ||
                                           erreur is UnauthorizedAccessException || erreur is ArgumentException ||
                                           erreur is NotSupportedException)
            {
                messageEstErreur = true;
                message = "Erreur : " + erreur.Message;
                UnityEngine.Debug.LogWarning("[Genofauna] " + message);
            }
        }

        private void ConstruireCourbes()
        {
            if (courbePopulation != null) Destroy(courbePopulation);
            if (courbeEnergie != null) Destroy(courbeEnergie);
            if (courbeClasses != null) Destroy(courbeClasses);
            Rejeu r = rejeu;
            float classesMax = 1f;
            foreach (int[] serie in r.PopulationParClasse) foreach (int v in serie) classesMax = Mathf.Max(classesMax, v);
            courbeClasses = DessinInterface.Courbes(300, 50, r.NombreImages,
                (serie, i) => r.PopulationParClasse[serie][i] / classesMax, Reseau.CouleursClasses);
            float populationMax = Mathf.Max(1, r.PopulationMax);
            courbePopulation = DessinInterface.Courbes(300, 50, r.NombreImages,
                (serie, i) => r.Population[i] / populationMax, new[] { Color.white });
            double total = Math.Max(1, r.Entete.EnergieTotaleMax);
            courbeEnergie = DessinInterface.Courbes(300, 50, r.NombreImages, (serie, i) =>
            {
                ResumeImage s = r.Images[i].Resume;
                long v = serie == 0 ? s.EnergieGranules : serie == 1 ? s.EnergieCreatures : s.Reservoir;
                return (float)(v / total);
            }, new[] { new Color(0.35f, 0.8f, 0.35f), new Color(0.4f, 0.6f, 1f), new Color(0.6f, 0.6f, 0.6f) });
        }

        private bool SourisSurInterface()
        {
            if (Mouse.current == null) return false;
            Vector2 p = Mouse.current.position.ReadValue();
            // Coordonnées de l'interface : origine en haut à gauche, à l'échelle.
            var gui = new Vector2(p.x, Screen.height - p.y) / echelle;
            foreach (Rect zone in zonesInterface)
            {
                if (zone.Contains(gui)) return true;
            }
            return false;
        }

        private void Update()
        {
            MesurerImagesParSeconde();
            var clavier = Keyboard.current;
            bool saisie = GUIUtility.keyboardControl != 0; // champ de texte actif

            // Taille de l'interface : + et - (pavé numérique ou clavier principal).
            if (clavier != null && !saisie)
            {
                float avant = tailleInterface;
                if (clavier.numpadPlusKey.wasPressedThisFrame || clavier.equalsKey.wasPressedThisFrame) tailleInterface *= 1.15f;
                if (clavier.numpadMinusKey.wasPressedThisFrame || clavier.minusKey.wasPressedThisFrame) tailleInterface /= 1.15f;
                tailleInterface = Mathf.Clamp(tailleInterface, 0.5f, 3f);
                if (tailleInterface != avant)
                {
                    PlayerPrefs.SetFloat(CleTailleInterface, tailleInterface);
                    PlayerPrefs.Save();
                }
            }
            if (rejeu == null) return;
            if (clavier != null && !saisie)
            {
                if (clavier.spaceKey.wasPressedThisFrame) BasculerLecture();
                if (clavier.rightArrowKey.wasPressedThisFrame) ImageVoisine(+1);
                if (clavier.leftArrowKey.wasPressedThisFrame) ImageVoisine(-1);
                if (clavier.escapeKey.wasPressedThisFrame)
                {
                    selection = 0;
                    if (cameraVisionneuse != null) cameraVisionneuse.Suivre = false;
                }
            }

            if (lecture)
            {
                pas += Vitesses[indiceVitesse] * Time.unscaledDeltaTime / rejeu.Entete.PasDeTemps;
                if (pas >= rejeu.DernierPas)
                {
                    pas = rejeu.DernierPas;
                    lecture = false;
                }
            }

            var souris = Mouse.current;
            if (souris != null && souris.leftButton.wasPressedThisFrame && !SourisSurInterface())
            {
                GUIUtility.keyboardControl = 0;
                Selectionner(cameraVisionneuse.PointSouris());
            }
        }

        private void LateUpdate()
        {
            if (rejeu == null || rendu == null || cameraVisionneuse == null) return;
            rejeu.Situer(pas, out int numero, out float fraction);
            if (selection != 0 && cameraVisionneuse.Suivre &&
                rejeu.PoseCreature(selection, numero, fraction, out Vector2 position, out _))
            {
                cameraVisionneuse.Cible = position;
                cameraVisionneuse.transform.position = new Vector3(position.x, position.y, -10f);
            }
            rendu.Dessiner(rejeu, granules, pas, selection, cameraVisionneuse.TaillePixel);
        }

        private void BasculerLecture()
        {
            if (!lecture && pas >= rejeu.DernierPas) pas = rejeu.PremierPas; // relire depuis le début
            lecture = !lecture;
        }

        /// <summary>Recule ou avance d'une image (et met en pause).</summary>
        private void ImageVoisine(int sens)
        {
            lecture = false;
            int numero = rejeu.ImageAuPas(pas);
            // Entre deux images, reculer ramène d'abord à l'image affichée.
            if (sens < 0 && rejeu.Images[numero].Pas < pas) sens = 0;
            numero = Mathf.Clamp(numero + sens, 0, rejeu.NombreImages - 1);
            pas = rejeu.Images[numero].Pas;
        }

        /// <summary>Sélectionne la créature la plus proche du point cliqué (ou aucune).</summary>
        private void Selectionner(Vector2 point)
        {
            rejeu.Situer(pas, out int numero, out float fraction);
            ImageRejeu image = rejeu.Images[numero];
            ulong meilleure = 0;
            float meilleureDistance = float.MaxValue;
            foreach (EtatCreature c in image.Creatures)
            {
                if (!rejeu.PoseCreature(c.Id, numero, fraction, out Vector2 position, out _)) continue;
                float rayon = rejeu.Vies.TryGetValue(c.Id, out VieCreature vie)
                    ? LecteurRejeu.RayonActuel(c, vie.Description)
                    : 1f;
                float distance = Vector2.Distance(point, position);
                // Marge : une créature minuscule à l'écran reste cliquable.
                float portee = Mathf.Max(rayon * 1.5f, 6f * cameraVisionneuse.TaillePixel);
                if (distance <= portee && distance < meilleureDistance)
                {
                    meilleure = c.Id;
                    meilleureDistance = distance;
                }
            }
            selection = meilleure;
            if (selection == 0) cameraVisionneuse.Suivre = false;
        }

        private void MesurerImagesParSeconde()
        {
            imagesFenetre++;
            float maintenant = Time.unscaledTime;
            if (maintenant - debutFenetre >= 0.5f)
            {
                imagesParSeconde = imagesFenetre / (maintenant - debutFenetre);
                imagesFenetre = 0;
                debutFenetre = maintenant;
            }
        }

        // --- Interface ------------------------------------------------------

        private void OnGUI()
        {
            if (styleTitre == null)
            {
                styleTitre = new GUIStyle(GUI.skin.label) { fontStyle = FontStyle.Bold };
                styleAvertissement = new GUIStyle(GUI.skin.label) { wordWrap = true };
                styleAvertissement.normal.textColor = new Color(1f, 0.75f, 0.3f);
            }
            if (Event.current.type == EventType.Layout) zonesInterface.Clear();

            // Tout est dessiné dans un écran virtuel de 720 pixels de haut,
            // agrandi à la taille réelle (jamais réduit), puis selon le réglage + / -.
            echelle = Mathf.Max(1f, Screen.height / HauteurDeReference) * tailleInterface;
            GUI.matrix = Matrix4x4.Scale(new Vector3(echelle, echelle, 1f));
            float largeur = Screen.width / echelle, hauteur = Screen.height / echelle;

            PanneauFichier(new Rect(10, 10, 340, 152));
            if (rejeu != null)
            {
                PanneauEnsemble(new Rect(10, 170, 340, rejeu.Entete.Predation ? 404 : 290));
                BarreDeLecture(new Rect(10, hauteur - 74, largeur - 20, 64));
                if (selection != 0) PanneauCreature(largeur - 330, 10, 320);
            }
            else
            {
                var zone = new Rect(largeur - 130, hauteur - 34, 120, 24);
                GUI.Label(zone, $"{imagesParSeconde:0} images/s");
            }
        }

        private void Zone(Rect rect)
        {
            if (Event.current.type == EventType.Layout) zonesInterface.Add(rect);
            GUI.Box(rect, GUIContent.none);
        }

        private void PanneauFichier(Rect rect)
        {
            Zone(rect);
            GUILayout.BeginArea(new Rect(rect.x + 8, rect.y + 6, rect.width - 16, rect.height - 12));
            GUILayout.Label("Genofauna — visionneuse de rejeu", styleTitre);
            GUILayout.BeginHorizontal();
            GUILayout.Label("Fichier", GUILayout.Width(46));
            chemin = GUILayout.TextField(chemin, GUILayout.MinWidth(180));
            if (GUILayout.Button("Ouvrir", GUILayout.Width(60)))
            {
                GUIUtility.keyboardControl = 0; // rend la main aux raccourcis clavier
                Ouvrir();
            }
            GUILayout.EndHorizontal();
            if (rejeu != null)
            {
                GUILayout.Label($"{rejeu.NombreImages} images, {tailleFichier / 1e6:0.0} Mo, une image tous les {rejeu.Entete.PasParImage} pas, graine {rejeu.Entete.Graine}");
                if (rejeu.Entete.PasDebut > 0)
                {
                    GUILayout.Label($"Fenêtre de rejeu : de {FormaterTemps(rejeu.Temps(rejeu.PremierPas))} à {FormaterTemps(rejeu.Temps(rejeu.DernierPas))}");
                }
            }
            if (!string.IsNullOrEmpty(message))
            {
                GUILayout.Label(message, messageEstErreur ? styleAvertissement : GUI.skin.label);
            }
            GUILayout.EndArea();
        }

        private void PanneauEnsemble(Rect rect)
        {
            Zone(rect);
            rejeu.Situer(pas, out int numero, out _);
            ImageRejeu image = rejeu.Images[numero];
            ResumeImage r = image.Resume;
            float x = rect.x + 10, y = rect.y + 6, l = rect.width - 20;

            GUI.Label(new Rect(x, y, l, 20), "Vue d'ensemble", styleTitre);
            y += 20;
            GUI.Label(new Rect(x, y, l, 20), $"Créatures : {image.Creatures.Length} vivantes, {rejeu.MortsCumulees[numero]} mortes");
            y += 18;
            GUI.Label(new Rect(x, y, l, 20), $"Granules : {r.NombreGranules}, mangées : {rejeu.RepasCumules[numero]}");
            y += 18;
            GUI.Label(new Rect(x, y, l, 20), $"Énergie : granules {Unites(r.EnergieGranules)}, créatures {Unites(r.EnergieCreatures)},");
            y += 18;
            GUI.Label(new Rect(x, y, l, 20), $"réservoir {Unites(r.Reservoir)}");
            y += 24;
            if (rejeu.Entete.Predation)
            {
                GUI.Label(new Rect(x, y, l, 20), $"Morsures : {rejeu.MorsuresCumulees[numero]}, morts tuées : {rejeu.TueesCumulees[numero]}");
                y += 18;
                int[][] classes = rejeu.PopulationParClasse;
                GUI.Label(new Rect(x, y, l, 20),
                    $"Herbivores {classes[0][numero]} · omnivores {classes[1][numero]} · carnivores {classes[2][numero]}");
                y += 18;
                GUI.Label(new Rect(x, y, l, 20), "Population par classe (vert-bleu, jaune, rouge)");
                y += 18;
                Courbe(new Rect(x, y, 300, 50), courbeClasses);
                y += 60;
            }

            GUI.Label(new Rect(x, y, l, 20), $"Population (max {rejeu.PopulationMax})");
            y += 18;
            Courbe(new Rect(x, y, 300, 50), courbePopulation);
            y += 56;
            GUI.Label(new Rect(x, y, l, 20), "Énergie : granules (vert), créatures (bleu), réservoir (gris)");
            y += 18;
            Courbe(new Rect(x, y, 300, 50), courbeEnergie);
            y += 56;

            // Couleur des créatures : par énergie, par lignée ou par régime.
            GUI.Label(new Rect(x, y, 60, 20), "Couleur");
            ModeCouleur mode = rendu.Couleur;
            if (GUI.Toggle(new Rect(x + 60, y, 76, 20), mode == ModeCouleur.Energie, "Énergie", GUI.skin.button)) mode = ModeCouleur.Energie;
            if (GUI.Toggle(new Rect(x + 140, y, 76, 20), mode == ModeCouleur.Lignee, "Lignée", GUI.skin.button)) mode = ModeCouleur.Lignee;
            if (GUI.Toggle(new Rect(x + 220, y, 76, 20), mode == ModeCouleur.Regime, "Régime", GUI.skin.button)) mode = ModeCouleur.Regime;
            rendu.Couleur = mode;
        }

        /// <summary>Courbe avec le curseur du temps ; un clic s'y déplace.</summary>
        private void Courbe(Rect rect, Texture2D texture)
        {
            if (texture != null) GUI.DrawTexture(rect, texture);
            // Une fenêtre de rejeu ne commence pas au pas 0.
            double premier = rejeu.PremierPas, etendue = rejeu.DernierPas - premier;
            float t = etendue > 0 ? (float)((pas - premier) / etendue) : 0f;
            DessinInterface.Rectangle(new Rect(rect.x + t * (rect.width - 1), rect.y, 1, rect.height), new Color(1f, 0.85f, 0.3f));
            Event e = Event.current;
            if (e.type == EventType.MouseDown && e.button == 0 && rect.Contains(e.mousePosition))
            {
                pas = Math.Round(premier + (e.mousePosition.x - rect.x) / rect.width * etendue);
                e.Use();
            }
        }

        private void BarreDeLecture(Rect rect)
        {
            Zone(rect);
            GUILayout.BeginArea(new Rect(rect.x + 8, rect.y + 6, rect.width - 16, rect.height - 12));
            GUILayout.BeginHorizontal();
            if (GUILayout.Button(lecture ? "Pause" : "Lecture", GUILayout.Width(70))) BasculerLecture();
            if (GUILayout.Button("<", GUILayout.Width(26))) ImageVoisine(-1);
            if (GUILayout.Button(">", GUILayout.Width(26))) ImageVoisine(+1);
            GUILayout.Space(10);
            for (int i = 0; i < Vitesses.Length; i++)
            {
                string nom = "×" + Vitesses[i].ToString("0.##", System.Globalization.CultureInfo.GetCultureInfo("fr-FR"));
                bool choisie = GUILayout.Toggle(i == indiceVitesse, nom, GUI.skin.button, GUILayout.Width(44));
                if (choisie) indiceVitesse = i;
            }
            GUILayout.FlexibleSpace();
            rejeu.Situer(pas, out int numero, out _);
            GUILayout.Label($"{FormaterTemps(rejeu.Temps(pas))} · pas {Math.Floor(pas):0} · image {numero} / {rejeu.NombreImages - 1}", GUILayout.Width(330));
            GUILayout.Label($"{imagesParSeconde:0} images/s · {rendu.NombreSommets / 1000} k sommets", GUILayout.Width(190));
            GUILayout.EndHorizontal();

            // Barre de temps : glisser ou cliquer pour s'y déplacer.
            float nouveau = GUILayout.HorizontalSlider((float)pas, rejeu.PremierPas, rejeu.DernierPas);
            if (Math.Abs(nouveau - pas) > 0.5) pas = Math.Round(nouveau);
            GUILayout.EndArea();
        }

        private void PanneauCreature(float gauche, float haut, float largeurPanneau)
        {
            if (!rejeu.Vies.TryGetValue(selection, out VieCreature vie))
            {
                selection = 0;
                return;
            }
            DescriptionCreature d = vie.Description;
            rejeu.Situer(pas, out int numero, out _);
            ImageRejeu image = rejeu.Images[numero];
            int rang = image.RangCreature(selection);
            ulong pasEntier = (ulong)Math.Floor(pas);
            float dt = rejeu.Entete.PasDeTemps;
            int[] profondeurs = Reseau.Profondeurs(d);
            float hauteurSchema = HauteurSchema(d, profondeurs);

            // Hauteur du panneau : elle suit le nombre d'entrées et la taille du schéma.
            string detailCerveau = DetailCerveau(d);
            bool predation = rejeu.Entete.Predation;
            int canaux = Reseau.NombreCanaux(d);
            // Lignes des entrées : une par entrée, ou une par œil (trois canaux côte à côte).
            int lignesEntrees = canaux > 1 ? d.NombreEntrees / canaux : d.NombreEntrees;
            float hauteurPanneau = 6 + 20 + 3 * 18 + 6 + 22 + hauteurSchema + 6 + 20 + 8;
            if (detailCerveau != null) hauteurPanneau += 18;
            if (predation) hauteurPanneau += 2 * 18;
            hauteurPanneau += rang < 0 ? 40 : 68 + 20 + 19 * lignesEntrees + 4 + 20 + 19 * d.NombreSorties + 6;
            var rect = new Rect(gauche, haut, largeurPanneau, hauteurPanneau);
            Zone(rect);
            float x = rect.x + 10, y = rect.y + 6, l = rect.width - 20;

            GUI.Label(new Rect(x, y, l, 20), $"Créature n° {d.Id}", styleTitre);
            y += 20;

            // Lignée : génération, parent, fondateur, descendants directs.
            GUI.Label(new Rect(x, y, l, 20), $"Génération {d.Generation} · {TexteOrigine(d)}");
            y += 18;
            GUI.Label(new Rect(x, y, l, 20), d.Parent != 0 ? $"Parent : n° {d.Parent}" : "Parent : aucun");
            y += 18;
            DessinInterface.Rectangle(new Rect(x, y + 4, 12, 12), Reseau.CouleurLignee(d.Fondateur));
            GUI.Label(new Rect(x + 18, y, l - 18, 20),
                $"Fondateur n° {d.Fondateur} · descendants directs : {vie.DescendantsA(pasEntier)}");
            y += 18;
            if (predation)
            {
                // Prédation : classe, régime, mâchoire, proies tuées.
                int classe = Reseau.Classe(d);
                DessinInterface.Rectangle(new Rect(x, y + 4, 12, 12), Reseau.CouleursClasses[classe]);
                string machoire = d.Machoire > 0f ? $"mâchoire {d.Machoire:0.00}" : "sans mâchoire";
                GUI.Label(new Rect(x + 18, y, l - 18, 20), $"{Reseau.NomsClasses[classe]} · régime {d.Regime:0.00} · {machoire}");
                y += 18;
                GUI.Label(new Rect(x + 18, y, l - 18, 20), $"Proies tuées : {vie.ProiesTueesA(pasEntier)}");
                y += 18;
            }
            y += 6;

            if (rang < 0)
            {
                string cause = vie.TueePar != 0 ? $", tuée par n° {vie.TueePar}" : "";
                string etat = vie.PasMort.HasValue && vie.PasMort.Value <= pasEntier
                    ? $"Morte à {FormaterTemps(rejeu.Temps(vie.PasMort.Value))} : âge {vie.AgeMort * dt:0.0} s, {vie.GranulesMangeesMort} granules mangées{cause}"
                    : "Pas encore née";
                GUI.Label(new Rect(x, y, l, 40), etat, styleAvertissement);
                y += 40;
            }
            else
            {
                EtatCreature c = image.Creatures[rang];
                GUI.Label(new Rect(x, y, l, 20),
                    $"Âge : {vie.AgeA(pasEntier) * dt:0.0} s · granules mangées : {vie.GranulesMangeesA(pasEntier)}");
                y += 22;
                float max = Math.Max(1, rejeu.Entete.EnergieMaxCreature);
                DessinInterface.Barre(new Rect(x, y, l, 18), c.Energie / max, new Color(0.3f, 0.5f, 0.95f),
                    $"Réserve : {Unites(c.Energie)} / {Unites(rejeu.Entete.EnergieMaxCreature)}");
                y += 22;
                GUI.Label(new Rect(x, y, l, 20),
                    $"Énergie du corps : {Unites(d.EnergieCorps)} · rayon {LecteurRejeu.RayonActuel(c, d):0.00} · masse {d.Masse:0.0}");
                y += 24;

                GUI.Label(new Rect(x, y, l, 20), "Entrées (yeux)", styleTitre);
                y += 20;
                if (canaux > 1)
                {
                    // Une ligne par œil : nourriture, petite créature, danger.
                    float largeurBarre = (l - 64) / canaux;
                    for (int oeil = 0; oeil * canaux < c.NombreEntrees; oeil++)
                    {
                        GUI.Label(new Rect(x, y - 2, 64, 20), Reseau.NomOeil(d, oeil * canaux, out _));
                        for (int canal = 0; canal < canaux && oeil * canaux + canal < c.NombreEntrees; canal++)
                        {
                            float v = image.ValeursCerveau[c.DebutEntrees + oeil * canaux + canal];
                            var zone = new Rect(x + 64 + canal * largeurBarre, y, largeurBarre - 3, 16);
                            string nom = canal < Reseau.CanauxCourts.Length ? Reseau.CanauxCourts[canal] : Reseau.NomCanal(canal);
                            DessinInterface.Barre(zone, v, CouleurCanal(canal), $"{nom} {v:0.00}");
                        }
                        y += 19;
                    }
                }
                else
                {
                    for (int k = 0; k < c.NombreEntrees; k++)
                    {
                        float v = image.ValeursCerveau[c.DebutEntrees + k];
                        DessinInterface.Barre(new Rect(x, y, l, 16), v, new Color(0.95f, 0.85f, 0.3f), $"{Reseau.NomEntree(d, k)} : {v:0.00}");
                        y += 19;
                    }
                }
                y += 4;
                GUI.Label(new Rect(x, y, l, 20), "Sorties (commandes)", styleTitre);
                y += 20;
                for (int k = 0; k < c.NombreSorties; k++)
                {
                    float v = image.ValeursCerveau[c.DebutSorties + k];
                    DessinInterface.Barre(new Rect(x, y, l, 16), v, new Color(1f, 0.6f, 0.2f), $"{Reseau.NomSortie(d, k)} : {v:0.00}");
                    y += 19;
                }
                y += 6;
            }

            GUI.Label(new Rect(x, y, l, 20), TexteCerveau(d), styleTitre);
            y += 22;
            if (detailCerveau != null)
            {
                // Deuxième ligne, pour que le titre tienne dans la largeur du panneau.
                GUI.Label(new Rect(x, y - 2, l, 20), detailCerveau);
                y += 18;
            }
            SchemaCerveau(new Rect(x, y, l, hauteurSchema), d, profondeurs, rang >= 0 ? image : null, rang);
            y += hauteurSchema + 6;

            if (rang >= 0)
            {
                cameraVisionneuse.Suivre = GUI.Toggle(new Rect(x, y, 90, 20), cameraVisionneuse.Suivre, " Suivre");
            }
            if (GUI.Button(new Rect(rect.xMax - 130, y, 120, 20), "Désélectionner"))
            {
                selection = 0;
                cameraVisionneuse.Suivre = false;
            }
        }

        /// <summary>Couleur de la barre d'un canal : jaune (nourriture), vert
        /// (petite créature), rouge (danger).</summary>
        private static Color CouleurCanal(int canal)
        {
            switch (canal)
            {
                // Teintes assez sombres pour que le texte blanc reste lisible.
                case 1: return new Color(0.22f, 0.58f, 0.30f);
                case 2: return new Color(0.75f, 0.22f, 0.20f);
                default: return new Color(0.68f, 0.56f, 0.12f);
            }
        }

        /// <summary>Hauteur du schéma : assez pour la colonne la plus remplie,
        /// sans dépasser 330 pixels (les ronds rapetissent au-delà).</summary>
        private static float HauteurSchema(DescriptionCreature d, int[] profondeurs)
        {
            bool[] visibles = Reseau.Visibles(d);
            int colonnes = 0;
            foreach (int p in profondeurs) colonnes = Math.Max(colonnes, p + 1);
            var parColonne = new int[colonnes];
            for (int n = 0; n < profondeurs.Length; n++) if (visibles[n]) parColonne[profondeurs[n]]++;
            int plusRemplie = 0;
            foreach (int n in parColonne) plusRemplie = Math.Max(plusRemplie, n);
            return Mathf.Clamp(30f + 26f * plusRemplie, 190f, 330f);
        }

        /// <summary>Schéma du cerveau : entrées à gauche, sorties à droite,
        /// neurones cachés entre les deux, en colonnes selon leur profondeur.
        /// Câbles d'épaisseur proportionnelle au poids, verts si positifs,
        /// rouges si négatifs ; câbles inactifs en pointillé gris. Neurones
        /// colorés selon leur valeur (pour les cachés, recalculée : voir Reseau).</summary>
        private void SchemaCerveau(Rect rect, DescriptionCreature d, int[] profondeurs, ImageRejeu image, int rang)
        {
            DessinInterface.Rectangle(rect, new Color(0f, 0f, 0f, 0.35f));
            int entrees = d.NombreEntrees, sorties = d.NombreSorties;
            int total = entrees + sorties + d.NombreCaches;
            if (total == 0) return;

            // Position de chaque neurone : colonne = profondeur, rang dans la colonne.
            // Les sorties sont dans la dernière colonne (la plus profonde).
            int colonneSorties = 1;
            foreach (int p in profondeurs) colonneSorties = Math.Max(colonneSorties, p);
            // Avec plusieurs canaux, les entrées sans câble ne sont pas montrées.
            bool[] visibles = Reseau.Visibles(d);
            int masquees = 0;
            foreach (bool v in visibles) if (!v) masquees++;
            var parColonne = new int[colonneSorties + 1];
            var rangDansColonne = new int[total];
            for (int n = 0; n < total; n++) if (visibles[n]) rangDansColonne[n] = parColonne[profondeurs[n]]++;
            var positions = new Vector2[total];
            int plusRemplie = 0;
            foreach (int nombre in parColonne) plusRemplie = Math.Max(plusRemplie, nombre);
            // Écart vertical entre deux neurones de la colonne la plus remplie :
            // les ronds rapetissent quand il y en a beaucoup.
            float ecart = rect.height / (plusRemplie + 1f);
            float rayonMax = Mathf.Min(11f, 0.45f * ecart);
            float xEntrees = rect.x + 70, xSorties = rect.xMax - 70;
            for (int n = 0; n < total; n++)
            {
                int colonne = profondeurs[n];
                float px = Mathf.Lerp(xEntrees, xSorties, colonne / (float)colonneSorties);
                float py = rect.y + rect.height * (rangDansColonne[n] + 1f) / (parColonne[colonne] + 1f);
                positions[n] = new Vector2(px, py);
            }

            float[] valeurs = ValeursNeurones(d, profondeurs, image, rang);

            if (Event.current.type == EventType.Repaint)
            {
                float poidsMax = 1e-6f;
                foreach (CableRejeu cable in d.Cables) poidsMax = Mathf.Max(poidsMax, Mathf.Abs(cable.Poids));
                foreach (CableRejeu cable in d.Cables)
                {
                    if (cable.Source < 0 || cable.Source >= total || cable.Cible < 0 || cable.Cible >= total) continue;
                    Vector2 a = positions[cable.Source], b = positions[cable.Cible];
                    if (!cable.Actif)
                    {
                        DessinInterface.Pointilles(a, b, 1f, new Color(0.6f, 0.6f, 0.6f, 0.7f));
                        continue;
                    }
                    float epaisseur = 1f + 5f * Mathf.Abs(cable.Poids) / poidsMax;
                    Color couleur = cable.Poids >= 0 ? new Color(0.3f, 0.85f, 0.4f, 0.9f) : new Color(0.95f, 0.3f, 0.3f, 0.9f);
                    DessinInterface.Trait(a, b, epaisseur, couleur);
                }
                for (int n = 0; n < total; n++)
                {
                    if (!visibles[n]) continue;
                    bool cache = n >= entrees + sorties;
                    float rayon = cache ? Mathf.Min(8f, rayonMax) : rayonMax;
                    DessinInterface.Rond(positions[n], rayon, cache ? new Color(0.65f, 0.75f, 0.95f) : new Color(0.85f, 0.85f, 0.85f));
                    // Un caché va de -1 à 1 (tanh) : on montre sa valeur absolue.
                    float v = Mathf.Clamp01(Mathf.Abs(valeurs[n]));
                    DessinInterface.Rond(positions[n], rayon - 2f, Color.Lerp(new Color(0.15f, 0.15f, 0.18f), new Color(1f, 0.85f, 0.2f), v));
                }
            }
            for (int n = 0; n < entrees; n++)
            {
                if (visibles[n]) GUI.Label(new Rect(rect.x + 4, positions[n].y - 10, 64, 20), Reseau.NomEntreeCourt(d, n));
            }
            if (masquees > 0)
            {
                GUI.Label(new Rect(rect.x + 4, rect.yMax - 20, rect.width - 8, 20),
                    $"{masquees} entrée{(masquees > 1 ? "s" : "")} sans câble masquée{(masquees > 1 ? "s" : "")}");
            }
            for (int k = 0; k < sorties; k++)
            {
                Vector2 p = positions[entrees + k];
                float biais = k < d.Biais.Length ? d.Biais[k] : 0f;
                GUI.Label(new Rect(p.x + 14, p.y - 18, 60, 20), Reseau.NomSortie(d, k));
                GUI.Label(new Rect(p.x + 14, p.y - 2, 60, 20), $"b {biais:0.00}");
            }
        }

        /// <summary>Valeurs des neurones à l'image affichée (toutes à 0 si la
        /// créature n'y est pas).</summary>
        private static float[] ValeursNeurones(DescriptionCreature d, int[] profondeurs, ImageRejeu image, int rang)
        {
            if (image == null || rang < 0) return Reseau.Valeurs(d, null, null, profondeurs);
            EtatCreature c = image.Creatures[rang];
            var entrees = new float[c.NombreEntrees];
            Array.Copy(image.ValeursCerveau, c.DebutEntrees, entrees, 0, c.NombreEntrees);
            var sorties = new float[c.NombreSorties];
            Array.Copy(image.ValeursCerveau, c.DebutSorties, sorties, 0, c.NombreSorties);
            return Reseau.Valeurs(d, entrees, sorties, profondeurs);
        }

        /// <summary>Titre du schéma : sorte de cerveau et câbles actifs.</summary>
        private static string TexteCerveau(DescriptionCreature d)
        {
            if (d.Hasard) return "Cerveau : hasard (commandes tirées au hasard)";
            int actifs = 0;
            foreach (CableRejeu cable in d.Cables) if (cable.Actif) actifs++;
            return $"Cerveau : {actifs} câble{Pluriel(actifs)} actif{Pluriel(actifs)}";
        }

        /// <summary>Câbles inactifs et neurones cachés, sur une seconde ligne
        /// (null s'il n'y en a pas).</summary>
        private static string DetailCerveau(DescriptionCreature d)
        {
            if (d.Hasard) return null;
            int inactifs = 0;
            foreach (CableRejeu cable in d.Cables) if (!cable.Actif) inactifs++;
            var morceaux = new List<string>();
            if (inactifs > 0) morceaux.Add($"{inactifs} inactif{Pluriel(inactifs)} (pointillés)");
            if (d.NombreCaches > 0) morceaux.Add($"{d.NombreCaches} neurone{Pluriel(d.NombreCaches)} caché{Pluriel(d.NombreCaches)}");
            return morceaux.Count > 0 ? string.Join(", ", morceaux) : null;
        }

        private static string Pluriel(int n)
        {
            return n > 1 ? "s" : "";
        }

        /// <summary>Comment la créature est née.</summary>
        private static string TexteOrigine(DescriptionCreature d)
        {
            switch (d.Origine)
            {
                case OrigineCreature.Reproduction: return "née d'un parent";
                case OrigineCreature.Reensemencement: return "réensemencement";
                default: return "née au départ";
            }
        }

        /// <summary>Énergie en millièmes → texte en unités (« 12,3 »).</summary>
        private static string Unites(long milliemes)
        {
            return (milliemes / 1000.0).ToString("0.0");
        }

        /// <summary>Temps simulé : « m:ss,s », ou « h:mm:ss » à partir d'une heure.</summary>
        private static string FormaterTemps(double secondes)
        {
            int heures = (int)(secondes / 3600);
            int minutes = (int)(secondes / 60) - 60 * heures;
            double reste = secondes - 3600.0 * heures - 60.0 * minutes;
            return heures > 0 ? $"{heures}:{minutes:00}:{(int)reste:00}" : $"{minutes:0}:{reste:00.0}";
        }

        private void OnDestroy()
        {
            if (courbePopulation != null) Destroy(courbePopulation);
            if (courbeEnergie != null) Destroy(courbeEnergie);
            if (courbeClasses != null) Destroy(courbeClasses);
        }
    }
}
