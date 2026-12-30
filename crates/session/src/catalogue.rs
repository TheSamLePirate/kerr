use std::collections::BTreeMap;

use kerr_mesures::temps::DateUtc;
use kerr_mesures::unite::Dimension;

use crate::ordre::{Action, Valeur};
use crate::refus::Refus;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Permission {
    /// Pause et vitesse du temps.
    Temps,
    /// Date et contenu du monde.
    Monde,
    Pilotage,
    /// Coupure des automatismes.
    Securite,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Genre {
    /// Bornes incluses, en unités SI.
    Nombre {
        dimension: Dimension,
        min: f64,
        max: f64,
    },
    Choix(&'static [&'static str]),
    Booleen,
    Date,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parametre {
    pub nom: &'static str,
    pub genre: Genre,
    pub requis: bool,
}

/// Schéma d'une action. Interface, TARS, Crew et automatisation lisent tous cette description.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DescripteurAction {
    pub nom: &'static str,
    pub version: u16,
    pub permission: Permission,
    pub parametres: &'static [Parametre],
}

#[derive(Clone, Debug, PartialEq)]
enum ValeurSi {
    Nombre(f64),
    Choix(&'static str),
    Booleen(bool),
    Date(DateUtc),
}

/// Arguments validés : nombres finis, en unités SI, dans leurs bornes.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Arguments(BTreeMap<&'static str, ValeurSi>);

impl Arguments {
    pub fn nombre(&self, nom: &str) -> Option<f64> {
        match self.0.get(nom)? {
            ValeurSi::Nombre(x) => Some(*x),
            _ => None,
        }
    }
    pub fn choix(&self, nom: &str) -> Option<&'static str> {
        match self.0.get(nom)? {
            ValeurSi::Choix(c) => Some(c),
            _ => None,
        }
    }
    pub fn booleen(&self, nom: &str) -> Option<bool> {
        match self.0.get(nom)? {
            ValeurSi::Booleen(b) => Some(*b),
            _ => None,
        }
    }
    pub fn date(&self, nom: &str) -> Option<DateUtc> {
        match self.0.get(nom)? {
            ValeurSi::Date(d) => Some(*d),
            _ => None,
        }
    }
}

pub(crate) fn trouver<'a>(
    catalogue: &'a [DescripteurAction],
    action: &Action,
) -> Result<&'a DescripteurAction, Refus> {
    let d = catalogue
        .iter()
        .find(|d| d.nom == action.nom)
        .ok_or_else(|| Refus::ActionInconnue(action.nom.clone()))?;
    if d.version == action.version {
        Ok(d)
    } else {
        Err(Refus::VersionInconnue {
            action: action.nom.clone(),
            connue: d.version,
        })
    }
}

impl DescripteurAction {
    pub(crate) fn valider(&self, action: &Action) -> Result<Arguments, Refus> {
        if let Some(nom) = action
            .arguments
            .keys()
            .find(|n| self.parametres.iter().all(|p| p.nom != **n))
        {
            return Err(Refus::ArgumentInconnu(nom.clone()));
        }
        let mut valides = BTreeMap::new();
        for p in self.parametres {
            match action.arguments.get(p.nom) {
                Some(v) => {
                    valides.insert(p.nom, p.convertir(v)?);
                }
                None if p.requis => return Err(Refus::ArgumentManquant(p.nom)),
                None => {}
            }
        }
        Ok(Arguments(valides))
    }
}

impl Parametre {
    fn convertir(&self, v: &Valeur) -> Result<ValeurSi, Refus> {
        match (self.genre, v) {
            (Genre::Nombre { dimension, min, max }, Valeur::Nombre(x, u)) => {
                if u.dimension() != dimension {
                    return Err(Refus::DimensionIncorrecte {
                        argument: self.nom,
                        attendue: dimension,
                    });
                }
                let si = u.vers_si(*x);
                // NaN échoue aussi à cette comparaison.
                if (min..=max).contains(&si) {
                    Ok(ValeurSi::Nombre(si))
                } else {
                    Err(Refus::HorsBornes {
                        argument: self.nom,
                        min,
                        max,
                    })
                }
            }
            (Genre::Choix(choix), Valeur::Texte(t)) => choix
                .iter()
                .find(|c| **c == t)
                .map(|c| ValeurSi::Choix(c))
                .ok_or(Refus::ChoixInconnu {
                    argument: self.nom,
                    choix,
                }),
            (Genre::Booleen, Valeur::Booleen(b)) => Ok(ValeurSi::Booleen(*b)),
            (Genre::Date, Valeur::Date(d)) => Ok(ValeurSi::Date(*d)),
            _ => Err(Refus::GenreIncorrect(self.nom)),
        }
    }
}
