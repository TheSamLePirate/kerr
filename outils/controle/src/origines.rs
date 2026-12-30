//! Provenance des contenus (D-014) : chaque fichier de `contenu/` a une ligne complète dans `ORIGINES.tsv`.

use std::path::Path;

use kerr_mesures::releve::Empreinte;

use crate::{Resultat, lire};

const COLONNES: [&str; 6] = ["chemin", "nature", "source", "licence", "recette", "empreinte"];

pub fn verifier(racine: &Path) -> Resultat {
    let dossier = racine.join("contenu");
    let table = lire(&dossier.join("ORIGINES.tsv"))?;
    let mut fichiers = Vec::new();
    lister(&dossier, "", &mut fichiers).map_err(|e| vec![e.to_string()])?;
    controler(&table, &fichiers)
}

/// Chemin relatif et empreinte de chaque contenu. Les scripts de `fabrique/` et les tables sont du code.
fn lister(dossier: &Path, prefixe: &str, sortie: &mut Vec<(String, String)>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dossier)? {
        let e = e?;
        let nom = format!("{prefixe}{}", e.file_name().to_string_lossy());
        if nom == "fabrique" || nom == "ORIGINES.tsv" || nom.ends_with(".DS_Store") {
            continue;
        }
        if e.file_type()?.is_dir() {
            lister(&e.path(), &format!("{nom}/"), sortie)?;
        } else {
            sortie.push((nom, Empreinte::brute(&std::fs::read(e.path())?).to_string()));
        }
    }
    Ok(())
}

fn controler(table: &str, fichiers: &[(String, String)]) -> Resultat {
    let mut fautes = Vec::new();
    let mut lignes = table.lines();
    if lignes.next() != Some(COLONNES.join("\t").as_str()) {
        fautes.push(format!(
            "ORIGINES.tsv : colonnes attendues {}",
            COLONNES.join(", ")
        ));
    }
    let lignes: Vec<Vec<&str>> = lignes.map(|l| l.split('\t').collect()).collect();
    for l in &lignes {
        if l.len() != COLONNES.len() || l.iter().any(|c| c.trim().is_empty()) {
            fautes.push(format!("{} : colonne vide ou manquante", l[0]));
        } else if !fichiers.iter().any(|(n, _)| n == l[0]) {
            fautes.push(format!("{} : fichier absent", l[0]));
        }
    }
    for (nom, empreinte) in fichiers {
        match lignes.iter().filter(|l| l[0] == nom).collect::<Vec<_>>()[..] {
            [] => fautes.push(format!("{nom} : aucune origine consignée ({empreinte})")),
            [l] if l.get(5) == Some(&empreinte.as_str()) => {}
            [_] => fautes.push(format!("{nom} : contenu modifié, empreinte {empreinte}")),
            _ => fautes.push(format!("{nom} : plusieurs origines")),
        }
    }
    if fautes.is_empty() {
        Ok(format!("{} contenus, origines consignées", fichiers.len()))
    } else {
        Err(fautes)
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn un_contenu_sans_origine_est_vu() {
        let tete = COLONNES.join("\t");
        let sain = format!("{tete}\na/b.bin\tdonnées\tNASA\tdomaine public\tx.py\tff\n");
        let f = |n: &str, e: &str| vec![(n.to_owned(), e.to_owned())];
        assert!(controler(&sain, &f("a/b.bin", "ff")).is_ok());
        assert!(controler(&sain, &f("a/b.bin", "fe")).is_err());
        assert_eq!(controler(&sain, &f("a/c.bin", "ff")).unwrap_err().len(), 2);
        assert!(controler(&sain.replace("domaine public", " "), &f("a/b.bin", "ff")).is_err());
        assert!(controler(&sain.replace("licence", "droit"), &f("a/b.bin", "ff")).is_err());
        let double = format!("{sain}a/b.bin\tdonnées\tESA\tCC0\tx.py\tff\n");
        assert!(controler(&double, &f("a/b.bin", "ff")).is_err());
    }
}
