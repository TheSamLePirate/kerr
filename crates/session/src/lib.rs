//! Noyau de session : autorité du temps et des ordres, cycle des entités, journal accepté.
//!
//! Le noyau ne connaît aucun appareil et ne lit aucune horloge : l'hôte lui donne la durée réelle écoulée.
//! Une session appartient à un seul propriétaire modifiable, les lecteurs reçoivent des [`Instantane`].

mod archive;
mod axes;
mod catalogue;
mod contribution;
mod document;
mod horloge;
mod journal;
mod ordre;
mod refus;
mod sauvegarde;
mod session;

pub use archive::{Conformite, Divergence, EchecRelecture, Enregistreur, ErreurEnregistrement, relire};
pub use axes::{Commande, DescripteurAxe, Tenue};
pub use catalogue::{Arguments, DescripteurAction, Genre, Parametre, Permission};
pub use contribution::{ActionValidee, Contexte, Contribution, EtatMobile, Pas, Preparation};
pub use document::{Champ, ErreurDocument};
pub use horloge::{Arret, CompteRendu, Regime};
pub use journal::{Evenement, Journal, Lacune, Nature};
pub use ordre::{Action, Attendu, Auteur, Canal, IdOrdre, IdSession, Issue, Ordre, Quand, Valeur};
pub use refus::{NatureRefus, Refus};
pub use sauvegarde::{Bloc, ErreurSauvegarde, Fabrique, Fabriques, MotifAbsence, Ouverture};
pub use session::{EcartRelecture, ErreurEntite, Instantane, Session, cible_session};
