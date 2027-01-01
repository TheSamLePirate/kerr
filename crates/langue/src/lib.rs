//! Ce que le jeu dit, en français et en anglais.
//!
//! Chaque texte s'écrit dans les deux langues au même endroit. Un texte sans traduction, ou dont les deux versions n'attendent pas les mêmes
//! valeurs, arrête la compilation.

use std::fmt::Display;

pub mod textes;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Langue {
    #[default]
    Francais,
    Anglais,
}

impl Langue {
    pub const TOUTES: [Self; 2] = [Self::Francais, Self::Anglais];

    pub fn code(self) -> &'static str {
        ["fr", "en"][self as usize]
    }
    /// Son nom, dans cette langue : on la reconnaît même quand on ne lit pas l'autre.
    pub fn nom(self) -> &'static str {
        ["Français", "English"][self as usize]
    }
    pub fn autre(self) -> Self {
        Self::TOUTES[1 - self as usize]
    }
    /// « fr », « fr-CA », « en_US »… `None` : une langue que le jeu ne parle pas.
    pub fn lire(code: &str) -> Option<Self> {
        let debut = code.trim().split(['-', '_', '.']).next()?.to_lowercase();
        Self::TOUTES.into_iter().find(|l| l.code() == debut)
    }
    /// La première que le jeu parle, dans l'ordre de préférence du système. Aucune : l'anglais, le plus partagé.
    pub fn preferee(codes: impl IntoIterator<Item = String>) -> Self {
        codes
            .into_iter()
            .find_map(|c| Self::lire(&c))
            .unwrap_or(Self::Anglais)
    }
}

/// Un texte du jeu, avec `N` valeurs à placer là où il porte {0}, {1}…
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texte<const N: usize = 0>([&'static str; 2]);

impl<const N: usize> Texte<N> {
    /// Dans une constante, une faute arrête la compilation.
    pub const fn nouveau(francais: &'static str, anglais: &'static str) -> Self {
        assert!(!francais.is_empty() && !anglais.is_empty(), "texte vide");
        assert!(complet(francais, N), "valeurs du texte français");
        assert!(complet(anglais, N), "valeurs du texte anglais");
        Self([francais, anglais])
    }

    pub fn avec(self, l: Langue, valeurs: [&dyn Display; N]) -> String {
        let mut reste = self.0[l as usize];
        let mut dit = String::new();
        while let Some(i) = reste.find('{') {
            dit.push_str(&reste[..i]);
            let rang = usize::from(reste.as_bytes()[i + 1] - b'0');
            dit.push_str(&valeurs[rang].to_string());
            reste = &reste[i + 3..];
        }
        dit + reste
    }
}

impl Texte {
    pub const fn dire(self, l: Langue) -> &'static str {
        self.0[l as usize]
    }
}

/// Ce texte porte-t-il {0} à {n − 1}, chacun au moins une fois, et aucune autre accolade ?
const fn complet(t: &str, n: usize) -> bool {
    let o = t.as_bytes();
    let (mut i, mut vus) = (0, 0_u32);
    while i < o.len() {
        if o[i] == b'}' {
            return false;
        }
        if o[i] == b'{' {
            if i + 2 >= o.len() || o[i + 2] != b'}' || !o[i + 1].is_ascii_digit() {
                return false;
            }
            vus |= 1 << (o[i + 1] - b'0');
            i += 2;
        }
        i += 1;
    }
    n <= 10 && vus == (1 << n) - 1
}

/// Un nom venu des contenus : titre d'une scène, d'un corps, d'un départ.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Titre([String; 2]);

impl Titre {
    /// « Toulon » se dit pareil partout.
    pub fn partout(t: &str) -> Self {
        Self([t.to_owned(), t.to_owned()])
    }
    pub fn nouveau(francais: &str, anglais: &str) -> Self {
        Self([francais.to_owned(), anglais.to_owned()])
    }
    pub fn dire(&self, l: Langue) -> &str {
        &self.0[l as usize]
    }
}

/// Le singulier ou le pluriel. En français, zéro et un et demi sont au singulier ; en anglais, seul un l'est.
pub fn accorder<T>(l: Langue, n: f64, un: T, plusieurs: T) -> T {
    let singulier = match l {
        Langue::Francais => n.abs() < 2.0,
        Langue::Anglais => n == 1.0,
    };
    if singulier { un } else { plusieurs }
}

/// « 384 400,5 » ou « 384,400.5 ».
pub fn nombre(l: Langue, v: f64, decimales: usize) -> String {
    let (milliers, virgule) = match l {
        Langue::Francais => (' ', ','),
        Langue::Anglais => (',', '.'),
    };
    let t = format!("{:.decimales$}", v.abs());
    let (entier, reste) = t.split_once('.').unwrap_or((&t, ""));
    let mut s = String::new();
    // Un zéro négatif après arrondi n'a pas de signe.
    if v < 0.0 && t.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        s.push('−');
    }
    for (i, c) in entier.chars().enumerate() {
        if i > 0 && (entier.len() - i).is_multiple_of(3) {
            s.push(milliers);
        }
        s.push(c);
    }
    if !reste.is_empty() {
        s.push(virgule);
        s.push_str(reste);
    }
    s
}

