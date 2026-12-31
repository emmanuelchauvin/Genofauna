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
//! Un rejeu peut commencer en cours de simulation (**fenêtre de rejeu**) :
//! sa première image décrit alors l'état présent du monde par des
//! événements (une naissance par créature vivante, une apparition par
//! granule), et son en-tête donne le pas de début.
//!
//! Tout est petit-boutiste ; flottants en f32, énergies en i64 (millièmes).

use std::collections::BTreeMap;
use std::fmt;

use crate::cerveau::{Cable, Cerveau};
use crate::creature::OrigineCreature;
use crate::energie::Energie;
use crate::entites::{Identifiant, RAYON_BILLE};
use crate::evenements::{DescriptionCreature, Evenement, OrigineGranule};
use crate::geometrie::Vec2;
use crate::monde::Monde;
use crate::organes::{Organe, TypeOrgane};

/// Les quatre premiers octets d'un fichier de rejeu.
pub const SIGNATURE: [u8; 4] = *b"GFRJ";
/// Version du format écrite par cet encodeur. La version 4 (étape 5c,
/// croissance) ajoute le rayon actuel de chaque créature dans les images.
pub const VERSION_FORMAT: u16 = 4;
/// Versions que lit le décodeur : la 3 aussi, dont les créatures gardent
/// le rayon de leur naissance.
pub const VERSIONS_LISIBLES: std::ops::RangeInclusive<u16> = 3..=VERSION_FORMAT;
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
const EVT_MORSURE: u8 = 6;

// --- Données --------------------------------------------------------------

/// En-tête : de quoi refaire la simulation (configuration complète, graine
/// et pas de début) et de quoi l'afficher sans lire le TOML (dimensions,
/// rayons...).
#[derive(Debug, Clone, PartialEq)]
pub struct EnteteRejeu {
    /// Version du cœur qui a produit le fichier (par exemple « 0.1.0 »).
    pub version_coeur: String,
    /// Configuration complète du monde, en texte TOML.
    pub config_toml: String,
    /// Graine de la simulation (celle qui fait foi pour `rejeu-verifier`).
    pub graine: u64,
    /// Pas de la première image : 0 pour un enregistrement depuis le
    /// démarrage, davantage pour une fenêtre de rejeu.
    pub pas_debut: u64,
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
    /// Évolution active (reproduction, mutations, plancher).
    pub evolution: bool,
    /// Prédation active (mâchoires, morsures ; étape 5b).
    pub predation: bool,
    /// Canaux de chaque œil : 1 sans prédation, 3 avec (nourriture, petite
    /// créature, danger).
    pub nombre_canaux: u8,
}

impl EnteteRejeu {
    /// En-tête d'un rejeu du monde `monde` qui commence maintenant ; la
    /// configuration est donnée en texte TOML.
    pub fn de(monde: &Monde, config_toml: String, pas_par_image: u32) -> Self {
        let c = monde.config();
        Self {
            version_coeur: crate::version().to_string(),
            config_toml,
            graine: c.graine,
            pas_debut: monde.nombre_de_pas(),
            largeur: c.largeur,
            hauteur: c.hauteur,
            pas_de_temps: c.pas_de_temps,
            pas_par_image,
            energie_totale_max: Energie::depuis_unites(c.energie_totale_max),
            energie_par_granule: Energie::depuis_unites(c.energie_par_granule),
            energie_max_creature: Energie::depuis_unites(c.creatures.energie_max),
            rayon_granule: c.rayon_granule,
            rayon_bille: RAYON_BILLE,
            evolution: c.evolution.actif,
            predation: c.predation.actif,
            nombre_canaux: c.nombre_canaux() as u8,
        }
    }
}

/// État d'une créature dans une image.
#[derive(Debug, Clone, PartialEq)]
pub struct EtatCreature {
    pub id: Identifiant,
    pub position: Vec2,
    pub orientation: f32,
    /// Rayon actuel du corps (version 4) : un juvénile grandit (étape 5c,
    /// croissance). Lu dans une version 3 : le rayon de la naissance.
    pub rayon: f32,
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
                rayon: c.corps.rayon,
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
    /// Version du format lue dans le fichier (3 ou 4). L'encodeur écrit
    /// toujours `VERSION_FORMAT`.
    pub version: u16,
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
/// L'enregistrement peut commencer à n'importe quel pas (fenêtre de
/// rejeu) : l'enregistreur tient le journal du monde de `demarrer` à
/// `terminer`, et seulement pendant ce temps.
#[derive(Debug)]
pub struct Enregistreur {
    pas_par_image: u64,
    /// Pas de la première image.
    pas_debut: u64,
    /// Nombre d'images déjà produites.
    nombre_images: u64,
    /// Pas de la dernière image produite.
    pas_derniere_image: u64,
}

impl Enregistreur {
    /// Commence l'enregistrement, au pas où en est le monde : en-tête,
    /// puis image 0 et sa première empreinte de contrôle. L'image 0 décrit
    /// l'état présent par des événements (voir
    /// [`evenements_de_l_etat_present`]) ; le journal du monde est activé
    /// pour les images suivantes.
    ///
    /// # Panics
    /// Si `pas_par_image` vaut 0 (erreur de programmation).
    pub fn demarrer(monde: &mut Monde, config_toml: String, pas_par_image: u32) -> (Self, Vec<u8>) {
        assert!(pas_par_image > 0, "pas_par_image doit être au moins 1");
        let pas_debut = monde.nombre_de_pas();
        let mut enregistreur = Self {
            pas_par_image: u64::from(pas_par_image),
            pas_debut,
            nombre_images: 0,
            pas_derniere_image: pas_debut,
        };
        let mut octets = encoder_entete(&EnteteRejeu::de(monde, config_toml, pas_par_image));
        monde.activer_journal();
        let evenements = evenements_de_l_etat_present(monde);
        octets.extend(enregistreur.image(monde, evenements));
        (enregistreur, octets)
    }

