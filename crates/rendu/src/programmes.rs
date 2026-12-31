//! Création des programmes graphiques. La toute première fois, chacun demande jusqu'à une seconde au pilote : l'hôte peut en mener
//! plusieurs de front. Ce paquet ne crée aucun fil, il dit seulement quoi faire.

use std::sync::OnceLock;

use crate::peripherique::{ErreurGpu, Peripherique};

/// Un travail sans rapport avec les autres.
pub type Travail<'a> = &'a (dyn Fn() + Sync);
/// Exécute tous ces travaux, dans n'importe quel ordre, et ne rend la main qu'après le dernier.
pub type Executer<'a> = &'a dyn Fn(&[Travail<'_>]);

/// Un travail après l'autre.
pub fn a_la_suite(travaux: &[Travail<'_>]) {
    for t in travaux {
        t();
    }
}

/// Le résultat de `creer` pour chaque demande, dans l'ordre. wgpu ne signale une erreur qu'au fil qui l'a faite : chaque travail
/// surveille les siennes.
pub(crate) fn creer_tous<E: Sync, T: Send + Sync>(
    p: &Peripherique,
    executer: Executer<'_>,
    demandes: &[E],
    creer: impl Fn(&E) -> T + Sync,
) -> Result<Vec<T>, ErreurGpu> {
    let un = |d: &E| p.surveiller(|| creer(d));
    let faits: Vec<OnceLock<_>> = demandes.iter().map(|_| OnceLock::new()).collect();
    let travaux: Vec<_> = demandes
        .iter()
        .zip(&faits)
        .map(|(d, fait)| {
            let un = &un;
            move || {
                fait.get_or_init(|| un(d));
            }
        })
        .collect();
    let travaux: Vec<Travail<'_>> = travaux.iter().map(|t| t as Travail<'_>).collect();
    executer(&travaux);
    drop(travaux);
    // Un travail oublié par l'hôte se fait ici.
    demandes
        .iter()
        .zip(faits)
        .map(|(d, fait)| fait.into_inner().unwrap_or_else(|| un(d)))
        .collect()
}
