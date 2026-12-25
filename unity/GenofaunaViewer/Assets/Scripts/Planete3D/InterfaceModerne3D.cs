// Interface utilisateur moderne 100 % UI Toolkit (hors IMGUI, Étape 16).
//
// Conçue pour tourner sans thème `.tss` externe (100 % autonome en Éditeur
// comme en build Windows) et sans reconstructions DOM coûteuses :
// - l'inspecteur droit met à jour ses barres et textes sur place (0 Clear/s) ;
// - l'onglet Top 10 conserve le champ de recherche `#ID` sans perdre le focus ;
// - interrupteurs pilules, champs texte stylés et jauges vectorielles Painter2D.

using System;
using System.Collections.Generic;
using System.IO;
using Genofauna.Continent;
using UnityEngine;
using UnityEngine.UIElements;

namespace Genofauna.Planete3D
{
    public sealed class InterfaceModerne3D : MonoBehaviour
    {
        private static readonly Color ColFondPanneau = new Color(0.055f, 0.082f, 0.132f, 0.90f);
        private static readonly Color ColCarte = new Color(0.085f, 0.125f, 0.195f, 0.92f);
        private static readonly Color ColCarteActive = new Color(0.115f, 0.225f, 0.345f, 0.96f);
        private static readonly Color ColBord = new Color(0.20f, 0.31f, 0.45f, 0.85f);
        private static readonly Color ColBouton = new Color(0.12f, 0.18f, 0.27f, 0.95f);
        private static readonly Color ColBoutonActif = new Color(0.11f, 0.44f, 0.58f, 0.98f);
        private static readonly Color ColSwitchOn = new Color(0.10f, 0.38f, 0.34f, 0.96f);
        private static readonly Color ColChampFond = new Color(0.035f, 0.058f, 0.102f, 0.98f);
        private static readonly Color ColChampBord = new Color(0.26f, 0.44f, 0.64f, 0.92f);
        private static readonly Color ColAccentOr = new Color(0.95f, 0.76f, 0.22f, 1f);
        private static readonly Color ColAccentCyan = new Color(0.22f, 0.84f, 0.98f, 1f);
        private static readonly Color ColAccentVert = new Color(0.22f, 0.86f, 0.52f, 1f);
        private static readonly Color ColTexte = new Color(0.92f, 0.95f, 0.99f, 1f);
        private static readonly Color ColTexteDoux = new Color(0.66f, 0.76f, 0.86f, 1f);

        private sealed class BarreStatUi
        {
            public VisualElement Racine;
            public VisualElement Remplissage;
            public Label Texte;

            public void MettreAJour(string libelle, float fraction, Color? couleur = null, bool visible = true)
            {
                Racine.style.display = visible ? DisplayStyle.Flex : DisplayStyle.None;
                if (!visible) return;
                Texte.text = libelle;
                Remplissage.style.width = Length.Percent(Mathf.Clamp01(fraction) * 100f);
                if (couleur.HasValue)
                {
                    Color c = couleur.Value;
                    Remplissage.style.backgroundColor = new Color(c.r, c.g, c.b, 0.76f);
                }
            }
        }

        private sealed class SwitchUi
        {
            public Button Bouton;
            public string Libelle;
            public bool Valeur;

            public void Definir(bool actif)
            {
                Valeur = actif;
                Bouton.text = (actif ? "✓ " : "○ ") + Libelle;
                Bouton.style.backgroundColor = actif ? ColSwitchOn : ColBouton;
                Bouton.style.color = actif ? ColAccentVert : ColTexteDoux;
                AppliquerBordure(Bouton, actif ? new Color(0.22f, 0.78f, 0.54f, 0.85f) : new Color(0.24f, 0.36f, 0.52f, 0.65f));
            }
        }

        private PlaneteTempsReel3D ctrl;
        private UIDocument uiDoc;
        private PanelSettings panelSettings;
        private VisualElement root;
        private VisualElement calqueEtiquettes3D;
        private readonly List<Label> etiquettesBiomes = new List<Label>(6);

        // Barre supérieure.
        private VisualElement barreHaut;
        private Button btnLecture;
        private Label lblVitesse;
        private Button btnContinent;
        private Button btnGlobe;
        private Button btnPlanete96;
        private Button btnPalier1;
        private Button btnCouleur;
        private SwitchUi swSaisons;
        private SwitchUi swDecors;
        private Button btnPiluleIg;
        private Label lblTelemetrieHaut;

        // Panneau gauche (4 onglets : Biomes, Espèces, Top 10, Grille).
        private VisualElement panneauGauche;
        private readonly Button[] btnsOnglets = new Button[4];
        private VisualElement conteneurOnglet;
        private int ongletConstruit = -1;
        private float tempsDernierRafraichissementGauche = -10f;

        // Top 10 persistant (évite de détruire le TextField `#` pendant la saisie !).
        private VisualElement conteneurListeTop10;
        private readonly Button[] btnsFiltresTop10 = new Button[8];
        private readonly Button[] btnsCritTop10 = new Button[6];
        private Button btnFigerTop10;

        // Onglet Grille persistant.
        private Label lblStatutGrille;
        private JaugeIgVE jaugeIg;
        private Label lblScoreIg;
        private Label lblPalierIg;
        private RadarSixAxesVE radarIg;
        private Label lblStatsGrille;
        private VisualElement listeHof;
        private TextField champPseudo;
        private TextField champHoraires;
        private BarreStatUi barreCpuGrille;
        private Button btnToggleWorker;
        private Label lblStatutWorker;
        private Label lblJournalWorker;

        // Panneau droit (Inspecteur contextuel mis à jour sur place !).
        private VisualElement panneauDroit;
        private ScrollView scrollInspecteur;
        private Label lblTitreInspecteur;
        private Button btnVitrineInspecteur;
        private Button btnSuivreInspecteur;
        private VisualElement bandeauVitrine;
        private Label lblVitrineSousTitre;
        private Button btnVitrineRot;
        private Button btnVitrineAnim;
        private InspecteurCerveauVE inspecteurCerveau;
        private Label lblInfoSurvolCerveau;
        private VisualElement zoneContenuDroit;
        private string cleContenuDroit = "";
        private ulong derniereCreatureConstruite;
        private int dernierIlotConstruit = -2;
        private float tempsDernierRafraichissementDroit = -10f;

        // Références mises à jour sur place de la fiche créature (0 Clear par seconde !).
        private Label lblBio1;
        private Label lblBio2;
        private Label lblBioMorpho;
        private BarreStatUi bEnergie, bFaim, bPeur, bFatigue, bEffort, bNoct;
        private BarreStatUi bDelta;
        private VisualElement rowDeltaValences;
        private readonly BarreStatUi[] bDeltaVal = new BarreStatUi[4];
        private BarreStatUi bSocial, bAquatique, bVol, bCamo, bVenin;
        private BarreStatUi bHebb, bNiche, bSigA, bSigB;
        private Label lblEnteteCerveau;

        // Modale cerveau plein écran.
        private VisualElement modaleCerveau;
        private InspecteurCerveauVE inspecteurCerveauGrand;
        private Label lblInfoCerveauGrand;

        // Barre basse.
        private VisualElement barreBas;
        private Label lblMessageBas;

        // Écran d'accueil.
        private VisualElement ecranAccueil;
        private Button btnAccueilReprendreSession;
        private Button btnAccueilSauvegarde;
        private Label lblAccueilGrille;

        // Tutoriel doux interactif.
        private VisualElement panneauTutoriel;
        private Label lblTutoTitre;
        private Label lblTutoCorps;
        private Label lblTutoProgression;
        private Button btnTutoPrec;
        private Button btnTutoSuiv;
        private int etapeTutoriel;
        private bool tutorielVisible;

        private static readonly (string Titre, string Corps)[] EtapesTutoriel =
        {
            ("1/5 · Explorer la planète 3D",
             "Maintenez le clic droit pour orbiter autour du globe ou des biomes, utilisez la molette pour plonger au ras du sol, et les touches 0 à 6 pour cadrer instantanément chaque continent."),
            ("2/5 · Inspecter le vivant et son cerveau zoomable",
             "Cliquez gauche sur n'importe quelle créature : son inspecteur affiche sa vie intérieure, ses gènes, sa mémoire DeltaNet/Hebb et son cerveau CTRNN vectoriel (zoom molette + glisser + bouton plein écran [ ])."),
            ("3/5 · Comportements émergents (Étape 12–16)",
             "Observez les nids abrités (auréole chaude la nuit), la nourriture transportée en gueule, les ondes de communication stéréo SigA/SigB (or & cyan) et la chasse coordonnée en meute. Essayez le mode couleur « Signaux A/B » !"),
            ("4/5 · La Grande Grille Citoyenne & l'Indice IG",
             "Ouvrez l'onglet Grille (ou cliquez sur la jauge IG en haut) pour suivre l'avancée mondiale sur les 10 Paliers jusqu'à l'Horizon Proto-Humain, et injectez en 1 clic un champion du Hall of Fame dans votre monde 3D !"),
            ("5/5 · Contribuer en 1 clic",
             "Dans l'onglet Grille, choisissez votre pseudo, votre budget CPU et une plage nocturne optionnelle pour faire évoluer une parcelle de la Planète et chasser collectivement les Paliers 2 → 9."),
        };

        // Modale Réglages Graphiques & Grille.
        private VisualElement modaleReglages;
        private readonly Button[] btnsQualite = new Button[4];
        private SwitchUi swVSync;
        private Label lblFpsLimite;
        private BarreStatUi barreEchelleUi;
        private SwitchUi swOndesComm;
        private SwitchUi swLiensMeute;
        private SwitchUi swSolVivant;
        private TextField champUrlRelais;

        private bool initialise;

        public bool EcranAccueilVisible => ecranAccueil != null && ecranAccueil.style.display == DisplayStyle.Flex;
        public bool ModaleOuverte =>
            (modaleReglages != null && modaleReglages.style.display == DisplayStyle.Flex)
            || (modaleCerveau != null && modaleCerveau.style.display == DisplayStyle.Flex);
        public bool SaisieTexteActive
        {
            get
            {
                if (root == null || root.focusController == null) return false;
                var foc = root.focusController.focusedElement as VisualElement;
                return foc != null && (foc is TextField || foc.GetFirstAncestorOfType<TextField>() != null);
            }
        }

        public void Initialiser(PlaneteTempsReel3D controleur)
        {
            if (initialise) return;
            ctrl = controleur;

            uiDoc = GetComponent<UIDocument>();
            if (uiDoc == null) uiDoc = gameObject.AddComponent<UIDocument>();

            PanelSettings modele = Resources.Load<PanelSettings>("UI/GenofaunaPanelSettings");
            if (modele != null)
            {
                panelSettings = Instantiate(modele);
            }
            else
            {
                panelSettings = ScriptableObject.CreateInstance<PanelSettings>();
                var theme = Resources.Load<ThemeStyleSheet>("UI/GenofaunaTheme");
                if (theme != null) panelSettings.themeStyleSheet = theme;
            }
            panelSettings.sortingOrder = 10;
            uiDoc.panelSettings = panelSettings;
            AppliquerEchelleUi(ctrl.Reglages.EchelleUi);

            root = uiDoc.rootVisualElement;
            root.Clear();
            root.pickingMode = PickingMode.Ignore;
            root.style.position = Position.Absolute;
            root.style.left = 0f; root.style.top = 0f;
            root.style.right = 0f; root.style.bottom = 0f;
            root.style.color = ColTexte;
            var fontSdf = Resources.Load<UnityEngine.TextCore.Text.FontAsset>("UI/GenofaunaFontSDF");
            if (fontSdf != null)
                root.style.unityFontDefinition = FontDefinition.FromSDFFont(fontSdf);

            ConstruireCalqueEtiquettes3D();
            ConstruireBarreHaut();
            ConstruirePanneauGauche();
            ConstruirePanneauDroit();
            ConstruireBandeauVitrine();
            ConstruireBarreBas();
            ConstruireTutoriel();
            ConstruireModaleReglages();
            ConstruireModaleCerveau();
            ConstruireEcranAccueil();

            if (ctrl.ClientGrille != null)
                ctrl.ClientGrille.SurMiseAJour += (_, _) => MettreAJourDonneesGrille();

            AfficherEcranAccueil(true);
            initialise = true;
        }

