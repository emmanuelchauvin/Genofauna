// Liaison C# temps réel vers la bibliothèque native genofauna_ffi pour le
// continent 2 × 2 (`Archipel`, étape 8a).
//
// Les structures `[StructLayout(LayoutKind.Sequential)]` correspondent octet
// par octet aux types `#[repr(C)]` de `crates/genofauna-ffi/src/archipel_ffi.rs`
// (référence : `crates/genofauna-ffi/include/genofauna.h`).
// Unity ne réimplémente aucune règle du monde : il pilote et affiche le cœur Rust.

using System;
using System.Runtime.InteropServices;
using System.Text;
using UnityEngine;

namespace Genofauna.Continent
{
    [StructLayout(LayoutKind.Sequential)]
    public struct GfStatIlot
    {
        public float Largeur;
        public float Hauteur;
        public float RayonGranule;
        public float CoutFroidNord;
        public float PeriodeSaisonNourriture;
        public float GradientNordSud;
        public double TempsS;
        public ulong Pas;
        public uint Population;
        public uint Herbivores;
        public uint Omnivores;
        public uint Carnivores;
        public uint MigrantsPresents;
        public uint EnAttenteFile;
        public uint NbGranules;
        public ushort CodeIlot;
        public ushort _pad;
        public ulong MigrationsSortantes;
        public ulong MigrationsEntrantes;
        public float EnergieIlot;
        public float Reservoir;
        public float BudgetNominal;
        public float FaimMoy;
        public float PeurMoy;
        public float FatigueMoy;
        public float PctRecurrent;
        public float Lumiere;
        public float PhaseJour;
        public float SaisonFacteur;
        public float VisionNocturneMoy;
        public float PlasticiteDeltaMoy;
        public float CarapaceMoy;
        public float CriMoy;
        public float AquatiqueMoy;
        public float VolMoy;
        public uint NbEspeces;
        public byte ReproductionSexuee;
        public byte _padRepro0;
        public byte _padRepro1;
        public byte _padRepro2;
        public float CamouflageMoy;
        public float VeninMoy;
        public float EntropieEspeces;
        public uint NbNiches;
        public float EntropieNiches;
        public uint LigneesPersistantes;
        public float ComplexiteEffective;
        public uint DiversiteMorphologique;
        public uint NbNids;
        public float SignalAMoy;
        public float SignalBMoy;
        public float HebbMoy;
        public uint NbPorteursNiche;
        public float SolFertiliteMoy;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct GfLienFrontiere
    {
        /// <summary>0 = Nord, 1 = Sud, 2 = Est, 3 = Ouest.</summary>
        public byte BordDepart;
        /// <summary>1 si passage cyclique (pont/col), 0 si bord ouvert.</summary>
        public byte Cyclique;
        /// <summary>1 si ouvert à l'instant courant, 0 si fermé.</summary>
        public byte Ouvert;
        public byte _pad;
        public uint VersIlot;
        public float TMin;
        public float TMax;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct GfCreature
    {
        public ulong Id;
        public ulong Fondateur;
        public ulong AgePas;
        public uint Generation;
        public uint Descendants;
        public float X;
        public float Y;
        public float Orientation;
        public float Rayon;
        public float RayonAdulte;
        public float Energie;
        public float EnergieMax;
        public float Regime;
        public float Machoire;
        public float Faim;
        public float Peur;
        public float Fatigue;
        public float Effort;
        /// <summary>0 = herbivore, 1 = omnivore, 2 = carnivore.</summary>
        public byte Classe;
        public byte EnCroissance;
        public byte EstRecurrent;
        public byte NbYeux;
        public ushort IlotOrigine;
        public ushort NbCablesActifs;
        public float Altitude;
        public float VisionNocturne;
        public float Vitesse;
        public float VitesseAngulaire;
        public float ForceMoteur;
        public float PorteeOeil;
        public float PlasticiteDelta;
        public float Carapace;
        public float Cri;
        public float Aquatique;
        public float AngleOeilPrincipal;
        public byte PairesPattes;
        public byte TypeBouche;
        public byte Motif;
        public byte _padMorph;
        public float Elancement;
        public float LongueurCou;
        public float LongueurQueue;
        public float Segmentation;
        public float Teinte;
        public float Vol;
        public float HauteurVol;
        public uint EspeceId;
        public float Camouflage;
        public float Venin;
        public float Empoisonnement;
        public float EnergieTransportee;
        public float AbriNid;
        public float ActionNiche;
        public float PlasticiteHebb;
        public byte EspeceTransportee;
        public byte _padNiche0;
        public byte _padNiche1;
        public byte _padNiche2;
        public float SignalA;
        public float SignalB;
        public float EcouteA;
        public float EcouteB;
        public float Neuromodulateur;
        public byte GraineTransportee;
        public byte _padEtape16_0;
        public byte _padEtape16_1;
        public byte _padEtape16_2;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct GfGranule
    {
        public float X;
        public float Y;
        public float Altitude;
        public float Fraicheur;
        public byte EstCarcasse;
        public byte Espece;
        public byte _pad0;
        public byte _pad1;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct GfEssaim
    {
        public float X;
        public float Y;
        public float Altitude;
        public byte EstPlancton;
        public byte _pad0;
        public byte _pad1;
        public byte _pad2;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct GfNid
    {
        public float X;
        public float Y;
        public float Altitude;
        public float Rayon;
        public float Integrite;
        public uint EspeceId;
        public uint DepotsCaches;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct GfObjetPhysique
    {
        public ulong Id;
        public ulong PorteurId;
        public ulong LieAId;
        public float X;
        public float Y;
        public float Altitude;
        public float Rayon;
        public float Masse;
        public float Durete;
        public float Integrite;
        public float EnergieInterne;
        public float EnergieLiaison;
        public byte Genre; // 0 = V2.3 ObjetPhysique, 1 = V1 pierre, 2 = V1 coque
        public byte Ancre;
        public byte Bloquant;
        public byte _pad;
    }

    /// <summary>Carte d'altitude 3D et de fertilité d'un îlot, lue une fois depuis le cœur Rust.</summary>
    public sealed class TerrainIlot
    {
        public int Resolution;
        public float NiveauEau;
        public float HauteurMax;
        public float[] Hauteurs;
        public float[] Fertilites;
        public bool Actif => Resolution > 0 && Hauteurs != null && Hauteurs.Length == (Resolution + 1) * (Resolution + 1);

        /// <summary>Altitude interpolée bilinéairement aux coordonnées locales (x, y) de l'îlot.</summary>
        public float Hauteur(float x, float y, float largeur, float hauteur)
        {
            if (!Actif || largeur <= 0f || hauteur <= 0f) return 0f;
            float fx = Mathf.Clamp(x / largeur * Resolution, 0f, Resolution);
            float fy = Mathf.Clamp(y / hauteur * Resolution, 0f, Resolution);
            int ix = Math.Min((int)Mathf.Floor(fx), Resolution - 1);
            int iy = Math.Min((int)Mathf.Floor(fy), Resolution - 1);
            float tx = fx - ix;
            float ty = fy - iy;
            int cote = Resolution + 1;
            float h00 = Hauteurs[iy * cote + ix];
            float h10 = Hauteurs[iy * cote + ix + 1];
            float h01 = Hauteurs[(iy + 1) * cote + ix];
            float h11 = Hauteurs[(iy + 1) * cote + ix + 1];
            float a = h00 + (h10 - h00) * tx;
            float b = h01 + (h11 - h01) * tx;
            return a + (b - a) * ty;
        }
    }

    // -----------------------------------------------------------------------
    // Détail JSON de la créature sélectionnée (parsé par JsonUtility)
    // -----------------------------------------------------------------------

    [Serializable]
    public class DetailOrgane
    {
        public string kind;
        public float x;
        public float y;
        public float orientation;
        public float portee;
        public float demi_angle;
    }

    [Serializable]
    public class DetailNeuroneCache
    {
        public uint id;
        public float biais;
        public float tau;
        public float etat;
    }

    [Serializable]
    public class DetailCable
    {
        public int source;
        public int cible;
        public float poids;
        public bool actif;
        public bool recurrent;
    }

    [Serializable]
    public class DetailCreature
    {
        public ulong id;
        public string ilot;
        public int ilot_origine;
        public int classe;
        public uint generation;
        public uint descendants;
        public ulong fondateur;
        public float age_s;
        public float rayon;
        public float rayon_adulte;
        public float energie;
        public float energie_max;
        public float regime;
        public float machoire;
        public float faim;
        public float peur;
        public float fatigue;
        public float effort;
        public float altitude;
        public float vision_nocturne;
        public float plasticite_delta;
        public float[] memoire_delta;
        public bool flore_actif;
        public int flore_fruit;
        public int flore_toxique;
        public bool social_actif;
        public float carapace;
        public float cri;
        public float biais_cri;
        public bool vie_aquatique;
        public float aquatique;
        public bool vol_actif;
        public float vol;
        public float hauteur_vol;
        public bool reproduction_sexuee;
        public uint espece_id;
        public bool cognition_actif;
        public float camouflage;
        public bool ecologie_actif;
        public float venin;
        public float empoisonnement;
        public bool niche_actif;
        public float energie_transportee;
        public int espece_transportee;
        public float abri_nid;
        public float action_niche;
        public bool culture_actif;
        public bool audition_stereo;
        public float signal_a;
        public float signal_b;
        public float ecoute_a;
        public float ecoute_b;
        public bool hebb_actif;
        public float plasticite_hebb;
        public float neuromodulateur;
        public float derive_hebb_moy;
        public string morphologie_resume;
        public bool est_recurrent;
        public int nb_yeux;
        public int nb_canaux;
        public int nb_internes;
        public int nb_entrees;
        public int nb_sorties;
        public float[] biais_sorties;
        public float[] entrees;
        public float[] commandes;
        public string[] noms_entrees_internes;
        public string[] noms_sorties;
        public DetailOrgane[] organes;
        public DetailNeuroneCache[] neurones_caches;
        public DetailCable[] cables;
    }

    /// <summary>Enveloppe sûre autour de la poignée native `ArchipelFfi`.</summary>
    public sealed class ArchipelNatif : IDisposable
    {
        private const string Bibliotheque = "genofauna_ffi";

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern IntPtr gf_archipel_derniere_erreur();

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern IntPtr gf_archipel_creer(
            byte[] cheminConfig, byte[] dossierPopulations, byte[] populationDepartSpec);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern void gf_archipel_detruire(IntPtr archipel);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint gf_archipel_avancer(IntPtr archipel, uint nbPas);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern uint gf_archipel_nombre_ilots(IntPtr archipel);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern double gf_archipel_energie_globale(IntPtr archipel);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern double gf_archipel_budget_global(IntPtr archipel);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_nom_ilot(IntPtr archipel, uint rangIlot, byte[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_stats_ilot(IntPtr archipel, uint rangIlot, out GfStatIlot sortie);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_obstacles_ilot(IntPtr archipel, uint rangIlot, float[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_terrain_ilot(
            IntPtr archipel, uint rangIlot, float[] outHauteurs, uint capacite,
            out uint outResolution, out float outNiveauEau, out float outHauteurMax);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_fertilite_ilot(
            IntPtr archipel, uint rangIlot, float[] outFertilites, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_liens_ilot(IntPtr archipel, uint rangIlot, [Out] GfLienFrontiere[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_creatures_ilot(IntPtr archipel, uint rangIlot, [Out] GfCreature[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_granules_ilot(IntPtr archipel, uint rangIlot, [Out] GfGranule[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_essaims_ilot(IntPtr archipel, uint rangIlot, [Out] GfEssaim[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_nids_ilot(IntPtr archipel, uint rangIlot, [Out] GfNid[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_objets_physiques_ilot(IntPtr archipel, uint rangIlot, [Out] GfObjetPhysique[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_sol_vivant_ilot(
            IntPtr archipel, uint rangIlot, float[] sortie, uint capacite, out uint outResolution);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_detail_creature_json(IntPtr archipel, uint rangIlot, ulong id, byte[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_exporter_creature_json(IntPtr archipel, uint rangIlot, ulong id, byte[] sortie, uint capacite);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern ulong gf_archipel_importer_creature_json(IntPtr archipel, uint rangIlot, byte[] json);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern ulong gf_archipel_importer_genome_json(IntPtr archipel, uint rangIlot, byte[] json);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern ulong gf_archipel_transferer_creature(IntPtr archipel, uint depuisIlot, ulong id, uint versIlot);

        [DllImport(Bibliotheque, CallingConvention = CallingConvention.Cdecl)]
        private static extern int gf_archipel_sauvegarder_populations(IntPtr archipel, byte[] dossierSortie);

        private IntPtr poignee;
        private byte[] tamponTexte = new byte[16384];

        public bool EstValide => poignee != IntPtr.Zero;
        public int NombreIlots { get; }
        public string[] NomsIlots { get; }
        public float[][] ObstaclesParIlot { get; }
        public TerrainIlot[] TerrainsParIlot { get; }

        private ArchipelNatif(IntPtr poignee)
        {
            this.poignee = poignee;
            NombreIlots = (int)gf_archipel_nombre_ilots(poignee);
            NomsIlots = new string[NombreIlots];
            ObstaclesParIlot = new float[NombreIlots][];
            TerrainsParIlot = new TerrainIlot[NombreIlots];
            for (int i = 0; i < NombreIlots; i++)
            {
                NomsIlots[i] = LireNomIlot(i);
                ObstaclesParIlot[i] = LireObstacles(i);
                TerrainsParIlot[i] = LireTerrain(i);
            }
        }

        private static byte[] ChaineC(string s)
        {
            return string.IsNullOrEmpty(s) ? null : Encoding.UTF8.GetBytes(s + "\0");
        }

        public static string DerniereErreur()
        {
            IntPtr p = gf_archipel_derniere_erreur();
            return p == IntPtr.Zero ? "" : (Marshal.PtrToStringUTF8(p) ?? "");
        }

        public static ArchipelNatif Creer(
            string cheminConfig,
            string dossierPopulations,
            string populationDepartSpec,
            out string erreur)
        {
            IntPtr p = gf_archipel_creer(
                ChaineC(cheminConfig),
                ChaineC(dossierPopulations),
                ChaineC(populationDepartSpec));
            if (p == IntPtr.Zero)
            {
                erreur = DerniereErreur();
                if (string.IsNullOrEmpty(erreur)) erreur = "Échec de création de l'archipel.";
                return null;
            }
            erreur = null;
            return new ArchipelNatif(p);
        }

        public uint Avancer(uint nbPas)
        {
            return poignee == IntPtr.Zero ? 0 : gf_archipel_avancer(poignee, nbPas);
        }

        public double EnergieGlobale() => poignee == IntPtr.Zero ? 0.0 : gf_archipel_energie_globale(poignee);
        public double BudgetGlobal() => poignee == IntPtr.Zero ? 0.0 : gf_archipel_budget_global(poignee);

        public bool StatsIlot(int rang, out GfStatIlot stats)
        {
            stats = default;
            return poignee != IntPtr.Zero && gf_archipel_stats_ilot(poignee, (uint)rang, out stats) == 0;
        }

        public int LireLiens(int rang, ref GfLienFrontiere[] tampon)
        {
            if (poignee == IntPtr.Zero) return 0;
            int n = gf_archipel_liens_ilot(poignee, (uint)rang, null, 0);
            if (n <= 0) return 0;
            if (tampon == null || tampon.Length < n) tampon = new GfLienFrontiere[Math.Max(n, 4)];
            int lu = gf_archipel_liens_ilot(poignee, (uint)rang, tampon, (uint)tampon.Length);
            return Math.Max(0, lu);
        }

        public int LireCreatures(int rang, ref GfCreature[] tampon)
        {
            if (poignee == IntPtr.Zero) return 0;
            int n = gf_archipel_creatures_ilot(poignee, (uint)rang, null, 0);
            if (n <= 0) return 0;
            if (tampon == null || tampon.Length < n) tampon = new GfCreature[Math.Max(n + 64, 256)];
            int lu = gf_archipel_creatures_ilot(poignee, (uint)rang, tampon, (uint)tampon.Length);
            return Math.Max(0, lu);
        }

        public int LireGranules(int rang, ref GfGranule[] tampon)
        {
            if (poignee == IntPtr.Zero) return 0;
            int n = gf_archipel_granules_ilot(poignee, (uint)rang, null, 0);
            if (n <= 0) return 0;
            if (tampon == null || tampon.Length < n) tampon = new GfGranule[Math.Max(n + 256, 1536)];
            int lu = gf_archipel_granules_ilot(poignee, (uint)rang, tampon, (uint)tampon.Length);
            return Math.Max(0, lu);
        }

        public int LireEssaims(int rang, ref GfEssaim[] tampon)
        {
            if (poignee == IntPtr.Zero) return 0;
            int n = gf_archipel_essaims_ilot(poignee, (uint)rang, null, 0);
            if (n <= 0) return 0;
            if (tampon == null || tampon.Length < n) tampon = new GfEssaim[Math.Max(n + 8, 24)];
            int lu = gf_archipel_essaims_ilot(poignee, (uint)rang, tampon, (uint)tampon.Length);
            return Math.Max(0, lu);
        }

        public int LireNids(int rang, ref GfNid[] tampon)
        {
            if (poignee == IntPtr.Zero) return 0;
            int n = gf_archipel_nids_ilot(poignee, (uint)rang, null, 0);
            if (n <= 0) return 0;
            if (tampon == null || tampon.Length < n) tampon = new GfNid[Math.Max(n + 8, 48)];
            int lu = gf_archipel_nids_ilot(poignee, (uint)rang, tampon, (uint)tampon.Length);
            return Math.Max(0, lu);
        }

        public int LireObjetsPhysiques(int rang, ref GfObjetPhysique[] tampon)
        {
            if (poignee == IntPtr.Zero) return 0;
            int n = gf_archipel_objets_physiques_ilot(poignee, (uint)rang, null, 0);
            if (n <= 0) return 0;
            if (tampon == null || tampon.Length < n) tampon = new GfObjetPhysique[Math.Max(n + 16, 128)];
            int lu = gf_archipel_objets_physiques_ilot(poignee, (uint)rang, tampon, (uint)tampon.Length);
            return Math.Max(0, lu);
        }

        public int LireSolVivant(int rang, ref float[] tampon, out int resolution)
        {
            resolution = 0;
            if (poignee == IntPtr.Zero) return 0;
            int n = gf_archipel_sol_vivant_ilot(poignee, (uint)rang, null, 0, out uint res);
            if (n <= 0 || res == 0) return 0;
            resolution = (int)res;
            if (tampon == null || tampon.Length < n) tampon = new float[n];
            int lu = gf_archipel_sol_vivant_ilot(poignee, (uint)rang, tampon, (uint)tampon.Length, out _);
            return Math.Max(0, lu);
        }

        public DetailCreature DetailCreature(int rang, ulong id)
        {
            if (poignee == IntPtr.Zero || id == 0) return null;
            int n = gf_archipel_detail_creature_json(poignee, (uint)rang, id, null, 0);
            if (n <= 0) return null;
            if (tamponTexte.Length < n) tamponTexte = new byte[Math.Max(n * 2, 16384)];
            int lu = gf_archipel_detail_creature_json(poignee, (uint)rang, id, tamponTexte, (uint)tamponTexte.Length);
            if (lu != n) return null;
            string json = Encoding.UTF8.GetString(tamponTexte, 0, lu);
            return JsonUtility.FromJson<DetailCreature>(json);
        }

        public string ExporterCreatureJson(int rang, ulong id, out string erreur)
        {
            erreur = null;
            if (poignee == IntPtr.Zero || id == 0) { erreur = "Aucune créature sélectionnée."; return null; }
            int n = gf_archipel_exporter_creature_json(poignee, (uint)rang, id, null, 0);
            if (n <= 0) { erreur = DerniereErreur(); return null; }
            if (tamponTexte.Length < n) tamponTexte = new byte[Math.Max(n * 2, 16384)];
            int lu = gf_archipel_exporter_creature_json(poignee, (uint)rang, id, tamponTexte, (uint)tamponTexte.Length);
            if (lu != n) { erreur = DerniereErreur(); return null; }
            return Encoding.UTF8.GetString(tamponTexte, 0, lu);
        }

        public ulong ImporterCreatureJson(int rang, string json, out string erreur)
        {
            erreur = null;
            if (poignee == IntPtr.Zero) { erreur = "Continent non chargé."; return 0; }
            ulong id = gf_archipel_importer_creature_json(poignee, (uint)rang, ChaineC(json));
            if (id == 0) erreur = DerniereErreur();
            return id;
        }

        public ulong ImporterGenomeJson(int rang, string json, out string erreur)
        {
            erreur = null;
            if (poignee == IntPtr.Zero) { erreur = "Continent non chargé."; return 0; }
            ulong id = gf_archipel_importer_genome_json(poignee, (uint)rang, ChaineC(json));
            if (id == 0) erreur = DerniereErreur();
            return id;
        }

        public ulong TransfererCreature(int depuisRang, ulong id, int versRang, out string erreur)
        {
            erreur = null;
            if (poignee == IntPtr.Zero) { erreur = "Continent non chargé."; return 0; }
            ulong nouvelId = gf_archipel_transferer_creature(poignee, (uint)depuisRang, id, (uint)versRang);
            if (nouvelId == 0) erreur = DerniereErreur();
            return nouvelId;
        }

        public bool SauvegarderPopulations(string dossierSortie, out string erreur)
        {
            erreur = null;
            if (poignee == IntPtr.Zero) { erreur = "Continent non chargé."; return false; }
            int r = gf_archipel_sauvegarder_populations(poignee, ChaineC(dossierSortie));
            if (r != 0) { erreur = DerniereErreur(); return false; }
            return true;
        }

        private string LireNomIlot(int rang)
        {
            int n = gf_archipel_nom_ilot(poignee, (uint)rang, null, 0);
            if (n <= 0) return $"ilot-{rang}";
            var buf = new byte[n];
            if (gf_archipel_nom_ilot(poignee, (uint)rang, buf, (uint)n) != n) return $"ilot-{rang}";
            return Encoding.UTF8.GetString(buf);
        }

        private float[] LireObstacles(int rang)
        {
            int n = gf_archipel_obstacles_ilot(poignee, (uint)rang, null, 0);
            if (n <= 0) return Array.Empty<float>();
            var buf = new float[4 * n];
            if (gf_archipel_obstacles_ilot(poignee, (uint)rang, buf, (uint)n) != n) return Array.Empty<float>();
            return buf;
        }

        private TerrainIlot LireTerrain(int rang)
        {
            int n = gf_archipel_terrain_ilot(
                poignee, (uint)rang, null, 0,
                out uint res, out float eau, out float hmax);
            if (n <= 0 || res == 0)
                return new TerrainIlot { Resolution = 0, NiveauEau = 0f, HauteurMax = 0f, Hauteurs = Array.Empty<float>() };
            var buf = new float[n];
            int lu = gf_archipel_terrain_ilot(
                poignee, (uint)rang, buf, (uint)n,
                out res, out eau, out hmax);
            if (lu != n)
                return new TerrainIlot { Resolution = 0, NiveauEau = 0f, HauteurMax = 0f, Hauteurs = Array.Empty<float>() };
            var fert = new float[n];
            int nFert = gf_archipel_fertilite_ilot(poignee, (uint)rang, fert, (uint)n);
            if (nFert != n) fert = Array.Empty<float>();
            return new TerrainIlot
            {
                Resolution = (int)res,
                NiveauEau = eau,
                HauteurMax = hmax,
                Hauteurs = buf,
                Fertilites = fert
            };
        }

        public void Dispose()
        {
            if (poignee != IntPtr.Zero)
            {
                gf_archipel_detruire(poignee);
                poignee = IntPtr.Zero;
            }
            GC.SuppressFinalize(this);
        }

        ~ArchipelNatif()
        {
            if (poignee != IntPtr.Zero)
            {
                gf_archipel_detruire(poignee);
                poignee = IntPtr.Zero;
            }
        }
    }
}
