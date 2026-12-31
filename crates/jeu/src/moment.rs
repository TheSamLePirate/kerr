//! Un moment de jeu gardé image par image : la caméra, l'instant, le temps écoulé et les réglages. De quoi le refilmer plus tard, à une
//! autre définition ou avec d'autres canaux, sans avoir prévu de l'enregistrer. Plan, C06, V-05 et V-06.
//!
//! La caméra est notée là où elle était, et non le geste qui l'y a menée : un moment se refilme même si les commandes changent.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::Arc;

use kerr_mesures::angle::Radians;
use kerr_mesures::repere::{Barycentrique, Matrice3, Position, Vec3, Vitesse};
use kerr_mesures::temps::{Duree, Instant, Tai};
use kerr_vue::cliche::Cliche;
use kerr_vue::point::{Camera, ErreurVue};

use crate::partie::Partie;
use crate::vue::Vue;

const TITRE: &str = "kerr-moment 1";
/// Sépare la vue des images.
const IMAGES: &str = "images";
/// Nombres d'une ligne : place, vitesse, axes, champ, correction.
const NOMBRES: usize = 17;

/// Réglages de l'image, par clé.
pub type Reglages = Vec<(String, String)>;

/// Une image telle qu'elle a été dessinée.
#[derive(Clone, Debug, PartialEq)]
pub struct Prise {
    /// Temps réel depuis l'image d'avant.
    pub ecoule: Duree,
    /// Rien ne la relie à celle d'avant : saut, ou scène neuve.
    pub coupe: bool,
    pub instant: Instant<Tai>,
    pub camera: Camera,
    pub correction: f64,
    /// Partagés par toutes les images qui les ont.
    pub reglages: Arc<Reglages>,
}

impl Prise {
    pub fn cliche(&self, partie: &Partie) -> Result<Cliche, ErreurVue> {
        Cliche::prendre(partie.systeme(), &self.camera, self.correction, self.instant)
    }
}

/// Les dernières secondes, en mémoire bornée.
#[derive(Debug)]
pub struct Memoire {
    images: VecDeque<Prise>,
    total: Duree,
    duree: Duree,
    combien: usize,
}

impl Memoire {
    /// `combien` : images au plus, quelle que soit la cadence.
    pub fn new(duree: Duree, combien: usize) -> Self {
        Self {
            images: VecDeque::new(),
            total: Duree::ZERO,
            duree,
            combien: combien.max(1),
        }
    }

    pub fn noter(&mut self, p: Prise) {
        self.total = self.total + p.ecoule;
        self.images.push_back(p);
        // La première image n'a pas de durée utile : ce qui la précède est parti.
        while self.images.len() > self.combien || self.duree_gardee() > self.duree {
            let Some(p) = self.images.pop_front() else { break };
            self.total = self.total - p.ecoule;
        }
    }

    fn duree_gardee(&self) -> Duree {
        self.images.front().map_or(Duree::ZERO, |p| self.total - p.ecoule)
    }

    /// Une autre scène commence : l'ancienne ne s'y refilme pas.
    pub fn vider(&mut self) {
        self.images.clear();
        self.total = Duree::ZERO;
    }

