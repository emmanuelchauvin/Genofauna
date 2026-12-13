//! Pont entre le cœur Rust et Unity : fonctions à interface C.
//!
//! Règles appliquées à toutes les fonctions :
//! - aucune panique ne traverse la frontière C : le code est entouré de
//!   `catch_unwind` et renvoie une valeur neutre en cas d'erreur ;
//! - les pointeurs nuls sont vérifiés ;
//! - la propriété de la mémoire est documentée sur chaque fonction.
//!
//! Un `Monde` créé par `gf_monde_creer` appartient à l'appelant (Unity), qui
//! doit le libérer avec `gf_monde_detruire`, une seule fois.

use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::LazyLock;

use genofauna_core::obstacles::obstacles_des_fourres;
use genofauna_core::{ConfigMonde, Monde};

pub mod archipel_ffi;
pub use archipel_ffi::*;

/// Version du cœur sous forme de chaîne C, construite une seule fois.
static VERSION: LazyLock<CString> = LazyLock::new(|| {
    CString::new(genofauna_core::version()).expect("la version ne contient pas d'octet nul")
});

/// Renvoie la version du cœur.
///
/// Mémoire : la chaîne est statique, terminée par un zéro. L'appelant ne doit
/// **pas** la libérer. Renvoie un pointeur nul en cas d'erreur interne.
#[unsafe(no_mangle)]
pub extern "C" fn gf_version() -> *const c_char {
    catch_unwind(|| VERSION.as_ptr()).unwrap_or(std::ptr::null())
}

/// Crée un monde avec la configuration par défaut et la graine donnée.
///
/// Mémoire : le monde renvoyé appartient à l'appelant, qui doit le libérer
/// avec `gf_monde_detruire`. Renvoie un pointeur nul en cas d'erreur interne
/// ou de configuration invalide.
#[unsafe(no_mangle)]
pub extern "C" fn gf_monde_creer(graine: u64) -> *mut Monde {
    catch_unwind(|| {
        let config = ConfigMonde {
            graine,
            ..ConfigMonde::default()
        };
        match Monde::nouveau(config) {
            Ok(monde) => Box::into_raw(Box::new(monde)),
            Err(_) => std::ptr::null_mut(),
        }
    })
    .unwrap_or(std::ptr::null_mut())
}

/// Exécute `n` pas de simulation.
///
/// Mémoire : le monde reste la propriété de l'appelant. Ne fait rien si
/// `monde` est nul.
///
/// # Safety
///
/// `monde` doit être nul ou un pointeur renvoyé par `gf_monde_creer` et pas
/// encore détruit, sans autre accès simultané.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_monde_pas(monde: *mut Monde, n: u32) {
    if monde.is_null() {
        return;
    }
    // SAFETY : garanti par le contrat de la fonction (pointeur valide, accès exclusif).
    let monde = unsafe { &mut *monde };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        for _ in 0..n {
            monde.pas();
        }
    }));
}

/// Renvoie le nombre de pas effectués par le monde.
///
/// Mémoire : le monde reste la propriété de l'appelant. Renvoie 0 si `monde`
/// est nul ou en cas d'erreur interne.
///
/// # Safety
///
/// `monde` doit être nul ou un pointeur renvoyé par `gf_monde_creer` et pas
/// encore détruit.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_monde_nombre_de_pas(monde: *const Monde) -> u64 {
    if monde.is_null() {
        return 0;
    }
    // SAFETY : garanti par le contrat de la fonction (pointeur valide).
    let monde = unsafe { &*monde };
    catch_unwind(AssertUnwindSafe(|| monde.nombre_de_pas())).unwrap_or(0)
}

/// Libère un monde créé par `gf_monde_creer`.
///
/// Mémoire : après l'appel, le pointeur n'est plus valide et ne doit plus
/// être utilisé. Ne fait rien si `monde` est nul.
///
/// # Safety
///
/// `monde` doit être nul ou un pointeur renvoyé par `gf_monde_creer`, pas
/// encore détruit. Chaque monde ne doit être détruit qu'une seule fois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_monde_detruire(monde: *mut Monde) {
    if monde.is_null() {
        return;
    }
    // SAFETY : le pointeur vient de Box::into_raw dans gf_monde_creer (contrat de la fonction).
    let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(monde) })));
}