    /// À appeler après chaque pas : produit une image tous les
    /// `pas_par_image` pas depuis le début (sinon, rien).
    pub fn apres_pas(&mut self, monde: &mut Monde) -> Vec<u8> {
        if (monde.nombre_de_pas() - self.pas_debut).is_multiple_of(self.pas_par_image) {
            let evenements = monde.prendre_evenements();
            self.image(monde, evenements)
        } else {
            Vec::new()
        }
    }

    /// Termine l'enregistrement : une dernière image si le dernier pas
    /// n'en a pas eu, puis le bloc de fin. Le journal du monde est
    /// désactivé.
    pub fn terminer(mut self, monde: &mut Monde) -> Vec<u8> {
        let mut octets = Vec::new();
        if monde.nombre_de_pas() != self.pas_derniere_image {
            let evenements = monde.prendre_evenements();
            octets.extend(self.image(monde, evenements));
        }
        octets.extend(encoder_fin(&FinRejeu {
            nombre_images: self.nombre_images,
            pas_final: monde.nombre_de_pas(),
            empreinte_finale: monde.empreinte(),
        }));
        monde.desactiver_journal();
        octets
    }

    /// Nombre d'images produites jusqu'ici.
    pub fn nombre_images(&self) -> u64 {
        self.nombre_images
    }

