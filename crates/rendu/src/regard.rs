//! Ce que la caméra peut voir d'un astre, en mètres et en double précision. Commun aux tuiles et au sol en triangles.

use std::collections::HashMap;

use kerr_contenu::tuiles::{COTE, Cle, GRAND, Hauteurs, MARGE};
use kerr_mesures::math::{acos, racine};
use kerr_mesures::repere::Vec3;
use kerr_vue::cliche::CorpsVu;

use crate::geometrie::Projection;

/// Abscisse, ordonnée et perpendiculaire de chaque face, comme `axes_de_face` dans `tuiles.wgsl`.
const AXES: [[Vec3; 3]; 6] = {
    const fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }
    [
        [v(0.0, 0.0, -1.0), v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0)],
        [v(0.0, 0.0, 1.0), v(0.0, -1.0, 0.0), v(-1.0, 0.0, 0.0)],
        [v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0)],
        [v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0), v(0.0, -1.0, 0.0)],
        [v(1.0, 0.0, 0.0), v(0.0, -1.0, 0.0), v(0.0, 0.0, 1.0)],
        [v(-1.0, 0.0, 0.0), v(0.0, -1.0, 0.0), v(0.0, 0.0, -1.0)],
    ]
};

/// Verticale d'un lieu d'une face, `s` et `t` de −1 à 1.
pub(crate) fn direction(face: u8, s: f64, t: f64) -> Vec3 {
    let [a, b, m] = AXES[usize::from(face)];
    let v = a * s + b * t + m;
    v * (1.0 / v.norme())
}

/// Point de l'ellipsoïde dont la verticale est `n`.
pub(crate) fn sur_l_ellipsoide((a, b): (f64, f64), n: Vec3) -> Vec3 {
    let (a2, b2) = (a * a, b * b);
    let w = racine(a2 * (n.x * n.x + n.y * n.y) + b2 * n.z * n.z);
    Vec3::new(n.x * a2 / w, n.y * a2 / w, n.z * b2 / w)
}

/// Lieu sous la caméra, pour que le GPU n'ait que de petits écarts à calculer. Les nombres suivent `corps.wgsl`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SousCamera {
    pub verticale: Vec3,
    pub hauteur: f64,
    /// Compte de tuiles du niveau 16 et reste, par face. `None` : la caméra est trop loin de cette face.
    pub lieux: [Option<([f64; 2], [f64; 2])>; 6],
    /// Longueur [m] pour laquelle un écart vaut un.
    longueur: f64,
    ecrasement: (f64, f64),
}

impl SousCamera {
    /// `c` : caméra depuis le centre, axes du corps [m].
    pub fn new(c: Vec3, (a, b): (f64, f64)) -> Self {
        let (a2, b2) = (a * a, b * b);
        let (mut h, mut q, mut w) = (0.0, 1.0, a);
        let mut n = Vec3::new(0.0, 0.0, 1.0);
        for _ in 0..12 {
            q = (a2 + h * w) / (b2 + h * w);
            let v = Vec3::new(c.x, c.y, c.z * q);
            n = v * (1.0 / v.norme());
            w = racine(a2 * (n.x * n.x + n.y * n.y) + b2 * n.z * n.z);
            h = (c - sur_l_ellipsoide((a, b), n)).scalaire(n);
        }
        let bas = b2 + h * w;
        Self {
            verticale: n,
            hauteur: h,
            lieux: AXES.map(|[s, t, m]| {
                let k = n.scalaire(m);
                (k > 0.2).then(|| {
                    let v = [s, t].map(|x| (n.scalaire(x) / k * 0.5 + 0.5) * 65_536.0);
                    (v.map(f64::floor), v.map(|x| x - x.floor()))
                })
            }),
            longueur: Vec3::new(c.x, c.y, c.z * q).norme(),
            ecrasement: (q, c.z * w * (b2 - a2) / (bas * bas)),
        }
    }

    /// Huit lignes de quatre nombres, dans l'ordre de `Corps`.
    pub fn nombres(&self, c: Vec3) -> Vec<f64> {
        let mut o = Vec::with_capacity(32);
        for l in self.lieux {
            match l {
                Some((e, r)) => o.extend([e[0], e[1], r[0], r[1]]),
                None => o.extend([0.0, 0.0, 0.0, -1.0]),
            }
        }
        let n = self.verticale;
        o.extend([n.x, n.y, n.z, 1.0 / self.longueur]);
        o.extend([self.ecrasement.0, self.ecrasement.1, 0.5 / c.norme(), 0.0]);
        o
    }
}

