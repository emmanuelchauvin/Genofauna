//! Fichier de rejeu (`.gfrj`) : l'enregistrement d'une simulation, que la
//! visionneuse rejoue sans exécuter aucune règle du monde.
//!
//! Ce module ne fait aucune entrée-sortie : il transforme des données en
//! octets (encodeur) et des octets en données (décodeur). C'est l'atelier
//! qui écrit et lit les fichiers. Le format, octet par octet, est décrit
//! dans `docs/FORMAT-REJEU.md`.
//!
//! Structure du fichier :
//! - signature `GFRJ`, version du format (u16), en-tête (longueur u32 +
//!   contenu) ;
//! - puis une suite de **blocs** `type u8 + longueur u32 + contenu` :
//!   image (`0x01`), empreinte de contrôle (`0x02`), fin (`0xFF`).
//!
//! L'encodeur est **incrémental** : chaque fonction produit les octets d'un
//! morceau, que l'atelier écrit aussitôt. Un fichier interrompu contient
//! donc toutes les images terminées ; le décodeur les lit et signale la
//! troncature par un avertissement.
//!
//! Tout est petit-boutiste ; flottants en f32, énergies en i64 (millièmes).

use std::fmt;

use crate::cerveau::{Cable, Cerveau};
use crate::energie::Energie;
use crate::entites::{Identifiant, RAYON_BILLE};
use crate::evenements::{DescriptionCreature, Evenement, OrigineGranule};
use crate::geometrie::Vec2;
use crate::monde::Monde;
use crate::organes::{Organe, TypeOrgane};

/// Les quatre premiers octets d'un fichier de rejeu.
pub const SIGNATURE: [u8; 4] = *b"GFRJ";
/// Version du format écrite par cet encodeur, la seule que lit le décodeur.
pub const VERSION_FORMAT: u16 = 1;
/// Une empreinte de contrôle toutes les `IMAGES_PAR_CONTROLE` images.
pub const IMAGES_PAR_CONTROLE: u64 = 300;

const BLOC_IMAGE: u8 = 0x01;
const BLOC_CONTROLE: u8 = 0x02;
const BLOC_FIN: u8 = 0xFF;

const EVT_APPARITION_GRANULE: u8 = 1;
const EVT_RETRAIT_GRANULE: u8 = 2;
const EVT_NAISSANCE: u8 = 3;
const EVT_REPAS: u8 = 4;
const EVT_MORT: u8 = 5;

// --- Données --------------------------------------------------------------

/// En-tête : de quoi refaire la simulation (configuration complète et
/// graine) et de quoi l'afficher sans lire le TOML (dimensions, rayons...).
#[derive(Debug, Clone, PartialEq)]
pub struct EnteteRejeu {
    /// Version du cœur qui a produit le fichier (par exemple « 0.1.0 »).
    pub version_coeur: String,
    /// Configuration complète du monde, en texte TOML.
    pub config_toml: String,
    /// Graine de la simulation (celle qui fait foi pour `rejeu-verifier`).
    pub graine: u64,
    pub largeur: f32,
    pub hauteur: f32,
    /// Durée simulée d'un pas, en secondes.
    pub pas_de_temps: f32,
    /// Une image tous les `pas_par_image` pas.
    pub pas_par_image: u32,
    pub energie_totale_max: Energie,
    pub energie_par_granule: Energie,
    pub energie_max_creature: Energie,
    pub rayon_granule: f32,
    pub rayon_bille: f32,
    pub portee_oeil: f32,
    pub demi_angle_oeil: f32,
}

impl EnteteRejeu {
    /// En-tête d'un rejeu du monde `monde`, dont la configuration est
    /// donnée en texte TOML.
    pub fn de(monde: &Monde, config_toml: String, pas_par_image: u32) -> Self {
        let c = monde.config();
        Self {
            version_coeur: crate::version().to_string(),
            config_toml,
            graine: c.graine,
            largeur: c.largeur,
            hauteur: c.hauteur,
            pas_de_temps: c.pas_de_temps,
            pas_par_image,
            energie_totale_max: Energie::depuis_unites(c.energie_totale_max),
            energie_par_granule: Energie::depuis_unites(c.energie_par_granule),
            energie_max_creature: Energie::depuis_unites(c.creatures.energie_max),
            rayon_granule: c.rayon_granule,
            rayon_bille: RAYON_BILLE,
            portee_oeil: c.creatures.portee_oeil,
            demi_angle_oeil: c.creatures.demi_angle_oeil,
        }
    }
}

/// État d'une créature dans une image.
#[derive(Debug, Clone, PartialEq)]
pub struct EtatCreature {
    pub id: Identifiant,
    pub position: Vec2,
    pub orientation: f32,
    /// Énergie de réserve (sans l'énergie du corps).
    pub energie: Energie,
    /// Entrées du cerveau (intensités vues par les yeux).
    pub entrees: Vec<f32>,
    /// Sorties du cerveau (commandes des déplaceurs).
    pub sorties: Vec<f32>,
}

