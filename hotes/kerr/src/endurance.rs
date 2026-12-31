//! Changements de scène répétés : ce qu'une scène laisse derrière elle se voit au retour de la même scène.

use std::collections::BTreeMap;

use kerr_rendu::peripherique::Vivants;

/// Images dessinées avant de compter : les tuiles arrivent, les copies passagères sont rendues.
const POSE: u32 = 40;
/// Un changement sur cinq coupe le chargement en cours. Cinq est premier avec un petit nombre de scènes : chacune est
/// coupée à son tour.
const COUPE_TOUS_LES: u32 = 5;
/// Avancements où couper, tour à tour : dès la demande, pendant les décodages, pendant la copie finale.
const COUPES: [f32; 6] = [0.0, 0.2, 0.4, 0.6, 0.8, 0.9];

pub struct Endurance {
    noms: Vec<String>,
    total: u32,
    faits: u32,
    /// Coupes faites à chaque avancement de [`COUPES`].
    coupes: [u32; COUPES.len()],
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
            coupes: [0; COUPES.len()],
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

    /// À chaque image. `charge` : part faite du chargement en cours. Rend la scène à charger maintenant, s'il est temps.
    pub fn avancer(
        &mut self,
        courante: &str,
        charge: Option<f32>,
        vivants: impl FnOnce() -> Vivants,
    ) -> Option<String> {
        self.images += 1;
        if self.faits >= self.total {
            if charge.is_some() {
                self.images = 0;
            }
            return None;
        }
        if let Some(part) = charge {
            // Le dernier changement va au bout : il est compté.
            let k = (self.faits / COUPE_TOUS_LES) as usize % COUPES.len();
            let coupe = self.faits % COUPE_TOUS_LES == 1 && self.faits + 1 < self.total;
            if !coupe || part < COUPES[k] {
                return None;
            }
            self.coupes[k] += 1;
        } else {
            if self.images < POSE {
                return None;
            }
            self.releves
                .entry(courante.to_owned())
                .or_default()
                .push(vivants());
        }
        self.images = 0;
        self.faits += 1;
        self.noms
            .get(self.faits as usize % self.noms.len().max(1))
            .cloned()
    }

    /// Compte rendu, et vrai si chaque scène occupe toujours exactement la même chose. Moins d'objets est aussi une
    /// faute : la scène n'est pas revenue.
    pub fn bilan(&self) -> (String, bool) {
        let mut t = format!(
            "endurance : {} changements entre {} scènes, dont {} pendant un chargement ({:?} à {:?} faits)\n",
            self.faits,
            self.noms.len(),
            self.coupes.iter().sum::<u32>(),
            self.coupes,
            COUPES
        );
        // Chaque scène demandée doit avoir été vue assez souvent.
        let mut sain = !self.noms.is_empty();
        for nom in &self.noms {
            let v = self.releves.get(nom).map_or(&[][..], Vec::as_slice);
            t += &format!("  {nom}, {} passages :", v.len());
            if v.len() < 4 {
                t += " trop peu pour conclure\n";
                sain = false;
                continue;
            }
            type Lire = fn(&Vivants) -> isize;
            let comptes: [(&str, Lire); 5] = [
                ("textures", |v| v.textures),
                ("vues", |v| v.vues),
                ("tampons", |v| v.tampons),
                ("groupes", |v| v.groupes),
                ("programmes", |v| v.programmes),
            ];
            for (quoi, lire) in comptes {
                // Le premier passage crée encore ce qui servira ensuite à toutes les scènes.
                let n: Vec<isize> = v[1..].iter().map(lire).collect();
                let (min, max) = (n.iter().min().unwrap_or(&0), n.iter().max().unwrap_or(&0));
                if min == max && *min > 0 {
                    t += &format!(" {quoi} {min}");
                } else {
                    sain = false;
                    t += &format!(" {quoi} INSTABLES {n:?}");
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

    /// `textures` : compte de la scène au n-ième changement.
    fn jouer(textures: impl Fn(isize) -> isize) -> (String, bool, [u32; 6]) {
        let mut e = Endurance::new(vec!["a".into(), "b".into()], 100);
        let (mut courante, mut charge, mut n) = ("a".to_owned(), 0, 0);
        while !e.finie() {
            let v = Vivants {
                textures: textures(n),
                vues: 1,
                tampons: 1,
                groupes: 1,
                programmes: 1,
            };
            let part = (charge > 0).then(|| 1.0 - charge as f32 / 20.0);
            if let Some(s) = e.avancer(&courante, part, || v) {
                (courante, charge) = (s, 20);
                n += 1;
            }
            charge -= i32::from(charge > 0);
        }
        let (t, sain) = e.bilan();
        (t, sain, e.coupes)
    }

    #[test]
    fn une_scene_qui_change_de_poids_est_vue() {
        let (t, sain, coupes) = jouer(|_| 40);
        assert!(sain, "{t}");
        assert!(coupes.iter().all(|n| *n >= 2), "{t}");
        // Une texture de plus à chaque scène, une seule oubliée en route, ou des scènes qui ne reviennent plus.
        let fautifs: [fn(isize) -> isize; 3] = [
            |n| 40 + n,
            |n| if n > 50 { 41 } else { 40 },
            |n| if n > 10 { 9 } else { 28 },
        ];
        for faux in fautifs {
            let (t, sain, _) = jouer(faux);
            assert!(!sain && t.contains("INSTABLES"), "{t}");
        }
        // Une scène annoncée que personne n'a vue ne passe pas.
        let (t, sain) = Endurance::new(vec!["a".into()], 1).bilan();
        assert!(!sain, "{t}");
    }
}
