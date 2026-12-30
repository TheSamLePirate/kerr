//! Passage de la double précision du cliché aux nombres du GPU.

use kerr_mesures::math::{racine, tan};
use kerr_mesures::repere::{Matrice3, Vec3};
use kerr_vue::cliche::Cliche;

/// Image à produire : taille en points et caméra.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Projection {
    pub largeur: f64,
    pub hauteur: f64,
    /// Distance focale [points].
    pub focale: f64,
    /// Droite, haut, arrière, en axes inertiels.
    pub axes: Matrice3,
}

/// Rectangle de découpe [points] : x, y, largeur, hauteur.
pub(crate) type Rectangle = (u32, u32, u32, u32);

impl Projection {
    pub fn new(c: &Cliche, largeur: u32, hauteur: u32) -> Self {
        let (largeur, hauteur) = (f64::from(largeur), f64::from(hauteur));
        Self {
            largeur,
            hauteur,
            focale: hauteur * 0.5 / tan(c.champ * 0.5),
            axes: c.axes,
        }
    }

    /// Place d'une direction sur l'image, si elle est devant.
    fn projeter(&self, v: Vec3) -> Option<(f64, f64)> {
        let c = self.axes.appliquer(v);
        (c.z < 0.0).then(|| {
            let k = self.focale / -c.z;
            (self.largeur * 0.5 + c.x * k, self.hauteur * 0.5 - c.y * k)
        })
    }

    /// Rectangle qui contient une sphère, élargi de deux points. `None` si elle est hors de l'image.
    pub fn rectangle(&self, vers: Vec3, rayon: f64) -> Option<Rectangle> {
        let c = self.axes.appliquer(vers);
        let entier = (0, 0, self.largeur as u32, self.hauteur as u32);
        let avant = -c.z;
        if avant <= -rayon {
            return None;
        }
        if avant <= rayon * 1.001 {
            // La sphère coupe le plan de la caméra : pas de contour fermé.
            return Some(entier);
        }
        // Tangentes à la sphère dans le plan de chaque axe : pentes extrêmes.
        let pentes = |a: f64| {
            let k = avant * avant - rayon * rayon;
            let d = rayon * racine((a * a + k).max(0.0));
            ((a * avant - d) / k, (a * avant + d) / k)
        };
        let (x0, x1) = pentes(c.x);
        let (y0, y1) = pentes(-c.y);
        let borne = |v: f64, demi: f64, max: f64| (demi + v * self.focale).clamp(0.0, max);
        let (gauche, droite) = (
            (borne(x0, self.largeur * 0.5, self.largeur) - 2.0)
                .max(0.0)
                .floor(),
            (borne(x1, self.largeur * 0.5, self.largeur) + 2.0)
                .min(self.largeur)
                .ceil(),
        );
        let (haut, bas) = (
            (borne(y0, self.hauteur * 0.5, self.hauteur) - 2.0)
                .max(0.0)
                .floor(),
            (borne(y1, self.hauteur * 0.5, self.hauteur) + 2.0)
                .min(self.hauteur)
                .ceil(),
        );
        let dehors =
            |a: f64, b: f64, demi: f64| b * self.focale < -demi - 2.0 || a * self.focale > demi + 2.0;
        if dehors(x0, x1, self.largeur * 0.5) || dehors(y0, y1, self.hauteur * 0.5) {
            return None;
        }
        Some((
            gauche as u32,
            haut as u32,
            (droite - gauche) as u32,
            (bas - haut) as u32,
        ))
    }
}

/// Rayons d'un corps en espace unité, prêts pour `corps.wgsl`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rayons {
    pub d: [Vec3; 3],
    pub n: [Vec3; 3],
    pub o: Vec3,
    /// Point de l'image d'où partent les variations.
    pub reference: (f64, f64),
}