/// État d'une bille d'essai dans une image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EtatBille {
    pub id: Identifiant,
    pub position: Vec2,
}

/// Résumé du monde dans une image : de quoi contrôler la reconstitution
/// des granules et tracer les courbes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resume {
    pub nombre_granules: u32,
    pub energie_granules: Energie,
    /// Énergie des créatures vivantes (réserve + corps).
    pub energie_creatures: Energie,
    pub reservoir: Energie,
}

/// Une image : l'état du monde après le pas `pas`, et les événements
/// survenus depuis l'image précédente.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageRejeu {
    pub pas: u64,
    pub creatures: Vec<EtatCreature>,
    pub billes: Vec<EtatBille>,
    pub evenements: Vec<Evenement>,
    pub resume: Resume,
}

impl ImageRejeu {
    /// Image du monde tel qu'il est, avec les événements donnés.
    pub fn de(monde: &Monde, evenements: Vec<Evenement>) -> Self {
        let creatures = monde
            .creatures()
            .iter()
            .map(|c| EtatCreature {
                id: c.id,
                position: c.corps.position,
                orientation: c.corps.orientation,
                energie: c.energie,
                entrees: c.entrees.clone(),
                sorties: c.commandes.clone(),
            })
            .collect();
        let billes = monde
            .billes()
            .iter()
            .map(|b| EtatBille {
                id: b.id,
                position: b.corps.position,
            })
            .collect();
        let resume = Resume {
            nombre_granules: monde.granules().len() as u32,
            energie_granules: monde.energie_granules(),
            energie_creatures: monde.creatures().iter().map(|c| c.energie_totale()).sum(),
            reservoir: monde.reservoir(),
        };
        Self {
            pas: monde.nombre_de_pas(),
            creatures,
            billes,
            evenements,
            resume,
        }
    }
}

/// Empreinte du monde relevée après le pas `pas` (image `image`), pour
/// `rejeu-verifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmpreinteControle {
    pub image: u64,
    pub pas: u64,
    pub empreinte: u64,
}

/// Bloc de fin : le fichier est complet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinRejeu {
    pub nombre_images: u64,
    pub pas_final: u64,
    pub empreinte_finale: u64,
}

/// Un rejeu décodé.
#[derive(Debug, Clone, PartialEq)]
pub struct Rejeu {
    pub entete: EnteteRejeu,
    pub images: Vec<ImageRejeu>,
    pub controles: Vec<EmpreinteControle>,
    /// `None` si le fichier est incomplet.
    pub fin: Option<FinRejeu>,
    /// Message en français si le fichier est incomplet (lisible jusqu'à la
    /// dernière image complète).
    pub avertissement: Option<String>,
}

impl Rejeu {
    /// Tous les événements, dans l'ordre.
    pub fn evenements(&self) -> impl Iterator<Item = &Evenement> {
        self.images.iter().flat_map(|image| image.evenements.iter())
    }
}

/// Erreur de lecture d'un rejeu (fichier illisible).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErreurRejeu(pub String);

impl fmt::Display for ErreurRejeu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ErreurRejeu {}

// --- Enregistreur ---------------------------------------------------------

/// Enregistre une simulation au fil des pas : décide quand produire une
/// image, une empreinte de contrôle, et le bloc de fin. Renvoie des
/// octets ; c'est l'appelant (l'atelier) qui les écrit.
///
/// Le monde doit être journalisé (`Monde::nouveau_journalise`).
#[derive(Debug)]
pub struct Enregistreur {
    pas_par_image: u64,
    /// Nombre d'images déjà produites.
    nombre_images: u64,
    /// Pas de la dernière image produite.
    pas_derniere_image: u64,
}

impl Enregistreur {
    /// Commence l'enregistrement : en-tête, puis image 0 (état de départ et
    /// événements du démarrage) et sa première empreinte de contrôle.
    ///
    /// # Panics
    /// Si le monde n'est pas journalisé, ou si `pas_par_image` vaut 0
    /// (erreurs de programmation).
    pub fn demarrer(monde: &mut Monde, config_toml: String, pas_par_image: u32) -> (Self, Vec<u8>) {
        assert!(
            monde.est_journalise(),
            "le rejeu demande un monde journalisé"
        );
        assert!(pas_par_image > 0, "pas_par_image doit être au moins 1");
        let mut enregistreur = Self {
            pas_par_image: u64::from(pas_par_image),
            nombre_images: 0,
            pas_derniere_image: 0,
        };
        let mut octets = encoder_entete(&EnteteRejeu::de(monde, config_toml, pas_par_image));
        octets.extend(enregistreur.image(monde));
        (enregistreur, octets)
    }

