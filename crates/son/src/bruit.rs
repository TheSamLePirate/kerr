//! Du hasard et des filtres.

use std::f32::consts::PI;

/// Suite pseudo-aléatoire, toujours la même pour une même graine.
pub struct Hasard(u32);

impl Hasard {
    pub fn new(graine: u32) -> Self {
        Self(graine.max(1))
    }
    fn tirer(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// Bruit blanc, de −1 à 1.
    pub fn suivant(&mut self) -> f32 {
        (self.tirer() >> 8) as f32 / 8_388_608.0 - 1.0
    }
    pub fn entre_zero_et_un(&mut self) -> f32 {
        (self.tirer() >> 8) as f32 / 16_777_216.0
    }
}

/// Bruit rose : autant d'énergie dans chaque octave, comme le vent. Filtre de Paul Kellet, à moins d'un demi-décibel près.
#[derive(Default)]
pub struct Rose([f32; 3]);

impl Rose {
    pub fn passer(&mut self, blanc: f32) -> f32 {
        let b = &mut self.0;
        b[0] = 0.99765 * b[0] + blanc * 0.099_046;
        b[1] = 0.963 * b[1] + blanc * 0.296_516_4;
        b[2] = 0.57 * b[2] + blanc * 1.052_691_3;
        0.2 * (b[0] + b[1] + b[2] + blanc * 0.1848)
    }
}

/// Ce qui est sous la hauteur d'un filtre, autour, et au-dessus.
pub struct Parts {
    pub bas: f32,
    pub milieu: f32,
    pub haut: f32,
}

/// Filtre à variables d'état, stable quand on change sa fréquence en route.
#[derive(Default)]
pub struct Bande {
    a: [f32; 3],
    k: f32,
    memoire: [f32; 2],
}

impl Bande {
    /// `q` : étroitesse de la bande.
    pub fn regler(&mut self, hauteur: f32, q: f32, frequence: f32) {
        let g = (PI * (hauteur / frequence).min(0.45)).tan();
        self.k = 1.0 / q;
        let a = 1.0 / (1.0 + g * (g + self.k));
        self.a = [a, g * a, g * g * a];
    }
    pub fn passer(&mut self, x: f32) -> Parts {
        let [m, n] = self.memoire;
        let v3 = x - n;
        let v1 = self.a[0] * m + self.a[1] * v3;
        let v2 = n + self.a[1] * m + self.a[2] * v3;
        self.memoire = [2.0 * v1 - m, 2.0 * v2 - n];
        Parts {
            bas: v2,
            milieu: self.k * v1,
            haut: x - self.k * v1 - v2,
        }
    }
}