        public bool SourisSurInterface(Vector2 posEcranUnity)
        {
            if (!initialise || root == null || root.panel == null) return false;
            if (EcranAccueilVisible || ModaleOuverte) return true;
            Vector2 posPanel = RuntimePanelUtils.ScreenToPanel(
                root.panel, new Vector2(posEcranUnity.x, Screen.height - posEcranUnity.y));
            VisualElement touche = root.panel.Pick(posPanel);
            return touche != null && touche != root && touche != calqueEtiquettes3D;
        }

        public void AppliquerEchelleUi(float echelle)
        {
            if (panelSettings == null) return;
            float e = Mathf.Clamp(echelle, 0.75f, 1.50f);
            panelSettings.scaleMode = PanelScaleMode.ScaleWithScreenSize;
            panelSettings.screenMatchMode = PanelScreenMatchMode.MatchWidthOrHeight;
            panelSettings.match = 0.5f;
            panelSettings.referenceResolution = new Vector2Int(
                Mathf.RoundToInt(1680f / e),
                Mathf.RoundToInt(945f / e));
        }

        public void AfficherEcranAccueil(bool visible)
        {
            if (ecranAccueil == null) return;
            if (visible && ctrl != null && ctrl.ModeVitrine3D) ctrl.BasculerVitrineSolo(false);
            ecranAccueil.style.display = visible ? DisplayStyle.Flex : DisplayStyle.None;
            DisplayStyle hud = visible ? DisplayStyle.None : DisplayStyle.Flex;
            if (barreHaut != null) barreHaut.style.display = hud;
            if (panneauGauche != null) panneauGauche.style.display = visible || (ctrl != null && ctrl.ModeVitrine3D) ? DisplayStyle.None : DisplayStyle.Flex;
            if (barreBas != null) barreBas.style.display = hud;
            if (visible && panneauDroit != null) panneauDroit.style.display = DisplayStyle.None;
            if (visible && bandeauVitrine != null) bandeauVitrine.style.display = DisplayStyle.None;

            if (visible)
                MettreAJourEcranAccueil();
            else if (ctrl != null && !ctrl.Reglages.TutorielTermine && !tutorielVisible)
                OuvrirTutoriel(0);
        }

        public void SynchroniserModeVitrine(bool actif)
        {
            if (panneauGauche != null && !EcranAccueilVisible)
                panneauGauche.style.display = actif ? DisplayStyle.None : DisplayStyle.Flex;
            if (bandeauVitrine != null)
                bandeauVitrine.style.display = actif ? DisplayStyle.Flex : DisplayStyle.None;
            if (btnVitrineInspecteur != null)
            {
                btnVitrineInspecteur.text = actif ? "← Monde" : "◆ Fiche 3D";
                btnVitrineInspecteur.style.backgroundColor = actif ? ColBoutonActif : new Color(0.14f, 0.34f, 0.28f, 0.96f);
            }
            MettreAJourBandeauVitrine();
        }

        public void OuvrirTutoriel(int etape = 0)
        {
            etapeTutoriel = Mathf.Clamp(etape, 0, EtapesTutoriel.Length - 1);
            tutorielVisible = true;
            if (panneauTutoriel != null) panneauTutoriel.style.display = DisplayStyle.Flex;
            MettreAJourTutoriel();
        }

        public void FermerTutoriel(bool marquerTermine)
        {
            tutorielVisible = false;
            if (panneauTutoriel != null) panneauTutoriel.style.display = DisplayStyle.None;
            if (marquerTermine && ctrl != null)
            {
                ctrl.Reglages.TutorielTermine = true;
                ctrl.Reglages.Sauvegarder();
            }
        }

        public void OuvrirModaleReglages(bool ouvrir)
        {
            if (modaleReglages == null) return;
            modaleReglages.style.display = ouvrir ? DisplayStyle.Flex : DisplayStyle.None;
            if (ouvrir) SynchroniserModaleReglages();
        }

        public void OuvrirModaleCerveau(bool ouvrir)
        {
            if (modaleCerveau == null) return;
            modaleCerveau.style.display = ouvrir ? DisplayStyle.Flex : DisplayStyle.None;
            if (ouvrir && ctrl != null && ctrl.DetailSelection != null)
                inspecteurCerveauGrand.DefinirDetail(ctrl.DetailSelection);
        }

        public void SelectionnerOngletGauche(int onglet)
        {
            if (ctrl == null) return;
            ctrl.OngletGauche = Mathf.Clamp(onglet, 0, 3);
            tempsDernierRafraichissementGauche = -10f;
            MettreAJourOngletGauche(true);
        }

        public void RafraichirFrame()
        {
            if (!initialise || ctrl == null) return;

            MettreAJourBarreHaut();
            MettreAJourBarreBas();
            MettreAJourEtiquettesBiomes3D();

            float maintenant = Time.unscaledTime;
            if (!EcranAccueilVisible)
            {
                if (maintenant - tempsDernierRafraichissementGauche >= 0.70f)
                {
                    MettreAJourOngletGauche(false);
                    tempsDernierRafraichissementGauche = maintenant;
                }
                if (maintenant - tempsDernierRafraichissementDroit >= 0.22f)
                {
                    MettreAJourPanneauDroit();
                    tempsDernierRafraichissementDroit = maintenant;
                }
            }
        }

        // -------------------------------------------------------------------
        // Construction des panneaux UI Toolkit
        // -------------------------------------------------------------------

        private void ConstruireCalqueEtiquettes3D()
        {
            calqueEtiquettes3D = new VisualElement { pickingMode = PickingMode.Ignore };
            calqueEtiquettes3D.style.position = Position.Absolute;
            calqueEtiquettes3D.style.left = 0f; calqueEtiquettes3D.style.top = 0f;
            calqueEtiquettes3D.style.right = 0f; calqueEtiquettes3D.style.bottom = 0f;
            root.Add(calqueEtiquettes3D);
        }

        private void ConstruireBarreHaut()
        {
            barreHaut = CreerConteneurPanneau();
            barreHaut.style.position = Position.Absolute;
            barreHaut.style.left = 8f; barreHaut.style.right = 8f; barreHaut.style.top = 8f;
            barreHaut.style.height = 40f;
            barreHaut.style.flexDirection = FlexDirection.Row;
            barreHaut.style.alignItems = Align.Center;
            barreHaut.style.paddingLeft = 8f; barreHaut.style.paddingRight = 8f;

            barreHaut.Add(CreerBouton("Menu", () => ctrl.BasculerEcranAccueil(true), 48f));
            btnLecture = CreerBouton("Pause", () => ctrl.BasculerLecture(), 54f);
            barreHaut.Add(btnLecture);
            barreHaut.Add(CreerBouton("-", () => ctrl.ChangerVitesse(-1), 22f));
            lblVitesse = CreerLabel("×1", 12, true, ColAccentCyan);
            lblVitesse.style.width = 32f;
            lblVitesse.style.unityTextAlign = TextAnchor.MiddleCenter;
            barreHaut.Add(lblVitesse);
            barreHaut.Add(CreerBouton("+", () => ctrl.ChangerVitesse(1), 22f));

            barreHaut.Add(CreerSeparateurVertical());

            btnContinent = CreerBouton("Continent", () => ctrl.ChargerModeContinent(), 74f);
            btnGlobe = CreerBouton("Globe 6", () => ctrl.ChargerModeGlobe(), 62f);
            btnPlanete96 = CreerBouton("Planète 96", () => ctrl.ChargerModePlanete96(), 76f);
            btnPalier1 = CreerBouton("★ Palier 1", () => ctrl.ChargerModePalier1(), 74f);
            barreHaut.Add(btnContinent);
            barreHaut.Add(btnGlobe);
            barreHaut.Add(btnPlanete96);
            barreHaut.Add(btnPalier1);
            barreHaut.Add(CreerBouton("Départ 0", () => ctrl.ChargerModeDepartNeuf(), 64f));
            barreHaut.Add(CreerBouton("Sauver", () => ctrl.SauvegarderPartie(), 54f));

            barreHaut.Add(CreerSeparateurVertical());

            btnCouleur = CreerBouton("Coul: Régime", () => ctrl.CyclerModeCouleur(), 108f);
            barreHaut.Add(btnCouleur);

            swSaisons = CreerInterrupteur("Saisons", true, v => { if (ctrl.monde3D != null) ctrl.monde3D.afficherSaisons = v; }, 74f);
            swDecors = CreerInterrupteur("Décors", true, v => { if (ctrl.terrain3D != null) ctrl.terrain3D.AfficherDecors = v; }, 70f);
            barreHaut.Add(swSaisons.Bouton);
            barreHaut.Add(swDecors.Bouton);

            barreHaut.Add(CreerSeparateurVertical());

            btnPiluleIg = CreerBouton("○ IG 1 439 · P1", () => SelectionnerOngletGauche(3), 118f);
            btnPiluleIg.style.backgroundColor = new Color(0.08f, 0.25f, 0.36f, 0.96f);
            btnPiluleIg.style.color = ColAccentCyan;
            AppliquerBordure(btnPiluleIg, new Color(0.22f, 0.74f, 0.94f, 0.85f));
            barreHaut.Add(btnPiluleIg);

            barreHaut.Add(CreerBouton("Régl.", () => OuvrirModaleReglages(true), 44f));
            barreHaut.Add(CreerBouton("?", () => OuvrirTutoriel(0), 26f));

            lblTelemetrieHaut = CreerLabel("", 11, false, ColTexteDoux);
            lblTelemetrieHaut.style.flexGrow = 1f;
            lblTelemetrieHaut.style.unityTextAlign = TextAnchor.MiddleRight;
            lblTelemetrieHaut.style.marginLeft = 8f;
            lblTelemetrieHaut.style.overflow = Overflow.Hidden;
            barreHaut.Add(lblTelemetrieHaut);

            root.Add(barreHaut);
        }

        private void ConstruirePanneauGauche()
        {
            panneauGauche = CreerConteneurPanneau();
            panneauGauche.style.position = Position.Absolute;
            panneauGauche.style.left = 8f;
            panneauGauche.style.top = 56f;
            panneauGauche.style.bottom = 40f;
            panneauGauche.style.width = 278f;
            panneauGauche.style.paddingLeft = 8f;
            panneauGauche.style.paddingRight = 8f;
            panneauGauche.style.paddingTop = 8f;
            panneauGauche.style.paddingBottom = 8f;

            var ligneOnglets = new VisualElement();
            ligneOnglets.style.flexDirection = FlexDirection.Row;
            ligneOnglets.style.marginBottom = 8f;
            string[] noms = { "Biomes", "Espèces", "★ Top 10", "◇ Grille" };
            for (int i = 0; i < 4; i++)
            {
                int idx = i;
                var b = CreerBouton(noms[i], () => SelectionnerOngletGauche(idx), 0f);
                b.style.flexGrow = 1f;
                b.style.marginRight = i < 3 ? 3f : 0f;
                btnsOnglets[i] = b;
                ligneOnglets.Add(b);
            }
            panneauGauche.Add(ligneOnglets);

            var scroll = new ScrollView(ScrollViewMode.Vertical);
            scroll.style.flexGrow = 1f;
            conteneurOnglet = scroll.contentContainer;
            panneauGauche.Add(scroll);

            root.Add(panneauGauche);
        }

        private void ConstruirePanneauDroit()
        {
            panneauDroit = CreerConteneurPanneau();
            panneauDroit.style.position = Position.Absolute;
            panneauDroit.style.right = 8f;
            panneauDroit.style.top = 56f;
            panneauDroit.style.bottom = 40f;
            panneauDroit.style.width = 344f;
            panneauDroit.style.paddingLeft = 10f;
            panneauDroit.style.paddingRight = 10f;
            panneauDroit.style.paddingTop = 8f;
            panneauDroit.style.paddingBottom = 8f;
            panneauDroit.style.display = DisplayStyle.None;

            var entete = new VisualElement();
            entete.style.flexDirection = FlexDirection.Row;
            entete.style.alignItems = Align.Center;
            entete.style.marginBottom = 6f;

            lblTitreInspecteur = CreerLabel("Inspecteur", 13, true, ColTexte);
            lblTitreInspecteur.style.flexGrow = 1f;
            lblTitreInspecteur.style.overflow = Overflow.Hidden;
            entete.Add(lblTitreInspecteur);

            btnVitrineInspecteur = CreerBouton("◆ Fiche 3D", () => ctrl.BasculerVitrineSolo(!ctrl.ModeVitrine3D), 76f);
            btnVitrineInspecteur.style.backgroundColor = new Color(0.14f, 0.34f, 0.28f, 0.96f);
            btnVitrineInspecteur.style.color = ColAccentVert;
            entete.Add(btnVitrineInspecteur);

            btnSuivreInspecteur = CreerBouton("Suivre", () => ctrl.BasculerSuiviCamera(), 56f);
            entete.Add(btnSuivreInspecteur);
            entete.Add(CreerBouton("×", () => ctrl.DeselectionnerTout(), 24f));
            panneauDroit.Add(entete);

            scrollInspecteur = new ScrollView(ScrollViewMode.Vertical);
            scrollInspecteur.style.flexGrow = 1f;
            zoneContenuDroit = scrollInspecteur.contentContainer;
            panneauDroit.Add(scrollInspecteur);

            inspecteurCerveau = new InspecteurCerveauVE();
            inspecteurCerveau.style.height = 232f;
            inspecteurCerveau.style.minHeight = 232f;
            inspecteurCerveau.SurInfoSurvol += txt =>
            {
                if (lblInfoSurvolCerveau != null) lblInfoSurvolCerveau.text = txt;
            };

            root.Add(panneauDroit);
        }

