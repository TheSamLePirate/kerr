//! Tuiles fines d'une carte en cube, lues une à une dans une archive.
//!
//! Le format est décrit par `contenu/fabrique/tuiles.py`. Le niveau n découpe chaque face en 2^n tuiles de côté. Une
//! tuile absente dit que le niveau précédent suffit, comme en pleine mer.

use std::io::Read;

use crate::image::{Canaux, jpeg};
use crate::texture::{Codage, Texture, comprimer_tuile};
use crate::{ErreurContenu, erreur};

/// Points utiles par côté, marge, puis côté entier : une seule forme, celle que le moteur sait ranger.
pub const COTE: usize = 512;
pub const MARGE: usize = 8;
pub const GRAND: usize = COTE + 2 * MARGE;
/// Niveaux de détail par tuile. Au-delà, le niveau précédent de l'archive prend la suite.
pub const NIVEAUX: usize = 3;
/// Finesse maximale admise : un relief au mètre sur la Terre entière n'en demande pas plus.
const NIVEAU_MAX: u32 = 15;
const ENTREE: usize = 12;
const TETE: usize = 24;

/// Place d'une tuile. Faces dans l'ordre +x, −x, +y, −y, +z, −z.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cle {
    pub niveau: u8,
    pub face: u8,
    pub ligne: u16,
    pub colonne: u16,
}

impl Cle {
    /// Tuile du niveau précédent qui contient celle-ci.
    pub fn mere(self) -> Option<Self> {
        Some(Self {
            niveau: self.niveau.checked_sub(1)?,
            face: self.face,
            ligne: self.ligne / 2,
            colonne: self.colonne / 2,
        })
    }
}

/// Table des tuiles. Le fichier reste sur le disque : l'hôte lit la plage demandée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    premier: u32,
    niveaux: u32,
    /// Position et taille, dans l'ordre du fichier.
    entrees: Vec<(u64, u32)>,
}

fn nombre(premier: u32, niveaux: u32) -> usize {
    (premier..premier + niveaux).map(|n| 6usize << (2 * n)).sum()
}

impl Table {
    /// Lit la tête et la table depuis le début du fichier, de longueur connue.
    pub fn lire(nom: &str, mut fichier: impl Read, longueur: u64) -> Result<Self, ErreurContenu> {
        let mut tete = [0u8; TETE];
        if fichier.read_exact(&mut tete).is_err() || &tete[..4] != b"KTUI" {
            return erreur(nom, "ce n'est pas une archive de tuiles");
        }
        let mot = |i: usize| u32::from_le_bytes([tete[i], tete[i + 1], tete[i + 2], tete[i + 3]]);
        if [mot(4), mot(8), mot(12)] != [1, COTE as u32, MARGE as u32] {
            return erreur(nom, "version ou forme de tuile inconnue");
        }
        let (premier, niveaux) = (mot(16), mot(20));
        if niveaux == 0 || premier.saturating_add(niveaux) > NIVEAU_MAX + 1 {
            return erreur(nom, "niveaux refusés");
        }
        let n = nombre(premier, niveaux);
        let debut = (TETE + n * ENTREE) as u64;
        if debut > longueur {
            return erreur(nom, "table plus longue que le fichier");
        }
        let mut octets = vec![0; n * ENTREE];
        if fichier.read_exact(&mut octets).is_err() {
            return erreur(nom, "table tronquée");
        }
        let entrees: Vec<(u64, u32)> = octets
            .as_chunks::<ENTREE>()
            .0
            .iter()
            .map(|e| {
                let (a, b) = e.split_at(8);
                let mut p = [0; 8];
                p.copy_from_slice(a);
                (
                    u64::from_le_bytes(p),
                    u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                )
            })
            .collect();
        let sain = entrees
            .iter()
            .all(|&(p, t)| t == 0 || (p >= debut && p.checked_add(t.into()).is_some_and(|f| f <= longueur)));
        if !sain {
            return erreur(nom, "tuile hors du fichier");
        }
        Ok(Self {
            premier,
            niveaux,
            entrees,
        })
    }

    pub fn premier(&self) -> u8 {
        self.premier as u8
    }
    pub fn dernier(&self) -> u8 {
        (self.premier + self.niveaux - 1) as u8
    }

    /// Position et taille d'une tuile. `None` : absente, ou hors des niveaux de l'archive.
    pub fn place(&self, c: Cle) -> Option<(u64, u32)> {
        let n = u32::from(c.niveau);
        let cote = 1usize.checked_shl(n)?;
        let (l, k) = (usize::from(c.ligne), usize::from(c.colonne));
        if n < self.premier || n >= self.premier + self.niveaux || c.face > 5 || l >= cote || k >= cote {
            return None;
        }
        let rang = nombre(self.premier, n - self.premier) + (usize::from(c.face) * cote + l) * cote + k;
        self.entrees.get(rang).copied().filter(|e| e.1 > 0)
    }

    pub fn presentes(&self) -> usize {
        self.entrees.iter().filter(|e| e.1 > 0).count()
    }
}

