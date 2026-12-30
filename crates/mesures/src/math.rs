//! Fonctions mathématiques de l'état accepté.
//!
//! `f64::sin` et ses voisines appellent la bibliothèque du système, dont les derniers bits diffèrent entre
//! macOS et Windows. Tout calcul qui entre dans l'état accepté passe par ces versions en Rust pur.

pub use core::f64::consts::{FRAC_PI_2, PI, TAU};
pub use libm::{acos, asin, atan2, cbrt, cos, cosh, exp, hypot, log as ln, sin, sinh, tan};

/// Racine carrée : exacte au dernier bit selon IEEE 754, donc identique partout.
#[inline]
pub fn racine(x: f64) -> f64 {
    x.sqrt()
}
