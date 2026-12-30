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

/// Centré sur un corps et tournant avec lui : x vers le méridien origine, z vers le pôle nord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorpsFixe;
/// Centré sur un corps, axes inertiels J2000.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inertiel;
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
