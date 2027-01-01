//! Réglages de l'image : chaque effet s'allume, s'éteint ou se dose, et quatre niveaux règlent tout d'un coup.
//!
//! Ils n'appartiennent pas à la partie : la même sauvegarde s'ouvre sur une machine rapide ou lente.

use kerr_langue::{Langue, Texte, textes};

use crate::moteur::Effets;

pub const FICHIER: &str = "image.txt";

/// Noms des niveaux et des mailles dans les fichiers, puis à l'écran.
const NIVEAUX: [&str; 4] = ["économe", "équilibré", "beau", "maximum"];
const NIVEAUX_DITS: [Texte; 4] = [textes::ECONOME, textes::EQUILIBRE, textes::BEAU, textes::MAXIMUM];
/// Un point sur un, sur quatre, sur neuf, sur seize.
const MAILLES: [&str; 4] = ["pleine", "moitié", "tiers", "quart"];
const MAILLES_DITES: [Texte; 4] = [textes::PLEINE, textes::MOITIE, textes::TIERS, textes::QUART];
const PAS_NUAGES: [u32; 5] = [0, 12, 20, 32, 48];

fn niveau(i: usize) -> Effets {
    let e = Effets::default();
    match i {
        0 => Effets {
            pas_nuages: 12,
            maille_nuages: 4,
            ..e
        },
        1 => Effets {
            maille_nuages: 4,
            ..e
        },
        2 => e,
        _ => Effets {
            pas_nuages: 32,
            maille_nuages: 1,
            ..e
        },
    }
}

/// Une ligne du panneau. `cle` : son nom dans le fichier et dans les parcours.
struct Ligne {
    cle: &'static str,
    nom: Texte,
    genre: Genre,
}
enum Genre {
    Niveau,
    Oui(fn(&mut Effets) -> &mut bool),
    Pas,
    Maille,
    /// Valeur, bornes et pas.
    Dose(fn(&mut Effets) -> &mut f32, f32, f32),
}

const LIGNES: [Ligne; 21] = [
    Ligne {
        cle: "niveau",
        nom: textes::NIVEAU,
        genre: Genre::Niveau,
    },
    Ligne {
        cle: "definition",
        nom: textes::DEFINITION,
        genre: Genre::Dose(|e| &mut e.definition, 0.5, 1.0),
    },
    Ligne {
        cle: "tenir-30",
        nom: textes::TENIR_30,
        genre: Genre::Oui(|e| &mut e.tenir_30),
    },
    Ligne {
        cle: "etoiles",
        nom: textes::ETOILES,
        genre: Genre::Oui(|e| &mut e.etoiles),
    },
    Ligne {
        cle: "nuages",
        nom: textes::NUAGES,
        genre: Genre::Oui(|e| &mut e.nuages),
    },
    Ligne {
        cle: "volume",
        nom: textes::VOLUME,
        genre: Genre::Pas,
    },
    Ligne {
        cle: "finesse-nuages",
        nom: textes::FINESSE_NUAGES,
        genre: Genre::Maille,
    },
    Ligne {
        cle: "ombres-nuages",
        nom: textes::OMBRES_NUAGES,
        genre: Genre::Oui(|e| &mut e.ombres_nuages),
    },
    Ligne {
        cle: "ombres-air",
        nom: textes::OMBRES_AIR,
        genre: Genre::Oui(|e| &mut e.ombres_air),
    },
    Ligne {
        cle: "relief",
        nom: textes::RELIEF,
        genre: Genre::Oui(|e| &mut e.relief),
    },
    Ligne {
        cle: "ombres-relief",
        nom: textes::OMBRES_RELIEF,
        genre: Genre::Oui(|e| &mut e.ombres_relief),
    },
    Ligne {
        cle: "detail-lune",
        nom: textes::DETAIL_LUNE,
        genre: Genre::Oui(|e| &mut e.detail_lune),
    },
    Ligne {
        cle: "detail-sol",
        nom: textes::DETAIL_SOL,
        genre: Genre::Oui(|e| &mut e.detail_sol),
    },
    Ligne {
        cle: "air",
        nom: textes::AIR,
        genre: Genre::Oui(|e| &mut e.air),
    },
    Ligne {
        cle: "reflets",
        nom: textes::REFLETS,
        genre: Genre::Oui(|e| &mut e.reflets),
    },
    Ligne {
        cle: "villes",
        nom: textes::VILLES,
        genre: Genre::Oui(|e| &mut e.villes),
    },
    Ligne {
        cle: "halo",
        nom: textes::HALO,
        genre: Genre::Oui(|e| &mut e.halo),
    },
    Ligne {
        cle: "contraste",
        nom: textes::CONTRASTE,
        genre: Genre::Dose(|e| &mut e.contraste, 0.8, 1.6),
    },
    Ligne {
        cle: "couleur",
        nom: textes::COULEUR,
        genre: Genre::Dose(|e| &mut e.couleur, 0.0, 1.6),
    },
    Ligne {
        cle: "ombres-ouvertes",
        nom: textes::OMBRES_OUVERTES,
        genre: Genre::Dose(|e| &mut e.ombres_ouvertes, 0.0, 1.0),
    },
    Ligne {
        cle: "neutre",
        nom: textes::NEUTRE,
        genre: Genre::Niveau,
    },
];
const NEUTRE: usize = LIGNES.len() - 1;

