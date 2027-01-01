//! Ce que la personne a choisi pour elle-même : langue, son, cadran. Les réglages de l'image sont à part, dans `image.txt` : eux dépendent de
//! la machine.

use kerr_langue::Langue;

pub const FICHIER: &str = "preferences.txt";

#[derive(Clone, Debug, PartialEq)]
pub struct Preferences {
    /// Rien : celle du système.
    pub langue: Option<Langue>,
    /// Volume, en centièmes.
    pub son: u8,
    /// Cap, vitesse et position à l'écran.
    pub cadran: bool,
    /// Lignes d'une version plus récente, gardées telles quelles.
    autres: Vec<String>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            langue: None,
            son: crate::son::VOLUMES[0],
            cadran: true,
            autres: Vec::new(),
        }
    }
}

impl Preferences {
    /// Une valeur illisible garde celle d'avant : un fichier abîmé ne doit pas empêcher de jouer.
    pub fn lire(texte: &str) -> Self {
        let mut p = Self::default();
        for l in texte.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match l.split_once(' ') {
                Some(("langue", v)) => p.langue = Langue::lire(v).or(p.langue),
                Some(("son", v)) => p.son = crate::son::Son::lire(v).unwrap_or(p.son),
                Some(("cadran", "oui")) => p.cadran = true,
                Some(("cadran", "non")) => p.cadran = false,
                Some(("cadran", _)) => {}
                _ => p.autres.push(l.to_owned()),
            }
        }
        p
    }

    pub fn ecrire(&self) -> String {
        let mut t = String::new();
        if let Some(l) = self.langue {
            t += &format!("langue {}\n", l.code());
        }
        t += &format!(
            "son {}\ncadran {}\n",
            self.son,
            if self.cadran { "oui" } else { "non" }
        );
        for l in &self.autres {
            t += &format!("{l}\n");
        }
        t
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn les_preferences_se_relisent_et_survivent() {
        let p = Preferences {
            langue: Some(Langue::Anglais),
            son: 30,
            cadran: false,
            autres: vec!["manette droite 0.2".into()],
        };
        assert_eq!(Preferences::lire(&p.ecrire()), p);
        assert_eq!(Preferences::lire(""), Preferences::default());
        // Abîmé, ou écrit par une version future : ce qui se lit est pris, le reste est gardé.
        let t = "langue klingon\nson 900\ncadran peut-être\nson\nvoix tars\ncadran non";
        let p = Preferences::lire(t);
        assert_eq!((p.langue, p.son, p.cadran), (None, 60, false));
        assert!(p.ecrire().contains("voix tars\n"));
    }
}
