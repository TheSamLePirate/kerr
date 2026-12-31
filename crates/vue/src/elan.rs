//! Déplacement tenu : une touche enfoncée fait avancer la caméra tant qu'elle reste enfoncée.
//!
//! Une seule loi de l'orbite au sol : la vitesse vaut une part de la hauteur par seconde. Debout, c'est le pas d'un marcheur ;
//! à mille kilomètres, on traverse un continent en quelques secondes. « Avancer » va où l'on regarde.

use kerr_mesures::math::{atan2, cos, exp, sin};
use kerr_mesures::repere::Vec3;

/// Ce que le joueur tient enfoncé. Chaque axe va de −1 à 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Elan {
    /// Vers l'avant du regard, vers la droite, vers le haut.
    pub deplacement: [f64; 3],
    /// Regard vers la droite, puis vers le haut.
    pub rotation: [f64; 2],
    pub vite: bool,
}

/// Part de la hauteur parcourue en une seconde.
pub const ALLURE: f64 = 0.5;
/// Ajout à la hauteur [m] : debout, 1,45 m/s.
pub const PAS: f64 = 1.2;
/// Ce que fait la touche Maj au déplacement, puis à la rotation.
pub const VITE: f64 = 4.0;
const ROTATION_VITE: f64 = 2.0;
/// Hauteurs d'image par seconde, pour une rotation tenue.
const ROTATION: f64 = 0.8;
/// Mise en mouvement et arrêt [s].
const INERTIE: f64 = 0.12;
/// Sous cette allure, on est arrêté.
const ARRET: f64 = 1e-3;

/// Allure atteinte, qui rejoint celle que demandent les touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Allure([f64; 5]);

impl Elan {
    fn voulue(&self) -> [f64; 5] {
        let borne = |v: f64| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 };
        let d = self.deplacement.map(borne);
        let r = self.rotation.map(borne);
        // Deux touches ensemble ne vont pas plus vite qu'une.
        let n = Vec3::new(d[0], d[1], d[2]).norme().max(1.0);
        let (kd, kr) = if self.vite {
            (VITE, ROTATION_VITE)
        } else {
            (1.0, 1.0)
        };
        let (kd, kr) = (kd / n, kr * ROTATION);
        [d[0] * kd, d[1] * kd, d[2] * kd, r[0] * kr, r[1] * kr]
    }
}

impl Allure {
    /// Avance de `dt` et rend le chemin fait : déplacement, en parts de hauteur, puis rotation, en hauteurs d'image. Le chemin
    /// est exact : il ne dépend pas de la cadence.
    pub(crate) fn avancer(&mut self, e: &Elan, dt: f64) -> ([f64; 3], [f64; 2]) {
        let k = exp(-dt / INERTIE);
        let mut chemin = [0.0; 5];
        for ((v, but), c) in self.0.iter_mut().zip(e.voulue()).zip(&mut chemin) {
            let ecart = *v - but;
            *c = but * dt + ecart * INERTIE * (1.0 - k);
            *v = but + ecart * k;
            if but == 0.0 && v.abs() < ARRET {
                *v = 0.0;
            }
        }
        let [a, b, c, d, e] = chemin;
        ([a * ALLURE, b * ALLURE, c * ALLURE], [d, e])
    }
    pub(crate) fn nulle(&self) -> bool {
        self.0 == [0.0; 5]
    }
    pub(crate) fn immobile(&self) -> bool {
        self.0[..3] == [0.0; 3]
    }
}

/// Plus petite hauteur, prise en douceur : la vitesse ne saute pas quand un autre corps devient le plus proche.
pub(crate) fn hauteur_douce(h: impl Iterator<Item = f64> + Clone) -> f64 {
    let m = h.clone().fold(f64::INFINITY, f64::min);
    if !(m > 0.0 && m.is_finite()) {
        return m.max(0.0);
    }
    let somme: f64 = h
        .map(|h| {
            let x = m / h;
            x * x * x * x
        })
        .sum();
    m / kerr_mesures::math::racine(kerr_mesures::math::racine(somme))
}

/// Rotation de `v` autour de l'axe unitaire `n`.
pub(crate) fn tourner(v: Vec3, n: Vec3, angle: f64) -> Vec3 {
    let (c, s) = (cos(angle), sin(angle));
    v * c + n.vectoriel(v) * s + n * (n.scalaire(v) * (1.0 - c))
}

/// Est et nord du lieu dont la verticale est `p`, en axes du corps.
pub(crate) fn est_nord(p: Vec3) -> (Vec3, Vec3) {
    let est = Vec3::new(-p.y, p.x, 0.0)
        .unitaire()
        .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    (est, p.vectoriel(est))
}

/// Cap, écart vers la droite et écart vers le haut d'une image de droite `d`, de haut `h` et d'avant `a`, au lieu de
/// verticale `p`. Inverse de ce que fait [`crate::point::Point::camera`] quand elle regarde son corps.
pub(crate) fn orientation(p: Vec3, [d, h, a]: [Vec3; 3]) -> (f64, f64, f64) {
    let droite = kerr_mesures::math::asin(d.scalaire(p).clamp(-1.0, 1.0));
    let haut = atan2(h.scalaire(p), -a.scalaire(p));
    let (est, nord) = est_nord(p);
    let vers = h * cos(haut) + a * sin(haut);
    (atan2(vers.scalaire(est), vers.scalaire(nord)), droite, haut)
}
