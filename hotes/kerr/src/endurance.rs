//! Changements de scène répétés : ce qu'une scène laisse derrière elle se voit au retour de la même scène.

use std::collections::BTreeMap;

use kerr_rendu::peripherique::Vivants;

/// Images dessinées avant de compter : les tuiles arrivent, les copies passagères sont rendues.
const POSE: u32 = 40;
/// Un changement sur quatre coupe le chargement en cours, après quelques images. Quatre et trois scènes sont premiers
/// entre eux : chacune est coupée à son tour.
const COUPE_TOUS_LES: u32 = 4;
const COUPE_APRES: u32 = 4;

pub struct Endurance {
    noms: Vec<String>,
    total: u32,
    faits: u32,
    coupes: u32,
    images: u32,
    /// Par scène, un relevé à chaque passage, une fois posée.
    releves: BTreeMap<String, Vec<Vivants>>,
}

impl Endurance {
    pub fn new(noms: Vec<String>, total: u32) -> Self {
        Self {
            noms,
            total,
            faits: 0,
            coupes: 0,
            images: 0,
            releves: BTreeMap::new(),
        }
    }

    /// Changements faits et demandés.
    pub fn avancee(&self) -> (u32, u32) {
        (self.faits, self.total)
    }

    /// Tous les changements faits, et la dernière scène posée.
    pub fn finie(&self) -> bool {
        self.faits >= self.total && self.images >= 3 * POSE
    }

    /// À chaque image. Rend la scène à charger maintenant, s'il est temps.
    pub fn avancer(
        &mut self,
        courante: &str,
        charge: bool,
        vivants: impl FnOnce() -> Vivants,
    ) -> Option<String> {
        self.images += 1;
        if self.faits >= self.total {
            if charge {
                self.images = 0;
            }
            return None;
        }
        if charge {
            // Le dernier changement va au bout : il est compté.
            let coupe = self.faits % COUPE_TOUS_LES == 1 && self.faits + 1 < self.total;
            if !coupe || self.images < COUPE_APRES {
                return None;
            }
            self.coupes += 1;
        } else {
            if self.images < POSE {
                return None;
            }
            let v = vivants();
            self.releves.entry(courante.to_owned()).or_default().push(v);
        }
        self.images = 0;
        self.faits += 1;
        self.noms
            .get(self.faits as usize % self.noms.len().max(1))
            .cloned()
    }

    /// Compte rendu, et vrai si chaque scène est revenue à ce qu'elle occupait la première fois.
    pub fn bilan(&self) -> (String, bool) {
        let mut t = format!(
            "endurance : {} changements de scène, dont {} pendant un chargement\n",
            self.faits, self.coupes
        );
        let mut sain = !self.releves.is_empty();
        for (nom, v) in &self.releves {
            type Lire = fn(&Vivants) -> isize;
            let comptes: [(&str, Lire); 5] = [
                ("textures", |v| v.textures),
                ("vues", |v| v.vues),
                ("tampons", |v| v.tampons),
                ("groupes", |v| v.groupes),
                ("programmes", |v| v.programmes),
            ];
            t += &format!("  {nom}, {} passages :", v.len());
            if v.len() < 4 {
                t += " trop peu pour conclure\n";
                sain = false;
                continue;
            }
            let moitie = v.len() / 2;
            for (quoi, lire) in comptes {
                let plafond = |v: &[Vivants]| v.iter().map(lire).max().unwrap_or(0);
                let (a, b) = (plafond(&v[..moitie]), plafond(&v[moitie..]));
                t += &format!(" {quoi} {a} → {b}");
                if b > a {
                    sain = false;
                    t += &format!(" FUITE {:?}", v.iter().map(lire).collect::<Vec<_>>());
                }
            }
            t += "\n";
        }
        (t, sain)
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn jouer(fuite: isize) -> (String, bool, u32) {
        let mut e = Endurance::new(vec!["a".into(), "b".into()], 30);
        let (mut courante, mut charge, mut n) = ("a".to_owned(), 0, 0);
        while !e.finie() {
            let v = Vivants {
                textures: 40 + n * fuite,
                ..Vivants::default()
            };
            if let Some(s) = e.avancer(&courante, charge > 0, || v) {
                (courante, charge) = (s, 10);
                n += 1;
            }
            charge -= i32::from(charge > 0);
        }
        let (t, sain) = e.bilan();
        (t, sain, e.coupes)
    }

    #[test]
    fn une_fuite_d_une_texture_par_scene_est_vue() {
        let (t, sain, coupes) = jouer(0);
        assert!(sain, "{t}");
        assert!(coupes >= 4, "{t}");
        let (t, sain, _) = jouer(1);
        assert!(!sain && t.contains("FUITE"), "{t}");
    }
}
