//! Catalogue d'étoiles : directions ICRF à l'époque J2000, mouvement propre, magnitude visuelle et couleur.
//!
//! Format `KETO` 1, petit-boutiste : « KETO », u32 version, u32 nombre, puis par étoile, de la plus brillante à la
//! plus faible : i32 ascension droite et déclinaison [mas], i32 mouvements propres [0,1 mas/an, l'ascension droite
//! multipliée par cos δ], i16 magnitude V [millièmes], i16 indice B − V [millièmes].

use kerr_mesures::math::{PI, cos, sin};
use kerr_mesures::repere::Vec3;

use crate::{ErreurContenu, erreur};

const TAILLE: usize = 20;
const MAS: f64 = PI / 648_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Etoile {
    pub direction: Vec3,
    /// Déplacement par année julienne, perpendiculaire à la direction [rad/an].
    pub mouvement: Vec3,
    pub magnitude: f64,
    pub couleur: f64,
}

impl Etoile {
    /// Direction après `annees` depuis J2000. La parallaxe et la vitesse radiale sont négligées.
    pub fn a(&self, annees: f64) -> Vec3 {
        let v = self.direction + self.mouvement * annees;
        v.unitaire().unwrap_or(self.direction)
    }
}

pub fn lire(nom: &str, octets: &[u8]) -> Result<Vec<Etoile>, ErreurContenu> {
    let Some((tete, corps)) = octets.split_first_chunk::<12>() else {
        return erreur(nom, "en-tête illisible");
    };
    let mot = |i: usize| u32::from_le_bytes([tete[i], tete[i + 1], tete[i + 2], tete[i + 3]]);
    if &tete[..4] != b"KETO" || mot(4) != 1 {
        return erreur(nom, "ce n'est pas un catalogue d'étoiles");
    }
    if corps.len() != mot(8) as usize * TAILLE {
        return erreur(nom, "catalogue tronqué ou trop long");
    }
    let mut avant = i16::MIN;
    corps
        .as_chunks::<TAILLE>()
        .0
        .iter()
        .map(|c| {
            let i32 = |i: usize| f64::from(i32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]));
            let i16 = |i: usize| i16::from_le_bytes([c[i], c[i + 1]]);
            let (ad, dec) = (i32(0) * MAS, i32(4) * MAS);
            if dec.abs() > PI / 2.0 || i16(16) < avant {
                return erreur(nom, "étoile hors du ciel, ou catalogue non trié");
            }
            avant = i16(16);
            let (sa, ca, sd, cd) = (sin(ad), cos(ad), sin(dec), cos(dec));
            let est = Vec3::new(-sa, ca, 0.0);
            let nord = Vec3::new(-sd * ca, -sd * sa, cd);
            Ok(Etoile {
                direction: Vec3::new(cd * ca, cd * sa, sd),
                mouvement: est * (i32(8) * MAS / 10.0) + nord * (i32(12) * MAS / 10.0),
                magnitude: f64::from(i16(16)) / 1000.0,
                couleur: f64::from(i16(18)) / 1000.0,
            })
        })
        .collect()
}
