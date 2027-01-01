// Client HTTP/HTTPS live vers la Grande Grille Citoyenne (Étape 16) +
// gestionnaire intégré du worker léger `genofauna-lab contribuer`.
//
// Consomme l'API publique v2 du relais (`GET /api/tableau-de-bord`,
// `GET /api/records/<id>/genome.json`) via `UnityWebRequest` (non bloquant)
// et fournit un instantané de référence hors-ligne (Palier 1 : 1 439 IG) si
// aucun relais n'est joignable.

using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using UnityEngine;
using UnityEngine.Networking;

namespace Genofauna.Planete3D
{
    [Serializable]
    public class RadarSixAxesGrille
    {
        public float eco;
        public float adapt;
        public float comm;
        public float soc;
        public float outil;
        public float cult;
    }

    [Serializable]
    public class EntreeHallOfFameGrille
    {
        public ulong id;
        public string pseudo;
        public string noeud_id;
        public int parcelle_id;
        public ulong horodatage_unix_s;
        public uint generation;
        public double temps_simule_s;
        public uint ig_total;
        public int palier_atteint;
        public string nom_palier;
        public string empreinte_genome;
        public RadarSixAxesGrille radar;
        public float cic_bits;
        public double ratio_survie;
        public int cables_actifs;
        public int neurones_caches;
        public string statut_verif;
    }

    [Serializable]
    public class EtatParcelleGrille
    {
        public int id;
        public string biome;
        public string noeud_id;
        public string pseudo;
        public ulong dernier_contact_s;
    }

    [Serializable]
    public class BilanNoeudGrille
    {
        public string noeud_id;
        public double temps_s;
        public ulong population;
        public int nb_ilots;
        public float especes_moy;
        public float complexite_moy;
        public ulong bedau_tot;
        public ulong bedau_nouv_cumul;
        public ulong migrants_envoyes;
        public ulong migrants_recus;
        public ulong migrants_refuses;
        public bool energie_exacte;
        public ulong horodatage_unix_s;
    }

    [Serializable]
    public class TableauDeBordGrille
    {
        public uint version_protocole;
        public string version_moteur;
        public string profil_grille;
        public bool mode_public;
        public uint record_ig_mondial;
        public int palier_mondial;
        public string nom_palier_mondial;
        public RadarSixAxesGrille radar_champion;
        public int noeuds_actifs;
        public int parcelles_actives;
        public int parcelles_totales;
        public int migrants_en_file;
        public ulong echanges_totaux;
        public double heures_simulees_totales;
        public ulong bedau_innovations_totales;
        public ulong records_verifies;
        public ulong records_rejetes;
        public EntreeHallOfFameGrille[] hall_of_fame;
        public EtatParcelleGrille[] parcelles;
        public BilanNoeudGrille[] noeuds;
    }

    [Serializable]
    public class IdentiteWorkerLocale
    {
        public string pseudo;
        public string noeud_id;
        public int parcelle_id;
        public string biome;
        public ulong sessions_terminees;
    }

    /// <summary>
    /// Client non bloquant de la Grande Grille Citoyenne + pilote du worker
    /// local `genofauna-lab contribuer`.
    /// </summary>
    public sealed class ClientGrille3D : MonoBehaviour
    {
        public string UrlRelais { get; private set; } = ReglagesGraphiques3D.UrlRelaisParDefaut;
        public bool EnLigne { get; private set; }
        public bool RequeteEnCours { get; private set; }
        public string DernierStatut { get; private set; } = "Mode hors-ligne (référence Palier 1)";
        public TableauDeBordGrille Etat { get; private set; }

        // État du worker local `contribuer`.
        public bool WorkerActif => processusWorker != null && !processusWorker.HasExited;
        public string StatutWorker { get; private set; } = "Inactif";
        private readonly Queue<string> journalWorker = new Queue<string>(24);
        private readonly object verrouJournal = new object();
        private Process processusWorker;
        private string racineDepot = "";

        public event Action<TableauDeBordGrille, bool> SurMiseAJour;

        private float prochainSondage;
        private const float IntervalleSondageS = 10f;

        private void Awake()
        {
            Etat = CreerSnapshotReference();
        }

        private void OnDestroy()
        {
            ArreterWorker();
        }

        private void OnApplicationQuit()
        {
            ArreterWorker();
        }

