//! Rythme des images : le plus rapide que la machine tient, et régulier. Une image sur deux à 120 par seconde et l'autre
//! à 60 se voit comme un tremblement : mieux vaut 60 sans écart.

use std::collections::VecDeque;

/// Images observées avant de juger.
const FENETRE: usize = 45;
/// Part du temps disponible au-delà de laquelle le rythme est trop serré, et en deçà de laquelle le suivant tiendrait.
/// L'écart entre les deux évite l'aller-retour.
const SERRE: f64 = 0.92;
const LARGE: f64 = 0.70;
/// Fenêtres de suite au large avant d'accélérer.
const PATIENCE: u32 = 4;
/// Trente images par seconde au moins sur un écran à 120 Hz : plus lent, on ne ralentit pas exprès.
const PAS_MAX: u32 = 4;

pub struct Cadence {
    /// Durée d'un rafraîchissement de l'écran [s].
    trame: f64,
    /// Rafraîchissements par image.
    pas: u32,
    pas_min: u32,
    couts: VecDeque<f64>,
    au_large: u32,
}

impl Cadence {
    /// `hertz` : rafraîchissement de l'écran. `images_max` : cadence voulue au plus.
    pub fn new(hertz: f64, images_max: f64) -> Self {
        let hertz = if hertz.is_finite() && hertz > 1.0 {
            hertz
        } else {
            60.0
        };
        // Un écran à 119,88 Hz tient 120.
        let pas_min = ((hertz / images_max - 0.01).ceil() as u32).max(1);
        Self {
            trame: 1.0 / hertz,
            pas: pas_min,
            pas_min,
            couts: VecDeque::new(),
            au_large: 0,
        }
    }

    /// Temps voulu entre deux images [s].
    pub fn periode(&self) -> f64 {
        self.trame * f64::from(self.pas)
    }

    /// Travail d'une image, processeur et GPU [s].
    pub fn noter(&mut self, cout: f64) {
        self.couts.push_back(cout);
        if self.couts.len() < FENETRE {
            return;
        }
        let mut tri: Vec<f64> = self.couts.drain(..).collect();
        tri.sort_by(f64::total_cmp);
        let haut = tri[tri.len() * 9 / 10];
        let place = |pas: u32| self.trame * f64::from(pas);
        if haut > SERRE * place(self.pas) {
            // Droit au rythme qui tient : une marche à la fois ferait durer les à-coups.
            while self.pas < PAS_MAX && haut > SERRE * place(self.pas) {
                self.pas += 1;
            }
            self.au_large = 0;
        } else if self.pas > self.pas_min && haut < LARGE * place(self.pas - 1) {
            self.au_large += 1;
            if self.au_large >= PATIENCE {
                self.pas -= 1;
                self.au_large = 0;
            }
        } else {
            self.au_large = 0;
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn apres(c: &mut Cadence, couts: impl Fn(usize) -> f64, images: usize) -> f64 {
        for i in 0..images {
            c.noter(couts(i) / 1000.0);
        }
        (1.0 / c.periode()).round()
    }

    #[test]
    fn un_rythme_que_la_machine_tient() {
        let mut c = Cadence::new(120.0, 120.0);
        assert_eq!(apres(&mut c, |_| 4.0, 90), 120.0);
        // Terre proche : douze millisecondes, quinze parfois. Soixante réguliers, pas un mélange.
        assert_eq!(apres(&mut c, |i| if i % 12 == 0 { 15.0 } else { 12.0 }, 90), 60.0);
        // Trop lourd d'un coup : la marche est franchie en une fois.
        assert_eq!(apres(&mut c, |_| 26.0, 45), 30.0);
        assert_eq!(apres(&mut c, |_| 90.0, 90), 30.0);
        // Léger de nouveau : on accélère, sans se presser.
        assert_eq!(apres(&mut c, |_| 3.0, 45 * 3), 30.0);
        assert_eq!(apres(&mut c, |_| 3.0, 45 * 13), 120.0);
        // Écrans ordinaires, et un nombre absurde.
        assert_eq!(apres(&mut Cadence::new(59.94, 120.0), |_| 4.0, 90), 60.0);
        assert_eq!(apres(&mut Cadence::new(240.0, 120.0), |_| 1.0, 900), 120.0);
        assert_eq!(apres(&mut Cadence::new(f64::NAN, 120.0), |_| 4.0, 90), 60.0);
    }

    #[test]
    fn juste_a_la_limite_il_ne_change_pas_d_avis() {
        let mut c = Cadence::new(120.0, 120.0);
        let mut changements = 0;
        let mut avant = c.periode();
        for i in 0..45 * 60 {
            // Entre six et huit millisecondes, au hasard d'une suite fixe.
            c.noter((6.0 + 2.0 * (f64::from(i) * 0.618_033_988_75).fract()) / 1000.0);
            changements += u32::from((c.periode() - avant).abs() > 1e-9);
            avant = c.periode();
        }
        assert!(changements <= 1, "{changements}");
    }
}
