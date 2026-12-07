// Visionneuse de rejeu (étape 4) : ouvre un fichier .gfrj écrit par l'atelier
// et le rejoue, sans exécuter aucune règle du monde.
//
// Contrôles :
// - Espace : lecture / pause ; flèches gauche et droite : image par image ;
// - vitesses de ×0,25 à ×32 ; barre de temps cliquable ;
// - clic gauche sur une créature : la sélectionner (clic dans le vide ou
//   Échap : désélectionner) ;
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
            Rejeu r = rejeu;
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
                float rayon = rejeu.Vies.TryGetValue(c.Id, out VieCreature vie) ? vie.Description.Rayon : 1f;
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

            PanneauFichier(new Rect(10, 10, 340, 132));
            if (rejeu != null)
            {
                PanneauEnsemble(new Rect(10, 150, 340, 280));
                BarreDeLecture(new Rect(10, hauteur - 74, largeur - 20, 64));
                if (selection != 0) PanneauCreature(new Rect(largeur - 330, 10, 320, 490));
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

            GUI.Label(new Rect(x, y, l, 20), $"Population (max {rejeu.PopulationMax})");
            y += 18;
            Courbe(new Rect(x, y, 300, 50), courbePopulation);
            y += 56;
            GUI.Label(new Rect(x, y, l, 20), "Énergie : granules (vert), créatures (bleu), réservoir (gris)");
            y += 18;
            Courbe(new Rect(x, y, 300, 50), courbeEnergie);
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

        private void PanneauCreature(Rect rect)
        {
            if (!rejeu.Vies.TryGetValue(selection, out VieCreature vie))
            {
                selection = 0;
                return;
            }
            Zone(rect);
            DescriptionCreature d = vie.Description;
            rejeu.Situer(pas, out int numero, out _);
            ImageRejeu image = rejeu.Images[numero];
            int rang = image.RangCreature(selection);
            ulong pasEntier = (ulong)Math.Floor(pas);
            float dt = rejeu.Entete.PasDeTemps;
            float x = rect.x + 10, y = rect.y + 6, l = rect.width - 20;

            GUI.Label(new Rect(x, y, l, 20), $"Créature n° {d.Id}", styleTitre);
            y += 20;
            if (rang < 0)
            {
                string etat = vie.PasMort.HasValue && vie.PasMort.Value <= pasEntier
                    ? $"Morte à {FormaterTemps(rejeu.Temps(vie.PasMort.Value))} : âge {vie.AgeMort * dt:0.0} s, {vie.GranulesMangeesMort} granules mangées"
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
                GUI.Label(new Rect(x, y, l, 20), $"Énergie du corps : {Unites(d.EnergieCorps)} · rayon {d.Rayon:0.0} · masse {d.Masse:0.0}");
                y += 24;

                GUI.Label(new Rect(x, y, l, 20), "Entrées (yeux)", styleTitre);
                y += 20;
                for (int k = 0; k < c.NombreEntrees; k++)
                {
                    float v = image.ValeursCerveau[c.DebutEntrees + k];
                    DessinInterface.Barre(new Rect(x, y, l, 16), v, new Color(0.95f, 0.85f, 0.3f), $"{NomEntree(d, k)} : {v:0.00}");
                    y += 19;
                }
                y += 4;
                GUI.Label(new Rect(x, y, l, 20), "Sorties (commandes)", styleTitre);
                y += 20;
                for (int k = 0; k < c.NombreSorties; k++)
                {
                    float v = image.ValeursCerveau[c.DebutSorties + k];
                    DessinInterface.Barre(new Rect(x, y, l, 16), v, new Color(1f, 0.6f, 0.2f), $"{NomSortie(d, k)} : {v:0.00}");
                    y += 19;
                }
                y += 6;
            }

            GUI.Label(new Rect(x, y, l, 20),
                d.Hasard ? "Cerveau : hasard (commandes tirées au hasard)" : $"Cerveau : réseau, {CablesActifs(d)} câbles actifs",
                styleTitre);
            y += 22;
            SchemaCerveau(new Rect(x, y, l, 190), d, rang >= 0 ? image : null, rang);
            y += 196;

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

        /// <summary>Schéma du cerveau : entrées à gauche, sorties à droite ;
        /// câbles d'épaisseur proportionnelle au poids, verts si positifs,
        /// rouges si négatifs ; neurones colorés selon leur valeur.</summary>
        private void SchemaCerveau(Rect rect, DescriptionCreature d, ImageRejeu image, int rang)
        {
            DessinInterface.Rectangle(rect, new Color(0f, 0f, 0f, 0.35f));
            int entrees = d.NombreEntrees, sorties = d.NombreSorties;
            if (entrees + sorties == 0) return;

            Vector2 Neurone(int n)
            {
                bool entree = n < entrees;
                int rangNeurone = entree ? n : n - entrees;
                int nombre = entree ? entrees : sorties;
                float px = entree ? rect.x + 70 : rect.xMax - 70;
                float py = rect.y + rect.height * (rangNeurone + 1f) / (nombre + 1f);
                return new Vector2(px, py);
            }

            float Valeur(int n)
            {
                if (image == null) return 0f;
                EtatCreature c = image.Creatures[rang];
                if (n < entrees) return n < c.NombreEntrees ? image.ValeursCerveau[c.DebutEntrees + n] : 0f;
                int k = n - entrees;
                return k < c.NombreSorties ? image.ValeursCerveau[c.DebutSorties + k] : 0f;
            }

            if (Event.current.type == EventType.Repaint)
            {
                float poidsMax = 1e-6f;
                foreach (CableRejeu cable in d.Cables) poidsMax = Mathf.Max(poidsMax, Mathf.Abs(cable.Poids));
                foreach (CableRejeu cable in d.Cables)
                {
                    // Pas encore dessinés : les câbles inactifs et ceux des neurones cachés.
                    if (!cable.Actif || cable.Source >= entrees + sorties || cable.Cible >= entrees + sorties) continue;
                    float epaisseur = 1f + 5f * Mathf.Abs(cable.Poids) / poidsMax;
                    Color couleur = cable.Poids >= 0 ? new Color(0.3f, 0.85f, 0.4f, 0.9f) : new Color(0.95f, 0.3f, 0.3f, 0.9f);
                    DessinInterface.Trait(Neurone(cable.Source), Neurone(cable.Cible), epaisseur, couleur);
                }
                for (int n = 0; n < entrees + sorties; n++)
                {
                    Vector2 p = Neurone(n);
                    DessinInterface.Rond(p, 11f, new Color(0.85f, 0.85f, 0.85f));
                    DessinInterface.Rond(p, 9f, Color.Lerp(new Color(0.15f, 0.15f, 0.18f), new Color(1f, 0.85f, 0.2f), Valeur(n)));
                }
            }
            for (int n = 0; n < entrees; n++)
            {
                Vector2 p = Neurone(n);
                GUI.Label(new Rect(rect.x + 4, p.y - 10, 56, 20), NomEntree(d, n));
            }
            for (int k = 0; k < sorties; k++)
            {
                Vector2 p = Neurone(entrees + k);
                float biais = k < d.Biais.Length ? d.Biais[k] : 0f;
                GUI.Label(new Rect(p.x + 14, p.y - 18, 60, 20), NomSortie(d, k));
                GUI.Label(new Rect(p.x + 14, p.y - 2, 60, 20), $"b {biais:0.00}");
            }
        }

        /// <summary>Nom de l'entrée k : l'œil qui l'alimente (gauche ou droit
        /// d'après son orientation), et le canal s'il y en a plusieurs.</summary>
        private static string NomEntree(DescriptionCreature d, int k)
        {
            int yeux = 0;
            foreach (OrganeRejeu o in d.Organes) if (o.Type == TypeOrgane.Oeil) yeux++;
            if (yeux == 0) return $"entrée {k}";
            int canaux = Math.Max(1, d.NombreEntrees / yeux);
            int numeroOeil = k / canaux;
            OrganeRejeu? oeil = NiemeOrgane(d, TypeOrgane.Oeil, numeroOeil);
            string nom = !oeil.HasValue ? $"œil {numeroOeil}"
                : oeil.Value.Orientation > 0 ? "œil G" : oeil.Value.Orientation < 0 ? "œil D" : $"œil {numeroOeil}";
            return canaux > 1 ? $"{nom} c{k % canaux}" : nom;
        }

        /// <summary>Nom de la sortie k : le déplaceur qu'elle commande (gauche ou droit d'après sa position).</summary>
        private static string NomSortie(DescriptionCreature d, int k)
        {
            OrganeRejeu? deplaceur = NiemeOrgane(d, TypeOrgane.Deplaceur, k);
            if (!deplaceur.HasValue) return $"sortie {k}";
            float cote = deplaceur.Value.Position.y;
            return cote > 0 ? "dépl. G" : cote < 0 ? "dépl. D" : $"dépl. {k}";
        }

        private static OrganeRejeu? NiemeOrgane(DescriptionCreature d, TypeOrgane type, int n)
        {
            foreach (OrganeRejeu o in d.Organes)
            {
                if (o.Type != type) continue;
                if (n == 0) return o;
                n--;
            }
            return null;
        }

        private static int CablesActifs(DescriptionCreature d)
        {
            int n = 0;
            foreach (CableRejeu cable in d.Cables) if (cable.Actif) n++;
            return n;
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
        }
    }
}