    /// À appeler après chaque pas : produit une image tous les
    /// `pas_par_image` pas (sinon, rien).
    pub fn apres_pas(&mut self, monde: &mut Monde) -> Vec<u8> {
        if monde.nombre_de_pas().is_multiple_of(self.pas_par_image) {
            self.image(monde)
        } else {
            Vec::new()
        }
    }

    /// Termine l'enregistrement : une dernière image si le dernier pas
    /// n'en a pas eu, puis le bloc de fin.
    pub fn terminer(mut self, monde: &mut Monde) -> Vec<u8> {
        let mut octets = Vec::new();
        if monde.nombre_de_pas() != self.pas_derniere_image {
            octets.extend(self.image(monde));
        }
        octets.extend(encoder_fin(&FinRejeu {
            nombre_images: self.nombre_images,
            pas_final: monde.nombre_de_pas(),
            empreinte_finale: monde.empreinte(),
        }));
        octets
    }

    /// Nombre d'images produites jusqu'ici.
    pub fn nombre_images(&self) -> u64 {
        self.nombre_images
    }

    /// Image de l'état actuel (avec les événements depuis l'image
    /// précédente), suivie d'une empreinte de contrôle toutes les
    /// `IMAGES_PAR_CONTROLE` images.
    fn image(&mut self, monde: &mut Monde) -> Vec<u8> {
        let numero = self.nombre_images;
        let evenements = monde.prendre_evenements();
        let mut octets = encoder_image(&ImageRejeu::de(monde, evenements));
        if numero.is_multiple_of(IMAGES_PAR_CONTROLE) {
            octets.extend(encoder_controle(&EmpreinteControle {
                image: numero,
                pas: monde.nombre_de_pas(),
                empreinte: monde.empreinte(),
            }));
        }
        self.nombre_images += 1;
        self.pas_derniere_image = monde.nombre_de_pas();
        octets
    }
}

// --- Encodeur -------------------------------------------------------------

/// Octets du début du fichier : signature, version, en-tête.
pub fn encoder_entete(entete: &EnteteRejeu) -> Vec<u8> {
    let mut contenu = Ecrivain::default();
    contenu.texte(&entete.version_coeur);
    contenu.texte(&entete.config_toml);
    contenu.u64(entete.graine);
    contenu.f32(entete.largeur);
    contenu.f32(entete.hauteur);
    contenu.f32(entete.pas_de_temps);
    contenu.u32(entete.pas_par_image);
    contenu.energie(entete.energie_totale_max);
    contenu.energie(entete.energie_par_granule);
    contenu.energie(entete.energie_max_creature);
    contenu.f32(entete.rayon_granule);
    contenu.f32(entete.rayon_bille);
    contenu.f32(entete.portee_oeil);
    contenu.f32(entete.demi_angle_oeil);

    let mut sortie = Ecrivain::default();
    sortie.octets.extend_from_slice(&SIGNATURE);
    sortie.u16(VERSION_FORMAT);
    sortie.u32(contenu.octets.len() as u32);
    sortie.octets.extend_from_slice(&contenu.octets);
    sortie.octets
}

/// Octets d'un bloc image.
pub fn encoder_image(image: &ImageRejeu) -> Vec<u8> {
    let mut e = Ecrivain::default();
    e.u64(image.pas);
    e.u32(image.creatures.len() as u32);
    for c in &image.creatures {
        e.u64(c.id);
        e.vec2(c.position);
        e.f32(c.orientation);
        e.energie(c.energie);
        e.liste_f32(&c.entrees);
        e.liste_f32(&c.sorties);
    }
    e.u32(image.billes.len() as u32);
    for b in &image.billes {
        e.u64(b.id);
        e.vec2(b.position);
    }
    e.u32(image.evenements.len() as u32);
    for evenement in &image.evenements {
        e.evenement(evenement);
    }
    let r = &image.resume;
    e.u32(r.nombre_granules);
    e.energie(r.energie_granules);
    e.energie(r.energie_creatures);
    e.energie(r.reservoir);
    bloc(BLOC_IMAGE, e.octets)
}

/// Octets d'un bloc d'empreinte de contrôle.
pub fn encoder_controle(controle: &EmpreinteControle) -> Vec<u8> {
    let mut e = Ecrivain::default();
    e.u64(controle.image);
    e.u64(controle.pas);
    e.u64(controle.empreinte);
    bloc(BLOC_CONTROLE, e.octets)
}

/// Octets du bloc de fin.
pub fn encoder_fin(fin: &FinRejeu) -> Vec<u8> {
    let mut e = Ecrivain::default();
    e.u64(fin.nombre_images);
    e.u64(fin.pas_final);
    e.u64(fin.empreinte_finale);
    bloc(BLOC_FIN, e.octets)
}

