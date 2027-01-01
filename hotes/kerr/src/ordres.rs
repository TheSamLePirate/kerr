//! Ce que TARS a compris, en train de se faire : un ordre à la fois, chacun après l'arrivée du précédent.

use std::collections::VecDeque;

use kerr_tars::Ordre;

#[derive(Debug, Default)]
pub struct Ordres {
    file: VecDeque<Ordre>,
    /// La partie d'avant la dernière phrase qui l'a changée.
    avant: Option<Vec<u8>>,
    /// Dernière phrase écrite, pour la reprendre.
    pub derniere: String,
}

impl Ordres {
    pub fn en_cours(&self) -> bool {
        !self.file.is_empty()
    }

    /// `avant` : la partie telle qu'elle est maintenant. Une phrase remplace ce qui restait de la précédente.
    pub fn recevoir(&mut self, ordres: Vec<Ordre>, avant: impl FnOnce() -> Vec<u8>) {
        if ordres.iter().any(change_la_partie) {
            self.avant = Some(avant());
        }
        self.file = ordres.into();
    }

    /// L'ordre suivant, si le monde est prêt à le recevoir.
    pub fn suivant(&mut self, pret: bool) -> Option<Ordre> {
        if pret { self.file.pop_front() } else { None }
    }

    /// La personne reprend la main. Vrai : il restait quelque chose à faire.
    pub fn interrompre(&mut self) -> bool {
        let restait = self.en_cours();
        self.file.clear();
        restait
    }

    /// La partie à remettre, une seule fois.
    pub fn annuler(&mut self) -> Option<Vec<u8>> {
        self.file.clear();
        self.avant.take()
    }
}

/// Un retour en arrière ne défait que la partie : une photo prise reste prise.
fn change_la_partie(o: &Ordre) -> bool {
    matches!(
        o,
        Ordre::Jeu(..) | Ordre::Heure(_) | Ordre::Jour(..) | Ordre::Partir(..) | Ordre::Rouvrir
    )
}

#[cfg(test)]
mod essais {
    use super::*;
    use kerr_jeu::commande::Commande;

    #[test]
    fn un_ordre_apres_l_autre_et_un_retour() {
        let pause = || Ordre::Jeu(Commande::Pause(true), None);
        let mut o = Ordres::default();
        assert_eq!((o.suivant(true), o.annuler()), (None, None));
        o.recevoir(vec![pause(), Ordre::Photo], || vec![1]);
        // Tant que la caméra voyage, rien ne part.
        assert_eq!(o.suivant(false), None);
        assert_eq!(o.suivant(true), Some(pause()));
        assert!(o.en_cours());
        // Une photo seule ne change pas le point de retour.
        o.recevoir(vec![Ordre::Photo], || vec![2]);
        assert_eq!(o.suivant(true), Some(Ordre::Photo));
        assert!(!o.interrompre());
        assert_eq!((o.annuler(), o.annuler()), (Some(vec![1]), None));
        // Reprendre la main oublie la suite.
        o.recevoir(vec![pause(), pause()], || vec![3]);
        assert!(o.interrompre() && !o.en_cours());
        assert_eq!(o.suivant(true), None);
    }
}
