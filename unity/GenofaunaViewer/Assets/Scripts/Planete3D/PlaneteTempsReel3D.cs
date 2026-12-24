// Contrôleur principal de la scène 3D interactive Planete3D (étape 8b.1).
//
// Fonctionnalités :
// - Grands espaces 400 × 400 (7,1× plus vastes) avec 4 profils géographiques
//   (lac de savane, rivière à gués de forêt, chaîne alpine polaire à col,
//   mesas et oasis aride) ;
// - Cycle jour/nuit (3 min simulées) et saisons asymétriques (6 min) ;
// - Caméra 3D orbitale libre + suivi fluide d'une créature en 3D ;
// - Top 10 Champions + recherche #ID + filtre espèces nocturnes ;
// - Inspecteur temps réel (énergie, faim, peur, fatigue, effort, vision
//   nocturne, cerveau CTRNN vivant, transfert inter-îlots, bestiaire JSON).

using System;
using System.Collections.Generic;
using System.IO;
using Genofauna.Continent;
using Genofauna.Visionneuse;
using UnityEngine;
using UnityEngine.InputSystem;

namespace Genofauna.Planete3D
{
    public class PlaneteTempsReel3D : MonoBehaviour
    {
        private static readonly float[] Vitesses = { 0.5f, 1f, 2f, 5f, 10f, 25f, 50f };
        private const float PasParSecondeSimulee = 30f;
        private const float HauteurDeReference = 720f;
        private const string CleTailleInterface = "Genofauna.Planete3D.TailleInterface";
        private const int MaxPointsTrace = 240;

        public RenduTerrain3D terrain3D;
        public RenduMonde3D monde3D;
        public Camera3D camera3D;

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
        private GUIStyle styleInfosDroite;
        private GUIStyle styleEtiquetteBiome;

        // Onglet gauche & Top 10 Champions.
        private enum CritereChampion { Descendants, Age, Taille, Generation, Cerveau, Nocturne }
        private enum FiltreChampion { Tous, Herbivores, Carnivores, Migrants, Ctrnn, Nocturnes }
        private struct EntreeChampion
        {
            public int RangIlot;
            public GfCreature Creature;
            public float Score;
        }
        private int ongletGauche; // 0 = Biomes, 1 = Espèces, 2 = Top 10
        private Vector2 scrollEspeces;
        private struct InfoEspeceUi
        {
            public int RangIlot;
            public uint EspeceId;
            public int Count;
            public int Herbivores;
            public int Carnivores;
            public float SommeCables;
            public ulong RepId;
        }
        private readonly Dictionary<(int, uint), int> indexEspecesUi = new Dictionary<(int, uint), int>(64);
        private readonly List<InfoEspeceUi> listeEspecesUi = new List<InfoEspeceUi>(64);
        private static readonly Comparison<InfoEspeceUi> ComparateurEspecesUi = (a, b) => b.Count.CompareTo(a.Count);
        private float tempsDernierRafraichissementEspeces = -10f;
        private int dernierIlotActifEspeces = -2;

        // Cache cadence granules & pause sans reconstruction inutile.
        private float tempsDernieresGranules = -10f;
        private Vector3 dernierePosCamPause = new Vector3(1e9f, 1e9f, 1e9f);
        private ulong derniereIdSelPause = ulong.MaxValue;
        private int dernierIlotSelPause = -2;
        private ModeCouleur3D dernierModeCouleurPause;
        private bool derniereSaisonPause;
        private bool renduSalePause = true;

        private bool afficherEcranAccueil = true;
        private bool partieDejaDemarree;
        private string dossierSauvegarde;
        private MetaSauvegarde metaSauvegarde;
        private GUIStyle styleGrandTitre;
        private GUIStyle styleSousTitre;

        [Serializable]
        private class MetaSauvegarde
        {
            public string mode;
            public string date;
            public int population;
            public double temps_s;
        }
        private CritereChampion critereChampion = CritereChampion.Descendants;
        private FiltreChampion filtreChampion = FiltreChampion.Tous;
        private int filtreIlotChampion = -1;
        private bool figerTop10;
        private string rechercheIdTexte = "";
        private readonly List<EntreeChampion> topChampions = new List<EntreeChampion>(10);
        private float tempsDernierTop10 = -10f;

        private void Start()
        {
            if (camera3D != null)
            {
                camera3D.SourisSurInterface = SourisSurInterface;
                camera3D.HauteurSolMonde = pos => terrain3D != null ? terrain3D.HauteurSolSousPoint3D(pos, ilots) : 0f;
            }
            tailleInterface = Mathf.Clamp(PlayerPrefs.GetFloat(CleTailleInterface, 1f), 0.6f, 2.5f);
            racineDepot = TrouverRacineDepot();
            string baseDonneesUtilisateur = Application.isEditor ? racineDepot : Application.persistentDataPath;
            dossierBestiaire = Path.Combine(baseDonneesUtilisateur, "bestiaire");
            Directory.CreateDirectory(dossierBestiaire);
            dossierSauvegarde = Path.Combine(baseDonneesUtilisateur, "sauvegardes", "derniere");
            RafraichirBestiaire();
            RafraichirMetaSauvegarde();

            // Ouvre sur la Planète 96 îlots en arrière-plan de l'écran d'accueil.
            ChargerMonde(true, true, true, true, true, true, false, true);
        }

        private void OnDestroy()
        {
            archipel?.Dispose();
            archipel = null;
        }

        private static string TrouverRacineDepot()
        {
            // 1. Build autonome Windows : dossier à côté de Genofauna.exe ou StreamingAssets.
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
            try
            {
                metaSauvegarde = JsonUtility.FromJson<MetaSauvegarde>(File.ReadAllText(pMeta));
            }
            catch
            {
                metaSauvegarde = null;
            }
        }

        private void SauvegarderPartie()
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

        private void ChargerSauvegarde()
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
            afficherEcranAccueil = false;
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
            string[] candidats;
            string dossierTemoin = globe ? "ocean" : "savane";
            if (grandsEspaces3D && globe)
            {
                candidats = new[]
                {
                    Path.Combine(racineDepot, "target", "evolution-9b-nuit"),
                    Path.Combine(racineDepot, "target", "evolution-9b-4h"),
                };
            }
            else if (grandsEspaces3D && oiseaux)
            {
                candidats = new[]
                {
                    Path.Combine(racineDepot, "target", "run-24h-etape12b-20261222"),
                    Path.Combine(racineDepot, "target", "run-24h-etape12-20261222"),
                    Path.Combine(racineDepot, "target", "grand-run-48h-etape11-20261221"),
                    Path.Combine(racineDepot, "target", "evolution-9a-nuit"),
                    Path.Combine(racineDepot, "target", "evolution-9a-4h"),
                    Path.Combine(racineDepot, "target", "evolution-8b3c-12h"),
                };
            }
            else if (grandsEspaces3D && aquatique)
            {
                candidats = new[]
                {
                    Path.Combine(racineDepot, "target", "evolution-8b3c-12h"),
                    Path.Combine(racineDepot, "target", "evolution-8b3c-20h"),
                    Path.Combine(racineDepot, "target", "evolution-8b3c-80h"),
                    Path.Combine(racineDepot, "target", "evolution-8b3c-4h"),
                    Path.Combine(racineDepot, "target", "evolution-8b3b-4h"),
                    Path.Combine(racineDepot, "target", "evolution-8b3a-4h"),
                };
            }
            else if (grandsEspaces3D && socialMeutes)
            {
                candidats = new[]
                {
                    Path.Combine(racineDepot, "target", "evolution-8b3b-4h"),
                    Path.Combine(racineDepot, "target", "evolution-8b3a-4h"),
                    Path.Combine(racineDepot, "target", "evolution-8b1-20h-v2"),
                };
            }
            else if (grandsEspaces3D && floreDelta)
            {
                candidats = new[]
                {
                    Path.Combine(racineDepot, "target", "evolution-8b3a-4h"),
                    Path.Combine(racineDepot, "target", "evolution-8b1-20h-v2"),
                };
            }
            else if (grandsEspaces3D)
            {
                candidats = new[]
                {
                    Path.Combine(racineDepot, "target", "evolution-8b1-20h-v2"),
                    Path.Combine(racineDepot, "target", "evolution-8b1-20h"),
                    Path.Combine(racineDepot, "target", "stabilite-8b1-option-b-4h"),
                    Path.Combine(racineDepot, "target", "plan-a-vague2-7b-fix-30h"),
                    Path.Combine(racineDepot, "target", "plan-a-vague1-7b-40h"),
                };
            }
            else
            {
                candidats = new[]
                {
                    Path.Combine(racineDepot, "target", "plan-a-vague2-7b-fix-30h"),
                    Path.Combine(racineDepot, "target", "plan-a-vague1-7b-40h"),
                };
            }
            foreach (string d in candidats)
            {
                if (Directory.Exists(Path.Combine(d, dossierTemoin))) return d;
            }
            return null;
        }

        private void ChargerMonde(bool grandsEspaces3D, bool chargerChampions, bool floreDelta = false, bool socialMeutes = false, bool aquatique = false, bool oiseaux = false, bool globe = false, bool planete96 = false, string dossierForce = null)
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

            string fichierCfg = modeGlobe
                ? "planete-6faces-10c-complet.toml"
                : (modeOiseaux
                    ? "archipel-2x2-10c-complet.toml"
                    : (modeAquatique
                        ? "archipel-2x2-8b3c-aquatique.toml"
                        : (modeSocialMeutes
                            ? "archipel-2x2-8b3b-social.toml"
                            : (modeFloreDelta
                                ? "archipel-2x2-8b3a-flore.toml"
                                : (grandsEspaces3D ? "archipel-2x2-8b-relief.toml" : "archipel-2x2-7b-ctrnn.toml")))));
            string configToml = Path.Combine(racineDepot, "config", fichierCfg);

