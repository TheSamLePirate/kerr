//! Longueurs et hauteurs. Une hauteur porte toujours sa référence : deux références ne s'additionnent pas.

use core::ops::{Add, Neg, Sub};

macro_rules! grandeur {
    ($(#[$doc:meta])* $nom:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
        pub struct $nom(pub f64);
        impl Add for $nom { type Output = Self; fn add(self, o: Self) -> Self { Self(self.0 + o.0) } }
        impl Sub for $nom { type Output = Self; fn sub(self, o: Self) -> Self { Self(self.0 - o.0) } }
        impl Neg for $nom { type Output = Self; fn neg(self) -> Self { Self(-self.0) } }
    };
}

grandeur!(
    /// Longueur en mètres.
    Metres
);

/// Hauteur au-dessus de l'ellipsoïde, le long de sa normale [m].
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
pub struct HauteurEllipsoidale(pub Metres);

/// Altitude au-dessus du géoïde (« niveau moyen de la mer ») [m].
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
pub struct AltitudeOrthometrique(pub Metres);

/// Ondulation du géoïde : hauteur du géoïde au-dessus de l'ellipsoïde en un lieu [m].
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
pub struct OndulationGeoide(pub Metres);

impl HauteurEllipsoidale {
    pub fn vers_orthometrique(self, ondulation: OndulationGeoide) -> AltitudeOrthometrique {
        AltitudeOrthometrique(self.0 - ondulation.0)
    }
}

impl AltitudeOrthometrique {
    pub fn vers_ellipsoidale(self, ondulation: OndulationGeoide) -> HauteurEllipsoidale {
        HauteurEllipsoidale(self.0 + ondulation.0)
    }
}
