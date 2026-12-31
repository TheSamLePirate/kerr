//! Tuiles fines d'une carte en cube, lues une à une dans une archive.
//!
//! Deux formats : `contenu/fabrique/tuiles.py` pour un astre entier, `lieu.py` pour un lieu fin. Le niveau n découpe chaque face en 2^n tuiles de côté. Une
//! tuile absente dit que le niveau précédent suffit, comme en pleine mer.

use std::collections::HashSet;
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
/// Finesse maximale admise : trente centimètres par point sur la Terre.
pub const NIVEAU_MAX: u32 = 16;
/// Une table pleine plus fine que cela pèserait des gigaoctets : un lieu fin passe par une table creuse.
const NIVEAU_PLEIN_MAX: u32 = 9;
const TUILES_MAX: usize = 4 << 20;
const TETE_CREUSE: usize = 32;
const ENTREE_CREUSE: usize = 24;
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

    /// Rang dans une table creuse.
    fn rang(self) -> u64 {
        u64::from(self.niveau) << 40
            | u64::from(self.face) << 36
            | u64::from(self.ligne) << 18
            | u64::from(self.colonne)
    }
    fn depuis_rang(r: u64) -> Option<Self> {
        let c = Self {
            niveau: u8::try_from(r >> 40).ok()?,
            face: (r >> 36 & 15) as u8,
            ligne: u16::try_from(r >> 18 & 0x3_ffff).ok()?,
            colonne: u16::try_from(r & 0x3_ffff).ok()?,
        };
        let cote = 1u32.checked_shl(c.niveau.into())?;
        (c.face < 6 && u32::from(c.ligne) < cote && u32::from(c.colonne) < cote).then_some(c)
    }
}

