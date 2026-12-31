//! Provenance des contenus (D-014) : chaque fichier de `contenu/` a une ligne complète dans `ORIGINES.tsv`.
//! Les archives de tuiles, trop lourdes pour le dépôt, ont la leur dans `FINES.tsv`, qu'elles soient là ou non.

use std::path::Path;

use kerr_mesures::releve::Empreinte;

use crate::{Resultat, lire};

const COLONNES: [&str; 6] = ["chemin", "nature", "source", "licence", "recette", "empreinte"];
const COLONNES_FINES: [&str; 8] = [
    "fichier",
    "octets",
    "sha256",
    "nature",
    "source",
    "licence",
    "recette",
    "publication",
];

pub fn verifier(racine: &Path) -> Resultat {
    let dossier = racine.join("contenu");
    let table = lire(&dossier.join("ORIGINES.tsv"))?;
    let mut fichiers = Vec::new();
    lister(&dossier, "", &mut fichiers).map_err(|e| vec![e.to_string()])?;
    let fines = lire(&dossier.join("FINES.tsv"))?;
    let mut presentes = Vec::new();
    for e in std::fs::read_dir(dossier.join("fin"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let nom = e.file_name().to_string_lossy().into_owned();
        // Un transfert en cours : `telecharger.sh` le nomme ainsi jusqu'à son contrôle.
        if !nom.starts_with('.') {
            presentes.push((nom, e.metadata().map_or(0, |m| m.len())));
        }
    }
    let mut scenes = String::new();
    for e in std::fs::read_dir(dossier.join("scenes"))
        .into_iter()
        .flatten()
        .flatten()
    {
        scenes += &lire(&e.path())?;
    }
    let (a, b) = (
        controler(&table, &fichiers),
        controler_fines(&fines, &scenes, &presentes),
    );
    match (a, b) {
        (Ok(a), Ok(b)) => Ok(format!("{a} ; {b}")),
        (a, b) => Err([a.err(), b.err()].into_iter().flatten().flatten().collect()),
    }
}

/// Une archive demandée par une scène a son origine. Une archive présente a la taille annoncée : son SHA-256 est vérifié
/// à la réception, par `contenu/telecharger.sh`.
fn controler_fines(table: &str, scenes: &str, presentes: &[(String, u64)]) -> Resultat {
    let mut fautes = Vec::new();
    let mut lignes = table.lines();
    if lignes.next() != Some(COLONNES_FINES.join("\t").as_str()) {
        fautes.push(format!(
            "FINES.tsv : colonnes attendues {}",
            COLONNES_FINES.join(", ")
        ));
    }
    let lignes: Vec<Vec<&str>> = lignes.map(|l| l.split('\t').collect()).collect();
    for l in &lignes {
        let sain = l.len() == COLONNES_FINES.len()
            && l.iter().all(|c| !c.trim().is_empty())
            && l[1].parse::<u64>().is_ok_and(|n| n > 0)
            && l[2].len() == 64
            && l[2].bytes().all(|c| c.is_ascii_hexdigit());
        if !sain {
            fautes.push(format!("{} : ligne incomplète ou mal formée", l[0]));
        }
    }
    let trouver = |nom: &str| lignes.iter().find(|l| l[0] == nom);
    for nom in scenes
        .split('"')
        .filter_map(|m| m.strip_prefix("fin/"))
        .filter(|nom| trouver(nom).is_none())
    {
        fautes.push(format!("fin/{nom} : demandée par une scène, sans origine"));
    }
    for (nom, octets) in presentes {
        match trouver(nom) {
            None => fautes.push(format!("fin/{nom} : aucune origine consignée")),
            Some(l) if l.get(1) == Some(&octets.to_string().as_str()) => {}
            Some(_) => fautes.push(format!("fin/{nom} : {octets} octets, taille inattendue")),
        }
    }
    if fautes.is_empty() {
        Ok(format!(
            "{} archives de tuiles, {} présentes",
            lignes.len(),
            presentes.len()
        ))
    } else {
        Err(fautes)
    }
}

/// Chemin relatif et empreinte de chaque contenu. Les scripts de `fabrique/` et les tables sont du code.
fn lister(dossier: &Path, prefixe: &str, sortie: &mut Vec<(String, String)>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dossier)? {
        let e = e?;
        let nom = format!("{prefixe}{}", e.file_name().to_string_lossy());
        if ["fabrique", "fin", "ORIGINES.tsv", "FINES.tsv", "telecharger.sh"].contains(&nom.as_str())
            || nom.ends_with(".DS_Store")
        {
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

    #[test]
    fn une_archive_sans_origine_ou_tronquee_est_vue() {
        let sain = format!(
            "{}\na.ktui\t12\t{}\trelief\tNASA\tdomaine public\tx.py\ttuiles-1\n",
            COLONNES_FINES.join("\t"),
            "0a".repeat(32)
        );
        let f = |n: &str, o: u64| vec![(n.to_owned(), o)];
        assert!(controler_fines(&sain, "relief-fin = \"fin/a.ktui\"", &[]).is_ok());
        assert!(controler_fines(&sain, "", &f("a.ktui", 12)).is_ok());
        assert!(controler_fines(&sain, "", &f("a.ktui", 11)).is_err());
        assert!(controler_fines(&sain, "", &f("b.ktui", 12)).is_err());
        assert!(controler_fines(&sain, "relief-fin = \"fin/b.ktui\"", &[]).is_err());
        assert!(controler_fines(&sain.replace("0a0a", "0a"), "", &[]).is_err());
        assert!(controler_fines(&sain.replace("domaine public", ""), "", &[]).is_err());
    }
}