impl Rayons {
    /// `vers` : de la caméra au centre [m]. `axes` : des axes inertiels à ceux du corps.
    pub fn new(p: &Projection, vers: Vec3, axes: &Matrice3, rayons: (f64, f64)) -> Self {
        let unite = |v: Vec3| {
            let c = axes.appliquer(v);
            Vec3::new(c.x / rayons.0, c.y / rayons.0, c.z / rayons.1)
        };
        let o = unite(-vers);
        let [droite, haut, arriere] = p.axes.0;
        // Près du centre du corps, o × d est la petite différence de grands nombres : elle se prend ici, en f64.
        let loin = 8.0 * p.largeur.max(p.hauteur);
        let milieu = (p.largeur * 0.5, p.hauteur * 0.5);
        let reference = p
            .projeter(vers)
            .filter(|c| (c.0 - milieu.0).abs() < loin && (c.1 - milieu.1).abs() < loin)
            .unwrap_or(milieu);
        // Le GPU reçoit une place arrondie : les nombres doivent partir de la même.
        let reference = (f64::from(reference.0 as f32), f64::from(reference.1 as f32));
        let k = 1.0 / p.focale;
        let (x, y) = ((reference.0 - milieu.0) * k, (milieu.1 - reference.1) * k);
        let d = [
            unite(droite * x + haut * y - arriere),
            unite(droite * k),
            unite(haut * -k),
        ];
        Self {
            d,
            n: d.map(|v| o.vectoriel(v)),
            o,
            reference,
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use proptest::prelude::*;

    fn projection(focale: f64) -> Projection {
        Projection {
            largeur: 1920.0,
            hauteur: 1080.0,
            focale,
            axes: Matrice3::IDENTITE,
        }
    }
    /// Distance du rayon au centre, au carré, comme le GPU la calcule : en simple précision.
    fn b2(r: &Rayons, x: f32, y: f32) -> f32 {
        let f = |v: Vec3| [v.x as f32, v.y as f32, v.z as f32];
        let (ex, ey) = (x - r.reference.0 as f32, y - r.reference.1 as f32);
        let ligne = |m: [Vec3; 3]| {
            let [a, b, c] = m.map(f);
            [0, 1, 2].map(|i| a[i] + b[i] * ex + c[i] * ey)
        };
        let carre = |v: [f32; 3]| v.iter().map(|x| x * x).sum::<f32>();
        carre(ligne(r.n)) / carre(ligne(r.d))
    }

    /// La Lune à la loupe, depuis la Terre puis depuis Mars : le bord reste juste au dixième de point.
    #[test]
    fn bord_net_a_la_loupe() {
        for (distance, focale) in [(3.844e8, 1.0e5), (3.844e8, 1.0e6), (2.0e11, 5.0e7)] {
            let p = projection(focale);
            let axes = Matrice3::autour_z(0.7).apres(&Matrice3::autour_x(0.3));
            let vers = Vec3::new(0.0, 0.0, -distance);
            let r = Rayons::new(&p, vers, &axes, (1.7374e6, 1.7374e6));
            let bord = focale * kerr_mesures::math::tan(kerr_mesures::math::asin(1.7374e6 / distance));
            for a in 0..32 {
                let a = f64::from(a) * 0.2;
                let place = |e: f64| {
                    b2(
                        &r,
                        (960.0 + (bord + e) * kerr_mesures::math::cos(a)) as f32,
                        (540.0 + (bord + e) * kerr_mesures::math::sin(a)) as f32,
                    )
                };
                assert!(place(-0.1) < 1.0 && place(0.1) > 1.0, "{distance} {focale} {a}");
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..ProptestConfig::default() })]

        /// Tout point de la sphère visible à l'image est dans le rectangle.
        #[test]
        fn rectangle_couvrant(
            v in prop::array::uniform3(-10.0f64..10.0), r in 0.01f64..5.0, focale in 300.0f64..5000.0,
            points in prop::collection::vec((0.0f64..6.3, -1.0f64..1.0), 40),
        ) {
            let v = Vec3::new(v[0], v[1], v[2]);
            prop_assume!(v.norme() > r * 1.01);
            let p = projection(focale);
            let rect = p.rectangle(v, r);
            for (a, z) in points {
                let k = (1.0 - z * z).sqrt();
                let q = v + Vec3::new(k * kerr_mesures::math::cos(a), k * kerr_mesures::math::sin(a), z) * r;
                let Some((x, y)) = p.projeter(q) else { continue };
                if (0.0..1920.0).contains(&x) && (0.0..1080.0).contains(&y) {
                    let Some((gx, gy, l, h)) = rect else {
                        return Err(TestCaseError::fail(format!("point visible en {x} {y}, aucun rectangle")));
                    };
                    let (gx, gy, l, h) = (f64::from(gx), f64::from(gy), f64::from(l), f64::from(h));
                    prop_assert!(x >= gx && x <= gx + l && y >= gy && y <= gy + h, "{x} {y} hors de {rect:?}");
                }
            }
        }
    }
}
