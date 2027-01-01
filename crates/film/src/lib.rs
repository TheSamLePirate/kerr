//! Écrire un film avec l'encodeur du système. Une image entre, le système la compresse et l'écrit ; rien d'autre ne se décide ici.
//!
//! L'écrivain vit sur un seul fil, celui qui l'ouvre. Il ne bloque pas : quand l'encodeur n'est pas prêt, il refuse l'image et le dit.

use std::path::Path;
use std::time::Duration;

#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod systeme;

#[cfg(not(target_os = "macos"))]
#[path = "ailleurs.rs"]
mod systeme;

/// Ce système sait-il filmer ?
pub const POSSIBLE: bool = cfg!(target_os = "macos");

/// Octets encore libres sur le disque de ce dossier, si le système le dit.
pub fn place_libre(dossier: &Path) -> Option<u64> {
    systeme::place_libre(dossier)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    /// Points, deux nombres pairs.
    pub taille: (u32, u32),
    /// Images par seconde attendues : une indication pour l'encodeur, chaque image garde son instant.
    pub cadence: u32,
    /// Débit visé [bit/s].
    pub debit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Ecrite,
    /// L'encodeur est en retard : cette image manque au film.
    Refusee,
}

pub struct Ecrivain {
    dedans: systeme::Ecrivain,
    format: Format,
    derniere: Option<Duration>,
}

impl Ecrivain {
    /// Crée le fichier. Il ne doit pas exister.
    pub fn ouvrir(fichier: &Path, format: Format) -> Result<Self, String> {
        let (l, h) = format.taille;
        if l < 16 || h < 16 || l > 8192 || h > 8192 || l % 2 != 0 || h % 2 != 0 {
            return Err(format!("taille de film refusée : {l} × {h}"));
        }
        if format.cadence == 0 || format.cadence > 240 || format.debit < 100_000 {
            return Err("cadence ou débit de film refusé".into());
        }
        if fichier.exists() {
            return Err(format!("{} existe déjà", fichier.display()));
        }
        Ok(Self {
            dedans: systeme::Ecrivain::ouvrir(fichier, format)?,
            format,
            derniere: None,
        })
    }

    /// `bvra` : bleu, vert, rouge, alpha, comme l'écran les montre. `pas` : octets d'une rangée à la suivante. `instant` : depuis le début du film, toujours plus tard
    /// que le précédent.
    pub fn poser(&mut self, bvra: &[u8], pas: usize, instant: Duration) -> Result<Pose, String> {
        let (l, h) = self.format.taille;
        if pas < 4 * l as usize || bvra.len() != pas * h as usize {
            return Err(format!("image de {} octets pour {l} × {h}", bvra.len()));
        }
        if self.derniere.is_some_and(|d| instant <= d) {
            return Err(format!("image à {instant:?}, après {:?}", self.derniere));
        }
        let pose = self.dedans.poser(bvra, pas, instant)?;
        if pose == Pose::Ecrite {
            self.derniere = Some(instant);
        }
        Ok(pose)
    }

    /// Termine le fichier. `fin` : instant où s'arrête la dernière image.
    pub fn finir(self, fin: Duration) -> Result<(), String> {
        match self.derniere {
            Some(d) => self.dedans.finir(fin.max(d + Duration::from_millis(1))),
            None => Err("film sans image".into()),
        }
    }
}