/// Niveau au premier lancement. D-038.
const DEPART: usize = 1;
/// Définition de l'image au premier lancement. Choix de Sam (D-039) : près de deux fois plus d'images, quelques petits cratères en moins.
const DEFINITION: f32 = 0.66;

#[derive(Clone, Debug, PartialEq)]
pub struct Reglages {
    pub effets: Effets,
    pub choisie: usize,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            effets: Effets {
                definition: DEFINITION,
                tenir_30: true,
                ..niveau(DEPART)
            },
            choisie: 0,
        }
    }
}

impl Reglages {
    /// Lignes à montrer : nom, valeur.
    pub fn lignes(&self, l: Langue) -> Vec<(&'static str, String)> {
        let mut e = self.effets;
        let oui = |b: bool| if b { textes::OUI } else { textes::NON }.dire(l).to_owned();
        LIGNES
            .iter()
            .enumerate()
            .map(|(i, ligne)| {
                let valeur = match ligne.genre {
                    _ if i == NEUTRE => oui(neutre(&e)),
                    Genre::Niveau => self
                        .niveau()
                        .map_or(textes::PERSONNEL, |n| NIVEAUX_DITS[n])
                        .dire(l)
                        .into(),
                    Genre::Oui(f) => oui(*f(&mut e)),
                    Genre::Pas if e.pas_nuages == 0 => textes::PLATS.dire(l).into(),
                    Genre::Pas => textes::PAS.avec(l, [&e.pas_nuages]),
                    Genre::Maille => MAILLES_DITES
                        [e.maille_nuages.clamp(1, MAILLES.len() as u32) as usize - 1]
                        .dire(l)
                        .into(),
                    Genre::Dose(f, ..) => {
                        textes::POUR_CENT.avec(l, [&format_args!("{:.0}", *f(&mut e) * 100.0)])
                    }
                };
                (ligne.nom.dire(l), valeur)
            })
            .collect()
    }

    /// Niveau dont on ne s'est pas écarté. Étoiles, contraste et couleur sont affaire de goût, la définition d'écran : ils ne comptent pas.
    fn niveau(&self) -> Option<usize> {
        (0..NIVEAUX.len()).find(|&i| {
            let n = niveau(i);
            Effets {
                etoiles: n.etoiles,
                contraste: n.contraste,
                couleur: n.couleur,
                ombres_ouvertes: n.ombres_ouvertes,
                definition: n.definition,
                tenir_30: n.tenir_30,
                ..self.effets
            } == n
        })
    }

    pub fn monter(&mut self, sens: isize) {
        self.choisie = (self.choisie as isize + sens).rem_euclid(LIGNES.len() as isize) as usize;
    }

    /// Change la ligne choisie d'un cran. `plus` : flèche droite.
    pub fn changer(&mut self, plus: bool) {
        let e = &mut self.effets;
        let cran = |i: usize, n: usize| {
            if plus {
                (i + 1).min(n - 1)
            } else {
                i.saturating_sub(1)
            }
        };
        match LIGNES[self.choisie].genre {
            _ if self.choisie == NEUTRE => developper(e, !neutre(e)),
            Genre::Niveau => {
                let n = self.niveau().map_or(DEPART, |n| cran(n, NIVEAUX.len()));
                self.prendre(n);
            }
            Genre::Oui(f) => *f(e) ^= true,
            Genre::Pas => {
                let i = PAS_NUAGES.iter().rposition(|&p| p <= e.pas_nuages).unwrap_or(0);
                e.pas_nuages = PAS_NUAGES[cran(i, PAS_NUAGES.len())];
            }
            Genre::Maille => {
                // Vers la droite, plus fin.
                let n = MAILLES.len();
                let place = n - e.maille_nuages.clamp(1, n as u32) as usize;
                e.maille_nuages = (n - cran(place, n)) as u32;
            }
            Genre::Dose(f, bas, haut) => {
                let v = f(e);
                *v = (((*v + if plus { 0.05 } else { -0.05 }) * 100.0).round() / 100.0).clamp(bas, haut);
            }
        }
    }

    fn prendre(&mut self, n: usize) {
        self.effets = Effets {
            etoiles: self.effets.etoiles,
            contraste: self.effets.contraste,
            couleur: self.effets.couleur,
            ombres_ouvertes: self.effets.ombres_ouvertes,
            definition: self.effets.definition,
            tenir_30: self.effets.tenir_30,
            ..niveau(n)
        };
    }

