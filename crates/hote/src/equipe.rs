//! Fils d'exécution qui servent les files de [`kerr_services::travaux`].
//!
//! Une tâche qui panique rend une erreur, le fil continue. Une réponse périmée est marquée, jamais appliquée.
//! Fermer attend chaque fil : aucun travail ne survit à la scène qui l'a demandé.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use kerr_mesures::identite::Generation;
use kerr_mesures::temps::{Instant, Monotone};
use kerr_services::travaux::{Classe, Fin, Mesures, Reglages, Ticket, Travaux};

use crate::horloge::Horloge;

/// Permet à une tâche longue de s'arrêter quand son résultat n'intéresse plus personne.
pub struct Jeton {
    generation: Generation,
    minimum: Arc<AtomicU64>,
}

impl Jeton {
    pub fn est_annule(&self) -> bool {
        self.generation.0 < self.minimum.load(Ordering::Acquire)
    }
}

type Tache<R> = Box<dyn FnOnce(&Jeton) -> R + Send>;

/// Exécute ces travaux sur autant de fils que la machine a de cœurs, et attend le dernier. Une panique de l'un passe à l'appelant.
pub fn ensemble(travaux: &[&(dyn Fn() + Sync)]) {
    let fils = std::thread::available_parallelism().map_or(1, usize::from);
    let suivant = AtomicUsize::new(0);
    let servir = || {
        while let Some(t) = travaux.get(suivant.fetch_add(1, Ordering::Relaxed)) {
            t();
        }
    };
    std::thread::scope(|s| {
        for _ in 1..fils.min(travaux.len()) {
            s.spawn(servir);
        }
        servir();
    });
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resultat<R> {
    Fini(R),
    /// Demandé par une génération annulée depuis. Le contenu est déjà jeté.
    Perime,
    /// La tâche a paniqué.
    Echec(String),
}

/// Panne injectée avant une tâche, pour les essais.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panne {
    Aucune,
    Panique,
    Retard(Duration),
}

/// Décide de la panne de chaque ticket.
pub type Pannes = Arc<dyn Fn(Ticket) -> Panne + Send + Sync>;

struct Etat<R> {
    travaux: Travaux<(Generation, Tache<R>)>,
    rendus: VecDeque<(Ticket, Generation, Resultat<R>)>,
    en_cours: usize,
    ferme: bool,
}

struct Commun<R> {
    etat: Mutex<Etat<R>>,
    reveil: Condvar,
    horloge: Horloge,
    minimum: Arc<AtomicU64>,
    rendus_max: usize,
    pannes: Option<Pannes>,
}

impl<R> Commun<R> {
    /// Une panique d'une tâche a lieu hors du verrou : l'état protégé reste cohérent.
    fn etat(&self) -> MutexGuard<'_, Etat<R>> {
        self.etat.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Equipe<R> {
    commun: Arc<Commun<R>>,
    fils: Vec<JoinHandle<()>>,
}

/// Bilan de fermeture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bilan {
    pub fils: usize,
    /// Tâches jamais commencées.
    pub abandonnees: usize,
}

#[derive(Debug)]
pub enum ErreurEquipe {
    Reglages,
    Systeme(std::io::Error),
}

