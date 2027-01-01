//! Kerr, l'application.
//!
//!     kerr [scène ou vue notée] [clé=valeur…]
//!
//! Une vue notée est le fichier que la touche V écrit : `kerr vue-007.txt` rouvre exactement la même image.
//!
//! Clés : contenu=<dossier>, sauvegardes=<dossier>, finesse=haute|moyenne|basse, taille=1920x1080, devant=oui, avance=1|2,
//! langue=fr|en, son=0…100,
//! parcours=<fichier> (une ligne « seconde commande » par geste), releve=<fichier.tsv> (une ligne par image).

#[cfg(any(target_os = "macos", windows))]
mod application;
#[cfg(any(target_os = "macos", windows))]
mod cadence;
#[cfg(any(target_os = "macos", windows))]
mod chargement;
#[cfg(any(target_os = "macos", windows))]
mod endurance;
#[cfg(any(target_os = "macos", windows))]
mod film;
#[cfg(any(target_os = "macos", windows))]
mod interface;
#[cfg(any(target_os = "macos", windows))]
mod lancement;
#[cfg(any(target_os = "macos", windows))]
mod mains;
#[cfg(any(target_os = "macos", windows))]
mod mesures;
#[cfg(any(target_os = "macos", windows))]
mod mots;
#[cfg(any(target_os = "macos", windows))]
mod ordres;
#[cfg(any(target_os = "macos", windows))]
mod pertes;
#[cfg(any(target_os = "macos", windows))]
mod preferences;
#[cfg(any(target_os = "macos", windows))]
mod son;
#[cfg(any(target_os = "macos", windows))]
mod souplesse;
#[cfg(any(target_os = "macos", windows))]
mod veille;
#[cfg(any(target_os = "macos", windows))]
mod vues;

#[cfg(any(target_os = "macos", windows))]
fn main() -> std::process::ExitCode {
    lancement::lancer()
}

#[cfg(not(any(target_os = "macos", windows)))]
fn main() -> std::process::ExitCode {
    eprintln!("Kerr tourne sur Mac et sur Windows.");
    std::process::ExitCode::from(3)
}