        public void Configurer(string urlRelais, string racine)
        {
            UrlRelais = NettoyerUrl(urlRelais);
            racineDepot = racine ?? "";
            RafraichirMaintenant();
        }

        public static string NettoyerUrl(string url)
        {
            string u = (url ?? "").Trim().TrimEnd('/');
            if (string.IsNullOrEmpty(u)) return "http://127.0.0.1:7878";
            if (!u.StartsWith("http://", StringComparison.OrdinalIgnoreCase)
                && !u.StartsWith("https://", StringComparison.OrdinalIgnoreCase))
            {
                u = "https://" + u;
            }
            return u;
        }

        public static TableauDeBordGrille ParserTableauDeBord(string json)
        {
            if (string.IsNullOrWhiteSpace(json)) return null;
            try
            {
                TableauDeBordGrille tb = JsonUtility.FromJson<TableauDeBordGrille>(json);
                if (tb == null || tb.parcelles_totales <= 0) return null;
                if (tb.radar_champion == null) tb.radar_champion = new RadarSixAxesGrille();
                if (tb.hall_of_fame == null) tb.hall_of_fame = Array.Empty<EntreeHallOfFameGrille>();
                if (tb.parcelles == null) tb.parcelles = Array.Empty<EtatParcelleGrille>();
                if (tb.noeuds == null) tb.noeuds = Array.Empty<BilanNoeudGrille>();
                return tb;
            }
            catch
            {
                return null;
            }
        }

