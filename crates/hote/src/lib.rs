//! Services réels d'un hôte de bureau : horloge, fils d'exécution, disque.
//!
//! Seul paquet du projet à lire l'heure et à créer des fils. Les règles viennent de `kerr-services`.

pub mod contenus;
pub mod disque;
pub mod equipe;
pub mod horloge;
pub mod presse_papiers;

/// Révision du dépôt dont vient ce programme. Un « + » : des fichiers avaient changé depuis.
pub const REVISION: &str = env!("KERR_REVISION");
