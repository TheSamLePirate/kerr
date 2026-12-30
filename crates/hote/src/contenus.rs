//! Lecture des contenus sur le disque : fichiers entiers et tuiles prises dans leur archive.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

use kerr_contenu::ErreurContenu;
use kerr_contenu::scene::Scene;
use kerr_contenu::tuiles::{Nature, Table, Tuile, decoder};

/// Tables des archives de tuiles présentes. Une archive absente n'est pas une faute : la scène garde ses cartes.
/// Une archive abîmée en est une, rendue avec les autres tables.
pub fn tables(racine: &Path, scene: &Scene) -> (HashMap<String, Arc<Table>>, Vec<ErreurContenu>) {
    let (mut t, mut fautes) = (HashMap::new(), Vec::new());
    for nom in scene.archives() {
        let Ok(f) = File::open(racine.join(&nom)) else {
            continue;
        };
        let longueur = f.metadata().map_or(0, |m| m.len());
        match Table::lire(&nom, BufReader::new(f), longueur) {
            Ok(x) => {
                t.insert(nom, Arc::new(x));
            }
            Err(e) => fautes.push(e),
        }
    }
    (t, fautes)
}

/// Lit et décode une tuile. À appeler depuis un fil de travail.
pub fn tuile(
    racine: &Path,
    archive: &str,
    (position, taille): (u64, u32),
    nature: Nature,
) -> Result<Tuile, ErreurContenu> {
    let lire = || {
        let mut f = File::open(racine.join(archive))?;
        f.seek(SeekFrom::Start(position))?;
        let mut o = Vec::new();
        f.take(taille.into()).read_to_end(&mut o)?;
        Ok::<_, std::io::Error>(o)
    };
    let octets = lire().map_err(|e| ErreurContenu {
        lieu: archive.into(),
        motif: e.to_string(),
    })?;
    decoder(archive, nature, &octets)
}
