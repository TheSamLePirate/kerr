//! Relevé d'état : la même description produit une empreinte à comparer et la liste des champs qui diffèrent.

/// Reçoit les champs d'un état, dans un ordre fixe.
pub trait Puits {
    fn octets(&mut self, champ: &str, valeur: &[u8]);

    fn reel(&mut self, champ: &str, v: f64) {
        self.octets(champ, &v.to_bits().to_le_bytes());
    }
    fn entier(&mut self, champ: &str, v: i128) {
        self.octets(champ, &v.to_le_bytes());
    }
    fn texte(&mut self, champ: &str, v: &str) {
        self.octets(champ, v.as_bytes());
    }
    fn booleen(&mut self, champ: &str, v: bool) {
        self.octets(champ, &[u8::from(v)]);
    }
}

/// Empreinte FNV-1a sur 128 bits. Détecte une divergence accidentelle, sans résister à un adversaire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Empreinte(u128);

impl Default for Empreinte {
    fn default() -> Self {
        Self(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d)
    }
}

impl Empreinte {
    /// Empreinte d'une suite d'octets, sans nom ni longueur de champ : celle d'un fichier entier.
    pub fn brute(octets: &[u8]) -> Self {
        let mut e = Self::default();
        e.avaler(octets);
        e
    }
    pub fn valeur(self) -> u128 {
        self.0
    }
    fn avaler(&mut self, octets: &[u8]) {
        for &o in octets {
            self.0 = (self.0 ^ u128::from(o)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
        }
    }
}

impl core::fmt::Display for Empreinte {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

impl Puits for Empreinte {
    fn octets(&mut self, champ: &str, valeur: &[u8]) {
        // Les longueurs séparent les champs : ("ab", "c") et ("a", "bc") diffèrent.
        self.avaler(&(champ.len() as u64).to_le_bytes());
        self.avaler(champ.as_bytes());
        self.avaler(&(valeur.len() as u64).to_le_bytes());
        self.avaler(valeur);
    }
}

/// Garde chaque champ pour nommer le premier écart entre deux états.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Releve(pub Vec<(String, Vec<u8>)>);

impl Puits for Releve {
    fn octets(&mut self, champ: &str, valeur: &[u8]) {
        self.0.push((champ.to_owned(), valeur.to_vec()));
    }
}

impl Releve {
    /// Nom du premier champ différent, ou `None` si les deux relevés sont identiques.
    pub fn premier_ecart<'a>(&'a self, autre: &'a Self) -> Option<&'a str> {
        let i = self.0.iter().zip(&autre.0).position(|(a, b)| a != b);
        match i {
            Some(i) => Some(&self.0[i].0),
            None if self.0.len() == autre.0.len() => None,
            None => {
                let plus_long = if self.0.len() > autre.0.len() { self } else { autre };
                Some(&plus_long.0[self.0.len().min(autre.0.len())].0)
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Vecteurs publiés de FNV-1a sur 128 bits.
    #[test]
    fn vecteurs_fnv() {
        let e = |t: &str| Empreinte::brute(t.as_bytes()).to_string();
        assert_eq!(e(""), "6c62272e07bb014262b821756295c58d");
        assert_eq!(e("a"), "d228cb696f1a8caf78912b704e4a8964");
    }
}