    /// Image de l'état actuel, avec les événements donnés (depuis l'image
    /// précédente), suivie d'une empreinte de contrôle toutes les
    /// `IMAGES_PAR_CONTROLE` images.
    fn image(&mut self, monde: &Monde, evenements: Vec<Evenement>) -> Vec<u8> {
        let numero = self.nombre_images;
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

/// Événements qui décrivent l'état présent du monde, pour la première
/// image d'un rejeu : une naissance par créature vivante, puis une
/// apparition par granule présente, par identifiant croissant.
///
/// - Au pas 0, ce sont exactement les événements du démarrage (le monde
///   crée ses créatures, puis ses granules).
/// - Plus tard (fenêtre de rejeu), les naissances sont marquées
///   `debut_fenetre` : elles donnent l'âge, les granules mangées et les
///   descendants du moment.
pub fn evenements_de_l_etat_present(monde: &Monde) -> Vec<Evenement> {
    let debut_fenetre = monde.nombre_de_pas() > 0;
    let naissances = monde.creatures().iter().map(|c| {
        Evenement::Naissance(DescriptionCreature {
            debut_fenetre,
            ..DescriptionCreature::de(c)
        })
    });
    let granules =
        monde
            .granules()
            .iter()
            .filter(|g| !g.retiree)
            .map(|g| Evenement::ApparitionGranule {
                id: g.id,
                position: g.position,
                energie: g.energie,
                origine: g.origine,
            });
    naissances.chain(granules).collect()
}

// --- Encodeur -------------------------------------------------------------

/// Octets du début du fichier : signature, version, en-tête.
pub fn encoder_entete(entete: &EnteteRejeu) -> Vec<u8> {
    encoder_entete_en_version(entete, VERSION_FORMAT)
}

/// Début du fichier dans une version donnée (la 3 sert aux tests de
/// lecture des anciens fichiers).
fn encoder_entete_en_version(entete: &EnteteRejeu, version: u16) -> Vec<u8> {
    let mut contenu = Ecrivain::default();
    contenu.texte(&entete.version_coeur);
    contenu.texte(&entete.config_toml);
    contenu.u64(entete.graine);
    contenu.u64(entete.pas_debut);
    contenu.f32(entete.largeur);
    contenu.f32(entete.hauteur);
    contenu.f32(entete.pas_de_temps);
    contenu.u32(entete.pas_par_image);
    contenu.energie(entete.energie_totale_max);
    contenu.energie(entete.energie_par_granule);
    contenu.energie(entete.energie_max_creature);
    contenu.f32(entete.rayon_granule);
    contenu.f32(entete.rayon_bille);
    contenu.u8(u8::from(entete.evolution));
    contenu.u8(u8::from(entete.predation));
    contenu.u8(entete.nombre_canaux);

    let mut sortie = Ecrivain::default();
    sortie.octets.extend_from_slice(&SIGNATURE);
    sortie.u16(version);
    sortie.u32(contenu.octets.len() as u32);
    sortie.octets.extend_from_slice(&contenu.octets);
    sortie.octets
}

/// Octets d'un bloc image.
pub fn encoder_image(image: &ImageRejeu) -> Vec<u8> {
    encoder_image_en_version(image, VERSION_FORMAT)
}

/// Bloc image dans une version donnée : sans le rayon en version 3.
fn encoder_image_en_version(image: &ImageRejeu, version: u16) -> Vec<u8> {
    let mut e = Ecrivain::default();
    e.u64(image.pas);
    e.u32(image.creatures.len() as u32);
    for c in &image.creatures {
        e.u64(c.id);
        e.vec2(c.position);
        e.f32(c.orientation);
        if version >= 4 {
            e.f32(c.rayon);
        }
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
            Evenement::Morsure {
                mordeur,
                victime,
                energie,
            } => {
                self.u8(EVT_MORSURE);
                self.u64(*mordeur);
                self.u64(*victime);
                self.energie(*energie);
            }
            Evenement::Mort {
                id,
                age,
                granules_mangees,
                tuee_par,
            } => {
                self.u8(EVT_MORT);
                self.u64(*id);
                self.u64(*age);
                self.u64(*granules_mangees);
                self.u64(tuee_par.unwrap_or(0));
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
            self.f32(organe.portee);
            self.f32(organe.demi_angle);
            self.f32(organe.force);
        }
        self.u8(u8::from(d.hasard));
        let c = &d.cerveau;
        self.u16(c.nombre_entrees as u16);
        self.u16(c.nombre_sorties as u16);
        self.u16(c.nombre_caches as u16);
        // Tous les câbles, actifs ou non (la visionneuse dessine les
        // inactifs autrement).
        self.u32(c.cables.len() as u32);
        for cable in &c.cables {
            self.u16(cable.source as u16);
            self.u16(cable.cible as u16);
            self.f32(cable.poids);
            self.u8(u8::from(cable.actif));
        }
        self.liste_f32(&c.biais);
        // Lignée, puis état au moment de l'événement. Les identifiants
        // commencent à 1 : 0 signifie « sans parent ».
        self.u64(d.parent.unwrap_or(0));
        self.u32(d.generation);
        self.u64(d.fondateur);
        self.u8(match d.origine {
            OrigineCreature::Depart => 0,
            OrigineCreature::Reproduction => 1,
            OrigineCreature::Reensemencement => 2,
        });
        self.u8(u8::from(d.debut_fenetre));
        self.u64(d.age);
        self.u64(d.granules_mangees);
        self.u32(d.descendants);
        self.f32(d.machoire);
        self.f32(d.regime);
        self.u32(d.proies_tuees);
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
    if !VERSIONS_LISIBLES.contains(&version) {
        return Err(ErreurRejeu(format!(
            "version {version} du format de rejeu non prise en charge \
             (versions lues : {} à {}) ; refaites le rejeu avec cet atelier",
            VERSIONS_LISIBLES.start(),
            VERSIONS_LISIBLES.end()
        )));
    }
    // Version 3 : rayon de naissance de chaque créature, tiré des
    // naissances, pour remplir le rayon des images (absent du fichier).
    let mut rayons_de_naissance: BTreeMap<Identifiant, f32> = BTreeMap::new();
    let entete = l
        .u32()
        .and_then(|n| l.octets(n as usize))
        .and_then(|contenu| lire_entete(&mut Lecteur::new(contenu)))
        .map_err(|_| ErreurRejeu("en-tête du rejeu incomplet ou illisible".to_string()))?;

    let mut rejeu = Rejeu {
        version,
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
                let mut image = lire_image(&mut c, version).map_err(|_| illisible("image"))?;
                if version < 4 {
                    completer_rayons(&mut image, &mut rayons_de_naissance);
                }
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

/// Version 3 : donne à chaque créature de l'image le rayon de sa
/// naissance. Les naissances de l'image (événements survenus depuis la
/// précédente) sont notées d'abord ; la première image d'un rejeu décrit
/// toutes les créatures vivantes par une naissance.
fn completer_rayons(image: &mut ImageRejeu, rayons: &mut BTreeMap<Identifiant, f32>) {
    for evenement in &image.evenements {
        if let Evenement::Naissance(d) = evenement {
            rayons.insert(d.id, d.rayon);
        }
    }
    for creature in &mut image.creatures {
        if let Some(&rayon) = rayons.get(&creature.id) {
            creature.rayon = rayon;
        }
    }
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
    /// Booléen sur un octet : 0 ou 1 (toute autre valeur est illisible).
    fn booleen(&mut self) -> Lu<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(FinDesOctets),
        }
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
        pas_debut: l.u64()?,
        largeur: l.f32()?,
        hauteur: l.f32()?,
        pas_de_temps: l.f32()?,
        pas_par_image: l.u32()?,
        energie_totale_max: l.energie()?,
        energie_par_granule: l.energie()?,
        energie_max_creature: l.energie()?,
        rayon_granule: l.f32()?,
        rayon_bille: l.f32()?,
        evolution: l.booleen()?,
        predation: l.booleen()?,
        nombre_canaux: l.u8()?,
    })
}

fn lire_image(l: &mut Lecteur, version: u16) -> Lu<ImageRejeu> {
    let pas = l.u64()?;
    let nombre_creatures = l.u32()?;
    let mut creatures = Vec::with_capacity(nombre_creatures as usize);
    for _ in 0..nombre_creatures {
        creatures.push(EtatCreature {
            id: l.u64()?,
            position: l.vec2()?,
            orientation: l.f32()?,
            // Absent en version 3 : rempli ensuite par `completer_rayons`.
            rayon: if version >= 4 { l.f32()? } else { 0.0 },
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
        evenements.push(lire_evenement(l)?);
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

fn lire_evenement(l: &mut Lecteur) -> Lu<Evenement> {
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
        EVT_NAISSANCE => Evenement::Naissance(lire_description(l)?),
        EVT_REPAS => Evenement::Repas {
            creature: l.u64()?,
            granule: l.u64()?,
            energie: l.energie()?,
        },
        EVT_MORSURE => Evenement::Morsure {
            mordeur: l.u64()?,
            victime: l.u64()?,
            energie: l.energie()?,
        },
        EVT_MORT => Evenement::Mort {
            id: l.u64()?,
            age: l.u64()?,
            granules_mangees: l.u64()?,
            tuee_par: match l.u64()? {
                0 => None,
                id => Some(id),
            },
        },
        _ => return Err(FinDesOctets),
    })
}

/// Lit la description d'une créature (événement de naissance).
fn lire_description(l: &mut Lecteur) -> Lu<DescriptionCreature> {
    let id = l.u64()?;
    let rayon = l.f32()?;
    let masse = l.f32()?;
    let energie_corps = l.energie()?;
    let nombre_organes = l.u16()?;
    let mut organes = Vec::with_capacity(nombre_organes as usize);
    for _ in 0..nombre_organes {
        let type_organe = match l.u8()? {
            0 => TypeOrgane::Oeil,
            1 => TypeOrgane::Deplaceur,
            2 => TypeOrgane::Bouche,
            _ => return Err(FinDesOctets),
        };
        organes.push(Organe {
            type_organe,
            position: l.vec2()?,
            orientation: l.f32()?,
            portee: l.f32()?,
            demi_angle: l.f32()?,
            force: l.f32()?,
        });
    }
    let hasard = l.booleen()?;
    let nombre_entrees = l.u16()? as usize;
    let nombre_sorties = l.u16()? as usize;
    let nombre_caches = l.u16()? as usize;
    let nombre_cables = l.u32()?;
    let mut cables = Vec::with_capacity(nombre_cables as usize);
    for _ in 0..nombre_cables {
        cables.push(Cable {
            source: l.u16()? as usize,
            cible: l.u16()? as usize,
            poids: l.f32()?,
            actif: l.booleen()?,
        });
    }
    let biais = l.liste_f32()?;
    // Un cerveau incohérent (câble invalide, nombre de biais) rend l'image
    // illisible ; les cerveaux CTRNN récurrents (auto-boucles / cycles entre
    // neurones cachés, étape 7b+) sont acceptés en repli sans changer le format v4.
    let cerveau = Cerveau::nouveau(
        nombre_entrees,
        nombre_sorties,
        nombre_caches,
        cables.clone(),
        biais.clone(),
    )
    .or_else(|_| {
        Cerveau::nouveau_ctrnn(nombre_entrees, nombre_sorties, nombre_caches, cables, biais)
    })
    .map_err(|_| FinDesOctets)?;
    let parent = match l.u64()? {
        0 => None,
        id => Some(id),
    };
    let generation = l.u32()?;
    let fondateur = l.u64()?;
    let origine = match l.u8()? {
        0 => OrigineCreature::Depart,
        1 => OrigineCreature::Reproduction,
        2 => OrigineCreature::Reensemencement,
        _ => return Err(FinDesOctets),
    };
    Ok(DescriptionCreature {
        id,
        rayon,
        masse,
        energie_corps,
        organes,
        cerveau,
        hasard,
        parent,
        generation,
        fondateur,
        origine,
        debut_fenetre: l.booleen()?,
        age: l.u64()?,
        granules_mangees: l.u64()?,
        descendants: l.u32()?,
        machoire: l.f32()?,
        regime: l.f32()?,
        proies_tuees: l.u32()?,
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
    use super::*;
    use crate::config::{ConfigCreatures, ConfigEvolution, ConfigMonde, TypeCerveau};
    use crate::genome::Genome;
    use crate::{mutation, rng};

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

    /// Monde avec évolution où, en quelques dizaines de secondes, des
    /// petits naissent et des créatures meurent : peu de réserve au départ
    /// (20) et un petit bon marché (corps de 5, coût de 2).
    fn config_evolution() -> ConfigMonde {
        ConfigMonde {
            graine: 5,
            largeur: 60.0,
            hauteur: 60.0,
            energie_totale_max: 1500.0,
            granules_initiales: 100,
            debit_nourriture: 6.0,
            billes_essai: 2,
            creatures: ConfigCreatures {
                energie_initiale: 20.0,
                energie_corps: 5.0,
                ..ConfigCreatures::default()
            },
            evolution: ConfigEvolution {
                actif: true,
                seuil_reproduction: 30.0,
                age_min_reproduction: 2.0,
                cout_reproduction: 2.0,
                population_initiale: 12,
                population_min: 6,
                population_max: 40,
                ..ConfigEvolution::default()
            },
            ..ConfigMonde::default()
        }
    }

    /// Simule `pas` pas en enregistrant une image tous les `k` pas ; renvoie
    /// les octets du rejeu et le monde final.
    fn enregistrer(config: ConfigMonde, pas: u64, k: u32) -> (Vec<u8>, Monde) {
        let mut monde = Monde::nouveau(config).unwrap();
        let (mut enregistreur, mut octets) =
            Enregistreur::demarrer(&mut monde, "graine = 7".to_string(), k);
        for _ in 0..pas {
            monde.pas();
            octets.extend(enregistreur.apres_pas(&mut monde));
        }
        octets.extend(enregistreur.terminer(&mut monde));
        (octets, monde)
    }

    /// Une fenêtre de rejeu et ce qu'on savait du monde à son début.
    struct Fenetre {
        octets: Vec<u8>,
        rejeu: Rejeu,
        /// Le monde au début de la fenêtre (avant l'enregistrement).
        debut: Monde,
        /// Le monde à la fin de la fenêtre.
        fin: Monde,
    }

    /// Simule `debut` pas sans rien enregistrer, puis enregistre une
    /// fenêtre de `duree` pas, une image par pas.
    fn enregistrer_fenetre(config: ConfigMonde, debut: u64, duree: u64) -> Fenetre {
        let mut monde = Monde::nouveau(config).unwrap();
        for _ in 0..debut {
            monde.pas();
        }
        let copie = monde.clone();
        let (mut enregistreur, mut octets) = Enregistreur::demarrer(&mut monde, String::new(), 1);
        for _ in 0..duree {
            monde.pas();
            octets.extend(enregistreur.apres_pas(&mut monde));
        }
        octets.extend(enregistreur.terminer(&mut monde));
        let rejeu = decoder(&octets).unwrap();
        Fenetre {
            octets,
            rejeu,
            debut: copie,
            fin: monde,
        }
    }

    /// Rejoue les événements comme le fait la visionneuse et vérifie qu'ils
    /// redonnent, à chaque image, les granules du résumé et la liste des
    /// créatures vivantes ; vérifie aussi le cycle fermé de l'énergie.
    fn verifier_reconstitution(rejeu: &Rejeu) {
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
                    Evenement::Repas { .. } | Evenement::Morsure { .. } => {}
                }
            }
            assert_eq!(granules.len() as u32, image.resume.nombre_granules);
            let energie: Energie = granules.values().copied().sum();
            assert_eq!(energie, image.resume.energie_granules, "pas {}", image.pas);
            let ids: Vec<Identifiant> = image.creatures.iter().map(|c| c.id).collect();
            assert_eq!(ids, vivantes, "pas {}", image.pas);
            let r = image.resume;
            assert_eq!(
                r.energie_granules + r.energie_creatures + r.reservoir,
                rejeu.entete.energie_totale_max
            );
        }
    }

    /// Pas de l'image où chaque créature est décrite (naissance ou début de
    /// fenêtre), avec sa description.
    fn descriptions(rejeu: &Rejeu) -> BTreeMap<Identifiant, (u64, &DescriptionCreature)> {
        let mut descriptions = BTreeMap::new();
        for image in &rejeu.images {
            for evenement in &image.evenements {
                if let Evenement::Naissance(d) = evenement {
                    descriptions.insert(d.id, (image.pas, d));
                }
            }
        }
        descriptions
    }

    #[test]
    fn aller_retour_encoder_decoder() {
        let (octets, monde) = enregistrer(config_test(), 1000, 1);
        let rejeu = decoder(&octets).unwrap();
        assert_eq!(rejeu.avertissement, None);
        assert_eq!(rejeu.images.len(), 1001);
        assert_eq!(rejeu.entete.graine, 7);
        assert_eq!(rejeu.entete.pas_debut, 0);
        assert!(!rejeu.entete.evolution);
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
    fn au_pas_0_la_premiere_image_decrit_le_demarrage() {
        let (octets, _) = enregistrer(config_test(), 10, 1);
        let rejeu = decoder(&octets).unwrap();
        let evenements = &rejeu.images[0].evenements;
        // Les 12 naissances (identifiants 1 à 12), puis les 80 granules.
        assert_eq!(evenements.len(), 12 + 80);
        for (i, evenement) in evenements.iter().enumerate() {
            match evenement {
                Evenement::Naissance(d) => {
                    assert!(i < 12);
                    assert_eq!(d.id, i as u64 + 1);
                    assert!(!d.debut_fenetre, "vraie naissance");
                    assert_eq!((d.age, d.granules_mangees, d.descendants), (0, 0, 0));
                    assert_eq!(d.origine, OrigineCreature::Depart);
                    assert_eq!((d.parent, d.generation, d.fondateur), (None, 0, d.id));
                }
                Evenement::ApparitionGranule { origine, .. } => {
                    assert!(i >= 12);
                    assert_eq!(*origine, OrigineGranule::Depart);
                }
                autre => panic!("événement inattendu au démarrage : {autre:?}"),
            }
        }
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
        verifier_reconstitution(&decoder(&octets).unwrap());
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
    fn une_fenetre_commence_par_l_etat_present_du_monde() {
        let f = enregistrer_fenetre(config_evolution(), 900, 600);
        let rejeu = &f.rejeu;
        assert_eq!(rejeu.avertissement, None);
        assert_eq!(rejeu.entete.pas_debut, 900);
        assert!(rejeu.entete.evolution);
        assert_eq!(rejeu.images[0].pas, 900);
        assert_eq!(rejeu.images.len(), 601);
        assert_eq!(rejeu.fin.unwrap().pas_final, 1500);
        // Image 0 : une naissance « début de fenêtre » par créature vivante,
        // avec son état du moment, puis une apparition par granule présente,
        // avec son origine.
        let creatures = f.debut.creatures();
        let granules = f.debut.granules();
        let evenements = &rejeu.images[0].evenements;
        assert_eq!(evenements.len(), creatures.len() + granules.len());
        for (evenement, c) in evenements.iter().zip(creatures) {
            let Evenement::Naissance(d) = evenement else {
                panic!("naissance attendue : {evenement:?}");
            };
            assert!(d.debut_fenetre);
            assert_eq!(d.id, c.id);
            assert_eq!(
                (d.age, d.granules_mangees, d.descendants),
                (c.age, c.granules_mangees, c.descendants)
            );
            assert_eq!(
                (d.parent, d.generation, d.fondateur, d.origine),
                (c.parent, c.generation, c.fondateur, c.origine)
            );
        }
        for (evenement, g) in evenements[creatures.len()..].iter().zip(granules) {
            assert_eq!(
                evenement,
                &Evenement::ApparitionGranule {
                    id: g.id,
                    position: g.position,
                    energie: g.energie,
                    origine: g.origine,
                }
            );
        }
        assert!(
            granules.iter().any(|g| g.origine != OrigineGranule::Depart),
            "le début de la fenêtre doit montrer des repousses ou des carcasses"
        );
        // Le premier contrôle est l'empreinte du monde au début de la
        // fenêtre ; les événements reconstituent chaque image.
        assert_eq!(rejeu.controles[0].pas, 900);
        assert_eq!(rejeu.controles[0].empreinte, f.debut.empreinte());
        verifier_reconstitution(rejeu);
        assert_eq!(encoder(rejeu), f.octets);
    }

    #[test]
    fn dans_une_fenetre_l_age_et_les_repas_se_retrouvent_a_la_mort() {
        let f = enregistrer_fenetre(config_evolution(), 900, 600);
        let descriptions = descriptions(&f.rejeu);
        let mut repas: BTreeMap<Identifiant, u64> = BTreeMap::new();
        let (mut morts_presentes, mut morts_nees) = (0, 0);
        for image in &f.rejeu.images {
            for evenement in &image.evenements {
                match evenement {
                    Evenement::Repas { creature, .. } => *repas.entry(*creature).or_default() += 1,
                    Evenement::Mort {
                        id,
                        age,
                        granules_mangees,
                        ..
                    } => {
                        let (pas_description, d) = descriptions[id];
                        assert_eq!(*age, d.age + (image.pas - pas_description), "créature {id}");
                        let mangees = repas.get(id).copied().unwrap_or(0);
                        assert_eq!(*granules_mangees, d.granules_mangees + mangees);
                        if d.debut_fenetre {
                            morts_presentes += 1;
                        } else {
                            morts_nees += 1;
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(
            morts_presentes > 0,
            "aucune mort d'une créature déjà présente"
        );
        assert!(morts_nees + morts_presentes > 0);
    }

    #[test]
    fn les_naissances_d_une_fenetre_donnent_la_lignee() {
        let f = enregistrer_fenetre(config_evolution(), 900, 600);
        let descriptions = descriptions(&f.rejeu);
        let mut petits: BTreeMap<Identifiant, u32> = BTreeMap::new();
        let mut reproductions = 0;
        for (_, d) in descriptions.values() {
            if d.debut_fenetre {
                continue;
            }
            assert_eq!((d.age, d.granules_mangees, d.descendants), (0, 0, 0));
            match d.origine {
                OrigineCreature::Reproduction => {
                    reproductions += 1;
                    let parent = d.parent.expect("un petit a un parent");
                    let (_, p) = descriptions[&parent];
                    assert_eq!(d.generation, p.generation + 1);
                    assert_eq!(d.fondateur, p.fondateur);
                    *petits.entry(parent).or_default() += 1;
                }
                OrigineCreature::Reensemencement => {
                    assert_eq!((d.parent, d.generation, d.fondateur), (None, 0, d.id));
                }
                OrigineCreature::Depart => panic!("naissance de départ dans une fenêtre"),
            }
        }
        assert!(reproductions > 0, "aucune reproduction dans la fenêtre");
        // Descendants en fin de fenêtre = au début + petits nés pendant.
        for c in f.fin.creatures() {
            let (_, d) = descriptions[&c.id];
            let nes = petits.get(&c.id).copied().unwrap_or(0);
            assert_eq!(c.descendants, d.descendants + nes, "créature {}", c.id);
        }
    }

    #[test]
    fn les_neurones_caches_les_cables_inactifs_et_les_organes_passent_dans_le_rejeu() {
        let (octets, _) = enregistrer(config_test(), 5, 1);
        let mut rejeu = decoder(&octets).unwrap();
        // Un génome de Braitenberg muté à la main : un neurone caché (son
        // insertion désactive un câble) et une deuxième paire d'yeux.
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        let mut g = rng::creer(1);
        assert!(mutation::inserer_neurone(&mut genome, &mut g));
        mutation::ajouter_paire_yeux(&mut genome, &mut g);
        genome.paire_deplaceurs.force = 1.4;
        let cerveau = genome.cerveau(1).unwrap();
        assert_eq!(cerveau.nombre_caches, 1);
        assert!(cerveau.cables.iter().any(|c| !c.actif));
        let Evenement::Naissance(d) = &mut rejeu.images[0].evenements[0] else {
            panic!("naissance attendue");
        };
        d.organes = genome.plan().organes;
        d.cerveau = cerveau;
        d.parent = Some(3);
        d.generation = 7;
        d.fondateur = 2;
        d.origine = OrigineCreature::Reproduction;
        let modifie = rejeu.clone();
        assert_eq!(decoder(&encoder(&modifie)).unwrap(), modifie);
    }

    #[test]
    fn le_journal_n_est_tenu_que_pendant_l_enregistrement_et_ne_change_rien() {
        let mut enregistre = Monde::nouveau(config_evolution()).unwrap();
        let mut ordinaire = Monde::nouveau(config_evolution()).unwrap();
        for _ in 0..300 {
            enregistre.pas();
            ordinaire.pas();
        }
        assert!(!enregistre.est_journalise());
        let (mut enregistreur, _) = Enregistreur::demarrer(&mut enregistre, String::new(), 2);
        assert!(enregistre.est_journalise());
        let mut octets_images = 0;
        for _ in 0..300 {
            enregistre.pas();
            ordinaire.pas();
            octets_images += enregistreur.apres_pas(&mut enregistre).len();
        }
        assert!(octets_images > 0);
        let _ = enregistreur.terminer(&mut enregistre);
        assert!(!enregistre.est_journalise());
        for _ in 0..300 {
            enregistre.pas();
            ordinaire.pas();
        }
        assert_eq!(enregistre.empreinte(), ordinaire.empreinte());
        assert!(enregistre.prendre_evenements().is_empty());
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
        // Les anciennes versions 1 et 2 comme une version future sont
        // refusées.
        for version in [1u16, 2, 5] {
            octets[4..6].copy_from_slice(&version.to_le_bytes());
            let erreur = decoder(&octets).unwrap_err();
            assert!(erreur.0.contains(&format!("version {version}")), "{erreur}");
            assert!(erreur.0.contains("refaites le rejeu"), "{erreur}");
        }

        let erreur = decoder(b"PNG pas un rejeu").unwrap_err();
        assert!(erreur.0.contains("signature GFRJ absente"), "{erreur}");
    }

    // --- Version 4 : rayon actuel (étape 5c, croissance) ------------------

    /// Le même rejeu, encodé dans l'ancienne version 3 (sans le rayon des
    /// images).
    fn encoder_en_version_3(rejeu: &Rejeu) -> Vec<u8> {
        let mut octets = encoder_entete_en_version(&rejeu.entete, 3);
        for (numero, image) in rejeu.images.iter().enumerate() {
            octets.extend(encoder_image_en_version(image, 3));
            for controle in rejeu.controles.iter().filter(|c| c.image == numero as u64) {
                octets.extend(encoder_controle(controle));
            }
        }
        if let Some(fin) = &rejeu.fin {
            octets.extend(encoder_fin(fin));
        }
        octets
    }

    /// Monde d'évolution où les petits naissent à moitié de leur taille et
    /// deviennent adultes en 10 s.
    fn config_croissance() -> ConfigMonde {
        let mut config = config_evolution();
        config.croissance = crate::config::ConfigCroissance {
            fraction_naissance: 0.5,
            duree: 10.0,
            ..crate::config::ConfigCroissance::default()
        };
        config
    }

    #[test]
    fn les_images_donnent_le_rayon_actuel_qui_grandit_avec_l_age() {
        let (octets, monde) = enregistrer(config_croissance(), 1500, 15);
        let rejeu = decoder(&octets).unwrap();
        // Dernière image : le rayon de chaque créature est celui du monde.
        let derniere = rejeu.images.last().unwrap();
        for (etat, creature) in derniere.creatures.iter().zip(monde.creatures()) {
            assert_eq!(etat.id, creature.id);
            assert_eq!(etat.rayon, creature.corps.rayon);
        }
        // Un petit naît à son rayon de naissance, puis grandit dans les
        // images suivantes.
        let naissances = descriptions(&rejeu);
        let mut ont_grandi = 0;
        for image in &rejeu.images {
            for etat in &image.creatures {
                let (_, d) = naissances[&etat.id];
                assert!(etat.rayon >= d.rayon, "un corps ne rapetisse pas");
                if etat.rayon > d.rayon {
                    ont_grandi += 1;
                }
            }
        }
        assert!(ont_grandi > 0, "des juvéniles grandissent");
        assert_eq!(encoder(&rejeu), octets);
    }

    #[test]
    fn un_rejeu_de_version_3_se_lit_avec_le_rayon_de_naissance() {
        let (octets, _) = enregistrer(config_croissance(), 600, 15);
        let rejeu = decoder(&octets).unwrap();
        let ancien = decoder(&encoder_en_version_3(&rejeu)).unwrap();
        assert_eq!(ancien.version, 3);
        assert_eq!(rejeu.version, VERSION_FORMAT);
        assert_eq!(ancien.images.len(), rejeu.images.len());
        assert_eq!(ancien.fin, rejeu.fin);
        let naissances = descriptions(&rejeu);
        for (vieille, image) in ancien.images.iter().zip(&rejeu.images) {
            assert_eq!(vieille.evenements, image.evenements);
            for (v, c) in vieille.creatures.iter().zip(&image.creatures) {
                assert_eq!(v.id, c.id);
                assert_eq!(v.position, c.position);
                assert_eq!(v.energie, c.energie);
                assert_eq!(v.rayon, naissances[&c.id].1.rayon);
            }
        }
    }

    #[test]
    fn un_rejeu_avec_cerveau_ctrnn_recurrent_se_decode() {
        let (octets, _) = enregistrer(config_croissance(), 60, 10);
        let mut rejeu = decoder(&octets).unwrap();
        let premier = rejeu
            .images
            .iter_mut()
            .flat_map(|img| img.evenements.iter_mut())
            .find_map(|ev| match ev {
                Evenement::Naissance(d) => Some(d),
                _ => None,
            })
            .expect("au moins une naissance");
        let n_e = premier.cerveau.nombre_entrees;
        let n_s = premier.cerveau.nombre_sorties;
        let idx_cache = n_e + n_s;
        let cables = vec![
            Cable {
                source: 0,
                cible: idx_cache,
                poids: 0.5,
                actif: true,
            },
            // Auto-boucle récurrente CTRNN (interdite en mode acyclique strict).
            Cable {
                source: idx_cache,
                cible: idx_cache,
                poids: -0.3,
                actif: true,
            },
            Cable {
                source: idx_cache,
                cible: n_e,
                poids: 0.8,
                actif: true,
            },
        ];
        let biais = vec![0.0; n_s + 1];
        premier.cerveau = Cerveau::nouveau_ctrnn(n_e, n_s, 1, cables, biais).unwrap();

        let reencode = encoder(&rejeu);
        let relu = decoder(&reencode).expect("un cerveau CTRNN récurrent doit se décoder");
        let d_relu = relu
            .images
            .iter()
            .flat_map(|img| img.evenements.iter())
            .find_map(|ev| match ev {
                Evenement::Naissance(d) => Some(d),
                _ => None,
            })
            .unwrap();
        assert_eq!(d_relu.cerveau.nombre_caches, 1);
        assert_eq!(d_relu.cerveau.cables.len(), 3);
    }
}
