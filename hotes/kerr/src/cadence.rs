//! Rythme des images : le plus rapide que la machine tient, et régulier. Une image sur deux à 120 par seconde et l'autre
//! à 60 se voit comme un tremblement : mieux vaut 60 sans écart.

/// Images observées avant de juger.
const FENETRE: usize = 45;
/// Part d'images en retard au-delà de laquelle le rythme ne tient pas. Moins : un à-coup passager, qui ne justifie pas de
/// ralentir tout le reste.
const RETARDS: f64 = 0.25;
/// Part du temps disponible que l'image ordinaire doit laisser libre pour essayer le rythme supérieur.
const SERRE: f64 = 0.92;
/// Fenêtres de suite au large avant d'accélérer.
const PATIENCE: u32 = 2;
/// Un GPU peu chargé ralentit son horloge, parfois de moitié : au rythme lent, chaque image semble coûter trop cher pour le
/// rythme supérieur, qui tiendrait pourtant. On l'essaie donc de temps en temps [s], deux fois moins souvent après un échec.
const ESSAI_MIN: f64 = 3.0;
const ESSAI_MAX: f64 = 48.0;
/// Coût, rapporté à celui d'un échec, sous lequel la scène a changé : l'horloge qui remonte ne suffit pas à l'expliquer.
const ALLEGE: f64 = 0.45;
/// Images par seconde sous lesquelles on ne ralentit jamais exprès : plus lente encore, la machine montre ce qu'elle peut.
const PLANCHER: f64 = 30.0;