        /// <summary>
        /// Instantané officiel de référence (Palier 4 quadruple-badge 4/4 à 4 407 IG) affiché
        /// lorsqu'aucun relais distant n'est connecté.
        /// </summary>
        public static TableauDeBordGrille CreerSnapshotReference()
        {
            return new TableauDeBordGrille
            {
                version_protocole = 2,
                version_moteur = "0.19.0",
                mode_public = false,
                record_ig_mondial = 4407,
                palier_mondial = 4,
                nom_palier_mondial = "Palier 4 — Coopération quadruple-badge (4/4)",
                radar_champion = new RadarSixAxesGrille
                {
                    eco = 81.9f,
                    adapt = 75.1f,
                    comm = 86.9f,
                    soc = 96.3f,
                    outil = 96.6f,
                    cult = 97.2f,
                },
                noeuds_actifs = 0,
                parcelles_actives = 0,
                parcelles_totales = 96,
                migrants_en_file = 0,
                echanges_totaux = 109763,
                heures_simulees_totales = 22880.4,
                bedau_innovations_totales = 1387840,
                records_verifies = 5,
                records_rejetes = 0,
                hall_of_fame = new[]
                {
                    new EntreeHallOfFameGrille
                    {
                        id = 999006,
                        pseudo = "Genofauna-V2 (4/4 P1b+P2+P3+P4a · 4 407 IG)",
                        noeud_id = "unif19q-aride",
                        parcelle_id = 0,
                        generation = 0,
                        temps_simule_s = 0.0,
                        ig_total = 4407,
                        palier_atteint = 4,
                        nom_palier = "Palier 4 — Coopération quadruple-badge (4/4)",
                        empreinte_genome = "champion-palier4-19q",
                        radar = new RadarSixAxesGrille { eco = 81.9f, adapt = 75.1f, comm = 86.9f, soc = 96.3f, outil = 96.6f, cult = 97.2f },
                        cic_bits = 0.416f,
                        ratio_survie = 2.98,
                        cables_actifs = 174,
                        neurones_caches = 31,
                        statut_verif = "reference_p4_quadruple",
                    },
                    new EntreeHallOfFameGrille
                    {
                        id = 999007,
                        pseudo = "Genofauna-V2 (Final 4/4 · 0 % tués · 4 396 IG)",
                        noeud_id = "unif19r-aride-final",
                        parcelle_id = 1,
                        generation = 0,
                        temps_simule_s = 0.0,
                        ig_total = 4396,
                        palier_atteint = 4,
                        nom_palier = "Palier 4 — Final 4/4 (0 % tués, P4a Duo 100 %)",
                        empreinte_genome = "champion-palier4-final-19r",
                        radar = new RadarSixAxesGrille { eco = 79.0f, adapt = 75.0f, comm = 91.0f, soc = 96.0f, outil = 92.0f, cult = 96.0f },
                        cic_bits = 0.707f,
                        ratio_survie = 2.58,
                        cables_actifs = 163,
                        neurones_caches = 29,
                        statut_verif = "reference_p4_final",
                    },
                    new EntreeHallOfFameGrille
                    {
                        id = 999008,
                        pseudo = "Genofauna-V2 (Final 4/4 · P3 100/100 · 4 387 IG)",
                        noeud_id = "unif19r-aride-final",
                        parcelle_id = 2,
                        generation = 0,
                        temps_simule_s = 0.0,
                        ig_total = 4387,
                        palier_atteint = 4,
                        nom_palier = "Palier 4 — P1b + P2 93 + P3 100/100 + P4a Duo 90 %",
                        empreinte_genome = "champion-palier4-p3-100-19r",
                        radar = new RadarSixAxesGrille { eco = 78.1f, adapt = 74.1f, comm = 95.8f, soc = 95.6f, outil = 100.0f, cult = 96.7f },
                        cic_bits = 0.946f,
                        ratio_survie = 2.35,
                        cables_actifs = 149,
                        neurones_caches = 27,
                        statut_verif = "reference_p4_p3_100",
                    },
                    new EntreeHallOfFameGrille
                    {
                        id = 999009,
                        pseudo = "Genofauna-V2 (POET 4/4 · 138 cab · 4 377 IG)",
                        noeud_id = "unif19r-poet-foret",
                        parcelle_id = 3,
                        generation = 0,
                        temps_simule_s = 0.0,
                        ig_total = 4377,
                        palier_atteint = 4,
                        nom_palier = "Palier 4 — POET compact 138 câbles",
                        empreinte_genome = "champion-palier4-poet-19r",
                        radar = new RadarSixAxesGrille { eco = 78.0f, adapt = 74.0f, comm = 96.0f, soc = 95.0f, outil = 98.0f, cult = 96.0f },
                        cic_bits = 0.974f,
                        ratio_survie = 2.40,
                        cables_actifs = 138,
                        neurones_caches = 24,
                        statut_verif = "reference_p4_poet",
                    },
                    new EntreeHallOfFameGrille
                    {
                        id = 0,
                        pseudo = "Genofauna-Ref (P1a Cumul. · 1 447 IG)",
                        noeud_id = "mega-run-14e",
                        parcelle_id = 0,
                        generation = 142,
                        temps_simule_s = 2306520.0,
                        ig_total = 1447,
                        palier_atteint = 1,
                        nom_palier = "Palier 1 — Communication causale",
                        empreinte_genome = "champion-palier1-14e",
                        radar = new RadarSixAxesGrille { eco = 98.5f, adapt = 72.0f, comm = 86.2f, soc = 18.0f, outil = 24.0f, cult = 58.0f },
                        cic_bits = 1.052f,
                        ratio_survie = 5.96,
                        cables_actifs = 100,
                        neurones_caches = 24,
                        statut_verif = "reference_locale",
                    }
                },
                parcelles = Array.Empty<EtatParcelleGrille>(),
                noeuds = Array.Empty<BilanNoeudGrille>(),
            };
        }

        private void Update()
        {
            if (!RequeteEnCours && Time.unscaledTime >= prochainSondage)
            {
                prochainSondage = Time.unscaledTime + IntervalleSondageS;
                StartCoroutine(SonderTableauDeBord());
            }

            if (processusWorker != null && processusWorker.HasExited)
            {
                int code = processusWorker.ExitCode;
                processusWorker.Dispose();
                processusWorker = null;
                StatutWorker = code == 0 ? "Session terminée proprement" : $"Arrêté (code {code})";
                AjouterLigneJournal(StatutWorker);
            }
        }

        public void RafraichirMaintenant()
        {
            if (RequeteEnCours) return;
            prochainSondage = Time.unscaledTime + IntervalleSondageS;
            if (isActiveAndEnabled)
                StartCoroutine(SonderTableauDeBord());
        }