/// Ce qu'une archive contient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nature {
    Couleur(Codage),
    Grandeur,
    Hauteurs,
}

/// Tuile prête à copier sur le GPU.
#[derive(Clone, Debug, PartialEq)]
pub enum Tuile {
    Texture(Texture),
    /// Hauteurs en mètres, `GRAND` par `GRAND`.
    Hauteurs(Vec<i16>),
}

pub fn decoder(nom: &str, nature: Nature, octets: &[u8]) -> Result<Tuile, ErreurContenu> {
    let (canaux, codage) = match nature {
        Nature::Hauteurs => return hauteurs(nom, octets).map(Tuile::Hauteurs),
        Nature::Couleur(c) => (Canaux::Rgba, c),
        Nature::Grandeur => (Canaux::Gris, Codage::Lineaire),
    };
    let i = jpeg(nom, octets, canaux)?;
    if (i.largeur, i.hauteur) != (GRAND, GRAND) {
        return erreur(nom, "tuile de mauvaise taille");
    }
    Ok(Tuile::Texture(comprimer_tuile(i, codage, NIVEAUX)))
}

/// Deux écritures : au pas de deux mètres, différences sur la ligne ; ou, après un octet 2, au pas d'un mètre,
/// différences avec la gauche et le dessus. Un flux zlib ne commence jamais par 2.
fn hauteurs(nom: &str, octets: &[u8]) -> Result<Vec<i16>, ErreurContenu> {
    const N: usize = GRAND * GRAND;
    let (fines, octets) = match octets {
        [2, suite @ ..] => (true, suite),
        _ => (false, octets),
    };
    let mut plans = Vec::with_capacity(2 * N + 1);
    let lu = flate2::read::ZlibDecoder::new(octets)
        .take(2 * N as u64 + 1)
        .read_to_end(&mut plans);
    if lu.is_err() || plans.len() != 2 * N {
        return erreur(nom, "hauteurs tronquées ou trop longues");
    }
    let (bas, hauts) = plans.split_at(N);
    let mut m = Vec::with_capacity(N);
    for (b, h) in bas
        .as_chunks::<GRAND>()
        .0
        .iter()
        .zip(hauts.as_chunks::<GRAND>().0)
    {
        let mut v = 0i16;
        m.extend(b.iter().zip(h).map(|(&b, &h)| {
            v = v.wrapping_add(i16::from_le_bytes([b, h]));
            if fines { v } else { v.saturating_mul(2) }
        }));
    }
    if fines {
        for i in GRAND..N {
            m[i] = m[i].wrapping_add(m[i - GRAND]);
        }
    }
    Ok(m)
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::io::Write;

    /// Archive du seul niveau 0 : six tuiles, dont une absente.
    fn archive(tuiles: [&[u8]; 6]) -> Vec<u8> {
        let mut o = b"KTUI".to_vec();
        for m in [1, 512, 8, 0, 1u32] {
            o.extend(m.to_le_bytes());
        }
        let mut place = (TETE + 6 * ENTREE) as u64;
        for t in tuiles {
            o.extend(if t.is_empty() { 0 } else { place }.to_le_bytes());
            o.extend((t.len() as u32).to_le_bytes());
            place += t.len() as u64;
        }
        o.extend(tuiles.concat());
        o
    }
    fn lire(o: &[u8]) -> Result<Table, ErreurContenu> {
        Table::lire("x", o, o.len() as u64)
    }

    #[test]
    fn places_dans_l_archive() {
        let o = archive([b"aa", b"", b"bbb", b"c", b"d", b"e"]);
        let t = lire(&o).unwrap();
        let cle = |face| Cle {
            niveau: 0,
            face,
            ligne: 0,
            colonne: 0,
        };
        let contenu = |c| t.place(c).map(|(p, n)| &o[p as usize..][..n as usize]);
        assert_eq!(contenu(cle(0)), Some(&b"aa"[..]));
        assert_eq!((contenu(cle(1)), contenu(cle(2))), (None, Some(&b"bbb"[..])));
        assert_eq!((t.premier(), t.dernier(), t.presentes()), (0, 0, 5));
        for hors in [
            cle(6),
            Cle { niveau: 1, ..cle(0) },
            Cle { ligne: 1, ..cle(0) },
            Cle { colonne: 1, ..cle(0) },
        ] {
            assert_eq!(t.place(hors), None);
        }
        let fille = Cle {
            niveau: 3,
            face: 2,
            ligne: 5,
            colonne: 6,
        };
        assert_eq!(
            fille.mere(),
            Some(Cle {
                niveau: 2,
                face: 2,
                ligne: 2,
                colonne: 3
            })
        );
        assert_eq!(cle(0).mere(), None);
    }

    /// Deux niveaux à partir du premier : chaque tuile a sa place, dans l'ordre niveau, face, ligne, colonne.
    #[test]
    fn chaque_tuile_a_sa_place() {
        let mut o = b"KTUI".to_vec();
        for m in [1, 512, 8, 1, 2u32] {
            o.extend(m.to_le_bytes());
        }
        let n = 6 * (4 + 16);
        let debut = (TETE + n * ENTREE) as u64;
        let sans_tuile = [o.clone(), vec![0; n * ENTREE]].concat();
        for i in 0..n as u64 {
            o.extend((debut + i).to_le_bytes());
            o.extend(1u32.to_le_bytes());
        }
        o.extend(vec![0; n]);
        let t = lire(&o).unwrap();
        assert_eq!((t.premier(), t.dernier(), t.presentes()), (1, 2, n));
        let mut rang = 0;
        for niveau in 0..=4u8 {
            let cote = 1u16 << niveau;
            for face in 0..=6 {
                for ligne in 0..=cote {
                    for colonne in 0..=cote {
                        let c = Cle {
                            niveau,
                            face,
                            ligne,
                            colonne,
                        };
                        let dedans = (1..=2).contains(&niveau) && face < 6 && ligne < cote && colonne < cote;
                        assert_eq!(t.place(c), dedans.then_some((debut + rang, 1)), "{c:?}");
                        rang += u64::from(dedans);
                    }
                }
            }
        }
        assert_eq!(rang, n as u64);
        // Une archive toute vide finit juste après sa table.
        assert_eq!(lire(&sans_tuile).unwrap().presentes(), 0);
    }

    #[test]
    fn niveau_le_plus_fin_admis() {
        let motif = |premier: u8, niveaux: u8| {
            let mut o = archive([b"a"; 6]);
            (o[16], o[20]) = (premier, niveaux);
            lire(&o).unwrap_err().to_string()
        };
        assert!(motif(15, 1).contains("table plus longue"));
        assert!(motif(15, 2).contains("niveaux refusés") && motif(16, 1).contains("niveaux refusés"));
    }

    #[test]
    fn archives_fautives_refusees() {
        let bon = archive([b"a"; 6]);
        assert!(lire(&bon).is_ok());
        let faute = |i: usize, v: &[u8]| {
            let mut o = bon.clone();
            o[i..i + v.len()].copy_from_slice(v);
            assert!(lire(&o).is_err(), "{i} {v:?}");
        };
        faute(0, b"X");
        faute(4, &[2]);
        faute(8, &[1]);
        faute(16, &[16]);
        faute(16, &u32::MAX.to_le_bytes());
        faute(20, &[0]);
        faute(20, &[9]);
        faute(TETE, &[1]);
        faute(TETE, &u64::MAX.to_le_bytes());
        faute(TETE + 8, &u32::MAX.to_le_bytes());
        for n in [0, 10, TETE, TETE + 30, bon.len() - 1] {
            assert!(lire(&bon[..n]).is_err(), "{n}");
        }
    }

    #[test]
    fn hauteurs_au_metre() {
        let voulu: Vec<i16> = (0..GRAND * GRAND)
            .map(|i| ((i % GRAND) as i32 * 37 - (i / GRAND) as i32 * 53 + (i * i % 91) as i32) as i16)
            .collect();
        let lu = |x: usize, y: usize| voulu[y * GRAND + x];
        let mut plans = vec![0u8; 2 * GRAND * GRAND];
        for (i, _) in voulu.iter().enumerate() {
            let (x, y) = (i % GRAND, i / GRAND);
            // Différence avec la gauche, puis la même au-dessus retirée.
            let gauche = |y: usize| lu(x, y).wrapping_sub(if x > 0 { lu(x - 1, y) } else { 0 });
            let d = gauche(y).wrapping_sub(if y > 0 { gauche(y - 1) } else { 0 });
            [plans[i], plans[GRAND * GRAND + i]] = d.to_le_bytes();
        }
        let mut z = flate2::write::ZlibEncoder::new(vec![2], flate2::Compression::fast());
        z.write_all(&plans).unwrap();
        let o = z.finish().unwrap();
        assert_eq!(
            decoder("x", Nature::Hauteurs, &o).unwrap(),
            Tuile::Hauteurs(voulu)
        );
        assert!(decoder("x", Nature::Hauteurs, &[2]).is_err());
    }

    #[test]
    fn hauteurs_en_differences() {
        let compresser = |o: &[u8]| {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
            z.write_all(o).unwrap();
            z.finish().unwrap()
        };
        let mut plans = vec![0u8; 2 * GRAND * GRAND];
        // Première ligne : 3, puis −2 partout ailleurs sur la ligne.
        (plans[0], plans[1]) = (3, 0xfb);
        plans[GRAND * GRAND + 1] = 0xff;
        let Ok(Tuile::Hauteurs(h)) = decoder("x", Nature::Hauteurs, &compresser(&plans)) else {
            panic!()
        };
        assert_eq!((h[0], h[1], h[GRAND - 1], h[GRAND]), (6, -4, -4, 0));
        for faux in [&plans[1..], &[&plans[..], &[0]].concat()] {
            assert!(decoder("x", Nature::Hauteurs, &compresser(faux)).is_err());
        }
        assert!(decoder("x", Nature::Hauteurs, b"rien").is_err());
        assert!(decoder("x", Nature::Grandeur, b"rien").is_err());
    }
}