/// Encode un rejeu complet d'un coup. Les contrôles sont placés juste
/// après leur image, comme le fait l'atelier.
pub fn encoder(rejeu: &Rejeu) -> Vec<u8> {
    let mut octets = encoder_entete(&rejeu.entete);
    for (numero, image) in rejeu.images.iter().enumerate() {
        octets.extend(encoder_image(image));
        for controle in rejeu.controles.iter().filter(|c| c.image == numero as u64) {
            octets.extend(encoder_controle(controle));
        }
    }
    if let Some(fin) = &rejeu.fin {
        octets.extend(encoder_fin(fin));
    }
    octets
}

fn bloc(type_bloc: u8, contenu: Vec<u8>) -> Vec<u8> {
    let mut e = Ecrivain::default();
    e.u8(type_bloc);
    e.u32(contenu.len() as u32);
    e.octets.extend(contenu);
    e.octets
}

/// Accumule des octets petit-boutistes.
#[derive(Default)]
struct Ecrivain {
    octets: Vec<u8>,
}

impl Ecrivain {
    fn u8(&mut self, v: u8) {
        self.octets.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.octets.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.octets.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.octets.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.octets.extend_from_slice(&v.to_le_bytes());
    }
    fn energie(&mut self, v: Energie) {
        self.octets.extend_from_slice(&v.milliemes().to_le_bytes());
    }
    fn vec2(&mut self, v: Vec2) {
        self.f32(v.x);
        self.f32(v.y);
    }
    /// Texte UTF-8 précédé de sa longueur en octets (u32).
    fn texte(&mut self, t: &str) {
        self.u32(t.len() as u32);
        self.octets.extend_from_slice(t.as_bytes());
    }
    /// Liste de flottants précédée de sa longueur (u16).
    fn liste_f32(&mut self, valeurs: &[f32]) {
        self.u16(valeurs.len() as u16);
        for &v in valeurs {
            self.f32(v);
        }
    }

    fn evenement(&mut self, evenement: &Evenement) {
        match evenement {
            Evenement::ApparitionGranule {
                id,
                position,
                energie,
                origine,
            } => {
                self.u8(EVT_APPARITION_GRANULE);
                self.u64(*id);
                self.vec2(*position);
                self.energie(*energie);
                self.u8(match origine {
                    OrigineGranule::Depart => 0,
                    OrigineGranule::Repousse => 1,
                    OrigineGranule::Carcasse => 2,
                });
            }
            Evenement::RetraitGranule { id } => {
                self.u8(EVT_RETRAIT_GRANULE);
                self.u64(*id);
            }
            Evenement::Naissance(d) => {
                self.u8(EVT_NAISSANCE);
                self.description(d);
            }
            Evenement::Repas {
                creature,
                granule,
                energie,
            } => {
                self.u8(EVT_REPAS);
                self.u64(*creature);
                self.u64(*granule);
                self.energie(*energie);
            }
            Evenement::Mort {
                id,
                age,
                granules_mangees,
            } => {
                self.u8(EVT_MORT);
                self.u64(*id);
                self.u64(*age);
                self.u64(*granules_mangees);
            }
        }
    }

    fn description(&mut self, d: &DescriptionCreature) {
        self.u64(d.id);
        self.f32(d.rayon);
        self.f32(d.masse);
        self.energie(d.energie_corps);
        self.u16(d.organes.len() as u16);
        for organe in &d.organes {
            self.u8(match organe.type_organe {
                TypeOrgane::Oeil => 0,
                TypeOrgane::Deplaceur => 1,
                TypeOrgane::Bouche => 2,
            });
            self.vec2(organe.position);
            self.f32(organe.orientation);
        }
        self.u8(u8::from(d.hasard));
        let c = &d.cerveau;
        self.u16(c.nombre_entrees as u16);
        self.u16(c.nombre_sorties as u16);
        // Format v1 : seuls les câbles actifs sont écrits (le format v2
        // transmettra aussi les câbles inactifs).
        let actifs: Vec<_> = c.cables.iter().filter(|cable| cable.actif).collect();
        self.u32(actifs.len() as u32);
        for cable in actifs {
            self.u16(cable.source as u16);
            self.u16(cable.cible as u16);
            self.f32(cable.poids);
        }
        self.liste_f32(&c.biais);
    }
}

// --- Décodeur -------------------------------------------------------------

