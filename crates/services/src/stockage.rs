//! Écriture d'un fichier important : à tout instant, une coupure laisse lisible l'ancienne version ou la nouvelle.
//!
//! La version précédente est gardée à côté. L'hôte fournit le disque, les essais en fournissent un qui tombe.

use std::io;

/// Opérations élémentaires d'un dossier. Un renommage remplace la cible.
pub trait Disque {
    fn lire(&self, nom: &str) -> io::Result<Vec<u8>>;
    fn ecrire(&mut self, nom: &str, octets: &[u8]) -> io::Result<()>;
    /// Rend durable le contenu d'un fichier.
    fn synchroniser(&mut self, nom: &str) -> io::Result<()>;
    fn renommer(&mut self, de: &str, vers: &str) -> io::Result<()>;
    /// Rend durables les noms du dossier.
    fn synchroniser_dossier(&mut self) -> io::Result<()>;
    fn supprimer(&mut self, nom: &str) -> io::Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Courante,
    /// La version courante manque ou ne se lit pas : à dire au joueur.
    Precedente,
}

fn precedent(nom: &str) -> String {
    format!("{nom}.precedent")
}

/// Publie `octets` sous `nom`. `marque` distingue deux écrivains simultanés. En cas d'erreur, ce qui était lisible
/// le reste.
///
/// `valide` juge la version en place : une version abîmée ne prend jamais la place de la précédente, encore bonne.
pub fn publier(
    disque: &mut impl Disque,
    nom: &str,
    marque: &str,
    octets: &[u8],
    valide: impl Fn(&[u8]) -> bool,
) -> io::Result<()> {
    let nouveau = format!("{nom}.{marque}.nouveau");
    let ecrit = disque
        .ecrire(&nouveau, octets)
        .and_then(|()| disque.synchroniser(&nouveau));
    if let Err(e) = ecrit {
        // Le disque est peut-être plein : ne pas laisser un fichier partiel occuper la place.
        let _ = disque.supprimer(&nouveau);
        return Err(e);
    }
    if disque.lire(nom).is_ok_and(|o| valide(&o)) {
        disque.renommer(nom, &precedent(nom))?;
        // L'ancien nom doit être durable avant que le nouveau contenu ne prenne le sien.
        disque.synchroniser_dossier()?;
    }
    disque.renommer(&nouveau, nom)?;
    disque.synchroniser_dossier()
}

/// Lit la version courante, sinon la précédente. `lire` rend `None` si le contenu ne convient pas.
pub fn relire<T>(disque: &impl Disque, nom: &str, lire: impl Fn(&[u8]) -> Option<T>) -> Option<(T, Source)> {
    let essai = |nom: &str| disque.lire(nom).ok().and_then(|o| lire(&o));
    essai(nom)
        .map(|v| (v, Source::Courante))
        .or_else(|| essai(&precedent(nom)).map(|v| (v, Source::Precedente)))
}
