//! Rendu : périphérique graphique, moteur des scènes et épreuves des adaptateurs.
//!
//! Metal sur Mac, Direct3D 12 sur Windows. Ce paquet ne connaît ni la session ni la simulation : il reçoit un cliché
//! et des contenus décodés.

pub mod bornes;
mod bruit;
pub mod cartes;
pub mod epreuves;
pub mod fenetre;
mod geometrie;
mod lueur;
pub mod moteur;
pub mod peripherique;
pub mod photometrie;
mod regard;
mod tables;
mod terrain;
pub mod texte;
pub mod tuiles;
