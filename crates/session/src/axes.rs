//! Axes continus : manche, manette des gaz, translation. Une tenue a un auteur, des bornes et une échéance.

use std::collections::BTreeMap;

use kerr_mesures::identite::{Generation, Nom};
use kerr_mesures::releve::Puits;
use kerr_mesures::temps::{Duree, Instant, Simulation};

use crate::catalogue::Permission;
use crate::ordre::{Auteur, Canal, IdSession};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DescripteurAxe {
    pub nom: &'static str,
    pub min: f64,
    pub max: f64,
    /// Valeur lue quand personne ne tient l'axe.
    pub neutre: f64,
    pub permission: Permission,
    /// Durée simulée pendant laquelle une tenue vaut sans être renouvelée. Au-delà, l'axe revient au neutre :
    /// une manette débranchée ou un lien perdu ne laisse pas un manche au bord.
    pub expiration: Duree,
}

/// Demande de tenue. `valeur: None` lâche l'axe.
#[derive(Clone, Debug, PartialEq)]
pub struct Tenue {
    pub session: IdSession,
    pub auteur: Auteur,
    pub cible: Nom,
    pub axe: String,
    pub valeur: Option<f64>,
    /// Obligatoire pour un automate, comme pour un ordre.
    pub autorite: Option<Generation>,
}

/// Ce qu'une contribution lit sur un de ses axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Commande {
    pub valeur: f64,
    /// Qui tient l'axe. Une aide se retire quand c'est le joueur.
    pub source: Option<Canal>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Prise {
    valeur: f64,
    /// Rang d'arrivée : à priorité égale, la dernière tenue l'emporte.
    rang: u64,
    /// `None` pendant une relecture : les échéances y viennent du journal.
    echeance: Option<Instant<Simulation>>,
}

type ParAuteur = BTreeMap<Auteur, Prise>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Axes {
    prises: BTreeMap<Nom, BTreeMap<&'static str, ParAuteur>>,
    rang: u64,
}

/// Une prise retirée : cible, axe, auteur.
pub(crate) type Lachee = (Nom, &'static str, Auteur);

/// La main du joueur passe avant celle de l'équipage, et toutes deux avant un automate.
fn priorite(canal: Canal) -> u8 {
    match canal {
        Canal::Joueur => 2,
        Canal::Crew => 1,
        Canal::Tars | Canal::Automatisation => 0,
    }
}

impl Axes {
    /// Rend `true` si la valeur tenue change : un simple renouvellement n'est pas un événement.
    pub fn tenir(
        &mut self,
        cible: &Nom,
        axe: &'static str,
        auteur: &Auteur,
        valeur: f64,
        echeance: Option<Instant<Simulation>>,
    ) -> bool {
        let prises = self
            .prises
            .entry(cible.clone())
            .or_default()
            .entry(axe)
            .or_default();
        if let Some(p) = prises
            .get_mut(auteur)
            .filter(|p| p.valeur.to_bits() == valeur.to_bits())
        {
            p.echeance = echeance;
            return false;
        }
        self.rang += 1;
        prises.insert(
            auteur.clone(),
            Prise {
                valeur,
                rang: self.rang,
                echeance,
            },
        );
        true
    }

    /// Retire les prises visées et les rend, dans un ordre fixe.
    pub fn lacher(&mut self, vise: impl Fn(&Nom, &'static str, &Auteur) -> bool) -> Vec<Lachee> {
        self.retirer(|cible, axe, auteur, _| vise(cible, axe, auteur))
    }

    pub fn expirer(&mut self, maintenant: Instant<Simulation>) -> Vec<Lachee> {
        self.retirer(|_, _, _, p| p.echeance.is_some_and(|e| e <= maintenant))
    }

    fn retirer(&mut self, vise: impl Fn(&Nom, &'static str, &Auteur, &Prise) -> bool) -> Vec<Lachee> {
        let mut lachees = Vec::new();
        for (cible, axes) in &mut self.prises {
            for (axe, prises) in axes.iter_mut() {
                prises.retain(|auteur, p| {
                    let part = vise(cible, axe, auteur, p);
                    if part {
                        lachees.push((cible.clone(), *axe, auteur.clone()));
                    }
                    !part
                });
            }
            axes.retain(|_, p| !p.is_empty());
        }
        self.prises.retain(|_, a| !a.is_empty());
        lachees
    }

    pub fn sans_echeance(&mut self) {
        self.prises
            .values_mut()
            .flat_map(BTreeMap::values_mut)
            .flat_map(BTreeMap::values_mut)
            .for_each(|p| {
                p.echeance = None;
            });
    }

    pub fn lire(&self, cible: &Nom, d: &DescripteurAxe) -> Commande {
        self.prises
            .get(cible)
            .and_then(|a| a.get(d.nom))
            .and_then(|p| p.iter().max_by_key(|(a, p)| (priorite(a.canal), p.rang)))
            .map_or(
                Commande {
                    valeur: d.neutre,
                    source: None,
                },
                |(a, p)| Commande {
                    valeur: p.valeur,
                    source: Some(a.canal),
                },
            )
    }

    /// Toutes les prises, de la plus ancienne à la plus récente.
    pub fn par_rang(&self) -> Vec<(Nom, &'static str, Auteur, f64)> {
        let mut prises = Vec::new();
        for (cible, axes) in &self.prises {
            for (axe, auteurs) in axes {
                for (auteur, p) in auteurs {
                    prises.push((p.rang, (cible.clone(), *axe, auteur.clone(), p.valeur)));
                }
            }
        }
        prises.sort_by_key(|p| p.0);
        prises.into_iter().map(|p| p.1).collect()
    }

    /// Dans l'ordre d'arrivée : c'est lui qui départage deux auteurs, pas le numéro interne.
    pub fn decrire(&self, p: &mut dyn Puits) {
        for (cible, axe, auteur, valeur) in self.par_rang() {
            p.texte("axe", &format!("{cible} {axe} {auteur:?}"));
            p.reel("axe.valeur", valeur);
        }
    }

    /// Les échéances ne sont pas dans l'état accepté : elles dépendent du dernier renouvellement reçu.
    pub fn decrire_echeances(&self, p: &mut dyn Puits) {
        for prise in self
            .prises
            .values()
            .flat_map(BTreeMap::values)
            .flat_map(BTreeMap::values)
        {
            p.entier(
                "axe.echeance",
                prise.echeance.map_or(-1, |e| e.depuis_origine().en_flicks()),
            );
        }
    }
}
