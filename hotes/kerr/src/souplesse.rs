//! Définition de l'image qui cède quand la machine ne tient plus trente images par seconde, et revient dès qu'elle le peut. Au-dessus de
//! trente, rien ne bouge : c'est le choix de Sam (D-048). Elle ne dépasse jamais celle que le joueur a réglée.

/// Images par seconde à tenir. Un peu moins de trente : un écran de soixante hertz donne 29,9.
const TENIR: f64 = 29.0;
/// Temps observé avant de juger [s], et nombre d'images au moins.
const FENETRE: f64 = 0.7;
const IMAGES: usize = 3;
/// Travail du GPU visé en cédant, puis permis en revenant [s]. L'écart entre les deux empêche d'osciller.
const VISE: f64 = 0.027;
const PERMIS: f64 = 0.0245;
/// Plus petite définition : au-dessous, l'image se voit floue.
const AU_MOINS: f64 = 0.5;
/// Plus petit changement qui vaille de refaire les images de travail.
const MARCHE: f64 = 0.03;
/// Temps au large avant de revenir [s], doublé chaque fois qu'un retour a échoué aussitôt.
const PATIENCE: f64 = 2.0;
const PATIENCE_MAX: f64 = 32.0;

pub struct Souplesse {
    voulue: f64,
    presente: f64,
    temps: f64,
    gpu: Vec<f64>,
    au_large: f64,
    patience: f64,
    /// Temps depuis le dernier retour [s].
    revenue: f64,
}

impl Souplesse {
    pub fn new() -> Self {
        Self {
            voulue: 1.0,
            presente: 1.0,
            temps: 0.0,
            gpu: Vec::new(),
            au_large: 0.0,
            patience: PATIENCE,
            revenue: f64::INFINITY,
        }
    }

    /// Le joueur règle sa définition : elle s'applique tout de suite.
    pub fn regler(&mut self, voulue: f32) {
        let voulue = f64::from(voulue);
        if (voulue - self.voulue).abs() > 1e-6 {
            *self = Self {
                voulue,
                presente: voulue,
                ..Self::new()
            };
        }
    }

    pub fn definition(&self) -> f32 {
        self.presente as f32
    }

    pub fn allegee(&self) -> bool {
        self.presente < self.voulue
    }

    /// Une suite interrompue ne se juge pas.
    pub fn oublier(&mut self) {
        self.temps = 0.0;
        self.gpu.clear();
    }

    /// `gpu` : travail de l'image, `periode` : temps depuis la précédente [s]. Vrai si la définition change.
    pub fn noter(&mut self, gpu: f64, periode: f64) -> bool {
        self.temps += periode;
        self.gpu.push(gpu);
        if self.temps < FENETRE || self.gpu.len() < IMAGES {
            return false;
        }
        let cadence = self.gpu.len() as f64 / self.temps;
        self.gpu.sort_by(f64::total_cmp);
        let milieu = self.gpu[self.gpu.len() / 2].max(1e-4);
        self.revenue += self.temps;
        let duree = self.temps;
        self.oublier();
        // Le travail suit le nombre de points.
        let tient = |cout: f64| ((self.presente * (cout / milieu).sqrt()) * 100.0).floor() / 100.0;
        // Un processeur débordé, lui, n'irait pas plus vite avec moins de points.
        if cadence < TENIR && milieu * cadence > 0.7 {
            self.au_large = 0.0;
            let d = tient(VISE).min(self.presente - MARCHE).max(AU_MOINS);
            if d >= self.presente {
                return false;
            }
            self.patience = if self.revenue < 3.0 * PATIENCE {
                (2.0 * self.patience).min(PATIENCE_MAX)
            } else {
                PATIENCE
            };
            self.presente = d;
            return true;
        }
        let d = tient(PERMIS).min(self.voulue);
        if !self.allegee() || d < (self.presente + MARCHE).min(self.voulue) {
            self.au_large = 0.0;
            return false;
        }
        self.au_large += duree;
        if self.au_large < self.patience {
            return false;
        }
        (self.au_large, self.revenue, self.presente) = (0.0, 0.0, d);
        true
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Une machine dont le GPU prend `fixe` et, à pleine définition, `points` de plus [ms]. Rend les changements et la dernière cadence.
    fn jouer(s: &mut Souplesse, secondes: f64, fixe: f64, points: f64, processeur: f64) -> (u32, f64) {
        let (mut t, mut changements, mut cadence) = (0.0, 0, 0.0);
        while t < secondes {
            let gpu = (fixe + points * s.presente * s.presente) / 1000.0;
            // Écran de 120 hertz, et jamais plus d'une image sur quatre retenue.
            let periode = ((gpu.max(processeur / 1000.0) * 120.0).ceil() / 120.0).max(1.0 / 120.0);
            cadence = 1.0 / periode;
            t += periode;
            changements += u32::from(s.noter(gpu, periode));
        }
        (changements, cadence)
    }
    fn neuve() -> Souplesse {
        let mut s = Souplesse::new();
        s.regler(0.66);
        s
    }

    /// Au-dessus de trente, rien ne bouge, même à trente-cinq.
    #[test]
    fn rien_ne_cede_au_dessus_de_trente() {
        for points in [5.0, 30.0, 45.0, 55.0] {
            let mut s = neuve();
            let (n, cadence) = jouer(&mut s, 60.0, 3.0, points, 2.0);
            assert!(
                cadence >= 30.0 && n == 0 && !s.allegee(),
                "{points} : {cadence}, {n}"
            );
        }
    }

    #[test]
    fn elle_cede_juste_ce_qu_il_faut_et_revient() {
        let mut s = neuve();
        // Quarante-trois millisecondes à 66 % : vingt-trois images par seconde.
        let (_, cadence) = jouer(&mut s, 3.0, 3.0, 92.0, 2.0);
        assert!(cadence >= 30.0 && s.allegee(), "{cadence} à {}", s.presente);
        assert!(s.presente > 0.5, "{}", s.presente);
        // Le lourd passage fini, la définition du joueur, exactement.
        jouer(&mut s, 12.0, 3.0, 30.0, 2.0);
        assert!(!s.allegee() && s.definition() == 0.66);
    }

    /// Une charge qui ne change pas : la définition se pose, elle ne bat pas.
    #[test]
    fn elle_ne_bat_pas() {
        for i in 0..40 {
            let points = 50.0 + 3.0 * f64::from(i);
            let mut s = neuve();
            jouer(&mut s, 10.0, 3.0, points, 2.0);
            let (n, cadence) = jouer(&mut s, 120.0, 3.0, points, 2.0);
            assert_eq!(n, 0, "{points} ms : {cadence} à {}", s.presente);
            assert!(cadence >= 30.0 || s.presente == AU_MOINS, "{points} ms");
        }
    }

    /// Le ralenti qui ne vient pas du GPU ne coûte pas de finesse, et l'arrêt du joueur s'applique aussitôt.
    #[test]
    fn elle_ne_cede_ni_au_processeur_ni_au_joueur() {
        let mut s = neuve();
        assert_eq!(jouer(&mut s, 20.0, 3.0, 20.0, 60.0).0, 0);
        jouer(&mut s, 5.0, 3.0, 150.0, 2.0);
        assert!(s.allegee());
        s.regler(0.66);
        assert!(s.allegee(), "un réglage qui ne change pas ne remet rien en cause");
        s.regler(0.8);
        assert!(!s.allegee() && s.definition() == 0.8);
        // Déjà au plus bas, rien à céder.
        s.regler(0.5);
        assert_eq!(jouer(&mut s, 20.0, 3.0, 400.0, 2.0).0, 0);
    }
}
