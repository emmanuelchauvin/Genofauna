//! Collisions entre corps : disques contre disques, choc mou.

use crate::geometrie::Vec2;
use crate::physique::CorpsPhysique;

/// Résout la collision entre deux corps, s'ils se chevauchent.
///
/// - Les deux corps sont séparés le long de la ligne des centres, en
///   proportion inverse de leur masse (le plus léger bouge le plus).
/// - La vitesse relative qui les rapproche est annulée (choc mou : aucun
///   rebond). La quantité de mouvement totale est conservée.
///
/// Renvoie `true` si les corps se chevauchaient.
pub fn resoudre_paire(a: &mut CorpsPhysique, b: &mut CorpsPhysique) -> bool {
    let ecart = b.position - a.position;
    let distance_contact = a.rayon + b.rayon;
    let distance_carre = ecart.norme_carre();
    if distance_carre >= distance_contact * distance_contact {
        return false;
    }

    let distance = distance_carre.sqrt();
    // Centres confondus : direction arbitraire mais fixe (déterminisme).
    let normale = if distance > f32::EPSILON {
        ecart * (1.0 / distance)
    } else {
        Vec2::new(1.0, 0.0)
    };

    let inverse_a = 1.0 / a.masse;
    let inverse_b = 1.0 / b.masse;
    let inverse_total = inverse_a + inverse_b;

    // Séparation.
    let penetration = distance_contact - distance;
    a.position -= normale * (penetration * inverse_a / inverse_total);
    b.position += normale * (penetration * inverse_b / inverse_total);

    // Choc mou : on annule la composante de vitesse relative qui rapproche.
    let vitesse_rapprochement = (b.vitesse - a.vitesse).produit_scalaire(normale);
    if vitesse_rapprochement < 0.0 {
        let impulsion = -vitesse_rapprochement / inverse_total;
        a.vitesse -= normale * (impulsion * inverse_a);
        b.vitesse += normale * (impulsion * inverse_b);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quantite_de_mouvement(a: &CorpsPhysique, b: &CorpsPhysique) -> Vec2 {
        a.vitesse * a.masse + b.vitesse * b.masse
    }

    #[test]
    fn deux_billes_lancees_l_une_vers_l_autre_ne_se_chevauchent_plus_apres_le_choc() {
        let dt = 1.0 / 30.0;
        let mut a = CorpsPhysique::new(Vec2::new(40.0, 50.0), 1.0, 1.0);
        let mut b = CorpsPhysique::new(Vec2::new(60.0, 50.3), 1.0, 1.0);
        a.vitesse = Vec2::new(8.0, 0.0);
        b.vitesse = Vec2::new(-8.0, 0.0);
        let p_avant = quantite_de_mouvement(&a, &b).norme();

        let mut choc = false;
        for _ in 0..120 {
            a.integrer(dt, 0.0, 0.0);
            b.integrer(dt, 0.0, 0.0);
            choc |= resoudre_paire(&mut a, &mut b);
            let distance = (b.position - a.position).norme();
            assert!(
                distance >= a.rayon + b.rayon - 1e-4,
                "chevauchement : {distance}"
            );
            let p = quantite_de_mouvement(&a, &b).norme();
            assert!(p <= p_avant + 1e-4, "la quantité de mouvement a crû");
        }
        assert!(choc, "le choc a eu lieu");
        // Choc mou : plus de rapprochement après le contact.
        assert!((b.vitesse - a.vitesse).produit_scalaire(b.position - a.position) >= -1e-4);
    }

    #[test]
    fn le_plus_leger_est_le_plus_deplace() {
        let mut lourd = CorpsPhysique::new(Vec2::new(10.0, 10.0), 3.0, 1.0);
        let mut leger = CorpsPhysique::new(Vec2::new(11.0, 10.0), 1.0, 1.0);
        assert!(resoudre_paire(&mut lourd, &mut leger));
        let deplacement_lourd = 10.0 - lourd.position.x;
        let deplacement_leger = leger.position.x - 11.0;
        assert!((deplacement_leger - 3.0 * deplacement_lourd).abs() < 1e-5);
        assert!(((leger.position - lourd.position).norme() - 2.0).abs() < 1e-5);
    }

    #[test]
    fn sans_chevauchement_rien_ne_change() {
        let mut a = CorpsPhysique::new(Vec2::new(10.0, 10.0), 1.0, 1.0);
        let mut b = CorpsPhysique::new(Vec2::new(13.0, 10.0), 1.0, 1.0);
        let (a0, b0) = (a.clone(), b.clone());
        assert!(!resoudre_paire(&mut a, &mut b));
        assert_eq!((a, b), (a0, b0));
    }

    #[test]
    fn centres_confondus_separes_sans_nan() {
        let mut a = CorpsPhysique::new(Vec2::new(10.0, 10.0), 1.0, 1.0);
        let mut b = CorpsPhysique::new(Vec2::new(10.0, 10.0), 1.0, 1.0);
        assert!(resoudre_paire(&mut a, &mut b));
        assert!(a.position.x.is_finite() && b.position.x.is_finite());
        assert!(((b.position - a.position).norme() - 2.0).abs() < 1e-5);
    }
}
