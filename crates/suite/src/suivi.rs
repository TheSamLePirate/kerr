//! Où retrouver, dans une autre image, le point du monde que montre celle-ci.
//!
//! Exact : la distance vient du moteur, la caméra et les corps de la note. Rien n'est estimé d'après les couleurs.

use kerr_mesures::math::tan;
use kerr_mesures::repere::{Matrice3, Vec3};

use crate::note::Note;

/// Rayon d'un point de l'image, dans les axes de la caméra : droite, haut, arrière.
#[derive(Clone, Copy, Debug)]
pub struct Optique {
    pub centre: (f64, f64),
    /// Distance focale [points].
    pub focale: f64,
}

impl Optique {
    pub fn new(champ: f64, (l, h): (usize, usize)) -> Self {
        let (l, h) = (l as f64, h as f64);
        Self {
            centre: (l * 0.5, h * 0.5),
            focale: h * 0.5 / tan(champ * 0.5),
        }
    }
    /// Non unitaire. `x` et `y` : le milieu du premier point est à 0,5.
    pub fn rayon(&self, x: f64, y: f64) -> Vec3 {
        Vec3::new(
            (x - self.centre.0) / self.focale,
            (self.centre.1 - y) / self.focale,
            -1.0,
        )
    }
    /// Place dans l'image, et distance le long du rayon. `None` : derrière.
    pub fn projeter(&self, v: Vec3) -> Option<(f64, f64, f64)> {
        (v.z < 0.0).then(|| {
            let k = self.focale / -v.z;
            (self.centre.0 + v.x * k, self.centre.1 - v.y * k, v.norme())
        })
    }
}

/// Des axes de la caméra d'une image à ceux d'une autre, pour les points d'un même corps ou pour le ciel.
#[derive(Clone, Copy, Debug)]
pub struct Suivi {
    de: Optique,
    vers: Optique,
    tourne: Matrice3,
    /// Déplacement [m]. Nul pour le ciel, à l'infini.
    avance: Option<Vec3>,
}

impl Suivi {
    /// `corps` : rang compté depuis un, zéro pour le ciel. `None` : l'une des deux images n'a pas ce corps.
    pub fn new(de: &Note, vers: &Note, taille: (usize, usize), corps: usize) -> Option<Self> {
        let (a, b) = (de.axes, vers.axes);
        let (tourne, avance) = if corps == 0 {
            (b.apres(&a.transposee()), None)
        } else {
            let (c, d) = (de.corps.get(corps - 1)?, vers.corps.get(corps - 1)?);
            // Des axes inertiels de la première image à ceux de la seconde, solidaires du corps.
            let entre = d.axes.transposee().apres(&c.axes);
            (
                b.apres(&entre).apres(&a.transposee()),
                Some(b.appliquer(d.vers - entre.appliquer(c.vers))),
            )
        };
        Some(Self {
            de: Optique::new(de.champ, taille),
            vers: Optique::new(vers.champ, taille),
            tourne,
            avance,
        })
    }

    /// Place et distance dans l'autre image du point vu en `x`, `y` à cette distance [m].
    pub fn place(&self, x: f64, y: f64, distance: f64) -> Option<(f64, f64, f64)> {
        let r = self.de.rayon(x, y);
        let v = match self.avance {
            None => self.tourne.appliquer(r),
            Some(a) => self.tourne.appliquer(r * (distance / r.norme())) + a,
        };
        self.vers.projeter(v)
    }
}
