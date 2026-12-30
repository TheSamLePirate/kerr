//! Opérations envoyées hors du jeu : appel de modèle, voix, téléchargement payant.
//!
//! Une réponse perdue n'est pas un échec. Tant que le sort d'une opération est inconnu, la même demande n'est pas
//! renvoyée et son coût maximal reste réservé.

use std::collections::BTreeMap;

use kerr_mesures::identite::Generation;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IdOperation(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Etat {
    /// Coût réservé, rien n'est parti.
    Preparee,
    Envoyee,
    /// Partie, réponse perdue : à réconcilier avec le fournisseur.
    Inconnue,
    Reussie,
    Echouee,
    /// Annulée avant l'envoi, sans coût.
    Annulee,
}

impl Etat {
    pub fn est_ouvert(self) -> bool {
        matches!(self, Self::Preparee | Self::Envoyee | Self::Inconnue)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusOperation {
    /// La même demande attend encore son sort.
    EnCours(IdOperation),
    DejaReussie(IdOperation),
    /// La somme des dépenses et des réservations dépasserait le plafond.
    Budget {
        disponible: u64,
    },
    TropOuvertes,
    Inconnue,
    /// La transition demandée n'existe pas depuis cet état.
    Transition(Etat),
}

/// Que faire du résultat reçu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suite {
    Appliquer,
    /// Le joueur a coupé ou annulé entre-temps : le coût est dû, l'effet ne l'est plus.
    Ignorer,
}

#[derive(Clone, Debug)]
struct Operation {
    demande: String,
    etat: Etat,
    reserve: u64,
    autorite: Generation,
    revoquee: bool,
}

/// Opérations et budget d'un service. Les montants sont entiers, dans l'unité choisie par l'hôte.
#[derive(Clone, Debug)]
pub struct Operations {
    plafond: u64,
    depense: u64,
    ouvertes_max: usize,
    suivante: u64,
    operations: BTreeMap<IdOperation, Operation>,
}

/// Opérations closes gardées pour reconnaître une demande répétée.
const CLOSES_MAX: usize = 256;

impl Operations {
    pub fn new(plafond: u64, ouvertes_max: usize) -> Self {
        Self {
            plafond,
            depense: 0,
            ouvertes_max,
            suivante: 0,
            operations: BTreeMap::new(),
        }
    }

    pub fn depense(&self) -> u64 {
        self.depense
    }
    /// Somme des coûts maximaux des opérations ouvertes.
    pub fn reserve(&self) -> u64 {
        self.operations
            .values()
            .filter(|o| o.etat.est_ouvert())
            .fold(0, |s, o| s.saturating_add(o.reserve))
    }
    pub fn disponible(&self) -> u64 {
        self.plafond
            .saturating_sub(self.depense.saturating_add(self.reserve()))
    }
    pub fn etat(&self, id: IdOperation) -> Option<Etat> {
        self.operations.get(&id).map(|o| o.etat)
    }

    /// Réserve le coût maximal avant tout envoi. `demande` identifie le besoin : deux appels identiques sont la
    /// même demande.
    pub fn preparer(
        &mut self,
        demande: &str,
        cout_max: u64,
        autorite: Generation,
    ) -> Result<IdOperation, RefusOperation> {
        for (id, o) in self.operations.iter().filter(|(_, o)| o.demande == demande) {
            match o.etat {
                e if e.est_ouvert() => return Err(RefusOperation::EnCours(*id)),
                Etat::Reussie => return Err(RefusOperation::DejaReussie(*id)),
                _ => {}
            }
        }
        if self.operations.values().filter(|o| o.etat.est_ouvert()).count() >= self.ouvertes_max {
            return Err(RefusOperation::TropOuvertes);
        }
        let disponible = self.disponible();
        if cout_max > disponible {
            return Err(RefusOperation::Budget { disponible });
        }
        let id = IdOperation(self.suivante);
        self.suivante += 1;
        let demande = demande.to_owned();
        let o = Operation {
            demande,
            etat: Etat::Preparee,
            reserve: cout_max,
            autorite,
            revoquee: false,
        };
        self.operations.insert(id, o);
        Ok(id)
    }

    pub fn envoyer(&mut self, id: IdOperation) -> Result<(), RefusOperation> {
        self.passer(id, &[Etat::Preparee], Etat::Envoyee)
    }

    /// Délai dépassé ou lien coupé après l'envoi.
    pub fn perdre_reponse(&mut self, id: IdOperation) -> Result<(), RefusOperation> {
        self.passer(id, &[Etat::Envoyee], Etat::Inconnue)
    }

    /// Avant l'envoi, l'opération disparaît sans coût. Après, seule sa suite est révoquée.
    pub fn annuler(&mut self, id: IdOperation) -> Result<(), RefusOperation> {
        let o = self.operations.get_mut(&id).ok_or(RefusOperation::Inconnue)?;
        match o.etat {
            Etat::Preparee => self.passer(id, &[Etat::Preparee], Etat::Annulee),
            Etat::Envoyee | Etat::Inconnue => {
                o.revoquee = true;
                Ok(())
            }
            e => Err(RefusOperation::Transition(e)),
        }
    }

    /// Sort définitif, reçu directement ou par réconciliation. Le coût réel remplace la réservation.
    pub fn conclure(
        &mut self,
        id: IdOperation,
        reussie: bool,
        cout: u64,
        autorite: Generation,
    ) -> Result<Suite, RefusOperation> {
        let fin = if reussie { Etat::Reussie } else { Etat::Echouee };
        self.passer(id, &[Etat::Envoyee, Etat::Inconnue], fin)?;
        self.depense = self.depense.saturating_add(cout);
        let o = &self.operations[&id];
        let suite = if o.revoquee || o.autorite != autorite {
            Suite::Ignorer
        } else {
            Suite::Appliquer
        };
        self.oublier();
        Ok(suite)
    }

    fn passer(&mut self, id: IdOperation, depuis: &[Etat], vers: Etat) -> Result<(), RefusOperation> {
        let o = self.operations.get_mut(&id).ok_or(RefusOperation::Inconnue)?;
        if !depuis.contains(&o.etat) {
            return Err(RefusOperation::Transition(o.etat));
        }
        o.etat = vers;
        Ok(())
    }

    fn oublier(&mut self) {
        let closes: Vec<_> = self
            .operations
            .iter()
            .filter(|(_, o)| !o.etat.est_ouvert())
            .map(|(id, _)| *id)
            .collect();
        for id in closes.iter().take(closes.len().saturating_sub(CLOSES_MAX)) {
            self.operations.remove(id);
        }
    }
}
