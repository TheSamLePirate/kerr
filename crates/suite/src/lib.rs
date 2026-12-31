//! Suite d'images : ce que le moteur a montré, image par image, avec de quoi le prouver.
//!
//! Une suite est un dossier. `suite.txt` dit comment elle a été faite, `images.tsv` note chaque image, `canaux/` garde les grandeurs du
//! moteur en OpenEXR sans perte, `vues/` l'image telle qu'elle se voit. L'examen suit chaque point du monde d'une image à l'autre par sa
//! distance mesurée, sans deviner son mouvement. Plan, C06.
//!
//! Ni carte graphique, ni fil, ni horloge.

pub mod comparer;
pub mod defauts;
pub mod examen;
pub mod fichier;
pub mod note;
pub mod suivi;

/// Un point de l'image est rangé par ligne, du coin haut gauche.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub note: note::Note,
    pub taille: (usize, usize),
    /// Rouge, vert, bleu exposés, puis part du ciel visible. Tels que le moteur les a, en demi-flottants. La luminance [cd/m²] est la
    /// valeur divisée par `note.exposition`.
    pub lumiere: Vec<[u16; 4]>,
    /// Distance de la caméra à la surface, le long du rayon [m]. Zéro : aucune surface.
    pub distance: Vec<f32>,
    /// Rang du corps dans la scène, compté depuis un. Zéro : le ciel.
    pub corps: Vec<f32>,
    /// Part du point couverte par ce corps.
    pub part: Vec<f32>,
    /// Part cachée par les nuages en volume.
    pub nuages: Vec<f32>,
    /// Niveau de tuile montré par la couleur, puis par le relief, et niveau que ce point peut montrer.
    pub couleur: Vec<f32>,
    pub relief: Vec<f32>,
    pub possible: Vec<f32>,
    /// Côté d'un point au sol [m].
    pub point: Vec<f32>,
}

impl Image {
    /// Canaux en pleine précision, avec leur nom dans le fichier et leur sens.
    pub(crate) fn canaux(&self) -> [(&'static str, &'static str, &Vec<f32>); 8] {
        let [a, b, c, d, e, f, g, h] = CANAUX;
        [
            (a.0, a.1, &self.distance),
            (b.0, b.1, &self.corps),
            (c.0, c.1, &self.part),
            (d.0, d.1, &self.nuages),
            (e.0, e.1, &self.couleur),
            (f.0, f.1, &self.relief),
            (g.0, g.1, &self.possible),
            (h.0, h.1, &self.point),
        ]
    }

    /// Empreinte de tout ce que l'image contient, au bit près. Calculée avant l'écriture et après la lecture.
    pub fn empreinte(&self) -> kerr_mesures::releve::Empreinte {
        use kerr_mesures::releve::Puits;
        let mut e = kerr_mesures::releve::Empreinte::default();
        let mut o: Vec<u8> = self
            .lumiere
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        e.octets("lumiere", &o);
        for (nom, _, v) in self.canaux() {
            o.clear();
            o.extend(v.iter().flat_map(|v| v.to_le_bytes()));
            e.octets(nom, &o);
        }
        e
    }

    /// Luminance du point telle que l'image l'expose, sans unité.
    pub(crate) fn claire(&self, i: usize) -> f32 {
        let [r, v, b, _] = self.lumiere[i].map(|x| exr::prelude::f16::from_bits(x).to_f32());
        0.2126 * r + 0.7152 * v + 0.0722 * b
    }
}

/// Canaux en pleine précision : nom, sens et unité. Écrits dans chaque fichier.
pub(crate) const CANAUX: [(&str, &str); 8] = [
    (
        "Z",
        "distance de la caméra à la surface, le long du rayon [m]. 0 : aucune surface",
    ),
    ("corps", "rang du corps dans la scène, depuis 1. 0 : ciel"),
    ("part", "part du point couverte par ce corps"),
    ("nuages", "part cachée par les nuages en volume"),
    ("detail.couleur", "niveau de tuile montré par la couleur"),
    ("detail.relief", "niveau de tuile montré par le relief"),
    ("detail.possible", "niveau que ce point peut montrer"),
    ("detail.point", "côté d'un point au sol [m]"),
];
