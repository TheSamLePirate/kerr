use kerr_mesures::releve::Puits;
use kerr_mesures::temps::{Duree, Instant, Simulation, Tt};

/// Vitesse du temps, en millièmes du temps réel : entière, pour que les cumuls restent exacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Regime(u32);

impl Regime {
    pub const REEL: Self = Self(1000);
    pub const MAX: Self = Self(1_000_000_000);

    pub const fn milliemes(m: u32) -> Option<Self> {
        if m > 0 && m <= Self::MAX.0 {
            Some(Self(m))
        } else {
            None
        }
    }
    /// `None` si le facteur ne tombe pas sur un millième : il n'est pas arrondi en silence.
    pub fn depuis_facteur(x: f64) -> Option<Self> {
        let m = (x * 1000.0).round();
        ((1.0..=f64::from(Self::MAX.0)).contains(&m) && (m / 1000.0 - x).abs() <= 1e-9 * x)
            .then_some(Self(m as u32))
    }
    pub const fn en_milliemes(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Horloge {
    /// Date du scénario à l'ouverture (instant accepté 0).
    pub epoque: Instant<Tt>,
    pub accepte: Instant<Simulation>,
    pub pause: bool,
    pub gel: bool,
    pub regime: Regime,
}

impl Horloge {
    pub fn date(&self) -> Instant<Tt> {
        self.epoque + self.accepte.depuis_origine()
    }
    pub fn decrire(&self, p: &mut dyn Puits) {
        p.entier("horloge.epoque", self.epoque.depuis_origine().en_flicks());
        p.entier("horloge.accepte", self.accepte.depuis_origine().en_flicks());
        p.booleen("horloge.pause", self.pause);
        p.booleen("horloge.gel", self.gel);
        p.entier("horloge.regime", self.regime.0.into());
    }
}

/// Pourquoi l'avance s'est arrêtée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arret {
    /// Toute la durée due est acceptée, au pas de grille près.
    Termine,
    Pause,
    Gel,
    /// Plafond de sous-pas atteint : la durée non simulée figure dans `abandonnee`.
    Plafond,
    /// Durée négative.
    DureeInvalide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompteRendu {
    /// Durée simulée due à cet appel, reliquat précédent compris.
    pub demandee: Duree,
    pub acceptee: Duree,
    /// Durée que la machine n'a pas pu simuler. Elle n'est jamais rattrapée par un saut.
    pub abandonnee: Duree,
    pub sous_pas: u32,
    pub regime: Regime,
    pub arret: Arret,
}
