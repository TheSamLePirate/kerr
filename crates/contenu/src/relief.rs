//! Carte des hauteurs : grille équirectangulaire en mètres entiers, `ELV1` compressé en gzip.
//!
//! En-tête : u32 « ELV1 », largeur, hauteur, 0. Puis les i16 ligne par ligne, chaque valeur en différence de la
//! précédente, en deux plans : tous les octets bas, puis tous les octets hauts.

use std::io::Read;

use crate::{ErreurContenu, erreur};

const MAGIE: u32 = 0x3156_4c45;
const COTE_MAX: usize = 32_768;

/// Colonne 0 : longitude −180°. Ligne 0 : pôle nord. Valeurs au centre des cases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relief {
    pub largeur: usize,
    pub hauteur: usize,
    /// Mètres au-dessus de la surface de référence du corps.
    pub metres: Vec<i16>,
}

impl Relief {
    /// Moitié de la taille, chaque case étant la moyenne de quatre. Un côté d'une case reste tel quel.
    pub fn reduire(&self) -> Self {
        let (l, h) = ((self.largeur / 2).max(1), (self.hauteur / 2).max(1));
        let (dx, dy) = (self.largeur.min(2) - 1, self.hauteur.min(2) - 1);
        let mut metres = Vec::with_capacity(l * h);
        for y in 0..h {
            let ligne = |k: usize| &self.metres[(2 * y * dy + k) * self.largeur..][..self.largeur];
            let (a, b) = (ligne(0), ligne(dy));
            for x in 0..l {
                let (g, d) = (2 * x * dx, 2 * x * dx + dx);
                let s: i32 = [a[g], a[d], b[g], b[d]].iter().map(|&m| i32::from(m)).sum();
                metres.push((s + 2).div_euclid(4) as i16);
            }
        }
        Self {
            largeur: l,
            hauteur: h,
            metres,
        }
    }

    /// Hauteurs extrêmes [m].
    pub fn bornes(&self) -> (i16, i16) {
        self.metres
            .iter()
            .fold((i16::MAX, i16::MIN), |(a, b), &m| (a.min(m), b.max(m)))
    }
}

pub fn lire(nom: &str, octets: &[u8]) -> Result<Relief, ErreurContenu> {
    let mut g = flate2::read::GzDecoder::new(octets);
    let mut tete = [0u8; 16];
    if g.read_exact(&mut tete).is_err() {
        return erreur(nom, "en-tête illisible");
    }
    let mot = |i: usize| u32::from_le_bytes([tete[i], tete[i + 1], tete[i + 2], tete[i + 3]]);
    let (largeur, hauteur) = (mot(4) as usize, mot(8) as usize);
    if mot(0) != MAGIE || mot(12) != 0 {
        return erreur(nom, "ce n'est pas un relief");
    }
    if !(2..=COTE_MAX).contains(&largeur) || !(2..=COTE_MAX).contains(&hauteur) {
        return erreur(nom, "dimensions refusées");
    }
    let n = largeur * hauteur;
    let mut plans = Vec::new();
    // Un octet de plus que prévu suffit à voir une grille trop longue, sans tout décompresser.
    if g.take(2 * n as u64 + 1).read_to_end(&mut plans).is_err() || plans.len() != 2 * n {
        return erreur(nom, "grille tronquée ou trop longue");
    }
    let (bas, hauts) = plans.split_at(n);
    let mut metres = Vec::with_capacity(n);
    for (b, h) in bas.chunks_exact(largeur).zip(hauts.chunks_exact(largeur)) {
        let mut v = 0i16;
        metres.extend(b.iter().zip(h).map(|(&b, &h)| {
            v = v.wrapping_add(i16::from_le_bytes([b, h]));
            v
        }));
    }
    Ok(Relief {
        largeur,
        hauteur,
        metres,
    })
}