    /// « nuages non », « volume 32 », « niveau beau ». Rend faux si la clé ou la valeur est inconnue.
    pub fn poser(&mut self, cle: &str, valeur: &str) -> bool {
        let e = &mut self.effets;
        let bascule = match valeur {
            "oui" => Some(true),
            "non" => Some(false),
            _ => None,
        };
        let Some((i, l)) = LIGNES.iter().enumerate().find(|(_, l)| l.cle == cle) else {
            return false;
        };
        match (&l.genre, bascule) {
            (_, Some(b)) if i == NEUTRE => developper(e, b),
            (Genre::Niveau, _) if i != NEUTRE => match NIVEAUX.iter().position(|n| *n == valeur) {
                Some(n) => self.prendre(n),
                None => return false,
            },
            (Genre::Oui(f), Some(b)) => *f(e) = b,
            (Genre::Pas, _) => match valeur.parse() {
                Ok(n) if n <= 64 => e.pas_nuages = n,
                _ => return false,
            },
            (Genre::Maille, _) => match MAILLES.iter().position(|m| *m == valeur) {
                Some(m) => e.maille_nuages = m as u32 + 1,
                None => return false,
            },
            (Genre::Dose(f, bas, haut), _) => match valeur.parse::<f32>() {
                Ok(v) if (*bas..=*haut).contains(&v) => *f(e) = v,
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    pub fn ecrire(&self) -> String {
        let mut e = self.effets;
        LIGNES[1..NEUTRE]
            .iter()
            .map(|l| match l.genre {
                Genre::Oui(f) => format!("{} {}\n", l.cle, oui(*f(&mut e))),
                Genre::Pas => format!("{} {}\n", l.cle, e.pas_nuages),
                Genre::Maille => format!(
                    "{} {}\n",
                    l.cle,
                    MAILLES[e.maille_nuages.clamp(1, MAILLES.len() as u32) as usize - 1]
                ),
                Genre::Dose(f, ..) => format!("{} {}\n", l.cle, *f(&mut e)),
                Genre::Niveau => String::new(),
            })
            .collect()
    }

    /// Une ligne inconnue ou abîmée est ignorée : un vieux fichier ne doit pas empêcher de jouer.
    pub fn lire(texte: &str) -> Self {
        let mut r = Self::default();
        for l in texte.lines() {
            if let Some((cle, valeur)) = l.split_once(' ') {
                r.poser(cle, valeur.trim());
            }
        }
        r
    }
}

fn oui(b: bool) -> String {
    if b { "oui" } else { "non" }.into()
}
fn neutre(e: &Effets) -> bool {
    e.contraste == 1.0 && e.couleur == 1.0 && e.ombres_ouvertes == 0.0
}
fn developper(e: &mut Effets, neutre: bool) {
    let d = Effets::default();
    (e.contraste, e.couleur, e.ombres_ouvertes) = if neutre {
        (1.0, 1.0, 0.0)
    } else {
        (d.contraste, d.couleur, d.ombres_ouvertes)
    };
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn chaque_ligne_change_et_revient() {
        for (i, l) in LIGNES.iter().enumerate() {
            let mut r = Reglages {
                choisie: i,
                ..Reglages::default()
            };
            let avant = r.lignes(Langue::Francais)[i].1.clone();
            // Une valeur déjà au plus bas part dans l'autre sens.
            r.changer(false);
            let au_bout = r.lignes(Langue::Francais)[i].1 == avant;
            if au_bout {
                r.changer(true);
            }
            assert_ne!(r.lignes(Langue::Francais)[i].1, avant, "{}", l.cle);
            r.changer(!au_bout);
            assert_eq!(r.lignes(Langue::Francais)[i].1, avant, "{}", l.cle);
            // Au bout de sa course, une valeur reste dans ses bornes et se relit.
            for _ in 0..40 {
                r.changer(true);
            }
            let relu = Reglages::lire(&r.ecrire());
            assert_eq!(relu.effets, r.effets, "{}", l.cle);
        }
    }

    #[test]
    fn niveaux_et_gouts() {
        let mut r = Reglages::default();
        assert_eq!(r.lignes(Langue::Francais)[0].1, "équilibré");
        assert_eq!(r.lignes(Langue::Anglais)[0].1, "balanced");
        // Le fichier, lui, ne change pas de langue.
        assert!(r.ecrire().contains("finesse-nuages quart"));
        // Un réglage enregistré avant ce choix, ou à cent pour cent, reste celui du joueur.
        assert_eq!(r.effets.definition, 0.66);
        assert_eq!(Reglages::lire("definition 1\n").effets.definition, 1.0);
        assert!(r.poser("contraste", "1") && r.poser("etoiles", "non") && r.poser("niveau", "maximum"));
        assert!(r.effets.maille_nuages == 1 && !r.effets.etoiles && r.effets.contraste == 1.0);
        assert!(r.poser("nuages", "non"));
        assert_eq!(r.lignes(Langue::Francais)[0].1, "personnel");
        for (c, v) in [
            ("nuages", "peut-être"),
            ("volume", "900"),
            ("contraste", "9"),
            ("rien", "oui"),
            ("niveau", "x"),
        ] {
            assert!(!r.poser(c, v), "{c} {v}");
        }
        r.monter(-2);
        assert_eq!(r.choisie, LIGNES.len() - 2);
        assert_eq!(
            Reglages::lire("nuages\nvolume abc\n\nair non\n").effets,
            Effets {
                air: false,
                ..Reglages::default().effets
            }
        );
    }
}
