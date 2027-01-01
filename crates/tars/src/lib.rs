//! TARS, sans réseau : une phrase entre, des ordres sortent.
//!
//! Il comprend toute la phrase ou rien. Chaque mot doit avoir servi : une phrase à moitié comprise ferait autre chose que ce qui est demandé.
//! Il ne fait rien lui-même : les ordres passent par les commandes du joueur, et reçoivent les mêmes refus.

mod lieux;
mod phrase;

use kerr_jeu::accueil::Depart;
use kerr_jeu::commande::Commande;
use kerr_langue::{Langue, Titre, nombre, textes};

pub use lieux::proche;
pub use phrase::comprendre;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    Place,
    Heure,
    Hauteur,
    Vitesse,
    Aide,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ordre {
    /// Une commande du joueur, et ce qu'elle vise quand son nom se dit.
    Jeu(Commande, Option<Titre>),
    /// Une heure, sans changer de jour : secondes depuis minuit, temps universel.
    Heure(u32),
    /// Un jour et un mois de l'année où l'on est.
    Jour(u8, u8),
    Partir(Titre, Depart),
    Filmer(bool),
    Photo,
    Cadran(bool),
    /// Volume, en centièmes.
    Son(u8),
    Langue(Langue),
    /// Réglage de l'image, par sa clé.
    Effet(&'static str, bool),
    PleinEcran,
    Sauver,
    Rouvrir,
    /// Garder cette vue, comme la touche V.
    Noter,
    /// Revenir où l'on était avant la dernière phrase.
    Annuler,
    Repondre(Question),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Incompris {
    Rien,
    /// Le premier mot qui n'a pas trouvé sa place.
    Mot(String),
    /// Trop d'ordres à la fois.
    TropLong,
}

/// Ordres d'une phrase, au plus.
pub const ORDRES_MAX: usize = 8;

impl Ordre {
    /// Ce que TARS annonce avant de le faire. Une question se répond, elle ne s'annonce pas.
    pub fn dire(&self, l: Langue) -> Option<String> {
        let heure = |s: u32| format!("{:02}:{:02}", s / 3600, s / 60 % 60);
        let oui = |b: bool, a, c| if b { a } else { c };
        Some(match self {
            Self::Repondre(_) => return None,
            Self::Partir(t, _) => t.dire(l).to_owned(),
            Self::Heure(s) => textes::T_HEURE.avec(l, [&heure(*s)]),
            Self::Jour(j, m) => {
                textes::T_JOUR.avec(l, [&kerr_langue::jour_et_mois(l, usize::from(*m), u32::from(*j))])
            }
            Self::Filmer(b) => oui(*b, textes::T_FILMER, textes::T_FILM_FIN).dire(l).into(),
            Self::Photo => textes::T_PHOTO.dire(l).into(),
            Self::Cadran(b) => oui(*b, textes::T_CADRAN, textes::T_SANS_CADRAN).dire(l).into(),
            Self::Son(0) => textes::SON_COUPE.dire(l).into(),
            Self::Son(v) => textes::SON.avec(l, [v]),
            Self::Langue(x) => x.nom().into(),
            Self::Effet(cle, b) => {
                let nom = phrase::nom_de_l_effet(cle).dire(l);
                textes::CAUSE.avec(l, [&nom, &oui(*b, textes::OUI, textes::NON).dire(l)])
            }
            Self::PleinEcran => textes::PLEIN_ECRAN.dire(l).into(),
            Self::Sauver => textes::SAUVEGARDER.dire(l).into(),
            Self::Rouvrir => textes::ROUVRIR_LA_SAUVEGARDE.dire(l).into(),
            Self::Noter => textes::T_NOTER.dire(l).into(),
            Self::Annuler => textes::T_ANNULER.dire(l).into(),
            Self::Jeu(c, nom) => {
                let nom = nom.as_ref().map_or("", |t| t.dire(l));
                match c {
                    Commande::Aller(_) | Commande::Lieu(..) if !nom.is_empty() => nom.to_owned(),
                    Commande::Lieu(lon, lat) => format!("{}°, {}°", nombre(l, *lat, 2), nombre(l, *lon, 2)),
                    Commande::Viser(_) => textes::T_REGARDER.avec(l, [&kerr_langue::avec_article(l, nom)]),
                    Commande::Hauteur(h) => textes::T_HAUTEUR.avec(l, [&distance(l, *h)]),
                    Commande::Pause(true) => textes::EN_PAUSE.dire(l).into(),
                    Commande::Pause(false) => textes::T_REPRENDRE.dire(l).into(),
                    Commande::Vitesse(v) if *v == 1.0 => textes::TEMPS_REEL.dire(l).into(),
                    Commande::Vitesse(v) => textes::FOIS_LE_TEMPS_REEL.avec(l, [&nombre(l, *v, 0)]),
                    Commande::Accelerer(b) => {
                        oui(*b, textes::T_PLUS_VITE, textes::T_MOINS_VITE).dire(l).into()
                    }
                    Commande::Date(d) => {
                        let ([a, m, j, h, min, _], _) = d.champs();
                        let jour = kerr_langue::jour(l, i64::from(a), m as usize, j as u32);
                        textes::T_DATE.avec(l, [&jour, &format_args!("{h:02}:{min:02}")])
                    }
                    Commande::Decaler(s) => {
                        let t = if *s < 0 {
                            textes::T_RECULER
                        } else {
                            textes::T_AVANCER
                        };
                        t.avec(l, [&duree(l, s.unsigned_abs())])
                    }
                    Commande::Depart => textes::T_DEPART.dire(l).into(),
                    _ => textes::T_FAIT.dire(l).into(),
                }
            }
        })
    }
}

/// Toutes les annonces d'une phrase, à la suite.
pub fn annoncer(ordres: &[Ordre], l: Langue) -> String {
    let dits: Vec<String> = ordres.iter().filter_map(|o| o.dire(l)).collect();
    dits.join(" · ")
}

fn distance(l: Langue, m: f64) -> String {
    if m < 10_000.0 {
        format!("{} m", nombre(l, m, 0))
    } else {
        let km = m / 1000.0;
        format!(
            "{} km",
            nombre(l, km, usize::from(km.fract() > 0.05 && km < 100.0))
        )
    }
}

fn duree(l: Langue, s: u64) -> String {
    let (n, un, des) = match s {
        s if s % 604_800 == 0 => (s / 604_800, textes::T_SEMAINE, textes::T_SEMAINES),
        s if s % 86_400 == 0 => (s / 86_400, textes::UN_JOUR, textes::DES_JOURS),
        s if s % 3600 == 0 => (s / 3600, textes::T_UNE_HEURE, textes::T_DES_HEURES),
        s if s % 60 == 0 => (s / 60, textes::T_MINUTE, textes::T_MINUTES),
        s => (s, textes::T_SECONDE, textes::T_SECONDES),
    };
    format!("{n} {}", kerr_langue::accorder(l, n as f64, un, des).dire(l))
}

#[cfg(test)]
mod essais;