        private void ConstruireBandeauVitrine()
        {
            bandeauVitrine = CreerConteneurPanneau();
            bandeauVitrine.style.position = Position.Absolute;
            bandeauVitrine.style.left = 14f;
            bandeauVitrine.style.top = 58f;
            bandeauVitrine.style.width = 320f;
            bandeauVitrine.style.paddingLeft = 12f; bandeauVitrine.style.paddingRight = 12f;
            bandeauVitrine.style.paddingTop = 10f; bandeauVitrine.style.paddingBottom = 10f;
            AppliquerBordure(bandeauVitrine, ColAccentCyan);
            bandeauVitrine.style.display = DisplayStyle.None;

            bandeauVitrine.Add(CreerLabel("◆ FICHE PERSONNAGE 3D", 12, true, ColAccentCyan));
            lblVitrineSousTitre = CreerLabel("Socle tournant studio · Clic droit : orbiter · Molette : zoom", 10, false, ColTexteDoux);
            lblVitrineSousTitre.style.whiteSpace = WhiteSpace.Normal;
            lblVitrineSousTitre.style.marginBottom = 8f;
            bandeauVitrine.Add(lblVitrineSousTitre);

            var row = new VisualElement { style = { flexDirection = FlexDirection.Row, marginBottom = 6f } };
            btnVitrineRot = CreerBouton("↻ Rotation : ON", () => { ctrl.BasculerRotationVitrine(); MettreAJourBandeauVitrine(); }, 0f);
            btnVitrineRot.style.flexGrow = 1f;
            btnVitrineRot.style.marginRight = 4f;
            btnVitrineAnim = CreerBouton("Anim : Marche", () => { ctrl.CyclerAnimVitrine(); MettreAJourBandeauVitrine(); }, 0f);
            btnVitrineAnim.style.flexGrow = 1f;
            row.Add(btnVitrineRot);
            row.Add(btnVitrineAnim);
            bandeauVitrine.Add(row);

            var bRetour = CreerBouton("← Retourner à la planète 3D [Échap]", () => ctrl.BasculerVitrineSolo(false), 0f);
            bRetour.style.backgroundColor = ColBoutonActif;
            bRetour.style.height = 28f;
            bandeauVitrine.Add(bRetour);

            root.Add(bandeauVitrine);
        }

        private void MettreAJourBandeauVitrine()
        {
            if (bandeauVitrine == null || ctrl == null) return;
            if (btnVitrineRot != null)
            {
                btnVitrineRot.text = ctrl.VitrineRotationAuto ? "↻ Rotation : ON" : "↻ Rotation : OFF";
                btnVitrineRot.style.backgroundColor = ctrl.VitrineRotationAuto ? ColSwitchOn : ColBouton;
            }
            if (btnVitrineAnim != null)
            {
                string[] noms = { "Anim : Marche", "Anim : Sprint", "Anim : Repos" };
                btnVitrineAnim.text = noms[Mathf.Clamp(ctrl.VitrineModeAnim, 0, 2)];
            }
            if (lblVitrineSousTitre != null && ctrl.DetailSelection != null)
            {
                var d = ctrl.DetailSelection;
                lblVitrineSousTitre.text = $"#{d.id} · {PlaneteTempsReel3D.NomClassePublic(d.classe)} · Gén. {d.generation} · {d.morphologie_resume}";
            }
        }

        private void ConstruireBarreBas()
        {
            barreBas = CreerConteneurPanneau();
            barreBas.style.position = Position.Absolute;
            barreBas.style.left = 8f; barreBas.style.right = 8f; barreBas.style.bottom = 8f;
            barreBas.style.height = 26f;
            barreBas.style.justifyContent = Justify.Center;
            barreBas.style.paddingLeft = 10f; barreBas.style.paddingRight = 10f;

            lblMessageBas = CreerLabel("", 11, false, ColTexteDoux);
            barreBas.Add(lblMessageBas);
            root.Add(barreBas);
        }

        private void ConstruireTutoriel()
        {
            panneauTutoriel = CreerConteneurPanneau();
            panneauTutoriel.style.position = Position.Absolute;
            panneauTutoriel.style.bottom = 44f;
            panneauTutoriel.style.left = Length.Percent(50f);
            panneauTutoriel.style.width = 480f;
            panneauTutoriel.style.marginLeft = -240f;
            panneauTutoriel.style.paddingLeft = 14f; panneauTutoriel.style.paddingRight = 14f;
            panneauTutoriel.style.paddingTop = 10f; panneauTutoriel.style.paddingBottom = 10f;
            AppliquerBordure(panneauTutoriel, ColAccentCyan);
            panneauTutoriel.style.display = DisplayStyle.None;

            var entete = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginBottom = 4f } };
            lblTutoTitre = CreerLabel("", 13, true, ColAccentCyan);
            lblTutoTitre.style.flexGrow = 1f;
            entete.Add(lblTutoTitre);
            entete.Add(CreerBouton("Passer", () => FermerTutoriel(true), 58f));
            panneauTutoriel.Add(entete);

            lblTutoCorps = CreerLabel("", 11, false, ColTexte);
            lblTutoCorps.style.whiteSpace = WhiteSpace.Normal;
            lblTutoCorps.style.marginBottom = 8f;
            panneauTutoriel.Add(lblTutoCorps);

            var pied = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
            lblTutoProgression = CreerLabel("", 10, false, ColTexteDoux);
            lblTutoProgression.style.flexGrow = 1f;
            btnTutoPrec = CreerBouton("← Précédent", () => { etapeTutoriel = Mathf.Max(0, etapeTutoriel - 1); MettreAJourTutoriel(); }, 92f);
            btnTutoSuiv = CreerBouton("Suivant →", () =>
            {
                if (etapeTutoriel + 1 >= EtapesTutoriel.Length) FermerTutoriel(true);
                else { etapeTutoriel++; MettreAJourTutoriel(); }
            }, 92f);
            btnTutoSuiv.style.backgroundColor = ColBoutonActif;
            pied.Add(lblTutoProgression);
            pied.Add(btnTutoPrec);
            pied.Add(btnTutoSuiv);
            panneauTutoriel.Add(pied);

