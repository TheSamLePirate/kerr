//! Contenus livrés : manifestes de scène et décodage de leurs ressources.
//!
//! Un contenu décrit, le noyau calcule. Une scène ne porte ni code ni chemin hors de son paquet, et toute clé
//! inconnue est refusée : une faute de frappe ne devient jamais une valeur par défaut.

pub mod etoiles;
pub mod image;
pub mod relief;
pub mod scene;
mod table;
pub mod texture;
pub mod tuiles;

/// Où et pourquoi un contenu est refusé, à l'usage de son auteur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErreurContenu {
    /// Fichier, puis chemin de la clé.
    pub lieu: String,
    pub motif: String,
}

impl core::fmt::Display for ErreurContenu {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} : {}", self.lieu, self.motif)
    }
}

fn erreur<T>(lieu: &str, motif: impl Into<String>) -> Result<T, ErreurContenu> {
    Err(ErreurContenu {
        lieu: lieu.into(),
        motif: motif.into(),
    })
}
