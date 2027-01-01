//! Suite de gestes datés, pour rejouer un trajet : dans la vraie application, ou image par image sans fenêtre.
//!
//! Un parcours se regarde : il dit ce qu'il essaie, ce qu'on doit voir et combien de temps il prend. Sans cela, il est
//! refusé (demande de Sam, 31 décembre 2026).

use crate::accueil;
use crate::commande::Commande;

#[derive(Clone, Debug, PartialEq)]
pub enum Etape {
    Jeu(Commande),
    /// L'image seule, puis l'image avec les textes.
    Photo(String),
    Ecran(String),
    Sauver,
    Ouvrir,
    /// Note la vue, comme la touche V.
    Noter,
    /// Rouvre une vue notée, depuis son fichier.
    Vue(String),
    /// Charge une scène par son nom, même si elle partage tout avec la précédente.
    Scene(String),
    /// Écrit les mesures depuis le dernier bilan, sous ce nom, puis les oublie.
    Bilan(String),
    /// Oublie les mesures faites jusque-là.
    Mesurer,
    Note(String),
    /// Commence ou finit de filmer, comme la touche Y.
    Filmer(bool),
    /// Ouvre l'accueil, puis s'y déplace comme au clavier.
    Accueil(Option<accueil::Geste>),
    /// Une phrase pour TARS. Finie par « _ », elle reste à l'écran, en train de s'écrire.
    Tars(String),
    /// Réglage de l'image, par sa clé.
    Effet(String, String),
    /// Détruit le périphérique graphique : le jeu doit s'en relever.
    Perdre,
    /// Ce que le test fait à partir de maintenant, et ce qu'on doit voir.
    Expliquer {
        fait: String,
        voir: String,
    },
    /// Change de scène autant de fois, puis compare les objets graphiques vivants.
    Endurance(u32),
    Quitter,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parcours {
    pub titre: String,
    /// Durée prévue [s].
    pub duree: f64,
    pub etapes: Vec<(f64, Etape)>,
}

impl Parcours {
    pub fn est_vide(&self) -> bool {
        self.etapes.is_empty()
    }
    /// Nombre d'explications, et rang de celle en cours quand `faites` étapes sont passées.
    pub fn avancee(&self, faites: usize) -> (usize, usize) {
        let compter = |e: &[(f64, Etape)]| {
            e.iter()
                .filter(|e| matches!(e.1, Etape::Expliquer { .. }))
                .count()
        };
        (
            compter(&self.etapes[..faites.min(self.etapes.len())]),
            compter(&self.etapes),
        )
    }
}

/// Lignes « seconde geste », après une ligne « titre … » et, si la fin dépend de la machine, une ligne « duree … » en
/// secondes. Les secondes comptent depuis la première image de la scène. « etape fait | à voir » explique la suite à
/// l'écran et précède tout geste. `#` commence un commentaire. `reglage` : ce réglage de l'image existe-t-il, avec cette valeur ?
pub fn lire(texte: &str, reglage: &dyn Fn(&str, &str) -> bool) -> Result<Parcours, String> {
    let mut p = Parcours::default();
    let mut avant = 0.0;
    for (i, l) in texte.lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim();
        if l.is_empty() {
            continue;
        }
        let faute = || format!("ligne {} : « {l} » illisible", i + 1);
        if let Some(t) = l.strip_prefix("titre ") {
            p.titre = t.trim().into();
            continue;
        }
        if let Some(d) = l.strip_prefix("duree ") {
            p.duree = d
                .trim()
                .parse()
                .ok()
                .filter(|d: &f64| d.is_finite() && *d > 0.0)
                .ok_or_else(faute)?;
            continue;
        }
        let (t, geste) = l.split_once(char::is_whitespace).ok_or_else(faute)?;
        let t: f64 = t.parse().map_err(|_| faute())?;
        if !t.is_finite() || t < avant {
            return Err(format!("ligne {} : les secondes doivent croître", i + 1));
        }
        avant = t;
        let geste = geste.trim();
        let (verbe, reste) = geste.split_once(char::is_whitespace).unwrap_or((geste, ""));
        let etape = match (verbe, reste.trim()) {
            ("photo", f) if !f.is_empty() => Etape::Photo(f.into()),
            ("ecran", f) if !f.is_empty() => Etape::Ecran(f.into()),
            ("scene", s) if !s.is_empty() => Etape::Scene(s.into()),
            ("endurance", n) => Etape::Endurance(n.parse().map_err(|_| faute())?),
            ("bilan", n) if !n.is_empty() => Etape::Bilan(n.into()),
            ("etape", e) => match e.split_once('|').map(|(a, b)| (a.trim(), b.trim())) {
                Some((fait, voir)) if !fait.is_empty() && !voir.is_empty() => Etape::Expliquer {
                    fait: fait.into(),
                    voir: voir.into(),
                },
                _ => {
                    return Err(format!(
                        "ligne {} : « etape ce qui se passe | ce qu'on doit voir »",
                        i + 1
                    ));
                }
            },
            ("effet", e) => {
                let (cle, valeur) = e.split_once(' ').ok_or_else(faute)?;
                if !reglage(cle, valeur.trim()) {
                    return Err(faute());
                }
                Etape::Effet(cle.into(), valeur.trim().into())
            }
            ("note", n) => Etape::Note(n.into()),
            ("noter", "") => Etape::Noter,
            ("vue", f) if !f.is_empty() => Etape::Vue(f.into()),
            ("accueil", g) => Etape::Accueil(match g {
                "" => None,
                "monter" => Some(accueil::Geste::Monter),
                "descendre" => Some(accueil::Geste::Descendre),
                "valider" => Some(accueil::Geste::Valider),
                "retour" => Some(accueil::Geste::Retour),
                _ => return Err(faute()),
            }),
            ("tars", t) if !t.is_empty() => Etape::Tars(t.into()),
            ("filmer", "") => Etape::Filmer(true),
            ("filmer", "fin") => Etape::Filmer(false),
            ("sauver", "") => Etape::Sauver,
            ("ouvrir", "") => Etape::Ouvrir,
            ("mesurer", "") => Etape::Mesurer,
            ("perdre", "") => Etape::Perdre,
            ("quitter", "") => Etape::Quitter,
            _ => Etape::Jeu(Commande::lire(geste).ok_or_else(faute)?),
        };
        p.etapes.push((t, etape));
    }
    if p.titre.is_empty() {
        return Err("un parcours commence par « titre … »".into());
    }
    if !matches!(p.etapes.first(), Some((_, Etape::Expliquer { .. }))) {
        return Err("un parcours explique ce qu'il fait avant le premier geste : « 0 etape … | … »".into());
    }
    p.duree = p.duree.max(avant);
    Ok(p)
}

