//! Document binaire des sauvegardes : valeurs nommées, lisibles sans connaître leur schéma.
//!
//! En-tête : `KERR`, version du conteneur (u32), longueur (u64), empreinte FNV-1a 128 du contenu. Entiers en
//! petit-boutiste. L'empreinte détecte une altération accidentelle, pas une falsification.

use std::collections::BTreeMap;

use kerr_mesures::releve::{Empreinte, Puits};

const MAGIE: &[u8; 4] = b"KERR";
const VERSION: u32 = 1;
const EN_TETE: usize = 4 + 4 + 8 + 16;
/// Imbrication maximale : une lecture ne peut pas épuiser la pile.
const PROFONDEUR_MAX: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum Champ {
    Entier(i128),
    /// Conservé au bit près.
    Reel(f64),
    Texte(String),
    Booleen(bool),
    Liste(Vec<Champ>),
    Objet(BTreeMap<String, Champ>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErreurDocument {
    /// Ce fichier n'est pas une sauvegarde de Kerr.
    Etranger,
    /// Écrit par une version plus récente.
    TropRecent(u32),
    /// Tronqué ou altéré.
    Corrompu,
}

impl Champ {
    pub fn objet<const N: usize>(champs: [(&str, Champ); N]) -> Self {
        Self::Objet(champs.into_iter().map(|(n, c)| (n.to_owned(), c)).collect())
    }

    /// Champ d'un objet. `None` si ce n'est pas un objet ou si le nom est absent.
    pub fn lire(&self, nom: &str) -> Option<&Champ> {
        match self {
            Self::Objet(o) => o.get(nom),
            _ => None,
        }
    }
    pub fn entier<T: TryFrom<i128>>(&self, nom: &str) -> Option<T> {
        match self.lire(nom)? {
            Self::Entier(n) => T::try_from(*n).ok(),
            _ => None,
        }
    }
    pub fn reel(&self, nom: &str) -> Option<f64> {
        match self.lire(nom)? {
            Self::Reel(x) => Some(*x),
            _ => None,
        }
    }
    pub fn texte(&self, nom: &str) -> Option<&str> {
        match self.lire(nom)? {
            Self::Texte(t) => Some(t),
            _ => None,
        }
    }
    pub fn booleen(&self, nom: &str) -> Option<bool> {
        match self.lire(nom)? {
            Self::Booleen(b) => Some(*b),
            _ => None,
        }
    }

    pub fn encoder(&self) -> Vec<u8> {
        let mut contenu = Vec::new();
        self.ecrire(&mut contenu);
        let mut octets = Vec::with_capacity(EN_TETE + contenu.len());
        octets.extend(MAGIE);
        octets.extend(VERSION.to_le_bytes());
        octets.extend((contenu.len() as u64).to_le_bytes());
        octets.extend(empreinte(&contenu));
        octets.extend(contenu);
        octets
    }

    pub fn decoder(octets: &[u8]) -> Result<Self, ErreurDocument> {
        let mut l = Lecteur(octets);
        if l.prendre(4) != Some(MAGIE) {
            return Err(ErreurDocument::Etranger);
        }
        let version = l.u32().ok_or(ErreurDocument::Corrompu)?;
        if version > VERSION {
            return Err(ErreurDocument::TropRecent(version));
        }
        let lu = (|| {
            let longueur = u64::from_le_bytes(l.tableau()?);
            let attendue: [u8; 16] = l.tableau()?;
            if version == 0 || longueur != l.0.len() as u64 || empreinte(l.0) != attendue {
                return None;
            }
            let c = l.champ(0)?;
            l.0.is_empty().then_some(c)
        })();
        lu.ok_or(ErreurDocument::Corrompu)
    }

    fn ecrire(&self, s: &mut Vec<u8>) {
        let texte = |s: &mut Vec<u8>, t: &str| {
            s.extend((t.len() as u32).to_le_bytes());
            s.extend(t.as_bytes());
        };
        match self {
            Self::Entier(n) => {
                s.push(0);
                s.extend(n.to_le_bytes());
            }
            Self::Reel(x) => {
                s.push(1);
                s.extend(x.to_bits().to_le_bytes());
            }
            Self::Texte(t) => {
                s.push(2);
                texte(s, t);
            }
            Self::Booleen(b) => s.extend([3, u8::from(*b)]),
            Self::Liste(l) => {
                s.push(4);
                s.extend((l.len() as u32).to_le_bytes());
                l.iter().for_each(|c| c.ecrire(s));
            }
            Self::Objet(o) => {
                s.push(5);
                s.extend((o.len() as u32).to_le_bytes());
                for (nom, c) in o {
                    texte(s, nom);
                    c.ecrire(s);
                }
            }
        }
    }
}

fn empreinte(octets: &[u8]) -> [u8; 16] {
    let mut e = Empreinte::default();
    e.octets("document", octets);
    e.valeur().to_le_bytes()
}

/// Lecture bornée par les octets restants : une longueur mensongère ne réserve aucune mémoire.
struct Lecteur<'a>(&'a [u8]);

impl<'a> Lecteur<'a> {
    fn prendre(&mut self, n: usize) -> Option<&'a [u8]> {
        let (pris, reste) = self.0.split_at_checked(n)?;
        self.0 = reste;
        Some(pris)
    }
    fn tableau<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.prendre(N)?.try_into().ok()
    }
    fn u32(&mut self) -> Option<u32> {
        self.tableau().map(u32::from_le_bytes)
    }
    fn texte(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.prendre(n)?.to_vec()).ok()
    }
    fn champ(&mut self, profondeur: usize) -> Option<Champ> {
        if profondeur > PROFONDEUR_MAX {
            return None;
        }
        Some(match self.tableau::<1>()?[0] {
            0 => Champ::Entier(i128::from_le_bytes(self.tableau()?)),
            1 => Champ::Reel(f64::from_bits(u64::from_le_bytes(self.tableau()?))),
            2 => Champ::Texte(self.texte()?),
            3 => match self.tableau::<1>()?[0] {
                0 => Champ::Booleen(false),
                1 => Champ::Booleen(true),
                _ => return None,
            },
            4 => {
                let n = self.u32()?;
                let mut l = Vec::new();
                for _ in 0..n {
                    l.push(self.champ(profondeur + 1)?);
                }
                Champ::Liste(l)
            }
            5 => {
                let n = self.u32()?;
                let mut o = BTreeMap::new();
                for _ in 0..n {
                    let nom = self.texte()?;
                    // Un nom répété rendrait la lecture ambiguë.
                    if o.insert(nom, self.champ(profondeur + 1)?).is_some() {
                        return None;
                    }
                }
                Champ::Objet(o)
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn exemple() -> Champ {
        Champ::objet([
            ("n", Champ::Entier(-7)),
            ("x", Champ::Reel(-0.0)),
            ("t", Champ::Texte("Nice, été".into())),
            ("b", Champ::Booleen(true)),
            ("l", Champ::Liste(vec![Champ::Booleen(false), Champ::objet([])])),
        ])
    }

    #[test]
    fn aller_retour() {
        let e = exemple();
        assert_eq!(Champ::decoder(&e.encoder()), Ok(e.clone()));
        assert_eq!(
            (e.entier::<i8>("n"), e.entier::<u8>("n"), e.entier::<i8>("x")),
            (Some(-7), None, None)
        );
        assert_eq!(e.reel("x").map(f64::to_bits), Some((-0f64).to_bits()));
        assert_eq!(
            (e.texte("t"), e.booleen("b"), e.reel("t")),
            (Some("Nice, été"), Some(true), None)
        );
        assert_eq!(
            (e.texte("n"), e.booleen("n"), Champ::Entier(1).lire("n")),
            (None, None, None)
        );
    }

    /// Toute troncature et tout bit inversé sont vus. Aucune lecture ne panique.
    #[test]
    fn toute_alteration_est_detectee() {
        let sain = exemple().encoder();
        for n in 0..sain.len() {
            assert!(Champ::decoder(&sain[..n]).is_err(), "tronqué à {n}");
        }
        for bit in 0..sain.len() * 8 {
            let mut o = sain.clone();
            o[bit / 8] ^= 1 << (bit % 8);
            assert!(Champ::decoder(&o).is_err(), "bit {bit}");
        }
        let mut long = sain;
        long.push(0);
        assert_eq!(Champ::decoder(&long), Err(ErreurDocument::Corrompu));
    }

    fn sceller(contenu: &[u8]) -> Vec<u8> {
        let mut o = [
            &MAGIE[..],
            &VERSION.to_le_bytes(),
            &(contenu.len() as u64).to_le_bytes(),
        ]
        .concat();
        o.extend(empreinte(contenu));
        o.extend(contenu);
        o
    }

    /// Contenus malformés mais correctement scellés : comptes énormes, imbrication, doublon, restes.
    #[test]
    fn un_contenu_hostile_est_refuse() {
        let max = u32::MAX.to_le_bytes();
        let imbrique = [4, 1, 0, 0, 0].repeat(100_000);
        let doublon = [
            &[5u8, 2, 0, 0, 0][..],
            &[1, 0, 0, 0, b'a', 3, 1],
            &[1, 0, 0, 0, b'a', 3, 1],
        ]
        .concat();
        let cas = [
            vec![],
            vec![9],
            vec![3, 2],
            [&[4u8][..], &max].concat(),
            [&[5u8][..], &max].concat(),
            [&[2u8][..], &max, b"abc"].concat(),
            vec![2, 1, 0, 0, 0, 0xff],
            imbrique,
            doublon,
            vec![3, 1, 0],
        ];
        for c in cas {
            assert_eq!(
                Champ::decoder(&sceller(&c)),
                Err(ErreurDocument::Corrompu),
                "{:?}",
                &c[..c.len().min(8)]
            );
        }
        assert_eq!(Champ::decoder(&sceller(&[3, 1])), Ok(Champ::Booleen(true)));
        // L'imbrication permise passe encore.
        let mut c = Champ::Booleen(true);
        for _ in 0..PROFONDEUR_MAX {
            c = Champ::Liste(vec![c]);
        }
        assert_eq!(Champ::decoder(&c.encoder()), Ok(c.clone()));
        assert!(Champ::decoder(&Champ::Liste(vec![c]).encoder()).is_err());
    }

    #[test]
    fn versions_du_conteneur() {
        let mut o = exemple().encoder();
        o[4] = 2;
        assert_eq!(Champ::decoder(&o), Err(ErreurDocument::TropRecent(2)));
        o[4] = 0;
        assert_eq!(Champ::decoder(&o), Err(ErreurDocument::Corrompu));
        assert_eq!(Champ::decoder(b"PNG et suite"), Err(ErreurDocument::Etranger));
    }
}
