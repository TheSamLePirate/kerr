use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use kerr_mesures::identite::Nom;
use kerr_mesures::temps::{Duree, Instant, Simulation};

use crate::catalogue::Permission;
use crate::ordre::{Auteur, IdOrdre, IdSession, Ordre};
use crate::refus::Refus;

#[derive(Clone, Debug, PartialEq)]
pub enum Nature {
    OrdreAccepte(Arc<Ordre>),
    OrdreRefuse(Refus),
    OrdreDiffere {
        a: Instant<Simulation>,
    },
    OrdreAnnule,
    /// Effet déclaré par une contribution (code stable).
    Effet {
        entite: Nom,
        code: &'static str,
    },
    /// Remplacement des droits d'un auteur : la relecture le rejoue.
    DroitsAccordes {
        auteur: Auteur,
        permissions: Arc<BTreeSet<Permission>>,
    },
    /// Un axe change de valeur. Un renouvellement à l'identique n'est pas noté.
    AxeTenu {
        auteur: Auteur,
        cible: Nom,
        axe: &'static str,
        valeur: f64,
    },
    AxeLache {
        auteur: Auteur,
        cible: Nom,
        axe: &'static str,
    },
    /// Une contribution a annoncé un événement hors du pas proposé : il est ignoré.
    EvenementHorsPas(Nom),
    EntiteInscrite(Nom),
    EntiteRetiree(Nom),
    RetardAbandonne(Duree),
    /// Fin d'un pas demandé par l'hôte, qui peut tomber hors de la grille.
    PasExplicite,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Evenement {
    pub session: IdSession,
    pub numero: u64,
    pub instant: Instant<Simulation>,
    /// Ordre à l'origine de l'événement.
    pub cause: Option<IdOrdre>,
    pub nature: Nature,
}

/// Des événements ont quitté le tampon avant d'être lus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lacune {
    pub premier_disponible: u64,
}

/// Tampon borné d'événements numérotés sans trou. Un lecteur en retard l'apprend, il ne lit pas une suite tronquée.
#[derive(Clone, Debug)]
pub struct Journal {
    session: IdSession,
    capacite: usize,
    suivant: u64,
    evenements: VecDeque<Evenement>,
}

impl Journal {
    pub(crate) fn new(session: IdSession, capacite: usize) -> Self {
        Self {
            session,
            capacite,
            suivant: 0,
            evenements: VecDeque::new(),
        }
    }

    pub(crate) fn noter(&mut self, instant: Instant<Simulation>, cause: Option<IdOrdre>, nature: Nature) {
        if self.evenements.len() == self.capacite {
            self.evenements.pop_front();
        }
        self.evenements.push_back(Evenement {
            session: self.session,
            numero: self.suivant,
            instant,
            cause,
            nature,
        });
        self.suivant += 1;
    }

    /// Numéro que portera le prochain événement.
    pub fn suivant(&self) -> u64 {
        self.suivant
    }

    /// Événements à partir de `numero`.
    pub fn depuis(&self, numero: u64) -> Result<impl Iterator<Item = &Evenement>, Lacune> {
        let premier = self.suivant - self.evenements.len() as u64;
        if numero < premier {
            return Err(Lacune {
                premier_disponible: premier,
            });
        }
        Ok(self.evenements.iter().skip((numero - premier) as usize))
    }
}