        private IEnumerator SonderTableauDeBord()
        {
            RequeteEnCours = true;
            string endpoint = UrlRelais + "/api/tableau-de-bord";
            using (UnityWebRequest req = UnityWebRequest.Get(endpoint))
            {
                req.timeout = 4;
                yield return req.SendWebRequest();

                if (req.result == UnityWebRequest.Result.Success)
                {
                    TableauDeBordGrille parsed = ParserTableauDeBord(req.downloadHandler.text);
                    if (parsed != null)
                    {
                        Etat = parsed;
                        EnLigne = true;
                        DernierStatut = $"En ligne · {UrlRelais} ({parsed.noeuds_actifs} nœuds · {parsed.parcelles_actives}/96 parcelles)";
                    }
                    else
                    {
                        EnLigne = false;
                        DernierStatut = "Réponse relais invalide (référence locale affichée)";
                    }
                }
                else
                {
                    EnLigne = false;
                    DernierStatut = $"Hors-ligne ({UrlRelais}) — référence Palier 4 (4 407 IG) affichée";
                }
            }
            RequeteEnCours = false;
            SurMiseAJour?.Invoke(Etat, EnLigne);
        }

        /// <summary>
        /// Télécharge le génome JSON d'un record du Hall of Fame (ou lit un champion
        /// local de référence : `0` = P1 14e, `999002..999009` = champions V2)
        /// et invoque le rappel.
        /// </summary>
        public void TelechargerGenomeRecord(ulong recordId, Action<string, string> surTermine)
        {
            string fichierLocal = recordId switch
            {
                0 => "champion-palier1-14e.json",
                999002 => "champion-social-palier2-19c.json",
                999003 => "champion-outils-palier3-18ab.json",
                999004 => "champion-coop-palier4-18v2.json",
                999005 => "champion-palier3-cumul-19e.json",
                999006 => "champion-palier4-19q.json",
                999007 => "champion-palier4-final-19r.json",
                999008 => "champion-palier4-p3-100-19r.json",
                999009 => "champion-palier4-poet-19r.json",
                _ => null,
            };
            if (fichierLocal != null)
            {
                string local = Path.Combine(racineDepot, "genomes", fichierLocal);
                if (File.Exists(local))
                    surTermine?.Invoke(File.ReadAllText(local), null);
                else
                    surTermine?.Invoke(null, $"Fichier {fichierLocal} introuvable.");
                return;
            }
            StartCoroutine(TelechargerGenomeCoroutine(recordId, surTermine));
        }

        private IEnumerator TelechargerGenomeCoroutine(ulong recordId, Action<string, string> surTermine)
        {
            string url = $"{UrlRelais}/api/records/{recordId}/genome.json";
            using (UnityWebRequest req = UnityWebRequest.Get(url))
            {
                req.timeout = 6;
                yield return req.SendWebRequest();
                if (req.result == UnityWebRequest.Result.Success && !string.IsNullOrWhiteSpace(req.downloadHandler.text))
                    surTermine?.Invoke(req.downloadHandler.text, null);
                else
                    surTermine?.Invoke(null, $"Téléchargement impossible ({req.error})");
            }
        }

        public EtatParcelleGrille TrouverParcelleLive(int idParcelle)
        {
            if (Etat == null || Etat.parcelles == null || idParcelle < 0 || idParcelle >= Etat.parcelles.Length)
                return null;
            return Etat.parcelles[idParcelle];
        }

        // -------------------------------------------------------------------
        // Mode intégré « Contribuer à la Grille » (`genofauna-lab contribuer`)
        // -------------------------------------------------------------------

        /// <summary>Dossier persistant où le worker stocke `identite.json` et `simulation/`.</summary>
        public string DossierWorker => Path.Combine(
            Application.isEditor ? Path.Combine(racineDepot, "target", "worker-unity") : Path.Combine(Application.persistentDataPath, "worker-grille"));

        /// <summary>Dossier des populations évoluées par le worker local (`<ilot>/population-final.json`).</summary>
        public string DossierSimulationWorker => Path.Combine(DossierWorker, "simulation");

        /// <summary>Indique si le worker local a déjà produit au moins un instantané observable en 3D.</summary>
        public bool AvoirPopulationWorker()
        {
            string dir = DossierSimulationWorker;
            return File.Exists(Path.Combine(dir, "savane", "population-final.json"))
                || File.Exists(Path.Combine(dir, "foret", "population-final.json"));
        }

        /// <summary>Lit l'identité locale attribuée par le relais (`identite.json`), si présente.</summary>
        public IdentiteWorkerLocale LireIdentiteWorker()
        {
            string chemin = Path.Combine(DossierWorker, "identite.json");
            if (!File.Exists(chemin)) return null;
            try { return JsonUtility.FromJson<IdentiteWorkerLocale>(File.ReadAllText(chemin)); }
            catch { return null; }
        }