pub struct Cadence {
    /// Durée d'un rafraîchissement de l'écran [s].
    trame: f64,
    /// Rafraîchissements par image.
    pas: u32,
    pas_min: u32,
    pas_max: u32,
    couts: Vec<f64>,
    /// Images de la fenêtre montrées après leur tour.
    retards: usize,
    au_large: u32,
    /// Temps passé au rythme présent [s].
    depuis: f64,
    /// Temps à attendre avant le prochain essai [s].
    essai: f64,
    /// Le rythme présent est un essai, pas encore confirmé.
    monte: bool,
    /// Coût de l'image ordinaire au dernier échec [s].
    echec: f64,
    /// Heure voulue de la dernière image [s].
    prevue: f64,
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
        let pas_max = ((hertz / PLANCHER + 0.01) as u32).max(pas_min);
        Self {
            trame: 1.0 / hertz,
            pas: pas_min,
            pas_min,
            pas_max,
            couts: Vec::with_capacity(FENETRE),
            retards: 0,
            au_large: 0,
            depuis: 0.0,
            essai: ESSAI_MIN,
            monte: false,
            echec: 0.0,
            prevue: 0.0,
        }
    }

    /// Temps voulu entre deux images [s].
    pub fn periode(&self) -> f64 {
        self.trame * f64::from(self.pas)
    }

    /// Heure de l'image suivante, la dernière ayant commencé à `avant` [s]. L'écran ne donne pas le pas : sur Mac, il laisse passer des images
    /// qu'il ne montrera jamais. Les heures se suivent donc sans cumuler les retards du réveil.
    pub fn suivante(&mut self, avant: f64) -> f64 {
        let periode = self.periode();
        let suite = self.prevue + periode;
        // Trop loin de la dernière image : un arrêt, ou un autre rythme. On repart d'elle.
        let suivie = (0.5..1.5).contains(&((suite - avant) / periode));
        self.prevue = if suivie { suite } else { avant + periode };
        self.prevue
    }

    /// `cout` : travail d'une image, processeur et GPU. `periode` : temps depuis la précédente [s].
    ///
    /// Seule l'image en retard dit qu'un rythme ne tient pas. Le coût double quand le GPU baisse son horloge, sans que rien
    /// ne se voie : il ne sert qu'à choisir où aller.
    pub fn noter(&mut self, cout: f64, periode: f64) {
        self.couts.push(cout);
        self.retards += usize::from(periode > self.trame * (f64::from(self.pas) + 0.5));
        if self.couts.len() < FENETRE {
            return;
        }
        self.couts.sort_by(f64::total_cmp);
        // L'image ordinaire, puis celle des moments où l'horloge est haute.
        let (milieu, vif) = (self.couts[FENETRE / 2], self.couts[FENETRE / 4]);
        self.couts.clear();
        let retards = std::mem::take(&mut self.retards) as f64 / FENETRE as f64;
        let place = |pas: u32| self.trame * f64::from(pas);
        self.depuis += FENETRE as f64 * place(self.pas);
        if retards > RETARDS {
            if self.pas < self.pas_max {
                // Droit au rythme qui tient : une marche à la fois ferait durer les à-coups.
                let tient = |pas: &u32| milieu <= SERRE * place(*pas);
                self.pas = (self.pas + 1..self.pas_max).find(tient).unwrap_or(self.pas_max);
                // Vite retombé : l'essai était de trop. Tenu longtemps : la gêne est neuve, on réessaiera tôt.
                self.essai = if self.monte && self.depuis < ESSAI_MIN {
                    (self.essai * 2.0).min(ESSAI_MAX)
                } else {
                    ESSAI_MIN
                };
                self.echec = milieu;
                self.depuis = 0.0;
                self.monte = false;
            }
            self.au_large = 0;
        } else if self.pas > self.pas_min {
            self.au_large = if vif < SERRE * place(self.pas - 1) {
                self.au_large + 1
            } else {
                0
            };
            // Une scène bien plus légère n'a plus rien à voir avec celle qui avait échoué.
            if milieu < ALLEGE * self.echec {
                self.essai = ESSAI_MIN;
            }
            // Au large ou non, un échec récent se respecte : sinon le rythme oscillerait.
            let calme = self.essai <= ESSAI_MIN || self.depuis >= self.essai;
            if (self.au_large >= PATIENCE && calme) || self.depuis >= self.essai {
                // Droit au rythme que le coût permet, une marche au moins.
                let tient = |pas: &u32| vif < SERRE * place(*pas);
                self.pas = (self.pas_min..self.pas).find(tient).unwrap_or(self.pas - 1);
                self.au_large = 0;
                self.depuis = 0.0;
                self.monte = true;
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Une machine : chaque image prend `cout`, puis attend son tour. Rend les images par seconde voulues à la fin.
    fn apres(c: &mut Cadence, cout: impl Fn(usize) -> f64, images: usize) -> f64 {
        for i in 0..images {
            let cout = cout(i) / 1000.0;
            let trames = (cout / c.trame).ceil().max(f64::from(c.pas));
            c.noter(cout, trames * c.trame);
        }
        (1.0 / c.periode()).round()
    }

    #[test]
    fn un_rythme_que_la_machine_tient() {
        let mut c = Cadence::new(120.0, 120.0);
        assert_eq!(apres(&mut c, |_| 4.0, 90), 120.0);
        // Terre proche : douze millisecondes, quinze parfois. Soixante réguliers, pas un mélange.
        assert_eq!(apres(&mut c, |i| if i % 12 == 0 { 15.0 } else { 12.0 }, 45), 60.0);
        // Trop lourd d'un coup : la marche est franchie en une fois.
        let mut c = Cadence::new(120.0, 120.0);
        assert_eq!(apres(&mut c, |_| 26.0, 45), 30.0);
        assert_eq!(apres(&mut c, |_| 90.0, 90), 30.0);
        // Léger de nouveau : on accélère, sans se presser.
        assert_eq!(apres(&mut c, |_| 3.0, 45), 120.0);
        // Écrans ordinaires, et un nombre absurde.
        assert_eq!(apres(&mut Cadence::new(59.94, 120.0), |_| 4.0, 90), 60.0);
        assert_eq!(apres(&mut Cadence::new(240.0, 120.0), |_| 1.0, 900), 120.0);
        assert_eq!(apres(&mut Cadence::new(f64::NAN, 120.0), |_| 4.0, 90), 60.0);
        // Trop lourd pour trente : on ne descend pas à quinze exprès, quel que soit l'écran.
        for hertz in [59.94, 60.0, 120.0, 144.0] {
            let lent = apres(&mut Cadence::new(hertz, 120.0), |_| 45.0, 200);
            assert!((30.0..37.0).contains(&lent), "{lent} sur {hertz} Hz");
        }
    }

    /// Part du temps passée au moins à ce rythme, sur une machine dont le coût dépend du rythme.
    fn part(c: &mut Cadence, secondes: f64, images: f64, cout: impl Fn(&Cadence, usize) -> f64) -> f64 {
        let (mut t, mut vite, mut i) = (0.0, 0.0, 0);
        while t < secondes {
            let cout = cout(c, i) / 1000.0;
            let periode = (cout / c.trame).ceil().max(f64::from(c.pas)) * c.trame;
            t += periode;
            vite += if c.periode() < 1.01 / images { periode } else { 0.0 };
            c.noter(cout, periode);
            i += 1;
        }
        vite / t
    }

    /// Mesuré sur M1 Max : 6,5 ms de GPU à 120 images par seconde, 9,2 à 60 parce que son horloge ralentit.
    #[test]
    fn une_gene_passagere_ne_condamne_pas_au_rythme_lent() {
        let mut c = Cadence::new(120.0, 120.0);
        let gpu = |c: &Cadence, _| if c.periode() < 0.01 { 6.5 } else { 9.2 };
        assert!(part(&mut c, 20.0, 120.0, gpu) > 0.99);
        part(&mut c, 1.0, 120.0, |_, _| 14.0);
        assert_eq!((1.0 / c.periode()).round(), 60.0);
        assert!(part(&mut c, 20.0, 120.0, gpu) > 0.8);
        // Quand 120 ne tient vraiment pas, les essais se font rares.
        let rare = part(&mut c, 300.0, 120.0, |_, _| 12.0);
        assert!(rare < 0.05, "{rare}");
    }

    /// Mesuré en remontant du sol : 26 ms par image, puis 8 une fois en orbite. Les échecs du sol retenaient l'orbite à trente.
    #[test]
    fn un_echec_s_oublie_quand_la_scene_s_allege() {
        let mut c = Cadence::new(120.0, 120.0);
        part(&mut c, 60.0, 60.0, |_, _| 26.0);
        assert_eq!((1.0 / c.periode()).round(), 30.0);
        let tenu = part(&mut c, 10.0, 60.0, |_, _| 8.0);
        assert!(tenu > 0.75, "{tenu}");
    }

    /// Mesuré pendant une descente sur M1 Max : 13 ms par image, 21 à 27 par moments quand l'horloge tombe, surtout au rythme
    /// lent. L'ancien régulateur y restait bloqué à trente.
    #[test]
    fn une_horloge_qui_tombe_ne_bloque_pas_a_trente() {
        let mut c = Cadence::new(120.0, 120.0);
        let gpu = |c: &Cadence, i: usize| match c.pas {
            // Neuf images lentes de suite, de temps en temps.
            1 | 2 => {
                if i % 300 < 9 {
                    26.0
                } else {
                    13.0
                }
            }
            _ => {
                if i % 80 < 60 {
                    21.0
                } else {
                    12.0
                }
            }
        };
        let tenu = part(&mut c, 120.0, 60.0, gpu);
        assert!(tenu > 0.9, "{tenu}");
    }

    /// Le rythme garde ses heures : un réveil en retard ne décale pas les images suivantes, un long arrêt repart de zéro.
    #[test]
    fn heures_regulieres() {
        for images in [60.0, 30.0] {
            let mut c = Cadence::new(60.0, images);
            let mut t = 100.0;
            let depart = c.suivante(t);
            for i in 0..300 {
                t = c.prevue + 0.002 * f64::from(i % 3);
                let voulue = depart + f64::from(i + 1) / images;
                assert!((c.suivante(t) - voulue).abs() < 1e-9, "image {i}");
            }
            assert!((c.suivante(t + 5.0) - (t + 5.0 + 1.0 / images)).abs() < 1e-9);
        }
    }
}
