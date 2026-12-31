//! Les corps d'une scène : qui ils sont, leur forme, leur rotation, et l'éphéméride qui les place.

use kerr_mesures::identite::Nom;

use crate::ephemeride::{Corps, Ephemeride, ErreurEphemeride};
use crate::figure::Figure;
use crate::orientation::Rotation;

#[derive(Clone, Debug, PartialEq)]
pub struct Astre {
    pub nom: Nom,
    pub corps: Corps,
    pub figure: Figure,
    pub rotation: Rotation,
    /// Marge gardée au-dessus du plus grand rayon : au-delà du relief et de l'air, et pas plus bas que ce que les données
    /// supportent [m].
    pub altitude_min: f64,
}

/// Immuable et partagé : changer de scène en construit un autre.
#[derive(Clone, Debug)]
pub struct Systeme {
    ephemeride: Ephemeride,
    astres: Vec<Astre>,
}

impl Systeme {
    /// Refuse un corps que l'éphéméride ne connaît pas : la faute se voit au chargement, pas à l'image.
    pub fn new(ephemeride: Ephemeride, astres: Vec<Astre>) -> Result<Self, ErreurEphemeride> {
        for a in &astres {
            ephemeride.etat(a.corps, ephemeride.couverture().0)?;
        }
        Ok(Self { ephemeride, astres })
    }
    pub fn ephemeride(&self) -> &Ephemeride {
        &self.ephemeride
    }
    pub fn astres(&self) -> &[Astre] {
        &self.astres
    }
    pub fn rang(&self, nom: &Nom) -> Option<usize> {
        self.astres.iter().position(|a| a.nom == *nom)
    }
}
