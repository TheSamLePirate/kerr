//! Suivi d'un ordre, de sa réception à l'image qui en montre l'effet.
//!
//! La clé est l'identité de l'ordre : le même identifiant sert du geste à l'écran. Tampons bornés, rien ne sort de
//! la machine, aucun contenu d'ordre n'est gardé.

use std::collections::{BTreeMap, VecDeque};

use kerr_mesures::temps::{Duree, Instant, Monotone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ouverte {
    rang: u64,
    recu: Instant<Monotone>,
    /// Numéro d'événement de l'engagement, et son heure.
    engage: Option<(u64, Instant<Monotone>)>,
}

/// Parcours complet d'un ordre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parcours<K> {
    pub cle: K,
    pub recu: Instant<Monotone>,
    pub engage: Instant<Monotone>,
    pub presente: Instant<Monotone>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Latences {
    pub nombre: usize,
    pub mediane: Duree,
    pub p95: Duree,
    pub p99: Duree,
    pub max: Duree,
}

#[derive(Clone, Debug)]
pub struct Traces<K> {
    capacite: usize,
    rang: u64,
    ouvertes: BTreeMap<K, Ouverte>,
    closes: VecDeque<Parcours<K>>,
    /// Ordres jamais présentés, sortis du tampon.
    perdues: u64,
}

impl<K: Ord + Clone> Traces<K> {
    pub fn new(capacite: usize) -> Self {
        Self {
            capacite,
            rang: 0,
            ouvertes: BTreeMap::new(),
            closes: VecDeque::new(),
            perdues: 0,
        }
    }

    /// Première réception. Une répétition du même ordre ne remet pas le compteur à zéro.
    pub fn recevoir(&mut self, cle: K, t: Instant<Monotone>) {
        if self.ouvertes.contains_key(&cle) {
            return;
        }
        if self.ouvertes.len() >= self.capacite {
            let ancienne = self
                .ouvertes
                .iter()
                .min_by_key(|(_, o)| o.rang)
                .map(|(k, _)| k.clone());
            if let Some(k) = ancienne {
                self.ouvertes.remove(&k);
                self.perdues += 1;
            }
        }
        self.ouvertes.insert(
            cle,
            Ouverte {
                rang: self.rang,
                recu: t,
                engage: None,
            },
        );
        self.rang += 1;
    }

    /// L'ordre a pris effet : `evenement` est son numéro au journal de la session.
    pub fn engager(&mut self, cle: &K, evenement: u64, t: Instant<Monotone>) {
        if let Some(o) = self.ouvertes.get_mut(cle).filter(|o| o.engage.is_none()) {
            o.engage = Some((evenement, t));
        }
    }

    /// Refusé ou annulé : aucun effet n'est attendu à l'écran.
    pub fn abandonner(&mut self, cle: &K) {
        self.ouvertes.remove(cle);
    }

    /// Une image est affichée. Elle montre un instantané qui contient tous les événements avant `evenements`.
    pub fn presenter(&mut self, evenements: u64, t: Instant<Monotone>) {
        let montres: Vec<K> = self
            .ouvertes
            .iter()
            .filter(|(_, o)| o.engage.is_some_and(|e| e.0 < evenements))
            .map(|(k, _)| k.clone())
            .collect();
        for cle in montres {
            if let Some(Ouverte {
                recu,
                engage: Some((_, engage)),
                ..
            }) = self.ouvertes.remove(&cle)
            {
                if self.closes.len() >= self.capacite {
                    self.closes.pop_front();
                }
                self.closes.push_back(Parcours {
                    cle,
                    recu,
                    engage,
                    presente: t,
                });
            }
        }
    }

    pub fn parcours(&self) -> impl Iterator<Item = &Parcours<K>> {
        self.closes.iter()
    }
    pub fn en_cours(&self) -> usize {
        self.ouvertes.len()
    }
    pub fn perdues(&self) -> u64 {
        self.perdues
    }

    /// De la réception à l'image, sur les parcours gardés. Rang le plus proche, sans interpolation.
    pub fn latences(&self) -> Option<Latences> {
        let mut d: Vec<Duree> = self.closes.iter().map(|p| p.presente - p.recu).collect();
        d.sort();
        let rang = |centiemes: usize| d[(d.len() * centiemes).div_ceil(100).max(1) - 1];
        let max = *d.last()?;
        Some(Latences {
            nombre: d.len(),
            mediane: rang(50),
            p95: rang(95),
            p99: rang(99),
            max,
        })
    }
}
