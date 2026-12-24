// Contrôleur principal de la scène temps réel 2D du continent 2 × 2 (étape 8a).
//
// Fonctionnalités :
// - simulation temps réel du continent 2 × 2 en appelant `genofauna_ffi.dll`
//   (parallèle rayon côté Rust, sans fichier .gfrj intermédiaire) ;
// - deux presets instantanés : « Champions 40 h (CTRNN) » si présent dans
//   target/plan-a-vague1-7b-40h, ou « Départ neuf (gén. 0) » ;
// - contrôles : Espace (lecture/pause), vitesses ×0,5 à ×50, touches 0 (vue
//   continent) et 1–4 (zoom sur un îlot), F (recadrer), + / - (taille UI) ;
// - clic gauche sur une créature : inspection en direct (vie intérieure :
//   faim, peur, fatigue, effort ; cerveau CTRNN vivant avec constantes τ et
//   boucles récurrentes ; cônes de vision et trace) ;
// - actions propriétaire : transfert direct vers un autre îlot (conservation
//   exacte de l'énergie globale), export bestiaire (.json) et import (.json).

using System;
using System.Collections.Generic;
using System.IO;
using Genofauna.Visionneuse;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Genofauna.Continent
{
    public class ContinentTempsReel : MonoBehaviour
    {
        private static readonly float[] Vitesses = { 0.5f, 1f, 2f, 5f, 10f, 25f, 50f };
        private const float PasParSecondeSimulee = 30f;
        private const float HauteurDeReference = 720f;
        private const string CleTailleInterface = "Genofauna.Continent.TailleInterface";
        private const int MaxPointsTrace = 240;

        public RenduContinent rendu;
        public CameraVisionneuse cameraVisionneuse;

        private ArchipelNatif archipel;
        private EtatIlotRendu[] ilots;
        private string racineDepot;
        private string dossierBestiaire;
        private string[] fichiersBestiaire = Array.Empty<string>();
        private string scenarioActif = "";

        // Simulation temps réel.
        private bool lecture = true;
        private int indiceVitesse = 1; // ×1
        private double accumulateurPas;
        private ulong migrationsSession;

        // Navigation & sélection.
        private int ilotActif = -1; // -1 = vue continent 2×2 ; 0..3 = îlot zoomé
        private int ilotSelection = -1;
        private ulong idSelection;
        private DetailCreature detailSelection;
        private readonly List<Vector2> traceSelection = new List<Vector2>(MaxPointsTrace);
        private float tempsDernierDetail;

        // Retour utilisateur & FPS.
        private string message = "";
        private bool messageEstErreur;
        private int imagesFenetre;
        private float debutFenetre;
        private float fps;

        // Interface IMGUI.
        private readonly List<Rect> zonesInterface = new List<Rect>();
        private float echelle = 1f;
        private float tailleInterface = 1f;
        private Vector2 scrollBestiaire;
        private GUIStyle styleTitre;
        private GUIStyle stylePetit;
        private GUIStyle styleAlerte;
        private GUIStyle styleEtiquetteBiome;

        // Onglet gauche & Top 10 Champions.
        private enum CritereChampion { Descendants, Age, Taille, Generation, Cerveau, Energie }
        private enum FiltreChampion { Tous, Herbivores, Carnivores, Migrants, Ctrnn }
        private struct EntreeChampion
        {
            public int RangIlot;
            public GfCreature Creature;
            public float Score;
        }
        private bool ongletTop10;
        private CritereChampion critereChampion = CritereChampion.Descendants;
        private FiltreChampion filtreChampion = FiltreChampion.Tous;
        private int filtreIlotChampion = -1; // -1 = tout le continent, 0..3 = biome précis
        private bool figerTop10;
        private string rechercheIdTexte = "";
        private readonly List<EntreeChampion> topChampions = new List<EntreeChampion>(10);
        private float tempsDernierTop10 = -10f;

        private void Start()
        {
            if (cameraVisionneuse != null) cameraVisionneuse.SourisSurInterface = SourisSurInterface;
            tailleInterface = Mathf.Clamp(PlayerPrefs.GetFloat(CleTailleInterface, 1f), 0.6f, 2.5f);
            racineDepot = TrouverRacineDepot();
            dossierBestiaire = Path.Combine(racineDepot, "bestiaire");
            Directory.CreateDirectory(dossierBestiaire);
            RafraichirBestiaire();

            string dossier40h = Path.Combine(racineDepot, "target", "plan-a-vague1-7b-40h");
            if (Directory.Exists(Path.Combine(dossier40h, "savane")))
            {
                ChargerContinent(true);
            }
            else
            {
                ChargerContinent(false);
            }
        }

        private void OnDestroy()
        {
            archipel?.Dispose();
            archipel = null;
        }

        private static string TrouverRacineDepot()
        {
            // En éditeur : unity/GenofaunaViewer/Assets -> remonte de 3 niveaux vers la racine.
            string candidat = Path.GetFullPath(Path.Combine(Application.dataPath, "..", "..", ".."));
            if (File.Exists(Path.Combine(candidat, "config", "archipel-2x2-7b-ctrnn.toml")))
                return candidat;
            // En build autonome ou autre emplacement : cherche en remontant.
            string dir = Application.dataPath;
            for (int i = 0; i < 6; i++)
            {
                string parent = Path.GetDirectoryName(dir);
                if (string.IsNullOrEmpty(parent)) break;
                if (File.Exists(Path.Combine(parent, "config", "archipel-2x2-7b-ctrnn.toml")))
                    return parent;
                dir = parent;
            }
            return candidat;
        }

        private void ChargerContinent(bool champions40h)
        {
            archipel?.Dispose();
            archipel = null;
            Deselectionner();
            accumulateurPas = 0.0;
            migrationsSession = 0;

            string configToml = Path.Combine(racineDepot, "config", "archipel-2x2-7b-ctrnn.toml");
            string dossierPop = champions40h
                ? Path.Combine(racineDepot, "target", "plan-a-vague1-7b-40h")
                : null;
            string specDepart = champions40h
                ? null
                : "genomes/proies-5a.json:210;genomes/predateur-amorce.json:15";

            archipel = ArchipelNatif.Creer(configToml, dossierPop, specDepart, out string erreur);
            if (archipel == null)
            {
                AfficherMessage("Erreur chargement : " + erreur, true);
                ilots = null;
                if (rendu != null) rendu.Effacer();
                return;
            }

            int n = archipel.NombreIlots;
            ilots = new EtatIlotRendu[n];
            for (int i = 0; i < n; i++)
            {
                archipel.StatsIlot(i, out GfStatIlot st);
                ilots[i] = new EtatIlotRendu
                {
                    Nom = archipel.NomsIlots[i],
                    OrigineMonde = RenduContinent.OrigineIlot(i, st.Largeur, st.Hauteur),
                    Stats = st,
                    Obstacles = archipel.ObstaclesParIlot[i],
                };
            }
            scenarioActif = champions40h ? "Champions 40 h (CTRNN)" : "Départ neuf (gén. 0)";
            topChampions.Clear();
            tempsDernierTop10 = -10f;
            SynchroniserDonneesRendu();
            CadrerContinent();
            lecture = true;
            AfficherMessage($"Continent chargé ({scenarioActif}) — {n} îlots temps réel.", false);
        }

        private void SynchroniserDonneesRendu()
        {
            if (archipel == null || ilots == null) return;
            for (int i = 0; i < ilots.Length; i++)
            {
                archipel.StatsIlot(i, out ilots[i].Stats);
                ilots[i].NbLiens = archipel.LireLiens(i, ref ilots[i].Liens);
                ilots[i].NbGranules = archipel.LireGranules(i, ref ilots[i].Granules);
                ilots[i].NbCreatures = archipel.LireCreatures(i, ref ilots[i].Creatures);
            }
        }

        private void CadrerContinent()
        {
            ilotActif = -1;
            if (cameraVisionneuse == null || ilots == null || ilots.Length == 0) return;
            Vector2 min = new Vector2(float.MaxValue, float.MaxValue);
            Vector2 max = new Vector2(float.MinValue, float.MinValue);
            foreach (EtatIlotRendu ilot in ilots)
            {
                min = Vector2.Min(min, ilot.OrigineMonde);
                max = Vector2.Max(max, ilot.OrigineMonde + new Vector2(ilot.Stats.Largeur, ilot.Stats.Hauteur));
            }
            cameraVisionneuse.Suivre = false;
            cameraVisionneuse.RecadrerZone((min + max) * 0.5f, (max.x - min.x) * 1.12f, (max.y - min.y) * 1.12f);
        }

        private void ZoomerIlot(int rang)
        {
            if (cameraVisionneuse == null || ilots == null || rang < 0 || rang >= ilots.Length) return;
            ilotActif = rang;
            ref readonly EtatIlotRendu ilot = ref ilots[rang];
            cameraVisionneuse.Suivre = false;
            cameraVisionneuse.RecadrerZone(
                ilot.OrigineMonde + new Vector2(ilot.Stats.Largeur * 0.5f, ilot.Stats.Hauteur * 0.5f),
                ilot.Stats.Largeur * 1.06f,
                ilot.Stats.Hauteur * 1.06f);
        }

        private void Deselectionner()
        {
            idSelection = 0;
            ilotSelection = -1;
            detailSelection = null;
            traceSelection.Clear();
            if (cameraVisionneuse != null) cameraVisionneuse.Suivre = false;
        }

        private void Selectionner(int rangIlot, ulong id, bool centrer = false)
        {
            ilotSelection = rangIlot;
            idSelection = id;
            traceSelection.Clear();
            detailSelection = archipel?.DetailCreature(rangIlot, id);
            tempsDernierDetail = Time.unscaledTime;
            if (centrer && ilots != null && rangIlot >= 0 && rangIlot < ilots.Length)
            {
                if (TrouverPositionCreature(rangIlot, id, out Vector2 p))
                {
                    traceSelection.Add(p);
                    if (cameraVisionneuse != null)
                    {
                        cameraVisionneuse.Cible = p;
                        cameraVisionneuse.Suivre = true;
                    }
                }
            }
        }

        private bool TrouverPositionCreature(int rangIlot, ulong id, out Vector2 pos)
        {
            pos = Vector2.zero;
            if (ilots == null || rangIlot < 0 || rangIlot >= ilots.Length) return false;
            ref readonly EtatIlotRendu ilot = ref ilots[rangIlot];
            for (int i = 0; i < ilot.NbCreatures; i++)
            {
                if (ilot.Creatures[i].Id == id)
                {
                    pos = ilot.OrigineMonde + new Vector2(ilot.Creatures[i].X, ilot.Creatures[i].Y);
                    return true;
                }
            }
            return false;
        }

        private void Update()
        {
            MesurerFps();
            GererEntrees();

            if (archipel != null && ilots != null)
            {
                if (lecture)
                {
                    float vitesse = Vitesses[indiceVitesse];
                    double dt = Math.Min(Time.unscaledDeltaTime, 0.1f);
                    accumulateurPas += dt * PasParSecondeSimulee * vitesse;
                    // Plafond par image pour garder l'interface toujours réactive même à ×50.
                    uint nbPas = (uint)Math.Min(Math.Floor(accumulateurPas), 60.0);
                    if (nbPas > 0)
                    {
                        accumulateurPas -= nbPas;
                        migrationsSession += archipel.Avancer(nbPas);
                        SynchroniserDonneesRendu();
                    }
                }

                // Met à jour la créature sélectionnée (position, trace, détail cerveau).
                if (idSelection != 0 && ilotSelection >= 0 && ilotSelection < ilots.Length)
                {
                    if (TrouverPositionCreature(ilotSelection, idSelection, out Vector2 p))
                    {
                        if (traceSelection.Count == 0 || Vector2.Distance(traceSelection[traceSelection.Count - 1], p) > 0.35f)
                        {
                            traceSelection.Add(p);
                            if (traceSelection.Count > MaxPointsTrace) traceSelection.RemoveAt(0);
                        }
                        if (cameraVisionneuse != null && cameraVisionneuse.Suivre)
                        {
                            cameraVisionneuse.Cible = p;
                        }
                        if (Time.unscaledTime - tempsDernierDetail >= 0.08f || detailSelection == null)
                        {
                            detailSelection = archipel.DetailCreature(ilotSelection, idSelection);
                            tempsDernierDetail = Time.unscaledTime;
                        }
                    }
                    else
                    {
                        // Créature morte ou partie en migration naturelle.
                        AfficherMessage($"Créature #{idSelection} disparue de {ilots[ilotSelection].Nom} (morte ou migrée).", false);
                        Deselectionner();
                    }
                }

                if (rendu != null && cameraVisionneuse != null)
                {
                    rendu.Dessiner(ilots, ilotActif, ilotSelection, idSelection,
                        detailSelection, traceSelection, cameraVisionneuse.TaillePixel);
                }
            }
        }

        private void GererEntrees()
        {
            var clavier = Keyboard.current;
            var souris = Mouse.current;
            bool saisie = GUIUtility.keyboardControl != 0;

            if (clavier != null && !saisie)
            {
                if (clavier.spaceKey.wasPressedThisFrame) lecture = !lecture;
                if (clavier.escapeKey.wasPressedThisFrame) Deselectionner();
                if (clavier.tKey.wasPressedThisFrame)
                {
                    ongletTop10 = !ongletTop10;
                    if (ongletTop10) RecalculerTop10();
                }
                if (clavier.digit0Key.wasPressedThisFrame || clavier.numpad0Key.wasPressedThisFrame) CadrerContinent();
                if (clavier.digit1Key.wasPressedThisFrame || clavier.numpad1Key.wasPressedThisFrame) ZoomerIlot(0);
                if (clavier.digit2Key.wasPressedThisFrame || clavier.numpad2Key.wasPressedThisFrame) ZoomerIlot(1);
                if (clavier.digit3Key.wasPressedThisFrame || clavier.numpad3Key.wasPressedThisFrame) ZoomerIlot(2);
                if (clavier.digit4Key.wasPressedThisFrame || clavier.numpad4Key.wasPressedThisFrame) ZoomerIlot(3);

                float avant = tailleInterface;
                if (clavier.numpadPlusKey.wasPressedThisFrame || clavier.equalsKey.wasPressedThisFrame) tailleInterface *= 1.15f;
                if (clavier.numpadMinusKey.wasPressedThisFrame || clavier.minusKey.wasPressedThisFrame) tailleInterface /= 1.15f;
                tailleInterface = Mathf.Clamp(tailleInterface, 0.6f, 2.5f);
                if (!Mathf.Approximately(tailleInterface, avant))
                {
                    PlayerPrefs.SetFloat(CleTailleInterface, tailleInterface);
                    PlayerPrefs.Save();
                }
            }

            if (souris != null && souris.leftButton.wasPressedThisFrame && !SourisSurInterface()
                && cameraVisionneuse != null && ilots != null)
            {
                Vector2 clic = cameraVisionneuse.PointSouris();
                float marge = Mathf.Max(1.5f, 10f * cameraVisionneuse.TaillePixel);
                int meilleurIlot = -1;
                ulong meilleurId = 0;
                float meilleureDist = float.MaxValue;

                for (int r = 0; r < ilots.Length; r++)
                {
                    ref readonly EtatIlotRendu ilot = ref ilots[r];
                    Vector2 o = ilot.OrigineMonde;
                    if (clic.x < o.x - marge || clic.x > o.x + ilot.Stats.Largeur + marge
                        || clic.y < o.y - marge || clic.y > o.y + ilot.Stats.Hauteur + marge)
                        continue;
                    for (int i = 0; i < ilot.NbCreatures; i++)
                    {
                        GfCreature c = ilot.Creatures[i];
                        Vector2 p = o + new Vector2(c.X, c.Y);
                        float d = Vector2.Distance(clic, p);
                        if (d <= c.Rayon + marge && d < meilleureDist)
                        {
                            meilleureDist = d;
                            meilleurIlot = r;
                            meilleurId = c.Id;
                        }
                    }
                }

                if (meilleurId != 0) Selectionner(meilleurIlot, meilleurId);
                else Deselectionner();
            }
        }

        private void RafraichirBestiaire()
        {
            if (!Directory.Exists(dossierBestiaire))
            {
                fichiersBestiaire = Array.Empty<string>();
                return;
            }
            string[] tous = Directory.GetFiles(dossierBestiaire, "*.json");
            Array.Sort(tous, StringComparer.OrdinalIgnoreCase);
            fichiersBestiaire = tous;
        }

        private void ExporterSelection()
        {
            if (archipel == null || idSelection == 0 || ilotSelection < 0) return;
            string json = archipel.ExporterCreatureJson(ilotSelection, idSelection, out string erreur);
            if (json == null)
            {
                AfficherMessage("Export refusé : " + erreur, true);
                return;
            }
            string nomIlot = ilots[ilotSelection].Nom;
            string classe = detailSelection != null ? NomClasse(detailSelection.classe).ToLowerInvariant() : "creature";
            string nomFichier = $"{nomIlot}-{classe}-{idSelection}.json";
            string chemin = Path.Combine(dossierBestiaire, nomFichier);
            try
            {
                Directory.CreateDirectory(dossierBestiaire);
                File.WriteAllText(chemin, json);
                RafraichirBestiaire();
                AfficherMessage($"Exporté dans bestiaire/{nomFichier}", false);
            }
            catch (IOException e)
            {
                AfficherMessage("Erreur écriture : " + e.Message, true);
            }
        }

        private void ImporterDepuisFichier(string cheminFichier, int rangCible)
        {
            if (archipel == null || ilots == null || rangCible < 0 || rangCible >= ilots.Length) return;
            try
            {
                string json = File.ReadAllText(cheminFichier);
                ulong nouvelId = archipel.ImporterCreatureJson(rangCible, json, out string erreur);
                if (nouvelId == 0)
                {
                    AfficherMessage("Import refusé : " + erreur, true);
                    return;
                }
                SynchroniserDonneesRendu();
                Selectionner(rangCible, nouvelId, centrer: true);
                AfficherMessage($"Importé #{nouvelId} dans {ilots[rangCible].Nom} (réservoir tampon).", false);
            }
            catch (IOException e)
            {
                AfficherMessage("Erreur lecture : " + e.Message, true);
            }
        }

        private void TransfererSelection(int rangDest)
        {
            if (archipel == null || idSelection == 0 || ilotSelection < 0 || ilotSelection == rangDest) return;
            string nomOrig = ilots[ilotSelection].Nom;
            string nomDest = ilots[rangDest].Nom;
            ulong nouvelId = archipel.TransfererCreature(ilotSelection, idSelection, rangDest, out string erreur);
            if (nouvelId == 0)
            {
                AfficherMessage("Transfert refusé : " + erreur, true);
                return;
            }
            SynchroniserDonneesRendu();
            Selectionner(rangDest, nouvelId, centrer: ilotActif >= 0);
            if (ilotActif >= 0) ilotActif = rangDest;
            AfficherMessage($"Transféré de {nomOrig} vers {nomDest} (#{nouvelId}, énergie conservée).", false);
        }

        private void AfficherMessage(string texte, bool estErreur)
        {
            message = texte;
            messageEstErreur = estErreur;
        }

        private void MesurerFps()
        {
            imagesFenetre++;
            float maintenant = Time.unscaledTime;
            if (maintenant - debutFenetre >= 0.5f)
            {
                fps = imagesFenetre / (maintenant - debutFenetre);
                imagesFenetre = 0;
                debutFenetre = maintenant;
            }
        }

        private bool SourisSurInterface()
        {
            if (Mouse.current == null) return false;
            Vector2 p = Mouse.current.position.ReadValue();
            Vector2 gui = new Vector2(p.x, Screen.height - p.y) / echelle;
            foreach (Rect r in zonesInterface)
            {
                if (r.Contains(gui)) return true;
            }
            return false;
        }

        // -------------------------------------------------------------------
        // Interface IMGUI (barre haute + panneau îlots/bestiaire + inspecteur)
        // -------------------------------------------------------------------

        private void OnGUI()
        {
            if (styleTitre == null)
            {
                styleTitre = new GUIStyle(GUI.skin.label) { fontStyle = FontStyle.Bold, fontSize = 13 };
                stylePetit = new GUIStyle(GUI.skin.label) { fontSize = 11 };
                styleAlerte = new GUIStyle(GUI.skin.label) { fontStyle = FontStyle.Bold };
                styleEtiquetteBiome = new GUIStyle(GUI.skin.label)
                {
                    fontStyle = FontStyle.Bold,
                    fontSize = 11,
                    alignment = TextAnchor.MiddleLeft,
                };
            }

            echelle = Mathf.Max(0.5f, (Screen.height / HauteurDeReference) * tailleInterface);
            GUI.matrix = Matrix4x4.TRS(Vector3.zero, Quaternion.identity, new Vector3(echelle, echelle, 1f));
            float W = Screen.width / echelle;
            float H = Screen.height / echelle;
            zonesInterface.Clear();

            DessinerEtiquettesBiomes(W, H);
            DessinerBarreHaute(W);
            DessinerPanneauGauche(H);
            if (idSelection != 0 && detailSelection != null)
            {
                DessinerInspecteurDroit(W, H);
            }
            DessinerBarreBas(W, H);
        }

        private void DessinerEtiquettesBiomes(float W, float H)
        {
            if (ilots == null || cameraVisionneuse == null || cameraVisionneuse.Camera == null) return;
            Camera cam = cameraVisionneuse.Camera;
            for (int i = 0; i < ilots.Length; i++)
            {
                ref readonly EtatIlotRendu ilot = ref ilots[i];
                Vector3 coinHautGauche = new Vector3(
                    ilot.OrigineMonde.x + 2.5f,
                    ilot.OrigineMonde.y + ilot.Stats.Hauteur - 2.5f,
                    0f);
                Vector3 ecran = cam.WorldToScreenPoint(coinHautGauche);
                if (ecran.z <= 0f) continue;
                float gx = ecran.x / echelle;
                float gy = (Screen.height - ecran.y) / echelle;
                // Ne pas dessiner sous les panneaux gauche/droit/haut/bas.
                if (gx < 252f || gx > W - 90f || gy < 46f || gy > H - 48f) continue;
                string lbl = ilot.Nom.ToUpperInvariant();
                Rect badge = new Rect(gx, gy, 72f, 18f);
                DessinInterface.Rectangle(badge, new Color(0.05f, 0.06f, 0.08f, 0.65f));
                Color anc = GUI.contentColor;
                GUI.contentColor = new Color(0.92f, 0.96f, 1f, 0.90f);
                GUI.Label(new Rect(badge.x + 5f, badge.y, badge.width - 6f, badge.height), lbl, styleEtiquetteBiome);
                GUI.contentColor = anc;
            }
        }

        private void DessinerBarreHaute(float W)
        {
            Rect zone = new Rect(8f, 8f, W - 16f, 36f);
            zonesInterface.Add(zone);
            GUI.Box(zone, GUIContent.none);

            float x = zone.x + 8f;
            float y = zone.y + 6f;

            if (GUI.Button(new Rect(x, y, 72f, 24f), lecture ? "Pause" : "Lecture"))
                lecture = !lecture;
            x += 78f;

            if (GUI.Button(new Rect(x, y, 26f, 24f), "-") && indiceVitesse > 0) indiceVitesse--;
            x += 28f;
            GUI.Label(new Rect(x, y + 3f, 44f, 22f), $"×{Vitesses[indiceVitesse]:0.#}", styleTitre);
            x += 44f;
            if (GUI.Button(new Rect(x, y, 26f, 24f), "+") && indiceVitesse + 1 < Vitesses.Length) indiceVitesse++;
            x += 34f;

            // Choix du scénario de démarrage.
            if (GUI.Button(new Rect(x, y, 118f, 24f), "Champions 40 h"))
                ChargerContinent(true);
            x += 122f;
            if (GUI.Button(new Rect(x, y, 92f, 24f), "Départ neuf"))
                ChargerContinent(false);
            x += 100f;

            // Mode de coloration.
            if (rendu != null)
            {
                string[] modes = { "Régime", "Énergie", "Peur", "Fatigue", "Origine" };
                int m = (int)rendu.ModeCouleur;
                if (GUI.Button(new Rect(x, y, 108f, 24f), "Coul: " + modes[m]))
                {
                    rendu.ModeCouleur = (ModeCouleurContinent)((m + 1) % modes.Length);
                }
                x += 112f;
                rendu.AfficherSaisons = GUI.Toggle(new Rect(x, y + 2f, 76f, 22f), rendu.AfficherSaisons, "Saisons");
                x += 80f;
            }

            if (GUI.Button(new Rect(x, y, 76f, 24f), ongletTop10 ? "★ Top 10" : "Top 10 [T]"))
            {
                ongletTop10 = !ongletTop10;
                if (ongletTop10) RecalculerTop10();
            }
            x += 82f;

            // Temps, énergie globale et FPS à droite.
            if (archipel != null && ilots != null && ilots.Length > 0)
            {
                double t = ilots[0].Stats.TempsS;
                int totPop = 0;
                for (int i = 0; i < ilots.Length; i++) totPop += (int)ilots[i].Stats.Population;
                double eGlob = archipel.EnergieGlobale();
                double bud = archipel.BudgetGlobal();
                string info = $"{FormaterTemps(t)}  |  Pop {totPop}  |  E {eGlob:0}/{bud:0}  |  {fps:0} FPS";
                GUI.Label(new Rect(x, y + 3f, Mathf.Max(120f, zone.xMax - x - 8f), 22f), info);
            }
        }

        private void DessinerPanneauGauche(float H)
        {
            if (ilots == null) return;
            float w = 250f;
            Rect zone = new Rect(8f, 52f, w, H - 92f);
            zonesInterface.Add(zone);
            GUI.Box(zone, GUIContent.none);

            float x = zone.x + 8f;
            float y = zone.y + 8f;
            float iw = w - 16f;

            // Deux onglets propres : Îlots & Bestiaire | Top 10 Champions.
            float bwTab = (iw - 4f) * 0.5f;
            if (GUI.Button(new Rect(x, y, bwTab, 24f), !ongletTop10 ? "▶ Îlots & Best." : "Îlots & Best."))
                ongletTop10 = false;
            if (GUI.Button(new Rect(x + bwTab + 4f, y, bwTab, 24f), ongletTop10 ? "▶ ★ Top 10" : "★ Top 10"))
            {
                ongletTop10 = true;
                RecalculerTop10();
            }
            y += 30f;

            if (ongletTop10)
            {
                DessinerOngletTop10(x, y, iw, zone.yMax);
                return;
            }

            if (GUI.Button(new Rect(x, y, iw, 24f), ilotActif < 0 ? "▶ Vue continent [0]" : "Vue continent [0]"))
                CadrerContinent();
            y += 30f;

            // 4 cartes d'îlots cliquables.
            for (int i = 0; i < ilots.Length; i++)
            {
                ref readonly EtatIlotRendu ilot = ref ilots[i];
                Rect carte = new Rect(x, y, iw, 68f);
                bool actif = ilotActif == i;
                DessinInterface.Rectangle(carte, actif
                    ? new Color(0.28f, 0.26f, 0.14f, 0.85f)
                    : new Color(0.10f, 0.12f, 0.16f, 0.78f));

                bool pontOuvert = false;
                for (int k = 0; k < ilot.NbLiens; k++)
                    if (ilot.Liens[k].Cyclique != 0 && ilot.Liens[k].Ouvert != 0) pontOuvert = true;

                string titre = $"[{i + 1}] {ilot.Nom.ToUpperInvariant()}";
                if (pontOuvert) titre += "  ● PONT";
                if (GUI.Button(new Rect(x + 4f, y + 4f, iw - 8f, 20f), titre))
                    ZoomerIlot(i);

                string l1 = $"Pop {ilot.Stats.Population}  (H:{ilot.Stats.Herbivores}  C:{ilot.Stats.Carnivores})  Mig:{ilot.Stats.MigrantsPresents}";
                string l2 = $"Rés {ilot.Stats.Reservoir / 1000f:0.0}k  |  CTRNN {ilot.Stats.PctRecurrent:0}%  |  ±{ilot.Stats.MigrationsEntrantes}";
                GUI.Label(new Rect(x + 6f, y + 27f, iw - 12f, 18f), l1, stylePetit);
                GUI.Label(new Rect(x + 6f, y + 45f, iw - 12f, 18f), l2, stylePetit);
                y += 74f;
            }

            // Section bestiaire (import manuel dans l'îlot cible).
            y += 4f;
            int cibleImport = ilotActif >= 0 ? ilotActif : 0;
            GUI.Label(new Rect(x, y, iw - 66f, 20f), $"Bestiaire → {ilots[cibleImport].Nom}", styleTitre);
            if (GUI.Button(new Rect(x + iw - 62f, y - 2f, 62f, 20f), "Actu."))
                RafraichirBestiaire();
            y += 22f;

            float hautReste = Mathf.Max(40f, zone.yMax - y - 8f);
            if (fichiersBestiaire.Length == 0)
            {
                GUI.Label(new Rect(x, y, iw, 40f),
                    "Aucun fichier dans bestiaire/.\nSélectionnez une créature puis « Exporter ».", stylePetit);
            }
            else
            {
                Rect vue = new Rect(x, y, iw, hautReste);
                Rect contenu = new Rect(0f, 0f, iw - 18f, fichiersBestiaire.Length * 26f);
                scrollBestiaire = GUI.BeginScrollView(vue, scrollBestiaire, contenu);
                for (int i = 0; i < fichiersBestiaire.Length; i++)
                {
                    string nom = Path.GetFileNameWithoutExtension(fichiersBestiaire[i]);
                    if (GUI.Button(new Rect(0f, i * 26f, contenu.width, 23f), "+ " + nom))
                    {
                        ImporterDepuisFichier(fichiersBestiaire[i], cibleImport);
                    }
                }
                GUI.EndScrollView();
            }
        }

        private void DessinerOngletTop10(float x, float y, float iw, float yMax)
        {
            if (!figerTop10 && Time.unscaledTime - tempsDernierTop10 >= 0.45f)
            {
                RecalculerTop10();
            }

            // 1. Recherche directe par numéro #ID.
            GUI.Label(new Rect(x, y, 42f, 20f), "ID #", stylePetit);
            rechercheIdTexte = GUI.TextField(new Rect(x + 34f, y, iw - 82f, 21f), rechercheIdTexte);
            if (GUI.Button(new Rect(x + iw - 44f, y, 44f, 21f), "Aller"))
                RechercherParId();
            y += 27f;

            // 2. Filtre de biome (Tout / Sav / For / Pol / Ari).
            string[] nomsBiomes = { "Tous", "Sav", "For", "Pol", "Ari" };
            float bw5 = (iw - 12f) / 5f;
            for (int b = 0; b < 5; b++)
            {
                int cible = b - 1;
                string txt = filtreIlotChampion == cible ? $"[{nomsBiomes[b]}]" : nomsBiomes[b];
                if (GUI.Button(new Rect(x + b * (bw5 + 3f), y, bw5, 21f), txt))
                {
                    filtreIlotChampion = cible;
                    RecalculerTop10();
                }
            }
            y += 25f;

            // 3. Filtre catégorie (Tous / Herb / Carn / Mig / Mém).
            string[] nomsFiltres = { "Tous", "Herb.", "Carn.", "Mig.", "Mém." };
            for (int f = 0; f < 5; f++)
            {
                bool actif = (int)filtreChampion == f;
                string txt = actif ? $"[{nomsFiltres[f]}]" : nomsFiltres[f];
                if (GUI.Button(new Rect(x + f * (bw5 + 3f), y, bw5, 21f), txt))
                {
                    filtreChampion = (FiltreChampion)f;
                    RecalculerTop10();
                }
            }
            y += 27f;

            // 4. Critère de tri (2 rangées de 3 boutons).
            GUI.Label(new Rect(x, y, iw - 66f, 18f), "Classer par :", styleTitre);
            if (GUI.Button(new Rect(x + iw - 62f, y - 2f, 62f, 20f), figerTop10 ? "Figé ✓" : "Figer"))
            {
                figerTop10 = !figerTop10;
                if (!figerTop10) RecalculerTop10();
            }
            y += 21f;

            string[] nomsCriteres = { "Desc.", "Âge", "Taille", "Gén.", "Cerveau", "Énergie" };
            float bw3 = (iw - 8f) / 3f;
            for (int c = 0; c < 6; c++)
            {
                int col = c % 3;
                int lig = c / 3;
                bool actif = (int)critereChampion == c;
                string txt = actif ? $"▶ {nomsCriteres[c]}" : nomsCriteres[c];
                if (GUI.Button(new Rect(x + col * (bw3 + 4f), y + lig * 24f, bw3, 22f), txt))
                {
                    critereChampion = (CritereChampion)c;
                    RecalculerTop10();
                }
            }
            y += 54f;

            // 5. Liste Top 10 cliquable (1 clic = sélection + zoom/suivi caméra).
            if (topChampions.Count == 0)
            {
                GUI.Label(new Rect(x, y, iw, 36f), "Aucune créature ne correspond\naux filtres sélectionnés.", stylePetit);
                return;
            }

            float ligneH = Mathf.Min(34f, Mathf.Max(26f, (yMax - y - 10f) / 10f));
            for (int i = 0; i < topChampions.Count; i++)
            {
                EntreeChampion e = topChampions[i];
                bool estSel = e.RangIlot == ilotSelection && e.Creature.Id == idSelection;
                Rect r = new Rect(x, y + i * (ligneH + 2f), iw, ligneH);
                DessinInterface.Rectangle(r, estSel
                    ? new Color(0.32f, 0.28f, 0.12f, 0.92f)
                    : new Color(0.09f, 0.11f, 0.15f, 0.80f));

                // Pastille de classe à gauche.
                Color colClasse = e.Creature.Classe == 2
                    ? new Color(0.90f, 0.30f, 0.28f)
                    : (e.Creature.Classe == 1 ? new Color(0.92f, 0.78f, 0.25f) : new Color(0.30f, 0.82f, 0.50f));
                DessinInterface.Rectangle(new Rect(r.x + 2f, r.y + 3f, 4f, r.height - 6f), colClasse);

                string tagIlot = AbrevIlot(e.RangIlot);
                string etoile = e.Creature.EstRecurrent != 0 ? "★" : "";
                string titreLigne = $"{i + 1}. #{e.Creature.Id} {etoile} ({tagIlot}) — {LibelleScoreChampion(e.Creature)}";
                if (GUI.Button(new Rect(r.x + 8f, r.y + 2f, r.width - 10f, r.height - 4f), titreLigne))
                {
                    SelectionnerEtZoomer(e.RangIlot, e.Creature.Id);
                }
            }
        }

        private void SelectionnerEtZoomer(int rangIlot, ulong id)
        {
            if (ilots == null || rangIlot < 0 || rangIlot >= ilots.Length) return;
            if (!TrouverPositionCreature(rangIlot, id, out Vector2 pos))
            {
                AfficherMessage($"Créature #{id} introuvable (morte ou migrée).", true);
                RecalculerTop10();
                return;
            }
            Selectionner(rangIlot, id, centrer: true);
            if (cameraVisionneuse != null && cameraVisionneuse.Camera != null)
            {
                // Zoom confortable pour bien voir la créature et son voisinage.
                cameraVisionneuse.Camera.orthographicSize = Mathf.Min(cameraVisionneuse.Camera.orthographicSize, 28f);
                cameraVisionneuse.Cible = pos;
                cameraVisionneuse.Suivre = true;
            }
            AfficherMessage($"Focus sur #{id} ({ilots[rangIlot].Nom}).", false);
        }

        private void RechercherParId()
        {
            if (ilots == null) return;
            string propre = rechercheIdTexte.Trim().TrimStart('#');
            if (!ulong.TryParse(propre, out ulong cible) || cible == 0)
            {
                AfficherMessage("Saisissez un numéro d'identifiant valide (ex. 49).", true);
                return;
            }
            for (int r = 0; r < ilots.Length; r++)
            {
                if (TrouverPositionCreature(r, cible, out _))
                {
                    SelectionnerEtZoomer(r, cible);
                    return;
                }
            }
            AfficherMessage($"Créature #{cible} introuvable dans le continent.", true);
        }

        private void RecalculerTop10()
        {
            tempsDernierTop10 = Time.unscaledTime;
            topChampions.Clear();
            if (ilots == null) return;

            for (int r = 0; r < ilots.Length; r++)
            {
                if (filtreIlotChampion >= 0 && r != filtreIlotChampion) continue;
                ref readonly EtatIlotRendu ilot = ref ilots[r];
                ushort codeIlot = ilot.Stats.CodeIlot;
                for (int i = 0; i < ilot.NbCreatures; i++)
                {
                    GfCreature c = ilot.Creatures[i];
                    if (!PasseFiltre(c, codeIlot)) continue;
                    float score = ScoreChampion(c);
                    if (topChampions.Count < 10 || score > topChampions[topChampions.Count - 1].Score)
                    {
                        var entree = new EntreeChampion { RangIlot = r, Creature = c, Score = score };
                        int pos = topChampions.Count;
                        while (pos > 0 && topChampions[pos - 1].Score < score) pos--;
                        topChampions.Insert(pos, entree);
                        if (topChampions.Count > 10) topChampions.RemoveAt(10);
                    }
                }
            }
        }

        private bool PasseFiltre(in GfCreature c, ushort codeIlot)
        {
            switch (filtreChampion)
            {
                case FiltreChampion.Herbivores: return c.Classe == 0;
                case FiltreChampion.Carnivores: return c.Classe == 2;
                case FiltreChampion.Migrants: return c.IlotOrigine != codeIlot;
                case FiltreChampion.Ctrnn: return c.EstRecurrent != 0;
                default: return true;
            }
        }

        private float ScoreChampion(in GfCreature c)
        {
            switch (critereChampion)
            {
                case CritereChampion.Descendants: return c.Descendants + c.AgePas * 1e-6f;
                case CritereChampion.Age: return c.AgePas + c.Descendants * 1e-3f;
                case CritereChampion.Taille: return c.Rayon;
                case CritereChampion.Generation: return c.Generation + c.Descendants * 1e-4f;
                case CritereChampion.Cerveau: return c.NbCablesActifs + (c.EstRecurrent != 0 ? 0.5f : 0f);
                case CritereChampion.Energie: return c.Energie;
                default: return 0f;
            }
        }

        private string LibelleScoreChampion(in GfCreature c)
        {
            switch (critereChampion)
            {
                case CritereChampion.Descendants: return $"{c.Descendants} desc.";
                case CritereChampion.Age: return $"{c.AgePas / PasParSecondeSimulee:0} s";
                case CritereChampion.Taille: return $"r={c.Rayon:0.00}";
                case CritereChampion.Generation: return $"gén.{c.Generation}";
                case CritereChampion.Cerveau: return $"{c.NbCablesActifs} câb.";
                case CritereChampion.Energie: return $"E {c.Energie:0}";
                default: return "";
            }
        }

        private string AbrevIlot(int rang)
        {
            if (ilots == null || rang < 0 || rang >= ilots.Length) return "?";
            string n = ilots[rang].Nom;
            return n.Length >= 3 ? n.Substring(0, 3) : n;
        }

        private void DessinerInspecteurDroit(float W, float H)
        {
            float w = 310f;
            Rect zone = new Rect(W - w - 8f, 52f, w, H - 92f);
            zonesInterface.Add(zone);
            GUI.Box(zone, GUIContent.none);

            DetailCreature d = detailSelection;
            float x = zone.x + 10f;
            float y = zone.y + 8f;
            float iw = w - 20f;

            // En-tête identité + Suivre + Fermer.
            string titre = $"#{d.id} · {NomClasse(d.classe)} ({d.ilot})";
            GUI.Label(new Rect(x, y, iw - 92f, 22f), titre, styleTitre);
            if (cameraVisionneuse != null)
            {
                if (GUI.Button(new Rect(x + iw - 90f, y - 2f, 62f, 22f), cameraVisionneuse.Suivre ? "Suivi ✓" : "Suivre"))
                    cameraVisionneuse.Suivre = !cameraVisionneuse.Suivre;
            }
            if (GUI.Button(new Rect(x + iw - 24f, y - 2f, 24f, 22f), "×"))
                Deselectionner();
            y += 24f;

            string orig = NomOrigine(d.ilot_origine);
            bool native = ilotSelection >= 0 && ilots[ilotSelection].Stats.CodeIlot == d.ilot_origine;
            string lBio = $"Gén. {d.generation}  |  Âge {d.age_s:0.0} s  |  r={d.rayon:0.00}  |  Desc. {d.descendants}";
            string lOrig = (native ? $"Native ({orig})" : $"Migrante de {orig}")
                + (d.est_recurrent ? "  |  CTRNN actif" : "  |  Réactif");
            GUI.Label(new Rect(x, y, iw, 18f), lBio, stylePetit);
            y += 17f;
            GUI.Label(new Rect(x, y, iw, 18f), lOrig, stylePetit);
            y += 22f;

            // Barres de vie intérieure.
            float ratioE = d.energie_max > 0f ? Mathf.Clamp01(d.energie / d.energie_max) : 0f;
            DessinInterface.Barre(new Rect(x, y, iw, 18f), ratioE, new Color(0.25f, 0.55f, 0.95f),
                $"Énergie : {d.energie:0.0} / {d.energie_max:0}");
            y += 21f;
            DessinInterface.Barre(new Rect(x, y, iw, 18f), d.faim, new Color(0.85f, 0.60f, 0.15f),
                $"Faim : {d.faim * 100f:0} %");
            y += 21f;
            DessinInterface.Barre(new Rect(x, y, iw, 18f), d.peur, new Color(0.68f, 0.25f, 0.85f),
                $"Peur : {d.peur * 100f:0} %");
            y += 21f;
            DessinInterface.Barre(new Rect(x, y, iw, 18f), d.fatigue, new Color(0.90f, 0.35f, 0.20f),
                $"Fatigue : {d.fatigue * 100f:0} %");
            y += 21f;
            Rect rEff = new Rect(x, y, iw, 18f);
            DessinInterface.Barre(rEff, d.effort, new Color(0.15f, 0.72f, 0.58f),
                $"Effort : {d.effort:0.00}");
            // Repère vertical du seuil de sprint à 0,50 (sans couper le texte).
            float xSeuil = rEff.x + rEff.width * 0.5f;
            DessinInterface.Rectangle(new Rect(xSeuil - 1f, rEff.y, 2f, rEff.height), Color.white);
            GUI.Label(new Rect(xSeuil + 4f, rEff.y - 1f, 68f, 18f), "seuil 0,50", stylePetit);
            y += 25f;

            // Actions propriétaire : transfert direct + export JSON.
            GUI.Label(new Rect(x, y, iw, 18f), "Transférer vers un autre îlot :", styleTitre);
            y += 20f;
            if (ilots != null)
            {
                float bw = (iw - 8f) / 3f;
                float bx = x;
                for (int r = 0; r < ilots.Length; r++)
                {
                    if (r == ilotSelection) continue;
                    if (GUI.Button(new Rect(bx, y, bw, 24f), "→ " + ilots[r].Nom))
                    {
                        TransfererSelection(r);
                        return;
                    }
                    bx += bw + 4f;
                }
                y += 28f;
            }
            if (GUI.Button(new Rect(x, y, iw, 24f), "Exporter dans bestiaire/ (.json)"))
                ExporterSelection();
            y += 30f;

            // Schéma vivant du cerveau CTRNN.
            GUI.Label(new Rect(x, y, iw, 18f),
                $"Cerveau ({d.neurones_caches?.Length ?? 0} cachés, {CompterCablesActifs(d)} câbles)", styleTitre);
            y += 20f;
            float hautCerveau = Mathf.Max(110f, zone.yMax - y - 8f);
            DessinerCerveauCtrnn(new Rect(x, y, iw, hautCerveau), d);
        }

        private void DessinerCerveauCtrnn(Rect zone, DetailCreature d)
        {
            DessinInterface.Rectangle(zone, new Color(0.05f, 0.06f, 0.09f, 0.85f));
            int nEntrees = d.nb_entrees;
            int nSorties = d.nb_sorties;
            int nCaches = d.neurones_caches != null ? d.neurones_caches.Length : 0;
            int total = nEntrees + nSorties + nCaches;
            if (total == 0) return;

            // On affiche les entrées câblées (ou les 3 internes) + tous les cachés + les 2 sorties.
            var visible = new bool[total];
            for (int n = nEntrees; n < total; n++) visible[n] = true;
            if (d.cables != null)
            {
                foreach (DetailCable cb in d.cables)
                {
                    if (cb.actif && cb.source >= 0 && cb.source < nEntrees) visible[cb.source] = true;
                }
            }
            // Toujours montrer les entrées internes câblées ou au moins une entrée.
            var colEntrees = new List<int>();
            var colCaches = new List<int>();
            var colSorties = new List<int>();
            for (int i = 0; i < nEntrees; i++) if (visible[i]) colEntrees.Add(i);
            for (int i = 0; i < nCaches; i++) colCaches.Add(nEntrees + nSorties + i);
            for (int i = 0; i < nSorties; i++) colSorties.Add(nEntrees + i);

            var pos = new Vector2[total];
            float xE = zone.x + 56f;
            float xC = zone.x + zone.width * 0.54f;
            float xS = zone.xMax - 42f;
            PlacerColonne(colEntrees, xE, zone.y + 14f, zone.yMax - 14f, pos);
            PlacerColonne(colCaches, xC, zone.y + 16f, zone.yMax - 16f, pos);
            PlacerColonne(colSorties, xS, zone.y + 36f, zone.yMax - 36f, pos);

            // Câbles : actifs en plein, récurrents en doré/orange.
            if (d.cables != null)
            {
                foreach (DetailCable cb in d.cables)
                {
                    if (!cb.actif || cb.source < 0 || cb.source >= total || cb.cible < 0 || cb.cible >= total) continue;
                    float ep = Mathf.Clamp(0.8f + Mathf.Abs(cb.poids) * 0.7f, 0.8f, 3.2f);
                    Color col = cb.recurrent
                        ? (cb.poids >= 0f ? new Color(1f, 0.78f, 0.20f, 0.92f) : new Color(1f, 0.42f, 0.15f, 0.92f))
                        : (cb.poids >= 0f ? new Color(0.30f, 0.85f, 0.45f, 0.78f) : new Color(0.92f, 0.30f, 0.30f, 0.78f));

                    if (cb.source == cb.cible)
                    {
                        // Auto-boucle dessinée comme petit anneau au-dessus du neurone.
                        Vector2 p = pos[cb.source];
                        DessinInterface.Rond(p + new Vector2(0f, -10f), 7f, col);
                        DessinInterface.Rond(p + new Vector2(0f, -10f), 4.5f, new Color(0.05f, 0.06f, 0.09f, 1f));
                    }
                    else
                    {
                        DessinInterface.Trait(pos[cb.source], pos[cb.cible], ep, col);
                    }
                }
            }

            // Neurones d'entrée.
            foreach (int idx in colEntrees)
            {
                float v = (d.entrees != null && idx < d.entrees.Length) ? Mathf.Clamp01(d.entrees[idx]) : 0f;
                bool estInterne = idx >= d.nb_yeux * d.nb_canaux;
                Color c = estInterne
                    ? Color.Lerp(new Color(0.35f, 0.25f, 0.50f), new Color(0.95f, 0.65f, 1f), v)
                    : Color.Lerp(new Color(0.22f, 0.30f, 0.38f), new Color(0.45f, 0.95f, 0.55f), v);
                DessinInterface.Rond(pos[idx], 5.5f, c);
                GUI.Label(new Rect(zone.x + 4f, pos[idx].y - 8f, 48f, 16f), NomEntreeCourt(d, idx), stylePetit);
            }

            // Neurones cachés CTRNN (couleur selon h(t) dans [-1, +1] + étiquette τ).
            for (int k = 0; k < nCaches; k++)
            {
                int idx = nEntrees + nSorties + k;
                DetailNeuroneCache nc = d.neurones_caches[k];
                float h = Mathf.Clamp(nc.etat, -1f, 1f);
                Color c = h >= 0f
                    ? Color.Lerp(new Color(0.25f, 0.28f, 0.34f), new Color(1f, 0.85f, 0.25f), h)
                    : Color.Lerp(new Color(0.25f, 0.28f, 0.34f), new Color(0.25f, 0.65f, 1f), -h);
                DessinInterface.Rond(pos[idx], 7f, c);
                string tauLbl = nc.tau > 0f
                    ? (nc.tau >= 10f ? $"{nc.tau:0}s" : (nc.tau >= 1f ? $"{nc.tau:0.0}s" : $"{nc.tau:0.00}s"))
                    : "inst.";
                float dxLbl = (nCaches > 6 && (k % 2 == 1)) ? -42f : 9f;
                GUI.Label(new Rect(pos[idx].x + dxLbl, pos[idx].y - 8f, 40f, 16f), tauLbl, stylePetit);
            }

            // Sorties motrices gauche / droite.
            string[] nomsSorties = { "Mot G", "Mot D", "Cri", "Niche", "SigA", "SigB" };
            for (int k = 0; k < nSorties; k++)
            {
                int idx = nEntrees + k;
                float v = (d.commandes != null && k < d.commandes.Length) ? Mathf.Clamp01(d.commandes[k]) : 0f;
                Color c = Color.Lerp(new Color(0.22f, 0.25f, 0.30f), new Color(0.20f, 0.90f, 0.85f), v);
                DessinInterface.Rond(pos[idx], 7.5f, c);
                string lbl = k < nomsSorties.Length ? nomsSorties[k] : $"S{k}";
                GUI.Label(new Rect(pos[idx].x + 9f, pos[idx].y - 8f, 36f, 16f), lbl, stylePetit);
            }
        }

        private static void PlacerColonne(List<int> indices, float x, float yMin, float yMax, Vector2[] pos)
        {
            int n = indices.Count;
            if (n == 0) return;
            for (int i = 0; i < n; i++)
            {
                float t = n == 1 ? 0.5f : (float)i / (n - 1);
                pos[indices[i]] = new Vector2(x, Mathf.Lerp(yMin, yMax, t));
            }
        }

        private void DessinerBarreBas(float W, float H)
        {
            Rect zone = new Rect(8f, H - 32f, W - 16f, 24f);
            zonesInterface.Add(zone);
            GUI.Box(zone, GUIContent.none);
            Color anc = GUI.contentColor;
            GUI.contentColor = messageEstErreur ? new Color(1f, 0.45f, 0.40f) : new Color(0.88f, 0.94f, 0.98f);
            string aide = string.IsNullOrEmpty(message)
                ? "Clic gauche : inspecter · Clic droit : déplacer · Molette : zoom · 0 : continent · 1–4 : îlots · T : Top 10 · Espace : pause"
                : message;
            GUI.Label(new Rect(zone.x + 8f, zone.y + 3f, zone.width - 16f, 20f), aide, stylePetit);
            GUI.contentColor = anc;
        }

        private static int CompterCablesActifs(DetailCreature d)
        {
            if (d.cables == null) return 0;
            int n = 0;
            foreach (DetailCable cb in d.cables) if (cb.actif) n++;
            return n;
        }

        private static string NomEntreeCourt(DetailCreature d, int idx)
        {
            int nYeux = d.nb_yeux * d.nb_canaux;
            if (idx >= nYeux)
            {
                int r = idx - nYeux;
                switch (r)
                {
                    case 0: return "Faim";
                    case 1: return "Peur";
                    case 2: return "Fatig.";
                    case 3: return "Transp.";
                    case 4: return "Abri";
                    case 5: return "CapNid";
                    case 6: return "EcA";
                    case 7: return "EcB";
                    case 8: return "CapS";
                    case 9: return "EcAG";
                    case 10: return "EcAD";
                    case 11: return "EcBG";
                    case 12: return "EcBD";
                    default: return $"Int{r}";
                }
            }
            int oeil = idx / Math.Max(1, d.nb_canaux);
            int canal = idx % Math.Max(1, d.nb_canaux);
            string cote = (oeil % 2 == 0) ? "G" : "D";
            string c = canal == 0 ? "nr" : (canal == 1 ? "pr" : "dg");
            return $"{cote}{oeil / 2 + 1}.{c}";
        }

        private string NomOrigine(int code)
        {
            if (ilots != null && code >= 1 && code <= ilots.Length) return ilots[code - 1].Nom;
            return $"#{code}";
        }

        private static string NomClasse(int c) => c == 2 ? "Carnivore" : (c == 1 ? "Omnivore" : "Herbivore");

        private static string FormaterTemps(double s)
        {
            int tot = (int)s;
            int h = tot / 3600;
            int m = (tot % 3600) / 60;
            int sec = tot % 60;
            return $"{h:00}:{m:00}:{sec:00}";
        }
    }
}