            root.Add(panneauTutoriel);
        }

        private void ConstruireModaleReglages()
        {
            modaleReglages = CreerFondModale();
            var carte = CreerCarteModale(460f);

            var entete = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginBottom = 10f } };
            var titre = CreerLabel("Réglages Graphiques & Grande Grille", 15, true, ColTexte);
            titre.style.flexGrow = 1f;
            entete.Add(titre);
            entete.Add(CreerBouton("×", () => OuvrirModaleReglages(false), 28f));
            carte.Add(entete);

            carte.Add(CreerLabel("Qualité visuelle 3D (LOD, résolution URP, végétation)", 11, true, ColTexteDoux));
            var ligneQ = new VisualElement { style = { flexDirection = FlexDirection.Row, marginTop = 4f, marginBottom = 10f } };
            for (int i = 0; i < 4; i++)
            {
                QualiteGraphique3D q = (QualiteGraphique3D)i;
                var b = CreerBouton(ReglagesGraphiques3D.LibelleQualite(q), () =>
                {
                    ctrl.Reglages.Qualite = q;
                    ctrl.AppliquerEtSauvegarderReglages();
                    SynchroniserModaleReglages();
                }, 0f);
                b.style.flexGrow = 1f;
                b.style.marginRight = i < 3 ? 4f : 0f;
                btnsQualite[i] = b;
                ligneQ.Add(b);
            }
            carte.Add(ligneQ);

            var lignePerf = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginBottom = 10f } };
            swVSync = CreerInterrupteur("VSync", true, v =>
            {
                ctrl.Reglages.VSync = v;
                ctrl.AppliquerEtSauvegarderReglages();
            }, 96f);
            lignePerf.Add(swVSync.Bouton);
            lblFpsLimite = CreerLabel("Limite FPS : 120", 11, false, ColTexteDoux);
            lblFpsLimite.style.flexGrow = 1f;
            lblFpsLimite.style.marginLeft = 8f;
            lignePerf.Add(lblFpsLimite);
            lignePerf.Add(CreerBouton("60 / 120 / ∞", () =>
            {
                ctrl.Reglages.LimiteFps = ctrl.Reglages.LimiteFps == 60 ? 120 : (ctrl.Reglages.LimiteFps == 120 ? 0 : 60);
                ctrl.AppliquerEtSauvegarderReglages();
                SynchroniserModaleReglages();
            }, 94f));
            carte.Add(lignePerf);

            var ligneEch = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginBottom = 10f } };
            barreEchelleUi = CreerBarre("Échelle UI : 100 %", 0.33f, ColAccentCyan);
            barreEchelleUi.Racine.style.flexGrow = 1f;
            barreEchelleUi.Racine.style.height = 24f;
            barreEchelleUi.Racine.style.marginBottom = 0f;
            ligneEch.Add(CreerBouton("-", () =>
            {
                ctrl.Reglages.EchelleUi = Mathf.Clamp(ctrl.Reglages.EchelleUi - 0.10f, 0.75f, 1.50f);
                ctrl.AppliquerEtSauvegarderReglages();
                SynchroniserModaleReglages();
            }, 28f));
            ligneEch.Add(barreEchelleUi.Racine);
            ligneEch.Add(CreerBouton("+", () =>
            {
                ctrl.Reglages.EchelleUi = Mathf.Clamp(ctrl.Reglages.EchelleUi + 0.10f, 0.75f, 1.50f);
                ctrl.AppliquerEtSauvegarderReglages();
                SynchroniserModaleReglages();
            }, 28f));
            carte.Add(ligneEch);

            carte.Add(CreerLabel("Calques comportementaux 3D (Étape 16)", 11, true, ColTexteDoux));
            swOndesComm = CreerInterrupteur("Ondes stéréo (Cri, SigA or, SigB cyan)", true, v =>
            {
                ctrl.Reglages.AfficherOndesCommunication = v;
                ctrl.AppliquerEtSauvegarderReglages();
            }, 0f);
            swOndesComm.Bouton.style.marginTop = 4f;
            swLiensMeute = CreerInterrupteur("Arcs tactiques de chasse en meute", true, v =>
            {
                ctrl.Reglages.AfficherLiensMeute = v;
                ctrl.AppliquerEtSauvegarderReglages();
            }, 0f);
            swLiensMeute.Bouton.style.marginTop = 4f;
            swSolVivant = CreerInterrupteur("Carte thermique du sol vivant (surpâturage / engrais)", false, v =>
            {
                ctrl.Reglages.AfficherSolVivant = v;
                ctrl.AppliquerEtSauvegarderReglages();
            }, 0f);
            swSolVivant.Bouton.style.marginTop = 4f;
            carte.Add(swOndesComm.Bouton);
            carte.Add(swLiensMeute.Bouton);
            carte.Add(swSolVivant.Bouton);

            var sep = CreerLabel("URL du relais « Grande Grille Citoyenne » (HTTP / HTTPS)", 11, true, ColTexteDoux);
            sep.style.marginTop = 10f;
            carte.Add(sep);
            var ligneRelais = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginTop = 4f, marginBottom = 12f } };
            champUrlRelais = CreerChampTexte(ReglagesGraphiques3D.UrlRelaisParDefaut, null);
            champUrlRelais.style.flexGrow = 1f;
            ligneRelais.Add(champUrlRelais);
            ligneRelais.Add(CreerBouton("Connecter", () =>
            {
                ctrl.Reglages.UrlRelaisGrille = ClientGrille3D.NettoyerUrl(champUrlRelais.value);
                ctrl.AppliquerEtSauvegarderReglages();
                ctrl.ClientGrille?.Configurer(ctrl.Reglages.UrlRelaisGrille, ctrl.RacineDepot);
                ctrl.AfficherMessagePublic($"Connexion au relais {ctrl.Reglages.UrlRelaisGrille}…", false);
            }, 84f));
            carte.Add(ligneRelais);

            var pied = new VisualElement { style = { flexDirection = FlexDirection.Row, justifyContent = Justify.FlexEnd } };
            pied.Add(CreerBouton("Revoir le guide", () => { OuvrirModaleReglages(false); OuvrirTutoriel(0); }, 112f));
            var bFermer = CreerBouton("Fermer", () => OuvrirModaleReglages(false), 84f);
            bFermer.style.backgroundColor = ColBoutonActif;
            pied.Add(bFermer);
            carte.Add(pied);

            modaleReglages.Add(carte);
            root.Add(modaleReglages);
        }

        private void ConstruireModaleCerveau()
        {
            modaleCerveau = CreerFondModale();
            var carte = CreerCarteModale(800f);
            carte.style.height = Length.Percent(82f);

            var entete = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginBottom = 6f } };
            var titre = CreerLabel("Inspecteur Cérébral CTRNN — Vue Grand Format", 14, true, ColAccentCyan);
            titre.style.flexGrow = 1f;
            entete.Add(titre);
            entete.Add(CreerBouton("-", () => inspecteurCerveauGrand.AjusterZoom(1f / 1.25f), 28f));
            entete.Add(CreerBouton("1×", () => inspecteurCerveauGrand.ReinitialiserVue(), 34f));
            entete.Add(CreerBouton("+", () => inspecteurCerveauGrand.AjusterZoom(1.25f), 28f));
            entete.Add(CreerBouton("×", () => OuvrirModaleCerveau(false), 28f));
            carte.Add(entete);

            inspecteurCerveauGrand = new InspecteurCerveauVE();
            inspecteurCerveauGrand.style.flexGrow = 1f;
            inspecteurCerveauGrand.SurInfoSurvol += txt => { if (lblInfoCerveauGrand != null) lblInfoCerveauGrand.text = txt; };
            carte.Add(inspecteurCerveauGrand);

            lblInfoCerveauGrand = CreerLabel("Molette : zoomer · Cliquer-glisser : déplacer · Survoler un neurone pour inspecter ses câbles", 11, false, ColTexteDoux);
            lblInfoCerveauGrand.style.marginTop = 6f;
            carte.Add(lblInfoCerveauGrand);

            modaleCerveau.Add(carte);
            root.Add(modaleCerveau);
        }

        private void ConstruireEcranAccueil()
        {
            ecranAccueil = new VisualElement();
            ecranAccueil.style.position = Position.Absolute;
            ecranAccueil.style.left = 0f; ecranAccueil.style.top = 0f;
            ecranAccueil.style.right = 0f; ecranAccueil.style.bottom = 0f;
            ecranAccueil.style.backgroundColor = new Color(0.025f, 0.045f, 0.085f, 0.62f);
            ecranAccueil.style.justifyContent = Justify.Center;
            ecranAccueil.style.alignItems = Align.Center;

            var carte = CreerCarteModale(560f);
            carte.style.paddingLeft = 30f; carte.style.paddingRight = 30f;
            carte.style.paddingTop = 26f; carte.style.paddingBottom = 24f;

            var titre = CreerLabel("GENOFAUNA", 40, true, new Color(0.90f, 0.97f, 1f));
            titre.style.unityTextAlign = TextAnchor.MiddleCenter;
            carte.Add(titre);

            var sous = CreerLabel("Écosystème évolutif 3D · Grande Grille Citoyenne · IG 0 → 10 000+", 13, false, ColAccentCyan);
            sous.style.unityTextAlign = TextAnchor.MiddleCenter;
            sous.style.marginBottom = 10f;
            carte.Add(sous);

            lblAccueilGrille = CreerLabel("Record mondial vérifié : 1 439 IG · Palier 1 — Communication causale", 12, false, ColAccentOr);
            lblAccueilGrille.style.unityTextAlign = TextAnchor.MiddleCenter;
            lblAccueilGrille.style.marginBottom = 16f;
            carte.Add(lblAccueilGrille);

            btnAccueilReprendreSession = CreerBoutonAccueil("► Retourner à la simulation en cours", ColBoutonActif, () => ctrl.BasculerEcranAccueil(false));
            btnAccueilReprendreSession.style.display = DisplayStyle.None;
            carte.Add(btnAccueilReprendreSession);

            btnAccueilSauvegarde = CreerBoutonAccueil("Reprendre la dernière sauvegarde", ColBouton, () =>
            {
                ctrl.ChargerSauvegarde();
                ctrl.BasculerEcranAccueil(false);
            });
            btnAccueilSauvegarde.style.display = DisplayStyle.None;
            carte.Add(btnAccueilSauvegarde);

            var bP1 = CreerBoutonAccueil("★ Observer le Champion Palier 1 (14e Stéréo · 1 439 IG)", new Color(0.16f, 0.34f, 0.24f, 0.96f), () =>
            {
                ctrl.ChargerModePalier1();
                ctrl.BasculerEcranAccueil(false);
            });
            AppliquerBordure(bP1, ColAccentVert);
            carte.Add(bP1);

            carte.Add(CreerBoutonAccueil("Planète 96 îlots (Recommandé · 4 actifs + 92 parcelles Grille)", ColBoutonActif, () =>
            {
                if (!ctrl.ModePlanete96 || ctrl.PartieDejaDemarree)
                    ctrl.ChargerModePlanete96();
                ctrl.BasculerEcranAccueil(false);
            }));

            carte.Add(CreerBoutonAccueil("Globe 6 faces (Cubed Sphere complet Terre + Eau + Air)", ColBouton, () =>
            {
                ctrl.ChargerModeGlobe();
                ctrl.BasculerEcranAccueil(false);
            }));

            carte.Add(CreerBoutonAccueil("Continent 2×2 (Diorama plat 4 biomes)", ColBouton, () =>
            {
                ctrl.ChargerModeContinent();
                ctrl.BasculerEcranAccueil(false);
            }));

            var ligneOutils = new VisualElement { style = { flexDirection = FlexDirection.Row, marginTop = 6f, marginBottom = 12f } };
            var bGrille = CreerBouton("◇ Grande Grille & Contribuer", () =>
            {
                ctrl.BasculerEcranAccueil(false);
                SelectionnerOngletGauche(3);
            }, 0f);
            bGrille.style.flexGrow = 1f;
            bGrille.style.height = 36f;
            bGrille.style.fontSize = 13;
            bGrille.style.marginRight = 8f;
            var bReg = CreerBouton("Réglages", () => OuvrirModaleReglages(true), 120f);
            bReg.style.height = 36f;
            bReg.style.fontSize = 13;
            ligneOutils.Add(bGrille);
            ligneOutils.Add(bReg);
            carte.Add(ligneOutils);

            var aide = CreerLabel(
                "Commandes : Clic gauche = inspecter · Clic droit = pivoter 3D · Molette = zoom\n"
                + "Espace = pause · Échap = menu · 0–6 = cadrer planète / biomes · T = Top 10 · G = Grille",
                11, false, ColTexteDoux);
            aide.style.whiteSpace = WhiteSpace.Normal;
            aide.style.marginBottom = 12f;
            carte.Add(aide);

            carte.Add(CreerBoutonAccueil(Application.isEditor ? "Fermer le menu" : "Quitter Genofauna", new Color(0.24f, 0.13f, 0.15f, 0.94f), () =>
            {
                if (Application.isEditor) ctrl.BasculerEcranAccueil(false);
                else Application.Quit();
            }));

            ecranAccueil.Add(carte);
            root.Add(ecranAccueil);
        }

        // -------------------------------------------------------------------
        // Mises à jour temps réel légères
        // -------------------------------------------------------------------

        private void MettreAJourBarreHaut()
        {
            btnLecture.text = ctrl.Lecture ? "Pause" : "Jouer";
            btnLecture.style.backgroundColor = ctrl.Lecture ? ColBouton : ColBoutonActif;
            lblVitesse.text = $"×{ctrl.VitesseCourante:0.#}";

            btnContinent.style.backgroundColor = ctrl.EstContinent2x2 ? ColBoutonActif : ColBouton;
            btnGlobe.style.backgroundColor = ctrl.ModeGlobe ? ColBoutonActif : ColBouton;
            btnPlanete96.style.backgroundColor = ctrl.ModePlanete96 ? ColBoutonActif : ColBouton;
            btnPalier1.style.backgroundColor = ctrl.ModePalier1 ? new Color(0.18f, 0.48f, 0.30f, 0.98f) : ColBouton;

            if (ctrl.monde3D != null)
            {
                btnCouleur.text = "Coul: " + PlaneteTempsReel3D.NomModeCouleur(ctrl.monde3D.modeCouleur);
                if (swSaisons.Valeur != ctrl.monde3D.afficherSaisons) swSaisons.Definir(ctrl.monde3D.afficherSaisons);
            }
            if (ctrl.terrain3D != null && swDecors.Valeur != ctrl.terrain3D.AfficherDecors)
                swDecors.Definir(ctrl.terrain3D.AfficherDecors);

            if (ctrl.ClientGrille != null && ctrl.ClientGrille.Etat != null)
            {
                var tb = ctrl.ClientGrille.Etat;
                string puce = ctrl.ClientGrille.EnLigne ? "●" : "○";
                btnPiluleIg.text = $"{puce} IG {tb.record_ig_mondial:N0} · P{tb.palier_mondial}";
                btnPiluleIg.style.color = ctrl.ClientGrille.EnLigne ? ColAccentVert : ColAccentCyan;
            }

            lblTelemetrieHaut.text = ctrl.ConstruireResumeTelemetrieHaut();
        }

        private void MettreAJourBarreBas()
        {
            lblMessageBas.text = string.IsNullOrEmpty(ctrl.MessageStatut)
                ? "Clic droit : orbiter 3D · WASD/Flèches : déplacer · Molette : zoom · Clic gauche : inspecter · 0–6 : biomes · T : Top 10 · G : Grille"
                : ctrl.MessageStatut;
            lblMessageBas.style.color = ctrl.MessageEstErreur ? new Color(1f, 0.48f, 0.42f) : new Color(0.84f, 0.92f, 0.98f);
        }

        private void MettreAJourEcranAccueil()
        {
            btnAccueilReprendreSession.style.display = ctrl.PartieDejaDemarree ? DisplayStyle.Flex : DisplayStyle.None;
            string resumeSave = ctrl.ResumeSauvegardeAccueil();
            if (!string.IsNullOrEmpty(resumeSave))
            {
                btnAccueilSauvegarde.style.display = DisplayStyle.Flex;
                btnAccueilSauvegarde.text = resumeSave;
            }
            else
            {
                btnAccueilSauvegarde.style.display = DisplayStyle.None;
            }
            if (ctrl.ClientGrille != null && ctrl.ClientGrille.Etat != null)
            {
                var tb = ctrl.ClientGrille.Etat;
                string mode = ctrl.ClientGrille.EnLigne ? $"Grille LIVE ({tb.noeuds_actifs} nœuds)" : "Référence locale";
                lblAccueilGrille.text = $"{mode} · Record mondial : {tb.record_ig_mondial:N0} IG (Palier {tb.palier_mondial})";
            }
        }

        private void MettreAJourTutoriel()
        {
            var e = EtapesTutoriel[etapeTutoriel];
            lblTutoTitre.text = e.Titre;
            lblTutoCorps.text = e.Corps;
            lblTutoProgression.text = $"Guide interactif · Étape {etapeTutoriel + 1} sur {EtapesTutoriel.Length}";
            btnTutoPrec.SetEnabled(etapeTutoriel > 0);
            btnTutoSuiv.text = etapeTutoriel + 1 >= EtapesTutoriel.Length ? "Terminer ✓" : "Suivant →";
        }

        private void SynchroniserModaleReglages()
        {
            var r = ctrl.Reglages;
            for (int i = 0; i < 4; i++)
                btnsQualite[i].style.backgroundColor = (int)r.Qualite == i ? ColBoutonActif : ColBouton;
            swVSync.Definir(r.VSync);
            lblFpsLimite.text = r.LimiteFps <= 0 ? "Limite FPS : ∞" : $"Limite FPS : {r.LimiteFps}";
            barreEchelleUi.MettreAJour($"Échelle UI : {r.EchelleUi * 100f:0} %", Mathf.InverseLerp(0.75f, 1.50f, r.EchelleUi));
            swOndesComm.Definir(r.AfficherOndesCommunication);
            swLiensMeute.Definir(r.AfficherLiensMeute);
            swSolVivant.Definir(r.AfficherSolVivant);
            champUrlRelais.SetValueWithoutNotify(r.UrlRelaisGrille);
        }

        private void MettreAJourEtiquettesBiomes3D()
        {
            if (EcranAccueilVisible || ctrl.Ilots == null || ctrl.terrain3D == null || ctrl.camera3D == null || ctrl.camera3D.Distance < 140f)
            {
                for (int i = 0; i < etiquettesBiomes.Count; i++)
                    etiquettesBiomes[i].style.display = DisplayStyle.None;
                return;
            }

            Camera cam = ctrl.camera3D.CameraUnity;
            if (cam == null || root.panel == null) return;

            EtatIlot3D[] ilots = ctrl.Ilots;
            while (etiquettesBiomes.Count < ilots.Length)
            {
                var lbl = CreerLabel("", 11, true, ColTexte);
                lbl.pickingMode = PickingMode.Ignore;
                lbl.style.position = Position.Absolute;
                lbl.style.width = 110f;
                lbl.style.height = 20f;
                lbl.style.unityTextAlign = TextAnchor.MiddleCenter;
                lbl.style.backgroundColor = new Color(0.05f, 0.08f, 0.13f, 0.78f);
                AppliquerArrondi(lbl, 6f);
                calqueEtiquettes3D.Add(lbl);
                etiquettesBiomes.Add(lbl);
            }

            for (int i = 0; i < etiquettesBiomes.Count; i++)
            {
                if (i >= ilots.Length)
                {
                    etiquettesBiomes[i].style.display = DisplayStyle.None;
                    continue;
                }
                Vector3 posMonde;
                if (ctrl.terrain3D.ModeSphere)
                {
                    posMonde = ctrl.terrain3D.PositionCentreIlot3D(i, 28f);
                    Vector3 versCam = (cam.transform.position - posMonde).normalized;
                    if (Vector3.Dot(posMonde.normalized, versCam) < 0.15f)
                    {
                        etiquettesBiomes[i].style.display = DisplayStyle.None;
                        continue;
                    }
                }
                else
                {
                    Vector3 orig = ctrl.terrain3D.OrigineIlot(i);
                    posMonde = new Vector3(
                        orig.x + ilots[i].Stats.Largeur * 0.5f,
                        26f,
                        orig.z + ilots[i].Stats.Hauteur * 0.92f);
                }
                Vector3 ecran = cam.WorldToScreenPoint(posMonde);
                if (ecran.z <= 0f)
                {
                    etiquettesBiomes[i].style.display = DisplayStyle.None;
                    continue;
                }
                Vector2 p = RuntimePanelUtils.ScreenToPanel(root.panel, new Vector2(ecran.x, Screen.height - ecran.y));
                etiquettesBiomes[i].style.display = DisplayStyle.Flex;
                etiquettesBiomes[i].style.left = p.x - 55f;
                etiquettesBiomes[i].style.top = p.y - 10f;
                etiquettesBiomes[i].text = ilots[i].Nom.ToUpperInvariant();
            }
        }

        // -------------------------------------------------------------------
        // Panneau gauche : 4 onglets (Biomes, Espèces, Top 10, Grille)
        // -------------------------------------------------------------------

        private void MettreAJourOngletGauche(bool forcer)
        {
            int onglet = ctrl.OngletGauche;
            for (int i = 0; i < 4; i++)
                btnsOnglets[i].style.backgroundColor = i == onglet ? ColBoutonActif : ColBouton;

            if (onglet == 3)
            {
                if (ongletConstruit != 3 || forcer)
                {
                    ConstruireContenuOngletGrille();
                    ongletConstruit = 3;
                }
                MettreAJourDonneesGrille();
                return;
            }

            if (onglet == 2)
            {
                if (ongletConstruit != 2 || forcer)
                {
                    ConstruireSqueletteTop10();
                    ongletConstruit = 2;
                }
                RafraichirListeTop10();
                return;
            }

            ongletConstruit = onglet;
            conteneurOnglet.Clear();
            if (onglet == 0) ConstruireContenuBiomes();
            else if (onglet == 1) ConstruireContenuEspeces();
        }

        private void ConstruireContenuBiomes()
        {
            var bVue = CreerBouton(ctrl.IlotActif < 0 ? "► Vue planète [0]" : "Vue planète [0]", () => ctrl.CadrerContinent(false), 0f);
            bVue.style.marginBottom = 6f;
            if (ctrl.IlotActif < 0) bVue.style.backgroundColor = ColBoutonActif;
            conteneurOnglet.Add(bVue);

            if (ctrl.ModePlanete96 && ctrl.terrain3D != null && ctrl.terrain3D.Parcelles96 != null)
            {
                var carte96 = CreerCarteSection();
                carte96.Add(CreerLabel("Planète 96 îlots (4×4×6)", 12, true, ColAccentCyan));
                int activesGrille = ctrl.ClientGrille != null && ctrl.ClientGrille.Etat != null ? ctrl.ClientGrille.Etat.parcelles_actives : 0;
                carte96.Add(CreerLabel($"4 simulés localement · {activesGrille} actifs sur la Grille", 10, false, ColTexteDoux));
                string[] regs = { "Central", "Émer.", "Pacifika", "Dunes", "Arctique", "Antarct." };
                Vector3[] dirs = { Vector3.forward, Vector3.left, Vector3.back, Vector3.right, Vector3.up, Vector3.down };
                for (int lig = 0; lig < 2; lig++)
                {
                    var row = new VisualElement { style = { flexDirection = FlexDirection.Row, marginTop = 4f } };
                    for (int col = 0; col < 3; col++)
                    {
                        int f = lig * 3 + col;
                        Vector3 dir = dirs[f];
                        var b = CreerBouton(regs[f], () => ctrl.CadrerDirectionSphere(dir), 0f);
                        b.style.flexGrow = 1f;
                        b.style.marginRight = col < 2 ? 3f : 0f;
                        row.Add(b);
                    }
                    carte96.Add(row);
                }
                conteneurOnglet.Add(carte96);
            }

            if (ctrl.Ilots != null)
            {
                string[] sousTitres = ctrl.ModeGlobe
                    ? new[] { "Lac", "Rivière", "Atoll", "Oasis", "Pôle N", "Pôle S" }
                    : new[] { "Lac", "Rivière", "Monts", "Oasis" };
                for (int i = 0; i < ctrl.Ilots.Length; i++)
                {
                    int rang = i;
                    EtatIlot3D il = ctrl.Ilots[i];
                    GfStatIlot st = il.Stats;
                    bool pontOuvert = false;
                    for (int k = 0; k < il.NbLiens; k++)
                        if (il.Liens[k].Cyclique != 0 && il.Liens[k].Ouvert != 0) pontOuvert = true;

                    var carte = CreerCarteSection();
                    if (ctrl.IlotActif == i) carte.style.backgroundColor = ColCarteActive;
                    string tagGeo = i < sousTitres.Length ? $" ({sousTitres[i]})" : "";
                    var bIlot = CreerBouton($"[{i + 1}] {il.Nom.ToUpperInvariant()}{tagGeo}" + (pontOuvert ? " • PONT" : ""), () => ctrl.CadrerIlot(rang), 0f);
                    bIlot.style.marginBottom = 3f;
                    carte.Add(bIlot);

                    string tagEsp = st.ReproductionSexuee != 0 ? $" · Esp {st.NbEspeces}" : "";
                    carte.Add(CreerLabel($"Pop {st.Population} (H:{st.Herbivores} C:{st.Carnivores}){tagEsp}", 10, false, ColTexte));
                    carte.Add(CreerLabel($"CTRNN {st.PctRecurrent:0}% · Nids {st.NbNids} · Port. {st.NbPorteursNiche} · Sol {st.SolFertiliteMoy * 100f:0}%", 10, false, ColTexteDoux));
                    conteneurOnglet.Add(carte);
                }
            }

            var carteBest = CreerCarteSection();
            var entB = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginBottom = 4f } };
            int cibleImport = ctrl.IlotActif >= 0 ? ctrl.IlotActif : 0;
            string nomCible = (ctrl.Ilots != null && cibleImport < ctrl.Ilots.Length) ? ctrl.Ilots[cibleImport].Nom : "savane";
            var lblB = CreerLabel($"Bestiaire → {nomCible}", 11, true, ColTexte);
            lblB.style.flexGrow = 1f;
            entB.Add(lblB);
            entB.Add(CreerBouton("Actu.", () => { ctrl.RafraichirBestiaire(); tempsDernierRafraichissementGauche = -10f; }, 44f));
            carteBest.Add(entB);

            string[] fichiers = ctrl.FichiersBestiaire;
            if (fichiers == null || fichiers.Length == 0)
                carteBest.Add(CreerLabel("Aucun fichier dans bestiaire/. Sélectionnez une créature puis « Exporter ».", 10, false, ColTexteDoux));
            else
            {
                for (int i = 0; i < fichiers.Length; i++)
                {
                    string chemin = fichiers[i];
                    var bImp = CreerBouton("+ " + Path.GetFileNameWithoutExtension(chemin), () => ctrl.ImporterBestiaire(chemin, cibleImport), 0f);
                    bImp.style.marginBottom = 2f;
                    carteBest.Add(bImp);
                }
            }
            conteneurOnglet.Add(carteBest);
        }

        private void ConstruireContenuEspeces()
        {
            var carteModes = CreerCarteSection();
            carteModes.Add(CreerLabel(ctrl.ResumeModesTitre(), 12, true, ColAccentCyan));
            var lM1 = CreerLabel(ctrl.ResumeModesLigne1(), 10, false, ColTexte);
            lM1.style.whiteSpace = WhiteSpace.Normal;
            var lM2 = CreerLabel(ctrl.ResumeModesLigne2(), 10, false, ColTexteDoux);
            lM2.style.whiteSpace = WhiteSpace.Normal;
            carteModes.Add(lM1);
            carteModes.Add(lM2);
            conteneurOnglet.Add(carteModes);

            var especes = ctrl.RecupererListeEspecesUi();
            if (especes.Count == 0)
            {
                conteneurOnglet.Add(CreerLabel("Aucune espèce répertoriée (reproduction sexuée inactive).", 10, false, ColTexteDoux));
                return;
            }

            conteneurOnglet.Add(CreerLabel($"Carnet des espèces ({especes.Count} actives)", 11, true, ColTexte));
            for (int i = 0; i < especes.Count; i++)
            {
                var info = especes[i];
                var row = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginTop = 2f } };
                var pastille = new VisualElement { style = { width = 7f, height = 20f, marginRight = 4f, backgroundColor = RenduMonde3D.CouleurPourEspece(info.EspeceId) } };
                AppliquerArrondi(pastille, 2f);
                row.Add(pastille);
                string cl = (info.Carnivores >= info.Herbivores && info.Carnivores >= info.Omnivores)
                    ? "C"
                    : (info.Omnivores > info.Herbivores ? "O" : "H");
                float cabMoy = info.Count > 0 ? info.SommeCables / info.Count : 0f;
                var b = CreerBouton($"Esp #{info.EspeceId} ({ctrl.AbrevIlot(info.RangIlot)}) · {info.Count} {cl} · {cabMoy:0.0}c",
                    () => ctrl.SelectionnerPublic(info.RangIlot, info.RepId, true), 0f);
                b.style.flexGrow = 1f;
                row.Add(b);
                conteneurOnglet.Add(row);
            }
        }

        private void ConstruireSqueletteTop10()
        {
            conteneurOnglet.Clear();
            var carteRech = CreerCarteSection();
            var rowR = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
            rowR.Add(CreerLabel("ID #", 11, true, ColTexteDoux));
            var tf = CreerChampTexte(ctrl.RechercheIdTexte, v => ctrl.RechercheIdTexte = v);
            tf.style.flexGrow = 1f;
            tf.style.marginLeft = 4f;
            tf.style.marginRight = 4f;
            rowR.Add(tf);
            rowR.Add(CreerBouton("Aller", () => ctrl.RechercherParId(ctrl.RechercheIdTexte), 46f));
            carteRech.Add(rowR);

            string[] lblFiltres = { "Tous", "Herb.", "Omniv.", "Carn.", "Mig.", "CTRNN", "Noct.", "Sig." };
            for (int lig = 0; lig < 2; lig++)
            {
                var row = new VisualElement { style = { flexDirection = FlexDirection.Row, marginTop = 5f } };
                for (int col = 0; col < 4; col++)
                {
                    int idx = lig * 4 + col;
                    var b = CreerBouton(lblFiltres[idx], () => { ctrl.DefinirFiltreChampion(idx); RafraichirListeTop10(); }, 0f);
                    b.style.flexGrow = 1f;
                    b.style.paddingLeft = 3f;
                    b.style.paddingRight = 3f;
                    b.style.marginRight = col < 3 ? 2f : 0f;
                    btnsFiltresTop10[idx] = b;
                    row.Add(b);
                }
                carteRech.Add(row);
            }

            var rowHeadC = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginTop = 6f } };
            var lc = CreerLabel("Classer par :", 10, true, ColTexteDoux);
            lc.style.flexGrow = 1f;
            rowHeadC.Add(lc);
            btnFigerTop10 = CreerBouton("Figer", () => { ctrl.FigerTop10 = !ctrl.FigerTop10; RafraichirListeTop10(); }, 58f);
            rowHeadC.Add(btnFigerTop10);
            carteRech.Add(rowHeadC);

            string[] lblCrit = { "Desc.", "Âge", "Taille", "Gén.", "Cerveau", "Noct." };
            for (int lig = 0; lig < 2; lig++)
            {
                var row = new VisualElement { style = { flexDirection = FlexDirection.Row, marginTop = 3f } };
                for (int col = 0; col < 3; col++)
                {
                    int idx = lig * 3 + col;
                    var b = CreerBouton(lblCrit[idx], () => { ctrl.DefinirCritereChampion(idx); RafraichirListeTop10(); }, 0f);
                    b.style.flexGrow = 1f;
                    b.style.marginRight = col < 2 ? 3f : 0f;
                    btnsCritTop10[idx] = b;
                    row.Add(b);
                }
                carteRech.Add(row);
            }
            conteneurOnglet.Add(carteRech);

            conteneurListeTop10 = new VisualElement();
            conteneurOnglet.Add(conteneurListeTop10);
        }

        private void RafraichirListeTop10()
        {
            if (conteneurListeTop10 == null) return;
            for (int i = 0; i < btnsFiltresTop10.Length; i++)
                btnsFiltresTop10[i].style.backgroundColor = ctrl.FiltreChampionIndex == i ? ColBoutonActif : ColBouton;
            for (int i = 0; i < btnsCritTop10.Length; i++)
                btnsCritTop10[i].style.backgroundColor = ctrl.CritereChampionIndex == i ? ColBoutonActif : ColBouton;
            btnFigerTop10.text = ctrl.FigerTop10 ? "Figé ✓" : "Figer";
            btnFigerTop10.style.backgroundColor = ctrl.FigerTop10 ? ColBoutonActif : ColBouton;

            conteneurListeTop10.Clear();
            var top = ctrl.RecupererTop10();
            if (top.Count == 0)
            {
                conteneurListeTop10.Add(CreerLabel("Aucune créature pour ce filtre.", 10, false, ColTexteDoux));
                return;
            }
            for (int i = 0; i < top.Count; i++)
            {
                var e = top[i];
                var row = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginBottom = 3f } };
                Color past = e.Creature.Classe == 2 ? new Color(0.92f, 0.28f, 0.24f)
                    : (e.Creature.Classe == 1 ? new Color(0.94f, 0.66f, 0.22f) : new Color(0.26f, 0.84f, 0.48f));
                row.Add(new VisualElement { style = { width = 5f, height = 22f, marginRight = 4f, backgroundColor = past } });
                string rec = e.Creature.EstRecurrent != 0 ? "★" : "";
                string noct = e.Creature.VisionNocturne >= 0.45f ? "☆" : "";
                var b = CreerBouton($"{i + 1}. #{e.Creature.Id}{rec}{noct} ({ctrl.AbrevIlot(e.RangIlot)}) — {ctrl.LibelleScoreChampionPublic(in e.Creature)}",
                    () => ctrl.SelectionnerPublic(e.RangIlot, e.Creature.Id, true), 0f);
                b.style.flexGrow = 1f;
                if (e.RangIlot == ctrl.IlotSelection && e.Creature.Id == ctrl.IdSelection)
                    b.style.backgroundColor = ColBoutonActif;
                row.Add(b);
                conteneurListeTop10.Add(row);
            }
        }

        private void ConstruireContenuOngletGrille()
        {
            conteneurOnglet.Clear();

            var carteIg = CreerCarteSection();
            var entG = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
            var tG = CreerLabel("◇ Grande Grille Citoyenne", 12, true, ColAccentCyan);
            tG.style.flexGrow = 1f;
            entG.Add(tG);
            entG.Add(CreerBouton("↻", () => ctrl.ClientGrille?.RafraichirMaintenant(), 26f));
            carteIg.Add(entG);

            lblStatutGrille = CreerLabel("Connexion…", 10, false, ColTexteDoux);
            lblStatutGrille.style.whiteSpace = WhiteSpace.Normal;
            carteIg.Add(lblStatutGrille);

            lblScoreIg = CreerLabel("1 439 IG", 20, true, ColAccentOr);
            lblScoreIg.style.marginTop = 4f;
            carteIg.Add(lblScoreIg);

            lblPalierIg = CreerLabel("Palier 1 — Communication causale", 10, false, ColAccentVert);
            carteIg.Add(lblPalierIg);

            jaugeIg = new JaugeIgVE();
            carteIg.Add(jaugeIg);

            radarIg = new RadarSixAxesVE();
            carteIg.Add(radarIg);

            lblStatsGrille = CreerLabel("", 10, false, ColTexteDoux);
            lblStatsGrille.style.whiteSpace = WhiteSpace.Normal;
            carteIg.Add(lblStatsGrille);
            conteneurOnglet.Add(carteIg);

            var carteHof = CreerCarteSection();
            carteHof.Add(CreerLabel("★ Hall of Fame vérifié (cliquer → 3D)", 11, true, ColAccentOr));
            listeHof = new VisualElement { style = { marginTop = 4f } };
            carteHof.Add(listeHof);
            conteneurOnglet.Add(carteHof);

            var carteContrib = CreerCarteSection();
            carteContrib.Add(CreerLabel("► Contribuer (Genofauna@Home)", 11, true, ColAccentVert));
            carteContrib.Add(CreerLabel("Pseudo public :", 10, false, ColTexteDoux));
            champPseudo = CreerChampTexte(ctrl.Reglages.PseudoGrille, v => { ctrl.Reglages.PseudoGrille = v; ctrl.Reglages.Sauvegarder(); });
            carteContrib.Add(champPseudo);

            var rowCpu = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginTop = 6f } };
            barreCpuGrille = CreerBarre($"Budget CPU : {ctrl.Reglages.CpuGrillePct} %", ctrl.Reglages.CpuGrillePct / 100f, ColAccentVert);
            barreCpuGrille.Racine.style.flexGrow = 1f;
            barreCpuGrille.Racine.style.height = 24f;
            barreCpuGrille.Racine.style.marginBottom = 0f;
            rowCpu.Add(CreerBouton("-", () =>
            {
                ctrl.Reglages.CpuGrillePct = Mathf.Clamp(ctrl.Reglages.CpuGrillePct - 10, 10, 100);
                ctrl.Reglages.Sauvegarder();
                barreCpuGrille.MettreAJour($"Budget CPU : {ctrl.Reglages.CpuGrillePct} %", ctrl.Reglages.CpuGrillePct / 100f);
            }, 26f));
            rowCpu.Add(barreCpuGrille.Racine);
            rowCpu.Add(CreerBouton("+", () =>
            {
                ctrl.Reglages.CpuGrillePct = Mathf.Clamp(ctrl.Reglages.CpuGrillePct + 10, 10, 100);
                ctrl.Reglages.Sauvegarder();
                barreCpuGrille.MettreAJour($"Budget CPU : {ctrl.Reglages.CpuGrillePct} %", ctrl.Reglages.CpuGrillePct / 100f);
            }, 26f));
            carteContrib.Add(rowCpu);

            var lblH = CreerLabel("Horaires (ex. 23:00-07:00, vide = continu) :", 10, false, ColTexteDoux);
            lblH.style.marginTop = 5f;
            carteContrib.Add(lblH);
            champHoraires = CreerChampTexte(ctrl.Reglages.HorairesGrille, v => { ctrl.Reglages.HorairesGrille = v; ctrl.Reglages.Sauvegarder(); });
            carteContrib.Add(champHoraires);

            btnToggleWorker = CreerBouton("► Démarrer ma contribution", () => BasculerWorkerGrille(), 0f);
            btnToggleWorker.style.marginTop = 6f;
            btnToggleWorker.style.height = 28f;
            carteContrib.Add(btnToggleWorker);

            lblStatutWorker = CreerLabel("Statut : Inactif", 10, false, ColTexteDoux);
            lblStatutWorker.style.marginTop = 4f;
            carteContrib.Add(lblStatutWorker);

            lblJournalWorker = CreerLabel("", 9, false, new Color(0.58f, 0.72f, 0.82f));
            lblJournalWorker.style.whiteSpace = WhiteSpace.Normal;
            lblJournalWorker.style.marginTop = 3f;
            carteContrib.Add(lblJournalWorker);

            conteneurOnglet.Add(carteContrib);
        }

        private void BasculerWorkerGrille()
        {
            if (ctrl.ClientGrille == null) return;
            if (ctrl.ClientGrille.WorkerActif)
            {
                ctrl.ClientGrille.ArreterWorker();
                ctrl.AfficherMessagePublic("Contribution à la Grille arrêtée.", false);
            }
            else
            {
                bool ok = ctrl.ClientGrille.DemarrerWorker(
                    ctrl.Reglages.PseudoGrille,
                    ctrl.Reglages.CpuGrillePct,
                    ctrl.Reglages.HorairesGrille,
                    out string err);
                ctrl.AfficherMessagePublic(ok ? "Worker Genofauna@Home démarré !" : ("Worker : " + err), !ok);
            }
            MettreAJourDonneesGrille();
        }

        private void MettreAJourDonneesGrille()
        {
            if (ongletConstruit != 3 || ctrl.ClientGrille == null || ctrl.ClientGrille.Etat == null) return;
            var tb = ctrl.ClientGrille.Etat;

            lblStatutGrille.text = ctrl.ClientGrille.DernierStatut;
            lblStatutGrille.style.color = ctrl.ClientGrille.EnLigne ? ColAccentVert : ColTexteDoux;
            lblScoreIg.text = $"{tb.record_ig_mondial:N0} IG  /  10 000";
            lblPalierIg.text = string.IsNullOrEmpty(tb.nom_palier_mondial) ? $"Palier {tb.palier_mondial}" : tb.nom_palier_mondial;
            jaugeIg.DefinirValeur(tb.record_ig_mondial, tb.palier_mondial);
            radarIg.DefinirRadar(tb.radar_champion);
            lblStatsGrille.text =
                $"Nœuds actifs : {tb.noeuds_actifs} · Parcelles : {tb.parcelles_actives}/{tb.parcelles_totales}\n"
                + $"Heures simulées : {tb.heures_simulees_totales:0.0} h · Échanges : {tb.echanges_totaux:N0}\n"
                + $"Innovations Bedau : {tb.bedau_innovations_totales:N0} · Records vérifiés : {tb.records_verifies}";

            listeHof.Clear();
            if (tb.hall_of_fame == null || tb.hall_of_fame.Length == 0)
            {
                listeHof.Add(CreerLabel("Aucun record soumis sur ce relais.", 10, false, ColTexteDoux));
            }
            else
            {
                int max = Mathf.Min(tb.hall_of_fame.Length, 6);
                for (int i = 0; i < max; i++)
                {
                    var h = tb.hall_of_fame[i];
                    ulong recId = h.id;
                    string pseudo = h.pseudo;
                    uint ig = h.ig_total;
                    var b = CreerBouton(
                        $"#{i + 1} {pseudo} · {ig:N0} IG (P{h.palier_atteint}) → 3D",
                        () => ctrl.InjecterChampionGrille(recId, pseudo, ig),
                        0f);
                    b.style.whiteSpace = WhiteSpace.Normal;
                    b.style.height = StyleKeyword.Auto;
                    b.style.minHeight = 24f;
                    b.style.paddingTop = 3f;
                    b.style.paddingBottom = 3f;
                    b.style.marginBottom = 3f;
                    listeHof.Add(b);
                }
            }

            bool actif = ctrl.ClientGrille.WorkerActif;
            btnToggleWorker.text = actif ? "× Arrêter ma contribution" : "► Démarrer ma contribution";
            btnToggleWorker.style.backgroundColor = actif ? new Color(0.56f, 0.16f, 0.18f, 0.96f) : new Color(0.14f, 0.44f, 0.28f, 0.96f);
            lblStatutWorker.text = $"Statut : {ctrl.ClientGrille.StatutWorker}";
            lblJournalWorker.text = ctrl.ClientGrille.LireJournalWorker();
        }

        // -------------------------------------------------------------------
        // Panneau droit : Inspecteur Créature (mis à jour sur place, 0 Clear!)
        // -------------------------------------------------------------------

        private void MettreAJourPanneauDroit()
        {
            if (ctrl.DetailSelection != null)
            {
                panneauDroit.style.display = DisplayStyle.Flex;
                btnVitrineInspecteur.style.display = DisplayStyle.Flex;
                btnSuivreInspecteur.style.display = ctrl.ModeVitrine3D ? DisplayStyle.None : DisplayStyle.Flex;
                btnSuivreInspecteur.text = (ctrl.camera3D != null && ctrl.camera3D.Suivre) ? "Suivi ✓" : "Suivre";
                btnSuivreInspecteur.style.backgroundColor = (ctrl.camera3D != null && ctrl.camera3D.Suivre) ? ColBoutonActif : ColBouton;
                if (ctrl.ModeVitrine3D) MettreAJourBandeauVitrine();

                if (cleContenuDroit != "creature" || derniereCreatureConstruite != ctrl.DetailSelection.id || dernierIlotConstruit != ctrl.IlotSelection)
                {
                    ConstruireSqueletteInspecteurCreature(ctrl.DetailSelection);
                    cleContenuDroit = "creature";
                    derniereCreatureConstruite = ctrl.DetailSelection.id;
                    dernierIlotConstruit = ctrl.IlotSelection;
                }
                MettreAJourValeursInspecteurCreature(ctrl.DetailSelection);
                if (modaleCerveau.style.display == DisplayStyle.Flex)
                    inspecteurCerveauGrand.DefinirDetail(ctrl.DetailSelection);
                return;
            }
            if (ctrl.GranuleSelectionActive || ctrl.DecorSelectionActive)
            {
                panneauDroit.style.display = DisplayStyle.Flex;
                btnVitrineInspecteur.style.display = DisplayStyle.None;
                btnSuivreInspecteur.style.display = DisplayStyle.None;
                DessinerInspecteurVegetation();
                return;
            }
            if (ctrl.ModePlanete96 && ctrl.ParcelleSelectionnee96 >= 0)
            {
                panneauDroit.style.display = DisplayStyle.Flex;
                btnVitrineInspecteur.style.display = DisplayStyle.None;
                btnSuivreInspecteur.style.display = DisplayStyle.None;
                DessinerInspecteurParcelle96();
                return;
            }
            panneauDroit.style.display = DisplayStyle.None;
            cleContenuDroit = "";
            derniereCreatureConstruite = 0;
        }

        private void ConstruireSqueletteInspecteurCreature(DetailCreature d)
        {
            if (inspecteurCerveau.parent != null) inspecteurCerveau.RemoveFromHierarchy();
            zoneContenuDroit.Clear();

            var carteBio = CreerCarteSection();
            lblBio1 = CreerLabel("", 10, false, ColTexte);
            lblBio2 = CreerLabel("", 10, false, ColAccentCyan);
            lblBioMorpho = CreerLabel("", 10, false, ColTexteDoux);
            carteBio.Add(lblBio1);
            carteBio.Add(lblBio2);
            carteBio.Add(lblBioMorpho);
            zoneContenuDroit.Add(carteBio);

            var carteBarres = CreerCarteSection();
            bEnergie = CreerBarre("", 0f, new Color(0.22f, 0.56f, 0.96f)); carteBarres.Add(bEnergie.Racine);
            bFaim = CreerBarre("", 0f, new Color(0.88f, 0.62f, 0.16f)); carteBarres.Add(bFaim.Racine);
            bPeur = CreerBarre("", 0f, new Color(0.70f, 0.28f, 0.88f)); carteBarres.Add(bPeur.Racine);
            bFatigue = CreerBarre("", 0f, new Color(0.92f, 0.36f, 0.22f)); carteBarres.Add(bFatigue.Racine);
            bEffort = CreerBarre("", 0f, new Color(0.16f, 0.76f, 0.60f)); carteBarres.Add(bEffort.Racine);
            bNoct = CreerBarre("", 0f, new Color(0.32f, 0.54f, 0.96f)); carteBarres.Add(bNoct.Racine);

            bDelta = CreerBarre("", 0f, new Color(0.94f, 0.64f, 0.20f)); carteBarres.Add(bDelta.Racine);
            rowDeltaValences = new VisualElement { style = { flexDirection = FlexDirection.Row, marginBottom = 3f } };
            for (int e = 0; e < 4; e++)
            {
                bDeltaVal[e] = CreerBarre("", 0f, ColAccentVert);
                bDeltaVal[e].Racine.style.flexGrow = 1f;
                bDeltaVal[e].Racine.style.marginRight = e < 3 ? 2f : 0f;
                bDeltaVal[e].Racine.style.marginBottom = 0f;
                rowDeltaValences.Add(bDeltaVal[e].Racine);
            }
            carteBarres.Add(rowDeltaValences);

            bSocial = CreerBarre("", 0f, new Color(0.62f, 0.56f, 0.42f)); carteBarres.Add(bSocial.Racine);
            bAquatique = CreerBarre("", 0f, new Color(0.16f, 0.68f, 0.96f)); carteBarres.Add(bAquatique.Racine);
            bVol = CreerBarre("", 0f, new Color(0.54f, 0.78f, 0.98f)); carteBarres.Add(bVol.Racine);
            bCamo = CreerBarre("", 0f, new Color(0.42f, 0.60f, 0.46f)); carteBarres.Add(bCamo.Racine);
            bVenin = CreerBarre("", 0f, new Color(0.58f, 0.24f, 0.76f)); carteBarres.Add(bVenin.Racine);
            bHebb = CreerBarre("", 0f, new Color(0.68f, 0.34f, 0.96f)); carteBarres.Add(bHebb.Racine);
            bNiche = CreerBarre("", 0f, new Color(0.95f, 0.72f, 0.22f)); carteBarres.Add(bNiche.Racine);
            bSigA = CreerBarre("", 0f, new Color(1.0f, 0.68f, 0.18f)); carteBarres.Add(bSigA.Racine);
            bSigB = CreerBarre("", 0f, new Color(0.18f, 0.92f, 0.80f)); carteBarres.Add(bSigB.Racine);
            zoneContenuDroit.Add(carteBarres);

            var carteAct = CreerCarteSection();
            if (ctrl.Ilots != null && ctrl.Ilots.Length > 1)
            {
                carteAct.Add(CreerLabel("Transférer (énergie conservée) :", 10, true, ColTexteDoux));
                var rowTr = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap, marginTop = 3f, marginBottom = 4f } };
                for (int r = 0; r < ctrl.Ilots.Length; r++)
                {
                    if (r == ctrl.IlotSelection) continue;
                    int cible = r;
                    var b = CreerBouton("→ " + ctrl.Ilots[r].Nom, () => ctrl.TransfererSelectionPublic(cible), 0f);
                    b.style.marginRight = 3f; b.style.marginBottom = 3f;
                    rowTr.Add(b);
                }
                carteAct.Add(rowTr);
            }
            carteAct.Add(CreerBouton("Exporter dans bestiaire/ (.json)", () => ctrl.ExporterSelectionPublic(), 0f));
            zoneContenuDroit.Add(carteAct);

            var carteCerveau = CreerCarteSection();
            var rowC = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center, marginBottom = 4f } };
            lblEnteteCerveau = CreerLabel("Cerveau", 11, true, ColAccentCyan);
            lblEnteteCerveau.style.flexGrow = 1f;
            lblEnteteCerveau.style.overflow = Overflow.Hidden;
            lblEnteteCerveau.style.whiteSpace = WhiteSpace.NoWrap;
            rowC.Add(lblEnteteCerveau);
            rowC.Add(CreerBouton("-", () => inspecteurCerveau.AjusterZoom(1f / 1.25f), 24f));
            rowC.Add(CreerBouton("1×", () => inspecteurCerveau.ReinitialiserVue(), 30f));
            rowC.Add(CreerBouton("+", () => inspecteurCerveau.AjusterZoom(1.25f), 24f));
            rowC.Add(CreerBouton("[ ]", () => OuvrirModaleCerveau(true), 28f));
            carteCerveau.Add(rowC);

            carteCerveau.Add(inspecteurCerveau);

            lblInfoSurvolCerveau = CreerLabel("Molette : zoom · Glisser : pan · Survoler un neurone", 9, false, ColTexteDoux);
            lblInfoSurvolCerveau.style.marginTop = 3f;
            lblInfoSurvolCerveau.style.whiteSpace = WhiteSpace.Normal;
            carteCerveau.Add(lblInfoSurvolCerveau);

            zoneContenuDroit.Add(carteCerveau);
        }

        private void MettreAJourValeursInspecteurCreature(DetailCreature d)
        {
            lblTitreInspecteur.text = $"#{d.id} · {PlaneteTempsReel3D.NomClassePublic(d.classe)} ({d.ilot})";
            string orig = ctrl.NomOriginePublic(d.ilot_origine);
            bool native = ctrl.IlotSelection >= 0 && ctrl.Ilots != null && ctrl.Ilots[ctrl.IlotSelection].Stats.CodeIlot == d.ilot_origine;
            lblBio1.text = $"Gén. {d.generation} · Âge {d.age_s:0.0} s · r={d.rayon:0.00} · Alt {d.altitude:0.0} m · Desc. {d.descendants}";
            lblBio2.text = (native ? $"Native ({orig})" : $"Migrante ({orig})")
                + (d.est_recurrent ? " · CTRNN actif" : " · Réactif")
                + (d.reproduction_sexuee ? $" · Espèce #{d.espece_id}" : "");
            lblBioMorpho.text = d.morphologie_resume ?? "";
            lblBioMorpho.style.display = string.IsNullOrEmpty(d.morphologie_resume) ? DisplayStyle.None : DisplayStyle.Flex;

            float ratioE = d.energie_max > 0f ? Mathf.Clamp01(d.energie / d.energie_max) : 0f;
            bEnergie.MettreAJour($"Énergie : {d.energie:0.0} / {d.energie_max:0}", ratioE);
            bFaim.MettreAJour($"Faim : {d.faim * 100f:0} %", d.faim);
            bPeur.MettreAJour($"Peur : {d.peur * 100f:0} %", d.peur);
            bFatigue.MettreAJour($"Fatigue : {d.fatigue * 100f:0} %", d.fatigue);
            bEffort.MettreAJour($"Effort : {d.effort:0.00} (seuil 0,50)", d.effort);
            string tagNoct = d.vision_nocturne >= 0.60f ? "Nocturne" : (d.vision_nocturne >= 0.25f ? "Crépusculaire" : "Diurne");
            bNoct.MettreAJour($"Vision nocturne : {d.vision_nocturne * 100f:0} % ({tagNoct})", d.vision_nocturne);

            bDelta.MettreAJour($"DeltaNet : {d.plasticite_delta * 100f:0} %", d.plasticite_delta, null, d.flore_actif);
            bool showVal = d.flore_actif && d.memoire_delta != null && d.memoire_delta.Length >= 4;
            rowDeltaValences.style.display = showVal ? DisplayStyle.Flex : DisplayStyle.None;
            if (showVal)
            {
                string[] nomsEsp = { "Herbe", "Or", "Pourp", "Cyan" };
                for (int e = 0; e < 4; e++)
                {
                    float v = Mathf.Clamp(d.memoire_delta[e], -1f, 1f);
                    Color colV = v > 0.08f ? ColAccentVert : (v < -0.08f ? new Color(0.90f, 0.26f, 0.26f) : new Color(0.34f, 0.38f, 0.44f));
                    string tag = e == d.flore_fruit ? "★" : (e == d.flore_toxique ? "☠" : "");
                    bDeltaVal[e].MettreAJour($"{nomsEsp[e]}{tag} {v:+0.0;-0.0;0}", Mathf.Abs(v), colV, true);
                }
            }

            bSocial.MettreAJour($"Carapace : {d.carapace * 100f:0} % · Cri : {d.cri * 100f:0} %", Mathf.Max(d.carapace, d.cri), null, d.social_actif);
            string tagAq = d.aquatique > 0.75f ? "Aquatique" : (d.aquatique >= 0.25f ? "Amphibie" : "Terrestre");
            bAquatique.MettreAJour($"Milieu : {d.aquatique * 100f:0} % ({tagAq})", d.aquatique, null, d.vie_aquatique);
            string tagV = d.hauteur_vol > 0.4f ? $"En vol +{d.hauteur_vol:0.0} m" : (d.vol >= 0.30f ? "Ailé" : "Sol");
            bVol.MettreAJour($"Vol : {d.vol * 100f:0} % ({tagV})", d.vol, null, d.vol_actif);
            bCamo.MettreAJour($"Camouflage : {d.camouflage * 100f:0} %", d.camouflage, null, d.cognition_actif);
            bVenin.MettreAJour($"Venin : {d.venin * 100f:0} %" + (d.empoisonnement > 0.05f ? $" · Empois. {d.empoisonnement * 100f:0}%" : ""), d.venin, null, d.ecologie_actif);
            bHebb.MettreAJour($"Plasticité Hebb : {d.plasticite_hebb * 100f:0} % · Δw={d.derive_hebb_moy:0.000} · μ={d.neuromodulateur:+0.00;-0.00;0}", d.plasticite_hebb, null, d.hebb_actif);
            bNiche.MettreAJour($"Niche : Poche {d.energie_transportee:0.0} · Abri {d.abri_nid * 100f:0}% · Act {d.action_niche * 100f:0}%", Mathf.Max(d.abri_nid, d.action_niche), null, d.niche_actif);
            string stereo = d.audition_stereo ? "Stéréo" : "Mono";
            bSigA.MettreAJour($"Signal A ({stereo}) : {d.signal_a * 100f:0} % · Écoute {d.ecoute_a * 100f:0} %", Mathf.Max(d.signal_a, d.ecoute_a), null, d.culture_actif);
            bSigB.MettreAJour($"Signal B ({stereo}) : {d.signal_b * 100f:0} % · Écoute {d.ecoute_b * 100f:0} %", Mathf.Max(d.signal_b, d.ecoute_b), null, d.culture_actif);

            int nCables = PlaneteTempsReel3D.CompterCablesActifsPublic(d);
            lblEnteteCerveau.text = $"Cerveau ({d.neurones_caches?.Length ?? 0}c · {nCables} câb.)";
            inspecteurCerveau.DefinirDetail(d);
        }

        private void DessinerInspecteurVegetation()
        {
            if (cleContenuDroit == "veg") return;
            cleContenuDroit = "veg";
            if (inspecteurCerveau.parent != null) inspecteurCerveau.RemoveFromHierarchy();
            zoneContenuDroit.Clear();

            ctrl.RemplirResumeVegetation(out string titre, out string[] lignes);
            lblTitreInspecteur.text = titre;
            var carte = CreerCarteSection();
            foreach (string l in lignes)
                carte.Add(CreerLabel(l, 11, false, ColTexte));
            zoneContenuDroit.Add(carte);
        }

        private void DessinerInspecteurParcelle96()
        {
            int id = ctrl.ParcelleSelectionnee96;
            string cle = $"p96_{id}";
            if (cleContenuDroit == cle) return;
            if (ctrl.terrain3D == null || ctrl.terrain3D.Parcelles96 == null || id < 0 || id >= ctrl.terrain3D.Parcelles96.Length)
                return;
            InfoParcelle96 p = ctrl.terrain3D.Parcelles96[id];
            lblTitreInspecteur.text = $"Parcelle #{p.Id + 1} / 96";
            cleContenuDroit = cle;
            if (inspecteurCerveau.parent != null) inspecteurCerveau.RemoveFromHierarchy();
            zoneContenuDroit.Clear();

            var carte = CreerCarteSection();
            carte.Add(CreerLabel($"Région : {p.NomRegion}", 11, true, ColTexte));
            carte.Add(CreerLabel($"Biome : {CartePlanete96.NomBiome(p.Biome)}", 11, false, ColTexteDoux));
            carte.Add(CreerLabel($"Statut local : {p.Statut}", 10, false, ColTexte));

            EtatParcelleGrille live = ctrl.ClientGrille?.TrouverParcelleLive(p.Id);
            if (live != null && !string.IsNullOrEmpty(live.noeud_id))
                carte.Add(CreerLabel($"Grande Grille : occupée par {live.pseudo} ({live.noeud_id})", 11, true, ColAccentVert));
            else
                carte.Add(CreerLabel("Grande Grille : libre (prête à être attribuée à un volontaire)", 10, false, ColAccentCyan));

            var bCentrer = CreerBouton("Centrer la caméra sur cette parcelle", () => ctrl.CentrerSurParcelle96(p.Id), 0f);
            bCentrer.style.marginTop = 8f;
            carte.Add(bCentrer);
            zoneContenuDroit.Add(carte);
        }

        // -------------------------------------------------------------------
        // Primitives UI Toolkit autonomes (sans .tss requis)
        // -------------------------------------------------------------------

        private static VisualElement CreerConteneurPanneau()
        {
            var v = new VisualElement { pickingMode = PickingMode.Position };
            v.style.backgroundColor = ColFondPanneau;
            AppliquerBordure(v, ColBord);
            AppliquerArrondi(v, 10f);
            return v;
        }

        private static VisualElement CreerCarteSection()
        {
            var v = new VisualElement();
            v.style.backgroundColor = ColCarte;
            AppliquerBordure(v, new Color(0.18f, 0.28f, 0.42f, 0.65f));
            AppliquerArrondi(v, 7f);
            v.style.paddingLeft = 8f; v.style.paddingRight = 8f;
            v.style.paddingTop = 6f; v.style.paddingBottom = 6f;
            v.style.marginBottom = 6f;
            return v;
        }

        private static VisualElement CreerFondModale()
        {
            var m = new VisualElement { pickingMode = PickingMode.Position };
            m.style.position = Position.Absolute;
            m.style.left = 0f; m.style.top = 0f; m.style.right = 0f; m.style.bottom = 0f;
            m.style.backgroundColor = new Color(0.02f, 0.035f, 0.07f, 0.72f);
            m.style.justifyContent = Justify.Center;
            m.style.alignItems = Align.Center;
            m.style.display = DisplayStyle.None;
            return m;
        }

        private static VisualElement CreerCarteModale(float largeur)
        {
            var c = CreerConteneurPanneau();
            c.style.width = largeur;
            c.style.paddingLeft = 18f; c.style.paddingRight = 18f;
            c.style.paddingTop = 14f; c.style.paddingBottom = 14f;
            c.style.backgroundColor = new Color(0.06f, 0.09f, 0.15f, 0.96f);
            return c;
        }

        private static Button CreerBouton(string texte, Action onClick, float largeur)
        {
            var b = new Button(onClick) { text = texte };
            b.style.backgroundColor = ColBouton;
            b.style.color = ColTexte;
            b.style.fontSize = 11;
            b.style.height = 24f;
            b.style.paddingLeft = 6f; b.style.paddingRight = 6f;
            b.style.marginLeft = 1f; b.style.marginRight = 2f;
            b.style.marginTop = 0f; b.style.marginBottom = 0f;
            b.style.whiteSpace = WhiteSpace.NoWrap;
            AppliquerBordure(b, new Color(0.24f, 0.36f, 0.52f, 0.70f));
            AppliquerArrondi(b, 5f);
            if (largeur > 0f) b.style.width = largeur;
            return b;
        }

        private static SwitchUi CreerInterrupteur(string libelle, bool initial, Action<bool> surChange, float largeur)
        {
            var sw = new SwitchUi { Libelle = libelle };
            sw.Bouton = CreerBouton("", () =>
            {
                sw.Definir(!sw.Valeur);
                surChange?.Invoke(sw.Valeur);
            }, largeur);
            sw.Definir(initial);
            return sw;
        }

        private static TextField CreerChampTexte(string initial, Action<string> surChange)
        {
            var tf = new TextField { value = initial ?? "" };
            tf.style.height = 24f;
            tf.style.marginLeft = 0f; tf.style.marginRight = 0f;
            tf.style.marginTop = 2f; tf.style.marginBottom = 2f;
            tf.style.backgroundColor = ColChampFond;
            tf.style.color = ColTexte;
            tf.style.fontSize = 11;
            AppliquerBordure(tf, ColChampBord);
            AppliquerArrondi(tf, 5f);
            VisualElement inner = tf.Q("unity-text-input");
            if (inner != null)
            {
                inner.style.backgroundColor = ColChampFond;
                inner.style.color = ColTexte;
                inner.style.paddingLeft = 6f;
                inner.style.paddingRight = 6f;
                inner.style.paddingTop = 3f;
                inner.style.paddingBottom = 3f;
                inner.style.borderTopWidth = 0f; inner.style.borderBottomWidth = 0f;
                inner.style.borderLeftWidth = 0f; inner.style.borderRightWidth = 0f;
            }
            if (surChange != null)
                tf.RegisterValueChangedCallback(e => surChange(e.newValue));
            return tf;
        }

        private static Button CreerBoutonAccueil(string texte, Color fond, Action onClick)
        {
            var b = CreerBouton(texte, onClick, 0f);
            b.style.height = 40f;
            b.style.fontSize = 13;
            b.style.backgroundColor = fond;
            b.style.marginBottom = 7f;
            b.style.unityTextAlign = TextAnchor.MiddleCenter;
            return b;
        }

        private static Label CreerLabel(string texte, int taille, bool gras, Color couleur)
        {
            var l = new Label(texte);
            l.style.fontSize = taille;
            l.style.unityFontStyleAndWeight = gras ? FontStyle.Bold : FontStyle.Normal;
            l.style.color = couleur;
            l.style.marginTop = 1f; l.style.marginBottom = 1f;
            return l;
        }

        private static BarreStatUi CreerBarre(string libelle, float fraction, Color couleur)
        {
            var fond = new VisualElement();
            fond.style.height = 17f;
            fond.style.marginBottom = 3f;
            fond.style.backgroundColor = new Color(0.05f, 0.08f, 0.13f, 0.95f);
            AppliquerArrondi(fond, 4f);
            fond.style.overflow = Overflow.Hidden;
            fond.style.justifyContent = Justify.Center;

            var rempl = new VisualElement { pickingMode = PickingMode.Ignore };
            rempl.style.position = Position.Absolute;
            rempl.style.left = 0f; rempl.style.top = 0f; rempl.style.bottom = 0f;
            rempl.style.width = Length.Percent(Mathf.Clamp01(fraction) * 100f);
            rempl.style.backgroundColor = new Color(couleur.r, couleur.g, couleur.b, 0.76f);
            fond.Add(rempl);

            var lbl = CreerLabel(libelle, 10, false, ColTexte);
            lbl.pickingMode = PickingMode.Ignore;
            lbl.style.paddingLeft = 6f;
            fond.Add(lbl);
            return new BarreStatUi { Racine = fond, Remplissage = rempl, Texte = lbl };
        }

        private static VisualElement CreerSeparateurVertical()
        {
            return new VisualElement
            {
                pickingMode = PickingMode.Ignore,
                style =
                {
                    width = 1f,
                    height = 20f,
                    marginLeft = 5f,
                    marginRight = 5f,
                    backgroundColor = new Color(0.24f, 0.35f, 0.48f, 0.65f)
                }
            };
        }

        private static void AppliquerBordure(VisualElement v, Color c)
        {
            v.style.borderTopWidth = 1f; v.style.borderBottomWidth = 1f;
            v.style.borderLeftWidth = 1f; v.style.borderRightWidth = 1f;
            v.style.borderTopColor = c; v.style.borderBottomColor = c;
            v.style.borderLeftColor = c; v.style.borderRightColor = c;
        }

        private static void AppliquerArrondi(VisualElement v, float r)
        {
            v.style.borderTopLeftRadius = r; v.style.borderTopRightRadius = r;
            v.style.borderBottomLeftRadius = r; v.style.borderBottomRightRadius = r;
        }
    }
}
