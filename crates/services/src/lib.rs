//! Règles des services, sans horloge ni réseau : l'hôte fournit l'instant et exécute.
//!
//! Aucun service n'écrit dans une session. Un résultat y entre par un ordre, avec la génération attendue.

pub mod externe;
pub mod stockage;
pub mod trace;
pub mod travaux;