/// Décode un fichier de rejeu.
///
/// - Signature absente, version inconnue, en-tête incomplet ou contenu
///   incohérent : erreur.
/// - Dernier bloc incomplet ou bloc de fin absent : le rejeu est lisible
///   jusqu'à la dernière image complète, avec un avertissement.
pub fn decoder(octets: &[u8]) -> Result<Rejeu, ErreurRejeu> {
    let mut l = Lecteur::new(octets);
    let signature = l.octets(4).map_err(|_| pas_un_rejeu())?;
    if signature != SIGNATURE {
        return Err(pas_un_rejeu());
    }
    let version = l.u16().map_err(|_| pas_un_rejeu())?;
    if version != VERSION_FORMAT {
        return Err(ErreurRejeu(format!(
            "version {version} du format de rejeu non prise en charge \
             (version lue : {VERSION_FORMAT}) ; refaites le rejeu avec cet atelier"
        )));
    }
    let entete = l
        .u32()
        .and_then(|n| l.octets(n as usize))
        .and_then(|contenu| lire_entete(&mut Lecteur::new(contenu)))
        .map_err(|_| ErreurRejeu("en-tête du rejeu incomplet ou illisible".to_string()))?;

    let mut rejeu = Rejeu {
        entete,
        images: Vec::new(),
        controles: Vec::new(),
        fin: None,
        avertissement: None,
    };
    loop {
        if l.reste() == 0 {
            rejeu.avertissement = Some(format!(
                "fichier incomplet : bloc de fin absent ; lisible jusqu'à l'image {}",
                derniere_image(&rejeu)
            ));
            break;
        }
        // Un bloc dont l'en-tête ou le contenu dépasse la fin du fichier :
        // le fichier a été coupé pendant son écriture.
        let Ok((type_bloc, contenu)) = l
            .u8()
            .and_then(|t| l.u32().and_then(|n| l.octets(n as usize)).map(|c| (t, c)))
        else {
            rejeu.avertissement = Some(format!(
                "fichier tronqué : dernier bloc incomplet ; lisible jusqu'à l'image {}",
                derniere_image(&rejeu)
            ));
            break;
        };
        let mut c = Lecteur::new(contenu);
        let illisible = |quoi: &str| {
            ErreurRejeu(format!(
                "bloc {quoi} illisible après l'image {}",
                derniere_image(&rejeu)
            ))
        };
        match type_bloc {
            BLOC_IMAGE => {
                let image = lire_image(&mut c, &rejeu.entete).map_err(|_| illisible("image"))?;
                rejeu.images.push(image);
            }
            BLOC_CONTROLE => {
                let controle = lire_controle(&mut c).map_err(|_| illisible("de contrôle"))?;
                rejeu.controles.push(controle);
            }
            BLOC_FIN => {
                let fin = lire_fin(&mut c).map_err(|_| illisible("de fin"))?;
                if fin.nombre_images != rejeu.images.len() as u64 {
                    return Err(ErreurRejeu(format!(
                        "bloc de fin incohérent : {} images annoncées, {} lues",
                        fin.nombre_images,
                        rejeu.images.len()
                    )));
                }
                rejeu.fin = Some(fin);
                break;
            }
            // Type inconnu : ignoré (sa longueur permet de le sauter).
            _ => {}
        }
    }
    Ok(rejeu)
}

fn pas_un_rejeu() -> ErreurRejeu {
    ErreurRejeu("ce n'est pas un fichier de rejeu Genofauna (signature GFRJ absente)".to_string())
}

/// Numéro de la dernière image lue (0 s'il n'y en a aucune).
fn derniere_image(rejeu: &Rejeu) -> usize {
    rejeu.images.len().saturating_sub(1)
}

/// Lecture au-delà de la fin des octets disponibles.
#[derive(Debug)]
struct FinDesOctets;

type Lu<T> = Result<T, FinDesOctets>;

/// Lit des valeurs petit-boutistes dans une tranche d'octets.
struct Lecteur<'a> {
    octets: &'a [u8],
    position: usize,
}

impl<'a> Lecteur<'a> {
    fn new(octets: &'a [u8]) -> Self {
        Self {
            octets,
            position: 0,
        }
    }
    fn reste(&self) -> usize {
        self.octets.len() - self.position
    }
    fn octets(&mut self, n: usize) -> Lu<&'a [u8]> {
        if self.reste() < n {
            return Err(FinDesOctets);
        }
        let tranche = &self.octets[self.position..self.position + n];
        self.position += n;
        Ok(tranche)
    }
    fn tableau<const N: usize>(&mut self) -> Lu<[u8; N]> {
        Ok(self.octets(N)?.try_into().expect("longueur vérifiée"))
    }
    fn u8(&mut self) -> Lu<u8> {
        Ok(self.tableau::<1>()?[0])
    }
    fn u16(&mut self) -> Lu<u16> {
        Ok(u16::from_le_bytes(self.tableau()?))
    }
    fn u32(&mut self) -> Lu<u32> {
        Ok(u32::from_le_bytes(self.tableau()?))
    }
    fn u64(&mut self) -> Lu<u64> {
        Ok(u64::from_le_bytes(self.tableau()?))
    }
    fn f32(&mut self) -> Lu<f32> {
        Ok(f32::from_le_bytes(self.tableau()?))
    }
    fn energie(&mut self) -> Lu<Energie> {
        Ok(Energie(i64::from_le_bytes(self.tableau()?)))
    }
    fn vec2(&mut self) -> Lu<Vec2> {
        Ok(Vec2::new(self.f32()?, self.f32()?))
    }
    fn texte(&mut self) -> Lu<String> {
        let n = self.u32()? as usize;
        let octets = self.octets(n)?;
        // Un texte non UTF-8 est traité comme un contenu illisible.
        String::from_utf8(octets.to_vec()).map_err(|_| FinDesOctets)
    }
    fn liste_f32(&mut self) -> Lu<Vec<f32>> {
        let n = self.u16()?;
        (0..n).map(|_| self.f32()).collect()
    }
}