        public string TrouverExecutableWorker()
        {
            string nomBin = Application.platform == RuntimePlatform.WindowsPlayer || Application.platform == RuntimePlatform.WindowsEditor
                ? "genofauna-lab.exe"
                : "genofauna-lab";
            string[] candidats =
            {
                Path.Combine(Path.GetFullPath(Path.Combine(Application.dataPath, "..")), nomBin),
                Path.Combine(racineDepot, nomBin),
                Path.Combine(racineDepot, "target", "release", nomBin),
                Path.Combine(racineDepot, "target", "debug", nomBin),
            };
            foreach (string c in candidats)
            {
                if (!string.IsNullOrEmpty(c) && File.Exists(c)) return c;
            }
            return null;
        }

        public bool DemarrerWorker(string pseudo, int cpuPct, string horaires, out string erreur)
        {
            erreur = null;
            if (WorkerActif)
            {
                erreur = "Le worker est déjà en cours d'exécution.";
                return false;
            }
            string exe = TrouverExecutableWorker();
            if (string.IsNullOrEmpty(exe))
            {
                erreur = "Exécutable genofauna-lab introuvable (compilez ou utilisez le paquet complet).";
                StatutWorker = "Binaire absent";
                return false;
            }

            string pseudoPropre = string.IsNullOrWhiteSpace(pseudo) ? "Explorateur" : pseudo.Trim();
            int cpu = Mathf.Clamp(cpuPct, 10, 100);
            string dossierData = DossierWorker;
            Directory.CreateDirectory(dossierData);

            // Sessions de 300 s simulées (~15–30 s réelles) afin d'écrire rapidement un
            // instantané observable en 3D (« Observer ma parcelle de la Grille ») et d'enchaîner.
            // Profil Substrat V2 Pur + espacement 1 h des `POST /soumettre-record` (anti-auto-DoS).
            string args = $"contribuer --relais \"{UrlRelais}\" --pseudo \"{pseudoPropre}\" --config \"config/etape19f-unification-p4.toml\" --cpu {cpu} --dossier \"{dossierData}\" --sessions 9999 --duree 300 --intervalle-record-s 3600";
            if (!string.IsNullOrWhiteSpace(horaires))
            {
                args += $" --horaires \"{horaires.Trim()}\"";
            }

            try
            {
                var psi = new ProcessStartInfo
                {
                    FileName = exe,
                    Arguments = args,
                    WorkingDirectory = Directory.Exists(racineDepot) ? racineDepot : Path.GetDirectoryName(exe),
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true,
                };
                processusWorker = new Process { StartInfo = psi, EnableRaisingEvents = true };
                processusWorker.OutputDataReceived += (_, e) => { if (!string.IsNullOrEmpty(e.Data)) AjouterLigneJournal(e.Data); };
                processusWorker.ErrorDataReceived += (_, e) => { if (!string.IsNullOrEmpty(e.Data)) AjouterLigneJournal("[err] " + e.Data); };
                processusWorker.Start();
                processusWorker.BeginOutputReadLine();
                processusWorker.BeginErrorReadLine();
                StatutWorker = $"Actif · {pseudoPropre} ({cpu}% CPU)";
                AjouterLigneJournal($"Worker démarré → {UrlRelais} ({cpu}% CPU)");
                return true;
            }
            catch (Exception ex)
            {
                erreur = ex.Message;
                StatutWorker = "Échec démarrage";
                return false;
            }
        }

        public void ArreterWorker()
        {
            if (processusWorker == null) return;
            try
            {
                if (!processusWorker.HasExited)
                {
                    processusWorker.Kill();
                    processusWorker.WaitForExit(1500);
                }
            }
            catch { }
            finally
            {
                processusWorker.Dispose();
                processusWorker = null;
                StatutWorker = "Arrêté par l'utilisateur";
                AjouterLigneJournal("Worker arrêté.");
            }
        }

        private void AjouterLigneJournal(string ligne)
        {
            lock (verrouJournal)
            {
                if (journalWorker.Count >= 18) journalWorker.Dequeue();
                journalWorker.Enqueue(ligne);
            }
        }

        public string LireJournalWorker()
        {
            lock (verrouJournal)
            {
                return journalWorker.Count == 0 ? "Aucun événement worker." : string.Join("\n", journalWorker);
            }
        }
    }
}