/// Table des tuiles. Le fichier reste sur le disque : l'hôte lit la plage demandée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    premier: u32,
    niveaux: u32,
    entrees: Entrees,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Entrees {
    /// Une place par tuile possible, dans l'ordre du fichier : position et taille.
    Pleines(Vec<(u64, u32)>),
    /// Les seules tuiles présentes, triées, et les tuiles qui en ont de plus fines sous elles.
    Creuses {
        tuiles: Vec<(u64, u64, u32)>,
        dessus: HashSet<Cle>,
    },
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
        if !(1..=2).contains(&mot(4)) || [mot(8), mot(12)] != [COTE as u32, MARGE as u32] {
            return erreur(nom, "version ou forme de tuile inconnue");
        }
        let (premier, niveaux) = (mot(16), mot(20));
        let creuse = mot(4) == 2;
        let max = if creuse { NIVEAU_MAX } else { NIVEAU_PLEIN_MAX };
        if niveaux == 0 || premier.saturating_add(niveaux) > max + 1 {
            return erreur(nom, "niveaux refusés");
        }
        if creuse {
            return Self::lire_creuse(nom, fichier, longueur, premier, niveaux);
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
            entrees: Entrees::Pleines(entrees),
        })
    }

    fn lire_creuse(
        nom: &str,
        mut fichier: impl Read,
        longueur: u64,
        premier: u32,
        niveaux: u32,
    ) -> Result<Self, ErreurContenu> {
        let mut suite = [0u8; TETE_CREUSE - TETE];
        if fichier.read_exact(&mut suite).is_err() {
            return erreur(nom, "table tronquée");
        }
        let n = u32::from_le_bytes([suite[0], suite[1], suite[2], suite[3]]) as usize;
        let debut = (TETE_CREUSE + n.min(TUILES_MAX) * ENTREE_CREUSE) as u64;
        if n > TUILES_MAX || debut > longueur {
            return erreur(nom, "table plus longue que le fichier");
        }
        let mut octets = vec![0; n * ENTREE_CREUSE];
        if fichier.read_exact(&mut octets).is_err() {
            return erreur(nom, "table tronquée");
        }
        let mut tuiles = Vec::with_capacity(n);
        let mut dessus = HashSet::new();
        for e in octets.as_chunks::<ENTREE_CREUSE>().0 {
            let long = |i: usize| {
                let mut o = [0; 8];
                o.copy_from_slice(&e[i..i + 8]);
                u64::from_le_bytes(o)
            };
            let (rang, p) = (long(0), long(8));
            let t = u32::from_le_bytes([e[16], e[17], e[18], e[19]]);
            let Some(c) = Cle::depuis_rang(rang) else {
                return erreur(nom, "place de tuile refusée");
            };
            if tuiles.last().is_some_and(|d: &(u64, u64, u32)| d.0 >= rang)
                || !(premier..premier + niveaux).contains(&c.niveau.into())
            {
                return erreur(nom, "tuiles en désordre");
            }
            if t == 0 || p < debut || p.checked_add(t.into()).is_none_or(|f| f > longueur) {
                return erreur(nom, "tuile hors du fichier");
            }
            tuiles.push((rang, p, t));
            // Une mère déjà notée a déjà toutes les siennes.
            let mut m = c.mere();
            while let Some(x) = m.filter(|x| dessus.insert(*x)) {
                m = x.mere();
            }
        }
        Ok(Self {
            premier,
            niveaux,
            entrees: Entrees::Creuses { tuiles, dessus },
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
        match &self.entrees {
            Entrees::Pleines(e) => {
                let rang =
                    nombre(self.premier, n - self.premier) + (usize::from(c.face) * cote + l) * cote + k;
                e.get(rang).copied().filter(|e| e.1 > 0)
            }
            Entrees::Creuses { tuiles, .. } => tuiles
                .binary_search_by_key(&c.rang(), |t| t.0)
                .ok()
                .map(|i| (tuiles[i].1, tuiles[i].2)),
        }
    }

    /// Vrai si une tuile plus fine peut se trouver sous celle-ci.
    pub fn continue_sous(&self, c: Cle) -> bool {
        match &self.entrees {
            Entrees::Pleines(_) => c.niveau < self.dernier(),
            Entrees::Creuses { dessus, .. } => dessus.contains(&c),
        }
    }

    pub fn presentes(&self) -> usize {
        match &self.entrees {
            Entrees::Pleines(e) => e.iter().filter(|e| e.1 > 0).count(),
            Entrees::Creuses { tuiles, .. } => tuiles.len(),
        }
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
    Hauteurs(Hauteurs),
}

/// Cases par côté de tuile dans un `Resume`.
pub const CASES: usize = 16;

/// Ce qu'une tuile de hauteurs apprend sans être relue : elle se résume une fois, sur le fil qui la décode.
#[derive(Clone, Debug, PartialEq)]
pub struct Resume {
    /// Plus bas et plus haut de chaque case [m].
    pub extremes: Vec<(f32, f32)>,
    /// Plus grand écart entre la tuile et sa mère, deux fois plus large [m] : par case, puis par carrés de 2, 4, 8 et 16 cases.
    pub details: [Vec<f32>; 5],
}

/// `GRAND` par `GRAND` hauteurs : `base + pas × valeur`, en mètres. Le pas suit la finesse de la tuile, du mètre au
/// centimètre.
#[derive(Clone, Debug, PartialEq)]
pub struct Hauteurs {
    pub valeurs: Vec<i16>,
    pub base: f32,
    pub pas: f32,
    pub resume: Resume,
}

impl Hauteurs {
    /// `valeurs` : `GRAND` par `GRAND`.
    pub fn new(valeurs: Vec<i16>, base: f32, pas: f32) -> Self {
        let resume = resumer(&valeurs, base, pas);
        Self {
            valeurs,
            base,
            pas,
            resume,
        }
    }
}

fn resumer(valeurs: &[i16], base: f32, pas: f32) -> Resume {
    let cote = COTE / CASES;
    let extremes = (0..CASES * CASES)
        .map(|k| {
            let (x, y) = (k % CASES * cote + MARGE, k / CASES * cote + MARGE);
            // Un point de plus de chaque côté : la lecture entre deux points y puise.
            let (bas, haut) = (y - 1..=y + cote)
                .flat_map(|j| &valeurs[j * GRAND + x - 1..=j * GRAND + x + cote])
                .fold((i16::MAX, i16::MIN), |(a, b), &v| (a.min(v), b.max(v)));
            (base + pas * f32::from(bas), base + pas * f32::from(haut))
        })
        .collect();
    // La mère, refaite d'ici : chaque point y est la somme de quatre.
    let moitie = GRAND / 2;
    let mut mere = vec![0i32; moitie * moitie];
    for (j, ligne) in mere.chunks_exact_mut(moitie).enumerate() {
        let haut = valeurs[2 * j * GRAND..][..GRAND].as_chunks::<2>().0;
        let bas = valeurs[(2 * j + 1) * GRAND..][..GRAND].as_chunks::<2>().0;
        for ((m, a), b) in ligne.iter_mut().zip(haut).zip(bas) {
            *m = a.iter().chain(b).map(|&v| i32::from(v)).sum();
        }
    }
    let mut par_case = vec![0i32; CASES * CASES];
    for y in 0..COTE {
        let v = &valeurs[(y + MARGE) * GRAND + MARGE..][..COTE];
        // Un point tombe au quart entre deux points de la mère : il prend neuf seizièmes du plus proche, trois et trois, et un.
        let m = (y + MARGE) / 2;
        let autre = if (y + MARGE).is_multiple_of(2) {
            m - 1
        } else {
            m + 1
        };
        let (pres, loin) = (&mere[m * moitie..][..moitie], &mere[autre * moitie..][..moitie]);
        for (case, bout) in par_case[y / cote * CASES..][..CASES]
            .iter_mut()
            .zip((0..COTE).step_by(cote))
        {
            for (x, &ici) in v.iter().enumerate().skip(bout).take(cote) {
                let n = (x + MARGE) / 2;
                let o = if (x + MARGE).is_multiple_of(2) {
                    n - 1
                } else {
                    n + 1
                };
                let relu = 9 * pres[n] + 3 * (pres[o] + loin[n]) + loin[o];
                *case = (*case).max((64 * i32::from(ici) - relu).abs());
            }
        }
    }
    let mut details = [const { Vec::new() }; 5];
    details[0] = par_case.iter().map(|&e| e as f32 / 64.0 * pas).collect();
    for k in 1..details.len() {
        let c = CASES >> k;
        details[k] = (0..c * c)
            .map(|i| {
                let (x, y) = (2 * (i % c), 2 * (i / c));
                let d = &details[k - 1];
                d[y * 2 * c + x]
                    .max(d[y * 2 * c + x + 1])
                    .max(d[(y + 1) * 2 * c + x])
                    .max(d[(y + 1) * 2 * c + x + 1])
            })
            .collect();
    }
    Resume { extremes, details }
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

/// Trois écritures : au pas de deux mètres, différences sur la ligne ; après un octet 2, au pas d'un mètre, différences
/// avec la gauche et le dessus ; après un octet 3, la même avec sa base et son pas. Un flux zlib ne commence jamais ainsi.
fn hauteurs(nom: &str, octets: &[u8]) -> Result<Hauteurs, ErreurContenu> {
    const N: usize = GRAND * GRAND;
    let (fines, base, pas, octets) = match octets {
        [2, suite @ ..] => (true, 0.0, 1.0, suite),
        [3, a, b, c, d, e, f, g, h, suite @ ..] => (
            true,
            f32::from_le_bytes([*a, *b, *c, *d]),
            f32::from_le_bytes([*e, *f, *g, *h]),
            suite,
        ),
        _ => (false, 0.0, 1.0, octets),
    };
    if !(base.abs() < 1e5 && pas > 0.0 && pas < 100.0) {
        return erreur(nom, "échelle de hauteurs refusée");
    }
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
    Ok(Hauteurs::new(m, base, pas))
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
        assert!(motif(9, 1).contains("table plus longue"));
        assert!(motif(9, 2).contains("niveaux refusés") && motif(10, 1).contains("niveaux refusés"));
    }

    /// Un lieu fin : quelques tuiles jusqu'au dernier niveau, sans place pour les absentes.
    fn lieu(cles: &[Cle]) -> Vec<u8> {
        let mut o = b"KTUI".to_vec();
        for m in [2, 512, 8, 7, 10, cles.len() as u32, 0] {
            o.extend(m.to_le_bytes());
        }
        let debut = (TETE_CREUSE + cles.len() * ENTREE_CREUSE) as u64;
        for (i, c) in cles.iter().enumerate() {
            o.extend(c.rang().to_le_bytes());
            o.extend((debut + 2 * i as u64).to_le_bytes());
            o.extend(2u32.to_le_bytes());
            o.extend([0; 4]);
        }
        o.resize(o.len() + 2 * cles.len(), 7);
        o
    }
    fn fine(niveau: u8, ligne: u16, colonne: u16) -> Cle {
        Cle {
            niveau,
            face: 4,
            ligne,
            colonne,
        }
    }

    #[test]
    fn un_lieu_fin_ne_range_que_ses_tuiles() {
        let bout = fine(16, 40_001, 65_535);
        let mut cles: Vec<_> = std::iter::successors(Some(bout), |c| c.mere())
            .take_while(|c| c.niveau >= 7)
            .filter(|c| c.niveau != 9)
            .collect();
        cles.reverse();
        let o = lieu(&cles);
        let t = lire(&o).unwrap();
        assert_eq!((t.premier(), t.dernier(), t.presentes()), (7, 16, 9));
        for (i, c) in cles.iter().enumerate() {
            assert_eq!(t.place(*c), Some((32 + 24 * 9 + 2 * i as u64, 2)), "{c:?}");
        }
        assert_eq!(t.place(fine(16, 40_000, 65_535)), None);
        // On descend par-dessus un niveau absent, jamais là où il n'y a rien.
        let neuf = cles[1].mere().map(|_| fine(9, 40_001 >> 7, 511)).unwrap();
        assert!(t.place(neuf).is_none() && t.continue_sous(neuf));
        assert!(t.continue_sous(fine(0, 0, 0)) && !t.continue_sous(bout) && !t.continue_sous(fine(7, 0, 0)));
    }

    #[test]
    fn lieux_fautifs_refuses() {
        let (a, b) = (fine(8, 1, 2), fine(8, 1, 3));
        assert!(lire(&lieu(&[a, b])).is_ok());
        assert!(lire(&lieu(&[])).is_ok_and(|t| t.presentes() == 0));
        for cles in [[b, a], [a, a], [a, fine(8, 256, 0)], [fine(6, 0, 0), a]] {
            assert!(lire(&lieu(&cles)).is_err(), "{cles:?}");
        }
        let bon = lieu(&[a, b]);
        let faute = |i: usize, v: &[u8]| {
            let mut o = bon.clone();
            o[i..i + v.len()].copy_from_slice(v);
            assert!(lire(&o).is_err(), "{i} {v:?}");
        };
        faute(24, &u32::MAX.to_le_bytes());
        faute(24, &[90]);
        faute(TETE_CREUSE + 8, &[0]);
        faute(TETE_CREUSE + 16, &[0]);
        faute(TETE_CREUSE + 16, &u32::MAX.to_le_bytes());
        for n in [25, TETE_CREUSE, TETE_CREUSE + 30] {
            assert!(lire(&bon[..n]).is_err(), "{n}");
        }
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
        faute(4, &[3]);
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
            Tuile::Hauteurs(Hauteurs::new(voulu.clone(), 0.0, 1.0))
        );
        // La même avec sa base et son pas.
        let mut fin = vec![3];
        fin.extend(1234.5f32.to_le_bytes());
        fin.extend(0.02f32.to_le_bytes());
        fin.extend(&o[1..]);
        assert_eq!(
            decoder("x", Nature::Hauteurs, &fin).unwrap(),
            Tuile::Hauteurs(Hauteurs::new(voulu, 1234.5, 0.02))
        );
        for pas in [0.0f32, -1.0, f32::NAN, f32::INFINITY] {
            fin[5..9].copy_from_slice(&pas.to_le_bytes());
            assert!(decoder("x", Nature::Hauteurs, &fin).is_err(), "{pas}");
        }
        assert!(decoder("x", Nature::Hauteurs, &[2]).is_err());
    }

    /// Une pente régulière n'apprend rien de plus que sa mère. Une dent d'un point s'y voit, dans sa case et ses carrés.
    #[test]
    fn detail_d_une_tuile() {
        let mut v: Vec<i16> = (0..GRAND * GRAND)
            .map(|i| (4 * (i % GRAND) + 8 * (i / GRAND)) as i16)
            .collect();
        let uni = Hauteurs::new(v.clone(), 0.0, 0.5).resume;
        assert!(
            uni.details.iter().flatten().all(|&d| d == 0.0),
            "{:?}",
            uni.details[4]
        );
        v[(MARGE + 40) * GRAND + MARGE + 100] += 64;
        let dent = Hauteurs::new(v, 0.0, 0.5).resume.details;
        // Neuf soixante-quatrièmes de la dent passent dans la mère, puis reviennent.
        assert_eq!(dent[0][CASES + 3], 32.0 * (1.0 - 9.0 / 64.0));
        assert!(
            dent[0]
                .iter()
                .enumerate()
                .all(|(i, &d)| i == CASES + 3 || d == 0.0)
        );
        assert_eq!([dent[1][1], dent[1][2], dent[4][0]], [27.5, 0.0, 27.5]);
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
        let h = h.valeurs;
        assert_eq!((h[0], h[1], h[GRAND - 1], h[GRAND]), (6, -4, -4, 0));
        for faux in [&plans[1..], &[&plans[..], &[0]].concat()] {
            assert!(decoder("x", Nature::Hauteurs, &compresser(faux)).is_err());
        }
        assert!(decoder("x", Nature::Hauteurs, b"rien").is_err());
        assert!(decoder("x", Nature::Grandeur, b"rien").is_err());
    }
}
