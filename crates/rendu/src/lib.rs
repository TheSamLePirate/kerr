//! Rendu : périphérique graphique, moteur des scènes et épreuves des adaptateurs.
//!
//! Metal sur Mac, Direct3D 12 sur Windows. Ce paquet ne connaît ni la session ni la simulation : il reçoit un cliché
//! et des contenus décodés.

pub mod aerien;
mod bornes;
mod bruit;
pub mod canaux;
pub mod cartes;
mod cretes;
pub mod epreuves;
pub mod fenetre;
pub mod film;
pub mod formes;
mod geometrie;
mod hauteurs;
mod lissage;
mod locale;
mod lueur;
pub mod moteur;
mod ombrage;
pub mod peripherique;
pub mod photometrie;
mod pres;
pub mod programmes;
mod regard;
pub mod reglages;
mod regolithe;
mod tables;
mod terrain;
pub mod texte;
pub mod tuiles;
