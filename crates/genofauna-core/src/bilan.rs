//! Bilan d'énergie des créatures (étape 5c, troisième passage : diagnostic
//! des prédateurs, `docs/Etape-5c-diagnostic.md`).
//!
//! Chaque créature tient, depuis sa naissance, le compte de ce qu'elle a
//! gagné, dépensé et donné. **Mesure seulement** : aucune règle ne lit ces
//! compteurs, ils ne font aucun tirage et n'entrent pas dans l'empreinte.
//!
//! À tout instant, en millièmes exacts :
//! `energie_naissance + gains − perdu_morsures − depense_totale − donne_aux_petits`
//! = réserve de la créature.

use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::genome::Classe;

/// Bilan d'énergie d'une créature depuis sa naissance.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BilanEnergie {
    /// Pas du monde où la créature est née.
    pub pas_naissance: u64,
    /// Réserve à la naissance.
    pub energie_naissance: Energie,
    /// Assimilée en mordant des créatures (réserve et corps des proies).
    pub gagne_proies: Energie,
    /// Assimilée en mangeant des granules de carcasse.
    pub gagne_carcasses: Energie,
    /// Assimilée en mangeant des granules ordinaires.
    pub gagne_plantes: Energie,
    /// Prise dans sa réserve par des mordeurs.
    pub perdu_morsures: Energie,
    /// Toutes les dépenses (métabolisme, yeux, cerveau, mâchoire,
    /// déplaceurs), exactement ce qui a été prélevé.
    pub depense_totale: Energie,
    /// Détail des dépenses, par poste, en unités (nombres approchés : leur
    /// somme vaut `depense_totale` aux arrondis près).
    pub depense_corps: f64,
    pub depense_yeux: f64,
    pub depense_cerveau: f64,
    pub depense_machoire: f64,
    pub depense_deplaceurs: f64,
    /// Versée pour ses naissances : réserve et corps de chaque petit, et
    /// coût de reproduction.
    pub donne_aux_petits: Energie,
    /// Pas de la dernière morsure qui lui a rapporté de l'énergie.
    pub pas_dernier_repas_proie: Option<u64>,
    /// Pas de la première.
    pub pas_premier_repas_proie: Option<u64>,
}

impl BilanEnergie {
    /// Bilan d'une créature qui naît au pas `pas` avec `energie` en réserve.
    pub fn naissance(pas: u64, energie: Energie) -> Self {
        Self {
            pas_naissance: pas,
            energie_naissance: energie,
            ..Self::default()
        }
    }

    /// Réserve que le bilan annonce : elle doit valoir exactement la réserve
    /// de la créature.
    pub fn reserve_attendue(&self) -> Energie {
        self.energie_naissance + self.gagne_proies + self.gagne_carcasses + self.gagne_plantes
            - self.perdu_morsures
            - self.depense_totale
            - self.donne_aux_petits
    }

    /// Note un gain de morsure au pas `pas`.
    pub fn noter_proie(&mut self, energie: Energie, pas: u64) {
        self.gagne_proies += energie;
        if energie > Energie::ZERO {
            self.pas_dernier_repas_proie = Some(pas);
            self.pas_premier_repas_proie.get_or_insert(pas);
        }
    }
}

/// Comment s'achève la vie relevée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fin {
    /// Morte de faim (réserve épuisée).
    Faim,
    /// Tuée par un mordeur.
    Tuee,
    /// Encore vivante au moment du relevé.
    Vivante,
}

impl Fin {
    /// Nom écrit dans les fichiers.
    pub fn nom(self) -> &'static str {
        match self {
            Fin::Faim => "faim",
            Fin::Tuee => "tuee",
            Fin::Vivante => "vivante",
        }
    }
}

/// Le mordeur qui a tué une créature, tel qu'il était à ce pas (étape 5c,
/// mesure de qui tue les jeunes carnivores).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tueur {
    pub classe: Classe,
    /// Rayon actuel du mordeur.
    pub rayon: f32,
    /// Le mordeur grandissait encore (croissance des petits).
    pub juvenile: bool,
    /// Le mordeur est de la lignée de sa victime (même fondateur ; étape
    /// 5c, reconnaître les siens).
    pub meme_lignee: bool,
}

/// Relevé d'une créature, à sa mort ou encore vivante.
#[derive(Debug, Clone, PartialEq)]
pub struct BilanFinal {
    pub id: Identifiant,
    /// Pas du relevé (celui de la mort, ou celui du relevé si vivante).
    pub pas: u64,
    pub fin: Fin,
    pub classe: Classe,
    pub generation: u32,
    pub rayon: f32,
    /// Taille de la mâchoire (0 sans mâchoire).
    pub machoire: f32,
    pub regime: f32,
    /// Âge, en pas.
    pub age: u64,
    pub proies_tuees: u32,
    pub descendants: u32,
    /// Réserve au moment du relevé (0 pour une créature morte).
    pub reserve: Energie,
    /// Créatures vivantes qu'elle pourrait mordre (rayon au plus
    /// `rapport_taille_max` fois le sien), à moins de la portée de son œil
    /// le plus long, centre à centre.
    pub proies_a_portee: u32,
    /// Encore juvénile au moment du relevé (étape 5c, croissance) : pour
    /// une créature morte, morte avant d'avoir atteint sa taille adulte.
    pub juvenile: bool,
    /// Pour une créature tuée : son mordeur. `None` sinon.
    pub tueur: Option<Tueur>,
    pub bilan: BilanEnergie,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_reserve_attendue_suit_les_compteurs() {
        let e = Energie::depuis_unites;
        let mut b = BilanEnergie::naissance(10, e(50.0));
        b.noter_proie(e(30.0), 12);
        b.noter_proie(e(5.0), 20);
        b.gagne_plantes += e(2.0);
        b.depense_totale += e(7.5);
        b.donne_aux_petits += e(20.0);
        b.perdu_morsures += e(1.0);
        assert_eq!(b.reserve_attendue(), e(58.5));
        assert_eq!(b.pas_premier_repas_proie, Some(12));
        assert_eq!(b.pas_dernier_repas_proie, Some(20));
        // Une morsure qui ne rapporte rien ne compte pas comme un repas.
        b.noter_proie(Energie::ZERO, 30);
        assert_eq!(b.pas_dernier_repas_proie, Some(20));
    }
}
