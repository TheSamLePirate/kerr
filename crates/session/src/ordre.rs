use std::collections::BTreeMap;

use kerr_mesures::identite::{Generation, Nom};
use kerr_mesures::releve::{Empreinte, Puits};
use kerr_mesures::temps::{DateUtc, Instant, Simulation};
use kerr_mesures::unite::Unite;

use crate::refus::Refus;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IdSession(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Canal {
    Joueur,
    Crew,
    Tars,
    Automatisation,
}

impl Canal {
    /// Un automate doit déclarer la génération d'autorité sous laquelle il agit : la coupure du joueur la périme.
    pub fn est_automate(self) -> bool {
        matches!(self, Self::Tars | Self::Automatisation)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Auteur {
    pub canal: Canal,
    pub nom: Nom,
}

/// Identité d'un ordre. Renvoyer le même ordre rend le même résultat sans répéter ses effets.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IdOrdre {
    pub auteur: Auteur,
    pub numero: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Valeur {
    Nombre(f64, Unite),
    Texte(String),
    Booleen(bool),
    Date(DateUtc),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub cible: Nom,
    pub nom: String,
    pub version: u16,
    pub arguments: BTreeMap<String, Valeur>,
}

impl Action {
    pub fn new(cible: &Nom, nom: &str) -> Self {
        Self {
            cible: cible.clone(),
            nom: nom.to_owned(),
            version: 1,
            arguments: BTreeMap::new(),
        }
    }
    pub fn avec(mut self, argument: &str, valeur: Valeur) -> Self {
        self.arguments.insert(argument.to_owned(), valeur);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quand {
    Maintenant,
    A(Instant<Simulation>),
}

/// Générations sous lesquelles l'ordre a été préparé.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Attendu {
    pub monde: Option<Generation>,
    pub autorite: Option<Generation>,
}

/// Une ou plusieurs actions, engagées ensemble ou pas du tout.
#[derive(Clone, Debug, PartialEq)]
pub struct Ordre {
    pub id: IdOrdre,
    pub session: IdSession,
    pub actions: Vec<Action>,
    pub quand: Quand,
    /// Dernier instant accepté où l'ordre peut encore s'engager.
    pub expire: Option<Instant<Simulation>>,
    pub attendu: Attendu,
}

impl Ordre {
    pub(crate) fn empreinte(&self) -> Empreinte {
        let mut e = Empreinte::default();
        e.entier("session", self.session.0.into());
        match self.quand {
            Quand::Maintenant => e.texte("quand", "maintenant"),
            Quand::A(t) => e.entier("quand", t.depuis_origine().en_flicks()),
        }
        if let Some(t) = self.expire {
            e.entier("expire", t.depuis_origine().en_flicks());
        }
        for (champ, g) in [("monde", self.attendu.monde), ("autorite", self.attendu.autorite)] {
            if let Some(g) = g {
                e.entier(champ, g.0.into());
            }
        }
        for a in &self.actions {
            e.texte("cible", a.cible.as_str());
            e.texte("action", &a.nom);
            e.entier("version", a.version.into());
            for (nom, v) in &a.arguments {
                match v {
                    Valeur::Nombre(x, u) => {
                        e.reel(nom, *x);
                        e.entier("unite", *u as i128);
                    }
                    Valeur::Texte(t) => e.texte(nom, t),
                    Valeur::Booleen(b) => e.booleen(nom, *b),
                    Valeur::Date(d) => e.texte(nom, &format!("{d:?}")),
                }
            }
        }
        e
    }
}

/// Sort d'un ordre.
#[derive(Clone, Debug, PartialEq)]
pub enum Issue {
    Accepte { a: Instant<Simulation> },
    Differe { a: Instant<Simulation> },
    Refuse(Refus),
    Annule,
}
