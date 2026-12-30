//! Unités acceptées aux bornes du système (commandes, contenus). L'intérieur travaille en unités SI.

/// Vitesse de la lumière dans le vide [m/s], exacte par définition du mètre.
pub const VITESSE_LUMIERE: f64 = 299_792_458.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Dimension {
    SansDimension,
    Longueur,
    Vitesse,
    Angle,
    Duree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Unite {
    SansUnite,
    Metre,
    Kilometre,
    Pied,
    MilleMarin,
    MetreParSeconde,
    KilometreParHeure,
    Noeud,
    Radian,
    Degre,
    Seconde,
    Minute,
    Heure,
}

/// Symboles stables, écrits dans les sauvegardes.
const SYMBOLES: [(Unite, &str); 13] = [
    (Unite::SansUnite, "1"),
    (Unite::Metre, "m"),
    (Unite::Kilometre, "km"),
    (Unite::Pied, "ft"),
    (Unite::MilleMarin, "nmi"),
    (Unite::MetreParSeconde, "m/s"),
    (Unite::KilometreParHeure, "km/h"),
    (Unite::Noeud, "kn"),
    (Unite::Radian, "rad"),
    (Unite::Degre, "deg"),
    (Unite::Seconde, "s"),
    (Unite::Minute, "min"),
    (Unite::Heure, "h"),
];

impl Unite {
    pub fn symbole(self) -> &'static str {
        SYMBOLES[self as usize].1
    }
    pub fn depuis_symbole(texte: &str) -> Option<Self> {
        SYMBOLES.iter().find(|s| s.1 == texte).map(|s| s.0)
    }

    pub const fn dimension(self) -> Dimension {
        match self {
            Self::SansUnite => Dimension::SansDimension,
            Self::Metre | Self::Kilometre | Self::Pied | Self::MilleMarin => Dimension::Longueur,
            Self::MetreParSeconde | Self::KilometreParHeure | Self::Noeud => Dimension::Vitesse,
            Self::Radian | Self::Degre => Dimension::Angle,
            Self::Seconde | Self::Minute | Self::Heure => Dimension::Duree,
        }
    }

    /// Valeur SI d'une unité. Les définitions sont exactes (pied international, mille marin de 1 852 m).
    pub const fn facteur_si(self) -> f64 {
        match self {
            Self::SansUnite | Self::Metre | Self::MetreParSeconde | Self::Radian | Self::Seconde => 1.0,
            Self::Kilometre => 1000.0,
            Self::Pied => 0.3048,
            Self::MilleMarin => 1852.0,
            Self::KilometreParHeure => 1.0 / 3.6,
            Self::Noeud => 1852.0 / 3600.0,
            Self::Degre => core::f64::consts::PI / 180.0,
            Self::Minute => 60.0,
            Self::Heure => 3600.0,
        }
    }

    pub fn vers_si(self, valeur: f64) -> f64 {
        valeur * self.facteur_si()
    }
}