pub(crate) struct Regard {
    pub rayons: (f64, f64),
    /// Caméra depuis le centre, axes du corps [m].
    pub camera: Vec3,
    /// Droite, haut, avant, dans les axes du corps.
    axes: [Vec3; 3],
    /// Demi-largeur et demi-hauteur de l'image à une distance d'un.
    demi: (f64, f64),
    pub focale: f64,
    pub hauteur: f64,
    /// Angle au centre jusqu'au dernier lieu visible au niveau de la mer.
    horizon: f64,
}

impl Regard {
    /// `None` : la caméra n'est pas au-dessus de l'ellipsoïde.
    pub fn new(vu: &CorpsVu, p: &Projection) -> Option<Self> {
        let camera = vu.axes.appliquer(-vu.vers);
        let hauteur = SousCamera::new(camera, vu.rayons).hauteur;
        if hauteur <= 0.0 {
            return None;
        }
        let [droite, haut, arriere] = p.axes.0.map(|a| vu.axes.appliquer(a));
        Some(Self {
            rayons: vu.rayons,
            camera,
            axes: [droite, haut, -arriere],
            demi: (p.largeur * 0.5 / p.focale, p.hauteur * 0.5 / p.focale),
            focale: p.focale,
            hauteur,
            horizon: portee(hauteur, vu.rayons.1),
        })
    }

    /// Distance au plus près d'un morceau de sol, d'après des points de son ellipsoïde vus de la caméra et ses hauteurs
    /// extrêmes. `None` : il ne peut pas être à l'image.
    pub fn distance(&self, points: &[Vec3], (bas, haut): (f64, f64)) -> Option<f64> {
        let au_sol = points.iter().fold(Vec3::NUL, |a, &b| a + b) * (1.0 / points.len() as f64);
        let large = points.iter().map(|&p| (p - au_sol).norme()).fold(0.0, f64::max);
        // Entre ses points, la surface se bombe un peu.
        let bombe = large * large / self.rayons.1;
        let depuis_centre = au_sol + self.camera;
        let verticale = depuis_centre * (1.0 / depuis_centre.norme());
        let centre = au_sol + verticale * (0.5 * (bas + haut));
        let rayon = large + bombe + 0.5 * (haut - bas);
        let [x, y, z] = self.axes.map(|a| a.scalaire(centre));
        let dehors = |x: f64, demi: f64| (x.abs() - demi * z) / racine(1.0 + demi * demi) > rayon;
        if z < -rayon || dehors(x, self.demi.0) || dehors(y, self.demi.1) {
            return None;
        }
        let cosinus = verticale.scalaire(self.camera) / self.camera.norme();
        // Un peu plus loin que la sphère ne le dit : l'astre est aplati.
        let marge =
            (large + bombe) / self.rayons.1 + 0.004 * f64::from(u8::from(self.rayons.0 != self.rayons.1));
        if acos(cosinus.clamp(-1.0, 1.0)) > self.horizon + portee(haut.max(0.0), self.rayons.1) + marge {
            return None;
        }
        Some((centre.norme() - rayon).max(self.hauteur - haut).max(0.0))
    }

    /// Coins et milieu d'une tuile, vus de la caméra.
    pub fn tuile(&self, c: Cle) -> [Vec3; 5] {
        let pas = 2.0 / f64::from(1u32 << c.niveau);
        [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0), (0.5, 0.5)].map(|(x, y)| {
            let n = direction(
                c.face,
                (f64::from(c.colonne) + x) * pas - 1.0,
                (f64::from(c.ligne) + y) * pas - 1.0,
            );
            sur_l_ellipsoide(self.rayons, n) - self.camera
        })
    }
}

/// Angle au centre entre un observateur à la hauteur `h` et son horizon.
fn portee(h: f64, rayon: f64) -> f64 {
    acos(1.0 / (1.0 + h / rayon))
}

/// Cases par côté de tuile où l'on garde les hauteurs extrêmes.
const CASES: usize = 16;

