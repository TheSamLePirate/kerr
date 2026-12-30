use crate::math::{PI, TAU};

/// Angle en radians. Les degrés ne servent qu'aux bornes du système.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
pub struct Radians(pub f64);

impl Radians {
    pub fn depuis_degres(degres: f64) -> Self {
        Self(degres * (PI / 180.0))
    }

    pub fn en_degres(self) -> f64 {
        self.0 * (180.0 / PI)
    }

    /// Ramène l'angle dans [-π, π[.
    pub fn centre(self) -> Self {
        let r = (self.0 + PI).rem_euclid(TAU) - PI;
        // L'arrondi peut rendre exactement π au bord du domaine : le même angle que -π.
        Self(if r < PI { r } else { -PI })
    }
}
