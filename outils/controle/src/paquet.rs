//! Paquet autonome d'une scène : le programme, les seuls contenus qu'elle nomme, leurs origines et les licences.

use std::path::Path;

use kerr_contenu::scene::{Scene, manifestes};

use crate::{Resultat, lire};

/// Contenus du programme lui-même, quelle que soit la scène.
const COMMUNS: [&str; 3] = [
    "polices/b612.ttf",
    "polices/b612-mono.ttf",
    "polices/licence-ofl.txt",
];
const TEXTES: [&str; 2] = ["LICENSE", "AVIS-TIERS.md"];

pub fn faire(racine: &Path, scene: &str, programme: &Path, dossier: &Path) -> Resultat {
    if dossier.exists() {
        return Err(vec![format!("{} existe déjà", dossier.display())]);
    }
    let contenu = racine.join("contenu");
    let lecture = |f: &str| std::fs::read(contenu.join(f));
    let faute = |e: kerr_contenu::ErreurContenu| vec![e.to_string()];
    let ouverte = Scene::ouvrir(scene, &lecture).map_err(faute)?;
    let mut fichiers = manifestes(scene, &lecture).map_err(faute)?;
    fichiers.extend(ouverte.ressources());
    fichiers.extend(COMMUNS.map(String::from));
    // Facultatives : la scène s'ouvre sans elles.
    let archives: Vec<String> = ouverte
        .archives()
        .into_iter()
        .filter(|a| contenu.join(a).is_file())
        .collect();

    let mut octets = 0;
    let mut copier = |de: &Path, vers: &Path| -> Result<(), Vec<String>> {
        let faire = || {
            std::fs::create_dir_all(vers.parent().unwrap_or(dossier))?;
            std::fs::copy(de, vers)
        };
        octets += faire().map_err(|e| vec![format!("{} : {e}", de.display())])?;
        Ok(())
    };
    let nom = programme
        .file_name()
        .ok_or_else(|| vec!["programme sans nom".to_owned()])?;
    copier(programme, &dossier.join(nom))?;
    for t in TEXTES {
        copier(&racine.join(t), &dossier.join(t))?;
    }
    for f in fichiers.iter().chain(&archives) {
        copier(&contenu.join(f), &dossier.join("contenu").join(f))?;
    }
    for (table, prefixe) in [("ORIGINES.tsv", ""), ("FINES.tsv", "fin/")] {
        let source = lire(&contenu.join(table))?;
        let garder = |l: &str| {
            let nom = format!("{prefixe}{}", l.split('\t').next().unwrap_or(""));
            fichiers.contains(&nom) || archives.contains(&nom)
        };
        let lignes: Vec<&str> = source
            .lines()
            .enumerate()
            .filter(|(i, l)| *i == 0 || garder(l))
            .map(|(_, l)| l)
            .collect();
        std::fs::write(dossier.join("contenu").join(table), lignes.join("\n") + "\n")
            .map_err(|e| vec![e.to_string()])?;
    }
    Ok(format!(
        "{} : {} contenus et {} archives de tuiles, {} Mio",
        dossier.display(),
        fichiers.len(),
        archives.len(),
        octets >> 20
    ))
}
