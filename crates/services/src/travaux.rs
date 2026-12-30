//! Files de travail : trois classes, des places réservées, une attente bornée pour chacune.
//!
//! Ce module choisit. L'hôte possède les fils d'exécution et donne l'heure.

use std::collections::BTreeMap;

use kerr_mesures::identite::Generation;
use kerr_mesures::temps::{Duree, Instant, Monotone};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Classe {
    /// Nécessaire au prochain pas : support sous les roues.
    Urgent,
    /// Utile avant un instant connu : tuile du corridor de vol.
    Echeance,
    /// Sans échéance propre : préparation, cache. Elle en reçoit une par vieillissement.
    Fond,
}

const CLASSES: [Classe; 3] = [Classe::Urgent, Classe::Echeance, Classe::Fond];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reglages {
    /// Travaux simultanés possibles.
    pub ouvriers: usize,
    /// Travaux simultanés par classe.
    pub en_cours_max: [usize; 3],
    /// Travaux en attente par classe.
    pub attente_max: [usize; 3],
    /// Au bout de ce délai, un travail de fond passe avant toute échéance postérieure.
    pub vieillissement: Duree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticket(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Mesures {
    pub faits: u64,
    pub annules: u64,
    pub refuses: u64,
    /// Temps passé en file, séparé du temps de travail.
    pub attente_totale: Duree,
    pub attente_max: Duree,
    pub travail_total: Duree,
    pub travail_max: Duree,
}

/// Le résultat d'un travail est-il encore demandé ?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fin {
    Utile,
    /// Sa génération a été annulée pendant qu'il s'exécutait : à jeter.
    Perime,
}

struct Attente<T> {
    ticket: Ticket,
    generation: Generation,
    depuis: Instant<Monotone>,
    contenu: T,
}

/// Une file, triée par échéance puis par arrivée.
type File<T> = BTreeMap<(Instant<Monotone>, u64), Attente<T>>;

struct EnCours {
    classe: Classe,
    generation: Generation,
    depuis: Instant<Monotone>,
    perime: bool,
}

pub struct Travaux<T> {
    reglages: Reglages,
    suivant: u64,
    /// Une par classe.
    attente: [File<T>; 3],
    en_cours: BTreeMap<Ticket, EnCours>,
    mesures: [Mesures; 3],
}

impl<T> Travaux<T> {
    /// `None` si une classe n'a aucune place, ou si l'urgence peut occuper tous les ouvriers : une caméra en
    /// mouvement affamerait alors le chargement du sol.
    pub fn new(reglages: Reglages) -> Option<Self> {
        let r = &reglages;
        let sain = r.en_cours_max.iter().chain(&r.attente_max).all(|n| *n > 0)
            && r.en_cours_max[Classe::Urgent as usize] < r.ouvriers
            && r.vieillissement >= Duree::ZERO;
        sain.then(|| Self {
            reglages,
            suivant: 0,
            attente: Default::default(),
            en_cours: BTreeMap::new(),
            mesures: Default::default(),
        })
    }

    /// Met un travail en file. Rend le contenu si la file de sa classe est pleine : l'appelant décide.
    /// `limite` ne sert qu'à la classe [`Classe::Echeance`]. Déjà passée, elle vaut maintenant.
    pub fn proposer(
        &mut self,
        classe: Classe,
        limite: Instant<Monotone>,
        generation: Generation,
        maintenant: Instant<Monotone>,
        contenu: T,
    ) -> Result<Ticket, T> {
        let i = classe as usize;
        if self.attente[i].len() >= self.reglages.attente_max[i] {
            self.mesures[i].refuses += 1;
            return Err(contenu);
        }
        let echeance = match classe {
            Classe::Urgent => maintenant,
            Classe::Echeance => limite.max(maintenant),
            Classe::Fond => maintenant + self.reglages.vieillissement,
        };
        let ticket = Ticket(self.suivant);
        self.attente[i].insert(
            (echeance, self.suivant),
            Attente {
                ticket,
                generation,
                depuis: maintenant,
                contenu,
            },
        );
        self.suivant += 1;
        Ok(ticket)
    }

    /// Prochain travail à exécuter, ou `None` si rien n'attend ou si les places sont prises.
    pub fn prendre(&mut self, maintenant: Instant<Monotone>) -> Option<(Ticket, T)> {
        if self.en_cours.len() >= self.reglages.ouvriers {
            return None;
        }
        let libre = |c: &Classe| {
            self.en_cours.values().filter(|e| e.classe == *c).count()
                < self.reglages.en_cours_max[*c as usize]
        };
        // L'urgence d'abord, puis la plus proche échéance entre les deux autres classes.
        let classe = CLASSES
            .into_iter()
            .filter(libre)
            .filter_map(|c| {
                self.attente[c as usize]
                    .first_key_value()
                    .map(|(cle, _)| (c, *cle))
            })
            .min_by_key(|(c, cle)| (*c != Classe::Urgent, *cle))?
            .0;
        let (_, a) = self.attente[classe as usize].pop_first()?;
        let m = &mut self.mesures[classe as usize];
        let attente = maintenant - a.depuis;
        m.attente_totale = m.attente_totale + attente;
        m.attente_max = m.attente_max.max(attente);
        let e = EnCours {
            classe,
            generation: a.generation,
            depuis: maintenant,
            perime: false,
        };
        self.en_cours.insert(a.ticket, e);
        Some((a.ticket, a.contenu))
    }

    /// Libère la place. `None` si ce travail n'est pas en cours : un double appel ne compte pas deux fois.
    pub fn finir(&mut self, ticket: Ticket, maintenant: Instant<Monotone>) -> Option<Fin> {
        let e = self.en_cours.remove(&ticket)?;
        let m = &mut self.mesures[e.classe as usize];
        let travail = maintenant - e.depuis;
        m.faits += 1;
        m.travail_total = m.travail_total + travail;
        m.travail_max = m.travail_max.max(travail);
        Some(if e.perime { Fin::Perime } else { Fin::Utile })
    }

    /// Retire les travaux antérieurs à `generation` et périme ceux qui s'exécutent. Rend le nombre de retirés.
    pub fn annuler_avant(&mut self, generation: Generation) -> usize {
        let mut retires = 0;
        for (file, m) in self.attente.iter_mut().zip(&mut self.mesures) {
            let avant = file.len();
            file.retain(|_, a| a.generation >= generation);
            m.annules += (avant - file.len()) as u64;
            retires += avant - file.len();
        }
        for e in self.en_cours.values_mut().filter(|e| e.generation < generation) {
            e.perime = true;
        }
        retires
    }

    pub fn en_attente(&self, classe: Classe) -> usize {
        self.attente[classe as usize].len()
    }
    pub fn mesures(&self, classe: Classe) -> Mesures {
        self.mesures[classe as usize]
    }
}
