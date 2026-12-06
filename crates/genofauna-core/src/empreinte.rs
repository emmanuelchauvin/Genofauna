//! Empreinte déterministe de l'état du monde : FNV-1a 64 bits, écrit maison.
//!
//! Deux états identiques donnent la même empreinte (sur la même machine) ;
//! la moindre différence d'un bit change l'empreinte avec une très forte
//! probabilité. Sert à vérifier le déterminisme.

const BASE_FNV: u64 = 0xcbf2_9ce4_8422_2325;
const PREMIER_FNV: u64 = 0x0000_0100_0000_01b3;

/// Accumulateur d'empreinte FNV-1a.
#[derive(Debug, Clone)]
pub struct Empreinte {
    etat: u64,
}

impl Default for Empreinte {
    fn default() -> Self {
        Self::new()
    }
}

impl Empreinte {
    /// Crée un accumulateur vide.
    pub fn new() -> Self {
        Self { etat: BASE_FNV }
    }

    /// Ajoute des octets à l'empreinte.
    pub fn ecrire_octets(&mut self, octets: &[u8]) {
        for &octet in octets {
            self.etat ^= u64::from(octet);
            self.etat = self.etat.wrapping_mul(PREMIER_FNV);
        }
    }

    /// Ajoute un entier 64 bits (petit-boutiste, pour être indépendant de la machine).
    pub fn ecrire_u64(&mut self, valeur: u64) {
        self.ecrire_octets(&valeur.to_le_bytes());
    }

    /// Ajoute un entier signé 64 bits (petit-boutiste).
    pub fn ecrire_i64(&mut self, valeur: i64) {
        self.ecrire_octets(&valeur.to_le_bytes());
    }

    /// Ajoute un entier 128 bits.
    pub fn ecrire_u128(&mut self, valeur: u128) {
        self.ecrire_octets(&valeur.to_le_bytes());
    }

    /// Ajoute un flottant, bit pour bit (`to_bits`) : distingue 0.0 et -0.0.
    pub fn ecrire_f32(&mut self, valeur: f32) {
        self.ecrire_octets(&valeur.to_bits().to_le_bytes());
    }

    /// Valeur finale de l'empreinte.
    pub fn valeur(&self) -> u64 {
        self.etat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs_de_reference_fnv1a() {
        // Valeurs de référence publiées de FNV-1a 64 bits.
        assert_eq!(Empreinte::new().valeur(), 0xcbf2_9ce4_8422_2325);
        let mut e = Empreinte::new();
        e.ecrire_octets(b"a");
        assert_eq!(e.valeur(), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn un_bit_de_difference_change_l_empreinte() {
        let mut a = Empreinte::new();
        let mut b = Empreinte::new();
        a.ecrire_f32(0.0);
        b.ecrire_f32(-0.0);
        assert_ne!(a.valeur(), b.valeur());
    }
}
