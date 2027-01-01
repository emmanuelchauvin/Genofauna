// Contrôleur principal de la scène 3D interactive Planete3D (Étapes 8b → 16).
//
// Pilote le cœur natif Rust (`ArchipelNatif`), la caméra 3D, le rendu haute
// fidélité (`RenduMonde3D`, `RenduTerrain3D`), la connexion live à la Grande
// Grille Citoyenne (`ClientGrille3D`), les réglages graphiques (`ReglagesGraphiques3D`)
// et l'interface moderne 100 % UI Toolkit (`InterfaceModerne3D`, hors IMGUI).

using System;
using System.Collections.Generic;
using System.IO;
using Genofauna.Continent;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Genofauna.Planete3D
{
    public struct InfoEspeceUi
    {
        public int RangIlot;
        public uint EspeceId;
        public int Count;
        public int Herbivores;
        public int Omnivores;
        public int Carnivores;
        public float SommeCables;
        public ulong RepId;
    }

    public struct EntreeChampion
    {
        public int RangIlot;
        public GfCreature Creature;
        public float Score;
    }

    public class PlaneteTempsReel3D : MonoBehaviour
    {
        private static readonly float[] Vitesses = { 0.5f, 1f, 2f, 5f, 10f, 25f, 50f };
        private const float PasParSecondeSimulee = 30f;
        private const int MaxPointsTrace = 240;

        public RenduTerrain3D terrain3D;
        public RenduMonde3D monde3D;
        public Camera3D camera3D;

        public ReglagesGraphiques3D Reglages { get; private set; }
        public ClientGrille3D ClientGrille { get; private set; }
        public InterfaceModerne3D InterfaceUi { get; private set; }

        private ArchipelNatif archipel;
        private EtatIlot3D[] ilots;
        private GfLienFrontiere[][] liensTampon;
        private int[] nbLiensTampon;

        private string racineDepot;
        private string dossierBestiaire;
        private string[] fichiersBestiaire = Array.Empty<string>();

        // Simulation temps réel.
        private bool lecture = true;
        private int indiceVitesse = 1; // ×1
        private double accumulateurPas;
        private ulong migrationsSession;
        private bool modeGrandsEspaces = true;
        private bool modeFloreDelta;
        private bool modeSocialMeutes;
        private bool modeAquatique;
        private bool modeOiseaux;
        private bool modeGlobe;
        private bool modePlanete96;
        private bool modePalier1;
        private int parcelleSelectionnee96 = -1;

        // Navigation & sélection.
        private int ilotActif = -1;
        private int ilotSelection = -1;
        private ulong idSelection;
        private DetailCreature detailSelection;
        private bool granuleSelectionActive;
        private int ilotGranuleSelection = -1;
        private GfGranule granuleSelection;
        private bool floreSelectionConnue;
        private bool floreSelectionActive;
        private int especeFruitSelection = -1;
        private int especeToxiqueSelection = -1;
        private bool decorSelectionActive;
        private InfoVegetation3D decorSelection;
        private readonly List<Vector3> traceSelection = new List<Vector3>(MaxPointsTrace);
        private float tempsDernierDetail;

        // Mode Vitrine Solo / Fiche Personnage 3D (socle tournant, Étape 16).
        private bool modeVitrine3D;
        private bool vitrineRotationAuto = true;
        private int vitrineModeAnim; // 0 = Marche/Nage, 1 = Action/Sprint, 2 = Repos
        private float angleSocleVitrine;
        private GfCreature creatureVitrineCapture;
        private EtatIlot3D ilotVitrineCapture;
        private Color couleurFondCameraAvantVitrine;

        // Retour utilisateur & FPS.
        private string message = "";
        private bool messageEstErreur;
        private int imagesFenetre;
        private float debutFenetre;
        private float fps;

        // Onglet gauche, Espèces & Top 10 Champions.
        private enum CritereChampion { Descendants, Age, Taille, Generation, Cerveau, Nocturne }
        private enum FiltreChampion { Tous, Herbivores, Omnivores, Carnivores, Migrants, Ctrnn, Nocturnes, Signaux }

        private int ongletGauche; // 0 = Biomes, 1 = Espèces, 2 = Top 10, 3 = Grille
        private readonly Dictionary<(int, uint), int> indexEspecesUi = new Dictionary<(int, uint), int>(64);
        private readonly List<InfoEspeceUi> listeEspecesUi = new List<InfoEspeceUi>(64);
        private static readonly Comparison<InfoEspeceUi> ComparateurEspecesUi = (a, b) => b.Count.CompareTo(a.Count);
        private float tempsDernierRafraichissementEspeces = -10f;
        private int dernierIlotActifEspeces = -2;

        private CritereChampion critereChampion = CritereChampion.Descendants;
        private FiltreChampion filtreChampion = FiltreChampion.Tous;
        private int filtreIlotChampion = -1;
        private bool figerTop10;
        private string rechercheIdTexte = "";
        private readonly List<EntreeChampion> topChampions = new List<EntreeChampion>(10);
        private float tempsDernierTop10 = -10f;

        // Cache cadence granules/sol & pause.
        private float tempsDernieresGranules = -10f;
        private float tempsDernierSolVivant = -10f;
        private Vector3 dernierePosCamPause = new Vector3(1e9f, 1e9f, 1e9f);
        private ulong derniereIdSelPause = ulong.MaxValue;
        private int dernierIlotSelPause = -2;
        private ModeCouleur3D dernierModeCouleurPause;
        private bool derniereSaisonPause;
        private bool renduSalePause = true;

        // Accueil & sauvegarde.
        private bool partieDejaDemarree;
        private string dossierSauvegarde;
        private MetaSauvegarde metaSauvegarde;

        [Serializable]
        private class MetaSauvegarde
        {
            public string mode;
            public string date;
            public int population;
            public double temps_s;
        }

        // Propriétés publiques pour InterfaceModerne3D.
        public string RacineDepot => racineDepot;
        public EtatIlot3D[] Ilots => ilots;
        public bool Lecture => lecture;
        public float VitesseCourante => Vitesses[indiceVitesse];
        public bool EstContinent2x2 => modeGrandsEspaces && !modeGlobe && !modePlanete96 && !modePalier1;
        public bool ModeGlobe => modeGlobe;
        public bool ModePlanete96 => modePlanete96;
        public bool ModePalier1 => modePalier1;
        public bool ModeVitrine3D => modeVitrine3D;
        public bool VitrineRotationAuto => vitrineRotationAuto;
        public int VitrineModeAnim => vitrineModeAnim;
        public bool PartieDejaDemarree => partieDejaDemarree;
        public int OngletGauche { get => ongletGauche; set => ongletGauche = value; }
        public int IlotActif => ilotActif;
        public int IlotSelection => ilotSelection;
        public ulong IdSelection => idSelection;
        public DetailCreature DetailSelection => detailSelection;
        public bool GranuleSelectionActive => granuleSelectionActive;
        public bool DecorSelectionActive => decorSelectionActive;
        public int ParcelleSelectionnee96 => parcelleSelectionnee96;
        public string[] FichiersBestiaire => fichiersBestiaire;
        public string MessageStatut => message;
        public bool MessageEstErreur => messageEstErreur;
        public string RechercheIdTexte { get => rechercheIdTexte; set => rechercheIdTexte = value; }
        public bool FigerTop10 { get => figerTop10; set => figerTop10 = value; }
        public int FiltreChampionIndex => (int)filtreChampion;
        public int CritereChampionIndex => (int)critereChampion;

        // Télémétrie FPS autonome opt-in (activée uniquement par l'argument CLI `-bench-fps <secondes>`).
        private bool benchFpsActif;
        private float benchFpsDuree = 12f;
        private float benchFpsChauffe = 6f;
        private float benchFpsDebut = -1f;
        private bool benchFpsEnMesure;
        private System.Collections.Generic.List<float> benchFpsDts;
        private double benchSimMsTotal;
        private int benchSimSamples;
        private bool benchResDemandee;
        private int benchResW;
        private int benchResH;
        private QualiteGraphique3D benchQualite = QualiteGraphique3D.Eleve;

        private void InitialiserBenchFpsSiDemande()
        {
            string[] args = System.Environment.GetCommandLineArgs();
            for (int i = 0; i < args.Length; i++)
            {
                if (string.Equals(args[i], "-bench-res", System.StringComparison.OrdinalIgnoreCase) && i + 1 < args.Length)
                {
                    string[] p = args[i + 1].ToLowerInvariant().Split('x');
                    if (p.Length == 2 && int.TryParse(p[0], out int w) && int.TryParse(p[1], out int h) && w >= 640 && h >= 360)
                    {
                        benchResDemandee = true;
                        benchResW = w;
                        benchResH = h;
                    }
                }
                else if (string.Equals(args[i], "-bench-qualite", System.StringComparison.OrdinalIgnoreCase) && i + 1 < args.Length)
                {
                    if (int.TryParse(args[i + 1], out int q)) benchQualite = (QualiteGraphique3D)Mathf.Clamp(q, 0, 3);
                }
                else if (string.Equals(args[i], "-bench-fps", System.StringComparison.OrdinalIgnoreCase))
                {
                    benchFpsActif = true;
                    if (i + 1 < args.Length && float.TryParse(args[i + 1], System.Globalization.NumberStyles.Float,
                            System.Globalization.CultureInfo.InvariantCulture, out float d) && d > 1f)
                    {
                        benchFpsDuree = d;
                    }
                    benchFpsDts = new System.Collections.Generic.List<float>(2048);
                    benchFpsDebut = -1f;
                    benchFpsEnMesure = false;
                    benchSimMsTotal = 0;
                    benchSimSamples = 0;
                    Reglages.Qualite = benchQualite;
                    Reglages.VSync = false;
                    Reglages.LimiteFps = 0;
                }
            }
            if (benchFpsActif && benchResDemandee)
            {
                Screen.SetResolution(benchResW, benchResH, FullScreenMode.Windowed);
            }
        }

        private void MettreAJourBenchFps()
        {
            if (!benchFpsActif) return;
            float t = Time.unscaledTime;
            if (benchFpsDebut < 0f)
            {
                benchFpsDebut = t;
                BasculerEcranAccueil(false);
                CadrerIlot(0);
                return;
            }
            float ecoule = t - benchFpsDebut;
            if (ecoule < benchFpsChauffe) return;
            if (!benchFpsEnMesure)
            {
                // Ignore la toute première image après la chauffe (éventuelle fin de chargement/compilation).
                benchFpsEnMesure = true;
                Reglages?.AppliquerAuMoteur(monde3D, terrain3D);
                return;
            }
            float dt = Time.unscaledDeltaTime;
            if (dt > 0.0001f) benchFpsDts.Add(dt);
            if (ecoule < benchFpsChauffe + benchFpsDuree) return;

            benchFpsActif = false;
            int n = benchFpsDts.Count;
            if (n == 0)
            {
                Debug.Log($"[BENCH-FPS] qualite={benchQualite} frames=0");
                Application.Quit(0);
                return;
            }
            float somme = 0f, dtMin = float.MaxValue, dtMax = 0f;
            for (int i = 0; i < n; i++)
            {
                float v = benchFpsDts[i];
                somme += v;
                if (v < dtMin) dtMin = v;
                if (v > dtMax) dtMax = v;
            }
            benchFpsDts.Sort();
            float dtMed = benchFpsDts[n / 2];
            float dtP99 = benchFpsDts[Mathf.Clamp((int)(n * 0.99f), 0, n - 1)];
            float fpsMoy = n / Mathf.Max(somme, 1e-4f);
            float fpsMed = 1f / Mathf.Max(dtMed, 1e-4f);
            float fpsMin = 1f / Mathf.Max(dtMax, 1e-4f);
            float fpsP1 = 1f / Mathf.Max(dtP99, 1e-4f);
            float fpsMax = 1f / Mathf.Max(dtMin, 1e-4f);
            double frameMsMoy = (somme * 1000.0) / n;
            double simMsMoy = benchSimSamples > 0 ? benchSimMsTotal / benchSimSamples : 0.0;
            int nbCreatures = 0;
            if (ilots != null)
            {
                for (int k = 0; k < ilots.Length; k++) nbCreatures += ilots[k].NbCreatures;
            }
            float scale = UnityEngine.Rendering.GraphicsSettings.currentRenderPipeline is UnityEngine.Rendering.Universal.UniversalRenderPipelineAsset u ? u.renderScale : 1f;
            Debug.Log(string.Format(System.Globalization.CultureInfo.InvariantCulture,
                "[BENCH-FPS] qualite={0} gpu={1} res={2}x{3} scale={4:F2} frames={5} duree_s={6:F2} fps_moy={7:F1} fps_med={8:F1} fps_p1={9:F1} fps_min={10:F1} fps_max={11:F1} frame_ms={12:F2} sim_ms={13:F2} pop={14}",
                benchQualite, SystemInfo.graphicsDeviceName, Screen.width, Screen.height, scale, n, somme, fpsMoy, fpsMed, fpsP1, fpsMin, fpsMax, frameMsMoy, simMsMoy, nbCreatures));
            Application.Quit(0);
        }

        private void Start()
        {
            Reglages = ReglagesGraphiques3D.Charger();
            InitialiserBenchFpsSiDemande();
            racineDepot = TrouverRacineDepot();
            string baseDonneesUtilisateur = Application.isEditor ? racineDepot : Application.persistentDataPath;
            dossierBestiaire = Path.Combine(baseDonneesUtilisateur, "bestiaire");
            Directory.CreateDirectory(dossierBestiaire);
            dossierSauvegarde = Path.Combine(baseDonneesUtilisateur, "sauvegardes", "derniere");
            RafraichirBestiaire();
            RafraichirMetaSauvegarde();

            ClientGrille = GetComponent<ClientGrille3D>();
            if (ClientGrille == null) ClientGrille = gameObject.AddComponent<ClientGrille3D>();
            ClientGrille.Configurer(Reglages.UrlRelaisGrille, racineDepot);

            InterfaceUi = GetComponent<InterfaceModerne3D>();
            if (InterfaceUi == null) InterfaceUi = gameObject.AddComponent<InterfaceModerne3D>();
            InterfaceUi.Initialiser(this);

            if (camera3D != null)
            {
                camera3D.SourisSurInterface = InterfaceUi.SourisSurInterface;
                camera3D.HauteurSolMonde = pos => terrain3D != null ? terrain3D.HauteurSolSousPoint3D(pos, ilots) : 0f;
            }

            Reglages.AppliquerAuMoteur(monde3D, terrain3D);
            InterfaceUi.AppliquerEchelleUi(Reglages.EchelleUi);

            // Ouvre sur la Planète 96 îlots en arrière-plan de l'écran d'accueil.
            ChargerMonde(true, true, true, true, true, true, false, true);
        }

        private void OnDestroy()
        {
            archipel?.Dispose();
            archipel = null;
        }

        public void AppliquerEtSauvegarderReglages()
        {
            if (Reglages == null) return;
            Reglages.Sauvegarder();
            Reglages.AppliquerAuMoteur(monde3D, terrain3D);
            InterfaceUi?.AppliquerEchelleUi(Reglages.EchelleUi);
            renduSalePause = true;
            if (!lecture) LireEtatComplet(true);
        }

        // -------------------------------------------------------------------
        // Commandes publiques appelées par InterfaceModerne3D
        // -------------------------------------------------------------------

        public void BasculerEcranAccueil(bool afficher)
        {
            if (!afficher) partieDejaDemarree = true;
            InterfaceUi?.AfficherEcranAccueil(afficher);
        }

        public void BasculerLecture() => lecture = !lecture;

        public void ChangerVitesse(int delta)
        {
            indiceVitesse = Mathf.Clamp(indiceVitesse + delta, 0, Vitesses.Length - 1);
        }

        public void ChargerModeContinent() =>
            ChargerMonde(true, TrouverDossierChampions(true, true, true, true, true, false) != null, true, true, true, true, false, false);

        public void ChargerModeGlobe() =>
            ChargerMonde(true, true, true, true, true, true, true, false);

        public void ChargerModePlanete96() =>
            ChargerMonde(true, true, true, true, true, true, false, true);

        public void ChargerModePalier1() => ChargerChampionPalier1();

        public void ChargerModePalier34() => ChargerVitrinePalier34();

        public void ChargerModeDepartNeuf() =>
            ChargerMonde(modeGrandsEspaces, false, modeFloreDelta, modeSocialMeutes, modeAquatique, modeOiseaux, modeGlobe, modePlanete96);

        public void CyclerModeCouleur()
        {
            if (monde3D == null) return;
            int nb = Enum.GetValues(typeof(ModeCouleur3D)).Length;
            monde3D.modeCouleur = (ModeCouleur3D)(((int)monde3D.modeCouleur + 1) % nb);
            if (!lecture) LireEtatComplet(false);
        }

        public void BasculerSuiviCamera()
        {
            if (camera3D != null) camera3D.Suivre = !camera3D.Suivre;
        }

        public void BasculerVitrineSolo(bool activer)
        {
            if (activer == modeVitrine3D) return;
            if (activer)
            {
                if (idSelection == 0 || ilotSelection < 0 || ilots == null || ilotSelection >= ilots.Length)
                {
                    AfficherMessage("Sélectionnez d'abord une créature pour ouvrir sa Fiche 3D.", true);
                    return;
                }
                EtatIlot3D il = ilots[ilotSelection];
                bool trouve = false;
                for (int k = 0; k < il.NbCreatures; k++)
                {
                    if (il.Creatures[k].Id == idSelection)
                    {
                        creatureVitrineCapture = il.Creatures[k];
                        ilotVitrineCapture = il;
                        trouve = true;
                        break;
                    }
                }
                if (!trouve) return;

                modeVitrine3D = true;
                angleSocleVitrine = 0.55f;
                if (terrain3D != null) terrain3D.gameObject.SetActive(false);
                if (camera3D != null)
                {
                    if (camera3D.CameraUnity != null)
                    {
                        couleurFondCameraAvantVitrine = camera3D.CameraUnity.backgroundColor;
                        camera3D.CameraUnity.backgroundColor = new Color(0.035f, 0.055f, 0.095f);
                    }
                    float r = Mathf.Max(0.75f, creatureVitrineCapture.Rayon);
                    camera3D.ActiverModeVitrine(true, new Vector3(0.45f * r, r * 0.65f, 0f), Mathf.Clamp(r * 6.2f, 6.2f, 16f));
                }
                AppliquerEclairageStudioVitrine();
                AfficherMessage($"Fiche Personnage 3D · #{creatureVitrineCapture.Id} sur socle tournant (Clic droit : orbiter · Échap : retour).", false);
            }
            else
            {
                modeVitrine3D = false;
                if (terrain3D != null) terrain3D.gameObject.SetActive(true);
                if (camera3D != null)
                {
                    if (camera3D.CameraUnity != null)
                        camera3D.CameraUnity.backgroundColor = couleurFondCameraAvantVitrine;
                    camera3D.ActiverModeVitrine(false);
                }
                LireEtatComplet(true);
                AfficherMessage("Retour à la planète 3D.", false);
            }
            InterfaceUi?.SynchroniserModeVitrine(modeVitrine3D);
        }

        public void BasculerRotationVitrine() => vitrineRotationAuto = !vitrineRotationAuto;

        public void CyclerAnimVitrine() => vitrineModeAnim = (vitrineModeAnim + 1) % 3;

        private static void AppliquerEclairageStudioVitrine()
        {
            Shader.SetGlobalVector("_GfSoleilDir", new Vector4(0.55f, 0.72f, 0.42f, 0f).normalized);
            Shader.SetGlobalColor("_GfSoleilCouleur", new Color(1.00f, 0.96f, 0.90f));
            Shader.SetGlobalColor("_GfCielCouleur", new Color(0.28f, 0.44f, 0.66f));
            Shader.SetGlobalColor("_GfSolCouleur", new Color(0.14f, 0.22f, 0.32f));
            Shader.SetGlobalColor("_GfBrouillardCouleur", new Color(0.035f, 0.055f, 0.095f));
            Shader.SetGlobalFloat("_GfBrouillardDensite", 0f);
            Shader.SetGlobalFloat("_GfModeSphere", 0f);
        }

        public void DeselectionnerTout()
        {
            if (modeVitrine3D) BasculerVitrineSolo(false);
            Deselectionner();
            parcelleSelectionnee96 = -1;
            if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
        }

        public void SelectionnerPublic(int rang, ulong id, bool cadrerCamera) => Selectionner(rang, id, cadrerCamera);
        public void TransfererSelectionPublic(int versRang) => TransfererSelection(versRang);
        public void ExporterSelectionPublic() => ExporterSelection();
        public void AfficherMessagePublic(string texte, bool erreur) => AfficherMessage(texte, erreur);

        public void DefinirFiltreChampion(int idx)
        {
            filtreChampion = (FiltreChampion)Mathf.Clamp(idx, 0, 7);
            tempsDernierTop10 = -10f;
        }

        public void DefinirCritereChampion(int idx)
        {
            critereChampion = (CritereChampion)Mathf.Clamp(idx, 0, 5);
            tempsDernierTop10 = -10f;
        }

        public void CadrerDirectionSphere(Vector3 dir)
        {
            if (camera3D != null && terrain3D != null)
                camera3D.CadrerPointSphere(dir * (terrain3D.RayonSphere + 4f), terrain3D.RayonSphere * 1.45f, 70f, 0f, false);
        }

        public void CentrerSurParcelle96(int idParcelle)
        {
            if (camera3D != null && terrain3D != null)
            {
                Vector3 centre = terrain3D.PositionCentreParcelle96(idParcelle, 6f);
                camera3D.CadrerPointSphere(centre, 240f, 38f, 0f, false);
            }
        }

        /// <summary>
        /// Télécharge un champion vérifié de la Grande Grille (`GET /api/records/<id>/genome.json`)
        /// et l'injecte directement dans l'îlot 3D actif en conservation exacte d'énergie.
        /// </summary>
        public void InjecterChampionGrille(ulong recordId, string pseudo, uint ig)
        {
            if (ClientGrille == null || archipel == null || ilots == null || ilots.Length == 0) return;
            int cible = ilotActif >= 0 && ilotActif < ilots.Length ? ilotActif : 0;
            AfficherMessage($"Téléchargement du champion de {pseudo} ({ig} IG)…", false);
            ClientGrille.TelechargerGenomeRecord(recordId, (json, err) =>
            {
                if (!string.IsNullOrEmpty(err) || string.IsNullOrEmpty(json))
                {
                    AfficherMessage("Injection impossible : " + err, true);
                    return;
                }
                ulong nouvelId = archipel.ImporterGenomeJson(cible, json, out string errImp);
                if (nouvelId == 0)
                {
                    AfficherMessage("Génome refusé par cet écosystème : " + errImp, true);
                    return;
                }
                LireEtatComplet(false);
                Selectionner(cible, nouvelId, true);
                AfficherMessage($"★ Champion {pseudo} ({ig} IG) injecté dans {ilots[cible].Nom} (#{nouvelId}, énergie conservée) !", false);
            });
        }

        private bool En => Reglages == null || Reglages.EstAnglais;
        private string T(string fr, string en) => En ? en : fr;

        /// <summary>
        /// Pont « Observer ma parcelle de la Grille » : charge directement dans Planète 96
        /// la vraie population évoluée par le worker local (`genofauna-lab contribuer`),
        /// incluant les migrants reçus de `grid.genofauna.com`.
        /// </summary>
        public void ChargerMaParcelleGrille()
        {
            if (ClientGrille == null || !ClientGrille.AvoirPopulationWorker())
            {
                AfficherMessage(
                    T("Aucune population worker prête : démarrez votre contribution et attendez la fin de la 1re session (~20 s).",
                      "No worker population ready yet: click Start Contributing and wait for the 1st session (~20s)."),
                    true);
                return;
            }

            string dossierSim = ClientGrille.DossierSimulationWorker;
            ChargerMonde(true, true, true, true, true, true, false, true, dossierSim, "etape19f-unification-p4.toml");
            partieDejaDemarree = true;

            IdentiteWorkerLocale id = ClientGrille.LireIdentiteWorker();
            uint popTot = 0;
            if (ilots != null)
            {
                for (int i = 0; i < ilots.Length; i++) popTot += ilots[i].Stats.Population;
            }

            if (id != null && id.parcelle_id >= 0 && id.parcelle_id < CartePlanete96.TotalParcelles)
            {
                parcelleSelectionnee96 = id.parcelle_id;
                if (terrain3D != null && terrain3D.ModePlanete96)
                    terrain3D.SelectionnerParcelle96(id.parcelle_id);
                AfficherMessage(
                    T($"◈ Parcelle Grille #{id.parcelle_id + 1} ({id.biome}) chargée depuis votre worker ({id.pseudo}) — {popTot} créatures vivantes !",
                      $"◈ Grid Parcel #{id.parcelle_id + 1} ({id.biome}) loaded from your worker ({id.pseudo}) — {popTot} living creatures!"),
                    false);
            }
            else
            {
                AfficherMessage(
                    T($"◈ Population de votre worker Grille chargée dans Planète 96 ({popTot} créatures vivantes) !",
                      $"◈ Your Grid worker population loaded into Planet 96 ({popTot} living creatures)!"),
                    false);
            }
        }

        // -------------------------------------------------------------------
        // Résumés pour l'interface
        // -------------------------------------------------------------------

        public string ConstruireResumeTelemetrieHaut()
        {
            if (archipel == null || ilots == null || ilots.Length == 0) return "";
            uint popTot = 0;
            for (int i = 0; i < ilots.Length; i++) popTot += ilots[i].Stats.Population;
            double eTot = archipel.EnergieGlobale();
            GfStatIlot st0 = ilots[0].Stats;
            string momentJour = LibelleMomentJour(st0.PhaseJour, st0.Lumiere, En);
            string saison = st0.SaisonFacteur > 1.05f ? T($"Été {st0.SaisonFacteur * 100f:0}%", $"Summer {st0.SaisonFacteur * 100f:0}%")
                : (st0.SaisonFacteur < 0.95f ? T($"Hiver {st0.SaisonFacteur * 100f:0}%", $"Winter {st0.SaisonFacteur * 100f:0}%") : T("Équinoxe", "Equinox"));
            return $"{momentJour} · {saison}  |  {FormaterTemps(st0.TempsS)}  |  Pop {popTot}  |  E {eTot / 1000.0:0}k  |  {fps:0} FPS";
        }

        public string ResumeSauvegardeAccueil()
        {
            if (metaSauvegarde == null) return null;
            return T(
                $"Reprendre la sauvegarde ({LibelleModeSauvegarde(metaSauvegarde.mode)} · {metaSauvegarde.date} · {metaSauvegarde.population} créa.)",
                $"Load Last Save ({LibelleModeSauvegarde(metaSauvegarde.mode)} · {metaSauvegarde.date} · {metaSauvegarde.population} pop)");
        }

        public string ResumeModesTitre()
        {
            return (ilotActif >= 0 && ilots != null && ilotActif < ilots.Length)
                ? T($"Îlot : {ilots[ilotActif].Nom.ToUpperInvariant()}", $"Island: {ilots[ilotActif].Nom.ToUpperInvariant()}")
                : T("Télémétrie MODES (continent)", "MODES Telemetry (planet)");
        }

        public string ResumeModesLigne1()
        {
            if (ilots == null || ilots.Length == 0) return "";
            int deb = (ilotActif >= 0 && ilotActif < ilots.Length) ? ilotActif : 0;
            int fin = (ilotActif >= 0 && ilotActif < ilots.Length) ? ilotActif + 1 : ilots.Length;
            float sHE = 0f, sHN = 0f;
            uint mE = 0, mN = 0;
            int nb = fin - deb;
            for (int r = deb; r < fin; r++)
            {
                GfStatIlot st = ilots[r].Stats;
                sHE += st.EntropieEspeces; sHN += st.EntropieNiches;
                if (st.NbEspeces > mE) mE = st.NbEspeces;
                if (st.NbNiches > mN) mN = st.NbNiches;
            }
            return $"Espèces : {mE} (H={sHE / nb:0.00} b) · Niches : {mN} (H={sHN / nb:0.00})";
        }

        public string ResumeModesLigne2()
        {
            if (ilots == null || ilots.Length == 0) return "";
            int deb = (ilotActif >= 0 && ilotActif < ilots.Length) ? ilotActif : 0;
            int fin = (ilotActif >= 0 && ilotActif < ilots.Length) ? ilotActif + 1 : ilots.Length;
            float sComp = 0f;
            uint sPers = 0, mMorph = 0;
            int nb = fin - deb;
            for (int r = deb; r < fin; r++)
            {
                GfStatIlot st = ilots[r].Stats;
                sComp += st.ComplexiteEffective;
                sPers += st.LigneesPersistantes;
                if (st.DiversiteMorphologique > mMorph) mMorph = st.DiversiteMorphologique;
            }
            return $"Complexité eff. : {sComp / nb:0.0} · Morphos : {mMorph} · Lignées ≥5g : {sPers}";
        }

        public List<InfoEspeceUi> RecupererListeEspecesUi()
        {
            float maintenant = Time.unscaledTime;
            if (ilots != null && (maintenant - tempsDernierRafraichissementEspeces >= 0.25f || ilotActif != dernierIlotActifEspeces))
            {
                int deb = (ilotActif >= 0 && ilotActif < ilots.Length) ? ilotActif : 0;
                int fin = (ilotActif >= 0 && ilotActif < ilots.Length) ? ilotActif + 1 : ilots.Length;
                indexEspecesUi.Clear();
                listeEspecesUi.Clear();
                for (int r = deb; r < fin; r++)
                {
                    EtatIlot3D il = ilots[r];
                    for (int k = 0; k < il.NbCreatures; k++)
                    {
                        GfCreature cr = il.Creatures[k];
                        if (cr.EspeceId == 0) continue;
                        var cle = (r, cr.EspeceId);
                        if (indexEspecesUi.TryGetValue(cle, out int idx))
                        {
                            InfoEspeceUi cur = listeEspecesUi[idx];
                            cur.Count++;
                            if (cr.Classe == 0) cur.Herbivores++;
                            else if (cr.Classe == 1) cur.Omnivores++;
                            else if (cr.Classe == 2) cur.Carnivores++;
                            cur.SommeCables += cr.NbCablesActifs;
                            listeEspecesUi[idx] = cur;
                        }
                        else
                        {
                            indexEspecesUi[cle] = listeEspecesUi.Count;
                            listeEspecesUi.Add(new InfoEspeceUi
                            {
                                RangIlot = r,
                                EspeceId = cr.EspeceId,
                                Count = 1,
                                Herbivores = cr.Classe == 0 ? 1 : 0,
                                Omnivores = cr.Classe == 1 ? 1 : 0,
                                Carnivores = cr.Classe == 2 ? 1 : 0,
                                SommeCables = cr.NbCablesActifs,
                                RepId = cr.Id,
                            });
                        }
                    }
                }
                listeEspecesUi.Sort(ComparateurEspecesUi);
                tempsDernierRafraichissementEspeces = maintenant;
                dernierIlotActifEspeces = ilotActif;
            }
            return listeEspecesUi;
        }

        public List<EntreeChampion> RecupererTop10()
        {
            if (!figerTop10 && Time.unscaledTime - tempsDernierTop10 >= 0.45f)
            {
                RecalculerTop10();
                tempsDernierTop10 = Time.unscaledTime;
            }
            return topChampions;
        }

        public void RemplirResumeVegetation(out string titre, out string[] lignes)
        {
            if (granuleSelectionActive && ilots != null && ilotGranuleSelection >= 0 && ilotGranuleSelection < ilots.Length)
            {
                GfGranule g = granuleSelection;
                EtatIlot3D ilot = ilots[ilotGranuleSelection];
                bool estAlgue = ilot.Terrain != null && ilot.Terrain.Actif && g.Altitude < ilot.Terrain.NiveauEau;
                titre = g.EstCarcasse != 0
                    ? $"Carcasse · {NomEspeceFlore(g.Espece)}"
                    : (estAlgue ? $"Algue · {NomEspeceFlore(g.Espece)}" : NomEspeceFlore(g.Espece));
                string role = g.EstCarcasse != 0 ? "Restes d'une créature (engrais sol vivant)"
                    : (estAlgue ? "Nourriture aquatique"
                    : (!floreSelectionConnue ? "Rôle alimentaire indisponible"
                    : (!floreSelectionActive ? "Nourriture végétale"
                    : (g.Espece == especeFruitSelection ? "Fruit riche (endozoochorie)"
                    : (g.Espece == especeToxiqueSelection ? "Baie toxique (défense chimique)" : "Plante neutre")))));
                lignes = g.EstCarcasse != 0
                    ? new[] { $"Îlot : {ilot.Nom}", $"Rôle : {role}", $"Pos : {g.X:0.0}, {g.Y:0.0} · Alt {g.Altitude:0.0} m", $"Fraîcheur : {g.Fraicheur * 100f:0} %" }
                    : new[] { $"Îlot : {ilot.Nom}", $"Rôle : {role}", $"Pos : {g.X:0.0}, {g.Y:0.0} · Alt {g.Altitude:0.0} m" };
                return;
            }
            if (decorSelectionActive && ilots != null && decorSelection.RangIlot >= 0 && decorSelection.RangIlot < ilots.Length)
            {
                InfoVegetation3D v = decorSelection;
                titre = v.Nom;
                lignes = new[]
                {
                    $"Îlot : {ilots[v.RangIlot].Nom} · Biome : {v.Biome}",
                    $"Position : {v.X:0.0}, {v.Y:0.0} · Altitude : {v.Altitude:0.0} m",
                    $"Fertilité locale : {v.Fertilite * 100f:0} %",
                    "Végétation décorative du biome"
                };
                return;
            }
            titre = "Végétation";
            lignes = Array.Empty<string>();
        }

        // -------------------------------------------------------------------
        // Chargement, sauvegarde & boucle temps réel
        // -------------------------------------------------------------------

        private static string TrouverRacineDepot()
        {
            string[] candidatsDirects =
            {
                Application.streamingAssetsPath,
                Path.GetFullPath(Path.Combine(Application.dataPath, "..")),
                Path.GetFullPath(Path.Combine(Application.dataPath, "..", "..", "..")),
            };
            foreach (string c in candidatsDirects)
            {
                if (!string.IsNullOrEmpty(c)
                    && (File.Exists(Path.Combine(c, "config", "archipel-2x2-10c-complet.toml"))
                        || File.Exists(Path.Combine(c, "config", "archipel-2x2-8b-relief.toml"))))
                    return c;
            }
            string dir = Application.dataPath;
            for (int i = 0; i < 6; i++)
            {
                string parent = Path.GetDirectoryName(dir);
                if (string.IsNullOrEmpty(parent)) break;
                if (File.Exists(Path.Combine(parent, "config", "archipel-2x2-10c-complet.toml"))
                    || File.Exists(Path.Combine(parent, "config", "archipel-2x2-8b-relief.toml")))
                    return parent;
                dir = parent;
            }
            return Path.GetFullPath(Path.Combine(Application.dataPath, ".."));
        }

        private void RafraichirMetaSauvegarde()
        {
            metaSauvegarde = null;
            if (string.IsNullOrEmpty(dossierSauvegarde)) return;
            string pMeta = Path.Combine(dossierSauvegarde, "meta.json");
            if (!File.Exists(pMeta)) return;
            try { metaSauvegarde = JsonUtility.FromJson<MetaSauvegarde>(File.ReadAllText(pMeta)); }
            catch { metaSauvegarde = null; }
        }

        public void SauvegarderPartie()
        {
            if (archipel == null || ilots == null || string.IsNullOrEmpty(dossierSauvegarde)) return;
            if (!archipel.SauvegarderPopulations(dossierSauvegarde, out string err))
            {
                AfficherMessage("Échec sauvegarde : " + err, true);
                return;
            }
            int popTot = 0;
            for (int i = 0; i < ilots.Length; i++) popTot += (int)ilots[i].Stats.Population;
            var meta = new MetaSauvegarde
            {
                mode = modePlanete96 ? "planete_96" : (modeGlobe ? "globe_6" : "continent_2x2"),
                date = DateTime.Now.ToString("yyyy-MM-dd HH:mm"),
                population = popTot,
                temps_s = ilots.Length > 0 ? ilots[0].Stats.TempsS : 0.0,
            };
            try
            {
                File.WriteAllText(Path.Combine(dossierSauvegarde, "meta.json"), JsonUtility.ToJson(meta, true));
                metaSauvegarde = meta;
                AfficherMessage($"Partie sauvegardée ({LibelleModeSauvegarde(meta.mode)} · {popTot} créatures).", false);
            }
            catch (Exception ex)
            {
                AfficherMessage("Sauvegarde métadonnées échouée : " + ex.Message, true);
            }
        }

        public void ChargerSauvegarde()
        {
            RafraichirMetaSauvegarde();
            if (metaSauvegarde == null)
            {
                AfficherMessage("Aucune sauvegarde disponible.", true);
                return;
            }
            bool globe = metaSauvegarde.mode == "globe_6";
            bool p96 = metaSauvegarde.mode == "planete_96";
            ChargerMonde(true, true, true, true, true, true, globe, p96, dossierSauvegarde);
            partieDejaDemarree = true;
            AfficherMessage($"Sauvegarde du {metaSauvegarde.date} chargée ({LibelleModeSauvegarde(metaSauvegarde.mode)}).", false);
        }

        private static string LibelleModeSauvegarde(string mode)
        {
            switch (mode)
            {
                case "globe_6": return "Globe 6 faces";
                case "continent_2x2": return "Continent 2×2";
                default: return "Planète 96 îlots";
            }
        }

        private string TrouverDossierChampions(bool grandsEspaces3D, bool floreDelta = false, bool socialMeutes = false, bool aquatique = false, bool oiseaux = false, bool globe = false)
        {
            string dossierTemoin = globe ? "ocean" : "savane";
            string[] candidats = (grandsEspaces3D && globe)
                ? new[] { Path.Combine(racineDepot, "target", "evolution-9b-nuit"), Path.Combine(racineDepot, "target", "evolution-9b-4h") }
                : new[]
                {
                    Path.Combine(racineDepot, "target", "run-24h-etape12b-20261222"),
                    Path.Combine(racineDepot, "target", "run-24h-etape12-20261222"),
                    Path.Combine(racineDepot, "target", "grand-run-48h-etape11-20261221"),
                    Path.Combine(racineDepot, "target", "evolution-9a-nuit"),
                    Path.Combine(racineDepot, "target", "evolution-8b3c-12h"),
                };
            foreach (string d in candidats)
                if (Directory.Exists(Path.Combine(d, dossierTemoin))) return d;
            return null;
        }

        private void ChargerMonde(bool grandsEspaces3D, bool chargerChampions, bool floreDelta = false, bool socialMeutes = false, bool aquatique = false, bool oiseaux = false, bool globe = false, bool planete96 = false, string dossierForce = null, string configForce = null)
        {
            archipel?.Dispose();
            archipel = null;
            Deselectionner();
            parcelleSelectionnee96 = -1;
            accumulateurPas = 0.0;
            migrationsSession = 0;
            modeGrandsEspaces = grandsEspaces3D;
            modePalier1 = false;
            modePlanete96 = grandsEspaces3D && planete96;
            modeGlobe = grandsEspaces3D && globe && !planete96;
            modeOiseaux = grandsEspaces3D && (oiseaux || globe || planete96);
            modeAquatique = grandsEspaces3D && (aquatique || oiseaux || globe || planete96);
            modeSocialMeutes = grandsEspaces3D && (socialMeutes || aquatique || oiseaux || globe || planete96);
            modeFloreDelta = grandsEspaces3D && (floreDelta || socialMeutes || aquatique || oiseaux || globe || planete96);

            string fichierCfg = !string.IsNullOrEmpty(configForce)
                ? configForce
                : (modeGlobe ? "planete-6faces-10c-complet.toml"
                    : (modePlanete96 ? "etape19f-unification-p4.toml" : "archipel-2x2-10c-complet.toml"));
            string configToml = Path.Combine(racineDepot, "config", fichierCfg);

            string dossierPop = !string.IsNullOrEmpty(dossierForce)
                ? dossierForce
                : ((chargerChampions && !modePlanete96)
                    ? TrouverDossierChampions(grandsEspaces3D, modeFloreDelta, modeSocialMeutes, modeAquatique, modeOiseaux, modeGlobe)
                    : null);
            string specDepart = dossierPop != null
                ? null
                : (chargerChampions
                    ? (modePlanete96
                        ? "genomes/champion-palier4-19q.json:42;genomes/champion-palier4-p3-100-19r.json:42;genomes/champion-palier4-final-19r.json:32;genomes/champion-palier4-poet-19r.json:24;genomes/omnivore-v2-19q.json:16;genomes/oiseau-10.json:12;genomes/poisson-10.json:14;genomes/carnivore-meute-10.json:14;genomes/predateur-5c.json:10"
                        : "genomes/herbivore-terrestre-10.json:38;genomes/oiseau-10.json:24;genomes/poisson-10.json:28;genomes/camoufle-10.json:15;genomes/venimeux-10.json:15;genomes/omnivore-10.json:12;genomes/carnivore-meute-10.json:16;genomes/requin-10.json:8")
                    : "genomes/proies-5a.json:210;genomes/predateur-grands-espaces.json:18");

            archipel = ArchipelNatif.Creer(configToml, dossierPop, specDepart, out string erreur);
            if (archipel == null)
            {
                AfficherMessage("Erreur chargement : " + erreur, true);
                ilots = null;
                terrain3D?.Effacer();
                monde3D?.Effacer();
                return;
            }

            InitialiserStructuresIlots(modePlanete96);
            LireEtatComplet(true);
            CadrerContinent(true);

            string etiquette = modePlanete96 ? "Planète 96 îlots"
                : (modeGlobe ? "Globe 6 faces" : "Continent 2×2");
            string msgContenu = chargerChampions
                ? (modePlanete96
                    ? "Vitrine Palier 4 (4/4 · 4 407 IG, P3 100/100, omnivores V2, Terre/Eau/Air)"
                    : "écosystème complet Terre + Eau + Air")
                : "départ neuf";
            AfficherMessage($"{etiquette} chargée · {msgContenu}.", false);
        }

        private void ChargerChampionPalier1()
        {
            archipel?.Dispose();
            archipel = null;
            Deselectionner();
            parcelleSelectionnee96 = -1;
            accumulateurPas = 0.0;
            migrationsSession = 0;
            modeGrandsEspaces = true;
            modePlanete96 = false;
            modeGlobe = false;
            modePalier1 = true;
            modeOiseaux = true;
            modeAquatique = true;
            modeSocialMeutes = true;
            modeFloreDelta = true;

            string configToml = Path.Combine(racineDepot, "config", "etape14e-stereo.toml");
            const string specPalier1 =
                "genomes/champion-palier1-14e.json:60;"
                + "genomes/requin-10.json:10;"
                + "genomes/carnivore-meute-10.json:12;"
                + "genomes/omnivore-10.json:12;"
                + "genomes/herbivore-terrestre-10.json:25;"
                + "genomes/oiseau-10.json:15";

            archipel = ArchipelNatif.Creer(configToml, null, specPalier1, out string erreur);
            if (archipel == null)
            {
                modePalier1 = false;
                AfficherMessage("Erreur chargement Champion Palier 1 : " + erreur, true);
                ilots = null;
                terrain3D?.Effacer();
                monde3D?.Effacer();
                return;
            }

            InitialiserStructuresIlots(false);
            LireEtatComplet(true);
            CadrerContinent(true);

            if (ilots.Length > 0 && ilots[0].NbCreatures > 0)
                Selectionner(0, ilots[0].Creatures[0].Id, true);

            AfficherMessage("★ Champion Palier 1 (14e Stéréo) chargé · 1 439 IG · CIC 1,006 bit · Survie ×5,92.", false);
        }

        private void ChargerVitrinePalier34()
        {
            archipel?.Dispose();
            archipel = null;
            Deselectionner();
            parcelleSelectionnee96 = -1;
            accumulateurPas = 0.0;
            migrationsSession = 0;
            modeGrandsEspaces = true;
            modePlanete96 = false;
            modeGlobe = false;
            modePalier1 = false;
            modeOiseaux = true;
            modeAquatique = true;
            modeSocialMeutes = true;
            modeFloreDelta = true;

            string configToml = Path.Combine(racineDepot, "config", "etape19f-unification-p4.toml");
            const string specV2 =
                "genomes/champion-palier4-19q.json:50;"
                + "genomes/champion-palier4-p3-100-19r.json:50;"
                + "genomes/champion-palier4-final-19r.json:35;"
                + "genomes/champion-palier4-poet-19r.json:25;"
                + "genomes/carnivore-meute-10.json:10;"
                + "genomes/predateur-5c.json:10";

            archipel = ArchipelNatif.Creer(configToml, null, specV2, out string erreur);
            if (archipel == null)
            {
                AfficherMessage("Erreur chargement Vitrine Palier 4 V2 : " + erreur, true);
                ilots = null;
                terrain3D?.Effacer();
                monde3D?.Effacer();
                return;
            }

            InitialiserStructuresIlots(false);
            LireEtatComplet(true);
            CadrerContinent(true);

            if (ilots.Length > 0 && ilots[0].NbCreatures > 0)
                Selectionner(0, ilots[0].Creatures[0].Id, true);

            AfficherMessage("◆ Vitrine Palier 4 (4/4 Pur V2 · 4 407 IG & P3 100/100 · 4 387 IG) chargée.", false);
        }

        private void InitialiserStructuresIlots(bool planete96)
        {
            int n = archipel.NombreIlots;
            ilots = new EtatIlot3D[n];
            liensTampon = new GfLienFrontiere[n][];
            nbLiensTampon = new int[n];
            var statsInit = new GfStatIlot[n];

            for (int i = 0; i < n; i++)
            {
                ilots[i] = new EtatIlot3D
                {
                    Rang = i,
                    Nom = archipel.NomsIlots[i],
                    Terrain = archipel.TerrainsParIlot[i],
                };
                archipel.StatsIlot(i, out statsInit[i]);
            }
            terrain3D?.ConstruireContinent(archipel, statsInit, planete96);
        }

        private void LireEtatComplet(bool forcerGranules = true, float dtSim = 0f)
        {
            if (archipel == null || ilots == null) return;
            float maintenant = Time.unscaledTime;
            bool lireGranules = forcerGranules || (maintenant - tempsDernieresGranules >= 0.12f);
            bool lireSol = (Reglages != null && Reglages.AfficherSolVivant) && (forcerGranules || (maintenant - tempsDernierSolVivant >= 0.75f));

            for (int i = 0; i < ilots.Length; i++)
            {
                EtatIlot3D il = ilots[i];
                archipel.StatsIlot(i, out il.Stats);
                il.NbLiens = archipel.LireLiens(i, ref il.Liens);
                il.NbCreatures = archipel.LireCreatures(i, ref il.Creatures);
                if (lireGranules) il.NbGranules = archipel.LireGranules(i, ref il.Granules);
                il.NbEssaims = archipel.LireEssaims(i, ref il.Essaims);
                il.NbNids = archipel.LireNids(i, ref il.Nids);
                il.NbObjetsPhysiques = archipel.LireObjetsPhysiques(i, ref il.ObjetsPhysiques);
                if (lireSol) archipel.LireSolVivant(i, ref il.SolVivant, out il.SolVivantResolution);
                liensTampon[i] = il.Liens;
                nbLiensTampon[i] = il.NbLiens;
            }
            if (lireGranules) tempsDernieresGranules = maintenant;
            if (lireSol) tempsDernierSolVivant = maintenant;

            if (terrain3D != null)
            {
                terrain3D.MettreAJourPonts(liensTampon, nbLiensTampon);
                if (ilots.Length > 0)
                {
                    terrain3D.MettreAJourAtmosphere(
                        camera3D != null ? camera3D.CameraUnity : Camera.main,
                        ilots[0].Stats.PhaseJour,
                        ilots[0].Stats.Lumiere);
                }
            }

            MettreAJourSelectionApresPas();

            if (monde3D != null)
            {
                Vector3 posCam = camera3D != null ? camera3D.transform.position : Vector3.zero;
                float dtAnim = lecture
                    ? (dtSim > 0f ? dtSim : Time.unscaledDeltaTime * Mathf.Min(Vitesses[indiceVitesse], 4f))
                    : 0f;
                monde3D.MettreAJour(terrain3D, ilots, posCam, dtAnim, ilotSelection, idSelection, detailSelection, traceSelection, lireGranules);
                dernierePosCamPause = posCam;
                derniereIdSelPause = idSelection;
                dernierIlotSelPause = ilotSelection;
                dernierModeCouleurPause = monde3D.modeCouleur;
                derniereSaisonPause = monde3D.afficherSaisons;
                renduSalePause = false;
            }
        }

        private void Update()
        {
            MettreAJourBenchFps();
            imagesFenetre++;
            float maintenant = Time.unscaledTime;
            if (maintenant - debutFenetre >= 0.5f)
            {
                fps = imagesFenetre / (maintenant - debutFenetre);
                imagesFenetre = 0;
                debutFenetre = maintenant;
            }

            GererRaccourcis();
            if (modeVitrine3D)
            {
                float dtV = Mathf.Min(Time.unscaledDeltaTime, 0.05f);
                if (vitrineRotationAuto) angleSocleVitrine = (angleSocleVitrine + 0.44f * dtV) % (Mathf.PI * 2f);
                AppliquerEclairageStudioVitrine();
                monde3D?.DessinerVitrineSolo(terrain3D, ilotVitrineCapture, in creatureVitrineCapture, angleSocleVitrine, dtV, vitrineModeAnim);
                InterfaceUi?.RafraichirFrame();
                return;
            }

            GererClicSelection();
            GererSurvolParcelle96();
            if (terrain3D != null)
                terrain3D.MettreAJourVisibiliteQuadrillage(camera3D != null ? camera3D.CameraUnity : Camera.main);

            if (archipel != null && ilots != null)
            {
                if (lecture)
                {
                    float dt = Mathf.Min(Time.unscaledDeltaTime, 0.05f);
                    accumulateurPas += dt * PasParSecondeSimulee * Vitesses[indiceVitesse];
                    int nbPas = (int)accumulateurPas;
                    if (nbPas > 0)
                    {
                        int cap = Mathf.Min(nbPas, 120);
                        accumulateurPas -= cap;
                        long t0Sim = benchFpsActif ? System.Diagnostics.Stopwatch.GetTimestamp() : 0;
                        migrationsSession += archipel.Avancer((uint)cap);
                        float dtSim = cap / PasParSecondeSimulee;
                        LireEtatComplet(false, dtSim);
                        if (benchFpsActif && benchFpsDebut >= 0f && (Time.unscaledTime - benchFpsDebut) >= benchFpsChauffe)
                        {
                            benchSimMsTotal += (System.Diagnostics.Stopwatch.GetTimestamp() - t0Sim) * 1000.0 / System.Diagnostics.Stopwatch.Frequency;
                            benchSimSamples++;
                        }
                    }
                }
                else if (terrain3D != null && ilots.Length > 0 && monde3D != null)
                {
                    Vector3 posCam = camera3D != null ? camera3D.transform.position : Vector3.zero;
                    bool doitRafraichir = renduSalePause
                        || (posCam - dernierePosCamPause).sqrMagnitude > 0.0004f
                        || idSelection != derniereIdSelPause
                        || ilotSelection != dernierIlotSelPause
                        || monde3D.modeCouleur != dernierModeCouleurPause
                        || monde3D.afficherSaisons != derniereSaisonPause;
                    if (doitRafraichir)
                    {
                        monde3D.MettreAJour(terrain3D, ilots, posCam, 0f, ilotSelection, idSelection, detailSelection, traceSelection, false);
                        dernierePosCamPause = posCam;
                        derniereIdSelPause = idSelection;
                        dernierIlotSelPause = ilotSelection;
                        dernierModeCouleurPause = monde3D.modeCouleur;
                        derniereSaisonPause = monde3D.afficherSaisons;
                        renduSalePause = false;
                    }
                }
            }

            InterfaceUi?.RafraichirFrame();
        }

        private void GererRaccourcis()
        {
            var cl = Keyboard.current;
            if (cl == null) return;
            if (InterfaceUi != null && InterfaceUi.SaisieTexteActive) return;
            if (InterfaceUi != null && InterfaceUi.ModaleOuverte)
            {
                if (cl.escapeKey.wasPressedThisFrame)
                {
                    InterfaceUi.OuvrirModaleReglages(false);
                    InterfaceUi.OuvrirModaleCerveau(false);
                }
                return;
            }

            if (cl.spaceKey.wasPressedThisFrame) lecture = !lecture;
            if (cl.digit0Key.wasPressedThisFrame || cl.numpad0Key.wasPressedThisFrame) CadrerContinent(false);
            if (cl.digit1Key.wasPressedThisFrame || cl.numpad1Key.wasPressedThisFrame) CadrerIlot(0);
            if (cl.digit2Key.wasPressedThisFrame || cl.numpad2Key.wasPressedThisFrame) CadrerIlot(1);
            if (cl.digit3Key.wasPressedThisFrame || cl.numpad3Key.wasPressedThisFrame) CadrerIlot(2);
            if (cl.digit4Key.wasPressedThisFrame || cl.numpad4Key.wasPressedThisFrame) CadrerIlot(3);
            if (cl.digit5Key.wasPressedThisFrame || cl.numpad5Key.wasPressedThisFrame) CadrerIlot(4);
            if (cl.digit6Key.wasPressedThisFrame || cl.numpad6Key.wasPressedThisFrame) CadrerIlot(5);
            if (cl.fKey.wasPressedThisFrame) CadrerContinent(false);
            if (cl.tKey.wasPressedThisFrame) InterfaceUi?.SelectionnerOngletGauche(ongletGauche == 2 ? 0 : 2);
            if (cl.gKey.wasPressedThisFrame) InterfaceUi?.SelectionnerOngletGauche(ongletGauche == 3 ? 0 : 3);
            if (cl.escapeKey.wasPressedThisFrame)
            {
                if (modeVitrine3D)
                {
                    BasculerVitrineSolo(false);
                }
                else if (idSelection != 0 || granuleSelectionActive || decorSelectionActive || parcelleSelectionnee96 >= 0)
                {
                    DeselectionnerTout();
                }
                else if (InterfaceUi != null)
                {
                    BasculerEcranAccueil(!InterfaceUi.EcranAccueilVisible);
                }
            }
        }

        private void GererSurvolParcelle96()
        {
            if (terrain3D == null || !terrain3D.ModePlanete96) return;
            var souris = Mouse.current;
            Camera cam = camera3D != null ? camera3D.CameraUnity : Camera.main;
            if (souris == null || cam == null)
            {
                terrain3D.SurvolerParcelle96(-1);
                return;
            }
            Vector2 posEcran = souris.position.ReadValue();
            if (InterfaceUi != null && InterfaceUi.SourisSurInterface(posEcran))
            {
                terrain3D.SurvolerParcelle96(-1);
                return;
            }
            Ray rayon = cam.ScreenPointToRay(posEcran);
            if (terrain3D.TrouverParcelle96SousRayon(rayon, out int idParc))
            {
                float altCam = cam.transform.position.magnitude - terrain3D.RayonSphere;
                bool estVerrouillee = terrain3D.Parcelles96 != null
                    && idParc >= 0 && idParc < terrain3D.Parcelles96.Length
                    && terrain3D.Parcelles96[idParc].RangIlotActif < 0;
                terrain3D.SurvolerParcelle96((altCam > 120f || estVerrouillee) ? idParc : -1);
            }
            else
            {
                terrain3D.SurvolerParcelle96(-1);
            }
        }

        private void GererClicSelection()
        {
            var souris = Mouse.current;
            if (souris == null || !souris.leftButton.wasPressedThisFrame) return;
            Vector2 posEcran = souris.position.ReadValue();
            if (InterfaceUi != null && InterfaceUi.SourisSurInterface(posEcran)) return;
            if (archipel == null || ilots == null || monde3D == null || camera3D == null) return;

            Ray rayon = camera3D.CameraUnity.ScreenPointToRay(posEcran);
            bool aCreature = monde3D.TrouverCreatureSousRayon(
                terrain3D, ilots, rayon, camera3D.Distance, out int rangCreature, out ulong idCreature, out _);
            bool aGranule = monde3D.TrouverGranuleSousRayon(
                terrain3D, ilots, rayon, camera3D.Distance, out int rangGranule, out _, out GfGranule granule, out _);
            InfoVegetation3D decor = default;
            bool aDecor = terrain3D != null && terrain3D.TrouverVegetationSousRayon(rayon, camera3D.Distance, out decor, out _);

            if (aCreature)
            {
                parcelleSelectionnee96 = -1;
                if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
                Selectionner(rangCreature, idCreature, false);
            }
            else if (aGranule)
            {
                Deselectionner();
                parcelleSelectionnee96 = -1;
                if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
                ilotGranuleSelection = rangGranule;
                granuleSelection = granule;
                granuleSelectionActive = true;
                LireRoleFlore(rangGranule);
                AfficherMessage(T($"Plante {NomEspeceFlore(granule.Espece)} sélectionnée dans {ilots[rangGranule].Nom}.", $"Plant {NomEspeceFlore(granule.Espece)} selected in {ilots[rangGranule].Nom}."), false);
            }
            else if (aDecor)
            {
                Deselectionner();
                parcelleSelectionnee96 = -1;
                if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
                decorSelection = decor;
                decorSelectionActive = true;
                AfficherMessage(T($"{decor.Nom} sélectionné dans {ilots[decor.RangIlot].Nom}.", $"{decor.Nom} selected in {ilots[decor.RangIlot].Nom}."), false);
            }
            else if (terrain3D != null && terrain3D.ModePlanete96 && terrain3D.TrouverParcelle96SousRayon(rayon, out int idParc))
            {
                Deselectionner();
                parcelleSelectionnee96 = idParc;
                terrain3D.SelectionnerParcelle96(idParc);
                InfoParcelle96 p = terrain3D.Parcelles96[idParc];
                AfficherMessage(T($"Parcelle #{idParc + 1} · {p.NomRegion} — {p.Statut}", $"Parcel #{idParc + 1} · {p.NomRegion} — {p.Statut}"), false);
            }
            else
            {
                DeselectionnerTout();
            }
        }

        private void Selectionner(int rang, ulong id, bool cadrerCamera)
        {
            if (archipel == null || ilots == null || rang < 0 || rang >= ilots.Length) return;
            EffacerSelectionVegetation();
            ilotSelection = rang;
            idSelection = id;
            traceSelection.Clear();
            detailSelection = archipel.DetailCreature(rang, id);
            tempsDernierDetail = Time.unscaledTime;

            if (TrouverPositionCreature(rang, id, out Vector3 pos))
            {
                traceSelection.Add(pos + Vector3.up * 0.65f);
                if (cadrerCamera && camera3D != null)
                {
                    camera3D.ZoomerSur(pos, 52f);
                    camera3D.Suivre = true;
                }
            }
            if (monde3D != null)
            {
                Vector3 posCam = camera3D != null ? camera3D.transform.position : Vector3.zero;
                monde3D.MettreAJour(terrain3D, ilots, posCam, 0f, ilotSelection, idSelection, detailSelection, traceSelection, false);
            }
        }

        private void Deselectionner()
        {
            ilotSelection = -1;
            idSelection = 0;
            detailSelection = null;
            EffacerSelectionVegetation();
            traceSelection.Clear();
            if (camera3D != null) camera3D.Suivre = false;
        }

        private void EffacerSelectionVegetation()
        {
            granuleSelectionActive = false;
            ilotGranuleSelection = -1;
            granuleSelection = default;
            floreSelectionConnue = false;
            floreSelectionActive = false;
            especeFruitSelection = -1;
            especeToxiqueSelection = -1;
            decorSelectionActive = false;
            decorSelection = default;
        }

        private void LireRoleFlore(int rangIlot)
        {
            floreSelectionConnue = false;
            floreSelectionActive = false;
            especeFruitSelection = -1;
            especeToxiqueSelection = -1;
            if (archipel == null || ilots == null || rangIlot < 0 || rangIlot >= ilots.Length) return;
            EtatIlot3D ilot = ilots[rangIlot];
            if (ilot.NbCreatures == 0 || ilot.Creatures == null) return;
            DetailCreature detail = archipel.DetailCreature(rangIlot, ilot.Creatures[0].Id);
            if (detail == null) return;
            floreSelectionConnue = true;
            floreSelectionActive = detail.flore_actif;
            especeFruitSelection = detail.flore_fruit;
            especeToxiqueSelection = detail.flore_toxique;
        }

        private static string NomEspeceFlore(byte espece)
        {
            switch (espece)
            {
                case 0: return "Herbe";
                case 1: return "Or";
                case 2: return "Pourpre";
                case 3: return "Cyan";
                default: return $"Espèce {espece}";
            }
        }

        private void MettreAJourSelectionApresPas()
        {
            if (granuleSelectionActive && ilots != null && ilotGranuleSelection >= 0 && ilotGranuleSelection < ilots.Length)
            {
                EtatIlot3D ilot = ilots[ilotGranuleSelection];
                bool presente = false;
                for (int i = 0; i < ilot.NbGranules; i++)
                {
                    GfGranule cand = ilot.Granules[i];
                    if (cand.X == granuleSelection.X && cand.Y == granuleSelection.Y && cand.Espece == granuleSelection.Espece && cand.EstCarcasse == granuleSelection.EstCarcasse)
                    {
                        granuleSelection = cand;
                        presente = true;
                        break;
                    }
                }
                if (!presente) EffacerSelectionVegetation();
            }

            if (idSelection == 0 || ilotSelection < 0 || ilots == null) return;
            if (!TrouverPositionCreature(ilotSelection, idSelection, out Vector3 pos))
            {
                AfficherMessage($"Créature #{idSelection} disparue (morte ou migrée).", false);
                Deselectionner();
                return;
            }

            Vector3 pt = pos + Vector3.up * 0.65f;
            if (traceSelection.Count == 0 || (traceSelection[traceSelection.Count - 1] - pt).sqrMagnitude > 0.25f)
            {
                if (traceSelection.Count >= MaxPointsTrace) traceSelection.RemoveAt(0);
                traceSelection.Add(pt);
            }

            if (camera3D != null && camera3D.Suivre)
                camera3D.MettreAJourSuivi(pos);

            if (Time.unscaledTime - tempsDernierDetail >= 0.15f)
            {
                detailSelection = archipel.DetailCreature(ilotSelection, idSelection);
                tempsDernierDetail = Time.unscaledTime;
            }
        }

        private bool TrouverPositionCreature(int rang, ulong id, out Vector3 pos)
        {
            pos = Vector3.zero;
            if (ilots == null || terrain3D == null || rang < 0 || rang >= ilots.Length) return false;
            EtatIlot3D il = ilots[rang];
            for (int k = 0; k < il.NbCreatures; k++)
            {
                if (il.Creatures[k].Id == id)
                {
                    float altSol = (il.Terrain != null && il.Terrain.Actif && il.Creatures[k].Altitude < il.Terrain.NiveauEau)
                        ? (il.Terrain.NiveauEau - 0.12f)
                        : il.Creatures[k].Altitude;
                    float altVisuelle = altSol + Mathf.Max(0f, il.Creatures[k].HauteurVol);
                    terrain3D.ConvertirVersMonde3D(rang, il.Creatures[k].X, il.Creatures[k].Y, altVisuelle + il.Creatures[k].Rayon * 0.5f, out pos, out _, out _, out _);
                    return true;
                }
            }
            return false;
        }

        public void CadrerContinent(bool instantane)
        {
            if (terrain3D == null || camera3D == null) return;
            ilotActif = -1;
            Bounds b = terrain3D.LimitesContinent();
            camera3D.ConfigurerLimites(b, terrain3D.ModeSphere, terrain3D.RayonSphere);
            if (terrain3D.ModePlanete96)
            {
                Vector3 centreDomaine = Vector3.forward * (terrain3D.RayonSphere + 4f);
                camera3D.CadrerPointSphere(centreDomaine, terrain3D.RayonSphere * 1.95f, 82f, 0f, instantane);
                return;
            }
            if (terrain3D.ModeSphere)
            {
                Vector3 centreSavane = terrain3D.PositionCentreIlot3D(0, 4f);
                camera3D.CadrerPointSphere(centreSavane, terrain3D.RayonSphere * 2.15f, 82f, 0f, instantane);
                return;
            }
            float dist = Mathf.Max(b.size.x, b.size.z) * 0.96f;
            camera3D.Cadrer(b.center, dist, 46f, 0f, instantane);
        }

        public void CadrerIlot(int rang)
        {
            if (terrain3D == null || camera3D == null || ilots == null || rang < 0 || rang >= ilots.Length) return;
            ilotActif = rang;
            if (terrain3D.ModeSphere)
            {
                Vector3 centreSph = terrain3D.PositionCentreIlot3D(rang, 4f);
                camera3D.CadrerPointSphere(centreSph, 145f, 34f, 0f, false);
                return;
            }
            Vector3 orig = terrain3D.OrigineIlot(rang);
            float l = ilots[rang].Stats.Largeur;
            float h = ilots[rang].Stats.Hauteur;
            Vector3 centre = new Vector3(orig.x + l * 0.5f, 4f, orig.z + h * 0.5f);
            camera3D.Cadrer(centre, Mathf.Max(l, h) * 0.92f, 40f, camera3D.LacetDeg, false);
        }

        private void TransfererSelection(int versRang)
        {
            if (archipel == null || idSelection == 0 || ilotSelection < 0) return;
            ulong nouvelId = archipel.TransfererCreature(ilotSelection, idSelection, versRang, out string err);
            if (nouvelId == 0)
            {
                AfficherMessage("Transfert impossible : " + err, true);
                return;
            }
            string de = ilots[ilotSelection].Nom;
            string vers = ilots[versRang].Nom;
            LireEtatComplet(false);
            Selectionner(versRang, nouvelId, true);
            AfficherMessage($"Transféré de {de} vers {vers} (#{nouvelId}, énergie conservée).", false);
        }

        private void ExporterSelection()
        {
            if (archipel == null || idSelection == 0 || ilotSelection < 0) return;
            string json = archipel.ExporterCreatureJson(ilotSelection, idSelection, out string err);
            if (string.IsNullOrEmpty(json))
            {
                AfficherMessage("Export impossible : " + err, true);
                return;
            }
            string nom = $"{ilots[ilotSelection].Nom}-{idSelection}.json";
            File.WriteAllText(Path.Combine(dossierBestiaire, nom), json);
            RafraichirBestiaire();
            AfficherMessage($"Exporté dans bestiaire/{nom}.", false);
        }

        public void ImporterBestiaire(string chemin, int versRang)
        {
            if (archipel == null || !File.Exists(chemin)) return;
            string json = File.ReadAllText(chemin);
            ulong nouvelId = archipel.ImporterGenomeJson(versRang, json, out string err);
            if (nouvelId == 0)
            {
                AfficherMessage("Import refusé : " + err, true);
                return;
            }
            LireEtatComplet(false);
            Selectionner(versRang, nouvelId, true);
            AfficherMessage($"Importé {Path.GetFileName(chemin)} dans {ilots[versRang].Nom} (#{nouvelId}).", false);
        }

        public void RafraichirBestiaire()
        {
            if (string.IsNullOrEmpty(dossierBestiaire) || !Directory.Exists(dossierBestiaire))
            {
                fichiersBestiaire = Array.Empty<string>();
                return;
            }
            fichiersBestiaire = Directory.GetFiles(dossierBestiaire, "*.json");
            Array.Sort(fichiersBestiaire, StringComparer.OrdinalIgnoreCase);
        }

        public void RechercherParId(string texte)
        {
            if (ilots == null) return;
            string propre = (texte ?? "").Trim().TrimStart('#');
            if (!ulong.TryParse(propre, out ulong cible) || cible == 0)
            {
                AfficherMessage("Saisissez un numéro d'identifiant valide (ex. 42).", true);
                return;
            }
            for (int r = 0; r < ilots.Length; r++)
            {
                EtatIlot3D il = ilots[r];
                for (int k = 0; k < il.NbCreatures; k++)
                {
                    if (il.Creatures[k].Id == cible)
                    {
                        Selectionner(r, cible, true);
                        AfficherMessage($"Créature #{cible} trouvée dans {il.Nom}.", false);
                        return;
                    }
                }
            }
            AfficherMessage($"Créature #{cible} introuvable (morte ou inexistante).", true);
        }

        private void RecalculerTop10()
        {
            topChampions.Clear();
            if (ilots == null) return;
            for (int r = 0; r < ilots.Length; r++)
            {
                if (filtreIlotChampion >= 0 && r != filtreIlotChampion) continue;
                EtatIlot3D il = ilots[r];
                ushort code = il.Stats.CodeIlot;
                for (int k = 0; k < il.NbCreatures; k++)
                {
                    GfCreature c = il.Creatures[k];
                    if (!PasseFiltreChampion(in c, code)) continue;
                    float score = ScoreChampion(in c);
                    if (topChampions.Count < 10 || score > topChampions[topChampions.Count - 1].Score)
                    {
                        int pos = topChampions.Count;
                        while (pos > 0 && score > topChampions[pos - 1].Score) pos--;
                        topChampions.Insert(pos, new EntreeChampion { RangIlot = r, Creature = c, Score = score });
                        if (topChampions.Count > 10) topChampions.RemoveAt(10);
                    }
                }
            }
        }

        private bool PasseFiltreChampion(in GfCreature c, ushort codeIlot)
        {
            switch (filtreChampion)
            {
                case FiltreChampion.Herbivores: return c.Classe == 0;
                case FiltreChampion.Omnivores: return c.Classe == 1;
                case FiltreChampion.Carnivores: return c.Classe == 2;
                case FiltreChampion.Migrants: return c.IlotOrigine != codeIlot;
                case FiltreChampion.Ctrnn: return c.EstRecurrent != 0;
                case FiltreChampion.Nocturnes: return c.VisionNocturne >= 0.35f;
                case FiltreChampion.Signaux: return c.SignalA >= 0.18f || c.SignalB >= 0.18f;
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
                case CritereChampion.Nocturne: return c.VisionNocturne + c.AgePas * 1e-7f;
                default: return 0f;
            }
        }

        public string LibelleScoreChampionPublic(in GfCreature c)
        {
            switch (critereChampion)
            {
                case CritereChampion.Descendants: return $"{c.Descendants} desc.";
                case CritereChampion.Age: return $"{c.AgePas / PasParSecondeSimulee:0} s";
                case CritereChampion.Taille: return $"r={c.Rayon:0.00}";
                case CritereChampion.Generation: return $"gén.{c.Generation}";
                case CritereChampion.Cerveau: return $"{c.NbCablesActifs} câb.";
                case CritereChampion.Nocturne: return $"{c.VisionNocturne * 100f:0} %";
                default: return "";
            }
        }

        private void AfficherMessage(string texte, bool erreur)
        {
            message = texte;
            messageEstErreur = erreur;
        }

        public string AbrevIlot(int rang)
        {
            if (ilots == null || rang < 0 || rang >= ilots.Length) return "?";
            string n = ilots[rang].Nom;
            return n.Length >= 3 ? n.Substring(0, 3) : n;
        }

        public string NomOriginePublic(int code)
        {
            if (ilots != null && code >= 1 && code <= ilots.Length) return ilots[code - 1].Nom;
            return $"#{code}";
        }

        public static int CompterCablesActifsPublic(DetailCreature d)
        {
            if (d?.cables == null) return 0;
            int n = 0;
            foreach (DetailCable cb in d.cables) if (cb.actif) n++;
            return n;
        }

        public static string NomClassePublic(int c) => c == 2 ? "Carnivore" : (c == 1 ? "Omnivore" : "Herbivore");

        public static string NomModeCouleur(ModeCouleur3D m, bool en = false)
        {
            switch (m)
            {
                case ModeCouleur3D.Energie: return en ? "Energy" : "Énergie";
                case ModeCouleur3D.Peur: return en ? "Fear" : "Peur";
                case ModeCouleur3D.Fatigue: return "Fatigue";
                case ModeCouleur3D.Nocturne: return en ? "Nocturnal" : "Nocturne";
                case ModeCouleur3D.Origine: return en ? "Origin" : "Origine";
                case ModeCouleur3D.Espece: return en ? "Species" : "Espèce";
                case ModeCouleur3D.SignauxAB: return en ? "Signals A/B" : "Signaux A/B";
                case ModeCouleur3D.NicheHebb: return "Niche / Hebb";
                default: return en ? "Diet" : "Régime";
            }
        }

        private static string LibelleMomentJour(float phase, float lumiere, bool en)
        {
            int pct = Mathf.RoundToInt(lumiere * 100f);
            if (phase < 0.12f || phase >= 0.88f) return en ? $"◐ Dawn ({pct}%)" : $"◐ Aube ({pct}%)";
            if (phase < 0.38f) return en ? $"☀ Day ({pct}%)" : $"☀ Jour ({pct}%)";
            if (phase < 0.62f) return en ? $"◑ Dusk ({pct}%)" : $"◑ Crépusc. ({pct}%)";
            return en ? $"☆ Night ({pct}%)" : $"☆ Nuit ({pct}%)";
        }

        private static string FormaterTemps(double s)
        {
            int tot = (int)s;
            return $"{tot / 3600:00}:{(tot % 3600) / 60:00}:{tot % 60:00}";
        }
    }
}