const MOIS: [[&str; 12]; 2] = [
    [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ],
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
];

/// « 1er janvier 2027 », « 1 January 2027 » : le jour d'abord partout, aucune date ne se lit de deux façons. `mois` : de 1 à 12.
pub fn jour(l: Langue, annee: i64, mois: usize, jour: u32) -> String {
    let nom = MOIS[l as usize]
        .get(mois.wrapping_sub(1))
        .copied()
        .unwrap_or_default();
    match (l, jour) {
        (Langue::Francais, 1) => format!("1er {nom} {annee}"),
        _ => format!("{jour} {nom} {annee}"),
    }
}

/// « 12 août », « 12 August ».
pub fn jour_et_mois(l: Langue, mois: usize, j: u32) -> String {
    let t = jour(l, 0, mois, j);
    t.strip_suffix(" 0").unwrap_or(&t).to_owned()
}

/// « la Terre », « le Soleil », « the Moon », mais « Mars » tout court.
pub fn avec_article(l: Langue, nom: &str) -> String {
    match (l, nom) {
        (Langue::Francais, "Terre" | "Lune") => format!("la {nom}"),
        (Langue::Francais, "Soleil") => format!("le {nom}"),
        (Langue::Anglais, "Moon" | "Sun") => format!("the {nom}"),
        _ => nom.to_owned(),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use Langue::{Anglais, Francais};

    #[test]
    fn la_langue_du_systeme() {
        let p = |c: &[&str]| Langue::preferee(c.iter().map(|c| (*c).to_owned()));
        assert_eq!(p(&["fr-FR"]), Francais);
        assert_eq!(p(&["fr_CA.UTF-8", "en"]), Francais);
        assert_eq!(p(&["de-DE", "FR", "en-US"]), Francais);
        assert_eq!(p(&["en-GB", "fr"]), Anglais);
        // Le frison n'est pas du français.
        assert_eq!(p(&["fy-NL"]), Anglais);
        assert_eq!(p(&["frr", ""]), Anglais);
        assert_eq!(p(&[]), Anglais);
        for l in Langue::TOUTES {
            assert_eq!(Langue::lire(l.code()), Some(l));
            assert!(l.autre() != l && l.autre().autre() == l);
        }
    }

    #[test]
    fn les_valeurs_se_placent() {
        const T: Texte<2> = Texte::nouveau("{0} sur {1}, et {0}", "out of {1}, {0}");
        assert_eq!(T.avec(Francais, [&1, &"deux"]), "1 sur deux, et 1");
        assert_eq!(T.avec(Anglais, [&1, &"{0}"]), "out of {0}, 1");
    }

    /// Ce que la compilation refuse.
    #[test]
    fn un_texte_mal_ecrit_est_refuse() {
        for (t, n) in [("a", 0), ("{0}", 1), ("{1} {0} {1}", 2), ("Échap {0} %", 1)] {
            assert!(complet(t, n), "{t}");
        }
        for (t, n) in [
            ("a", 1),
            ("{0}", 0),
            ("{1}", 1),
            ("{0} {2}", 2),
            ("{", 0),
            ("}", 0),
            ("{x}", 0),
            ("{0", 1),
        ] {
            assert!(!complet(t, n), "{t}");
        }
    }

    #[test]
    fn nombres_des_deux_cotes() {
        for (v, d, fr, en) in [
            (0.0, 0, "0", "0"),
            (999.4, 0, "999", "999"),
            (1000.0, 0, "1 000", "1,000"),
            (-1234.56, 1, "−1 234,6", "−1,234.6"),
            (-0.01, 1, "0,0", "0.0"),
            (12_345_678.0, 2, "12 345 678,00", "12,345,678.00"),
        ] {
            assert_eq!(
                (nombre(Francais, v, d), nombre(Anglais, v, d)),
                (fr.into(), en.into())
            );
        }
    }

    #[test]
    fn accords_dates_et_articles() {
        for (n, fr, en) in [
            (0.0, "jour", "days"),
            (1.0, "jour", "day"),
            (1.5, "jour", "days"),
            (2.0, "jours", "days"),
        ] {
            assert_eq!(accorder(Francais, n, "jour", "jours"), fr);
            assert_eq!(accorder(Anglais, n, "day", "days"), en);
        }
        assert_eq!(jour(Francais, 2027, 1, 1), "1er janvier 2027");
        assert_eq!(jour(Anglais, 2027, 8, 1), "1 August 2027");
        assert_eq!(jour_et_mois(Francais, 7, 1), "1er juillet");
        assert_eq!(jour_et_mois(Anglais, 10, 20), "20 October");
        assert_eq!(avec_article(Francais, "Terre"), "la Terre");
        assert_eq!(avec_article(Anglais, "Earth"), "Earth");
        assert_eq!(avec_article(Anglais, "Moon"), "the Moon");
    }
}