    /// `vue` : la dernière image, avec ce que l'hôte en dit.
    pub fn garder(&self, vue: Vue) -> Moment {
        Moment {
            vue,
            images: self.images.iter().cloned().collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub vue: Vue,
    pub images: Vec<Prise>,
}

impl Moment {
    /// De la première image à la dernière.
    pub fn duree(&self) -> Duree {
        self.images.iter().skip(1).fold(Duree::ZERO, |d, p| d + p.ecoule)
    }

    pub fn ecrire(&self) -> String {
        let mut t = format!("{TITRE}\n{}{IMAGES}\n", self.vue.ecrire());
        let mut connus: Vec<&Arc<Reglages>> = Vec::new();
        for p in &self.images {
            // Presque toujours les mêmes que l'image d'avant.
            let rang = match connus.iter().rposition(|r| *r == &p.reglages) {
                Some(r) => r,
                None => {
                    t.push_str("reglages");
                    for (c, v) in p.reglages.iter() {
                        let _ = write!(t, "\t{c} {}", v.replace(['\n', '\t'], " "));
                    }
                    t.push('\n');
                    connus.push(&p.reglages);
                    connus.len() - 1
                }
            };
            let _ = write!(
                t,
                "image\t{}\t{}\t{}\t{rang}",
                p.ecoule.en_flicks(),
                if p.coupe { "coupe" } else { "suite" },
                p.instant.depuis_origine().en_flicks()
            );
            let c = &p.camera;
            let [a, b, d] = c.axes.0;
            for v in [c.position.v, c.vitesse.v, a, b, d] {
                let _ = write!(t, "\t{}\t{}\t{}", v.x, v.y, v.z);
            }
            let _ = writeln!(t, "\t{}\t{}", c.champ.0, p.correction);
        }
        t
    }

    pub fn est(texte: &str) -> bool {
        texte.lines().next().map(str::trim) == Some(TITRE)
    }

    pub fn lire(texte: &str) -> Result<Self, String> {
        let reste = texte
            .strip_prefix(TITRE)
            .ok_or_else(|| format!("un moment commence par « {TITRE} »"))?;
        let (vue, lignes) = reste
            .split_once(&format!("\n{IMAGES}\n"))
            .ok_or("un moment sans images")?;
        let vue = Vue::lire(vue)?;
        let mut jeux: Vec<Arc<Reglages>> = Vec::new();
        let mut images = Vec::new();
        for (i, l) in lignes.lines().enumerate().filter(|l| !l.1.is_empty()) {
            let faute = || format!("ligne {} après « {IMAGES} » illisible", i + 1);
            let mots: Vec<&str> = l.split('\t').collect();
            match mots[..] {
                ["reglages", ref paires @ ..] => {
                    let jeu: Option<Reglages> = paires
                        .iter()
                        .map(|p| p.split_once(' ').map(|(c, v)| (c.to_owned(), v.to_owned())))
                        .collect();
                    jeux.push(Arc::new(jeu.ok_or_else(faute)?));
                }
                ["image", ecoule, lien, instant, rang, ref nombres @ ..] => {
                    let n: Vec<f64> = nombres
                        .iter()
                        .map(|m| m.parse().ok().filter(|v: &f64| v.is_finite()))
                        .collect::<Option<_>>()
                        .filter(|n: &Vec<f64>| n.len() == NOMBRES)
                        .ok_or_else(faute)?;
                    let trois = |k: usize| Vec3::new(n[k], n[k + 1], n[k + 2]);
                    let entier = |m: &str| m.parse::<i128>().map(Duree::flicks).map_err(|_| faute());
                    let ecoule = entier(ecoule)?;
                    if ecoule < Duree::ZERO {
                        return Err(faute());
                    }
                    images.push(Prise {
                        ecoule,
                        coupe: match lien {
                            "coupe" => true,
                            "suite" => false,
                            _ => return Err(faute()),
                        },
                        instant: Instant::new(entier(instant)?),
                        camera: Camera {
                            position: Position::<Barycentrique>::new(trois(0)),
                            vitesse: Vitesse::<Barycentrique>::new(trois(3)),
                            axes: Matrice3([trois(6), trois(9), trois(12)]),
                            champ: Radians(n[15]),
                        },
                        correction: n[16],
                        reglages: rang
                            .parse::<usize>()
                            .ok()
                            .and_then(|r| jeux.get(r))
                            .ok_or_else(faute)?
                            .clone(),
                    });
                }
                _ => return Err(faute()),
            }
        }
        if images.is_empty() {
            return Err("un moment sans images".into());
        }
        Ok(Self { vue, images })
    }
}
