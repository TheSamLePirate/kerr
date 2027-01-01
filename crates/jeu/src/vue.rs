//! Une vue notée par le joueur : de quoi retrouver exactement ce qu'il regardait. Un fichier de texte, une donnée par ligne.
//!
//! Il dit la scène, l'instant, la caméra et les réglages. Il ne dit ni qui joue, ni où sont ses fichiers.

use std::fmt::Write as _;

use kerr_langue::{Langue, textes};
use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::temps::{DateUtc, Duree, Instant, Tai};
use kerr_vue::point::Point;

const TITRE: &str = "kerr-vue 1";

#[derive(Clone, Debug, PartialEq)]
pub struct Vue {
    pub scene: String,
    pub instant: Instant<Tai>,
    pub pause: bool,
    pub vitesse: f64,
    pub point: Point,
    /// Du centre au sol sous la caméra [m], si ce sol est connu.
    pub sol: Option<f64>,
    /// Réglages de l'image, par clé, puis ce que l'hôte ajoute : taille, révision, machine.
    pub reglages: Vec<(String, String)>,
    pub notes: Vec<(String, String)>,
}

impl Vue {
    /// Hauteur de la caméra au-dessus du sol [m], si ce sol est connu.
    pub fn hauteur(&self) -> Option<f64> {
        self.sol.map(|s| self.point.distance.0 - s)
    }

    pub fn note(&self, cle: &str) -> Option<&str> {
        self.notes.iter().find(|n| n.0 == cle).map(|n| n.1.as_str())
    }

    /// En une ligne, pour une personne.
    pub fn resume(&self, l: Langue) -> String {
        let p = &self.point;
        let court = |n: &Nom| n.to_string().split(':').next_back().unwrap_or("").to_owned();
        let mut t = textes::VUE_PLACE.avec(
            l,
            [
                &court(&p.ancre),
                &format_args!("{:.4}", p.longitude.0.to_degrees()),
                &format_args!("{:.4}", p.latitude.0.to_degrees()),
            ],
        );
        t += &match self.hauteur() {
            Some(h) if h < 10_000.0 => textes::VUE_DU_SOL.avec(l, [&format_args!("{h:.1} m")]),
            Some(h) => textes::VUE_DU_SOL.avec(l, [&format_args!("{:.1} km", h / 1000.0)]),
            None => textes::VUE_DU_CENTRE.avec(l, [&format_args!("{:.0} km", p.distance.0 / 1000.0)]),
        };
        if p.cible != p.ancre {
            t += &textes::VUE_REGARD.avec(l, [&court(&p.cible)]);
        }
        if let Ok((d, _)) = DateUtc::depuis_tai(self.instant) {
            let _ = write!(t, ", {d}");
        }
        t
    }

    pub fn ecrire(&self) -> String {
        let p = &self.point;
        // La forme décimale de Rust se relit au bit près. Angles en radians, distances en mètres.
        let mut t = format!("{TITRE}\n# {}\n", self.resume(Langue::Francais));
        let mut dire = |cle: &str, v: &dyn std::fmt::Display| {
            let _ = writeln!(t, "{cle} {v}");
        };
        let oui = |b: bool| if b { "oui" } else { "non" };
        dire("scene", &self.scene);
        dire("instant", &self.instant.depuis_origine().en_flicks());
        dire("pause", &oui(self.pause));
        dire("vitesse", &self.vitesse);
        dire("ancre", &p.ancre);
        dire("cible", &p.cible);
        dire("solidaire", &oui(p.solidaire));
        dire("longitude", &p.longitude.0);
        dire("latitude", &p.latitude.0);
        dire("distance", &p.distance.0);
        dire("champ", &p.champ.0);
        dire("ecart-droite", &p.ecart.0.0);
        dire("ecart-haut", &p.ecart.1.0);
        dire("cap", &p.cap.0);
        dire("correction", &p.correction);
        if let Some(s) = self.sol {
            dire("sol", &s);
        }
        for (genre, liste) in [("reglage", &self.reglages), ("note", &self.notes)] {
            for (c, v) in liste {
                dire(genre, &format_args!("{c} {}", v.replace('\n', " ")));
            }
        }
        t
    }

    pub fn lire(texte: &str) -> Result<Self, String> {
        let mut lignes = texte
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        if lignes.next() != Some(TITRE) {
            return Err(format!("une vue commence par « {TITRE} »"));
        }
        let (mut simples, mut reglages, mut notes) =
            (std::collections::BTreeMap::new(), Vec::new(), Vec::new());
        for l in lignes {
            let faute = || format!("« {l} » illisible");
            let (cle, v) = l.split_once(' ').ok_or_else(faute)?;
            let liste = match cle {
                "reglage" => &mut reglages,
                "note" => &mut notes,
                _ => {
                    if simples.insert(cle, v).is_some() {
                        return Err(format!("« {cle} » donné deux fois"));
                    }
                    continue;
                }
            };
            let (c, v) = v.split_once(' ').ok_or_else(faute)?;
            liste.push((c.to_owned(), v.to_owned()));
        }
        let mut texte = |c: &str| simples.remove(c).ok_or_else(|| format!("« {c} » manque"));
        let nombre = |t: &str| {
            t.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("« {t} » n'est pas un nombre"))
        };
        let oui = |t: &str| match t {
            "oui" => Ok(true),
            "non" => Ok(false),
            _ => Err(format!("« {t} » : oui ou non attendu")),
        };
        let nom = |t: &str| Nom::new(t).map_err(|_| format!("« {t} » n'est pas un nom"));
        let radians = |t: &str| nombre(t).map(Radians);
        let scene = texte("scene")?.to_owned();
        // Il devient un nom de fichier.
        if !scene
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        {
            return Err(format!("« {scene} » n'est pas une scène"));
        }
        let instant = texte("instant")?
            .parse()
            .map_err(|_| "instant illisible".to_owned())?;
        let v = Self {
            scene,
            instant: Instant::new(Duree::flicks(instant)),
            pause: oui(texte("pause")?)?,
            vitesse: nombre(texte("vitesse")?)?,
            point: Point {
                ancre: nom(texte("ancre")?)?,
                cible: nom(texte("cible")?)?,
                solidaire: oui(texte("solidaire")?)?,
                longitude: radians(texte("longitude")?)?,
                latitude: radians(texte("latitude")?)?,
                distance: Metres(nombre(texte("distance")?)?),
                champ: radians(texte("champ")?)?,
                ecart: (radians(texte("ecart-droite")?)?, radians(texte("ecart-haut")?)?),
                cap: radians(texte("cap")?)?,
                correction: nombre(texte("correction")?)?,
            },
            sol: texte("sol").ok().map(nombre).transpose()?,
            reglages,
            notes,
        };
        match simples.keys().next() {
            Some(c) => Err(format!("« {c} » inconnu")),
            None => Ok(v),
        }
    }
}
