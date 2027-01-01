//! Ce que la fenêtre dit hors du catalogue : la langue du système, et ce qui n'a pas marché.

use std::fmt::Display;
use std::io;

use kerr_langue::{Langue, Texte, textes};

/// Fichier de la langue choisie, à côté des sauvegardes.
pub const FICHIER: &str = "langue.txt";

/// Première langue du système que le jeu parle.
pub fn du_systeme() -> Langue {
    Langue::preferee(sys_locale::get_locales())
}

/// Quelque chose n'a pas marché. La personne lit un fait simple dans sa langue ; le détail technique, souvent dans une autre, va à la console.
#[derive(Clone, Debug)]
pub struct Panne {
    pub quoi: Texte,
    pub cause: Option<Texte>,
    pub detail: String,
}

impl Panne {
    pub fn new(quoi: Texte, detail: impl Display) -> Self {
        Self {
            quoi,
            cause: None,
            detail: detail.to_string(),
        }
    }
    pub fn avec_cause(quoi: Texte, cause: Texte) -> Self {
        Self {
            quoi,
            cause: Some(cause),
            detail: String::new(),
        }
    }
    /// Un fichier : les causes où la personne peut quelque chose se disent.
    pub fn fichier(quoi: Texte, e: &io::Error) -> Self {
        let cause = match e.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Some(textes::DISQUE_PLEIN),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Some(textes::ACCES_REFUSE),
            io::ErrorKind::NotFound => Some(textes::FICHIER_ABSENT),
            _ => None,
        };
        Self {
            quoi,
            cause,
            detail: e.to_string(),
        }
    }
    pub fn dire(&self, l: Langue) -> String {
        let quoi = self.quoi.dire(l);
        match self.cause {
            Some(c) => textes::CAUSE.avec(l, [&quoi, &c.dire(l)]),
            None => quoi.to_owned(),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Rien ne s'affiche hors du catalogue : un texte écrit sur place serait resté en français.
    #[test]
    fn aucun_texte_n_est_ecrit_sur_place() {
        for (nom, source) in [
            ("application.rs", include_str!("application.rs")),
            ("interface.rs", include_str!("interface.rs")),
            ("film.rs", include_str!("film.rs")),
            ("vues.rs", include_str!("vues.rs")),
        ] {
            let code = source.split("mod essais").next().unwrap();
            for (i, ligne) in code
                .lines()
                .enumerate()
                .filter(|(_, l)| !l.trim_start().starts_with("//") && !l.contains("target_os"))
            {
                assert!(
                    !ligne.contains(".dire(\"") && !ligne.contains(".dire(format!"),
                    "{nom}:{} {ligne}",
                    i + 1
                );
                // À l'écran, seuls des signes et le nom du jeu.
                if nom == "interface.rs" {
                    let mots = ligne
                        .split('"')
                        .skip(1)
                        .step_by(2)
                        .filter(|m| m.contains(char::is_alphabetic));
                    for m in mots {
                        let sobre = m.contains('{') || m.split_whitespace().all(|x| x.chars().count() <= 4);
                        assert!(sobre, "{nom}:{} « {m} »", i + 1);
                    }
                }
            }
        }
    }

    #[test]
    fn une_panne_se_dit_dans_une_seule_langue() {
        let e = io::Error::new(
            io::ErrorKind::StorageFull,
            "No space left on device (os error 28)",
        );
        let p = Panne::fichier(textes::SAUVEGARDE_IMPOSSIBLE, &e);
        assert_eq!(p.dire(Langue::Francais), "Sauvegarde impossible : disque plein");
        assert_eq!(p.dire(Langue::Anglais), "Could not save: disk full");
        // Une cause que le jeu ne sait pas dire n'apparaît pas à l'écran, mais reste dans le détail.
        let p = Panne::fichier(textes::SAUVEGARDE_IMPOSSIBLE, &io::Error::other("os error 5"));
        assert_eq!(p.dire(Langue::Francais), "Sauvegarde impossible");
        assert_eq!(p.detail, "os error 5");
    }
}
