//! Défauts fabriqués, d'amplitude connue : un détecteur qui ne les voit pas ne prouve rien.

use kerr_mesures::repere::Vec3;

use crate::Image;
use crate::suivi::Optique;

/// Une tache du monde dont la lumière bat, d'une image à l'autre, au-dessus et au-dessous de sa valeur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battement {
    /// Rang du corps, depuis un.
    pub corps: usize,
    /// Centre, dans les axes du corps [m].
    pub centre: Vec3,
    pub rayon: f64,
    /// Un centième : la lumière vaut tour à tour 1,01 et 0,99 fois la sienne.
    pub amplitude: f32,
}

/// Lieu du monde montré en ce point, dans les axes de son corps [m].
pub fn lieu(image: &Image, i: usize) -> Option<(usize, Vec3)> {
    let (corps, distance) = (image.corps[i] as usize, f64::from(image.distance[i]));
    let c = image.note.corps.get(corps.checked_sub(1)?)?;
    let o = Optique::new(image.note.champ, image.taille);
    let l = image.taille.0;
    let r = o.rayon((i % l) as f64 + 0.5, (i / l) as f64 + 0.5);
    let v = image.note.axes.transposee().appliquer(r * (distance / r.norme()));
    Some((corps, c.axes.appliquer(v - c.vers)))
}

impl Battement {
    /// Au milieu de cette image, large d'un quart de sa hauteur. `None` : le milieu montre le ciel.
    pub fn au_milieu(image: &Image, amplitude: f32) -> Option<Self> {
        let (l, h) = image.taille;
        let i = h / 2 * l + l / 2;
        let (corps, centre) = lieu(image, i)?;
        let o = Optique::new(image.note.champ, image.taille);
        Some(Self {
            corps,
            centre,
            rayon: f64::from(image.distance[i]) * 0.12 * h as f64 / o.focale,
            amplitude,
        })
    }

    pub fn appliquer(&self, image: &mut Image) {
        use exr::prelude::f16;
        let k = 1.0
            + if image.note.numero.is_multiple_of(2) {
                self.amplitude
            } else {
                -self.amplitude
            };
        for i in 0..image.lumiere.len() {
            if lieu(image, i).is_some_and(|(c, p)| c == self.corps && (p - self.centre).norme() < self.rayon)
            {
                for v in &mut image.lumiere[i][..3] {
                    *v = f16::from_f32(f16::from_bits(*v).to_f32() * k).to_bits();
                }
            }
        }
    }
}