fn lire_entete(l: &mut Lecteur) -> Lu<EnteteRejeu> {
    Ok(EnteteRejeu {
        version_coeur: l.texte()?,
        config_toml: l.texte()?,
        graine: l.u64()?,
        largeur: l.f32()?,
        hauteur: l.f32()?,
        pas_de_temps: l.f32()?,
        pas_par_image: l.u32()?,
        energie_totale_max: l.energie()?,
        energie_par_granule: l.energie()?,
        energie_max_creature: l.energie()?,
        rayon_granule: l.f32()?,
        rayon_bille: l.f32()?,
        portee_oeil: l.f32()?,
        demi_angle_oeil: l.f32()?,
    })
}

fn lire_image(l: &mut Lecteur, entete: &EnteteRejeu) -> Lu<ImageRejeu> {
    let pas = l.u64()?;
    let nombre_creatures = l.u32()?;
    let mut creatures = Vec::with_capacity(nombre_creatures as usize);
    for _ in 0..nombre_creatures {
        creatures.push(EtatCreature {
            id: l.u64()?,
            position: l.vec2()?,
            orientation: l.f32()?,
            energie: l.energie()?,
            entrees: l.liste_f32()?,
            sorties: l.liste_f32()?,
        });
    }
    let nombre_billes = l.u32()?;
    let mut billes = Vec::with_capacity(nombre_billes as usize);
    for _ in 0..nombre_billes {
        billes.push(EtatBille {
            id: l.u64()?,
            position: l.vec2()?,
        });
    }
    let nombre_evenements = l.u32()?;
    let mut evenements = Vec::with_capacity(nombre_evenements as usize);
    for _ in 0..nombre_evenements {
        evenements.push(lire_evenement(l, entete)?);
    }
    let resume = Resume {
        nombre_granules: l.u32()?,
        energie_granules: l.energie()?,
        energie_creatures: l.energie()?,
        reservoir: l.energie()?,
    };
    Ok(ImageRejeu {
        pas,
        creatures,
        billes,
        evenements,
        resume,
    })
}

fn lire_evenement(l: &mut Lecteur, entete: &EnteteRejeu) -> Lu<Evenement> {
    Ok(match l.u8()? {
        EVT_APPARITION_GRANULE => Evenement::ApparitionGranule {
            id: l.u64()?,
            position: l.vec2()?,
            energie: l.energie()?,
            origine: match l.u8()? {
                0 => OrigineGranule::Depart,
                1 => OrigineGranule::Repousse,
                2 => OrigineGranule::Carcasse,
                _ => return Err(FinDesOctets),
            },
        },
        EVT_RETRAIT_GRANULE => Evenement::RetraitGranule { id: l.u64()? },
        EVT_NAISSANCE => Evenement::Naissance(lire_description(l, entete)?),
        EVT_REPAS => Evenement::Repas {
            creature: l.u64()?,
            granule: l.u64()?,
            energie: l.energie()?,
        },
        EVT_MORT => Evenement::Mort {
            id: l.u64()?,
            age: l.u64()?,
            granules_mangees: l.u64()?,
        },
        _ => return Err(FinDesOctets),
    })
}

/// Lit la description d'une créature. Le format v1 ne donne pas les
/// paramètres propres à chaque organe : les yeux reçoivent la portée et le
/// demi-angle de l'en-tête, les déplaceurs une force de 1.
fn lire_description(l: &mut Lecteur, entete: &EnteteRejeu) -> Lu<DescriptionCreature> {
    let id = l.u64()?;
    let rayon = l.f32()?;
    let masse = l.f32()?;
    let energie_corps = l.energie()?;
    let nombre_organes = l.u16()?;
    let mut organes = Vec::with_capacity(nombre_organes as usize);
    for _ in 0..nombre_organes {
        let type_organe = l.u8()?;
        let position = l.vec2()?;
        let orientation = l.f32()?;
        organes.push(match type_organe {
            0 => Organe::oeil(
                position,
                orientation,
                entete.portee_oeil,
                entete.demi_angle_oeil,
            ),
            1 => Organe::deplaceur(position, orientation, 1.0),
            2 => Organe::bouche(position),
            _ => return Err(FinDesOctets),
        });
    }
    let hasard = l.u8()? != 0;
    let nombre_entrees = l.u16()? as usize;
    let nombre_sorties = l.u16()? as usize;
    let nombre_cables = l.u32()?;
    let mut cables = Vec::with_capacity(nombre_cables as usize);
    for _ in 0..nombre_cables {
        cables.push(Cable {
            source: l.u16()? as usize,
            cible: l.u16()? as usize,
            poids: l.f32()?,
            actif: true,
        });
    }
    let biais = l.liste_f32()?;
    // Les biais en surnombre sont ceux des neurones cachés.
    let nombre_caches = biais
        .len()
        .checked_sub(nombre_sorties)
        .ok_or(FinDesOctets)?;
    // Un cerveau incohérent (câble invalide, cycle) rend l'image illisible.
    let cerveau = Cerveau::nouveau(nombre_entrees, nombre_sorties, nombre_caches, cables, biais)
        .map_err(|_| FinDesOctets)?;
    Ok(DescriptionCreature {
        id,
        rayon,
        masse,
        energie_corps,
        organes,
        cerveau,
        hasard,
    })
}

