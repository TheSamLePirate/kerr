//! L'accueil : ce que le jeu propose au lancement, et dès qu'on appuie sur Échap. Il ne sait rien de l'écran et ne change rien lui-même :
//! il rend un choix, que l'application exécute. Le monde continue derrière lui, intact.

/// Un endroit d'où partir.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Depart {
    /// Une scène, par son nom.
    Scene(String),
    /// Une vue notée, par son fichier.
    Vue(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choix {
    /// Ferme l'accueil : le monde qu'on voit derrière.
    Continuer,
    /// Rouvre la partie sauvegardée.
    Rouvrir,
    Partir(Depart),
    Sauvegarder,
    Reglages,
    Aide,
    PleinEcran,
    Quitter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Geste {
    Monter,
    Descendre,
    Valider,
    Retour,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ligne {
    Faire(Choix),
    Departs,
    Revenir,
}

/// Ce qui change d'une ouverture à l'autre.
#[derive(Clone, Debug, Default)]
pub struct Etat {
    /// Le joueur est déjà parti : on revient à sa partie, et elle peut se sauvegarder.
    pub commencee: bool,
    /// Une sauvegarde existe.
    pub sauvegarde: bool,
    /// Titre et endroit, dans l'ordre à montrer.
    pub departs: Vec<(String, Depart)>,
}

#[derive(Clone, Debug)]
pub struct Accueil {
    etat: Etat,
    aux_departs: bool,
    rang: usize,
}

impl Accueil {
    pub fn new(etat: Etat) -> Self {
        Self {
            etat,
            aux_departs: false,
            rang: 0,
        }
    }

    fn lignes(&self) -> Vec<(&str, Ligne)> {
        if self.aux_departs {
            return self
                .etat
                .departs
                .iter()
                .map(|(t, d)| (t.as_str(), Ligne::Faire(Choix::Partir(d.clone()))))
                .chain([("Retour", Ligne::Revenir)])
                .collect();
        }
        let e = &self.etat;
        let mut l = vec![(
            if e.commencee { "Reprendre" } else { "Commencer ici" },
            Ligne::Faire(Choix::Continuer),
        )];
        if !e.departs.is_empty() {
            l.push(("Choisir un départ", Ligne::Departs));
        }
        if e.commencee {
            l.push(("Sauvegarder", Ligne::Faire(Choix::Sauvegarder)));
        }
        if e.sauvegarde {
            l.push(("Rouvrir la sauvegarde", Ligne::Faire(Choix::Rouvrir)));
        }
        l.extend(
            [
                ("Régler l'image", Choix::Reglages),
                ("Touches", Choix::Aide),
                ("Plein écran", Choix::PleinEcran),
                ("Quitter", Choix::Quitter),
            ]
            .map(|(t, c)| (t, Ligne::Faire(c))),
        );
        l
    }

    /// Ce qui s'affiche : les lignes, et le rang de la choisie.
    pub fn montrer(&self) -> (Vec<String>, usize) {
        (self.lignes().iter().map(|l| l.0.to_owned()).collect(), self.rang)
    }

    /// Le pointeur est sur cette ligne.
    pub fn viser(&mut self, rang: usize) {
        if rang < self.lignes().len() {
            self.rang = rang;
        }
    }

    /// Une sauvegarde vient d'être écrite. La ligne en plus se place sous celle qu'on vient de choisir : rien ne glisse sous la main.
    pub fn sauvee(&mut self) {
        self.etat.sauvegarde = true;
    }

    pub fn geste(&mut self, g: Geste) -> Option<Choix> {
        let n = self.lignes().len();
        match g {
            Geste::Monter => self.rang = (self.rang + n - 1) % n,
            Geste::Descendre => self.rang = (self.rang + 1) % n,
            Geste::Retour if !self.aux_departs => return Some(Choix::Continuer),
            Geste::Retour => self.revenir(),
            Geste::Valider => match self.lignes().swap_remove(self.rang).1 {
                Ligne::Faire(c) => return Some(c),
                Ligne::Departs => (self.aux_departs, self.rang) = (true, 0),
                Ligne::Revenir => self.revenir(),
            },
        }
        None
    }

    fn revenir(&mut self) {
        self.aux_departs = false;
        self.rang = self
            .lignes()
            .iter()
            .position(|l| l.1 == Ligne::Departs)
            .unwrap_or(0);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    fn etats() -> Vec<Etat> {
        let departs = vec![
            ("Toulon".into(), Depart::Scene("toulon".into())),
            ("Le soir".into(), Depart::Vue("soir.txt".into())),
        ];
        (0..8)
            .map(|i| Etat {
                commencee: i & 1 != 0,
                sauvegarde: i & 2 != 0,
                departs: if i & 4 != 0 { departs.clone() } else { Vec::new() },
            })
            .collect()
    }

    /// Toutes les places où l'on peut se trouver : chaque choix s'atteint, une ligne est toujours choisie, et Échap ramène au monde en
    /// deux fois au plus.
    #[test]
    fn de_partout_on_sort_et_on_peut_tout_choisir() {
        const GESTES: [Geste; 4] = [Geste::Monter, Geste::Descendre, Geste::Valider, Geste::Retour];
        for e in etats() {
            let mut vues = HashSet::new();
            let mut choix = Vec::new();
            let mut file = VecDeque::from([Accueil::new(e.clone())]);
            while let Some(a) = file.pop_front() {
                if !vues.insert((a.aux_departs, a.rang)) {
                    continue;
                }
                let (lignes, rang) = a.montrer();
                assert!(rang < lignes.len(), "{e:?}");
                let mut b = a.clone();
                let sortie = b.geste(Geste::Retour).or_else(|| b.geste(Geste::Retour));
                assert_eq!(sortie, Some(Choix::Continuer), "{e:?}");
                for g in GESTES {
                    let mut b = a.clone();
                    match b.geste(g) {
                        Some(c) => choix.push(c),
                        None => file.push_back(b),
                    }
                }
            }
            let peut = |c: &Choix| choix.contains(c);
            for c in [
                Choix::Continuer,
                Choix::Reglages,
                Choix::Aide,
                Choix::PleinEcran,
                Choix::Quitter,
            ] {
                assert!(peut(&c), "{c:?} : {e:?}");
            }
            // Rien ne se propose qui ne puisse se faire.
            assert_eq!(peut(&Choix::Sauvegarder), e.commencee);
            assert_eq!(peut(&Choix::Rouvrir), e.sauvegarde);
            for (_, d) in &e.departs {
                assert!(peut(&Choix::Partir(d.clone())));
            }
        }
    }

    /// Entrée, appuyée trop vite à l'ouverture, ne perd rien : la première ligne garde toujours le monde où l'on est.
    #[test]
    fn la_premiere_ligne_ne_change_rien() {
        for e in etats() {
            assert_eq!(Accueil::new(e).geste(Geste::Valider), Some(Choix::Continuer));
        }
    }

    #[test]
    fn sauvegarder_ne_deplace_pas_le_choix() {
        let mut a = Accueil::new(Etat {
            commencee: true,
            ..Etat::default()
        });
        a.geste(Geste::Descendre);
        assert_eq!(a.geste(Geste::Valider), Some(Choix::Sauvegarder));
        a.sauvee();
        assert_eq!(a.geste(Geste::Valider), Some(Choix::Sauvegarder));
        a.geste(Geste::Descendre);
        assert_eq!(a.geste(Geste::Valider), Some(Choix::Rouvrir));
        // Un pointeur hors des lignes ne choisit rien.
        a.viser(99);
        assert_eq!(a.geste(Geste::Valider), Some(Choix::Rouvrir));
    }
}