            string dossierPop = !string.IsNullOrEmpty(dossierForce)
                ? dossierForce
                : ((chargerChampions && !modePlanete96)
                    ? TrouverDossierChampions(grandsEspaces3D, modeFloreDelta, modeSocialMeutes, modeAquatique, modeOiseaux, modeGlobe)
                    : null);
            string specDepart = dossierPop != null
                ? null
                : ((chargerChampions && (modeGlobe || modePlanete96))
                    ? "genomes/herbivore-terrestre-10.json:38;genomes/oiseau-10.json:24;genomes/poisson-10.json:28;genomes/camoufle-10.json:15;genomes/venimeux-10.json:15;genomes/omnivore-10.json:12;genomes/carnivore-meute-10.json:16;genomes/requin-10.json:8"
                    : (grandsEspaces3D
                        ? "genomes/proies-5a.json:210;genomes/predateur-grands-espaces.json:18"
                        : "genomes/proies-5a.json:210;genomes/predateur-amorce.json:15"));

            archipel = ArchipelNatif.Creer(configToml, dossierPop, specDepart, out string erreur);
            if (archipel == null)
            {
                AfficherMessage("Erreur chargement : " + erreur, true);
                ilots = null;
                if (terrain3D != null) terrain3D.Effacer();
                if (monde3D != null) monde3D.Effacer();
                return;
            }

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

            if (terrain3D != null)
            {
                terrain3D.ConstruireContinent(archipel, statsInit, modePlanete96);
            }

            LireEtatComplet();
            CadrerContinent(true);

            string etiquette = modePlanete96
                ? "Planète 96 îlots (4 actifs simulés · 92 verrouillés à distribuer)"
                : (modeGlobe
                    ? "Globe 3D 9b (Cubed Sphere 6 faces : Terre + Eau + Air)"
                    : (modeOiseaux
                        ? "Planète 3D 9a (Terre + Eau + Air : oiseaux 3D)"
                        : (modeAquatique
                            ? "Planète 3D 400×400 (complète 8b.3 : aquatique + meutes + flore)"
                            : (modeSocialMeutes
                                ? "Planète 3D 400×400 (carapace + meutes + flore)"
                                : (modeFloreDelta
                                    ? "Planète 3D 400×400 (flore diverse + DeltaNet)"
                                    : (grandsEspaces3D ? "Planète 3D 400×400 (relief + jour/nuit)" : "Continent 150×150 (plat)"))))));
            string popLbl = dossierPop != null
                ? "champions 9b"
                : ((modeGlobe || modePlanete96) ? "écosystème complet (Terre+Eau+Air)" : "départ neuf");
            AfficherMessage($"{etiquette} · {popLbl} chargé.", false);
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
                + "genomes/herbivore-terrestre-10.json:25;"
                + "genomes/oiseau-10.json:15";

            archipel = ArchipelNatif.Creer(configToml, null, specPalier1, out string erreur);
            if (archipel == null)
            {
                modePalier1 = false;
                AfficherMessage("Erreur chargement Champion Palier 1 : " + erreur, true);
                ilots = null;
                if (terrain3D != null) terrain3D.Effacer();
                if (monde3D != null) monde3D.Effacer();
                return;
            }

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

            if (terrain3D != null)
            {
                terrain3D.ConstruireContinent(archipel, statsInit, false);
            }

            LireEtatComplet();
            CadrerContinent(true);

            // Sélectionne et cadre directement le premier Champion Palier 1 (aquatique 14e stéréo).
            if (ilots.Length > 0 && ilots[0].NbCreatures > 0)
            {
                Selectionner(0, ilots[0].Creatures[0].Id, true);
            }

