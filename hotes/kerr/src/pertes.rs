//! Pertes du GPU rapprochées : au-delà d'un petit nombre, recommencer ne sert plus à rien et le joueur doit le savoir.

use kerr_mesures::temps::{Duree, Instant, Monotone};

const FENETRE: Duree = Duree::secondes(60);
const MAX: usize = 3;

#[derive(Debug, Default)]
pub struct Pertes(Vec<Instant<Monotone>>);

impl Pertes {
    /// Note une perte. Faux : trop de pertes en une minute, mieux vaut s'arrêter et l'expliquer.
    pub fn noter(&mut self, ici: Instant<Monotone>) -> bool {
        self.0.retain(|&t| ici - t < FENETRE);
        self.0.push(ici);
        self.0.len() <= MAX
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn des_pertes_rapprochees_arretent() {
        let zero = Instant::<Monotone>::ORIGINE;
        let mut p = Pertes::default();
        // Une perte toutes les quarante secondes : le jeu reprend toujours.
        assert!((0..20).all(|i| p.noter(zero + Duree::secondes(40 * i))));
        // Une toutes les dix secondes : la quatrième est de trop.
        let mut p = Pertes::default();
        let suite: Vec<bool> = (0..4).map(|i| p.noter(zero + Duree::secondes(10 * i))).collect();
        assert_eq!(suite, [true, true, true, false]);
    }
}
