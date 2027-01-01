//! Paquet autonome d'une ou plusieurs scènes : le programme, les seuls contenus qu'elles nomment, leurs origines et les
//! licences.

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

/// `scenes` : noms séparés par des virgules.
pub fn faire(racine: &Path, scenes: &str, programme: &Path, dossier: &Path) -> Resultat {
    if dossier.exists() {
        return Err(vec![format!("{} existe déjà", dossier.display())]);
    }
    let contenu = racine.join("contenu");
    let lecture = |f: &str| std::fs::read(contenu.join(f));
    let faute = |e: kerr_contenu::ErreurContenu| vec![e.to_string()];
    let mut fichiers: Vec<String> = COMMUNS.map(String::from).to_vec();
    let mut archives = Vec::new();
    for scene in scenes.split(',') {
        let ouverte = Scene::ouvrir(scene, &lecture).map_err(faute)?;
        fichiers.extend(manifestes(scene, &lecture).map_err(faute)?);
        fichiers.extend(ouverte.ressources());
        // Facultatives : la scène s'ouvre sans elles.
        archives.extend(
            ouverte
                .archives()
                .into_iter()
                .filter(|a| contenu.join(a).is_file()),
        );
    }
    // Les départs de l'accueil, pour les scènes emportées.
    for e in std::fs::read_dir(contenu.join("departs")).map_err(|e| vec![e.to_string()])? {
        let chemin = e.map_err(|e| vec![e.to_string()])?.path();
        let emporte = |l: &str| {
            l.strip_prefix("scene ")
                .is_some_and(|s| scenes.split(',').any(|n| n == s))
        };
        if let (true, Some(nom)) = (lire(&chemin)?.lines().any(emporte), chemin.file_name()) {
            fichiers.push(format!("departs/{}", nom.to_string_lossy()));
        }
    }
    for l in [&mut fichiers, &mut archives] {
        l.sort();
        l.dedup();
    }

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
    // Le programme dit pour quel système il est fait par son nom.
    let lu = std::fs::read(programme).map_err(|e| vec![e.to_string()])?;
    if let Some(d) = bibliotheque_absente(&lu) {
        return Err(vec![format!(
            "{} demande {d}, absente d'un Windows neuf",
            programme.display()
        )]);
    }
    let cible = if nom.to_string_lossy().ends_with(".exe") {
        "x86_64-pc-windows-msvc"
    } else {
        "aarch64-apple-darwin"
    };
    let avis = crate::licences::rassembler(racine, cible)?;
    std::fs::write(dossier.join("LICENCES-TIERS.txt"), avis).map_err(|e| vec![e.to_string()])?;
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

/// Bibliothèque de Visual C++ que ce programme demande. Son nom est écrit en clair dans la table des importations.
fn bibliotheque_absente(programme: &[u8]) -> Option<&'static str> {
    ["VCRUNTIME140", "MSVCP140"].into_iter().find(|d| {
        programme
            .windows(d.len())
            .enumerate()
            .any(|(i, m)| m.eq_ignore_ascii_case(d.as_bytes()) && fin_de_nom(&programme[i + d.len()..]))
    })
}

/// « .dll », ou « _1.dll » pour la seconde partie de la même bibliothèque.
fn fin_de_nom(suite: &[u8]) -> bool {
    let s = suite.strip_prefix(b"_1").unwrap_or(suite);
    s.get(..4).is_some_and(|s| s.eq_ignore_ascii_case(b".dll"))
}

#[cfg(test)]
mod essais {
    use super::bibliotheque_absente;

    #[test]
    fn une_bibliotheque_absente_de_windows_est_vue() {
        assert_eq!(bibliotheque_absente(b"KERNEL32.dll\0d3d12.dll\0"), None);
        assert_eq!(
            bibliotheque_absente(b"message sur VCRUNTIME140 sans fichier"),
            None
        );
        assert_eq!(
            bibliotheque_absente(b"..\0VCRUNTIME140.dll\0"),
            Some("VCRUNTIME140")
        );
        assert_eq!(
            bibliotheque_absente(b"..\0vcruntime140_1.dll\0"),
            Some("VCRUNTIME140")
        );
    }
}
