//! Ce qui situe une image : son numéro, son instant, sa caméra et les corps. Une ligne de texte, exacte au bit près.

use std::collections::BTreeMap;

use kerr_mesures::repere::{Matrice3, Vec3};
use kerr_vue::cliche::Cliche;

/// Version du dossier de suite.
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Corps {
    /// De la caméra au centre apparent [m], axes inertiels.
    pub vers: Vec3,
    /// Des axes inertiels à ceux du corps.
    pub axes: Matrice3,
    /// Demi-axes équatorial et polaire [m].
    pub rayons: (f64, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub numero: u32,
    /// Instant du jeu, TAI [flicks].
    pub instant: i128,
    /// Temps écoulé depuis l'image d'avant, à la vitesse du joueur [flicks].
    pub pas: i128,
    pub exposition: f32,
    /// Champ vertical [rad].
    pub champ: f64,
    /// Droite, haut, arrière, en axes inertiels.
    pub axes: Matrice3,
    pub corps: Vec<Corps>,
}

/// Valeurs par corps dans une ligne.
const PAR_CORPS: usize = 14;
/// Première ligne de `images.tsv`.
pub const TITRES: &str = "numero\tinstant_tai_flicks\tpas_flicks\texposition\tchamp_rad\taxes_camera (9)\tpar corps : vers_m (3), axes (9), rayons_m (2)";

fn neuf(m: &Matrice3) -> [f64; 9] {
    let [a, b, c] = m.0;
    [a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z]
}
fn matrice(v: &[f64]) -> Matrice3 {
    Matrice3([0, 3, 6].map(|i| Vec3::new(v[i], v[i + 1], v[i + 2])))
}

impl Note {
    pub fn new(numero: u32, pas: i128, exposition: f32, c: &Cliche) -> Self {
        Self {
            numero,
            instant: c.instant.depuis_origine().en_flicks(),
            pas,
            exposition,
            champ: c.champ,
            axes: c.axes,
            corps: c
                .corps
                .iter()
                .map(|c| Corps {
                    vers: c.vers,
                    axes: c.axes,
                    rayons: c.rayons,
                })
                .collect(),
        }
    }

    /// Une ligne, sans retour. L'écriture décimale de Rust se relit au bit près.
    pub fn ecrire(&self) -> String {
        let mut o = format!(
            "{}\t{}\t{}\t{}\t{}",
            self.numero, self.instant, self.pas, self.exposition, self.champ
        );
        let mut noter = |v: &[f64]| {
            for v in v {
                o.push('\t');
                o.push_str(&v.to_string());
            }
        };
        noter(&neuf(&self.axes));
        for c in &self.corps {
            noter(&[c.vers.x, c.vers.y, c.vers.z]);
            noter(&neuf(&c.axes));
            noter(&[c.rayons.0, c.rayons.1]);
        }
        o
    }

    pub fn lire(ligne: &str) -> Option<Self> {
        let mut mots = ligne.split('\t');
        let (numero, instant, pas, exposition) = (
            mots.next()?.parse().ok()?,
            mots.next()?.parse().ok()?,
            mots.next()?.parse().ok()?,
            mots.next()?.parse().ok()?,
        );
        let v = mots
            .map(|m| m.parse().ok().filter(|v: &f64| v.is_finite()))
            .collect::<Option<Vec<f64>>>()?;
        let (tete, corps) = v.split_at_checked(10)?;
        if corps.len() % PAR_CORPS != 0 {
            return None;
        }
        Some(Self {
            numero,
            instant,
            pas,
            exposition,
            champ: tete[0],
            axes: matrice(&tete[1..]),
            corps: corps
                .as_chunks::<PAR_CORPS>()
                .0
                .iter()
                .map(|c| Corps {
                    vers: Vec3::new(c[0], c[1], c[2]),
                    axes: matrice(&c[3..12]),
                    rayons: (c[12], c[13]),
                })
                .collect(),
        })
    }
}

/// Comment la suite a été faite : des lignes « clé valeur », dans l'ordre alphabétique.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fiche(pub BTreeMap<String, String>);

impl Fiche {
    pub fn poser(&mut self, cle: &str, valeur: impl ToString) {
        // Une valeur sur plusieurs lignes en ferait d'autres clés.
        let v = valeur.to_string().replace('\n', " · ");
        self.0.insert(cle.into(), v);
    }
    pub fn lire(texte: &str) -> Option<Self> {
        let f = Self(
            texte
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| {
                    l.split_once(' ')
                        .map(|(c, v)| (c.to_owned(), v.trim().to_owned()))
                })
                .collect::<Option<_>>()?,
        );
        (f.valeur::<u32>("format") == Some(FORMAT)).then_some(f)
    }
    pub fn ecrire(&self) -> String {
        self.0.iter().map(|(c, v)| format!("{c} {v}\n")).collect()
    }
    pub fn texte(&self, cle: &str) -> Option<&str> {
        self.0.get(cle).map(String::as_str)
    }
    pub fn valeur<T: std::str::FromStr>(&self, cle: &str) -> Option<T> {
        self.texte(cle)?.parse().ok()
    }
}