            AfficherMessage("★ Champion Palier 1 (14e Stéréo) chargé · CIC 1,006 bit · Survie ×5,92 · Oreilles EcAG/EcBG/EcBD.", false);
        }

        private void LireEtatComplet(bool forcerGranules = true)
        {
            if (archipel == null || ilots == null) return;
            float maintenant = Time.unscaledTime;
            bool lireGranules = forcerGranules || (maintenant - tempsDernieresGranules >= 0.12f);
            for (int i = 0; i < ilots.Length; i++)
            {
                EtatIlot3D il = ilots[i];
                archipel.StatsIlot(i, out il.Stats);
                il.NbLiens = archipel.LireLiens(i, ref il.Liens);
                il.NbCreatures = archipel.LireCreatures(i, ref il.Creatures);
                if (lireGranules)
                    il.NbGranules = archipel.LireGranules(i, ref il.Granules);
                il.NbEssaims = archipel.LireEssaims(i, ref il.Essaims);
                il.NbNids = archipel.LireNids(i, ref il.Nids);
                liensTampon[i] = il.Liens;
                nbLiensTampon[i] = il.NbLiens;
            }
            if (lireGranules)
                tempsDernieresGranules = maintenant;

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
                float dtAnim = lecture ? Time.unscaledDeltaTime * Mathf.Min(Vitesses[indiceVitesse], 4f) : 0f;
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
            imagesFenetre++;
            float maintenant = Time.unscaledTime;
            if (maintenant - debutFenetre >= 0.5f)
            {
                fps = imagesFenetre / (maintenant - debutFenetre);
                imagesFenetre = 0;
                debutFenetre = maintenant;
            }

            GererRaccourcis();
            GererClicSelection();
            if (terrain3D != null)
                terrain3D.MettreAJourVisibiliteQuadrillage(camera3D != null ? camera3D.CameraUnity : Camera.main);

            if (archipel == null || ilots == null) return;

            if (lecture)
            {
                float dt = Mathf.Min(Time.unscaledDeltaTime, 0.05f);
                accumulateurPas += dt * PasParSecondeSimulee * Vitesses[indiceVitesse];
                int nbPas = (int)accumulateurPas;
                if (nbPas > 0)
                {
                    int cap = Mathf.Min(nbPas, 120);
                    accumulateurPas -= cap;
                    migrationsSession += archipel.Avancer((uint)cap);
                    LireEtatComplet(false);
                }
            }
            else if (terrain3D != null && ilots.Length > 0 && monde3D != null)
            {
                // En pause : ne reconstruit le maillage 3D que si la caméra, la sélection ou le mode ont changé.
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

        private void GererRaccourcis()
        {
            var cl = Keyboard.current;
            if (cl == null || GUIUtility.keyboardControl != 0) return;

            if (cl.spaceKey.wasPressedThisFrame) lecture = !lecture;
            if (cl.digit0Key.wasPressedThisFrame || cl.numpad0Key.wasPressedThisFrame) CadrerContinent(false);
            if (cl.digit1Key.wasPressedThisFrame || cl.numpad1Key.wasPressedThisFrame) CadrerIlot(0);
            if (cl.digit2Key.wasPressedThisFrame || cl.numpad2Key.wasPressedThisFrame) CadrerIlot(1);
            if (cl.digit3Key.wasPressedThisFrame || cl.numpad3Key.wasPressedThisFrame) CadrerIlot(2);
            if (cl.digit4Key.wasPressedThisFrame || cl.numpad4Key.wasPressedThisFrame) CadrerIlot(3);
            if (cl.digit5Key.wasPressedThisFrame || cl.numpad5Key.wasPressedThisFrame) CadrerIlot(4);
            if (cl.digit6Key.wasPressedThisFrame || cl.numpad6Key.wasPressedThisFrame) CadrerIlot(5);
            if (cl.fKey.wasPressedThisFrame) CadrerContinent(false);
            if (cl.tKey.wasPressedThisFrame) ongletGauche = ongletGauche == 2 ? 0 : 2;
            if (cl.escapeKey.wasPressedThisFrame)
            {
                if (idSelection != 0 || granuleSelectionActive || decorSelectionActive || parcelleSelectionnee96 >= 0)
                {
                    Deselectionner();
                    parcelleSelectionnee96 = -1;
                    if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
                }
                else
                {
                    afficherEcranAccueil = !afficherEcranAccueil;
                    if (!afficherEcranAccueil) partieDejaDemarree = true;
                }
            }

            if (cl.equalsKey.wasPressedThisFrame || cl.numpadPlusKey.wasPressedThisFrame)
                ChangerTailleInterface(0.1f);
            if (cl.minusKey.wasPressedThisFrame || cl.numpadMinusKey.wasPressedThisFrame)
                ChangerTailleInterface(-0.1f);
        }

        private void ChangerTailleInterface(float delta)
        {
            tailleInterface = Mathf.Clamp(tailleInterface + delta, 0.6f, 2.5f);
            PlayerPrefs.SetFloat(CleTailleInterface, tailleInterface);
        }

        private void GererClicSelection()
        {
            var souris = Mouse.current;
            if (souris == null || !souris.leftButton.wasPressedThisFrame) return;
            Vector2 posEcran = souris.position.ReadValue();
            if (SourisSurInterface(posEcran)) return;
            if (archipel == null || ilots == null || monde3D == null || camera3D == null) return;

            Ray rayon = camera3D.CameraUnity.ScreenPointToRay(posEcran);
            bool aCreature = monde3D.TrouverCreatureSousRayon(
                terrain3D, ilots, rayon, camera3D.Distance, out int rangCreature, out ulong idCreature, out float distanceCreature);
            bool aGranule = monde3D.TrouverGranuleSousRayon(
                terrain3D, ilots, rayon, camera3D.Distance,
                out int rangGranule, out _, out GfGranule granule, out float distanceGranule);
            InfoVegetation3D decor = default;
            float distanceDecor = float.MaxValue;
            bool aDecor = terrain3D != null && terrain3D.TrouverVegetationSousRayon(
                rayon, camera3D.Distance, out decor, out distanceDecor);

            // Priorité stricte à la faune vivante, puis à la flore nourricière, puis aux décors
            // (un arbre au premier plan ou une fougère ne doit jamais voler le clic d'une créature).
            int typeSelection = 0;
            if (aCreature)
            {
                typeSelection = 1;
            }
            else if (aGranule)
            {
                typeSelection = 2;
            }
            else if (aDecor)
            {
                typeSelection = 3;
            }

            if (typeSelection == 1)
            {
                parcelleSelectionnee96 = -1;
                if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
                Selectionner(rangCreature, idCreature, false);
            }
            else if (typeSelection == 2)
            {
                Deselectionner();
                parcelleSelectionnee96 = -1;
                if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
                ilotGranuleSelection = rangGranule;
                granuleSelection = granule;
                granuleSelectionActive = true;
                LireRoleFlore(rangGranule);
                AfficherMessage($"Plante {NomEspeceFlore(granule.Espece)} sélectionnée dans {ilots[rangGranule].Nom}.", false);
            }
            else if (typeSelection == 3)
            {
                Deselectionner();
                parcelleSelectionnee96 = -1;
                if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
                decorSelection = decor;
                decorSelectionActive = true;
                AfficherMessage($"{decor.Nom} sélectionné dans {ilots[decor.RangIlot].Nom}.", false);
            }
            else if (terrain3D != null && terrain3D.ModePlanete96 && terrain3D.TrouverParcelle96SousRayon(rayon, out int idParc))
            {
                Deselectionner();
                parcelleSelectionnee96 = idParc;
                terrain3D.SelectionnerParcelle96(idParc);
                InfoParcelle96 p = terrain3D.Parcelles96[idParc];
                AfficherMessage($"Parcelle #{idParc + 1} · {p.NomRegion} — {p.Statut}", false);
            }
            else
            {
                Deselectionner();
                parcelleSelectionnee96 = -1;
                if (terrain3D != null && terrain3D.ModePlanete96) terrain3D.SelectionnerParcelle96(-1);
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
                monde3D.MettreAJour(terrain3D, ilots, posCam, 0f, ilotSelection, idSelection, detailSelection, traceSelection);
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
            if (granuleSelectionActive && ilots != null
                && ilotGranuleSelection >= 0 && ilotGranuleSelection < ilots.Length)
            {
                EtatIlot3D ilot = ilots[ilotGranuleSelection];
                bool presente = false;
                for (int i = 0; i < ilot.NbGranules; i++)
                {
                    GfGranule candidate = ilot.Granules[i];
                    if (candidate.X == granuleSelection.X
                        && candidate.Y == granuleSelection.Y
                        && candidate.Espece == granuleSelection.Espece
                        && candidate.EstCarcasse == granuleSelection.EstCarcasse)
                    {
                        granuleSelection = candidate;
                        presente = true;
                        break;
                    }
                }
                if (!presente)
                {
                    EffacerSelectionVegetation();
                    AfficherMessage("La plante sélectionnée a disparu.", false);
                }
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

        private void CadrerContinent(bool instantane)
        {
            if (terrain3D == null || camera3D == null) return;
            ilotActif = -1;
            Bounds b = terrain3D.LimitesContinent();
            camera3D.ConfigurerLimites(b, terrain3D.ModeSphere, terrain3D.RayonSphere);
            if (terrain3D.ModePlanete96)
            {
                // Cadre le centre du domaine actif 2×2 sur la face +Z à distance orbitale globale.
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

        private void CadrerIlot(int rang)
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
            LireEtatComplet();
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
            string chemin = Path.Combine(dossierBestiaire, nom);
            File.WriteAllText(chemin, json);
            RafraichirBestiaire();
            AfficherMessage($"Exporté dans bestiaire/{nom}.", false);
        }

        private void ImporterBestiaire(string chemin, int versRang)
        {
            if (archipel == null || !File.Exists(chemin)) return;
            string json = File.ReadAllText(chemin);
            ulong nouvelId = archipel.ImporterCreatureJson(versRang, json, out string err);
            if (nouvelId == 0)
            {
                AfficherMessage("Import refusé : " + err, true);
                return;
            }
            LireEtatComplet();
            Selectionner(versRang, nouvelId, true);
            AfficherMessage($"Importé {Path.GetFileName(chemin)} dans {ilots[versRang].Nom} (#{nouvelId}).", false);
        }

        private void RafraichirBestiaire()
        {
            if (string.IsNullOrEmpty(dossierBestiaire) || !Directory.Exists(dossierBestiaire))
            {
                fichiersBestiaire = Array.Empty<string>();
                return;
            }
            fichiersBestiaire = Directory.GetFiles(dossierBestiaire, "*.json");
            Array.Sort(fichiersBestiaire, StringComparer.OrdinalIgnoreCase);
        }

        private void AfficherMessage(string texte, bool erreur)
        {
            message = texte;
            messageEstErreur = erreur;
        }

        private bool SourisSurInterface(Vector2 posEcranUnity)
        {
            float x = posEcranUnity.x / echelle;
            float y = (Screen.height - posEcranUnity.y) / echelle;
            var p = new Vector2(x, y);
            for (int i = 0; i < zonesInterface.Count; i++)
            {
                if (zonesInterface[i].Contains(p)) return true;
            }
            return false;
        }

        // -------------------------------------------------------------------
        // Interface IMGUI complète (barre haute, îlots / Top 10, inspecteur)
        // -------------------------------------------------------------------

        private void InitialiserStyles()
        {
            if (styleTitre != null) return;
            styleTitre = new GUIStyle(GUI.skin.label) { fontStyle = FontStyle.Bold, fontSize = 13 };
            stylePetit = new GUIStyle(GUI.skin.label) { fontSize = 11 };
            styleInfosDroite = new GUIStyle(GUI.skin.label)
            {
                fontSize = 11,
                alignment = TextAnchor.MiddleRight
            };
            styleEtiquetteBiome = new GUIStyle(GUI.skin.label)
            {
                fontStyle = FontStyle.Bold,
                fontSize = 12,
                alignment = TextAnchor.MiddleCenter,
            };
        }

        private void OnGUI()
        {
            InitialiserStyles();
            echelle = Mathf.Clamp((Screen.height / HauteurDeReference) * tailleInterface, 0.7f, 2.6f);
            float W = Screen.width / echelle;
            float H = Screen.height / echelle;

            Matrix4x4 anc = GUI.matrix;
            GUI.matrix = Matrix4x4.Scale(new Vector3(echelle, echelle, 1f));
            zonesInterface.Clear();

            if (afficherEcranAccueil)
            {
                DessinerEcranAccueil(W, H);
                GUI.matrix = anc;
                return;
            }

            DessinerEtiquettesBiomes3D(W, H);
            DessinerBarreHaut(W);
            DessinerPanneauGauche(H);
            if (detailSelection != null) DessinerInspecteurDroit(W, H);
            else if (granuleSelectionActive || decorSelectionActive) DessinerInspecteurVegetation(W, H);
            else if (modePlanete96 && parcelleSelectionnee96 >= 0) DessinerInspecteurParcelle96(W, H);
            DessinerBarreBas(W, H);

            GUI.matrix = anc;
        }

        private void DessinerEtiquettesBiomes3D(float W, float H)
        {
            if (ilots == null || terrain3D == null || camera3D == null) return;
            if (camera3D.Distance < 140f) return;
            Camera cam = camera3D.CameraUnity;
            for (int i = 0; i < ilots.Length; i++)
            {
                Vector3 posMonde;
                if (terrain3D.ModeSphere)
                {
                    posMonde = terrain3D.PositionCentreIlot3D(i, 28f);
                    Vector3 versCam = (cam.transform.position - posMonde).normalized;
                    if (Vector3.Dot(posMonde.normalized, versCam) < 0.15f) continue;
                }
                else
                {
                    Vector3 orig = terrain3D.OrigineIlot(i);
                    posMonde = new Vector3(
                        orig.x + ilots[i].Stats.Largeur * 0.5f,
                        26f,
                        orig.z + ilots[i].Stats.Hauteur * 0.92f);
                }
                Vector3 ecran = cam.WorldToScreenPoint(posMonde);
                if (ecran.z <= 0f) continue;
                float gx = ecran.x / echelle;
                float gy = (Screen.height - ecran.y) / echelle;
                if (gx < 220f || gx > W - 220f || gy < 46f || gy > H - 40f) continue;
                Rect r = new Rect(gx - 58f, gy - 11f, 116f, 22f);
                DessinInterface.Rectangle(r, new Color(0.06f, 0.08f, 0.12f, 0.72f));
                Color anc = GUI.contentColor;
                GUI.contentColor = new Color(0.95f, 0.97f, 1f, 0.95f);
                GUI.Label(r, ilots[i].Nom.ToUpperInvariant(), styleEtiquetteBiome);
                GUI.contentColor = anc;
            }
        }

        private void DessinerBarreHaut(float W)
        {
            Rect barre = new Rect(8f, 8f, W - 16f, 36f);
            zonesInterface.Add(barre);
            GUI.Box(barre, GUIContent.none);

            float x = barre.x + 8f;
            float y = barre.y + 6f;

            if (GUI.Button(new Rect(x, y, 48f, 24f), "Menu"))
            {
                afficherEcranAccueil = true;
                partieDejaDemarree = true;
            }
            x += 52f;
            if (GUI.Button(new Rect(x, y, 52f, 24f), lecture ? "Pause" : "Jouer")) lecture = !lecture;
            x += 56f;
            if (GUI.Button(new Rect(x, y, 22f, 24f), "-")) indiceVitesse = Mathf.Max(0, indiceVitesse - 1);
            x += 24f;
            GUI.Label(new Rect(x, y + 3f, 34f, 20f), $"×{Vitesses[indiceVitesse]:0.#}", styleTitre);
            x += 34f;
            if (GUI.Button(new Rect(x, y, 22f, 24f), "+")) indiceVitesse = Mathf.Min(Vitesses.Length - 1, indiceVitesse + 1);
            x += 26f;

            bool estContinent2x2 = modeGrandsEspaces && !modeGlobe && !modePlanete96 && !modePalier1;
            if (GUI.Button(new Rect(x, y, 88f, 24f), estContinent2x2 ? "▶ Continent" : "Continent"))
                ChargerMonde(true, TrouverDossierChampions(true, true, true, true, true, false) != null, true, true, true, true, false, false);
            x += 92f;
            if (GUI.Button(new Rect(x, y, 70f, 24f), modeGlobe ? "▶ Globe 6" : "Globe 6"))
                ChargerMonde(true, true, true, true, true, true, true, false);
            x += 74f;
            if (GUI.Button(new Rect(x, y, 82f, 24f), modePlanete96 ? "▶ Planète 96" : "Planète 96"))
                ChargerMonde(true, true, true, true, true, true, false, true);
            x += 86f;
            if (GUI.Button(new Rect(x, y, 82f, 24f), modePalier1 ? "▶ Palier 1" : "★ Palier 1"))
                ChargerChampionPalier1();
            x += 86f;
            if (GUI.Button(new Rect(x, y, 64f, 24f), "Départ 0"))
                ChargerMonde(modeGrandsEspaces, false, modeFloreDelta, modeSocialMeutes, modeAquatique, modeOiseaux, modeGlobe, modePlanete96);
            x += 68f;
            if (GUI.Button(new Rect(x, y, 56f, 24f), "Sauver"))
                SauvegarderPartie();
            x += 60f;

            if (monde3D != null)
            {
                string nomMode = NomModeCouleur(monde3D.modeCouleur);
                if (GUI.Button(new Rect(x, y, 102f, 24f), "Coul: " + nomMode))
                {
                    int nb = Enum.GetValues(typeof(ModeCouleur3D)).Length;
                    monde3D.modeCouleur = (ModeCouleur3D)(((int)monde3D.modeCouleur + 1) % nb);
                    if (!lecture) LireEtatComplet();
                }
                x += 106f;
                monde3D.afficherSaisons = GUI.Toggle(new Rect(x, y + 3f, 64f, 20f), monde3D.afficherSaisons, "Saisons");
                x += 66f;
            }
            if (terrain3D != null)
            {
                terrain3D.AfficherDecors = GUI.Toggle(new Rect(x, y + 3f, 62f, 20f), terrain3D.AfficherDecors, "Décors");
                x += 64f;
            }

            if (GUI.Button(new Rect(x, y, 68f, 24f), ongletGauche == 2 ? "▶ Top 10" : "★ Top 10"))
                ongletGauche = ongletGauche == 2 ? 0 : 2;
            x += 74f;

            if (archipel != null && ilots != null && ilots.Length > 0)
            {
                uint popTot = 0;
                for (int i = 0; i < ilots.Length; i++) popTot += ilots[i].Stats.Population;
                double eTot = archipel.EnergieGlobale();
                double bud = archipel.BudgetGlobal();
                GfStatIlot st0 = ilots[0].Stats;
                string momentJour = LibelleMomentJour(st0.PhaseJour, st0.Lumiere);
                string saison = st0.SaisonFacteur > 1.05f ? $"Été {st0.SaisonFacteur * 100f:0}%"
                    : (st0.SaisonFacteur < 0.95f ? $"Hiver {st0.SaisonFacteur * 100f:0}%" : "Équinoxe");
                string info = $"{momentJour} · {saison}  |  {FormaterTemps(st0.TempsS)}  |  Pop {popTot}  |  E {eTot / 1000.0:0}k  |  {fps:0} FPS";
                GUI.Label(new Rect(x, y + 2f, Mathf.Max(140f, barre.xMax - x - 10f), 20f), info, styleInfosDroite);
            }
        }

        private void DessinerPanneauGauche(float H)
        {
            float w = 232f;
            Rect zone = new Rect(8f, 52f, w, H - 92f);
            zonesInterface.Add(zone);
            GUI.Box(zone, GUIContent.none);

            float x = zone.x + 8f;
            float y = zone.y + 8f;
            float iw = w - 16f;

            float ongW = (iw - 8f) / 3f;
            if (GUI.Button(new Rect(x, y, ongW, 24f), ongletGauche == 0 ? "▶ Biomes" : "Biomes"))
                ongletGauche = 0;
            if (GUI.Button(new Rect(x + ongW + 4f, y, ongW, 24f), ongletGauche == 1 ? "▶ Espèces" : "Espèces"))
                ongletGauche = 1;
            if (GUI.Button(new Rect(x + 2f * (ongW + 4f), y, ongW, 24f), ongletGauche == 2 ? "▶ Top 10" : "★ Top 10"))
                ongletGauche = 2;
            y += 28f;

            if (ongletGauche == 1)
            {
                DessinerOngletEspeces(zone, x, y, iw);
                return;
            }
            if (ongletGauche == 2)
            {
                DessinerOngletTop10(zone, x, y, iw);
                return;
            }

            if (GUI.Button(new Rect(x, y, iw, 24f), ilotActif < 0 ? "▶ Vue planète [0]" : "Vue planète [0]"))
                CadrerContinent(false);
            y += 28f;

            if (modePlanete96 && terrain3D != null && terrain3D.Parcelles96 != null)
            {
                Rect box96 = new Rect(x, y, iw, 88f);
                DessinInterface.Rectangle(box96, new Color(0.08f, 0.14f, 0.20f, 0.88f));
                GUI.Label(new Rect(x + 6f, y + 3f, iw - 12f, 18f), "Planète 96 îlots (4×4×6)", styleTitre);
                GUI.Label(new Rect(x + 6f, y + 21f, iw - 12f, 16f), "4 actifs · 92 verrouillés (0 % CPU)", stylePetit);
                string[] regs = { "Central", "Émer.", "Pacifika", "Dunes", "Arctique", "Antarct." };
                Vector3[] dirs = { Vector3.forward, Vector3.left, Vector3.back, Vector3.right, Vector3.up, Vector3.down };
                float brw = (iw - 16f) / 3f;
                for (int f = 0; f < 6; f++)
                {
                    int col = f % 3;
                    int lig = f / 3;
                    if (GUI.Button(new Rect(x + 4f + col * (brw + 4f), y + 40f + lig * 22f, brw, 20f), regs[f]))
                    {
                        if (camera3D != null)
                            camera3D.CadrerPointSphere(dirs[f] * (terrain3D.RayonSphere + 4f), terrain3D.RayonSphere * 1.45f, 70f, 0f, false);
                    }
                }
                y += 92f;
            }

            string[] sousTitres = modeGlobe
                ? new[] { "Lac", "Rivière", "Atoll", "Oasis", "Pôle N", "Pôle S" }
                : new[] { "Lac", "Rivière", "Monts", "Oasis" };
            float hautCarte = (ilots != null && ilots.Length > 4) ? 58f : 68f;
            if (ilots != null)
            {
                for (int i = 0; i < ilots.Length; i++)
                {
                    EtatIlot3D il = ilots[i];
                    GfStatIlot st = il.Stats;
                    bool pontOuvert = false;
                    for (int k = 0; k < il.NbLiens; k++)
                        if (il.Liens[k].Cyclique != 0 && il.Liens[k].Ouvert != 0) pontOuvert = true;

                    Rect carte = new Rect(x, y, iw, hautCarte);
                    DessinInterface.Rectangle(carte, ilotActif == i
                        ? new Color(0.16f, 0.28f, 0.38f, 0.90f)
                        : new Color(0.10f, 0.12f, 0.16f, 0.80f));

                    string tagGeo = i < sousTitres.Length && modeGrandsEspaces ? $" ({sousTitres[i]})" : "";
                    string entete = $"[{i + 1}] {il.Nom.ToUpperInvariant()}{tagGeo}" + (pontOuvert ? " • PONT" : "");
                    if (GUI.Button(new Rect(x + 4f, y + 3f, iw - 8f, 19f), entete))
                        CadrerIlot(i);

                    string tagEsp = st.ReproductionSexuee != 0 ? $"  Esp:{st.NbEspeces}" : "";
                    string l1 = $"Pop {st.Population} (H:{st.Herbivores} C:{st.Carnivores}){tagEsp}  Mig:{st.MigrantsPresents}";
                    string l2 = $"CTRNN {st.PctRecurrent:0}%  |  Noct {st.VisionNocturneMoy * 100f:0}%  |  Rés {st.Reservoir / 1000f:0.0}k";
                    GUI.Label(new Rect(x + 6f, y + 22f, iw - 12f, 17f), l1, stylePetit);
                    GUI.Label(new Rect(x + 6f, y + 38f, iw - 12f, 17f), l2, stylePetit);
                    y += hautCarte + 4f;
                }
            }

            // Bestiaire (.json).
            y += 4f;
            int cibleImport = ilotActif >= 0 ? ilotActif : 0;
            string nomCible = (ilots != null && cibleImport < ilots.Length) ? ilots[cibleImport].Nom : "savane";
            GUI.Label(new Rect(x, y, iw - 46f, 20f), $"Bestiaire → {nomCible}", styleTitre);
            if (GUI.Button(new Rect(x + iw - 44f, y - 1f, 44f, 20f), "Actu.")) RafraichirBestiaire();
            y += 24f;

            float hautRestante = Mathf.Max(50f, zone.yMax - y - 8f);
            if (fichiersBestiaire.Length == 0)
            {
                GUI.Label(new Rect(x, y, iw, hautRestante),
                    "Aucun fichier dans bestiaire/.\nSélectionnez une créature puis « Exporter ».", stylePetit);
            }
            else
            {
                Rect vue = new Rect(x, y, iw, hautRestante);
                Rect contenu = new Rect(0f, 0f, iw - 18f, fichiersBestiaire.Length * 24f);
                scrollBestiaire = GUI.BeginScrollView(vue, scrollBestiaire, contenu);
                for (int i = 0; i < fichiersBestiaire.Length; i++)
                {
                    string nomFichier = Path.GetFileNameWithoutExtension(fichiersBestiaire[i]);
                    if (GUI.Button(new Rect(0f, i * 24f, contenu.width, 22f), "+ " + nomFichier))
                        ImporterBestiaire(fichiersBestiaire[i], cibleImport);
                }
                GUI.EndScrollView();
            }
        }

        private void DessinerOngletEspeces(Rect zone, float x, float y, float iw)
        {
            if (ilots == null || ilots.Length == 0) return;

            int debutIlot = (ilotActif >= 0 && ilotActif < ilots.Length) ? ilotActif : 0;
            int finIlot = (ilotActif >= 0 && ilotActif < ilots.Length) ? ilotActif + 1 : ilots.Length;
            string portee = (ilotActif >= 0 && ilotActif < ilots.Length)
                ? $"Îlot : {ilots[ilotActif].Nom.ToUpperInvariant()}"
                : "Télémétrie MODES (continent)";

            // Résumé MODES temps réel.
            float sumH_esp = 0f, sumH_nic = 0f, sumComp = 0f;
            uint maxEsp = 0, maxNic = 0, sumPers = 0, maxMorph = 0;
            int nb = finIlot - debutIlot;
            for (int r = debutIlot; r < finIlot; r++)
            {
                GfStatIlot st = ilots[r].Stats;
                sumH_esp += st.EntropieEspeces;
                sumH_nic += st.EntropieNiches;
                sumComp += st.ComplexiteEffective;
                if (st.NbEspeces > maxEsp) maxEsp = st.NbEspeces;
                if (st.NbNiches > maxNic) maxNic = st.NbNiches;
                sumPers += st.LigneesPersistantes;
                if (st.DiversiteMorphologique > maxMorph) maxMorph = st.DiversiteMorphologique;
            }
            Rect boxM = new Rect(x, y, iw, 74f);
            DessinInterface.Rectangle(boxM, new Color(0.08f, 0.13f, 0.18f, 0.88f));
            GUI.Label(new Rect(x + 6f, y + 3f, iw - 12f, 18f), portee, styleTitre);
            GUI.Label(new Rect(x + 6f, y + 21f, iw - 12f, 16f),
                $"Espèces : {maxEsp} (H={sumH_esp / nb:0.00} b)  |  Niches : {maxNic} (H={sumH_nic / nb:0.00})", stylePetit);
            GUI.Label(new Rect(x + 6f, y + 37f, iw - 12f, 16f),
                $"Complexité eff. : {sumComp / nb:0.0}  |  Morphos : {maxMorph}", stylePetit);
            GUI.Label(new Rect(x + 6f, y + 53f, iw - 12f, 16f),
                $"Lignées persistantes (≥5 gén.) : {sumPers}", stylePetit);
            y += 78f;

            // Agrégation des espèces vivantes sans allocation GC (tampons réutilisés, rafraîchis à 4 Hz).
            float maintenant = Time.unscaledTime;
            if (Event.current.type == EventType.Layout
                && (maintenant - tempsDernierRafraichissementEspeces >= 0.25f || ilotActif != dernierIlotActifEspeces))
            {
                indexEspecesUi.Clear();
                listeEspecesUi.Clear();
                for (int r = debutIlot; r < finIlot; r++)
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

            if (listeEspecesUi.Count == 0)
            {
                GUI.Label(new Rect(x, y, iw, 40f), "Aucune espèce répertoriée (mode reproduction sexuée inactif).", stylePetit);
                return;
            }

            GUI.Label(new Rect(x, y, iw, 18f), $"Carnet des espèces ({listeEspecesUi.Count} actives) :", styleTitre);
            y += 20f;

            float hautRestante = Mathf.Max(80f, zone.yMax - y - 8f);
            float hautLigne = 26f;
            Rect vue = new Rect(x, y, iw, hautRestante);
            Rect contenu = new Rect(0f, 0f, iw - 18f, listeEspecesUi.Count * hautLigne);
            scrollEspeces = GUI.BeginScrollView(vue, scrollEspeces, contenu);
            for (int i = 0; i < listeEspecesUi.Count; i++)
            {
                InfoEspeceUi info = listeEspecesUi[i];
                int rIlot = info.RangIlot;
                uint espId = info.EspeceId;
                float ry = i * hautLigne;
                Color pastille = RenduMonde3D.CouleurPourEspece(espId);
                DessinInterface.Rectangle(new Rect(0f, ry + 3f, 6f, hautLigne - 6f), pastille);
                string tagCl = info.Carnivores >= info.Herbivores ? "C" : "H";
                float cabMoy = info.Count > 0 ? info.SommeCables / info.Count : 0f;
                string txt = $"Esp #{espId} ({AbrevIlot(rIlot)}) · {info.Count} {tagCl} · {cabMoy:0.0}c";
                if (GUI.Button(new Rect(8f, ry + 1f, contenu.width - 8f, hautLigne - 3f), txt))
                {
                    Selectionner(rIlot, info.RepId, true);
                    AfficherMessage($"Caméra 3D sur Espèce #{espId} (#{info.RepId}, {ilots[rIlot].Nom}).", false);
                }
            }
            GUI.EndScrollView();
        }

        private void DessinerOngletTop10(Rect zone, float x, float y, float iw)
        {
            GUI.Label(new Rect(x, y + 2f, 34f, 20f), "ID #", stylePetit);
            rechercheIdTexte = GUI.TextField(new Rect(x + 34f, y, iw - 82f, 22f), rechercheIdTexte, 12);
            bool valider = GUI.Button(new Rect(x + iw - 44f, y, 44f, 22f), "Aller");
            if (Event.current.type == EventType.KeyDown && Event.current.keyCode == KeyCode.Return && !string.IsNullOrEmpty(rechercheIdTexte))
                valider = true;
            if (valider) RechercherParId(rechercheIdTexte);
            y += 26f;

            // Filtre biome (4 îlots ou 6 faces du globe).
            int nbBiomes = ilots != null ? ilots.Length : 4;
            int nbBoutons = nbBiomes + 1;
            float bwB = (iw - (nbBoutons - 1) * 2f) / nbBoutons;
            for (int k = 0; k < nbBoutons; k++)
            {
                int cible = k - 1;
                string lbl = cible < 0
                    ? "Tous"
                    : (ilots != null && cible < ilots.Length
                        ? ilots[cible].Nom.Substring(0, Mathf.Min(3, ilots[cible].Nom.Length))
                        : $"I{cible + 1}");
                string txt = filtreIlotChampion == cible ? $"[{lbl}]" : lbl;
                if (GUI.Button(new Rect(x + k * (bwB + 2f), y, bwB, 20f), txt))
                {
                    filtreIlotChampion = cible;
                    tempsDernierTop10 = -10f;
                }
            }
            y += 23f;

            // Filtre type (2 lignes de 3 boutons pour tout lire nettement).
            string[] lblFiltres = { "Tous", "Herb.", "Carn.", "Mig.", "CTRNN", "Noct." };
            float bw3 = (iw - 4f) / 3f;
            for (int k = 0; k < 6; k++)
            {
                int col = k % 3;
                int lig = k / 3;
                bool actif = (int)filtreChampion == k;
                if (GUI.Button(new Rect(x + col * (bw3 + 2f), y + lig * 21f, bw3, 19f), actif ? $"[{lblFiltres[k]}]" : lblFiltres[k]))
                {
                    filtreChampion = (FiltreChampion)k;
                    tempsDernierTop10 = -10f;
                }
            }
            y += 46f;

            GUI.Label(new Rect(x, y, iw - 64f, 18f), "Classer par :", stylePetit);
            if (GUI.Button(new Rect(x + iw - 62f, y - 1f, 62f, 19f), figerTop10 ? "Figé ✓" : "Figer"))
                figerTop10 = !figerTop10;
            y += 21f;

            string[] lblCrit = { "Desc.", "Âge", "Taille", "Gén.", "Cerveau", "Noct." };
            for (int k = 0; k < 6; k++)
            {
                int col = k % 3;
                int lig = k / 3;
                bool actif = (int)critereChampion == k;
                if (GUI.Button(new Rect(x + col * (bw3 + 2f), y + lig * 21f, bw3, 19f), actif ? $"▶ {lblCrit[k]}" : lblCrit[k]))
                {
                    critereChampion = (CritereChampion)k;
                    tempsDernierTop10 = -10f;
                }
            }
            y += 48f;

            if (!figerTop10 && Time.unscaledTime - tempsDernierTop10 >= 0.45f)
            {
                RecalculerTop10();
                tempsDernierTop10 = Time.unscaledTime;
            }

            if (topChampions.Count == 0)
            {
                GUI.Label(new Rect(x, y, iw, 40f), "Aucune créature pour ce filtre.", stylePetit);
                return;
            }

            float hautLigne = Mathf.Clamp((zone.yMax - y - 8f) / 10f, 22f, 34f);
            for (int i = 0; i < topChampions.Count; i++)
            {
                EntreeChampion e = topChampions[i];
                bool estSel = e.RangIlot == ilotSelection && e.Creature.Id == idSelection;
                Rect r = new Rect(x, y + i * hautLigne, iw, hautLigne - 2f);
                Color pastille = e.Creature.Classe == 2 ? new Color(0.92f, 0.28f, 0.24f)
                    : (e.Creature.Classe == 1 ? new Color(0.94f, 0.66f, 0.22f) : new Color(0.26f, 0.84f, 0.48f));
                DessinInterface.Rectangle(new Rect(r.x, r.y + 2f, 4f, r.height - 4f), pastille);
                if (estSel) DessinInterface.Rectangle(r, new Color(0.95f, 0.85f, 0.30f, 0.22f));

                string rec = e.Creature.EstRecurrent != 0 ? "★" : "";
                string noct = e.Creature.VisionNocturne >= 0.45f ? "☾" : "";
                string txt = $"{i + 1}. #{e.Creature.Id}{rec}{noct} ({AbrevIlot(e.RangIlot)}) — {LibelleScoreChampion(in e.Creature)}";
                if (GUI.Button(new Rect(r.x + 6f, r.y, r.width - 6f, r.height), txt))
                {
                    Selectionner(e.RangIlot, e.Creature.Id, true);
                    AfficherMessage($"Caméra 3D sur #{e.Creature.Id} ({ilots[e.RangIlot].Nom}).", false);
                }
            }
        }

        private void RechercherParId(string texte)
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
                case FiltreChampion.Carnivores: return c.Classe == 2;
                case FiltreChampion.Migrants: return c.IlotOrigine != codeIlot;
                case FiltreChampion.Ctrnn: return c.EstRecurrent != 0;
                case FiltreChampion.Nocturnes: return c.VisionNocturne >= 0.35f;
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

        private string LibelleScoreChampion(in GfCreature c)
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

            string titre = $"#{d.id} · {NomClasse(d.classe)} ({d.ilot})";
            GUI.Label(new Rect(x, y, iw - 92f, 22f), titre, styleTitre);
            if (camera3D != null)
            {
                if (GUI.Button(new Rect(x + iw - 90f, y - 2f, 62f, 22f), camera3D.Suivre ? "Suivi ✓" : "Suivre"))
                    camera3D.Suivre = !camera3D.Suivre;
            }
            if (GUI.Button(new Rect(x + iw - 24f, y - 2f, 24f, 22f), "×")) Deselectionner();
            y += 24f;

            string orig = NomOrigine(d.ilot_origine);
            bool native = ilotSelection >= 0 && ilots[ilotSelection].Stats.CodeIlot == d.ilot_origine;
            string lBio = $"Gén. {d.generation} | Âge {d.age_s:0.0}s | r={d.rayon:0.00} | Alt {d.altitude:0.0}m | Desc. {d.descendants}";
            string lOrig = (native ? $"Native ({orig})" : $"Migrante de {orig}")
                + (d.est_recurrent ? "  |  CTRNN actif" : "  |  Réactif")
                + (d.reproduction_sexuee ? $"  |  Espèce #{d.espece_id}" : "");
            GUI.Label(new Rect(x, y, iw, 18f), lBio, stylePetit);
            y += 18f;
            GUI.Label(new Rect(x, y, iw, 18f), lOrig, stylePetit);
            y += 18f;
            if (!string.IsNullOrEmpty(d.morphologie_resume))
            {
                GUI.Label(new Rect(x, y, iw, 18f), d.morphologie_resume, stylePetit);
                y += 18f;
            }
            y += 4f;

            float ratioE = d.energie_max > 0f ? Mathf.Clamp01(d.energie / d.energie_max) : 0f;
            DessinInterface.Barre(new Rect(x, y, iw, 17f), ratioE, new Color(0.25f, 0.55f, 0.95f),
                $"Énergie : {d.energie:0.0} / {d.energie_max:0}");
            y += 20f;
            DessinInterface.Barre(new Rect(x, y, iw, 17f), d.faim, new Color(0.85f, 0.60f, 0.15f),
                $"Faim : {d.faim * 100f:0} %");
            y += 20f;
            DessinInterface.Barre(new Rect(x, y, iw, 17f), d.peur, new Color(0.68f, 0.25f, 0.85f),
                $"Peur : {d.peur * 100f:0} %");
            y += 20f;
            DessinInterface.Barre(new Rect(x, y, iw, 17f), d.fatigue, new Color(0.90f, 0.35f, 0.20f),
                $"Fatigue : {d.fatigue * 100f:0} %");
            y += 20f;
            Rect rEff = new Rect(x, y, iw, 17f);
            DessinInterface.Barre(rEff, d.effort, new Color(0.15f, 0.72f, 0.58f), $"Effort : {d.effort:0.00}");
            float xSeuil = rEff.x + rEff.width * 0.5f;
            DessinInterface.Rectangle(new Rect(xSeuil - 1f, rEff.y, 2f, rEff.height), Color.white);
            GUI.Label(new Rect(xSeuil + 4f, rEff.y - 1f, 68f, 17f), "seuil 0,50", stylePetit);
            y += 20f;
            string etiquetteNoct = d.vision_nocturne >= 0.60f ? "Nocturne" : (d.vision_nocturne >= 0.25f ? "Crépusculaire" : "Diurne");
            DessinInterface.Barre(new Rect(x, y, iw, 17f), d.vision_nocturne, new Color(0.32f, 0.52f, 0.96f),
                $"Vision nocturne : {d.vision_nocturne * 100f:0} % ({etiquetteNoct})");
            y += 20f;

            if (d.flore_actif)
            {
                DessinInterface.Barre(new Rect(x, y, iw, 17f), d.plasticite_delta, new Color(0.92f, 0.62f, 0.18f),
                    $"Plasticité DeltaNet : {d.plasticite_delta * 100f:0} %");
                y += 19f;
                if (d.memoire_delta != null && d.memoire_delta.Length >= 4)
                {
                    string[] nomsEsp = { "Herbe", "Or", "Pourp.", "Cyan" };
                    float cw = (iw - 6f) * 0.25f;
                    for (int e = 0; e < 4; e++)
                    {
                        float v = Mathf.Clamp(d.memoire_delta[e], -1f, 1f);
                        Color colV = v > 0.08f
                            ? new Color(0.22f, 0.78f, 0.36f)
                            : (v < -0.08f ? new Color(0.88f, 0.22f, 0.22f) : new Color(0.38f, 0.40f, 0.45f));
                        string tag = e == d.flore_fruit ? "★" : (e == d.flore_toxique ? "☠" : "");
                        DessinInterface.Barre(new Rect(x + e * (cw + 2f), y, cw, 16f), Mathf.Abs(v), colV,
                            $"{nomsEsp[e]}{tag} {v:+0.0;-0.0;0}");
                    }
                    y += 19f;
                }
            }
            if (d.social_actif)
            {
                string tagCar = d.carapace >= 0.55f ? "Blindée" : (d.carapace >= 0.20f ? "Renforcée" : "Agile");
                DessinInterface.Barre(new Rect(x, y, iw, 17f), d.carapace, new Color(0.62f, 0.56f, 0.42f),
                    $"Carapace : {d.carapace * 100f:0} % ({tagCar})");
                y += 19f;
                Color colCri = d.classe == 2 ? new Color(0.95f, 0.45f, 0.18f) : new Color(0.24f, 0.86f, 0.94f);
                DessinInterface.Barre(new Rect(x, y, iw, 17f), d.cri, colCri,
                    $"Cri / signal : {d.cri * 100f:0} % (biais {d.biais_cri:+0.0;-0.0;0})");
                y += 19f;
            }
            if (d.vie_aquatique)
            {
                string tagAq = d.aquatique > 0.75f ? "Aquatique" : (d.aquatique >= 0.25f ? "Amphibie" : "Terrestre");
                Color colAq = d.aquatique > 0.75f
                    ? new Color(0.14f, 0.64f, 0.96f)
                    : (d.aquatique >= 0.25f ? new Color(0.20f, 0.78f, 0.72f) : new Color(0.56f, 0.46f, 0.30f));
                DessinInterface.Barre(new Rect(x, y, iw, 17f), d.aquatique, colAq,
                    $"Milieu : {d.aquatique * 100f:0} % ({tagAq})");
                y += 19f;
            }
            if (d.vol_actif)
            {
                string tagVol = d.hauteur_vol > 0.4f ? $"En vol +{d.hauteur_vol:0.0}m" : (d.vol >= 0.30f ? "Ailé (posé)" : "Au sol");
                DessinInterface.Barre(new Rect(x, y, iw, 17f), d.vol, new Color(0.54f, 0.78f, 0.98f),
                    $"Vol / Ailes : {d.vol * 100f:0} % ({tagVol})");
                y += 19f;
            }
            if (d.cognition_actif)
            {
                string tagCam = d.camouflage >= 0.55f ? "Mimétique" : (d.camouflage >= 0.20f ? "Discret" : "Visible");
                DessinInterface.Barre(new Rect(x, y, iw, 17f), d.camouflage, new Color(0.42f, 0.58f, 0.44f),
                    $"Camouflage : {d.camouflage * 100f:0} % ({tagCam})");
                y += 19f;
            }
            if (d.ecologie_actif)
            {
                string tagVen = d.venin >= 0.50f ? "Venimeux" : (d.venin >= 0.15f ? "Toxique" : "Inoffensif");
                string tagPois = d.empoisonnement > 0.05f ? $" · Empois. {d.empoisonnement * 100f:0}%" : "";
                DessinInterface.Barre(new Rect(x, y, iw, 17f), d.venin, new Color(0.56f, 0.22f, 0.72f),
                    $"Venin : {d.venin * 100f:0} % ({tagVen}){tagPois}");
                y += 19f;
            }
            y += 3f;

            GUI.Label(new Rect(x, y, iw, 18f), "Transférer vers un autre îlot :", styleTitre);
            y += 20f;
            if (ilots != null)
            {
                float bw = (iw - 8f) / 3f;
                int idxBtn = 0;
                for (int r = 0; r < ilots.Length; r++)
                {
                    if (r == ilotSelection) continue;
                    int col = idxBtn % 3;
                    int lig = idxBtn / 3;
                    if (GUI.Button(new Rect(x + col * (bw + 4f), y + lig * 24f, bw, 22f), "→ " + ilots[r].Nom))
                    {
                        TransfererSelection(r);
                        return;
                    }
                    idxBtn++;
                }
                int nbLignes = Mathf.Max(1, (idxBtn + 2) / 3);
                y += nbLignes * 24f + 2f;
            }
            if (GUI.Button(new Rect(x, y, iw, 23f), "Exporter dans bestiaire/ (.json)"))
                ExporterSelection();
            y += 28f;

            GUI.Label(new Rect(x, y, iw, 18f),
                $"Cerveau ({d.neurones_caches?.Length ?? 0} cachés, {CompterCablesActifs(d)} câbles)", styleTitre);
            y += 20f;
            float hautCerveau = Mathf.Max(100f, zone.yMax - y - 8f);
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

            var visible = new bool[total];
            for (int n = nEntrees; n < total; n++) visible[n] = true;
            if (d.cables != null)
            {
                foreach (DetailCable cb in d.cables)
                    if (cb.actif && cb.source >= 0 && cb.source < nEntrees) visible[cb.source] = true;
            }
            var colEntrees = new List<int>();
            var colCaches = new List<int>();
            var colSorties = new List<int>();
            for (int i = 0; i < nEntrees; i++) if (visible[i]) colEntrees.Add(i);
            for (int i = 0; i < nCaches; i++) colCaches.Add(nEntrees + nSorties + i);
            for (int i = 0; i < nSorties; i++) colSorties.Add(nEntrees + i);

            var pos = new Vector2[total];
            PlacerColonne(colEntrees, zone.x + 56f, zone.y + 14f, zone.yMax - 14f, pos);
            if (colCaches.Count > 10)
            {
                var cachesG = new List<int>((colCaches.Count + 1) / 2);
                var cachesD = new List<int>(colCaches.Count / 2);
                for (int i = 0; i < colCaches.Count; i++)
                {
                    if ((i & 1) == 0) cachesG.Add(colCaches[i]);
                    else cachesD.Add(colCaches[i]);
                }
                PlacerColonne(cachesG, zone.x + zone.width * 0.44f, zone.y + 14f, zone.yMax - 14f, pos);
                PlacerColonne(cachesD, zone.x + zone.width * 0.65f, zone.y + 14f, zone.yMax - 14f, pos);
            }
            else
            {
                PlacerColonne(colCaches, zone.x + zone.width * 0.54f, zone.y + 16f, zone.yMax - 16f, pos);
            }
            PlacerColonne(colSorties, zone.xMax - 42f, zone.y + 24f, zone.yMax - 24f, pos);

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

            for (int k = 0; k < nCaches; k++)
            {
                int idx = nEntrees + nSorties + k;
                DetailNeuroneCache nc = d.neurones_caches[k];
                float h = Mathf.Clamp(nc.etat, -1f, 1f);
                Color c = h >= 0f
                    ? Color.Lerp(new Color(0.25f, 0.28f, 0.34f), new Color(1f, 0.85f, 0.25f), h)
                    : Color.Lerp(new Color(0.25f, 0.28f, 0.34f), new Color(0.25f, 0.65f, 1f), -h);
                DessinInterface.Rond(pos[idx], 6.5f, c);
                string tauLbl = nc.tau > 0f
                    ? (nc.tau >= 10f ? $"{nc.tau:0}s" : (nc.tau >= 1f ? $"{nc.tau:0.0}s" : $"{nc.tau:0.00}s"))
                    : "inst.";
                float dxLbl = (nCaches > 6 && (k % 2 == 1)) ? -42f : 9f;
                GUI.Label(new Rect(pos[idx].x + dxLbl, pos[idx].y - 8f, 40f, 16f), tauLbl, stylePetit);
            }

            string[] nomsSorties = { "Mot G", "Mot D", "Cri", "Niche", "SigA", "SigB" };
            for (int k = 0; k < nSorties; k++)
            {
                int idx = nEntrees + k;
                float v = (d.commandes != null && k < d.commandes.Length) ? Mathf.Clamp01(d.commandes[k]) : 0f;
                Color c = Color.Lerp(new Color(0.22f, 0.25f, 0.30f), new Color(0.20f, 0.90f, 0.85f), v);
                DessinInterface.Rond(pos[idx], 7f, c);
                GUI.Label(new Rect(pos[idx].x + 9f, pos[idx].y - 8f, 36f, 16f), k < nomsSorties.Length ? nomsSorties[k] : $"S{k}", stylePetit);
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
                ? "Clic droit : orbiter 3D · WASD/Flèches ou Clic milieu : déplacer · Molette : zoom · Clic gauche : inspecter · 0–4 : biomes · T : Top 10"
                : message;
            GUI.Label(new Rect(zone.x + 8f, zone.y + 3f, zone.width - 16f, 20f), aide, stylePetit);
            GUI.contentColor = anc;
        }

        private static void PlacerColonne(List<int> indices, float x, float yMin, float yMax, Vector2[] pos)
        {
            int n = indices.Count;
            if (n == 0) return;
            for (int i = 0; i < n; i++)
                pos[indices[i]] = new Vector2(x, Mathf.Lerp(yMin, yMax, n == 1 ? 0.5f : (float)i / (n - 1)));
        }

        private static string LibelleMomentJour(float phase, float lumiere)
        {
            int pct = Mathf.RoundToInt(lumiere * 100f);
            if (phase < 0.12f || phase >= 0.88f) return $"◐ Aube ({pct}%)";
            if (phase < 0.38f) return $"☀ Jour ({pct}%)";
            if (phase < 0.62f) return $"◑ Crépusc. ({pct}%)";
            return $"☾ Nuit ({pct}%)";
        }

        private static string NomModeCouleur(ModeCouleur3D m)
        {
            switch (m)
            {
                case ModeCouleur3D.Energie: return "Énergie";
                case ModeCouleur3D.Peur: return "Peur";
                case ModeCouleur3D.Fatigue: return "Fatigue";
                case ModeCouleur3D.Nocturne: return "Nocturne";
                case ModeCouleur3D.Origine: return "Origine";
                case ModeCouleur3D.Espece: return "Espèce";
                default: return "Régime";
            }
        }

        private string AbrevIlot(int rang)
        {
            if (ilots == null || rang < 0 || rang >= ilots.Length) return "?";
            string n = ilots[rang].Nom;
            return n.Length >= 3 ? n.Substring(0, 3) : n;
        }

        private string NomOrigine(int code)
        {
            if (ilots != null && code >= 1 && code <= ilots.Length) return ilots[code - 1].Nom;
            return $"#{code}";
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
            string c = canal == 0 ? "nr" : (canal == 1 ? "pr" : (canal == 2 ? "dg" : "al"));
            return $"{cote}{oeil / 2 + 1}.{c}";
        }

        private static string NomClasse(int c) => c == 2 ? "Carnivore" : (c == 1 ? "Omnivore" : "Herbivore");

        private static string FormaterTemps(double s)
        {
            int tot = (int)s;
            return $"{tot / 3600:00}:{(tot % 3600) / 60:00}:{tot % 60:00}";
        }

        private void DessinerInspecteurVegetation(float W, float H)
        {
            float w = 310f;
            float h = granuleSelectionActive ? 178f : 158f;
            Rect zone = new Rect(W - w - 8f, 52f, w, h);
            zonesInterface.Add(zone);
            GUI.Box(zone, GUIContent.none);

            float x = zone.x + 10f;
            float y = zone.y + 8f;
            float iw = w - 20f;
            if (granuleSelectionActive && ilotGranuleSelection >= 0 && ilotGranuleSelection < ilots.Length)
            {
                GfGranule g = granuleSelection;
                EtatIlot3D ilot = ilots[ilotGranuleSelection];
                bool estAlgue = ilot.Terrain != null && ilot.Terrain.Actif && g.Altitude < ilot.Terrain.NiveauEau;
                string titre = g.EstCarcasse != 0
                    ? $"Carcasse · {NomEspeceFlore(g.Espece)}"
                    : (estAlgue ? $"Algue · {NomEspeceFlore(g.Espece)}" : NomEspeceFlore(g.Espece));
                GUI.Label(new Rect(x, y, iw - 28f, 22f), titre, styleTitre);
                if (GUI.Button(new Rect(x + iw - 24f, y - 2f, 24f, 22f), "×")) Deselectionner();
                y += 25f;

                string role;
                if (g.EstCarcasse != 0)
                    role = "Restes d'une créature";
                else if (estAlgue)
                    role = "Nourriture aquatique";
                else if (!floreSelectionConnue)
                    role = "Rôle alimentaire indisponible";
                else if (!floreSelectionActive)
                    role = "Nourriture végétale";
                else if (g.Espece == especeFruitSelection)
                    role = "Fruit riche";
                else if (g.Espece == especeToxiqueSelection)
                    role = "Baie toxique";
                else
                    role = "Plante neutre";

                GUI.Label(new Rect(x, y, iw, 18f), $"Îlot / biome : {ilot.Nom}", stylePetit);
                y += 19f;
                GUI.Label(new Rect(x, y, iw, 18f), $"Rôle : {role}", stylePetit);
                y += 19f;
                GUI.Label(new Rect(x, y, iw, 18f), $"Position : {g.X:0.0}, {g.Y:0.0}  ·  Altitude : {g.Altitude:0.0} m", stylePetit);
                y += 19f;
                if (g.EstCarcasse != 0)
                    GUI.Label(new Rect(x, y, iw, 18f), $"Fraîcheur : {g.Fraicheur * 100f:0} %", stylePetit);
            }
            else if (decorSelectionActive && decorSelection.RangIlot >= 0 && decorSelection.RangIlot < ilots.Length)
            {
                InfoVegetation3D v = decorSelection;
                GUI.Label(new Rect(x, y, iw - 28f, 22f), v.Nom, styleTitre);
                if (GUI.Button(new Rect(x + iw - 24f, y - 2f, 24f, 22f), "×")) Deselectionner();
                y += 25f;
                GUI.Label(new Rect(x, y, iw, 18f), $"Îlot : {ilots[v.RangIlot].Nom}  ·  Biome : {v.Biome}", stylePetit);
                y += 19f;
                GUI.Label(new Rect(x, y, iw, 18f), $"Position : {v.X:0.0}, {v.Y:0.0}  ·  Altitude : {v.Altitude:0.0} m", stylePetit);
                y += 19f;
                GUI.Label(new Rect(x, y, iw, 18f), $"Fertilité locale : {v.Fertilite * 100f:0} %", stylePetit);
                y += 19f;
                GUI.Label(new Rect(x, y, iw, 18f), "Végétation décorative du biome", stylePetit);
            }
        }

        private void DessinerInspecteurParcelle96(float W, float H)
        {
            if (terrain3D == null || terrain3D.Parcelles96 == null
                || parcelleSelectionnee96 < 0 || parcelleSelectionnee96 >= terrain3D.Parcelles96.Length)
                return;

            InfoParcelle96 p = terrain3D.Parcelles96[parcelleSelectionnee96];
            float w = 296f;
            float h = 212f;
            Rect zone = new Rect(W - w - 8f, 52f, w, h);
            zonesInterface.Add(zone);
            GUI.Box(zone, GUIContent.none);

            float x = zone.x + 10f;
            float y = zone.y + 8f;
            float iw = w - 20f;

            GUI.Label(new Rect(x, y, iw - 28f, 22f), $"Parcelle #{p.Id + 1} / 96", styleTitre);
            if (GUI.Button(new Rect(x + iw - 24f, y - 2f, 24f, 22f), "×"))
            {
                parcelleSelectionnee96 = -1;
                terrain3D.SelectionnerParcelle96(-1);
                return;
            }
            y += 24f;

            GUI.Label(new Rect(x, y, iw, 18f), $"Région : {p.NomRegion}", stylePetit);
            y += 19f;
            GUI.Label(new Rect(x, y, iw, 18f), $"Biome : {CartePlanete96.NomBiome(p.Biome)}", stylePetit);
            y += 19f;
            GUI.Label(new Rect(x, y, iw, 34f), $"Statut : {p.Statut}", stylePetit);
            y += 36f;

            string cpu = p.RangIlotActif >= 0
                ? $"Simulée localement (îlot #{p.RangIlotActif + 1})"
                : "Non simulée localement (0 % CPU)";
            GUI.Label(new Rect(x, y, iw, 18f), $"Simulation : {cpu}", stylePetit);
            y += 22f;

            if (p.AdjacenteActif)
            {
                GUI.Label(new Rect(x, y, iw, 28f), "Frontière directe avec votre domaine actif : prête pour des migrations joueur ↔ joueur.", stylePetit);
                y += 32f;
            }

            if (GUI.Button(new Rect(x, zone.yMax - 32f, iw, 24f), "Centrer la caméra sur cette parcelle"))
            {
                if (camera3D != null)
                {
                    Vector3 centre = terrain3D.PositionCentreParcelle96(p.Id, 6f);
                    camera3D.CadrerPointSphere(centre, 240f, 38f, 0f, false);
                }
            }
        }

        private void DessinerEcranAccueil(float W, float H)
        {
            if (styleGrandTitre == null)
            {
                styleGrandTitre = new GUIStyle(GUI.skin.label)
                {
                    fontSize = 30,
                    fontStyle = FontStyle.Bold,
                    alignment = TextAnchor.MiddleCenter,
                };
                styleGrandTitre.normal.textColor = new Color(0.88f, 0.96f, 1.0f);
                styleSousTitre = new GUIStyle(GUI.skin.label)
                {
                    fontSize = 13,
                    alignment = TextAnchor.MiddleCenter,
                };
                styleSousTitre.normal.textColor = new Color(0.68f, 0.80f, 0.90f);
            }

            // Voile sombre léger laissant voir la planète 3D vivante derrière.
            Rect tout = new Rect(0f, 0f, W, H);
            zonesInterface.Add(tout);
            DessinInterface.Rectangle(tout, new Color(0.03f, 0.05f, 0.09f, 0.56f));

            float cw = 430f;
            float ch = metaSauvegarde != null ? 470f : 426f;
            if (partieDejaDemarree) ch += 38f;
            Rect carte = new Rect((W - cw) * 0.5f, (H - ch) * 0.5f, cw, ch);
            DessinInterface.Rectangle(carte, new Color(0.06f, 0.09f, 0.14f, 0.93f));
            GUI.Box(carte, GUIContent.none);

            float x = carte.x + 24f;
            float y = carte.y + 18f;
            float iw = cw - 48f;

            GUI.Label(new Rect(x, y, iw, 38f), "GENOFAUNA", styleGrandTitre);
            y += 38f;
            GUI.Label(new Rect(x, y, iw, 22f), "Écosystème évolutif 3D — Terre · Eau · Air", styleSousTitre);
            y += 34f;

            if (partieDejaDemarree)
            {
                if (GUI.Button(new Rect(x, y, iw, 32f), "▶ Retourner à la simulation en cours"))
                    afficherEcranAccueil = false;
                y += 38f;
            }

            if (metaSauvegarde != null)
            {
                string lblSave = $"Reprendre la sauvegarde ({LibelleModeSauvegarde(metaSauvegarde.mode)} · {metaSauvegarde.date} · {metaSauvegarde.population} créa.)";
                if (GUI.Button(new Rect(x, y, iw, 36f), lblSave))
                    ChargerSauvegarde();
                y += 44f;
            }

            if (GUI.Button(new Rect(x, y, iw, 34f), "★ Champion Palier 1 (14e Stéréo — CIC 1,01 b · Survie ×5,9)"))
            {
                ChargerChampionPalier1();
                afficherEcranAccueil = false;
                partieDejaDemarree = true;
            }
            y += 40f;

            if (GUI.Button(new Rect(x, y, iw, 34f), "Planète 96 îlots (Recommandé — 4 actifs + 92 parcelles)"))
            {
                if (!modePlanete96 || partieDejaDemarree)
                    ChargerMonde(true, true, true, true, true, true, false, true);
                afficherEcranAccueil = false;
                partieDejaDemarree = true;
            }
            y += 40f;

            if (GUI.Button(new Rect(x, y, iw, 32f), "Globe 6 faces (Cubed Sphere complet Terre + Eau + Air)"))
            {
                ChargerMonde(true, true, true, true, true, true, true, false);
                afficherEcranAccueil = false;
                partieDejaDemarree = true;
            }
            y += 38f;

            if (GUI.Button(new Rect(x, y, iw, 32f), "Continent 2×2 (Diorama plat 4 biomes)"))
            {
                ChargerMonde(true, TrouverDossierChampions(true, true, true, true, true, false) != null, true, true, true, true, false, false);
                afficherEcranAccueil = false;
                partieDejaDemarree = true;
            }
            y += 44f;

            DessinInterface.Rectangle(new Rect(x, y, iw, 74f), new Color(0.10f, 0.14f, 0.20f, 0.85f));
            GUI.Label(new Rect(x + 8f, y + 6f, iw - 16f, 64f),
                "Commandes :\n"
                + "• Clic gauche : inspecter une créature, plante ou parcelle\n"
                + "• Clic droit : pivoter  ·  Molette : zoomer  ·  Espace : pause\n"
                + "• Échap : menu  ·  Touches 0–6 : cadrer planète / biomes",
                stylePetit);
            y += 82f;

            if (GUI.Button(new Rect(x, y, iw, 28f), Application.isEditor ? "Fermer le menu" : "Quitter Genofauna"))
            {
                if (Application.isEditor)
                {
                    afficherEcranAccueil = false;
                    partieDejaDemarree = true;
                }
                else
                {
                    Application.Quit();
                }
            }
        }
    }
}