/// Hauteurs extrêmes du relief présent. Sans elles, tout lieu proche pourrait être à la hauteur de l'Everest, et l'on
/// demanderait des tuiles et des triangles pour rien.
#[derive(Clone, Debug)]
pub(crate) struct Altitudes {
    /// Ce qu'on suppose sans rien savoir [m].
    pub partout: (f64, f64),
    tuiles: HashMap<Cle, Vec<(f32, f32)>>,
}

impl Altitudes {
    pub fn new(partout: (f64, f64)) -> Self {
        Self {
            partout,
            tuiles: HashMap::new(),
        }
    }

    pub fn noter(&mut self, c: Cle, h: &Hauteurs) {
        let cote = COTE / CASES;
        let cases = (0..CASES * CASES)
            .map(|k| {
                let (x, y) = (k % CASES * cote + MARGE, k / CASES * cote + MARGE);
                // Un point de plus de chaque côté : la lecture entre deux points y puise.
                let (bas, haut) = (y - 1..=y + cote)
                    .flat_map(|j| &h.valeurs[j * GRAND + x - 1..=j * GRAND + x + cote])
                    .fold((i16::MAX, i16::MIN), |(a, b), &v| (a.min(v), b.max(v)));
                (h.base + h.pas * f32::from(bas), h.base + h.pas * f32::from(haut))
            })
            .collect();
        self.tuiles.insert(c, cases);
    }
    pub fn oublier(&mut self, c: Cle) {
        self.tuiles.remove(&c);
    }

    /// Hauteurs entre lesquelles ce lieu se trouve, d'après la tuile présente la plus fine qui le contient.
    pub fn bornes(&self, c: Cle) -> (f64, f64) {
        self.lire(c).map_or(self.partout, |(bas, haut)| {
            // Un relevé plus fin que celui-ci dépasse ses moyennes.
            let marge = 0.3 * (haut - bas) + 10.0;
            (bas - marge, haut + marge)
        })
    }

    /// Hauteur du sol sous une verticale. Zéro si rien n'est encore là.
    pub fn sous(&self, n: Vec3) -> f64 {
        let rang = (0..6).max_by(|&a, &b| n.scalaire(AXES[a][2]).total_cmp(&n.scalaire(AXES[b][2])));
        let face = rang.unwrap_or(0);
        let [s, t, m] = AXES[face];
        let place = |a: Vec3| {
            let v = (n.scalaire(a) / n.scalaire(m) * 0.5 + 0.5) * 65_536.0;
            v.clamp(0.0, 65_535.0) as u16
        };
        let c = Cle {
            niveau: 16,
            face: face as u8,
            ligne: place(t),
            colonne: place(s),
        };
        self.lire(c).map_or(0.0, |(a, b)| 0.5 * (a + b))
    }

