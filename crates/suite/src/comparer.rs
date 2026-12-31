//! Deux suites du même trajet, image par image : deux versions du moteur, ou deux fois la même pour connaître le bruit.

use crate::Image;
use crate::examen::{CARRE, Zone};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ecart {
    pub numero: u32,
    /// Même contenu au bit près.
    pub identique: bool,
    /// Même caméra, mêmes corps, même instant. Sinon l'écart ne dit rien du moteur.
    pub meme_vue: bool,
    /// Écart de lumière exposée moyen, et celui du pire carré, en part.
    pub moyen: f64,
    pub pire: f64,
    pub zone: Zone,
    /// Plus grand écart de distance, en part de celle-ci, là où les deux voient le même corps.
    pub distance: f64,
    /// Finesse moyenne gagnée par la seconde [niveaux].
    pub detail: f64,
}

/// `None` : les deux images n'ont pas la même taille.
pub fn comparer(a: &Image, b: &Image) -> Option<Ecart> {
    if a.taille != b.taille {
        return None;
    }
    let (l, h) = a.taille;
    let (m, n) = (&a.note, &b.note);
    let mut e = Ecart {
        numero: m.numero,
        identique: a.empreinte() == b.empreinte() && m == n,
        meme_vue: m.numero == n.numero
            && m.instant == n.instant
            && m.champ == n.champ
            && m.axes == n.axes
            && m.corps == n.corps,
        ..Ecart::default()
    };
    let cl = l.div_ceil(CARRE);
    let mut carres = vec![(0.0f64, 0.0f64); cl * h.div_ceil(CARRE)];
    // La luminance se compare à l'exposition de la première.
    let k = f64::from(m.exposition) / f64::from(n.exposition);
    let (mut sol, mut detail) = (0u32, 0.0f64);
    for i in 0..l * h {
        let (u, v) = (f64::from(a.claire(i)), f64::from(b.claire(i)) * k);
        let c = &mut carres[i / l / CARRE * cl + i % l / CARRE];
        c.0 += (u - v).abs();
        c.1 += u + 0.02;
        if a.corps[i] == b.corps[i] && a.corps[i] > 0.0 {
            let (s, t) = (f64::from(a.distance[i]), f64::from(b.distance[i]));
            e.distance = e.distance.max((s - t).abs() / s);
            sol += 1;
            detail += f64::from(b.couleur[i] - a.couleur[i]);
        }
    }
    e.detail = detail / f64::from(sol.max(1));
    let (d, s) = carres.iter().fold((0.0, 0.0), |t, c| (t.0 + c.0, t.1 + c.1));
    e.moyen = d / s;
    for (i, c) in carres.iter().enumerate() {
        if c.0 / c.1 > e.pire {
            e.pire = c.0 / c.1;
            let (x, y) = (i % cl * CARRE, i / cl * CARRE);
            e.zone = (x, y, CARRE.min(l - x), CARRE.min(h - y));
        }
    }
    Some(e)
}
