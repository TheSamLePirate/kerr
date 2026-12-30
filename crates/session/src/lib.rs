//! Noyau de session : autorité du temps et des ordres, cycle des entités, journal accepté.
//!
//! Le noyau ne connaît aucun appareil et ne lit aucune horloge : l'hôte lui donne la durée réelle écoulée.
//! Une session appartient à un seul propriétaire modifiable, les lecteurs reçoivent des [`Instantane`].

mod axes;
mod catalogue;
mod contribution;
mod horloge;
mod journal;
mod ordre;
mod refus;
mod session;

pub use axes::{Commande, DescripteurAxe, Tenue};
pub use catalogue::{Arguments, DescripteurAction, Genre, Parametre, Permission};
pub use contribution::{ActionValidee, Contexte, Contribution, EtatMobile, Pas, Preparation};
pub use horloge::{Arret, CompteRendu, Regime};
pub use journal::{Evenement, Journal, Lacune, Nature};
pub use ordre::{Action, Attendu, Auteur, Canal, IdOrdre, IdSession, Issue, Ordre, Quand, Valeur};
pub use refus::{NatureRefus, Refus};
pub use session::{EcartRelecture, ErreurEntite, Instantane, Session, cible_session};
