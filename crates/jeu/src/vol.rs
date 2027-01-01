//! Où est la caméra au-dessus du corps le plus proche, vers où elle regarde, et comment elle va. Une seule mesure par image, pour le cadran,
//! pour le son et pour tout ce qui voudra la lire.

use kerr_contenu::scene::Apparence;
use kerr_mesures::math::{asin, atan2, exp, hypot};
use kerr_mesures::repere::{Position, Vec3};
use kerr_monde::figure::Tangent;
use kerr_vue::cliche::Cliche;

use crate::partie::Partie;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vol {
    /// Rang du corps le plus proche.
    pub corps: usize,
    /// Densité de son air, 1 au niveau de la mer. Zéro dans le vide.
    pub air: f64,
    /// Latitude géodésique, celle des cartes, et longitude vers l'est [degrés].
    pub latitude: f64,
    pub longitude: f64,
    /// Au-dessus de l'ellipsoïde [m].
    pub altitude: f64,
    /// Au-dessus du sol dessiné [m], s'il est connu.
    pub hauteur: Option<f64>,
    /// Direction du regard depuis le nord, vers l'est, de 0 à 360 [degrés].
    pub cap: f64,
    /// Regard au-dessus de l'horizon [degrés].
    pub assiette: f64,
    place: Vec3,
    ici: Tangent,
}

impl Partie {
    /// Rien si aucun corps n'est assez régulier pour qu'on sache où l'on est : trop près de son centre, par exemple.
    pub fn vol(&self, c: &Cliche) -> Option<Vol> {
        let (i, vu) = c.corps.iter().enumerate().min_by(|a, b| {
            let haut = |v: &kerr_vue::cliche::CorpsVu| v.vers.norme() - v.rayons.0;
            haut(a.1).total_cmp(&haut(b.1))
        })?;
        let figure = self.systeme().astres()[i].figure;
        let place = vu.axes.appliquer(-vu.vers);
        let g = figure.depuis_corps_fixe(Position::new(place)).ok()?;
        let ici = figure.tangent(g);
        // Une direction dans les axes de l'image, lue sur la boussole d'ici.
        let local = |d: Vec3| {
            let d = vu.axes.appliquer(d);
            ici.vers_local(Position::new(place + d)).v
        };
        let (regard, haut) = (local(-c.axes.0[2]), local(c.axes.0[1]));
        let a_plat = hypot(regard.x, regard.y);
        // Droit vers le sol, c'est le haut de l'image qui dit le cap ; droit vers le ciel, son contraire.
        let cap = if a_plat > 0.17 {
            regard
        } else {
            haut * if regard.z > 0.0 { -1.0 } else { 1.0 }
        };
        let altitude = g.hauteur.0.0;
        let air = match &self.scene().corps[i].apparence {
            Apparence::Tellurique { atmosphere: a, .. } if altitude <= a.sommet => {
                exp(-altitude.max(0.0) / a.hauteur_molecules)
            }
            _ => 0.0,
        };
        Some(Vol {
            corps: i,
            air,
            latitude: g.latitude.0.to_degrees(),
            longitude: g.longitude.0.to_degrees(),
            altitude,
            hauteur: self.hauteur().filter(|_| self.rang_ancre() == i),
            cap: atan2(cap.x, cap.y).to_degrees().rem_euclid(360.0),
            assiette: asin(regard.z.clamp(-1.0, 1.0)).to_degrees(),
            place,
            ici,
        })
    }
}

/// La vitesse se lit entre deux images.
#[derive(Clone, Copy, Debug, Default)]
pub struct Allure {
    avant: Option<(usize, Vec3)>,
    /// Vers l'est, le nord et le haut, par rapport au sol [m/s].
    pub vitesse: Vec3,
    /// La même, assez lente pour se lire.
    pub lue: Vec3,
}

/// Temps que met la vitesse affichée pour rejoindre la vraie aux deux tiers [s].
const LECTURE: f64 = 0.25;

impl Allure {
    /// `saut` : la caméra vient d'être posée ailleurs, ce n'est pas un mouvement.
    pub fn suivre(&mut self, v: Option<&Vol>, dt: f64, saut: bool) {
        let avant = std::mem::replace(&mut self.avant, v.map(|v| (v.corps, v.place)));
        let (Some(v), Some((corps, a))) = (v, avant) else {
            (self.vitesse, self.lue) = Default::default();
            return;
        };
        if saut || corps != v.corps {
            (self.vitesse, self.lue) = Default::default();
        } else if dt > 1e-4 {
            self.vitesse = v.ici.vers_local(Position::new(a)).v * (-1.0 / dt);
            let part = 1.0 - exp(-dt / LECTURE);
            self.lue = self.lue + (self.vitesse - self.lue) * part;
        }
    }
}