impl<R: Send + 'static> Equipe<R> {
    /// `rendus_max` : résultats en attente d'être lus. Au-delà, les fils s'arrêtent au lieu de remplir la mémoire.
    pub fn new(
        reglages: Reglages,
        rendus_max: usize,
        horloge: Horloge,
        pannes: Option<Pannes>,
    ) -> Result<Self, ErreurEquipe> {
        let travaux = Travaux::new(reglages)
            .filter(|_| rendus_max > 0)
            .ok_or(ErreurEquipe::Reglages)?;
        let etat = Etat {
            travaux,
            rendus: VecDeque::new(),
            en_cours: 0,
            ferme: false,
        };
        let commun = Arc::new(Commun {
            etat: Mutex::new(etat),
            reveil: Condvar::new(),
            horloge,
            minimum: Arc::default(),
            rendus_max,
            pannes,
        });
        let mut equipe = Self {
            commun,
            fils: Vec::new(),
        };
        for i in 0..reglages.ouvriers {
            let c = Arc::clone(&equipe.commun);
            let fil = std::thread::Builder::new()
                .name(format!("kerr-{i}"))
                .spawn(move || servir(&c));
            // En cas d'échec, `Drop` ferme les fils déjà créés.
            equipe.fils.push(fil.map_err(ErreurEquipe::Systeme)?);
        }
        Ok(equipe)
    }

    /// `false` si la file de cette classe est pleine : l'appelant garde la main, rien n'attend en secret.
    pub fn proposer(
        &self,
        classe: Classe,
        limite: Instant<Monotone>,
        generation: Generation,
        tache: impl FnOnce(&Jeton) -> R + Send + 'static,
    ) -> Option<Ticket> {
        let maintenant = self.commun.horloge.maintenant();
        let contenu: (Generation, Tache<R>) = (generation, Box::new(tache));
        let ticket = self
            .commun
            .etat()
            .travaux
            .proposer(classe, limite, generation, maintenant, contenu)
            .ok();
        self.commun.reveil.notify_one();
        ticket
    }

    /// Résultats parus, sans attendre. Un résultat fini puis annulé avant d'être lu est périmé lui aussi.
    pub fn recevoir(&self) -> Vec<(Ticket, Resultat<R>)> {
        let rendus = std::mem::take(&mut self.commun.etat().rendus);
        self.commun.reveil.notify_all();
        let minimum = self.commun.minimum.load(Ordering::Acquire);
        rendus
            .into_iter()
            .map(|(t, g, r)| (t, if g.0 < minimum { Resultat::Perime } else { r }))
            .collect()
    }

    /// Annule tout ce qui précède `generation` : files vidées, tâches en cours prévenues.
    pub fn annuler_avant(&self, generation: Generation) -> usize {
        self.commun.minimum.fetch_max(generation.0, Ordering::AcqRel);
        self.commun.etat().travaux.annuler_avant(generation)
    }

    pub fn mesures(&self, classe: Classe) -> Mesures {
        self.commun.etat().travaux.mesures(classe)
    }

    /// Prévient les tâches en cours, attend tous les fils.
    pub fn fermer(mut self) -> Bilan {
        self.arreter()
    }
}

impl<R> Equipe<R> {
    fn arreter(&mut self) -> Bilan {
        let abandonnees = {
            let mut e = self.commun.etat();
            e.ferme = true;
            [Classe::Urgent, Classe::Echeance, Classe::Fond]
                .iter()
                .map(|c| e.travaux.en_attente(*c))
                .sum()
        };
        // Après la fermeture de la file : un fil libéré plus tôt commencerait un travail déjà condamné.
        self.commun.minimum.store(u64::MAX, Ordering::Release);
        self.commun.reveil.notify_all();
        let fils = self.fils.len();
        for f in self.fils.drain(..) {
            // Un fil ne panique pas : les tâches sont protégées. S'il le faisait, l'arrêt continue.
            let _ = f.join();
        }
        Bilan { fils, abandonnees }
    }
}

impl<R> Drop for Equipe<R> {
    fn drop(&mut self) {
        if !self.fils.is_empty() {
            self.arreter();
        }
    }
}

fn servir<R>(c: &Commun<R>) {
    loop {
        let (ticket, (generation, tache)) = {
            let mut e = c.etat();
            loop {
                if e.ferme {
                    return;
                }
                if e.rendus.len() + e.en_cours < c.rendus_max
                    && let Some(t) = e.travaux.prendre(c.horloge.maintenant())
                {
                    e.en_cours += 1;
                    break t;
                }
                e = c.reveil.wait(e).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let jeton = Jeton {
            generation,
            minimum: Arc::clone(&c.minimum),
        };
        let rendu = catch_unwind(AssertUnwindSafe(|| {
            match c.pannes.as_ref().map_or(Panne::Aucune, |p| p(ticket)) {
                Panne::Aucune => {}
                Panne::Panique => panic!("panne injectée"),
                Panne::Retard(d) => std::thread::sleep(d),
            }
            tache(&jeton)
        }));
        let mut e = c.etat();
        e.en_cours -= 1;
        let fin = e.travaux.finir(ticket, c.horloge.maintenant());
        let resultat = match rendu {
            _ if fin != Some(Fin::Utile) => Resultat::Perime,
            Ok(r) => Resultat::Fini(r),
            Err(p) => {
                let texte = p.downcast_ref::<&str>().map(|t| (*t).to_owned());
                Resultat::Echec(
                    texte
                        .or_else(|| p.downcast_ref::<String>().cloned())
                        .unwrap_or_default(),
                )
            }
        };
        e.rendus.push_back((ticket, generation, resultat));
        drop(e);
        // Une place s'est libérée : un autre travail de cette classe peut partir.
        c.reveil.notify_all();
    }
}
