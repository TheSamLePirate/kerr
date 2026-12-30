//! Vecteurs attachés à un repère. Mélanger deux repères ne compile pas.

use core::marker::PhantomData;
use core::ops::{Add, Mul, Neg, Sub};

use crate::math;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const NUL: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
    pub fn scalaire(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn vectoriel(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn norme(self) -> f64 {
        math::racine(self.scalaire(self))
    }
    pub fn est_fini(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    /// Direction, ou `None` si le vecteur est nul ou non fini.
    pub fn unitaire(self) -> Option<Self> {
        let n = self.norme();
        (n > 0.0 && n.is_finite()).then(|| self * (1.0 / n))
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}
impl Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
}

/// Matrice de rotation, par lignes : les axes du repère d'arrivée exprimés dans celui de départ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrice3(pub [Vec3; 3]);

impl Matrice3 {
    pub const IDENTITE: Self = Self([
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
    ]);

    /// Rotation des axes de l'angle `a` [rad] autour de x (convention R1 de l'astronomie).
    pub fn autour_x(a: f64) -> Self {
        let (s, c) = (math::sin(a), math::cos(a));
        Self([
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, c, s),
            Vec3::new(0.0, -s, c),
        ])
    }
    /// Rotation des axes autour de y (R2).
    pub fn autour_y(a: f64) -> Self {
        let (s, c) = (math::sin(a), math::cos(a));
        Self([
            Vec3::new(c, 0.0, -s),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(s, 0.0, c),
        ])
    }
    /// Rotation des axes autour de z (R3).
    pub fn autour_z(a: f64) -> Self {
        let (s, c) = (math::sin(a), math::cos(a));
        Self([
            Vec3::new(c, s, 0.0),
            Vec3::new(-s, c, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ])
    }
    pub fn appliquer(&self, v: Vec3) -> Vec3 {
        Vec3::new(
            self.0[0].scalaire(v),
            self.0[1].scalaire(v),
            self.0[2].scalaire(v),
        )
    }
    /// Pour une rotation, l'inverse.
    pub fn transposee(&self) -> Self {
        let [a, b, c] = self.0;
        Self([
            Vec3::new(a.x, b.x, c.x),
            Vec3::new(a.y, b.y, c.y),
            Vec3::new(a.z, b.z, c.z),
        ])
    }
    /// `self` après `premiere`.
    pub fn apres(&self, premiere: &Self) -> Self {
        let t = premiere.transposee();
        Self(self.0.map(|l| t.appliquer(l)))
    }
}

/// Centré sur un corps et tournant avec lui : x vers le méridien origine, z vers le pôle nord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorpsFixe;
/// Centré sur un corps, axes inertiels J2000.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inertiel;
/// Centré sur le barycentre du système solaire, axes inertiels J2000 (ICRF).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Barycentrique;
/// Tangent à un lieu : x vers l'est, y vers le nord, z vers le haut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EstNordHaut;

macro_rules! attache {
    ($(#[$doc:meta])* $nom:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $nom<R> { pub v: Vec3, repere: PhantomData<R> }
        impl<R> $nom<R> {
            pub const fn new(v: Vec3) -> Self { Self { v, repere: PhantomData } }
        }
    };
}

attache!(
    /// Position [m] depuis l'origine du repère `R`.
    Position
);
attache!(
    /// Vitesse [m/s] mesurée dans le repère `R`.
    Vitesse
);
attache!(
    /// Déplacement [m] entre deux points du repère `R`.
    Deplacement
);

impl<R> Sub for Position<R> {
    type Output = Deplacement<R>;
    fn sub(self, o: Self) -> Deplacement<R> {
        Deplacement::new(self.v - o.v)
    }
}
impl<R> Add<Deplacement<R>> for Position<R> {
    type Output = Self;
    fn add(self, d: Deplacement<R>) -> Self {
        Self::new(self.v + d.v)
    }
}
