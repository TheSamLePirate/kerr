use kerr_mesures::unite::Dimension;

/// Ce que l'auteur d'un ordre refusé peut faire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NatureRefus {
    /// L'ordre ne peut pas aboutir tel quel.
    Impossible,
    /// Une donnée manque encore : le même ordre peut aboutir plus tard.
    EnAttente,
    /// L'auteur doit choisir entre plusieurs suites.
    ChoixNecessaire,
}

/// Raison d'un refus. La même pour le joueur, TARS, Crew et l'automatisation. Un refus ne change aucun état.
#[derive(Clone, Debug, PartialEq)]
pub enum Refus {
    MauvaiseSession,
    OrdreVide,
    CibleInconnue(String),
    ActionInconnue(String),
    AxeInconnu(String),
    VersionInconnue {
        action: String,
        connue: u16,
    },
    ArgumentManquant(&'static str),
    ArgumentInconnu(String),
    GenreIncorrect(&'static str),
    DimensionIncorrecte {
        argument: &'static str,
        attendue: Dimension,
    },
    /// Bornes en unités SI.
    HorsBornes {
        argument: &'static str,
        min: f64,
        max: f64,
    },
    ChoixInconnu {
        argument: &'static str,
        choix: &'static [&'static str],
    },
    PermissionAbsente,
    /// Le monde a changé depuis la préparation de l'ordre.
    GenerationPerimee,
    /// Les automatismes ont été coupés depuis, ou l'automate n'a pas déclaré sa génération.
    AutoriteRevoquee,
    Expire,
    InstantPasse,
    FilePleine,
    /// Même identifiant, contenu différent.
    IdentifiantReutilise,
    /// Ordre plus ancien que la mémoire des résultats : son sort n'est plus connu, il n'est pas rejoué.
    OrdreOublie,
    /// Refus propre à une famille : code stable, traduit par l'interface.
    Domaine {
        code: &'static str,
        nature: NatureRefus,
        options: Vec<&'static str>,
    },
}

impl Refus {
    pub fn impossible(code: &'static str) -> Self {
        Self::Domaine {
            code,
            nature: NatureRefus::Impossible,
            options: Vec::new(),
        }
    }
    pub fn en_attente(code: &'static str) -> Self {
        Self::Domaine {
            code,
            nature: NatureRefus::EnAttente,
            options: Vec::new(),
        }
    }
    pub fn choix(code: &'static str, options: Vec<&'static str>) -> Self {
        Self::Domaine {
            code,
            nature: NatureRefus::ChoixNecessaire,
            options,
        }
    }
    pub fn nature(&self) -> NatureRefus {
        match self {
            Self::Domaine { nature, .. } => *nature,
            Self::FilePleine => NatureRefus::EnAttente,
            _ => NatureRefus::Impossible,
        }
    }
}
