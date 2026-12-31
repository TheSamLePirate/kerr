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
/// Un GPU peu chargé ralentit son horloge : au rythme lent, chaque image semble coûter trop cher pour le rythme
/// supérieur, qui tiendrait pourtant. On l'essaie donc de temps en temps [s], deux fois moins souvent après un échec.
const ESSAI_MIN: f64 = 3.0;
const ESSAI_MAX: f64 = 48.0;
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
    /// Temps passé au rythme présent [s].
    depuis: f64,
    /// Temps à attendre avant le prochain essai [s].
    essai: f64,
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
            depuis: 0.0,
            essai: ESSAI_MIN,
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
        self.depuis += FENETRE as f64 * place(self.pas);
        if haut > SERRE * place(self.pas) {
            // Droit au rythme qui tient : une marche à la fois ferait durer les à-coups.
            let avant = self.pas;
            while self.pas < PAS_MAX && haut > SERRE * place(self.pas) {
                self.pas += 1;
            }
            self.au_large = 0;
            if self.pas > avant {
                // Vite retombé : l'essai était de trop. Tenu longtemps : la gêne est neuve, on réessaiera tôt.
                self.essai = if self.depuis < ESSAI_MIN {
                    (self.essai * 2.0).min(ESSAI_MAX)
                } else {
                    ESSAI_MIN
                };
                self.depuis = 0.0;
            }
        } else if self.pas > self.pas_min {
            self.au_large = if haut < LARGE * place(self.pas - 1) {
                self.au_large + 1
            } else {
                0
            };
            if self.au_large >= PATIENCE || self.depuis >= self.essai {
                self.pas -= 1;
                self.au_large = 0;
                self.depuis = 0.0;
            }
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

    /// Mesuré sur M1 Max : 6,5 ms de GPU à 120 images par seconde, 9,2 à 60 parce que son horloge ralentit.
    #[test]
    fn une_gene_passagere_ne_condamne_pas_au_rythme_lent() {
        let mut c = Cadence::new(120.0, 120.0);
        let gpu = |c: &Cadence| if c.periode() < 0.01 { 6.5e-3 } else { 9.2e-3 };
        let jouer = |c: &mut Cadence, secondes: f64, cout: &dyn Fn(&Cadence) -> f64| {
            let (mut t, mut vite) = (0.0, 0.0);
            while t < secondes {
                t += c.periode();
                vite += if c.periode() < 0.01 { c.periode() } else { 0.0 };
                c.noter(cout(c));
            }
            vite / t
        };
        assert!(jouer(&mut c, 20.0, &gpu) > 0.99);
        jouer(&mut c, 1.0, &|_| 14.0e-3);
        assert_eq!((1.0 / c.periode()).round(), 60.0);
        assert!(jouer(&mut c, 20.0, &gpu) > 0.8);
        // Quand 120 ne tient vraiment pas, les essais se font rares : moins de 3 % du temps.
        let mut c = Cadence::new(120.0, 120.0);
        jouer(&mut c, 60.0, &|_| 10.0e-3);
        assert!(jouer(&mut c, 600.0, &|_| 10.0e-3) < 0.03);
    }

    #[test]
    fn juste_a_la_limite_les_essais_s_espacent() {
        let mut c = Cadence::new(120.0, 120.0);
        let mut changements = 0;
        let mut avant = c.periode();
        for i in 0..45 * 60 {
            // Entre six et huit millisecondes, au hasard d'une suite fixe.
            c.noter((6.0 + 2.0 * (f64::from(i) * 0.618_033_988_75).fract()) / 1000.0);
            changements += u32::from((c.periode() - avant).abs() > 1e-9);
            avant = c.periode();
        }
        // Une chute, puis des essais à 3, 6, 12 et 24 s, chacun suivi d'un retour. Sans eux, un à-coup condamnerait au lent.
        assert!((1..=9).contains(&changements), "{changements}");
    }
}