fn lire_controle(l: &mut Lecteur) -> Lu<EmpreinteControle> {
    Ok(EmpreinteControle {
        image: l.u64()?,
        pas: l.u64()?,
        empreinte: l.u64()?,
    })
}

fn lire_fin(l: &mut Lecteur) -> Lu<FinRejeu> {
    Ok(FinRejeu {
        nombre_images: l.u64()?,
        pas_final: l.u64()?,
        empreinte_finale: l.u64()?,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::config::{ConfigCreatures, ConfigMonde, TypeCerveau};

    /// Petit monde vivant : des créatures qui naissent avec peu de réserve
    /// (certaines meurent vite, d'autres mangent), et des billes.
    fn config_test() -> ConfigMonde {
        ConfigMonde {
            graine: 7,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 3000.0,
            granules_initiales: 80,
            debit_nourriture: 3.0,
            billes_essai: 4,
            creatures: ConfigCreatures {
                nombre: 12,
                cerveau: TypeCerveau::Braitenberg,
                energie_initiale: 5.0,
                ..ConfigCreatures::default()
            },
            ..ConfigMonde::default()
        }
    }

    /// Simule `pas` pas en enregistrant une image tous les `k` pas ; renvoie
    /// les octets du rejeu et le monde final.
    fn enregistrer(config: ConfigMonde, pas: u64, k: u32) -> (Vec<u8>, Monde) {
        let (mut monde, _) = Monde::nouveau_journalise(config).unwrap();
        let (mut enregistreur, mut octets) =
            Enregistreur::demarrer(&mut monde, "graine = 7".to_string(), k);
        for _ in 0..pas {
            monde.pas();
            octets.extend(enregistreur.apres_pas(&mut monde));
        }
        octets.extend(enregistreur.terminer(&mut monde));
        (octets, monde)
    }

    #[test]
    fn aller_retour_encoder_decoder() {
        let (octets, monde) = enregistrer(config_test(), 1000, 1);
        let rejeu = decoder(&octets).unwrap();
        assert_eq!(rejeu.avertissement, None);
        assert_eq!(rejeu.images.len(), 1001);
        assert_eq!(rejeu.entete.graine, 7);
        assert_eq!(rejeu.entete.config_toml, "graine = 7");
        assert_eq!(rejeu.entete.version_coeur, crate::version());
        let fin = rejeu.fin.unwrap();
        assert_eq!(fin.pas_final, 1000);
        assert_eq!(fin.empreinte_finale, monde.empreinte());
        // Contrôles aux images 0, 300, 600, 900.
        let images: Vec<u64> = rejeu.controles.iter().map(|c| c.image).collect();
        assert_eq!(images, vec![0, 300, 600, 900]);
        // Ré-encoder le rejeu décodé redonne exactement les mêmes octets.
        assert_eq!(encoder(&rejeu), octets);
        // La dernière image est l'état final du monde.
        let derniere = rejeu.images.last().unwrap();
        assert_eq!(derniere.pas, 1000);
        assert_eq!(derniere.creatures.len(), monde.creatures().len());
        assert_eq!(derniere.billes.len(), 4);
    }

    #[test]
    fn une_image_tous_les_k_pas_et_une_derniere_image_a_la_fin() {
        let (octets, _) = enregistrer(config_test(), 95, 10);
        let rejeu = decoder(&octets).unwrap();
        let pas: Vec<u64> = rejeu.images.iter().map(|i| i.pas).collect();
        assert_eq!(pas, vec![0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 95]);
        assert_eq!(rejeu.entete.pas_par_image, 10);
    }

    #[test]
    fn les_evenements_reconstituent_les_granules_et_les_creatures_de_chaque_image() {
        let (octets, _) = enregistrer(config_test(), 1000, 3);
        let rejeu = decoder(&octets).unwrap();
        let mut granules: BTreeMap<Identifiant, Energie> = BTreeMap::new();
        let mut vivantes: Vec<Identifiant> = Vec::new();
        for image in &rejeu.images {
            for evenement in &image.evenements {
                match evenement {
                    Evenement::ApparitionGranule { id, energie, .. } => {
                        assert!(granules.insert(*id, *energie).is_none());
                    }
                    Evenement::RetraitGranule { id } => {
                        assert!(granules.remove(id).is_some(), "granule {id} inconnue");
                    }
                    Evenement::Naissance(d) => vivantes.push(d.id),
                    Evenement::Mort { id, .. } => vivantes.retain(|v| v != id),
                    Evenement::Repas { .. } => {}
                }
            }
            assert_eq!(granules.len() as u32, image.resume.nombre_granules);
            let energie: Energie = granules.values().copied().sum();
            assert_eq!(energie, image.resume.energie_granules, "pas {}", image.pas);
            let ids: Vec<Identifiant> = image.creatures.iter().map(|c| c.id).collect();
            assert_eq!(ids, vivantes, "pas {}", image.pas);
            // Le cycle fermé se lit aussi dans le résumé.
            let r = image.resume;
            assert_eq!(
                r.energie_granules + r.energie_creatures + r.reservoir,
                rejeu.entete.energie_totale_max
            );
        }
    }

    #[test]
    fn chaque_repas_est_suivi_du_retrait_de_sa_granule() {
        let (octets, _) = enregistrer(config_test(), 1000, 1);
        let rejeu = decoder(&octets).unwrap();
        let evenements: Vec<&Evenement> = rejeu.evenements().collect();
        let mut repas = 0;
        for (i, evenement) in evenements.iter().enumerate() {
            if let Evenement::Repas { granule, .. } = evenement {
                repas += 1;
                assert_eq!(
                    evenements[i + 1],
                    &Evenement::RetraitGranule { id: *granule }
                );
            }
        }
        assert!(repas > 0, "le test doit contenir des repas");
    }

    #[test]
    fn les_morts_et_les_repas_du_rejeu_egalent_les_statistiques() {
        let (octets, monde) = enregistrer(config_test(), 1000, 7);
        let rejeu = decoder(&octets).unwrap();
        let stats = monde.statistiques();
        let compter = |filtre: fn(&Evenement) -> bool| {
            rejeu.evenements().filter(|e| filtre(e)).count() as u64
        };
        let morts = compter(|e| matches!(e, Evenement::Mort { .. }));
        let repas = compter(|e| matches!(e, Evenement::Repas { .. }));
        let naissances = compter(|e| matches!(e, Evenement::Naissance(_)));
        let carcasses = compter(|e| {
            matches!(
                e,
                Evenement::ApparitionGranule {
                    origine: OrigineGranule::Carcasse,
                    ..
                }
            )
        });
        assert!(morts > 0, "le test doit contenir des morts");
        assert_eq!(morts, stats.morts);
        assert_eq!(repas, stats.granules_mangees);
        assert_eq!(naissances, 12);
        assert_eq!(carcasses, stats.granules_de_carcasse);
    }

    #[test]
    fn le_journal_ne_change_pas_la_simulation() {
        let (mut journalise, _) = Monde::nouveau_journalise(config_test()).unwrap();
        let mut ordinaire = Monde::nouveau(config_test()).unwrap();
        assert_eq!(journalise.empreinte(), ordinaire.empreinte());
        for _ in 0..1000 {
            journalise.pas();
            ordinaire.pas();
        }
        assert_eq!(journalise.empreinte(), ordinaire.empreinte());
        assert!(!journalise.prendre_evenements().is_empty());
        assert!(ordinaire.prendre_evenements().is_empty());
    }

    #[test]
    fn un_fichier_tronque_reste_lisible_avec_un_avertissement() {
        let (octets, _) = enregistrer(config_test(), 100, 1);
        let complet = decoder(&octets).unwrap();

        // Coupé au milieu : les images complètes sont lues.
        let moitie = decoder(&octets[..octets.len() / 2]).unwrap();
        assert!(moitie.fin.is_none());
        assert!(!moitie.images.is_empty());
        assert!(moitie.images.len() < complet.images.len());
        assert_eq!(moitie.images[..], complet.images[..moitie.images.len()]);
        let message = moitie.avertissement.unwrap();
        assert!(message.contains("tronqué"), "{message}");

        // Sans le bloc de fin (29 octets : type u8, longueur u32, 3 × u64).
        let sans_fin = decoder(&octets[..octets.len() - 29]).unwrap();
        assert_eq!(sans_fin.images.len(), complet.images.len());
        assert!(
            sans_fin
                .avertissement
                .unwrap()
                .contains("bloc de fin absent")
        );
    }

    #[test]
    fn une_version_inconnue_est_refusee_clairement() {
        let (mut octets, _) = enregistrer(config_test(), 10, 1);
        octets[4..6].copy_from_slice(&2u16.to_le_bytes());
        let erreur = decoder(&octets).unwrap_err();
        assert!(erreur.0.contains("version 2"), "{erreur}");

        let erreur = decoder(b"PNG pas un rejeu").unwrap_err();
        assert!(erreur.0.contains("signature GFRJ absente"), "{erreur}");
    }
}