#[cfg(test)]
mod essais {
    use super::*;

    fn lire(texte: &str) -> Result<Parcours, String> {
        super::lire(texte, &|cle, valeur| cle == "nuages" && valeur == "non")
    }

    #[test]
    fn parcours_lisibles_et_fautifs() {
        const TETE: &str = "titre Essai\n0 etape Pause | Rien ne bouge\n";
        let p = lire(&format!(
            "# essai\n{TETE}0 pause oui\n\n1.5 photo a b.png # vue\n2 etape Autre | Soleil\n2 quitter\n"
        ))
        .unwrap();
        assert_eq!((p.titre.as_str(), p.duree, p.etapes.len()), ("Essai", 2.0, 5));
        assert_eq!(p.etapes[2], (1.5, Etape::Photo("a b.png".into())));
        assert_eq!(p.etapes[1], (0.0, Etape::Jeu(Commande::Pause(true))));
        assert_eq!(
            [0, 1, 3, 4, 9].map(|n| p.avancee(n)),
            [(0, 2), (1, 2), (1, 2), (2, 2), (2, 2)]
        );
        assert_eq!(lire(&format!("duree 90\n{TETE}")).unwrap().duree, 90.0);
        // Un test qui n'explique pas ce qu'il montre ne se lance pas.
        for muet in [
            "",
            "titre Essai\n0 quitter",
            "titre Essai\n0 pause oui\n0 etape a | b",
            "0 etape a | b",
        ] {
            assert!(lire(muet).is_err(), "{muet}");
        }
        for faux in [
            "pause oui",
            "0",
            "x pause oui",
            "0 voler",
            "2 quitter\n1 quitter",
            "0 photo",
            "nan quitter",
            "0 sauver ici",
            "0 effet nuages",
            "0 effet nuages parfois",
            "0 effet brouillard non",
            "0 etape sans rien à voir",
            "0 etape | rien",
            "duree demain",
            "0 accueil danser",
        ] {
            assert!(lire(&format!("{TETE}{faux}")).is_err(), "{faux}");
        }
    }
}
