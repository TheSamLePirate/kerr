//! Figure d'un corps (ellipsoïde de révolution) et coordonnées géodésiques.

use kerr_mesures::angle::Radians;
use kerr_mesures::longueur::{HauteurEllipsoidale, Metres};
use kerr_mesures::math::{atan2, cos, hypot, racine, sin};
use kerr_mesures::repere::{CorpsFixe, Deplacement, EstNordHaut, Position, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    a: f64,
    f: f64,
}

/// WGS 84 : a = 6 378 137 m, 1/f = 298,257 223 563 (NIMA TR8350.2).
pub const WGS84: Figure = Figure {
    a: 6_378_137.0,
    f: 1.0 / 298.257223563,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geodesique {
    pub latitude: Radians,
    /// Comptée positivement vers l'est.
    pub longitude: Radians,
    pub hauteur: HauteurEllipsoidale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErreurGeodesie {
    NonFini,
    /// Trop près du centre : plusieurs normales de l'ellipsoïde passent par ce point.
    PresDuCentre,
}

impl Figure {
    /// `None` si le demi-axe n'est pas positif ou si l'aplatissement sort de [0, 1/2].
    pub fn new(demi_grand_axe: Metres, aplatissement: f64) -> Option<Self> {
        let a = demi_grand_axe.0;
        (a.is_finite() && a > 0.0 && (0.0..=0.5).contains(&aplatissement))
            .then_some(Self { a, f: aplatissement })
    }

    pub fn demi_grand_axe(&self) -> Metres {
        Metres(self.a)
    }
    pub fn demi_petit_axe(&self) -> Metres {
        Metres(self.a * (1.0 - self.f))
    }
    fn e2(&self) -> f64 {
        self.f * (2.0 - self.f)
    }

    pub fn vers_corps_fixe(&self, g: Geodesique) -> Position<CorpsFixe> {
        let (s, c) = (sin(g.latitude.0), cos(g.latitude.0));
        let (sl, cl) = (sin(g.longitude.0), cos(g.longitude.0));
        let e2 = self.e2();
        let n = self.a / racine(1.0 - e2 * s * s);
        let h = g.hauteur.0.0;
        Position::new(Vec3::new(
            (n + h) * c * cl,
            (n + h) * c * sl,
            (n * (1.0 - e2) + h) * s,
        ))
    }

    /// Départ de Bowring puis point fixe jusqu'à convergence. Au pôle, la longitude rendue est 0.
    pub fn depuis_corps_fixe(&self, p: Position<CorpsFixe>) -> Result<Geodesique, ErreurGeodesie> {
        let Vec3 { x, y, z } = p.v;
        if !p.v.est_fini() {
            return Err(ErreurGeodesie::NonFini);
        }
        let rho = hypot(x, y);
        let (a, e2) = (self.a, self.e2());
        let b = a * (1.0 - self.f);
        // La développée de l'ellipse s'étend jusqu'à e²a/(1-f) du centre. On garde une marge de deux.
        let r = hypot(rho, z);
        if r <= 2.0 * e2 * a / (1.0 - self.f) || r == 0.0 {
            return Err(ErreurGeodesie::PresDuCentre);
        }
        let ep2 = e2 / (1.0 - e2);
        let u = atan2(z * a, rho * b);
        let (su, cu) = (sin(u), cos(u));
        let mut lat = atan2(z + ep2 * b * su * su * su, rho - e2 * a * cu * cu * cu);
        let mut h = 0.0;
        for _ in 0..12 {
            let (s, c) = (sin(lat), cos(lat));
            let n = a / racine(1.0 - e2 * s * s);
            // Projection sur la normale : stable aux pôles comme à l'équateur, contrairement à rho/cos - n.
            h = rho * c + (z + e2 * n * s) * s - n;
            let suivante = atan2(z + e2 * n * s, rho);
            let pas = suivante - lat;
            lat = suivante;
            if pas.abs() < 1e-16 {
                break;
            }
        }
        Ok(Geodesique {
            latitude: Radians(lat),
            longitude: Radians(if rho == 0.0 { 0.0 } else { atan2(y, x) }),
            hauteur: HauteurEllipsoidale(Metres(h)),
        })
    }

    /// Repère tangent en un lieu.
    pub fn tangent(&self, lieu: Geodesique) -> Tangent {
        let (s, c) = (sin(lieu.latitude.0), cos(lieu.latitude.0));
        let (sl, cl) = (sin(lieu.longitude.0), cos(lieu.longitude.0));
        Tangent {
            origine: self.vers_corps_fixe(lieu),
            est: Vec3::new(-sl, cl, 0.0),
            nord: Vec3::new(-s * cl, -s * sl, c),
            haut: Vec3::new(c * cl, c * sl, s),
        }
    }
}

/// Repère est, nord, haut attaché à un lieu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tangent {
    origine: Position<CorpsFixe>,
    est: Vec3,
    nord: Vec3,
    haut: Vec3,
}

impl Tangent {
    pub fn vers_local(&self, p: Position<CorpsFixe>) -> Position<EstNordHaut> {
        let d = (p - self.origine).v;
        Position::new(Vec3::new(
            d.scalaire(self.est),
            d.scalaire(self.nord),
            d.scalaire(self.haut),
        ))
    }
    pub fn vers_corps_fixe(&self, p: Position<EstNordHaut>) -> Position<CorpsFixe> {
        self.origine + Deplacement::new(self.est * p.v.x + self.nord * p.v.y + self.haut * p.v.z)
    }
}