    fn lire(&self, c: Cle) -> Option<(f64, f64)> {
        let (m, cases) =
            std::iter::successors(Some(c), |c| c.mere()).find_map(|m| Some((m, self.tuiles.get(&m)?)))?;
        // Cases de la mère que cette tuile couvre : une au moins.
        let k = u32::from(c.niveau - m.niveau);
        let cote = (CASES >> k).max(1);
        let debut = |fin: u16, large: u16| {
            let dans = usize::from(fin) - (usize::from(large) << k);
            (dans * CASES) >> k
        };
        let (x, y) = (debut(c.colonne, m.colonne), debut(c.ligne, m.ligne));
        let (bas, haut) = (y..y + cote)
            .flat_map(|j| &cases[j * CASES + x..][..cote])
            .fold((f32::MAX, f32::MIN), |(a, b), &(u, v)| (a.min(u), b.max(v)));
        Some((bas.into(), haut.into()))
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use kerr_mesures::math::{cos, sin};
    use kerr_monde::figure::{Geodesique, WGS84};
    use proptest::prelude::*;

    fn wgs84() -> (f64, f64) {
        (WGS84.demi_grand_axe().0, WGS84.demi_petit_axe().0)
    }
    fn lieu(lon: f64, lat: f64, h: f64) -> (Vec3, Vec3) {
        use kerr_mesures::angle::Radians;
        use kerr_mesures::longueur::{HauteurEllipsoidale, Metres};
        let g = Geodesique {
            latitude: Radians(lat),
            longitude: Radians(lon),
            hauteur: HauteurEllipsoidale(Metres(h)),
        };
        let n = Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
        (WGS84.vers_corps_fixe(g).v, n)
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 500, failure_persistence: None, ..ProptestConfig::default() })]

        /// Le calcul du GPU, refait en simple précision, retrouve un lieu au centimètre près, plus un cent-millième de sa distance.
        #[test]
        fn un_lieu_au_centimetre(
            lon in -3.1f64..3.1, lat in -1.5f64..1.5, h in 2.0f64..5000.0,
            est in -300.0f64..300.0, nord in -300.0f64..300.0, sol in -400.0f64..4800.0,
        ) {
            let (c, n) = lieu(lon, lat, h + sol);
            let s = SousCamera::new(c, wgs84());
            prop_assert!((s.verticale - n).norme() < 1e-14 && (s.hauteur - h - sol).abs() < 1e-6);
            let r = 6.37e6;
            let (p, vraie) = lieu(lon + est / (r * cos(lat)), lat + nord / r, sol);
            let v = p - c;
            let o: Vec<f32> = s.nombres(c).iter().map(|&x| x as f32).collect();
            let ligne = |i: usize| [o[4 * i], o[4 * i + 1], o[4 * i + 2], o[4 * i + 3]];
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let f = |v: Vec3| [v.x as f32, v.y as f32, v.z as f32];
            let (v, n0, k) = (f(v), ligne(6), ligne(7));
            let n3 = [n0[0], n0[1], n0[2]];
            let monte = dot(v, n3) + dot(v, v) * k[2];
            let e = [v[0], v[1], v[2] * k[0] + k[1] * monte].map(|x| x * n0[3]);
            for (face, [a, b, m]) in AXES.iter().enumerate() {
                let q = ligne(face);
                if q[3] < 0.0 || vraie.scalaire(*m) < 0.3 { continue }
                let mm = dot(n3, f(*m));
                let em = dot(e, f(*m));
                for (axe, i) in [(a, 0), (b, 1)] {
                    let place = dot(n3, f(*axe)) / mm;
                    let reste = q[2 + i] + (dot(e, f(*axe)) - place * em) / (mm + em) * 32_768.0;
                    let calcule = f64::from(q[i]) + f64::from(reste);
                    let exact = (vraie.scalaire(*axe) / vraie.scalaire(*m) * 0.5 + 0.5) * 65_536.0;
                    // Une unité vaut au plus 195 m au milieu d'une face, moins ailleurs.
                    let ecart = (calcule - exact).abs() * 195.0;
                    prop_assert!(ecart < 0.01 + 1.0e-5 * (p - c).norme(), "{ecart} m");
                }
            }
        }
    }

    #[test]
    fn altitudes_d_un_lieu() {
        let mut a = Altitudes::new((-400.0, 8900.0));
        let mere = Cle {
            niveau: 6,
            face: 4,
            ligne: 10,
            colonne: 20,
        };
        assert_eq!(a.bornes(mere), (-400.0, 8900.0));
        let valeurs = (0..GRAND * GRAND)
            .map(|i| ((i % GRAND) as i16 - MARGE as i16).max(0))
            .collect();
        a.noter(
            mere,
            &Hauteurs {
                valeurs,
                base: 100.0,
                pas: 2.0,
            },
        );
        let (bas, haut) = a.lire(mere).unwrap();
        assert!(
            (100.0..101.0).contains(&bas) && (1122.0..=1128.0).contains(&haut),
            "{bas} {haut}"
        );
        // Le quart de droite, puis une seule case.
        let droite = Cle {
            niveau: 7,
            face: 4,
            ligne: 21,
            colonne: 41,
        };
        let (bas, haut) = a.lire(droite).unwrap();
        assert!((608.0..=612.0).contains(&bas) && haut > 1120.0, "{bas} {haut}");
        let petite = Cle {
            niveau: 12,
            face: 4,
            ligne: 10 << 6,
            colonne: (20 << 6) + 32,
        };
        let (bas, haut) = a.lire(petite).unwrap();
        assert!(
            (608.0..=612.0).contains(&bas) && (674.0..=678.0).contains(&haut),
            "{bas} {haut}"
        );
        a.oublier(mere);
        assert_eq!(a.bornes(petite), (-400.0, 8900.0));
    }
}