/// Obstacles (murs des fourrés, étape 5c) d'un monde décrit par sa
/// configuration TOML, celle que contient l'en-tête d'un rejeu. Le cœur
/// calcule les rectangles : la visionneuse ne fait que les dessiner.
///
/// Chaque obstacle occupe 4 nombres dans `sortie` : `min_x, min_y, max_x,
/// max_y`. Renvoie le nombre d'obstacles (0 sans fourré). Si `capacite`
/// (en obstacles) est trop petite ou si `sortie` est nul, rien n'est écrit
/// et la valeur renvoyée dit combien de place il faut : on peut donc
/// appeler une première fois avec `sortie` nul pour connaître la taille.
/// Renvoie -1 si `config_toml` est nul, illisible (UTF-8, TOML) ou invalide,
/// ou en cas d'erreur interne.
///
/// Mémoire : `config_toml` et `sortie` restent la propriété de l'appelant ;
/// la fonction ne garde aucun des deux pointeurs après l'appel.
///
/// # Safety
///
/// `config_toml` doit être nul ou une chaîne C valide terminée par un zéro.
/// `sortie` doit être nul ou pointer vers au moins `4 × capacite` nombres
/// `f32` modifiables.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_obstacles_depuis_config(
    config_toml: *const c_char,
    sortie: *mut f32,
    capacite: u32,
) -> i32 {
    if config_toml.is_null() {
        return -1;
    }
    // SAFETY : garanti par le contrat de la fonction (chaîne C valide).
    let texte = unsafe { CStr::from_ptr(config_toml) };
    let obstacles = catch_unwind(|| {
        let config: ConfigMonde = toml::from_str(texte.to_str().ok()?).ok()?;
        config.valider().ok()?;
        Some(obstacles_des_fourres(&config.fourres))
    });
    let Ok(Some(obstacles)) = obstacles else {
        return -1;
    };
    let Ok(nombre) = i32::try_from(obstacles.len()) else {
        return -1;
    };
    if sortie.is_null() || (capacite as usize) < obstacles.len() {
        return nombre;
    }
    for (i, o) in obstacles.iter().enumerate() {
        let valeurs = [o.min.x, o.min.y, o.max.x, o.max.y];
        for (j, v) in valeurs.into_iter().enumerate() {
            // SAFETY : i < capacite, donc 4 × i + j < 4 × capacite (contrat).
            unsafe { *sortie.add(4 * i + j) = v };
        }
    }
    nombre
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_version_c_correspond_au_coeur() {
        let pointeur = gf_version();
        assert!(!pointeur.is_null());
        // SAFETY : gf_version renvoie une chaîne C statique valide.
        let texte = unsafe { CStr::from_ptr(pointeur) }.to_str().unwrap();
        assert_eq!(texte, genofauna_core::version());
    }

    #[test]
    fn creer_avancer_detruire() {
        let monde = gf_monde_creer(42);
        assert!(!monde.is_null());
        // SAFETY : monde vient de gf_monde_creer et n'est détruit qu'une fois, à la fin.
        unsafe {
            assert_eq!(gf_monde_nombre_de_pas(monde), 0);
            gf_monde_pas(monde, 100);
            assert_eq!(gf_monde_nombre_de_pas(monde), 100);
            gf_monde_pas(monde, 900);
            assert_eq!(gf_monde_nombre_de_pas(monde), 1000);
            gf_monde_detruire(monde);
        }
    }

    #[test]
    fn la_graine_est_transmise() {
        let monde = gf_monde_creer(1234);
        // SAFETY : monde vient de gf_monde_creer et n'est détruit qu'une fois.
        unsafe {
            assert_eq!((*monde).config().graine, 1234);
            gf_monde_detruire(monde);
        }
    }

    #[test]
    fn les_obstacles_viennent_de_la_configuration() {
        // Un fourré de la démo, dans un monde de 100 × 100 puis de 20 × 20.
        let fourre =
            "[[fourres]]\ncentre = [25.0, 25.0]\ncote = 14.0\nepaisseur = 2.0\npassage = 2.3\n";
        let config = CString::new(format!("largeur = 100.0\nhauteur = 100.0\n{fourre}")).unwrap();
        // SAFETY : chaînes C valides ; `sortie` contient 4 × capacite nombres.
        unsafe {
            // Première demande : la taille seule.
            assert_eq!(
                gf_obstacles_depuis_config(config.as_ptr(), std::ptr::null_mut(), 0),
                8
            );
            let mut sortie = [0f32; 32];
            assert_eq!(
                gf_obstacles_depuis_config(config.as_ptr(), sortie.as_mut_ptr(), 7),
                8,
                "place insuffisante : rien n'est écrit"
            );
            assert_eq!(sortie, [0.0; 32]);
            assert_eq!(
                gf_obstacles_depuis_config(config.as_ptr(), sortie.as_mut_ptr(), 8),
                8
            );
            // Premier mur : le bas, à gauche du passage.
            assert_eq!(&sortie[..4], &[18.0, 18.0, 23.85, 20.0]);

            // Sans fourré : aucun obstacle.
            let vide = CString::new("graine = 3").unwrap();
            assert_eq!(
                gf_obstacles_depuis_config(vide.as_ptr(), sortie.as_mut_ptr(), 8),
                0
            );
            // Illisible ou invalide : -1.
            let illisible = CString::new("graine = \"x\"").unwrap();
            assert_eq!(
                gf_obstacles_depuis_config(illisible.as_ptr(), sortie.as_mut_ptr(), 8),
                -1
            );
            let hors_du_monde =
                CString::new(format!("largeur = 20.0\nhauteur = 20.0\n{fourre}")).unwrap();
            assert_eq!(
                gf_obstacles_depuis_config(hors_du_monde.as_ptr(), sortie.as_mut_ptr(), 8),
                -1
            );
        }
    }

    #[test]
    fn les_pointeurs_nuls_sont_ignores() {
        // SAFETY : les fonctions acceptent explicitement un pointeur nul.
        unsafe {
            gf_monde_pas(std::ptr::null_mut(), 10);
            assert_eq!(gf_monde_nombre_de_pas(std::ptr::null()), 0);
            gf_monde_detruire(std::ptr::null_mut());
            let mut sortie = [0f32; 4];
            assert_eq!(
                gf_obstacles_depuis_config(std::ptr::null(), sortie.as_mut_ptr(), 1),
                -1
            );
        }
    }
}
